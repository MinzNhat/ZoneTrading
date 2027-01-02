use super::{theme_colour, CandleChart, AXIS_TEXT, ZONE_WIDTH};

/// How fast the eased price range catches up during a wheel zoom, in seconds.
const SCALE_EASE: f64 = 0.035;
use crate::i18n::Message;
use makepad_widgets::*;
use std::ops::Range;
use zt_application::chart_settings::Key;
use zt_application::chart_settings::Look;
use zt_core::layout::viewport::PriceScale;
use zt_core::market::Candle;
use zt_core::market::ChartKind;
use zt_core::market::UtcSeconds;
use zt_core::time::clock::CivilTime;
use zt_core::time::time_zone::offset;
use zt_studies::market::bubbles::{bubbles, diameter};
use zt_ui::tokens::{rgb, Rgba};

/// Least room from one price to the next.
const PRICE_GAP: f64 = 14.0;
/// Least room from one time label to the next.
const LABEL_GAP: f64 = 84.0;
/// How strong the tint under an area's line is at its top.
const TINT: f32 = 0.4;

pub(super) fn color(value: Rgba) -> Vec4f {
    vec4(value[0], value[1], value[2], value[3])
}

fn area(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        pos: dvec2(x, y),
        size: dvec2(width, height),
    }
}

/// Places lines and candles on whole screen pixels. A logical pixel is 1.25 or 1.5 of them on
/// many Windows screens, and anything between two pixels is drawn blurred and too thick.
#[derive(Clone, Copy)]
pub(super) struct Pixels {
    pub size: f64,
    /// Exactly one physical pixel, with both edges snapped to that pixel grid.
    line: f64,
    /// A screen recording on Android keeps colour per 2x2 pixels, so a line one pixel
    /// wide comes out grey. Like the drawing tools' smoothed lines, candle lines then get
    /// a faint second pixel: still thin on screen, coloured in a video.
    pub halo: bool,
}

impl Pixels {
    pub fn new(cx: &Cx2d) -> Self {
        let scale = cx.current_dpi_factor().max(1.0);
        Self {
            size: 1.0 / scale,
            line: 1.0 / scale,
            halo: cfg!(target_os = "android") && scale >= 2.0,
        }
    }

    pub fn snap(self, value: f64) -> f64 {
        (value / self.size).round() * self.size
    }

    pub fn across(self, x: f64, y: f64, width: f64) -> Rect {
        area(x, self.snap(y - self.line * 0.5), width, self.line)
    }

    pub fn down(self, x: f64, y: f64, height: f64) -> Rect {
        area(self.snap(x - self.line * 0.5), y, self.line, height)
    }
}

/// The settings as colours, worked out once per frame.
pub(super) struct Style {
    pub look: Look,
    pub(super) ground: Rgba,
    /// Up, down.
    body: [Rgba; 2],
    pub border: [Rgba; 2],
    wick: [Rgba; 2],
    /// Up and down for volume and the price label: the borders the user chose, else green and
    /// red, so the light theme's black-and-white candles keep coloured volume.
    pub direction: [Rgba; 2],
}

impl CandleChart {
    fn style(&self, look: Look) -> Style {
        let ground = look.background.map(rgb);
        let pick = |own: Option<u32>, key| {
            own.map(rgb)
                .unwrap_or_else(|| theme_colour(key, &self.palette, ground))
        };
        let pair = |own: [Option<u32>; 2], up, down| [pick(own[0], up), pick(own[1], down)];
        let border = pair(look.border, Key::UpBorder, Key::DownBorder);
        let mut body = pair(look.body, Key::UpBody, Key::DownBody);
        if !look.show_body && look.show_border {
            // Hollow candles: the border and the wick only.
            body = [[0.0; 4]; 2];
        }
        if !look.show_border {
            // A hollow candle without a border could not be seen.
            for side in 0..2 {
                body[side] = look.body[side].map_or(border[side], rgb);
            }
        }
        Style {
            ground: pick(look.background, Key::Background),
            body,
            border,
            wick: pair(look.wick, Key::UpWick, Key::DownWick),
            direction: [
                look.border[0].map_or(self.palette.up, rgb),
                look.border[1].map_or(self.palette.down, rgb),
            ],
            look,
        }
    }

    pub(super) fn price_text(&self, look: &Look, price: f64) -> String {
        let decimals = look
            .decimals
            .or(self.digits)
            .unwrap_or_else(|| decimals_of(price));
        format!("{:.decimals$}", price + look.price_offset)
    }

    /// What is drawn as candles: the real ones, or their averages.
    pub(super) fn shown(&self) -> &[Candle] {
        match self.kind {
            ChartKind::HeikinAshi => &self.smoothed,
            _ => &self.candles,
        }
    }

    /// The range the person dragged the axis to, or the one that fits the candles
    /// (and in `ChartKind::Heatmap`, auto-fits tightly to the live resting order-book
    /// range so the heatmap always fills 100% of the vertical Y-axis).
    pub(super) fn scale(&self) -> Option<PriceScale> {
        let height = self.plot.size.y;
        if let Some((top, bottom)) = self.prices.filter(|_| height > 0.0) {
            return Some(PriceScale {
                top,
                bottom,
                height,
            });
        }
        if self.kind == ChartKind::Heatmap && height > 0.0 {
            let max_time = self
                .replay
                .is_some()
                .then(|| self.shown().last().map(|c| c.time.value()))
                .flatten();
            if let Some(snap) = self.heatmap.iter(max_time).last() {
                if let (Some(first), Some(last)) = (snap.bins.first(), snap.bins.last()) {
                    let mid = self
                        .shown()
                        .last()
                        .map(|c| c.close)
                        .unwrap_or((first.price + last.price) * 0.5);
                    // Clamp extreme far-out WebSocket spoof orders so candles remain crisp
                    // while real order-book depth fills 100% of the vertical Y-axis.
                    let max_band = mid * 0.025;
                    let lo = first.price.max(mid - max_band);
                    let hi = last.price.min(mid + max_band);
                    let span = hi - lo;
                    if span > 0.0 {
                        let inset = span * 0.02;
                        return Some(PriceScale {
                            top: hi - inset,
                            bottom: lo + inset,
                            height,
                        });
                    }
                }
            }
        }
        if let Some((top, bottom, _)) = self.eased_scale.filter(|_| self.scale_easing) {
            return Some(PriceScale {
                top,
                bottom,
                height,
            });
        }
        self.fitted_scale()
    }

    /// The range that fits the visible candles and the lines over them.
    fn fitted_scale(&self) -> Option<PriceScale> {
        let visible = self.view.visible(self.candles.len());
        // The highest candle stays clear of the corners.
        let covered = self.corners[0].max(self.corners[1]) + 8.0;
        let lines = self.studies.over(visible.clone());
        PriceScale::fit_with(self.shown().get(visible)?, lines, self.plot.size.y, covered)
    }

    /// Once a frame, before painting: during a wheel zoom the fitted range glides to where the
    /// candles now fit instead of jumping each time a bar comes into or leaves the view.
    pub(super) fn settle_scale(&mut self, cx: &mut Cx2d) {
        let auto = self.prices.is_none() && self.kind != ChartKind::Heatmap;
        let target = self.fitted_scale().filter(|_| auto);
        let (Some(target), true) = (target, self.scale_easing) else {
            self.scale_easing = false;
            self.eased_scale = target.map(|fit| (fit.top, fit.bottom, Cx::time_now()));
            return;
        };
        let now = Cx::time_now();
        let (top, bottom) = match self.eased_scale {
            Some((top, bottom, last)) => {
                let share = 1.0 - (-(now - last).clamp(0.0, 0.1) / SCALE_EASE).exp();
                (
                    top + (target.top - top) * share,
                    bottom + (target.bottom - bottom) * share,
                )
            }
            None => (target.top, target.bottom),
        };
        let span = (target.top - target.bottom).abs().max(1e-12);
        let off = ((top - target.top).abs() + (bottom - target.bottom).abs()) / span;
        if off < 1e-3 && self.wheel_zoom.is_none() {
            self.scale_easing = false;
            self.eased_scale = Some((target.top, target.bottom, now));
        } else {
            self.eased_scale = Some((top, bottom, now));
            self.scale_frame = cx.new_next_frame();
        }
    }

    /// The price at a height of the plot, as the axis writes it.
    pub(super) fn price_text_at(&self, y: f64) -> Option<String> {
        let inside = (0.0..=self.plot.size.y).contains(&y);
        let price = self.scale().filter(|_| inside)?.price_at(y);
        Some(self.price_text(self.look.as_ref()?, price))
    }

    pub(super) fn paint(&mut self, cx: &mut Cx2d, rect: Rect) {
        let Some(look) = self.look.clone() else {
            return;
        };
        let style = self.style(look);
        if style.ground != self.palette.background {
            self.draw_bg.color = color(style.ground);
            self.draw_bg.draw_abs(cx, rect);
        }
        let visible = self.view.visible(self.candles.len());
        let Some(scale) = self.scale() else {
            return;
        };
        self.draw_mark.new_draw_call(cx);
        self.paint_backdrop(cx, &style, visible.clone());
        self.paint_grid(cx, &style, &scale, visible.clone());
        if style.look.show_volume {
            self.paint_volume(cx, &style, visible.clone());
        }
        if self.heatmap_active() {
            self.paint_liquidity_heatmap(cx, &style, &scale);
        }
        if self.footprint_active() {
            self.paint_footprint(cx, &style, &scale, visible.clone());
        } else {
            match self.kind {
                ChartKind::Candles
                | ChartKind::HeikinAshi
                | ChartKind::Bubble
                | ChartKind::Heatmap => {
                    self.paint_candles(cx, &style, &scale, visible.clone());
                }
                ChartKind::Footprint => {
                    self.paint_footprint(cx, &style, &scale, visible.clone());
                }
                ChartKind::Bars => self.paint_bars(cx, &style, &scale, visible.clone()),
                ChartKind::Line | ChartKind::Area => {
                    self.paint_line(cx, &style, &scale, visible.clone());
                }
            }
        }
        if self.bubble_active() {
            self.paint_bubbles(cx, &style, &scale, visible);
        }
        self.paint_studies(cx, &scale);
        self.paint_news(cx, &style);
        let tags = self.paint_drawings(cx);
        self.paint_picker(cx);
        self.paint.layer(cx);
        if self.heatmap_active() {
            self.paint_heatmap_dom(cx, &style, &scale);
        }
        self.paint_tags(cx, &tags, &scale);
        self.paint_labels(cx, &style, &scale);
        self.paint_history_markers(cx, &style, &scale);
        if self.footprint_active() {
            self.paint_footprint_window_overlay(cx, &style, &scale);
        }
        self.paint_trade_levels(cx, &scale);
        self.paint_current_price_top(cx, &style, &scale);
        self.paint_panes(cx, &style, rect.size.y);
        // Tables float over the candles and over the indicator panes' plots.
        self.paint_tables(cx);
        self.paint_crosshair_pointer(cx, &style);
        self.paint_mobile_loupe(cx, &style, &scale);
        // Over the panes and their crosshair lines, like the candles' pointer over theirs.
        self.paint_pane_pointer(cx, &style);
        self.paint_ring(cx);
    }

    /// Magnified corner loupe when dragging a drawing anchor on touch / narrow screens.
    fn paint_mobile_loupe(&mut self, cx: &mut Cx2d, style: &Style, scale: &PriceScale) {
        if !(cfg!(target_os = "android") || self.plot.size.x < 520.0) {
            return;
        }
        if !self.board.is_busy() && self.board.tool().is_none() {
            return;
        }
        let Some(point) = self.crosshair else {
            return;
        };
        let plot = self.plot;
        if !plot.contains(point) {
            return;
        }
        let size = 96.0;
        let margin = 10.0;
        // Place the loupe in the upper corner opposite the finger so the thumb never covers it.
        let on_left = point.x > plot.pos.x + plot.size.x * 0.5;
        let lx = if on_left {
            plot.pos.x + margin
        } else {
            plot.pos.x + plot.size.x - size - margin
        };
        let header = self.corners[0].max(self.corners[1]);
        let ly = plot.pos.y
            + if header > 0.0 {
                (header + 8.0).max(40.0)
            } else {
                margin
            };
        let box_rect = rect(lx, ly, size, size);
        let zoom = 2.2;
        let cx_mid = lx + size * 0.5;
        let cy_mid = ly + size * 0.5;

        self.paint.layer(cx);
        let mut bg = style.ground;
        bg[3] = 0.96;
        self.paint
            .outlined(cx, box_rect, bg, 8.0, self.palette.accent);

        cx.push_clip_rect(rect(lx + 1.0, ly + 1.0, size - 2.0, size - 2.0));
        let center_idx = self.view.index_at(point.x - plot.pos.x);
        let half_bars = ((size * 0.5) / (self.view.spacing.max(2.0) * zoom)).ceil() as isize + 2;
        let start = (center_idx.floor() as isize - half_bars).clamp(0, self.shown().len() as isize)
            as usize;
        let end = (center_idx.ceil() as isize + half_bars + 1)
            .clamp(start as isize, self.shown().len() as isize) as usize;
        // A loupe needs only the few bars it can show, never a copy of loaded history.
        let bars = self.shown()[start..end].to_vec();
        let dpi = cx.current_dpi_factor().max(1.0);
        let snap = |v: f64| (v * dpi).round() / dpi;
        let body_w = snap((self.view.spacing * 0.65 * zoom).clamp(2.0, 22.0)).max(2.0);
        let opaque = |mut colour: Rgba| {
            colour[3] = 1.0;
            colour
        };
        for (offset, candle) in bars.iter().enumerate() {
            let idx = start + offset;
            let raw_x = plot.pos.x + self.view.x_of(idx as f64);
            let mx = snap(cx_mid + (raw_x - point.x) * zoom);
            let map_y = |p: f64| cy_mid + (plot.pos.y + scale.y_of(p) - point.y) * zoom;
            let yh = map_y(candle.high);
            let yl = map_y(candle.low);
            let yo = map_y(candle.open);
            let yc = map_y(candle.close);
            let s = usize::from(candle.close < candle.open);
            let wick_col = opaque(style.wick[s]);
            let body_col = opaque(style.body[s]);
            let border_col = opaque(style.border[s]);
            self.paint.face(
                cx,
                rect(
                    snap(mx - 0.5 / dpi),
                    snap(yh),
                    1.0 / dpi,
                    (snap(yl) - snap(yh)).max(1.0 / dpi),
                ),
                wick_col,
                0.0,
            );
            let top = snap(yo.min(yc));
            let h = snap((yo - yc).abs()).max(1.5);
            let body = rect(snap(mx - body_w * 0.5), top, body_w, h);
            candle_box(body, body_col, border_col, 1.0 / dpi, |at, ink| {
                self.paint.face(cx, at, ink, 0.0);
            });
        }
        // Center crosshair inside loupe.
        let ch_col = zt_ui::tokens::alpha(self.palette.accent, 0.85);
        self.paint.face(
            cx,
            rect(lx + 4.0, cy_mid - 0.5, size - 8.0, 1.0),
            ch_col,
            0.0,
        );
        self.paint.face(
            cx,
            rect(cx_mid - 0.5, ly + 4.0, 1.0, size - 8.0),
            ch_col,
            0.0,
        );
        cx.pop_clip_rect();

        // Compact price caption at the bottom of the loupe.
        let p_val = scale.price_at(point.y - plot.pos.y);
        let p_txt = self.price_text(&style.look, p_val);
        let cap = rect(lx + 4.0, ly + size - 16.0, size - 8.0, 14.0);
        self.paint.face(
            cx,
            cap,
            zt_ui::tokens::alpha(self.palette.surface, 0.9),
            3.0,
        );
        self.paint.text(
            cx,
            &p_txt,
            cap,
            0.5,
            (
                9.0,
                zt_ui::components::Weight::Semibold,
                self.palette.foreground,
            ),
        );
    }

    /// The liquidity bubbles of the old app over loaded candles (including older history).
    fn paint_bubbles(
        &mut self,
        cx: &mut Cx2d,
        style: &Style,
        scale: &PriceScale,
        visible: Range<usize>,
    ) {
        let look = style.look.bubble;
        let newest = self.candles.last().map(|one| one.time.value());
        let open = newest.is_some_and(|time| time + self.bar_seconds() > Cx::time_now() as i64);
        let end = self.candles.len() - usize::from(look.confirmed_only && open);
        // Include older loaded history as the user scrolls left; keep at least `look.history` warmup.
        let first = visible.start.saturating_sub(look.history.max(1)).min(end);
        let bars = &self.candles[first..end.max(first)];
        let found = bubbles(bars, &look.rules);
        let in_view: Vec<_> = found
            .iter()
            .filter(|one| {
                let index = first + one.index;
                index + 2 >= visible.start && index <= visible.end + 2
            })
            .collect();
        let skip = in_view.len().saturating_sub(look.most.max(1));
        let plot = self.plot;
        let up_col = look.up_color.map(rgb).unwrap_or(style.wick[0]);
        let down_col = look.down_color.map(rgb).unwrap_or(style.wick[1]);
        let text_size = look.text_size.clamp(8.0, 24.0);
        cx.push_clip_rect(plot);
        self.paint.layer(cx);
        for one in &in_view[skip..] {
            let index = first + one.index;
            let size = diameter(one.normalized * look.sensitivity, look.scale);
            let x = plot.pos.x + self.view.x_of(index as f64);
            let y = plot.pos.y + scale.y_of(one.price);
            let is_down = one.direction != 1;
            let solid = if is_down { down_col } else { up_col };
            let mut ink = solid;
            ink[3] *= look.opacity as f32;
            let place = rect(x - size * 0.5, y - size * 0.5, size, size);
            let mut edge = solid;
            edge[3] *= (look.opacity + 0.2).min(1.0) as f32;
            self.paint.outlined(cx, place, ink, size * 0.5, edge);
            if look.volume {
                let text = compact(one.volume);
                let text_col = if is_down {
                    look.down_text_color.map(rgb).unwrap_or(down_col)
                } else {
                    look.text_color.map(rgb).unwrap_or(up_col)
                };
                let line_h = (text_size + 3.0).max(12.0);
                // Red (down) bubble volume goes ABOVE the bubble; green (up) goes BELOW.
                let label_y = if is_down {
                    y - size * 0.5 - line_h - 3.0
                } else {
                    y + size * 0.5 + 3.0
                };
                let label_rect = rect(x - 44.0, label_y, 88.0, line_h);
                self.paint.text(
                    cx,
                    &text,
                    label_rect,
                    0.5,
                    (text_size, zt_ui::components::Weight::Medium, text_col),
                );
            }
        }
        cx.pop_clip_rect();
        self.draw_mark.new_draw_call(cx);
    }

    /// Economic news markers (and optional vertical dashed lines) from the chart's news settings.
    fn paint_news(&mut self, cx: &mut Cx2d, style: &Style) {
        self.news_hits.clear();
        let cfg = style.look.news;
        if !cfg.show || self.news.is_empty() || self.candles.is_empty() {
            return;
        }
        let currencies = zt_application::panels::currencies_of(&self.symbol_id);
        let bar_secs = self.bar_seconds().max(1);
        let plot = self.plot;
        let first_time = self.candles.first().map_or(0, |c| c.time.value());
        let last_time = self.candles.last().map_or(0, |c| c.time.value());
        let last_idx = self.candles.len().saturating_sub(1) as f64;
        let mut badges: Vec<(f64, Rgba, String, usize)> = Vec::new();
        cx.push_clip_rect(plot);
        for (number, item) in self.news.iter().enumerate() {
            let impact_lower = item.impact.to_lowercase();
            let (keep, which, usual) = if impact_lower.contains("high") {
                (cfg.high, 0, 0xef4444)
            } else if impact_lower.contains("med") {
                (cfg.medium, 1, 0xf59e0b)
            } else {
                (cfg.low, 2, 0x6b7280)
            };
            let colour = rgb(cfg.colours[which].unwrap_or(usual));
            if !keep {
                continue;
            }
            if !currencies.is_empty()
                && !item.country.is_empty()
                && !currencies
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case(&item.country))
            {
                continue;
            }
            let Some(ts) = item.utc_seconds() else {
                continue;
            };
            if ts < first_time - bar_secs * 10 || ts > last_time + bar_secs * 600 {
                continue;
            }
            let now = Cx::time_now() as i64;
            if (ts <= now && !cfg.past) || (ts > now && !cfg.future) {
                continue;
            }
            let idx = if ts <= last_time {
                let pos = self.candles.partition_point(|c| c.time.value() < ts);
                pos.min(self.candles.len().saturating_sub(1)) as f64
            } else {
                last_idx + ((ts - last_time) as f64 / bar_secs as f64)
            };
            let x = plot.pos.x + self.view.x_of(idx);
            if x < plot.pos.x - 16.0 || x > plot.pos.x + plot.size.x + 16.0 {
                continue;
            }
            let tag = item.country.chars().take(3).collect::<String>();
            badges.push((x, colour, tag, number));
        }
        if cfg.show_lines {
            let width = cfg.width.max(0.5);
            let pattern = cfg.dashes.pattern(width);
            let bottom = plot.pos.y + plot.size.y;
            for &(x, colour, _, _) in &badges {
                let mut ink = colour;
                ink[3] = cfg.opacity as f32;
                let x = x - width * 0.5;
                if pattern.is_empty() {
                    self.mark(cx, area(x, plot.pos.y, width, plot.size.y), ink);
                    continue;
                }
                let (mut y, mut step) = (plot.pos.y, 0);
                while y < bottom {
                    let long = pattern[step % pattern.len()];
                    if step % 2 == 0 {
                        self.mark(cx, area(x, y, width, long.min(bottom - y)), ink);
                    }
                    y += long;
                    step += 1;
                }
            }
        }
        if cfg.markers && !badges.is_empty() {
            // Small flat pills over the axis of the times, as in the old app: a dot of the
            // impact and the currency.
            self.paint.layer(cx);
            let palette = self.palette;
            let y = plot.pos.y + plot.size.y - 20.0;
            let weight = zt_ui::components::Weight::Semibold;
            for (x, colour, tag, number) in badges {
                let words = self.paint.measure(cx, &tag, 9.0, weight).x;
                let wide = 4.0 + 6.0 + 3.0 + words + 4.0;
                let pill = area(x - wide * 0.5, y, wide, 16.0);
                self.news_hits.push((pill, number));
                let lit = self
                    .news_lit
                    .is_some_and(|at| (at - (pill.pos.x + pill.size.x * 0.5)).abs() < 1.0)
                    || self
                        .news_open
                        .is_some_and(|at| (at - (pill.pos.x + pill.size.x * 0.5)).abs() < 1.0);
                // Under the pointer it takes the tint of its impact and a full border.
                let (ground, alpha_edge) = match lit {
                    true => (zt_ui::tokens::alpha(colour, 0.18), 1.0),
                    false => (palette.surface, 0.55),
                };
                let mut edge = colour;
                edge[3] = alpha_edge;
                if lit {
                    self.paint.face(cx, pill, palette.surface, 4.0);
                }
                self.paint.outlined(cx, pill, ground, 4.0, edge);
                let dot = area(pill.pos.x + 4.0, y + 5.0, 6.0, 6.0);
                self.paint.face(cx, dot, colour, 3.0);
                let text = area(dot.pos.x + 9.0, y, words + 1.0, 16.0);
                self.paint
                    .text(cx, &tag, text, 0.0, (9.0, weight, palette.foreground));
            }
        }
        cx.pop_clip_rect();
        self.paint_news_card(cx);
        self.draw_mark.new_draw_call(cx);
    }

    /// The card of an opened news pill, as in the old app: every event at that time with its
    /// impact, time and the actual, forecast and previous numbers.
    fn paint_news_card(&mut self, cx: &mut Cx2d) {
        let Some(open) = self.news_open else {
            return;
        };
        let shown: Vec<(Rect, usize)> = self
            .news_hits
            .iter()
            .filter(|(at, _)| (at.pos.x + at.size.x * 0.5 - open).abs() < 1.0)
            .copied()
            .collect();
        let Some(&(pill, _)) = shown.first() else {
            self.news_open = None;
            return;
        };
        let palette = self.palette;
        let (wide, pad, line) = (260.0, 10.0, 15.0);
        let rows_of = |item: &zt_application::panels::News| {
            let numbers = [&item.actual, &item.forecast, &item.previous];
            let numbered = numbers.iter().any(|one| !one.is_empty());
            3.0 + f64::from(u8::from(numbered))
                + f64::from(u8::from(item.title.chars().count() > 38))
        };
        let tall = pad * 2.0
            + shown
                .iter()
                .map(|(_, at)| rows_of(&self.news[*at]) * line)
                .sum::<f64>()
            + (shown.len().saturating_sub(1)) as f64 * 8.0;
        let plot = self.plot;
        let left = (pill.pos.x + pill.size.x * 0.5 - wide * 0.5)
            .clamp(plot.pos.x + 4.0, plot.pos.x + plot.size.x - wide - 4.0);
        let top = (pill.pos.y - tall - 6.0).max(plot.pos.y + 4.0);
        self.paint.layer(cx);
        let card = area(left, top, wide, tall);
        self.paint
            .outlined(cx, card, palette.surface, 6.0, palette.border);
        let bold = zt_ui::components::Weight::Semibold;
        let plain = zt_ui::components::Weight::Regular;
        let mut y = top + pad;
        for (number, (_, at)) in shown.iter().enumerate() {
            if number > 0 {
                let rule = area(left + pad, y - 4.0, wide - pad * 2.0, 1.0);
                self.paint.face(cx, rule, palette.border, 0.0);
            }
            let item = self.news[*at].clone();
            let lower = item.impact.to_lowercase();
            let impact = if lower.contains("high") {
                (self.locale.text(Message::SetNewsHigh), rgb(0xef4444))
            } else if lower.contains("med") {
                (self.locale.text(Message::SetNewsMedium), rgb(0xf59e0b))
            } else {
                (self.locale.text(Message::SetNewsLow), rgb(0x6b7280))
            };
            let dot = area(left + pad, y + 4.0, 7.0, 7.0);
            self.paint.face(cx, dot, impact.1, 3.5);
            let head = format!("{} · {}", item.country, impact.0);
            let at = area(left + pad + 12.0, y, wide - pad * 2.0 - 12.0, line);
            self.paint.text(cx, &head, at, 0.0, (10.0, bold, impact.1));
            y += line;
            // The title on up to two lines, cut between words.
            let mut lines = vec![String::new()];
            for word in item.title.split_whitespace() {
                let last = lines.last_mut().expect("one line");
                if !last.is_empty() && last.chars().count() + word.len() > 38 {
                    lines.push(word.to_string());
                } else {
                    if !last.is_empty() {
                        last.push(' ');
                    }
                    last.push_str(word);
                }
            }
            if lines.len() > 2 {
                lines.truncate(2);
                lines[1].push('…');
            }
            for text in &lines {
                let at = area(left + pad, y, wide - pad * 2.0, line);
                self.paint
                    .text(cx, text, at, 0.0, (11.0, bold, palette.foreground));
                y += line;
            }
            let when = item
                .utc_seconds()
                .and_then(UtcSeconds::new)
                .map(|time| {
                    let ahead = offset(&self.zone, time.value()).unwrap_or_default() * 60;
                    let here = UtcSeconds::new(time.value() + ahead).unwrap_or(time);
                    CivilTime::from_utc(here).label(60)
                })
                .unwrap_or_else(|| item.date.clone());
            let at = area(left + pad, y, wide - pad * 2.0, line);
            self.paint
                .text(cx, &when, at, 0.0, (10.0, plain, palette.muted));
            y += line;
            let numbers = [
                (Message::Actual, &item.actual),
                (Message::Forecast, &item.forecast),
                (Message::Previous, &item.previous),
            ];
            if numbers.iter().any(|(_, one)| !one.is_empty()) {
                let text = numbers
                    .iter()
                    .map(|(name, one)| {
                        let value = if one.is_empty() { "—" } else { one.as_str() };
                        format!("{} {}", self.locale.text(*name), value)
                    })
                    .collect::<Vec<_>>()
                    .join("   ");
                let at = area(left + pad, y, wide - pad * 2.0, line);
                self.paint
                    .text(cx, &text, at, 0.0, (10.0, plain, palette.foreground));
                y += line;
            }
            y += 8.0;
        }
    }

    /// Draws clipped to the plot, so nothing reaches the axes.
    pub(super) fn mark(&mut self, cx: &mut Cx2d, rect: Rect, fill: Rgba) {
        let (min, max) = (self.plot.pos, self.plot.pos + self.plot.size);
        let left = rect.pos.x.max(min.x);
        let top = rect.pos.y.max(min.y);
        let width = (rect.pos.x + rect.size.x).min(max.x) - left;
        let height = (rect.pos.y + rect.size.y).min(max.y) - top;
        if width > 0.0 && height > 0.0 {
            self.draw_mark.color = color(fill);
            self.draw_mark.draw_abs(cx, area(left, top, width, height));
        }
    }

    pub(super) fn bar_seconds(&self) -> i64 {
        self.timeframe.map_or(60, |timeframe| timeframe.seconds())
    }

    /// The time of a bar; to the right of the newest one, the time a candle would have there.
    pub(super) fn time_at(&self, index: i64, ahead: bool) -> Option<UtcSeconds> {
        let last = self.candles.len() as i64 - 1;
        if index <= last {
            let index = usize::try_from(index).ok()?;
            return self.candles.get(index).map(|candle| candle.time);
        }
        let newest = self.candles.last().filter(|_| ahead)?.time.value();
        UtcSeconds::new(newest + (index - last) * self.bar_seconds())
    }

    pub(super) fn time_label(&self, time: UtcSeconds) -> String {
        let bar = self.bar_seconds();
        // A day's candle is a date, not a moment.
        let ahead = match bar {
            86_400.. => 0,
            _ => offset(&self.zone, time.value()).unwrap_or_default() * 60,
        };
        let here = UtcSeconds::new(time.value() + ahead).unwrap_or(time);
        CivilTime::from_utc(here).label(bar)
    }

    fn paint_grid(
        &mut self,
        cx: &mut Cx2d,
        style: &Style,
        scale: &PriceScale,
        visible: Range<usize>,
    ) {
        let plot = self.plot;
        let pixels = Pixels::new(cx);
        let look = &style.look;
        let grid = look.grid.map_or(self.palette.grid, rgb);
        self.draw_text.color = color(look.scale_text.map_or(self.palette.muted, rgb));
        let covered = self.price_label_room(look);
        let last_tag = self.candles.last().map(|last| {
            let y = scale.y_of(last.close);
            (y, (0.0..=plot.size.y).contains(&y))
        });
        let under_tag =
            |y: f64| last_tag.is_some_and(|(tag, shown)| shown && (tag - y).abs() < covered);
        let newest = self.candles.last().map_or(0.0, |last| last.close);
        let decimals = look.decimals.or(self.digits);
        let step = scale.step(PRICE_GAP, decimals.unwrap_or_else(|| decimals_of(newest)));
        let highest = (self.corners[1] + 7.0).max(6.0);
        let mut line = (scale.bottom / step).ceil();
        while line * step < scale.top {
            let y = scale.y_of(line * step);
            if look.show_grid {
                let line = pixels.across(plot.pos.x, plot.pos.y + y, plot.size.x);
                self.mark(cx, line, grid);
            }
            if y > highest && y < plot.size.y - 6.0 && !under_tag(y) {
                let at = dvec2(plot.pos.x + plot.size.x + AXIS_TEXT, plot.pos.y + y - 6.5);
                let label = self.price_text(look, line * step);
                self.draw_text.draw_abs(cx, at, &label);
            }
            line += 1.0;
        }
        // Fixed to time and chosen from the newest candle back, so neither moving the chart nor
        // loading history changes the lines. Sessions with breaks would otherwise crowd them.
        let bar = self.bar_seconds();
        let wanted = (96.0 / self.view.spacing).ceil() as i64;
        let every = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1_000]
            .into_iter()
            .find(|count| *count >= wanted)
            .unwrap_or(2_000);
        let ahead = look.extend_time;
        let part = |index: usize| {
            let time = self.time_at(index as i64, ahead);
            time.map_or(0, |time| time.value().div_euclid(bar * every))
        };
        let apart = (LABEL_GAP / self.view.spacing).ceil() as usize;
        let mut marked = Vec::new();
        let mut right = usize::MAX;
        for index in (visible.start.max(1)..self.candles.len()).rev() {
            if right - index >= apart && part(index) != part(index - 1) {
                right = index;
                marked.push(index);
            }
        }
        let mut shown = visible;
        if ahead {
            // On from there, so the times to come do not move the ones that are there.
            shown.end = shown.end.max(self.view.right.max(0.0).ceil() as usize);
            let mut left = marked.first().copied().unwrap_or(self.candles.len());
            for index in self.candles.len()..shown.end {
                if index >= left + apart && part(index) != part(index - 1) {
                    left = index;
                    marked.push(index);
                }
            }
        }
        for index in marked.into_iter().filter(|index| shown.contains(index)) {
            let Some(time) = self.time_at(index as i64, ahead) else {
                continue;
            };
            let x = self.view.x_of(index as f64);
            let line_x = plot.pos.x + x;
            if look.show_grid {
                let line = pixels.down(line_x, plot.pos.y, plot.size.y);
                self.mark(cx, line, grid);
            }
            if x > 36.0 && x < plot.size.x - 36.0 - ZONE_WIDTH {
                let label = self.time_label(time);
                let at = dvec2(line_x - 27.5, self.time_axis_top() + 6.0);
                self.draw_text.draw_abs(cx, at, &label);
            }
        }
    }

    fn paint_volume(&mut self, cx: &mut Cx2d, style: &Style, visible: Range<usize>) {
        let plot = self.plot;
        let candles = &self.candles[visible.clone()];
        let most = candles.iter().map(|c| c.volume).fold(0.0, f64::max);
        if most <= 0.0 {
            return;
        }
        let pixels = Pixels::new(cx);
        let width = self.body_width(pixels);
        for index in visible {
            let candle = self.candles[index];
            let height = candle.volume / most * plot.size.y * 0.15;
            let mut fill = style.direction[side(&candle)];
            fill[3] = 0.28;
            let left = pixels.snap(plot.pos.x + self.view.x_of(index as f64) - width * 0.5);
            let top = pixels.snap(plot.pos.y + plot.size.y - height);
            self.mark(cx, area(left, top, width, height), fill);
        }
    }

    pub(super) fn paint_candles(
        &mut self,
        cx: &mut Cx2d,
        style: &Style,
        scale: &PriceScale,
        visible: Range<usize>,
    ) {
        let pixels = Pixels::new(cx);
        let width = self.body_width(pixels);
        for index in visible {
            self.paint_candle_at(cx, style, scale, pixels, index, width);
        }
    }

    pub(super) fn paint_candle_at(
        &mut self,
        cx: &mut Cx2d,
        style: &Style,
        scale: &PriceScale,
        pixels: Pixels,
        index: usize,
        width: f64,
    ) {
        let candle = self.shown()[index];
        let plot = self.plot;
        let line = pixels.line;
        // Far out only a line fits, which then stands for the whole candle.
        let thin = width < line * 3.0;
        let side = side(&candle);
        let y = |price: f64| pixels.snap(plot.pos.y + scale.y_of(price));
        let left = pixels.snap(plot.pos.x + self.view.x_of(index as f64) - width * 0.5);
        if style.look.show_wick || thin {
            let (high, low) = (y(candle.high), y(candle.low));
            let middle = left + (width - line) * 0.5;
            let wick = area(middle, high, line, (low - high).max(line));
            self.mark(cx, wick, style.wick[side]);
            if pixels.halo {
                let faint = faint(style.wick[side]);
                self.mark(
                    cx,
                    area(middle + line, high, line, (low - high).max(line)),
                    faint,
                );
            }
        }
        if thin {
            return;
        }
        let top = y(candle.open.max(candle.close));
        let height = (y(candle.open.min(candle.close)) - top).max(line);
        let whole = area(left, top, width, height);
        if !style.look.show_border {
            self.mark(cx, whole, style.body[side]);
            return;
        }
        candle_box(
            whole,
            style.body[side],
            style.border[side],
            line,
            |at, ink| {
                self.mark(cx, at, ink);
            },
        );
        let (w, h) = (whole.size.x, whole.size.y);
        if pixels.halo && w > 4.0 * line && h > 4.0 * line {
            // Inside the border, over the body: the box keeps its size.
            let faint = faint(style.border[side]);
            let (x, y) = (whole.pos.x + line, whole.pos.y + line);
            let (inner_w, inner_h) = (w - 2.0 * line, h - 2.0 * line);
            self.mark(cx, area(x, y, inner_w, line), faint);
            self.mark(cx, area(x, y + inner_h - line, inner_w, line), faint);
            self.mark(cx, area(x, y + line, line, inner_h - 2.0 * line), faint);
            self.mark(
                cx,
                area(x + inner_w - line, y + line, line, inner_h - 2.0 * line),
                faint,
            );
        }
    }

    /// A line from low to high with the open at its left and the close at its right.
    fn paint_bars(
        &mut self,
        cx: &mut Cx2d,
        style: &Style,
        scale: &PriceScale,
        visible: Range<usize>,
    ) {
        let plot = self.plot;
        let pixels = Pixels::new(cx);
        let arm = (self.body_width(pixels) - pixels.line) * 0.5;
        // Thicker than a wick when there is room, as in the old chart.
        let line = match self.view.spacing {
            8.0.. => pixels.snap(pixels.line * 2.0),
            _ => pixels.line,
        };
        for index in visible {
            let candle = self.candles[index];
            let ink = style.border[side(&candle)];
            let y = |price: f64| pixels.snap(plot.pos.y + scale.y_of(price));
            let left = pixels.snap(plot.pos.x + self.view.x_of(index as f64) - line * 0.5);
            let (high, low) = (y(candle.high), y(candle.low));
            self.mark(cx, area(left, high, line, (low - high).max(line)), ink);
            if arm > 0.0 {
                let (open, close) = (y(candle.open), y(candle.close));
                let half = pixels.snap(line * 0.5);
                self.mark(cx, area(left - arm, open - half, arm, line), ink);
                self.mark(cx, area(left + line, close - half, arm, line), ink);
            }
        }
    }

    /// The closes as one line; an area also tints what is under it.
    fn paint_line(
        &mut self,
        cx: &mut Cx2d,
        style: &Style,
        scale: &PriceScale,
        visible: Range<usize>,
    ) {
        let plot = self.plot;
        let own = style.look.chart_line.or(style.look.body[0]);
        let up = own.map_or(self.palette.up, rgb);
        let width = style.look.chart_line_width;
        // One more at each side, so the line reaches the edges.
        let range = visible.start.saturating_sub(1)..(visible.end + 1).min(self.candles.len());
        let points: Vec<Vec2d> = range
            .map(|index| {
                let y = scale.y_of(self.candles[index].close);
                plot.pos + dvec2(self.view.x_of(index as f64), y)
            })
            .collect();
        let floor = plot.pos.y + plot.size.y;
        let highest = points.iter().map(|point| point.y).fold(floor, f64::min);
        let (first, last) = (plot.pos.x, plot.pos.x + plot.size.x);
        let pieces: Vec<(Vec2d, Vec2d)> = points
            .windows(2)
            .filter_map(|pair| within(pair[0], pair[1], first, last))
            .collect();
        if self.kind == ChartKind::Area {
            self.draw_tint.new_draw_call(cx);
            let tint = [up[0], up[1], up[2], TINT];
            for piece in &pieces {
                self.draw_tint.under(cx, *piece, (highest, floor), tint);
            }
        }
        self.draw_line.new_draw_call(cx);
        for (from, to) in pieces {
            self.draw_line.line(cx, from, to, width, up);
        }
        // What follows lies above the line.
        self.draw_mark.new_draw_call(cx);
    }

    /// Whole pixels, and as many left as right of the wick.
    pub(super) fn body_width(&self, pixels: Pixels) -> f64 {
        let wick = (pixels.line / pixels.size).round();
        let sides = ((self.view.spacing * 0.7 / pixels.size - wick) * 0.5).round();
        (wick + sides.max(0.0) * 2.0) * pixels.size
    }
}

/// The part of a piece between two sides of the plot.
fn within(from: Vec2d, to: Vec2d, first: f64, last: f64) -> Option<(Vec2d, Vec2d)> {
    if to.x <= first || from.x >= last || to.x <= from.x {
        return None;
    }
    let at = |x: f64| {
        let part = (x - from.x) / (to.x - from.x);
        dvec2(x, from.y + (to.y - from.y) * part)
    };
    Some((at(from.x.max(first)), at(to.x.min(last))))
}

/// Until the symbol says how many decimals it has.
pub(super) fn decimals_of(price: f64) -> usize {
    match price.abs() {
        size if size >= 10.0 => 2,
        size if size >= 0.1 => 4,
        size if size > 0.0 => 8,
        _ => 2,
    }
}

/// 0 for a rising candle, 1 for a falling one.
pub(super) fn side(candle: &Candle) -> usize {
    usize::from(candle.close < candle.open)
}

/// A volume in few characters, as `Intl.NumberFormat` writes it compactly.
fn compact(value: f64) -> String {
    let (number, unit) = match value {
        one if one >= 1e9 => (one / 1e9, "B"),
        one if one >= 1e6 => (one / 1e6, "M"),
        one if one >= 1e3 => (one / 1e3, "K"),
        one => (one, ""),
    };
    let rounded = (number * 10.0).round() / 10.0;
    format!("{rounded}{unit}")
}

/// Disjoint border/fill regions can use either the chart or loupe paint batch.
/// Half of a line's colour, for its smoothing pixel.
fn faint(ink: Rgba) -> Rgba {
    [ink[0], ink[1], ink[2], ink[3] * 0.45]
}

fn candle_box(at: Rect, body: Rgba, border: Rgba, line: f64, mut draw: impl FnMut(Rect, Rgba)) {
    let (x, y, w, h) = (at.pos.x, at.pos.y, at.size.x, at.size.y);
    if w <= 2.0 * line || h <= 2.0 * line {
        draw(at, border);
        return;
    }
    draw(area(x, y, w, line), border);
    draw(area(x, y + h - line, w, line), border);
    draw(area(x, y + line, line, h - 2.0 * line), border);
    draw(area(x + w - line, y + line, line, h - 2.0 * line), border);
    draw(
        area(x + line, y + line, w - 2.0 * line, h - 2.0 * line),
        body,
    );
}
