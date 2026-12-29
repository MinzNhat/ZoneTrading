//! The account's positions and pending orders on the chart, like the old order overlay: a
//! dashed line for each entry, stop loss, take profit, break-even trigger and partial target
//! with a label at the left. A label drags its level to a new price, an entry's label drags
//! out a stop loss or take profit and offers quick `BE` / `+TP` buttons, and the × of a
//! bracket/trigger/partial removes it. The chart only reports the change; the app sends it
//! to Core.
use super::{is_light, paint::Style, theme_colour, CandleChart, ChartAction};
use makepad_widgets::*;
use zt_application::chart_settings::{Key, LineLook};
use zt_core::layout::viewport::PriceScale;
use zt_ui::{
    components::{rect, Icon, Weight},
    tokens::{alpha, rgb, Rgba, WHITE},
};

const LABEL_HEIGHT: f64 = 17.0;
const LABEL_LEFT: f64 = 6.0;
const LINE_HIT_HALF: f64 = 7.0;
const DRAG_THRESHOLD_PX: f64 = 4.0;
/// The × that closes a position from its own line.
const CLOSE_WIDTH: f64 = 18.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelField {
    /// Where a position was opened.
    Entry,
    /// Where a pending order waits.
    Price,
    StopLoss,
    TakeProfit,
    /// Break-even trigger price.
    BreakEven,
    /// Partial take-profit target price.
    PartialTp,
    /// Open quick-edit sheet for this position/order.
    Edit,
    Confirm,
}

/// One line the app wants drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HistoryMarker {
    pub entry_time: i64,
    pub entry_price: f64,
    pub exit_time: Option<i64>,
    pub exit_price: Option<f64>,
    pub long: bool,
    pub profit: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TradeLevel {
    pub ticket: i64,
    /// A pending order rather than a position.
    pub order: bool,
    pub field: LevelField,
    /// For `PartialTp`, the target's id.
    pub partial_id: Option<String>,
    /// In the broker's prices, like the candles.
    pub price: f64,
    pub long: bool,
    /// The entry the profit counts from.
    pub entry: f64,
    /// Account money for a move of one in price, for the whole volume; zero when unknown.
    pub per_price: f64,
    /// Whether this position/order already has a Stop Loss set.
    pub has_sl: bool,
    /// Whether this position/order already has a Take Profit set.
    pub has_tp: bool,
    /// Unconfirmed reference line being positioned from the quick-edit sheet.
    pub draft: bool,
    pub colour: Rgba,
    pub title: String,
}

/// A level moved, added or removed: the ticket, whether it is an order, which field,
/// optional partial id, and the new price or none (remove / quick-add).
#[derive(Clone, Debug, PartialEq)]
pub struct LevelMove {
    pub ticket: i64,
    pub order: bool,
    pub field: LevelField,
    pub partial_id: Option<String>,
    pub price: Option<f64>,
    /// True while dragging an unconfirmed draft line (updates preview only, never sends to broker).
    pub draft: bool,
    /// With `Edit`: the level that was tapped, so the sheet opens on it.
    pub focus: Option<LevelField>,
    /// The × on a stop loss, take profit, break-even or partial target: take that level away.
    pub remove: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LevelAction {
    Drag,
    Confirm,
    Cluster,
    /// The × on a position's or order's own line: close it, or cancel the order.
    Close,
}

impl LevelAction {
    pub(super) fn is_drag(self) -> bool {
        self == Self::Drag
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct LevelSpot {
    pub label: Rect,
    pub index: usize,
    pub band: Rect,
    pub confirm: Rect,
    pub cluster: Rect,
    pub close: Rect,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct LevelDrag {
    pub index: usize,
    pub price: f64,
    pub start_y: f64,
    pub moved: bool,
    pub explicit: Option<LevelField>,
}

impl CandleChart {
    /// The prices from the top to the bottom of the plot, as shown now.
    pub fn price_span(&self) -> Option<f64> {
        let scale = self.scale()?;
        Some((scale.top - scale.bottom).abs()).filter(|span| *span > 0.0)
    }

    /// Price units per vertical pixel on the current plot scale.
    pub fn price_per_pixel(&self) -> Option<f64> {
        let span = self.price_span()?;
        let height = self.plot.size.y;
        (height > 1.0).then_some(span / height)
    }

    /// Brings a newly added draft and its entry into the uncovered part of the chart, sliding
    /// smoothly and without changing time or zoom (unless both cannot fit).
    pub fn reveal_trade_price(&mut self, cx: &mut Cx, price: f64, entry: f64, covered_bottom: f64) {
        let Some(scale) = self.scale() else {
            return;
        };
        if !price.is_finite() {
            return;
        }
        let offset = self.decimals_shown().1;
        let top = (self.corners[0].max(self.corners[1]) + 28.0).min(self.plot.size.y * 0.3);
        let bottom = (self.plot.size.y - covered_bottom - 24.0).max(top + 24.0);
        let inside = |p: f64| {
            let y = scale.y_of(p - offset);
            y >= top && y <= bottom
        };
        let entry = Some(entry).filter(|e| e.is_finite()).unwrap_or(price);
        if inside(price) && inside(entry) {
            return;
        }
        let (high, low) = (price.max(entry) - offset, price.min(entry) - offset);
        let span = scale.top - scale.bottom;
        let per_px = span / self.plot.size.y.max(1.0);
        let room = (bottom - top) * per_px;
        // Too far apart for the room: open the scale just enough, with some margin.
        let (span, per_px) = if high - low > room * 0.8 {
            let grown = span * (high - low) / (room * 0.8);
            (grown, grown / self.plot.size.y.max(1.0))
        } else {
            (span, per_px)
        };
        // The middle of entry and draft sits in the middle of the uncovered part.
        let middle = (high + low) * 0.5;
        let new_top = middle + (top + bottom) * 0.5 * per_px;
        let goal = (new_top, new_top - span);
        let from = (scale.top, scale.bottom);
        self.glide = Some((from, goal, Cx::time_now(), cx.new_next_frame()));
        self.redraw(cx);
    }

    pub fn set_history_markers(&mut self, cx: &mut Cx, mut markers: Vec<HistoryMarker>) {
        let offset = self.decimals_shown().1;
        for one in &mut markers {
            one.entry_price -= offset;
            one.exit_price = one.exit_price.map(|price| price - offset);
        }
        if self.history_markers != markers {
            self.history_markers = markers;
            self.redraw(cx);
        }
    }

    /// Scrolls the chart horizontally so `time_secs` sits near the centre of the plot.
    pub fn jump_to_time(&mut self, cx: &mut Cx, time_secs: i64) {
        if self.candles.is_empty() || time_secs <= 0 {
            return;
        }
        let idx = self
            .candles
            .partition_point(|c| c.time.value() < time_secs)
            .min(self.candles.len() - 1);
        let visible_bars = (self.plot.size.x / self.view.spacing.max(2.0)).max(10.0);
        self.view.right = idx as f64 + visible_bars * 0.5;
        self.redraw(cx);
    }

    fn draw_history_arrow(
        &mut self,
        cx: &mut Cx2d,
        x: f64,
        y: f64,
        up: bool,
        col: Rgba,
        light: bool,
    ) {
        // Sleek compact pill marker with a crisp directional arrow icon, offset slightly
        // below (buy) or above (sell) the exact deal price with a 2px pin touching (x, y).
        // On a light chart the badge is filled with the deal's colour and carries a white
        // arrow: a dark disc there reads as a hole in the chart.
        if light {
            self.paint
                .face(cx, rect(x - 1.5, y - 1.5, 3.0, 3.0), col, 1.5);
            let cy = if up { y + 10.0 } else { y - 10.0 };
            let r = 7.0;
            self.paint
                .face(cx, rect(x - r, cy - r, r * 2.0, r * 2.0), col, r);
            let icon = if up { Icon::ArrowUp } else { Icon::ArrowDown };
            self.paint.icon(
                cx,
                icon,
                rect(x - 4.5, cy - 4.5, 9.0, 9.0),
                1.8,
                [1.0, 1.0, 1.0, 1.0],
            );
            return;
        }
        let bg = [0.07, 0.08, 0.10, 0.92];
        self.paint
            .face(cx, rect(x - 1.5, y - 1.5, 3.0, 3.0), col, 1.5);
        let cy = if up { y + 10.0 } else { y - 10.0 };
        let r = 6.5;
        self.paint.face(
            cx,
            rect(x - r - 1.0, cy - r - 1.0, (r + 1.0) * 2.0, (r + 1.0) * 2.0),
            col,
            r + 1.0,
        );
        self.paint
            .face(cx, rect(x - r, cy - r, r * 2.0, r * 2.0), bg, r);
        let icon = if up { Icon::ArrowUp } else { Icon::ArrowDown };
        self.paint
            .icon(cx, icon, rect(x - 4.5, cy - 4.5, 9.0, 9.0), 1.6, col);
    }

    /// Paints MT5-style entry/exit arrows joined by a dotted line for closed history / journal deals.
    /// Matches the old app's TradeHistoryPrimitive: buy deals point up from below in blue (#2962ff),
    /// sell deals point down from above in red (#f23645), with the arrow tip touching the deal price.
    pub(super) fn paint_history_markers(
        &mut self,
        cx: &mut Cx2d,
        style: &Style,
        scale: &PriceScale,
    ) {
        if self.history_markers.is_empty() || self.candles.is_empty() {
            return;
        }
        let plot = self.plot;
        let markers = self.history_markers.clone();
        let ground = style.look.background.map(rgb);
        let [buy, sell] = style.look.trade_levels.history;
        let pick = |own: Option<u32>, key| {
            own.map(rgb)
                .unwrap_or_else(|| theme_colour(key, &self.palette, ground))
        };
        let light = is_light(&self.palette, ground);
        let buy_col = pick(buy, Key::HistoryBuy);
        let sell_col = pick(sell, Key::HistorySell);

        let x_of_time = |candles: &[zt_core::market::Candle],
                         view: &zt_core::layout::viewport::Viewport,
                         ts: i64|
         -> Option<f64> {
            if ts <= 0 || candles.is_empty() {
                return None;
            }
            let first = candles.first()?.time.value();
            let last = candles.last()?.time.value();
            if ts < first - 86_400 || ts > last + 86_400 {
                return None;
            }
            // Bar at or before `ts`, matching barAtOrBefore in the old app.
            let pos = candles.partition_point(|c| c.time.value() <= ts);
            let idx = pos.saturating_sub(1).min(candles.len() - 1);
            Some(plot.pos.x + view.x_of(idx as f64))
        };

        cx.push_clip_rect(plot);
        for m in &markers {
            let Some(ex) = x_of_time(&self.candles, &self.view, m.entry_time) else {
                continue;
            };
            let ey = plot.pos.y + scale.y_of(m.entry_price);
            let trade_col = if m.long { buy_col } else { sell_col };
            if let (Some(xt), Some(xp)) = (m.exit_time, m.exit_price) {
                if let Some(xx) = x_of_time(&self.candles, &self.view, xt) {
                    let xy = plot.pos.y + scale.y_of(xp);
                    // Clean 1px dotted line from entry to exit.
                    let dx = xx - ex;
                    let dy = xy - ey;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > 1.0 {
                        let steps = (dist / 4.5).clamp(1.0, 300.0) as usize;
                        for s in 0..=steps {
                            let t = s as f64 / steps as f64;
                            let px = ex + dx * t;
                            let py = ey + dy * t;
                            let dot = if light {
                                [trade_col[0], trade_col[1], trade_col[2], 0.75]
                            } else {
                                trade_col
                            };
                            self.paint
                                .face(cx, rect(px - 0.75, py - 0.75, 1.5, 1.5), dot, 0.75);
                        }
                    }
                    // Exit deal arrow: closing a long is a sell (red down); closing a short is a buy (blue up).
                    let exit_col = if m.long { sell_col } else { buy_col };
                    self.draw_history_arrow(cx, xx, xy, !m.long, exit_col, light);
                }
            }
            // Entry deal arrow: opening a long is a buy (blue up); opening a short is a sell (red down).
            self.draw_history_arrow(cx, ex, ey, m.long, trade_col, light);
        }
        cx.pop_clip_rect();
    }

    pub fn set_trade_levels(&mut self, cx: &mut Cx, mut levels: Vec<TradeLevel>, currency: &str) {
        // The account's prices are the chart's shown ones: with an offset on the symbol the
        // line sits where its label says, under the candles that were moved by it.
        let offset = self.decimals_shown().1;
        for level in &mut levels {
            level.price -= offset;
            level.entry -= offset;
        }
        if self.levels != levels || self.levels_currency != currency {
            self.levels = levels;
            self.levels_currency = currency.to_string();
            if self
                .level_drag
                .is_some_and(|drag| drag.index >= self.levels.len())
            {
                self.level_drag = None;
            }
            self.redraw(cx);
        }
    }

    /// Whether a trade line (or its label) is under `at`.
    pub fn hits_level(&self, at: Vec2d) -> bool {
        self.level_at(at).is_some()
    }

    /// The horizontal trade level line (or its label) under the pointer.
    pub(super) fn level_at(&self, point: Vec2d) -> Option<(usize, LevelAction)> {
        for spot in self.level_spots.iter().rev() {
            if spot.cluster.contains(point) {
                return Some((spot.index, LevelAction::Cluster));
            }
        }
        for spot in self.level_spots.iter().rev() {
            if spot.confirm.contains(point) {
                return Some((spot.index, LevelAction::Confirm));
            }
            if spot.close.contains(point) {
                return Some((spot.index, LevelAction::Close));
            }
            if spot.cluster.contains(point) {
                return Some((spot.index, LevelAction::Cluster));
            }
            if spot.label.contains(point) {
                return Some((spot.index, LevelAction::Drag));
            }
        }
        self.level_spots
            .iter()
            .filter(|s| s.band.contains(point))
            .min_by(|a, b| {
                (point.y - a.band.pos.y - 7.0)
                    .abs()
                    .total_cmp(&(point.y - b.band.pos.y - 7.0).abs())
            })
            .map(|s| (s.index, LevelAction::Drag))
    }

    pub(super) fn tap_level_action(
        &mut self,
        cx: &mut Cx,
        index: usize,
        action: LevelAction,
        at: Vec2d,
    ) {
        let Some(level) = self.levels.get(index) else {
            return;
        };
        if action == LevelAction::Cluster {
            let Some(scale) = self.scale() else {
                return;
            };
            let y = scale.y_of(level.price);
            let entries = self
                .levels
                .iter()
                .filter(|l| (scale.y_of(l.price) - y).abs() < 18.0)
                .cloned()
                .collect();
            self.hand_over_pointer(cx);
            cx.widget_action(self.uid, ChartAction::LevelCluster(at, entries));
        } else if action == LevelAction::Close {
            // On the entry it closes the trade; on any other level it takes that level away.
            let own = matches!(level.field, LevelField::Entry | LevelField::Price);
            let field = match (own, level.order) {
                (false, _) => level.field,
                (true, true) => LevelField::Price,
                (true, false) => LevelField::Entry,
            };
            cx.widget_action(
                self.uid,
                ChartAction::TradeLevel(LevelMove {
                    ticket: level.ticket,
                    order: level.order,
                    field,
                    partial_id: (!own).then(|| level.partial_id.clone()).flatten(),
                    price: None,
                    draft: false,
                    focus: None,
                    remove: !own,
                }),
            );
        } else {
            cx.widget_action(
                self.uid,
                ChartAction::TradeLevel(LevelMove {
                    ticket: level.ticket,
                    order: level.order,
                    field: LevelField::Confirm,
                    partial_id: level.partial_id.clone(),
                    price: Some(level.price + self.decimals_shown().1),
                    draft: true,
                    focus: None,
                    remove: false,
                }),
            );
        }
    }

    pub(super) fn begin_level_drag(&mut self, index: usize, start_y: f64) {
        let Some(level) = self.levels.get(index) else {
            return;
        };
        self.level_drag = Some(LevelDrag {
            index,
            price: level.price,
            start_y,
            moved: false,
            explicit: None,
        });
    }

    /// Where a drag is: the price at that height, on the symbol's decimals.
    /// How far into the band at the top (positive) or bottom (negative) edge `y` is, 0 to 1.
    pub(super) fn near_edge(&self, y: f64) -> f64 {
        const BAND: f64 = 36.0;
        let y = y - self.plot.pos.y;
        let height = self.plot.size.y;
        if height <= BAND * 3.0 {
            return 0.0;
        }
        if y < BAND {
            ((BAND - y) / BAND).clamp(0.05, 1.0)
        } else if y > height - BAND {
            -((y - (height - BAND)) / BAND).clamp(0.05, 1.0)
        } else {
            0.0
        }
    }

    /// Moves the prices toward the edge the pointer holds; false when it is not at one.
    pub(super) fn scroll_at_edge(&mut self, y: f64, seconds: f64) -> bool {
        let push = self.near_edge(y);
        let Some(scale) = self.scale().filter(|_| push != 0.0) else {
            return false;
        };
        let span = scale.top - scale.bottom;
        // Up to about half a screen a second, faster the closer to the edge.
        let shift = span * 0.55 * push * push.abs().sqrt() * seconds.max(0.0);
        self.prices = Some((scale.top + shift, scale.bottom + shift));
        true
    }

    pub(super) fn drag_level(&mut self, y: f64) {
        let (Some(scale), Some(drag)) = (self.scale(), self.level_drag.as_mut()) else {
            return;
        };
        if !drag.moved && (y - drag.start_y).abs() < DRAG_THRESHOLD_PX {
            return;
        }
        drag.moved = true;
        let price = scale.price_at(y - self.plot.pos.y);
        let digits = self.digits.unwrap_or(2) as i32;
        let unit = 10f64.powi(digits);
        drag.price = (price * unit).round() / unit;
    }

    /// A dragged entry becomes a take profit on the side of profit, a stop loss on the other.
    fn dragged_field(level: &TradeLevel, drag: LevelDrag) -> LevelField {
        if let Some(explicit) = drag.explicit {
            return explicit;
        }
        if level.field != LevelField::Entry {
            return level.field;
        }
        let profit = (drag.price > level.entry) == level.long;
        if profit {
            LevelField::TakeProfit
        } else {
            LevelField::StopLoss
        }
    }

    pub(super) fn finish_level(&mut self, cx: &mut Cx) {
        let Some(drag) = self.level_drag.take() else {
            return;
        };
        let Some(level) = self.levels.get(drag.index) else {
            return;
        };
        if !drag.moved {
            // A tap/click on any trade level line opens the bottom MT5/Exness quick-edit sheet.
            let moved = LevelMove {
                ticket: level.ticket,
                order: level.order,
                field: LevelField::Edit,
                partial_id: level.partial_id.clone(),
                price: Some(level.price + self.decimals_shown().1),
                draft: level.draft,
                focus: Some(level.field),
                remove: false,
            };
            cx.widget_action(self.uid, ChartAction::TradeLevel(moved));
            return;
        }
        if (drag.price - level.price).abs() < 1e-12 {
            return;
        }
        let field = Self::dragged_field(level, drag);
        let partial_id = if drag.explicit == Some(LevelField::PartialTp) {
            None
        } else {
            level.partial_id.clone()
        };
        let moved = LevelMove {
            ticket: level.ticket,
            order: level.order,
            field,
            partial_id,
            price: Some(drag.price + self.decimals_shown().1),
            draft: true,
            focus: None,
            remove: false,
        };
        cx.widget_action(self.uid, ChartAction::TradeLevel(moved));
    }

    fn paint_trade_tag(
        &mut self,
        cx: &mut Cx2d,
        words: &str,
        y: f64,
        colour: Rgba,
        draft: bool,
        closable: bool,
    ) {
        let weight = if draft {
            Weight::Semibold
        } else {
            Weight::Medium
        };
        let wide = self.paint.measure(cx, words, 9.5, weight).x.ceil()
            + 12.0
            + if draft { 20.0 } else { 0.0 }
            + if closable { CLOSE_WIDTH } else { 0.0 };
        let tag = rect(self.plot.pos.x + LABEL_LEFT, y, wide, LABEL_HEIGHT);
        let wide = wide - if closable { CLOSE_WIDTH } else { 0.0 };
        self.paint.bordered(
            cx,
            tag,
            alpha(self.palette.surface, 0.92),
            3.0,
            (
                alpha(colour, if draft { 0.95 } else { 0.55 }),
                if draft { 1.0 } else { 0.8 },
            ),
        );
        self.paint.face(
            cx,
            rect(tag.pos.x, tag.pos.y + 3.0, 2.5, LABEL_HEIGHT - 6.0),
            colour,
            1.0,
        );
        if closable {
            // The × at the end, behind a thin divider, as on other platforms.
            let x = tag.pos.x + wide;
            self.paint.face(
                cx,
                rect(x, y + 3.0, 1.0, LABEL_HEIGHT - 6.0),
                alpha(colour, 0.35),
                0.0,
            );
            self.paint.icon(
                cx,
                Icon::Close,
                rect(x + (CLOSE_WIDTH - 10.0) * 0.5, y + 3.5, 10.0, 10.0),
                1.6,
                colour,
            );
        }
        let text = rect(tag.pos.x + 6.0, tag.pos.y, wide - 12.0, LABEL_HEIGHT);
        if !draft {
            if let Some((id, rest)) = words.split_once(' ').filter(|(id, _)| id.starts_with('#')) {
                let id_width = self
                    .paint
                    .measure(cx, &format!("{id} "), 9.5, Weight::Semibold)
                    .x;
                self.paint
                    .text(cx, id, text, 0.0, (9.5, Weight::Semibold, colour));
                self.paint.text(
                    cx,
                    rest,
                    rect(
                        text.pos.x + id_width,
                        y,
                        text.size.x - id_width,
                        LABEL_HEIGHT,
                    ),
                    0.0,
                    (9.5, weight, self.palette.foreground),
                );
                return;
            }
        }
        self.paint.text(cx, words, text, 0.0, (9.5, weight, colour));
        if draft {
            self.paint.icon(
                cx,
                Icon::Check,
                rect(tag.pos.x + wide - 17.0, y + 3.0, 12.0, 12.0),
                1.5,
                colour,
            );
        }
    }

    pub(super) fn paint_trade_levels(&mut self, cx: &mut Cx2d, scale: &PriceScale) {
        self.level_spots.clear();
        if self.levels.is_empty() {
            return;
        }
        let Some(look) = self.look.clone() else {
            return;
        };
        if !look.trade_levels.show {
            return;
        }
        let plot = self.plot;
        let palette = self.palette;
        let levels = self.levels.clone();
        let drag = self.level_drag;
        let ctx = TradeLevelsCtx {
            plot,
            palette,
            look: &look,
            scale,
            levels: &levels,
            drag,
        };

        let (visible, draft_preview) = self.collect_visible_levels(&ctx);
        self.paint_trade_zones(cx, &ctx);

        // Pass 1: draw all horizontal level lines underneath the pills.
        let tl = look.trade_levels;
        for (_, _level, _, _, y, colour) in &visible {
            let line = LineLook {
                shown: true,
                colour: None,
                width: tl.width,
                dashes: tl.dashes,
            };
            self.rule(cx, &line, false, *y, *colour);
        }
        if let Some((_, py, col, _)) = &draft_preview {
            let line = LineLook {
                shown: true,
                colour: None,
                width: tl.width,
                dashes: tl.dashes,
            };
            self.rule(cx, &line, false, *py, *col);
        }
        // Separate draw layer so opaque pills always paint cleanly over the lines.
        self.paint.layer(cx);

        let mut used_ys: Vec<f64> = Vec::new();
        self.paint_trade_level_tags(cx, &ctx, visible, &mut used_ys);
        if let Some(preview) = draft_preview {
            self.paint_draft_preview(cx, &ctx, preview, &used_ys);
        }
        self.paint.layer(cx);
    }

    /// Collects trade levels currently inside the plot and any active entry-drag draft preview.
    fn collect_visible_levels<'a>(
        &self,
        ctx: &TradeLevelsCtx<'a>,
    ) -> (Vec<VisibleLevel<'a>>, Option<DraftPreview>) {
        let mut visible = Vec::new();
        let mut draft_preview: Option<(f64, f64, Rgba, String)> = None;
        for (index, level) in ctx.levels.iter().enumerate() {
            let dragged = ctx.drag.filter(|one| one.index == index);
            let is_draft_from_entry =
                dragged.is_some_and(|d| d.explicit.is_some() || level.field == LevelField::Entry);
            let price = if is_draft_from_entry {
                level.price
            } else {
                dragged.map_or(level.price, |one| one.price)
            };
            let y = ctx.plot.pos.y + ctx.scale.y_of(price);
            if y >= ctx.plot.pos.y - LABEL_HEIGHT
                && y <= ctx.plot.pos.y + ctx.plot.size.y + LABEL_HEIGHT
            {
                visible.push((index, level, dragged, price, y, level.colour));
            }
            if let Some(d) = dragged.filter(|_| is_draft_from_entry) {
                let field = Self::dragged_field(level, d);
                let py = ctx.plot.pos.y + ctx.scale.y_of(d.price);
                if py >= ctx.plot.pos.y - LABEL_HEIGHT
                    && py <= ctx.plot.pos.y + ctx.plot.size.y + LABEL_HEIGHT
                {
                    let (name, col) = match field {
                        LevelField::StopLoss => ("SL", ctx.palette.down),
                        LevelField::TakeProfit => ("TP", ctx.palette.up),
                        LevelField::PartialTp => ("+TP", ctx.palette.up),
                        LevelField::BreakEven if self.locale == crate::i18n::Locale::Vi => {
                            ("Mốc BE", ctx.palette.accent)
                        }
                        LevelField::BreakEven => ("BE target", ctx.palette.accent),
                        _ => ("Entry", level.colour),
                    };
                    let id = level.title.split_whitespace().next().unwrap_or("");
                    let mut caption = format!("{id} {name} {}", self.price_text(ctx.look, d.price));
                    if level.per_price > 0.0
                        && matches!(
                            field,
                            LevelField::StopLoss | LevelField::TakeProfit | LevelField::PartialTp
                        )
                    {
                        let sign = if level.long { 1.0 } else { -1.0 };
                        let money = (d.price - level.entry) * sign * level.per_price;
                        caption += &format!(" · {money:+.2} {}", self.levels_currency);
                    }
                    draft_preview = Some((d.price, py, col, caption));
                }
            }
        }
        (visible, draft_preview)
    }

    /// Shades the risk/reward stretch between entry and any actively dragged or draft level.
    fn paint_trade_zones(&mut self, cx: &mut Cx2d, ctx: &TradeLevelsCtx<'_>) {
        // While a level is changed, the stretch between the entry and it is shaded, so the risk or
        // the reward shows at a glance: red toward a loss, green toward a profit.
        let mut zones: Vec<(f64, f64, Rgba)> = Vec::new();
        for (index, level) in ctx.levels.iter().enumerate() {
            let dragged = ctx.drag.filter(|one| one.index == index && one.moved);
            let changing = level.draft || dragged.is_some();
            if !changing || level.entry <= 0.0 {
                continue;
            }
            let (price, field) = match dragged {
                Some(d) => (d.price, Self::dragged_field(level, d)),
                None => (level.price, level.field),
            };
            if matches!(
                field,
                LevelField::Entry | LevelField::Price | LevelField::Edit
            ) {
                continue;
            }
            let sign = if level.long { 1.0 } else { -1.0 };
            let colour = match field {
                LevelField::BreakEven => ctx.palette.accent,
                _ if (price - level.entry) * sign >= 0.0 => ctx.palette.up,
                _ => ctx.palette.down,
            };
            zones.push((level.entry, price, colour));
        }
        for (entry, price, colour) in zones {
            let (a, b) = (ctx.scale.y_of(entry), ctx.scale.y_of(price));
            let top = a.min(b).max(0.0);
            let bottom = a.max(b).min(ctx.plot.size.y);
            if bottom > top {
                let band = rect(
                    ctx.plot.pos.x,
                    ctx.plot.pos.y + top,
                    ctx.plot.size.x,
                    bottom - top,
                );
                self.paint.face(cx, band, alpha(colour, 0.12), 0.0);
            }
        }
    }

    /// Paints axis price tags, stacked inline level labels, hit spots, and cluster chips.
    fn paint_trade_level_tags(
        &mut self,
        cx: &mut Cx2d,
        ctx: &TradeLevelsCtx<'_>,
        visible: Vec<VisibleLevel<'_>>,
        used_ys: &mut Vec<f64>,
    ) {
        // Pass 2: draw axis price tags and clean MT5-style inline text above each line.
        // The entire horizontal line (`y ± LINE_HIT_HALF`) is draggable/tappable (just like MT5).
        let wide_window = cx.current_pass_size().x >= zt_ui::tokens::PHONE_WIDTH;
        // Each stack of tags: the line of its first tag and how many it holds.
        let mut stacks: Vec<(f64, usize)> = Vec::new();
        let mut cluster_chips: Vec<(Rect, usize, Rgba)> = Vec::new();
        for (index, level, dragged, price, y, colour) in visible {
            let text = self.price_text(ctx.look, price);
            let size = ctx.look.price_tag_size;
            let wide = self
                .paint
                .measure(cx, &text, size, Weight::Regular)
                .x
                .ceil()
                + 10.0;
            let tall = size + 7.0;
            let axis = rect(
                ctx.plot.pos.x + ctx.plot.size.x + 1.0,
                y - tall * 0.5,
                wide,
                tall,
            );
            self.paint.face(cx, axis, colour, 2.0);
            self.paint
                .text(cx, &text, axis, 0.5, (size, Weight::Regular, WHITE));

            let is_dragging_this = dragged.is_some_and(|d| d.moved);
            let mut words = if level.draft {
                format!("{} {}", level.title, self.price_text(ctx.look, price))
            } else {
                level.title.clone()
            };
            if let Some(d) = dragged.filter(|d| d.moved && level.field != LevelField::Entry) {
                let field = Self::dragged_field(level, d);
                let name = match field {
                    LevelField::StopLoss => "SL",
                    LevelField::TakeProfit => "TP",
                    LevelField::BreakEven => "BE",
                    LevelField::PartialTp => "TP1",
                    _ => "Entry",
                };
                let id = level.title.split_whitespace().next().unwrap_or("");
                words = format!("{id} {name} {}", self.price_text(ctx.look, d.price));
                if level.per_price > 0.0
                    && matches!(
                        field,
                        LevelField::StopLoss | LevelField::TakeProfit | LevelField::PartialTp
                    )
                {
                    let sign = if level.long { 1.0 } else { -1.0 };
                    let money = (d.price - level.entry) * sign * level.per_price;
                    words += &format!(" · {money:+.2} {}", self.levels_currency);
                }
            }

            // The first tag of a place sits centred on its line; the ones after it stack up
            // and to the right behind it, like folders.
            // Counted against the stack's first line, so every tag after it steps by the same
            // amount however the prices inside the stack spread.
            let (base, nearby) = match stacks
                .iter_mut()
                .find(|(first, _)| (*first - y).abs() < 18.0)
            {
                Some((first, count)) => {
                    *count += 1;
                    (*first, *count - 1)
                }
                None => {
                    stacks.push((y, 1));
                    (y, 0)
                }
            };
            used_ys.push(y);
            // A deep stack shows its first few tags; the rest wait behind its "▾ N" chip,
            // with their lines still there to drag.
            if nearby >= MAX_STACK_SHOWN && !level.draft && !is_dragging_this {
                let band = rect(
                    ctx.plot.pos.x,
                    y - LINE_HIT_HALF,
                    ctx.plot.size.x,
                    LINE_HIT_HALF * 2.0,
                );
                self.level_spots.push(LevelSpot {
                    label: Rect::default(),
                    band,
                    confirm: Rect::default(),
                    cluster: Rect::default(),
                    close: Rect::default(),
                    index,
                });
                continue;
            }
            let steps = nearby.min(MAX_STACK_SHOWN - 1) as f64;
            let text_y = base - LABEL_HEIGHT * 0.5 - steps * 5.0;
            let clustered = ctx
                .levels
                .iter()
                .filter(|l| (ctx.scale.y_of(l.price) - ctx.scale.y_of(price)).abs() < 18.0)
                .count()
                >= 2
                || nearby > 0;
            let step_x = steps * 9.0 + if clustered { 38.0 } else { 0.0 };
            let old_left = self.plot.pos.x;
            self.plot.pos.x += step_x;
            // A quick × on the position's (or order's) own line; phones are too small for it.
            let closable = wide_window && !level.draft && !is_dragging_this;
            self.paint_trade_tag(
                cx,
                &words,
                text_y,
                colour,
                level.draft || is_dragging_this,
                closable,
            );
            self.plot.pos.x = old_left;
            let weight = if level.draft || is_dragging_this {
                Weight::Semibold
            } else {
                Weight::Medium
            };
            let width = self.paint.measure(cx, &words, 9.5, weight).x.ceil()
                + 12.0
                + if level.draft { 20.0 } else { 0.0 }
                + if closable { CLOSE_WIDTH } else { 0.0 };
            let label = rect(
                ctx.plot.pos.x + LABEL_LEFT + step_x,
                text_y,
                width,
                LABEL_HEIGHT,
            );
            let confirm = if level.draft {
                rect(label.pos.x + width - 20.0, text_y, 20.0, LABEL_HEIGHT)
            } else {
                Rect::default()
            };
            let close = match closable {
                true => rect(
                    label.pos.x + width - CLOSE_WIDTH,
                    text_y,
                    CLOSE_WIDTH,
                    LABEL_HEIGHT,
                ),
                false => Rect::default(),
            };
            let cluster_count = ctx
                .levels
                .iter()
                .filter(|l| (ctx.scale.y_of(l.price) - ctx.scale.y_of(price)).abs() < 18.0)
                .count();
            let already_chipped = cluster_chips
                .iter()
                .any(|(r, _, _)| (r.pos.y + LABEL_HEIGHT * 0.5 - y).abs() < 18.0);
            let cluster = if !already_chipped && cluster_count >= 2 {
                let chip = rect(
                    ctx.plot.pos.x + LABEL_LEFT,
                    y - LABEL_HEIGHT * 0.5,
                    32.0,
                    LABEL_HEIGHT,
                );
                cluster_chips.push((chip, cluster_count, colour));
                chip
            } else {
                Rect::default()
            };
            let hit_band = rect(
                ctx.plot.pos.x,
                y - LINE_HIT_HALF,
                ctx.plot.size.x,
                LINE_HIT_HALF * 2.0,
            );
            self.level_spots.push(LevelSpot {
                label,
                band: hit_band,
                confirm,
                cluster,
                close,
                index,
            });
        }
        // Paint cluster selector chips on a top layer so trade level labels never cover them.
        if !cluster_chips.is_empty() {
            self.paint.layer(cx);
            for (chip, count, colour) in cluster_chips {
                self.paint
                    .bordered(cx, chip, ctx.palette.surface, 3.0, (colour, 0.9));
                self.paint.text(
                    cx,
                    &format!("\u{25be} {count}"),
                    chip,
                    0.5,
                    (9.5, Weight::Semibold, colour),
                );
            }
        }
    }

    /// Paints the axis price tag and stacked inline label for an entry-dragged draft preview.
    fn paint_draft_preview(
        &mut self,
        cx: &mut Cx2d,
        ctx: &TradeLevelsCtx<'_>,
        preview: DraftPreview,
        used_ys: &[f64],
    ) {
        let (price, py, col, caption) = preview;
        let text = self.price_text(ctx.look, price);
        let size = ctx.look.price_tag_size;
        let wide = self
            .paint
            .measure(cx, &text, size, Weight::Regular)
            .x
            .ceil()
            + 10.0;
        let tall = size + 7.0;
        let axis = rect(
            ctx.plot.pos.x + ctx.plot.size.x + 1.0,
            py - tall * 0.5,
            wide,
            tall,
        );
        self.paint.face(cx, axis, col, 2.0);
        self.paint
            .text(cx, &text, axis, 0.5, (size, Weight::Regular, WHITE));

        let mut tops: Vec<f64> = used_ys.iter().map(|y| y - LABEL_HEIGHT * 0.5).collect();
        let text_y = stacked_tag_y(py, &mut tops);
        self.paint_trade_tag(cx, &caption, text_y, col, true, false);
    }
}

type VisibleLevel<'a> = (usize, &'a TradeLevel, Option<LevelDrag>, f64, f64, Rgba);
type DraftPreview = (f64, f64, Rgba, String);

struct TradeLevelsCtx<'a> {
    plot: Rect,
    palette: zt_ui::tokens::Palette,
    look: &'a zt_application::chart_settings::Look,
    scale: &'a PriceScale,
    levels: &'a [TradeLevel],
    drag: Option<LevelDrag>,
}

/// Tags of one place shown at most, stepping up and right behind the first.
const MAX_STACK_SHOWN: usize = 5;

/// Reserve the whole tag height, including drafts, before painting any tag.
fn stacked_tag_y(line_y: f64, used: &mut Vec<f64>) -> f64 {
    let mut y = line_y - LABEL_HEIGHT * 0.5;
    while used.iter().any(|old| (old - y).abs() < LABEL_HEIGHT + 1.0) {
        y -= LABEL_HEIGHT + 1.0;
    }
    used.push(y);
    y
}

#[cfg(test)]
mod tag_tests {
    use super::*;

    #[test]
    fn crowded_live_and_draft_tags_reserve_their_full_height() {
        let mut used = Vec::new();
        for y in [100.0, 100.0, 101.0, 99.0, 100.0] {
            stacked_tag_y(y, &mut used);
        }
        for (i, y) in used.iter().enumerate() {
            assert!(used[i + 1..]
                .iter()
                .all(|other| (y - other).abs() >= LABEL_HEIGHT + 1.0));
        }
    }
}
