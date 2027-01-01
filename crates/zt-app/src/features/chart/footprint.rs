//! Footprint chart rendering:
//! - Mode 1 (Bid×Ask, wide >= 68 px): slim candle spine on the left, paired Sell | Buy columns
//!   on the right with center-out volume bars, POC gold box, 300% diagonal imbalances, slim 1.5 px
//!   right delta bar, and compact footer.
//! - Mode 2 (Delta, 20..68 px): slim candle spine on the left, net delta column on the right.
//! - Mode 3 (Window, < 20 px): normal OHLC candles + floating pointer-inert multi-bar table drawn
//!   ABOVE current-price / crosshair lines (hovered candle ±3 neighbours, HH:MM column headers).
//! - All bars fetch at a fixed base tick step so every candle shares one synchronized display row
//!   step regardless of zoom history, and rendering is clipped strictly to `self.plot`.
use super::{gestures, paint::Style, CandleChart};
use crate::i18n::Message;
use makepad_widgets::*;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use zt_core::drawings::Cursor;
use zt_core::layout::viewport::PriceScale;
use zt_studies::market::footprint::auto_step;
use zt_studies::market::footprint::format_number;
use zt_studies::market::footprint::format_signed;
use zt_studies::market::footprint::group_rows;
use zt_studies::market::footprint::has_order_flow_source;
use zt_studies::market::footprint::imbalances;
use zt_studies::market::footprint::render_mode;
use zt_studies::market::footprint::summary;
use zt_studies::market::footprint::FootprintBlock;
use zt_studies::market::footprint::FootprintRenderMode;
use zt_studies::market::footprint::FootprintRow;
use zt_studies::market::footprint::FootprintSource;
use zt_studies::market::footprint::FootprintSummary;
use zt_ui::{
    components::{rect, Weight},
    tokens::{alpha, rgb, Rgba},
};

const CACHE_CAP: usize = 512;
const LIVE_REFRESH_SECS: f64 = 3.0;
const RETRY_COOLDOWN_SECS: f64 = 1.5;
const MAX_RETRIES: u8 = 2;
/// A footprint the source was too busy for is asked again after this many seconds.
const BUSY_WAIT_SECS: f64 = 5.0;
const IMBALANCE_RATIO_PCT: f64 = 300.0;
const WINDOW_NEIGHBORS: usize = 3;
const WINDOW_ROWS: usize = 14;
const POC_GOLD: Rgba = [0.961, 0.773, 0.259, 1.0]; // #f5c542

#[derive(Default)]
pub struct FootprintCache {
    blocks: HashMap<i64, FootprintBlock>,
    used: HashMap<i64, u64>,
    seq: u64,
    requested: HashSet<i64>,
    failed_at: HashMap<i64, f64>,
    retries: HashMap<i64, u8>,
    last_live_ask: f64,
}

impl FootprintCache {
    pub fn clear(&mut self) {
        self.blocks.clear();
        self.used.clear();
        self.seq = 0;
        self.requested.clear();
        self.failed_at.clear();
        self.retries.clear();
        self.last_live_ask = 0.0;
    }

    fn touch(&mut self, bar_time: i64) {
        self.seq = self.seq.wrapping_add(1);
        self.used.insert(bar_time, self.seq);
    }

    pub fn insert(&mut self, bar_time: i64, block: FootprintBlock) {
        if self.blocks.len() >= CACHE_CAP && !self.blocks.contains_key(&bar_time) {
            if let Some(&lru) = self
                .blocks
                .keys()
                .min_by_key(|k| self.used.get(k).copied().unwrap_or(0))
            {
                self.blocks.remove(&lru);
                self.used.remove(&lru);
                self.requested.remove(&lru);
                self.failed_at.remove(&lru);
                self.retries.remove(&lru);
            }
        }
        self.requested.remove(&bar_time);
        self.failed_at.remove(&bar_time);
        self.retries.remove(&bar_time);
        self.blocks.insert(bar_time, block);
        self.touch(bar_time);
    }

    pub fn mark_requested(&mut self, bar_time: i64, is_live: bool) {
        self.requested.insert(bar_time);
        if is_live {
            self.last_live_ask = Cx::monotonic_now();
        }
    }

    /// Asked again after `BUSY_WAIT_SECS`, without using up one of its tries.
    pub fn mark_busy(&mut self, bar_time: i64) {
        self.requested.remove(&bar_time);
        self.retries.entry(bar_time).or_insert(0);
        // The cooldown counts from here: set ahead so the pause is the longer busy one.
        let ahead = BUSY_WAIT_SECS - RETRY_COOLDOWN_SECS;
        self.failed_at.insert(bar_time, Cx::monotonic_now() + ahead);
    }

    pub fn mark_failed(&mut self, bar_time: i64) {
        self.requested.remove(&bar_time);
        let count = self.retries.entry(bar_time).or_insert(0);
        *count = count.saturating_add(1);
        self.failed_at.insert(bar_time, Cx::monotonic_now());
    }

    /// Per bar already loaded, newest last: `(bar_time, buy, sell, point of control)`.
    pub fn summary(&self, most: usize) -> Vec<(i64, f64, f64, Option<f64>)> {
        let mut bars: Vec<_> = self
            .blocks
            .iter()
            .map(|(time, block)| {
                let buy: f64 = block.rows.iter().map(|row| row.buy).sum();
                let sell: f64 = block.rows.iter().map(|row| row.sell).sum();
                let poc = block
                    .rows
                    .iter()
                    .max_by(|a, b| {
                        (a.buy + a.sell + a.neutral).total_cmp(&(b.buy + b.sell + b.neutral))
                    })
                    .map(|row| row.price);
                (*time, buy, sell, poc)
            })
            .collect();
        bars.sort_by_key(|bar| bar.0);
        let skip = bars.len().saturating_sub(most);
        bars.split_off(skip)
    }

    pub fn get(&mut self, bar_time: i64) -> Option<&FootprintBlock> {
        if self.blocks.contains_key(&bar_time) {
            self.touch(bar_time);
            self.blocks.get(&bar_time)
        } else {
            None
        }
    }
}

impl CandleChart {
    pub fn set_footprint(&mut self, cx: &mut Cx, bar_time: i64, block: FootprintBlock) {
        self.footprints.insert(bar_time, block);
        self.redraw(cx);
    }

    pub fn mark_footprint_requested(&mut self, bar_time: i64) {
        let is_live = self
            .candles
            .last()
            .is_some_and(|c| c.time.value() == bar_time)
            && self.replay.is_none();
        self.footprints.mark_requested(bar_time, is_live);
    }

    pub fn footprint_failed(&mut self, bar_time: i64) {
        self.footprints.mark_failed(bar_time);
    }

    pub fn footprint_dropped(&mut self, bar_time: i64) {
        self.footprints.requested.remove(&bar_time);
    }

    pub fn footprint_busy(&mut self, bar_time: i64) {
        self.footprints.mark_busy(bar_time);
    }

    /// Fixed fine base step used when fetching from Core so every cached candle has the exact
    /// same granularity and can be grouped to one synchronized display row step across all bars.
    fn footprint_fetch_step(&self) -> f64 {
        let decimals = self.decimals_shown().0 as i32;
        let tick = 10f64.powi(-decimals).max(1e-8);
        if decimals >= 4 {
            // 5-digit forex (e.g. 0.00001 -> 0.0001 pip) keeps payloads compact while stay fine.
            tick * 10.0
        } else {
            tick
        }
    }

    /// Synchronized display row step (~14 px per row) shared by every visible candle.
    fn footprint_display_step(&self, scale: &PriceScale) -> f64 {
        let base = self.footprint_fetch_step();
        let span = (scale.top - scale.bottom).abs().max(base);
        let px_per_price = self.plot.size.y.max(1.0) / span;
        auto_step(base, px_per_price)
    }

    fn window_neighbors(&self) -> usize {
        if self.plot.size.x < 480.0 {
            1
        } else {
            WINDOW_NEIGHBORS
        }
    }

    fn window_rows(&self) -> usize {
        if self.plot.size.x < 480.0 {
            10
        } else {
            WINDOW_ROWS
        }
    }

    /// Whether Volume Bubbles are active (either via `bubble.show` toggle or legacy `ChartKind::Bubble`).
    pub(super) fn bubble_active(&self) -> bool {
        self.kind == zt_core::market::ChartKind::Bubble
            || self.look.as_ref().is_some_and(|l| l.bubble.show)
    }

    /// Whether Footprint is active (either via `footprint.show` toggle or `ChartKind::Footprint`).
    pub(super) fn footprint_active(&self) -> bool {
        self.kind == zt_core::market::ChartKind::Footprint
            || self.look.as_ref().is_some_and(|l| l.footprint.show)
    }

    /// Whether the live Bookmap Liquidity Heatmap is active (either via `ChartKind::Heatmap`
    /// or the independent `heatmap.show` toggle). Completely decoupled from Footprint so
    /// Bubble, Footprint, and Heatmap can be freely mixed in any combination.
    pub(super) fn heatmap_active(&self) -> bool {
        has_order_flow_source(&self.symbol_id)
            && (self.kind == zt_core::market::ChartKind::Heatmap
                || self.look.as_ref().is_some_and(|l| l.heatmap.show))
    }

    /// A live liquidity heatmap shows: the book's changes are wanted from the stream.
    pub fn wants_book_changes(&self) -> bool {
        self.heatmap_active() && self.replay.is_none()
    }

    /// Visible bars whose footprint profile should be fetched from Core.
    pub fn wanted_footprints(&mut self) -> Vec<(i64, i64, f64)> {
        if !self.footprint_active()
            || !has_order_flow_source(&self.symbol_id)
            || self.candles.is_empty()
        {
            return Vec::new();
        }
        let Some(timeframe) = self.timeframe else {
            return Vec::new();
        };
        let duration = timeframe.seconds();
        let fetch_step = self.footprint_fetch_step();
        let visible = self.view.visible(self.candles.len());
        let newest_time = self.candles.last().map(|c| c.time.value());
        let now = Cx::monotonic_now();
        let mode = render_mode(self.view.spacing, self.plot.size.x);
        let neighbors = self.window_neighbors();

        let mut order: Vec<usize> = Vec::new();
        if mode == FootprintRenderMode::Window {
            if let Some(crosshair) = self.crosshair {
                let raw = self.view.index_at(crosshair.x - self.plot.pos.x).round();
                if raw >= 0.0 && (raw as usize) < self.candles.len() {
                    let center = raw as usize;
                    let from = center.saturating_sub(neighbors);
                    let to = (center + neighbors).min(self.candles.len() - 1);
                    order.push(center);
                    for offset in 1..=neighbors {
                        if center >= offset && center - offset >= from {
                            order.push(center - offset);
                        }
                        if center + offset <= to {
                            order.push(center + offset);
                        }
                    }
                }
            }
        }
        for index in visible.rev() {
            if !order.contains(&index) {
                order.push(index);
            }
        }

        let batch_limit = if mode == FootprintRenderMode::Window {
            7
        } else {
            4
        };
        let mut wanted = Vec::new();
        for index in order {
            if wanted.len() >= batch_limit {
                break;
            }
            let bar_time = self.candles[index].time.value();
            let is_live = newest_time == Some(bar_time) && self.replay.is_none();
            if is_live {
                if !self.footprints.requested.contains(&bar_time)
                    && now - self.footprints.last_live_ask >= LIVE_REFRESH_SECS
                {
                    wanted.push((bar_time, duration, fetch_step));
                }
                continue;
            }
            if self.footprints.blocks.contains_key(&bar_time)
                || self.footprints.requested.contains(&bar_time)
            {
                continue;
            }
            if let Some(&tries) = self.footprints.retries.get(&bar_time) {
                if tries >= MAX_RETRIES {
                    continue;
                }
                if let Some(&at) = self.footprints.failed_at.get(&bar_time) {
                    if now - at < RETRY_COOLDOWN_SECS {
                        continue;
                    }
                }
            }
            wanted.push((bar_time, duration, fetch_step));
        }
        wanted
    }

    pub(super) fn paint_footprint(
        &mut self,
        cx: &mut Cx2d,
        style: &Style,
        scale: &PriceScale,
        visible: Range<usize>,
    ) {
        if !has_order_flow_source(&self.symbol_id) {
            self.paint_candles(cx, style, scale, visible);
            let msg = self.locale.text(Message::FootprintNoOrderFlow);
            let card = rect(
                self.plot.pos.x + 10.0,
                self.plot.pos.y + (self.plot.size.y - 32.0).max(8.0),
                (msg.len() as f64 * 6.5 + 16.0).min(self.plot.size.x - 20.0),
                22.0,
            );
            self.paint.layer(cx);
            self.paint
                .outlined(cx, card, self.palette.surface, 4.0, self.palette.border);
            self.paint.text(
                cx,
                msg,
                card,
                0.5,
                (10.5, Weight::Medium, self.palette.muted),
            );
            return;
        }

        let spacing = self.view.spacing;
        let mode = render_mode(spacing, self.plot.size.x);
        if mode == FootprintRenderMode::Window {
            // Window hover table is drawn on top of everything in `paint_footprint_window_overlay`.
            self.paint_candles(cx, style, scale, visible);
            return;
        }

        let step = self.footprint_display_step(scale);
        let fp_look = style.look.footprint;
        let buy_col = fp_look.buy_color.map(rgb).unwrap_or(self.palette.up);
        let sell_col = fp_look.sell_color.map(rgb).unwrap_or(self.palette.down);
        let poc_col = fp_look.poc_color.map(rgb).unwrap_or(POC_GOLD);
        let plot = self.plot;
        let plot_left = plot.pos.x;
        let plot_right = plot.pos.x + plot.size.x;
        let half = (spacing * 0.46).clamp(4.0, 160.0);
        let delta_mode = mode == FootprintRenderMode::Delta;
        let font_size = if delta_mode {
            ((spacing - 10.0) / 3.6).clamp(8.5, 10.5)
        } else {
            10.0
        };
        let ctx = FootprintBarCtx {
            buy_col,
            sell_col,
            poc_col,
            plot,
            delta_mode,
            font_size,
        };

        // Clip strictly to `self.plot` so cells and footers never bleed over the time or price axes.
        cx.push_clip_rect(plot);
        self.paint.layer(cx);

        for index in visible {
            let candle = self.candles[index];
            let x = plot.pos.x + self.view.x_of(index as f64);
            let bar_left = x - half;
            let bar_right = x + half;
            if bar_right <= plot_left || bar_left >= plot_right {
                continue;
            }

            // Candle spine on the LEFT side of the footprint column (in both Bid×Ask and Delta).
            let rising = candle.close >= candle.open;
            let spine_col = if rising { buy_col } else { sell_col };
            let wick_col = spine_col;
            let spine_x = bar_left + 3.0;
            let y_hi = plot.pos.y + scale.y_of(candle.high);
            let y_lo = plot.pos.y + scale.y_of(candle.low);
            let y_top = plot.pos.y + scale.y_of(candle.open.max(candle.close));
            let y_bot = plot.pos.y + scale.y_of(candle.open.min(candle.close));
            self.paint.face(
                cx,
                rect(spine_x - 0.75, y_hi, 1.5, (y_lo - y_hi).max(1.0)),
                wick_col,
                0.0,
            );
            self.paint.face(
                cx,
                rect(spine_x - 2.5, y_top, 5.0, (y_bot - y_top).max(2.0)),
                spine_col,
                1.0,
            );

            let Some(block) = self.footprints.get(candle.time.value()) else {
                continue;
            };
            if block.source == FootprintSource::Empty || block.rows.is_empty() {
                continue;
            }

            let row_step = step.max(block.step);
            let rows = group_rows(&block.rows, row_step);
            if rows.is_empty() {
                continue;
            }
            let stats = summary(&rows);
            let col_left = spine_x + 5.0;
            let col_right = (bar_right - 1.0).max(col_left + 4.0);
            let col_w = (col_right - col_left).max(4.0);

            let (top_y, bot_y) = self.paint_footprint_rows(
                cx,
                &ctx,
                scale,
                &rows,
                &stats,
                (row_step, col_left, col_w),
            );
            self.paint_footprint_delta_bar(cx, &ctx, &stats, (top_y, bot_y, col_right));
            self.paint_footprint_footer(cx, &ctx, &stats, (col_left, col_w, y_lo, bot_y));
        }

        cx.pop_clip_rect();
    }

    /// Paints all price rows for one footprint bar in either Delta or Bid×Ask mode.
    fn paint_footprint_rows(
        &mut self,
        cx: &mut Cx2d,
        ctx: &FootprintBarCtx,
        scale: &PriceScale,
        rows: &[FootprintRow],
        stats: &FootprintSummary,
        geom: (f64, f64, f64),
    ) -> (f64, f64) {
        let (row_step, col_left, col_w) = geom;
        let plot_top = ctx.plot.pos.y;
        let plot_bottom = ctx.plot.pos.y + ctx.plot.size.y;
        let imb = imbalances(rows, row_step, IMBALANCE_RATIO_PCT);
        let max_side = rows
            .iter()
            .map(|r| r.sell.max(r.buy))
            .fold(0.0_f64, f64::max)
            .max(1.0);
        let max_delta = rows
            .iter()
            .map(|r| r.delta().abs())
            .fold(0.0_f64, f64::max)
            .max(1.0);

        let mut top_y = f64::INFINITY;
        let mut bot_y = f64::NEG_INFINITY;

        for (ri, row) in rows.iter().enumerate() {
            let yt = ctx.plot.pos.y + scale.y_of(row.price + row_step);
            let yb = ctx.plot.pos.y + scale.y_of(row.price);
            let upper = yt.min(yb);
            let height = (yb - yt).abs().max(1.0);
            top_y = top_y.min(upper);
            bot_y = bot_y.max(upper + height);
            if upper + height <= plot_top || upper >= plot_bottom {
                continue;
            }
            let cell_h = (height - 1.0).max(1.0);

            if ctx.delta_mode {
                let delta = row.delta();
                let tone = if delta > 0.0 {
                    ctx.buy_col
                } else if delta < 0.0 {
                    ctx.sell_col
                } else {
                    self.palette.muted
                };
                let fill_a = if delta == 0.0 {
                    0.0
                } else {
                    (0.10 + 0.36 * (delta.abs() / max_delta).sqrt()) as f32
                };
                let cell = rect(col_left, upper, col_w - 2.5, cell_h);
                if fill_a > 0.0 {
                    self.paint.face(cx, cell, alpha(tone, fill_a), 1.0);
                }
                if stats.poc == Some(ri) {
                    self.paint
                        .outlined(cx, cell, alpha(ctx.poc_col, 0.14), 1.0, ctx.poc_col);
                }
                if cell.size.x >= 18.0 && cell_h >= 10.0 {
                    let strong = delta != 0.0 && delta.abs() >= 0.6 * (row.buy + row.sell);
                    self.paint.text(
                        cx,
                        &format_signed(delta),
                        cell,
                        0.5,
                        (
                            ctx.font_size,
                            if strong {
                                Weight::Medium
                            } else {
                                Weight::Regular
                            },
                            tone,
                        ),
                    );
                }
            } else {
                // Mode 1 (Bid×Ask): two tight halves beside the left spine, with center-out
                // proportional volume bars (left = Sell, right = Buy) and POC gold outline.
                let usable_w = (col_w - 3.0).max(4.0);
                let mid = col_left + usable_w * 0.5;
                let side_w = (usable_w * 0.5 - 0.5).max(1.0);

                if row.sell > 0.0 {
                    let ratio = (row.sell / max_side).clamp(0.12, 1.0);
                    let bar_w = (side_w * ratio).max(2.0);
                    let a = (0.14 + 0.42 * ratio.sqrt()) as f32;
                    self.paint.face(
                        cx,
                        rect(mid - 0.5 - bar_w, upper, bar_w, cell_h),
                        alpha(ctx.sell_col, a),
                        1.0,
                    );
                }
                if row.buy > 0.0 {
                    let ratio = (row.buy / max_side).clamp(0.12, 1.0);
                    let bar_w = (side_w * ratio).max(2.0);
                    let a = (0.14 + 0.42 * ratio.sqrt()) as f32;
                    self.paint.face(
                        cx,
                        rect(mid + 0.5, upper, bar_w, cell_h),
                        alpha(ctx.buy_col, a),
                        1.0,
                    );
                }
                if stats.poc == Some(ri) {
                    self.paint.outlined(
                        cx,
                        rect(col_left, upper, usable_w, cell_h),
                        alpha(ctx.poc_col, 0.10),
                        1.0,
                        ctx.poc_col,
                    );
                }

                if side_w >= 14.0 && cell_h >= 10.0 {
                    let sell_text = if row.sell > 0.0 {
                        format_number(row.sell)
                    } else {
                        "0".to_string()
                    };
                    let buy_text = if row.buy > 0.0 {
                        format_number(row.buy)
                    } else {
                        "0".to_string()
                    };
                    let (sell_w, sell_ink) = if imb.sell[ri] {
                        (Weight::Medium, ctx.sell_col)
                    } else {
                        (Weight::Regular, self.palette.foreground)
                    };
                    let (buy_w, buy_ink) = if imb.buy[ri] {
                        (Weight::Medium, ctx.buy_col)
                    } else {
                        (Weight::Regular, self.palette.foreground)
                    };
                    self.paint.text(
                        cx,
                        &sell_text,
                        rect(col_left, upper, (side_w - 3.0).max(1.0), cell_h),
                        1.0,
                        (ctx.font_size, sell_w, sell_ink),
                    );
                    self.paint.text(
                        cx,
                        &buy_text,
                        rect(mid + 3.5, upper, (side_w - 3.0).max(1.0), cell_h),
                        0.0,
                        (ctx.font_size, buy_w, buy_ink),
                    );
                }
            }
        }
        (top_y, bot_y)
    }

    /// Paints the slim 1.5 px right-edge delta bar beside one footprint candle.
    fn paint_footprint_delta_bar(
        &mut self,
        cx: &mut Cx2d,
        ctx: &FootprintBarCtx,
        stats: &FootprintSummary,
        bounds: (f64, f64, f64),
    ) {
        let (top_y, bot_y, col_right) = bounds;
        // Ultra-slim 1.5 px right-edge delta bar.
        if top_y.is_finite() && bot_y.is_finite() && bot_y > top_y {
            let bar_w = 1.5;
            let bar_left = col_right - bar_w;
            let length = (bot_y - top_y).max(1.0);
            let tone = if stats.delta >= 0.0 {
                ctx.buy_col
            } else {
                ctx.sell_col
            };
            let share = if stats.buy + stats.sell > 0.0 {
                (stats.delta.abs() / (stats.buy + stats.sell)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            self.paint.face(
                cx,
                rect(bar_left, top_y, bar_w, length),
                alpha(tone, 0.22),
                0.0,
            );
            let filled = (length * share).max(1.0);
            let fill_y = if stats.delta >= 0.0 {
                top_y + length - filled
            } else {
                top_y
            };
            self.paint.face(
                cx,
                rect(bar_left, fill_y, bar_w, filled),
                alpha(tone, 0.90),
                0.0,
            );
        }
    }

    /// Paints the compact volume/delta footer below a footprint candle when room permits.
    fn paint_footprint_footer(
        &mut self,
        cx: &mut Cx2d,
        ctx: &FootprintBarCtx,
        stats: &FootprintSummary,
        bounds: (f64, f64, f64, f64),
    ) {
        let (col_left, col_w, y_lo, bot_y) = bounds;
        let plot_bottom = ctx.plot.pos.y + ctx.plot.size.y;
        // Compact bar footer below candle low; skip if it would collide with the time axis.
        let foot_y = y_lo.max(bot_y) + 4.0;
        if col_w >= 24.0 && foot_y + 13.0 <= plot_bottom {
            let foot = rect(col_left, foot_y, col_w, 13.0);
            let delta_ink = if stats.delta >= 0.0 {
                ctx.buy_col
            } else {
                ctx.sell_col
            };
            let label = if ctx.delta_mode {
                format_signed(stats.delta)
            } else {
                format!(
                    "{}  {}",
                    format_number(stats.total),
                    format_signed(stats.delta)
                )
            };
            self.paint
                .text(cx, &label, foot, 0.5, (9.0, Weight::Medium, delta_ink));
        }
    }

    /// Floating, pointer-inert multi-bar footprint table drawn ON TOP of current-price / crosshair
    /// lines when zoomed out (`spacing < 20 px`). Clean header with `Price` + per-bar `HH:MM`,
    /// crisp dividers, ordered delta cells, POC outline, and net delta footer.
    pub(super) fn paint_footprint_window_overlay(
        &mut self,
        cx: &mut Cx2d,
        style: &Style,
        scale: &PriceScale,
    ) {
        if !has_order_flow_source(&self.symbol_id) {
            return;
        }
        if render_mode(self.view.spacing, self.plot.size.x) != FootprintRenderMode::Window {
            return;
        }
        let fp_look = style.look.footprint;
        let buy_col = fp_look.buy_color.map(rgb).unwrap_or(self.palette.up);
        let sell_col = fp_look.sell_color.map(rgb).unwrap_or(self.palette.down);
        let poc_col = fp_look.poc_color.map(rgb).unwrap_or(POC_GOLD);
        let Some(crosshair) = self.crosshair else {
            return;
        };
        let raw_idx = self.view.index_at(crosshair.x - self.plot.pos.x).round();
        if raw_idx < 0.0 || raw_idx as usize >= self.candles.len() {
            return;
        }
        let center = raw_idx as usize;
        // Only close to the candle itself, and never while something else is in the hand.
        let busy = self.level_drag.is_some()
            || self.level_at(crosshair).is_some()
            || self.hand != Cursor::Free
            || self.board.tool().is_some()
            || !matches!(
                self.gesture,
                gestures::Gesture::None | gestures::Gesture::Crosshair
            );
        if busy {
            return;
        }
        let candle = self.candles[center];
        let (top, bottom) = (
            self.plot.pos.y + scale.y_of(candle.high),
            self.plot.pos.y + scale.y_of(candle.low),
        );
        // Near is a little around the candle: a finger's width beside it, a few rows over it.
        let reach = 28.0;
        let centre_x = self.plot.pos.x + self.view.x_of(center as f64);
        let half = (self.view.spacing * 0.5).max(14.0);
        let near = crosshair.y >= top - reach
            && crosshair.y <= bottom + reach
            && (crosshair.x - centre_x).abs() <= half;
        if !near {
            return;
        }
        let neighbors = self.window_neighbors();
        let win_rows = self.window_rows();
        let compact = self.plot.size.x < 480.0;
        let from = center.saturating_sub(neighbors);
        let to = (center + neighbors).min(self.candles.len() - 1);
        let bar_indices: Vec<usize> = (from..=to).collect();
        if bar_indices.is_empty() {
            return;
        }

        // Compute one shared step across the hovered neighborhood so all columns align cleanly.
        let base_step = self.footprint_fetch_step();
        let max_range = bar_indices
            .iter()
            .map(|&i| (self.candles[i].high - self.candles[i].low).abs())
            .fold(0.0_f64, f64::max)
            .max(base_step);
        let raw_step = max_range / (win_rows.saturating_sub(2).max(1) as f64);
        let mult = (raw_step / base_step).ceil().max(1.0);
        let step = base_step * mult;

        let hovered_candle = self.candles[center];
        let hover_price = scale.price_at(crosshair.y - self.plot.pos.y);
        let focus = hover_price.clamp(hovered_candle.low, hovered_candle.high);
        let center_key = (focus / step + 1e-7).floor() as i64;
        let half_rows = (win_rows / 2) as i64;
        let row_keys: Vec<i64> = (0..win_rows as i64)
            .map(|r| center_key + half_rows - r)
            .collect();

        let cols = self.collect_window_cols(&bar_indices, center, step);

        let price_w = if compact { 46.0 } else { 56.0 };
        let col_w = if compact { 40.0 } else { 48.0 };
        let header_h = if compact { 20.0 } else { 24.0 };
        let row_h = if compact { 15.0 } else { 17.0 };
        let footer_h = if compact { 18.0 } else { 20.0 };
        let card_w = price_w + cols.len() as f64 * col_w + 2.0;
        let card_h = header_h + win_rows as f64 * row_h + footer_h + 2.0;

        let candle_x = self.plot.pos.x + self.view.x_of(center as f64);
        let x = if candle_x + 18.0 + card_w <= self.plot.pos.x + self.plot.size.x - 4.0 {
            candle_x + 18.0
        } else {
            (candle_x - 18.0 - card_w).max(self.plot.pos.x + 4.0)
        };
        let y = (crosshair.y - card_h * 0.5).clamp(
            self.plot.pos.y + 6.0,
            (self.plot.pos.y + self.plot.size.y - card_h - 6.0).max(self.plot.pos.y + 6.0),
        );

        let body_top = y + header_h;
        let body_h = win_rows as f64 * row_h;
        let foot_top = body_top + body_h;
        let ctx = WindowOverlayCtx {
            x,
            y,
            price_w,
            col_w,
            header_h,
            row_h,
            footer_h,
            card_w,
            card_h,
            body_top,
            foot_top,
            step,
            hover_price,
            buy_col,
            sell_col,
            poc_col,
        };

        let card = rect(x, y, card_w, card_h);
        // Solid opaque surface drawn on a fresh top layer so nothing beneath bleeds through.
        self.paint.layer(cx);
        let mut solid_bg = self.palette.surface;
        solid_bg[3] = 1.0;
        self.paint
            .outlined(cx, card, solid_bg, 6.0, self.palette.border);

        self.paint_window_header(cx, &ctx, &cols);
        self.paint_window_rows(cx, &ctx, &row_keys, &cols);
        self.paint_window_footer(cx, &ctx, &cols);
    }

    /// Collects aligned per-bar footprint columns for the floating window overlay.
    fn collect_window_cols(
        &mut self,
        bar_indices: &[usize],
        center: usize,
        step: f64,
    ) -> Vec<WindowColData> {
        let mut cols = Vec::with_capacity(bar_indices.len());
        let mut any_loaded = false;
        for &idx in bar_indices {
            let c = self.candles[idx];
            let block = self.footprints.get(c.time.value());
            let mut by_key = HashMap::new();
            let mut delta = 0.0;
            let mut max_abs_delta = 1.0_f64;
            if let Some(b) = block {
                if b.source != FootprintSource::Empty && !b.rows.is_empty() {
                    any_loaded = true;
                    let grouped = group_rows(&b.rows, step.max(b.step));
                    let stats = summary(&grouped);
                    delta = stats.delta;
                    for (ri, r) in grouped.into_iter().enumerate() {
                        max_abs_delta = max_abs_delta.max(r.delta().abs());
                        let k = (r.price / step + 1e-7).floor() as i64;
                        by_key.insert(k, (r, stats.poc == Some(ri)));
                    }
                }
            }
            let secs = c.time.value().rem_euclid(86_400);
            let hh = secs / 3_600;
            let mm = (secs % 3_600) / 60;
            cols.push(WindowColData {
                time_label: format!("{hh:02}:{mm:02}"),
                hovered: idx == center,
                rising: c.close >= c.open,
                delta,
                max_abs_delta,
                low: c.low,
                high: c.high,
                body_lo: c.open.min(c.close),
                body_hi: c.open.max(c.close),
                by_key,
            });
        }
        let _ = any_loaded;
        cols
    }

    /// Paints the floating footprint overlay header row, hover highlight, and dividers.
    fn paint_window_header(
        &mut self,
        cx: &mut Cx2d,
        ctx: &WindowOverlayCtx,
        cols: &[WindowColData],
    ) {
        // Header row: "Price" + per-bar HH:MM timestamps.
        let price_word = if self.locale == crate::i18n::Locale::Vi {
            "Giá"
        } else {
            "Price"
        };
        self.paint.text(
            cx,
            price_word,
            rect(
                ctx.x + 4.0,
                ctx.y + 2.0,
                ctx.price_w - 8.0,
                ctx.header_h - 2.0,
            ),
            1.0,
            (9.5, Weight::Medium, self.palette.muted),
        );
        for (ci, col) in cols.iter().enumerate() {
            let cx_col = ctx.x + 1.0 + ctx.price_w + ci as f64 * ctx.col_w;
            if col.hovered {
                self.paint.face(
                    cx,
                    rect(cx_col, ctx.y + 1.0, ctx.col_w, ctx.card_h - 2.0),
                    alpha(self.palette.accent, 0.09),
                    0.0,
                );
            }
            self.paint.text(
                cx,
                &col.time_label,
                rect(cx_col, ctx.y + 2.0, ctx.col_w, ctx.header_h - 2.0),
                0.5,
                (
                    9.5,
                    if col.hovered {
                        Weight::Medium
                    } else {
                        Weight::Regular
                    },
                    if col.hovered {
                        self.palette.foreground
                    } else {
                        self.palette.muted
                    },
                ),
            );
        }

        // Crisp structural dividers: header bottom, footer top, and price column right edge.
        self.paint.face(
            cx,
            rect(ctx.x + 1.0, ctx.body_top, ctx.card_w - 2.0, 1.0),
            self.palette.border,
            0.0,
        );
        self.paint.face(
            cx,
            rect(ctx.x + 1.0, ctx.foot_top, ctx.card_w - 2.0, 1.0),
            self.palette.border,
            0.0,
        );
        self.paint.face(
            cx,
            rect(
                ctx.x + 1.0 + ctx.price_w,
                ctx.y + 1.0,
                1.0,
                ctx.card_h - 2.0,
            ),
            self.palette.border,
            0.0,
        );
    }

    /// Paints the price rows, mini-candle spines, and delta cells of the floating overlay.
    fn paint_window_rows(
        &mut self,
        cx: &mut Cx2d,
        ctx: &WindowOverlayCtx,
        row_keys: &[i64],
        cols: &[WindowColData],
    ) {
        let decimals = self.decimals_shown().0;
        for (ri, &key) in row_keys.iter().enumerate() {
            let row_price = key as f64 * ctx.step;
            let ry = ctx.body_top + 1.0 + ri as f64 * ctx.row_h;
            let is_hover_row =
                ctx.hover_price >= row_price && ctx.hover_price < row_price + ctx.step;
            if is_hover_row {
                self.paint.face(
                    cx,
                    rect(ctx.x + 1.0, ry, ctx.card_w - 2.0, ctx.row_h),
                    alpha(self.palette.foreground, 0.06),
                    0.0,
                );
            }
            let p_str = format!("{:.*}", decimals, row_price);
            self.paint.text(
                cx,
                &p_str,
                rect(ctx.x + 4.0, ry, ctx.price_w - 8.0, ctx.row_h),
                1.0,
                (
                    9.5,
                    if is_hover_row {
                        Weight::Medium
                    } else {
                        Weight::Regular
                    },
                    if is_hover_row {
                        self.palette.foreground
                    } else {
                        self.palette.muted
                    },
                ),
            );

            for (ci, col) in cols.iter().enumerate() {
                let cx_col = ctx.x + 1.0 + ctx.price_w + ci as f64 * ctx.col_w;
                // Mini-candle spine on left edge of column (2px body / 1px wick).
                let row_hi = row_price + ctx.step;
                if row_price <= col.high && row_hi > col.low {
                    let tone = if col.rising {
                        ctx.buy_col
                    } else {
                        ctx.sell_col
                    };
                    let in_body = row_price <= col.body_hi && row_hi > col.body_lo;
                    let w = if in_body { 2.0 } else { 1.0 };
                    self.paint.face(
                        cx,
                        rect(cx_col + 2.0 + (2.0 - w) * 0.5, ry, w, ctx.row_h),
                        alpha(tone, 0.75),
                        0.0,
                    );
                }

                if let Some((row, is_poc)) = col.by_key.get(&key) {
                    let d = row.delta();
                    let tone = if d > 0.0 {
                        ctx.buy_col
                    } else if d < 0.0 {
                        ctx.sell_col
                    } else {
                        self.palette.muted
                    };
                    let cell = rect(cx_col + 5.0, ry + 1.0, ctx.col_w - 7.0, ctx.row_h - 2.0);
                    if d != 0.0 {
                        let a = (0.08 + 0.24 * (d.abs() / col.max_abs_delta).sqrt()) as f32;
                        self.paint.face(cx, cell, alpha(tone, a), 2.0);
                    }
                    if *is_poc {
                        self.paint
                            .outlined(cx, cell, alpha(ctx.poc_col, 0.14), 2.0, ctx.poc_col);
                    }
                    self.paint.text(
                        cx,
                        &format_signed(d),
                        cell,
                        0.5,
                        (
                            9.5,
                            if *is_poc {
                                Weight::Medium
                            } else {
                                Weight::Regular
                            },
                            tone,
                        ),
                    );
                }
            }
        }
    }

    /// Paints the net delta footer row at the bottom of the floating footprint overlay.
    fn paint_window_footer(
        &mut self,
        cx: &mut Cx2d,
        ctx: &WindowOverlayCtx,
        cols: &[WindowColData],
    ) {
        // Footer row: "Δ" label + per-column net delta.
        self.paint.text(
            cx,
            "Δ",
            rect(
                ctx.x + 4.0,
                ctx.foot_top + 1.0,
                ctx.price_w - 8.0,
                ctx.footer_h - 2.0,
            ),
            1.0,
            (9.5, Weight::Medium, self.palette.muted),
        );
        for (ci, col) in cols.iter().enumerate() {
            let cx_col = ctx.x + 1.0 + ctx.price_w + ci as f64 * ctx.col_w;
            if !col.by_key.is_empty() {
                let d_ink = if col.delta >= 0.0 {
                    ctx.buy_col
                } else {
                    ctx.sell_col
                };
                self.paint.text(
                    cx,
                    &format_signed(col.delta),
                    rect(cx_col, ctx.foot_top + 1.0, ctx.col_w, ctx.footer_h - 2.0),
                    0.5,
                    (9.5, Weight::Medium, d_ink),
                );
            }
        }
    }

    /// Records a real order-book depth snapshot into this chart's rolling Liquidity Heatmap.
    pub fn record_heatmap_depth(
        &mut self,
        cx: &mut Cx,
        time_secs: i64,
        levels: &[(f64, f64, bool)],
    ) {
        let step = self.footprint_fetch_step();
        self.heatmap.record(time_secs, levels, step);
        self.redraw(cx);
    }

    /// Applies a live Binance `@depth` WebSocket diff into the local order book (accumulating
    /// deep resting liquidity beyond the REST 1000-level limit across all Binance coins).
    pub fn apply_heatmap_diff(
        &mut self,
        cx: &mut Cx,
        time_secs: i64,
        bids: &[(f64, f64)],
        asks: &[(f64, f64)],
    ) {
        if !self.heatmap_active() || self.replay.is_some() || self.candles.is_empty() {
            return;
        }
        let step = self.footprint_fetch_step();
        if self.heatmap.apply_diff(time_secs, bids, asks, step) {
            self.redraw(cx);
        }
    }

    /// Effective pixel width of the right-edge Heatmap DOM column (resizable by dragging).
    pub(super) fn heatmap_dom_width_px(&self) -> f64 {
        let max_w = (self.plot.size.x * 0.45).clamp(112.0, 280.0);
        let base = if self.heatmap_dom_width > 1.0 {
            self.heatmap_dom_width
        } else {
            (self.plot.size.x * 0.14).clamp(96.0, 124.0)
        };
        base.clamp(76.0, max_w)
    }

    /// Handles dragging the left vertical divider of the right-edge Heatmap DOM column.
    pub(super) fn handle_heatmap_dom_resize(&mut self, cx: &mut Cx, event: &Event) -> bool {
        let show_dom = self.heatmap_active()
            && self.look.as_ref().is_some_and(|l| l.heatmap.show_dom)
            && !self.heatmap.is_empty();
        if !show_dom {
            if self.heatmap_dom_drag.is_some() || self.heatmap_dom_hover {
                self.heatmap_dom_drag = None;
                self.heatmap_dom_hover = false;
            }
            return false;
        }
        let plot = self.plot;
        let dom_w = self.heatmap_dom_width_px();
        let dom_left = (plot.pos.x + plot.size.x - dom_w).max(plot.pos.x);
        let on_divider = |pos: DVec2| -> bool {
            pos.y >= plot.pos.y
                && pos.y <= plot.pos.y + plot.size.y
                && (pos.x - dom_left).abs() <= 6.0
        };
        if let Some((start_x, start_w)) = self.heatmap_dom_drag {
            match event {
                Event::MouseMove(m) => {
                    cx.set_cursor(MouseCursor::ColResize);
                    // The crosshair follows the pointer while the column is resized, as it
                    // does on an indicator pane's edge.
                    self.crosshair = Some(m.abs);
                    let max_w = (plot.size.x * 0.45).clamp(112.0, 280.0);
                    self.heatmap_dom_width = (start_w + (start_x - m.abs.x)).clamp(76.0, max_w);
                    self.redraw(cx);
                    return true;
                }
                Event::MouseUp(_) => {
                    self.heatmap_dom_drag = None;
                    self.redraw(cx);
                    return true;
                }
                _ => return false,
            }
        }
        match event {
            Event::MouseDown(down) if down.button.is_primary() && on_divider(down.abs) => {
                self.heatmap_dom_drag = Some((down.abs.x, dom_w));
                self.heatmap_dom_hover = true;
                cx.set_cursor(MouseCursor::ColResize);
                self.redraw(cx);
                true
            }
            Event::MouseMove(m) => {
                let over = on_divider(m.abs);
                if over {
                    cx.set_cursor(MouseCursor::ColResize);
                }
                if over != self.heatmap_dom_hover {
                    self.heatmap_dom_hover = over;
                    self.redraw(cx);
                }
                false
            }
            _ => false,
        }
    }

    /// Whether this chart should fetch the one-time initial Binance REST depth snapshot.
    /// Once the local WebSocket order book (`@depth@500ms` / `@depth@1000ms`) is seeded,
    /// zero further REST `/depth` calls are needed — avoiding Binance `-1003` rate-limit bans.
    pub fn wants_heatmap_depth(&self) -> bool {
        if !self.heatmap_active()
            || self.replay.is_some()
            || self.candles.is_empty()
            || self.heatmap.has_live_book()
            || zt_application::direct_feed::heatmap_depth_url(&self.symbol_id).is_none()
        {
            return false;
        }
        // On first open (`last_heatmap_ask == 0.0`), fetch immediately; if it fails, back off 15s.
        self.last_heatmap_ask <= 0.0 || Cx::monotonic_now() - self.last_heatmap_ask >= 15.0
    }

    /// Records the monotonic timestamp of the latest heatmap depth request.
    pub fn mark_heatmap_requested(&mut self) {
        self.last_heatmap_ask = Cx::monotonic_now();
    }

    /// Maps a Unix timestamp (seconds) to an X pixel coordinate in the chart plot.
    fn heatmap_x_of_time(&self, time_secs: i64, tf_secs: f64) -> Option<f64> {
        let first = self.candles.first()?;
        let last = self.candles.last()?;
        let idx = if time_secs <= first.time.value() {
            (time_secs - first.time.value()) as f64 / tf_secs
        } else if time_secs >= last.time.value() {
            (self.candles.len() - 1) as f64 + (time_secs - last.time.value()) as f64 / tf_secs
        } else {
            let pos = self
                .candles
                .partition_point(|c| c.time.value() <= time_secs)
                .saturating_sub(1);
            let bar_t = self.candles[pos].time.value();
            pos as f64 + ((time_secs - bar_t) as f64 / tf_secs).clamp(0.0, 1.0)
        };
        Some(self.plot.pos.x + self.view.x_of(idx))
    }

    /// Fine Bookmap row step (~4.5 px per horizontal price band) in nice 1-2-5 multiples
    /// of the base tick so resting walls read as crisp horizontal strata.
    fn heatmap_row_step(&self, scale: &PriceScale) -> f64 {
        let base = self.footprint_fetch_step().max(1e-8);
        let span = (scale.top - scale.bottom).abs().max(base);
        let px_per_price = self.plot.size.y.max(1.0) / span;
        let target_price = 4.5 / px_per_price;
        if target_price <= base {
            return base;
        }
        let ratio = target_price / base;
        let exp = ratio.log10().floor();
        let pow = 10f64.powf(exp);
        let frac = ratio / pow;
        let mult = if frac <= 1.2 {
            1.0
        } else if frac <= 2.4 {
            2.0
        } else if frac <= 6.0 {
            5.0
        } else {
            10.0
        };
        (base * mult * pow).max(base)
    }

    /// Paints a Bookmap-style Liquidity Heatmap:
    /// 1. Historical horizontal liquidity bands left of the current candle.
    /// 2. Live resting order-book projection extending horizontally right of the current candle
    ///    to the DOM histogram (immediately legible from snapshot #1).
    /// 3. Crisp right-edge DOM depth histogram (crimson Ask / emerald Bid bars).
    ///
    /// Respects the Replay cursor so future depth snapshots are never revealed.
    pub(super) fn paint_liquidity_heatmap(
        &mut self,
        cx: &mut Cx2d,
        style: &Style,
        scale: &PriceScale,
    ) {
        let Some(timeframe) = self.timeframe else {
            return;
        };
        if self.candles.is_empty() {
            return;
        }
        if zt_application::direct_feed::heatmap_depth_url(&self.symbol_id).is_none() {
            // Show unobtrusive bottom-left pill when Heatmap is enabled on a source
            // without live order-book depth (e.g. VN Stocks or MT5 without depth).
            let msg = self.locale.text(Message::HeatmapNoData);
            let tw = self.paint.measure(cx, msg, 10.5, Weight::Regular).x;
            let pill_w = (tw + 16.0).min(self.plot.size.x - 16.0).max(80.0);
            let pill_h = 22.0;
            let px = self.plot.pos.x + 8.0;
            let py = self.plot.pos.y + self.plot.size.y - pill_h - 8.0;
            let bg = alpha(self.palette.surface, 0.88);
            let border = alpha(self.palette.border, 0.85);
            self.paint
                .outlined(cx, rect(px, py, pill_w, pill_h), bg, 4.0, border);
            self.paint.text(
                cx,
                msg,
                rect(px + 8.0, py, pill_w - 16.0, pill_h),
                0.0,
                (10.5, Weight::Regular, self.palette.muted),
            );
            return;
        }
        if self.heatmap.is_empty() {
            return;
        }
        let hm = style.look.heatmap;
        let max_time = self
            .replay
            .is_some()
            .then(|| self.shown().last().map(|c| c.time.value()))
            .flatten();
        let plot = self.plot;
        let plot_left = plot.pos.x;
        let plot_right = plot.pos.x + plot.size.x;
        let plot_top = plot.pos.y;
        let plot_bottom = plot.pos.y + plot.size.y;
        let tf_secs = timeframe.seconds().max(1) as f64;
        let visible = self.view.visible(self.candles.len());
        let from_secs = self
            .candles
            .get(visible.start)
            .map_or(0, |c| c.time.value())
            .saturating_sub(timeframe.seconds());
        let to_secs = self
            .candles
            .get(visible.end.saturating_sub(1))
            .map_or(i64::MAX, |c| c.time.value())
            .saturating_add(timeframe.seconds() * 2);

        let latest_snap = self.heatmap.iter(max_time).last().cloned();
        let step = self.heatmap_row_step(scale);
        let half_step = step * 0.5;

        // Collect non-overlapping time buckets (at most 6 columns per candle) for crisp trails.
        let bucket_secs = (timeframe.seconds() / 6).max(2);
        let mut bucketed: Vec<zt_studies::market::heatmap::DepthSnapshot> = Vec::new();
        for snap in self
            .heatmap
            .iter(max_time)
            .filter(|s| s.time_secs >= from_secs && s.time_secs <= to_secs)
        {
            let b_time = (snap.time_secs / bucket_secs) * bucket_secs;
            if let Some(last) = bucketed.last_mut() {
                if last.time_secs == b_time {
                    *last = snap.clone();
                    last.time_secs = b_time;
                    continue;
                }
            }
            let mut copy = snap.clone();
            copy.time_secs = b_time;
            bucketed.push(copy);
        }

        // Compute robust 95th-percentile normalization ceiling across re-binned visible rows
        // (including the latest snapshot so even snapshot #1 normalizes cleanly).
        let mut norm_vols: Vec<f64> = Vec::new();
        for snap in &bucketed {
            for (price, bid, ask) in rebin_depth(&snap.bins, step) {
                if price + half_step >= scale.bottom && price - half_step <= scale.top {
                    let v = bid + ask;
                    if v > 0.0 {
                        norm_vols.push(v);
                    }
                }
            }
        }
        if norm_vols.is_empty() {
            if let Some(latest) = &latest_snap {
                for (price, bid, ask) in rebin_depth(&latest.bins, step) {
                    if price + half_step >= scale.bottom && price - half_step <= scale.top {
                        let v = bid + ask;
                        if v > 0.0 {
                            norm_vols.push(v);
                        }
                    }
                }
            }
        }
        if norm_vols.is_empty() {
            return;
        }
        norm_vols.sort_by(f64::total_cmp);
        let p95_idx = ((norm_vols.len() - 1) as f64 * 0.95).round() as usize;
        let norm = norm_vols[p95_idx.min(norm_vols.len() - 1)].max(1e-9);

        let dom_w = if hm.show_dom {
            self.heatmap_dom_width_px()
        } else {
            0.0
        };
        let dom_left = (plot_right - dom_w).max(plot_left);
        let now_x = self
            .candles
            .last()
            .and_then(|c| self.heatmap_x_of_time(c.time.value(), tf_secs))
            .unwrap_or(dom_left)
            .clamp(plot_left, dom_left);

        let contrast = hm.contrast.clamp(0.3, 3.0);
        let threshold = hm.threshold.clamp(0.0, 0.8);
        let opacity = hm.opacity.clamp(0.15, 1.0) as f32;
        let col_w_default = ((bucket_secs as f64 / tf_secs) * self.view.spacing).clamp(4.0, 28.0);

        // 1 & 2. Smooth GPU 2D-texture Heatmap (historical liquidity trails + live right-side
        //        projection) rendered in one bilinearly-filtered draw call with zero cell seams.
        let tex_w_px = (dom_left - plot_left).max(1.0);
        let tex_h_px = plot.size.y.max(1.0);
        let grid_w: usize = 256;
        let grid_h: usize = 192;
        let mut hist_grid = vec![0.0_f32; grid_w * grid_h];
        let mut ext_grid = vec![0.0_f32; grid_w * grid_h];

        let x_to_col = |x: f64| -> usize {
            let t = ((x - plot_left) / tex_w_px).clamp(0.0, 1.0);
            ((t * (grid_w as f64)).floor() as usize).min(grid_w)
        };
        let y_to_row = |y: f64| -> usize {
            let t = ((y - plot_top) / tex_h_px).clamp(0.0, 1.0);
            ((t * (grid_h as f64)).floor() as usize).min(grid_h)
        };

        // Rasterize historical snapshots into `hist_grid`.
        for (i, snap) in bucketed.iter().enumerate() {
            let Some(x0) = self.heatmap_x_of_time(snap.time_secs, tf_secs) else {
                continue;
            };
            let x1 = bucketed
                .get(i + 1)
                .and_then(|next| self.heatmap_x_of_time(next.time_secs, tf_secs))
                .map(|nx| nx.max(x0 + 2.0).min(x0 + self.view.spacing.max(18.0)))
                .unwrap_or_else(|| (x0 + col_w_default).max(now_x).min(dom_left));
            let left = x0.max(plot_left);
            let right = x1.min(dom_left);
            if right - left < 0.5 {
                continue;
            }
            let c0 = x_to_col(left);
            let c1 = x_to_col(right).max(c0 + 1).min(grid_w);
            for (price, bid, ask) in rebin_depth(&snap.bins, step) {
                if price + half_step < scale.bottom || price - half_step > scale.top {
                    continue;
                }
                let vol = bid + ask;
                if vol <= 0.0 {
                    continue;
                }
                let intensity = ((vol / norm) * contrast).powf(0.68).clamp(0.0, 1.0) as f32;
                if intensity < threshold as f32 {
                    continue;
                }
                let y_hi = (plot_top + scale.y_of(price + half_step)).clamp(plot_top, plot_bottom);
                let y_lo = (plot_top + scale.y_of(price - half_step)).clamp(plot_top, plot_bottom);
                let r0 = y_to_row(y_hi);
                let r1 = y_to_row(y_lo).max(r0 + 1).min(grid_h);
                for r in r0..r1 {
                    let row_off = r * grid_w;
                    for c in c0..c1 {
                        if intensity > hist_grid[row_off + c] {
                            hist_grid[row_off + c] = intensity;
                        }
                    }
                }
            }
        }

        // Rasterize live right-side resting order-book projection into `ext_grid`.
        let grouped_latest = latest_snap.as_ref().map(|s| rebin_depth(&s.bins, step));
        let now_col = x_to_col(now_x).min(grid_w);
        let extend_w = dom_left - now_x;
        let show_extend = hm.extend_right && extend_w > 2.0 && grouped_latest.is_some();
        if show_extend {
            if let Some(grouped) = &grouped_latest {
                for &(price, bid, ask) in grouped {
                    if price + half_step < scale.bottom || price - half_step > scale.top {
                        continue;
                    }
                    let vol = bid + ask;
                    if vol <= 0.0 {
                        continue;
                    }
                    let intensity = ((vol / norm) * contrast).powf(0.68).clamp(0.0, 1.0) as f32;
                    if intensity < threshold as f32 {
                        continue;
                    }
                    let y_hi =
                        (plot_top + scale.y_of(price + half_step)).clamp(plot_top, plot_bottom);
                    let y_lo =
                        (plot_top + scale.y_of(price - half_step)).clamp(plot_top, plot_bottom);
                    let r0 = y_to_row(y_hi);
                    let r1 = y_to_row(y_lo).max(r0 + 1).min(grid_h);
                    for r in r0..r1 {
                        let row_off = r * grid_w;
                        for c in now_col..grid_w {
                            if intensity > ext_grid[row_off + c] {
                                ext_grid[row_off + c] = intensity;
                            }
                        }
                    }
                }
            }
        }

        // Separable tent-blur on the float intensity grids so colors transition smoothly
        // along the palette with zero harsh seams between adjacent cells.
        blur_heatmap_grid(&mut hist_grid, grid_w, grid_h, 2, 1);
        if show_extend {
            blur_heatmap_grid(&mut ext_grid, grid_w, grid_h, 2, 0);
        }

        let navy_bg = [0.039_f32, 0.075, 0.125, 0.24 * opacity];
        let mut pixels = vec![0u32; grid_w * grid_h];
        for r in 0..grid_h {
            let row_off = r * grid_w;
            for c in 0..grid_w {
                let idx = row_off + c;
                let hi = hist_grid[idx];
                if c >= now_col && show_extend {
                    let ei = ext_grid[idx];
                    if ei > 0.015 {
                        let boost = if ei >= 0.86 {
                            0.56
                        } else if ei >= 0.65 {
                            0.34
                        } else {
                            0.20
                        };
                        let col = heatmap_colour(ei as f64, hm.palette, opacity * boost);
                        pixels[idx] = super::heatmap_tex::composite_premul_bgra(navy_bg, col);
                    } else {
                        pixels[idx] = super::heatmap_tex::pack_premul_bgra(navy_bg);
                    }
                } else if hi > 0.015 {
                    let col = heatmap_colour(hi as f64, hm.palette, opacity);
                    pixels[idx] = super::heatmap_tex::pack_premul_bgra(col);
                }
            }
        }

        if tex_w_px >= 2.0 {
            self.draw_heatmap.draw(
                cx,
                &mut self.heatmap_tex,
                rect(plot_left, plot_top, tex_w_px, tex_h_px),
                grid_w,
                grid_h,
                pixels,
            );
        }

        if show_extend {
            // Subtle vertical divider separating historical trails from live projection.
            self.paint.face(
                cx,
                rect(now_x, plot_top, 1.0, plot.size.y),
                [1.0, 1.0, 1.0, 0.14],
                0.0,
            );
        }
    }

    /// Paints the resizable right-edge Bookmap DOM column ON TOP of candles and series so
    /// candles scrolling past the left divider remain cleanly hidden underneath the DOM panel.
    pub(super) fn paint_heatmap_dom(&mut self, cx: &mut Cx2d, style: &Style, scale: &PriceScale) {
        let hm = &style.look.heatmap;
        if !hm.show_dom || self.heatmap.is_empty() {
            return;
        }
        let plot = self.plot;
        let dom_w = self.heatmap_dom_width_px();
        if dom_w < 20.0 {
            return;
        }
        let plot_left = plot.pos.x;
        let plot_right = plot.pos.x + plot.size.x;
        let plot_top = plot.pos.y;
        let plot_bottom = plot.pos.y + plot.size.y;
        let dom_left = (plot_right - dom_w).max(plot_left);

        let Some(latest) = self.heatmap.iter(self.replay_until()).last().cloned() else {
            return;
        };

        let step = self.heatmap_row_step(scale);
        let half_step = step * 0.5;
        let grouped = rebin_depth(&latest.bins, step);
        let mut norm_vols: Vec<f64> = grouped
            .iter()
            .filter_map(|&(price, bid, ask)| {
                if price + half_step >= scale.bottom && price - half_step <= scale.top {
                    let v = bid + ask;
                    (v > 0.0).then_some(v)
                } else {
                    None
                }
            })
            .collect();
        if norm_vols.is_empty() {
            return;
        }
        norm_vols.sort_by(f64::total_cmp);
        let p95_idx = ((norm_vols.len() - 1) as f64 * 0.95).round() as usize;
        let norm = norm_vols[p95_idx.min(norm_vols.len() - 1)].max(1e-9);
        let opacity = hm.opacity.clamp(0.15, 1.0) as f32;

        // Opaque chart background first so candles/wicks underneath are completely masked.
        self.paint.face(
            cx,
            rect(dom_left, plot_top, dom_w, plot.size.y),
            style.ground,
            0.0,
        );
        // Clean Bookmap DOM tint pinned next to the price scale (resizable via left border).
        self.paint.face(
            cx,
            rect(dom_left, plot_top, dom_w, plot.size.y),
            [0.039, 0.075, 0.125, 0.58 * opacity],
            0.0,
        );
        let (div_w, div_col) = if self.heatmap_dom_drag.is_some() || self.heatmap_dom_hover {
            (2.0, alpha(self.palette.accent, 0.85))
        } else {
            (1.0, [1.0, 1.0, 1.0, 0.18])
        };
        self.paint.face(
            cx,
            rect(dom_left, plot_top, div_w, plot.size.y),
            div_col,
            0.0,
        );
        // Reserve a dedicated right text column with a 6px gap so volume labels never overlap bars.
        let label_w = if dom_w >= 86.0 { 44.0 } else { 0.0 };
        let label_gap = if label_w > 0.0 { 6.0 } else { 0.0 };
        let max_bar = (dom_w - label_w - label_gap - 6.0).max(12.0);
        let mut best_bid: Option<(f64, f64)> = None;
        let mut best_ask: Option<(f64, f64)> = None;
        for &(price, bid, ask) in &grouped {
            if price + half_step < scale.bottom || price - half_step > scale.top {
                continue;
            }
            let vol = bid + ask;
            if vol <= 0.0 {
                continue;
            }
            let frac = (vol / norm).clamp(0.0, 1.0).powf(0.65);
            if frac < 0.05 {
                continue;
            }
            let y_hi = (plot_top + scale.y_of(price + half_step)).clamp(plot_top, plot_bottom);
            let y_lo = (plot_top + scale.y_of(price - half_step)).clamp(plot_top, plot_bottom);
            let h = (y_lo - y_hi - 0.8).max(1.5);
            let w = (frac * max_bar).max(2.0);
            let is_ask = ask >= bid;
            let base = if is_ask {
                [0.851, 0.220, 0.353, 1.0] // #d9385a crimson Ask
            } else {
                [0.063, 0.725, 0.506, 1.0] // #10b981 emerald Bid
            };
            let bar_a = ((0.42 + frac * 0.54) as f32) * opacity;
            self.paint.face(
                cx,
                rect(dom_left + 2.0, y_hi + 0.4, w, h),
                alpha(base, bar_a),
                0.5,
            );
            if is_ask {
                if best_ask.is_none_or(|b| vol > b.0) {
                    best_ask = Some((vol, y_hi + h * 0.5));
                }
            } else if best_bid.is_none_or(|b| vol > b.0) {
                best_bid = Some((vol, y_hi + h * 0.5));
            }
        }
        if label_w > 0.0 {
            let label_x = dom_left + 2.0 + max_bar + label_gap;
            for (best, ink) in [
                (best_ask, [1.0, 0.72, 0.78, 0.95]),
                (best_bid, [0.58, 0.98, 0.82, 0.95]),
            ] {
                if let Some((vol, mid_y)) = best {
                    let lbl = format_number(vol);
                    self.paint.text(
                        cx,
                        &lbl,
                        rect(label_x, mid_y - 6.0, label_w, 12.0),
                        1.0,
                        (9.0, Weight::Semibold, ink),
                    );
                }
            }
        }
    }
}

/// Groups fine snapshot bins onto the chart's current display price step.
fn rebin_depth(bins: &[zt_studies::market::heatmap::DepthBin], step: f64) -> Vec<(f64, f64, f64)> {
    let mut map: std::collections::BTreeMap<i64, (f64, f64)> = std::collections::BTreeMap::new();
    for bin in bins {
        let key = (bin.price / step).round() as i64;
        let e = map.entry(key).or_insert((0.0, 0.0));
        e.0 += bin.bid;
        e.1 += bin.ask;
    }
    map.into_iter()
        .map(|(k, (b, a))| (((k as f64) * step * 1e8).round() / 1e8, b, a))
        .collect()
}

/// Linearly interpolates between two RGB colours with explicit alpha.
fn lerp_rgba(a: [f32; 3], b: [f32; 3], t: f32, alpha_v: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        alpha_v.clamp(0.0, 1.0),
    ]
}

/// Bookmap / Thermal / Ice colour ramp for Liquidity Heatmap cells.
fn heatmap_colour(
    intensity: f64,
    palette: zt_application::chart_settings::HeatmapPalette,
    opacity: f32,
) -> Rgba {
    use zt_application::chart_settings::HeatmapPalette;
    let t = intensity.clamp(0.0, 1.0) as f32;
    match palette {
        HeatmapPalette::Bookmap => {
            // Classic Bookmap: deep navy -> steel blue -> cyan-blue -> warm gold -> hot orange-red.
            let navy = [0.047, 0.118, 0.200];
            let steel = [0.106, 0.310, 0.478];
            let cyan = [0.220, 0.560, 0.770];
            let gold = [0.961, 0.773, 0.259];
            let orange = [0.976, 0.451, 0.086];
            let red = [0.937, 0.267, 0.267];
            if t < 0.30 {
                let k = t / 0.30;
                lerp_rgba(navy, steel, k, (0.30 + k * 0.26) * opacity)
            } else if t < 0.56 {
                let k = (t - 0.30) / 0.26;
                lerp_rgba(steel, cyan, k, (0.56 + k * 0.16) * opacity)
            } else if t < 0.78 {
                let k = (t - 0.56) / 0.22;
                lerp_rgba(cyan, gold, k, (0.72 + k * 0.16) * opacity)
            } else if t < 0.90 {
                let k = (t - 0.78) / 0.12;
                lerp_rgba(gold, orange, k, (0.88 + k * 0.07) * opacity)
            } else {
                let k = (t - 0.90) / 0.10;
                lerp_rgba(orange, red, k, (0.95 + k * 0.05) * opacity)
            }
        }
        HeatmapPalette::Thermal => {
            let indigo = [0.118, 0.227, 0.541];
            let cyan = [0.024, 0.714, 0.831];
            let gold = [0.992, 0.878, 0.278];
            let hot = [1.0, 0.98, 0.88];
            if t < 0.50 {
                let k = t / 0.50;
                lerp_rgba(indigo, cyan, k, (0.30 + k * 0.35) * opacity)
            } else if t < 0.85 {
                let k = (t - 0.50) / 0.35;
                lerp_rgba(cyan, gold, k, (0.65 + k * 0.25) * opacity)
            } else {
                let k = (t - 0.85) / 0.15;
                lerp_rgba(gold, hot, k, (0.90 + k * 0.10) * opacity)
            }
        }
        HeatmapPalette::Ice => {
            let slate = [0.078, 0.145, 0.235];
            let sky = [0.220, 0.620, 0.890];
            let white = [0.930, 0.975, 1.0];
            if t < 0.65 {
                let k = t / 0.65;
                lerp_rgba(slate, sky, k, (0.28 + k * 0.44) * opacity)
            } else {
                let k = (t - 0.65) / 0.35;
                lerp_rgba(sky, white, k, (0.72 + k * 0.26) * opacity)
            }
        }
    }
}

struct FootprintBarCtx {
    buy_col: Rgba,
    sell_col: Rgba,
    poc_col: Rgba,
    plot: Rect,
    delta_mode: bool,
    font_size: f64,
}

struct WindowColData {
    time_label: String,
    hovered: bool,
    rising: bool,
    delta: f64,
    max_abs_delta: f64,
    low: f64,
    high: f64,
    body_lo: f64,
    body_hi: f64,
    by_key: HashMap<i64, (FootprintRow, bool)>,
}

struct WindowOverlayCtx {
    x: f64,
    y: f64,
    price_w: f64,
    col_w: f64,
    header_h: f64,
    row_h: f64,
    footer_h: f64,
    card_w: f64,
    card_h: f64,
    body_top: f64,
    foot_top: f64,
    step: f64,
    hover_price: f64,
    buy_col: Rgba,
    sell_col: Rgba,
    poc_col: Rgba,
}

/// Fast separable tent-blur (`[0.2, 0.6, 0.2]`) on a 2D intensity grid so adjacent heatmap
/// cells blend smoothly along the colormap without dark seams or hard blocky steps.
fn blur_heatmap_grid(grid: &mut [f32], w: usize, h: usize, v_passes: usize, h_passes: usize) {
    if w < 3 || h < 3 || grid.len() != w * h {
        return;
    }
    let mut tmp = vec![0.0_f32; w * h];
    for _ in 0..v_passes {
        for r in 0..h {
            let r_up = r.saturating_sub(1);
            let r_dn = (r + 1).min(h - 1);
            let off_u = r_up * w;
            let off = r * w;
            let off_d = r_dn * w;
            for c in 0..w {
                tmp[off + c] =
                    0.22 * grid[off_u + c] + 0.56 * grid[off + c] + 0.22 * grid[off_d + c];
            }
        }
        grid.copy_from_slice(&tmp);
    }
    for _ in 0..h_passes {
        for r in 0..h {
            let off = r * w;
            for c in 0..w {
                let c_l = c.saturating_sub(1);
                let c_r = (c + 1).min(w - 1);
                tmp[off + c] =
                    0.20 * grid[off + c_l] + 0.60 * grid[off + c] + 0.20 * grid[off + c_r];
            }
        }
        grid.copy_from_slice(&tmp);
    }
}
