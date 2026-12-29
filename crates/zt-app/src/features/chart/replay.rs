//! Bar replay on one chart: the candles after the cursor are put aside and come back one by
//! one. Only closed candles are shown, so nothing after the cursor is ever drawn, and live
//! prices wait until the replay ends.
use super::{CandleChart, ChartAction};
use crate::i18n::Message;
use makepad_widgets::*;
use zt_core::market::{Candle, Timeframe};
use zt_core::trading::replay_steps::forming;
use zt_ui::components::{rect, Weight};

#[derive(Default)]
pub struct Replay {
    /// The candles after the cursor, oldest first.
    hidden: Vec<Candle>,
    /// The cursor: the moment the newest shown candle closed, or a moment inside the bar
    /// that is forming.
    until: i64,
    /// The newest shown candle is the forming bar, built from one-minute candles; the real
    /// one is still among the hidden.
    forming: bool,
    spread: f64,
}

impl CandleChart {
    /// The forming bar goes, so the candles are only real ones again.
    fn drop_forming(&mut self) {
        if let Some(replay) = self.replay.as_mut().filter(|one| one.forming) {
            replay.forming = false;
            self.candles.pop();
        }
    }

    /// Shows only the candles closed at `until`, and keeps the rest aside.
    pub fn replay_to(&mut self, cx: &mut Cx, until: i64) {
        self.replay_to_fine(cx, until, None);
    }

    /// Replays from candles read around `until`, far from what the chart had: a chosen date or
    /// a random start.
    pub fn replay_history(
        &mut self,
        cx: &mut Cx,
        timeframe: Timeframe,
        candles: Vec<Candle>,
        until: i64,
    ) {
        self.replay = Some(Replay {
            until,
            spread: self.replay.as_ref().map_or_else(
                || self.quote.map_or(0.0, |(bid, ask)| (ask - bid).max(0.0)),
                |one| one.spread,
            ),
            ..Replay::default()
        });
        self.set_candles(cx, timeframe, candles);
    }

    /// As `replay_to`, and with one-minute candles the bar under the cursor shows as it stood.
    pub fn replay_to_fine(&mut self, cx: &mut Cx, until: i64, fine: Option<&[Candle]>) {
        let shown_before = self.candles.len() as i64;
        let follows = self.view.right >= shown_before as f64 - 1.0;
        self.drop_forming();
        let seconds = self.bar_seconds();
        let mut replay = self.replay.take().unwrap_or_else(|| Replay {
            spread: self.quote.map_or(0.0, |(bid, ask)| (ask - bid).max(0.0)),
            ..Replay::default()
        });
        let mut all = std::mem::take(&mut self.candles);
        all.append(&mut replay.hidden);
        let cut = all.partition_point(|one| one.time.value() + seconds <= until);
        replay.hidden = all.split_off(cut);
        self.candles = all;
        replay.until = until;
        let open = replay.hidden.first().map(|one| one.time.value());
        if let (Some(fine), Some(open)) = (fine, open.filter(|open| *open < until)) {
            if let Some(bar) = forming(fine, open, until) {
                self.candles.push(bar);
                replay.forming = true;
            }
        }
        let moved = self.candles.len() as i64 - shown_before;
        self.quote = self
            .candles
            .last()
            .map(|bar| (bar.close, bar.close + replay.spread));
        self.replay = Some(replay);
        if follows && moved != 0 {
            self.view.shift(moved);
        }
        self.studies.forget();
        self.redraw(cx);
    }

    /// One candle back, keeping at least one shown.
    pub fn replay_back(&mut self, cx: &mut Cx) {
        self.drop_forming();
        if let (Some(until), true) = (self.replay_until(), self.candles.len() > 1) {
            let previous = self.candles[self.candles.len() - 2];
            let close = previous.time.value() + self.bar_seconds();
            self.replay_to(cx, close.min(until - 1));
        }
    }

    /// One candle forward; false when none is left.
    pub fn replay_step(&mut self, cx: &mut Cx) -> bool {
        match self.replay_next() {
            Some(next) => {
                self.replay_to(cx, next);
                true
            }
            None => false,
        }
    }

    /// The candles come back; live prices are shown again with the next update.
    pub fn stop_replay(&mut self, cx: &mut Cx) {
        self.drop_forming();
        if let Some(mut replay) = self.replay.take() {
            self.quote = None;
            self.candles.append(&mut replay.hidden);
            self.studies.forget();
            self.needs_reset = true;
            self.redraw(cx);
        }
    }

    /// When the newest shown candle closed, while replaying.
    pub fn replay_until(&self) -> Option<i64> {
        self.replay.as_ref().map(|one| one.until)
    }

    /// The close of the first candle still put aside.
    pub fn replay_next(&self) -> Option<i64> {
        let replay = self.replay.as_ref()?;
        replay
            .hidden
            .first()
            .map(|one| one.time.value() + self.bar_seconds())
    }

    /// The next tap on the chart chooses where the replay starts. While choosing, every candle
    /// is shown again, as in the old app; moving and zooming still work.
    pub fn set_picking(&mut self, cx: &mut Cx, on: bool) {
        if self.picking == on {
            return;
        }
        self.picking = on;
        self.drop_forming();
        match (on, self.replay_until()) {
            (true, Some(_)) => {
                if let Some(replay) = self.replay.as_mut() {
                    self.candles.append(&mut replay.hidden);
                }
                self.studies.forget();
            }
            (false, Some(until)) => self.replay_to(cx, until),
            _ => {}
        }
        self.redraw(cx);
    }

    pub fn is_picking(&self) -> bool {
        self.picking
    }

    /// Back to the close of the first loaded candle.
    pub fn replay_reset(&mut self, cx: &mut Cx) {
        if let (Some(first), true) = (self.candles.first().copied(), self.replay.is_some()) {
            let close = first.time.value() + self.bar_seconds();
            self.replay_to(cx, close);
        }
    }

    /// The candle under `x`, or under the replay's cursor.
    fn picked_index(&self, x: Option<f64>) -> Option<usize> {
        let last = self.candles.len().checked_sub(1)?;
        let index = match x {
            Some(x) => self.view.index_at(x - self.plot.pos.x).round(),
            None => {
                let until = self.replay_until()?;
                let seconds = self.bar_seconds();
                let shown = self
                    .candles
                    .partition_point(|one| one.time.value() + seconds <= until);
                shown.checked_sub(1)? as f64
            }
        };
        Some(index.clamp(0.0, last as f64) as usize)
    }

    /// A tap while choosing: the close of the candle under it.
    pub(super) fn pick_at(&mut self, cx: &mut Cx, x: f64) -> bool {
        let Some(index) = self.picked_index(Some(x)) else {
            return false;
        };
        self.picking = false;
        let close = self.candles[index].time.value() + self.bar_seconds();
        cx.widget_action(self.uid, ChartAction::Picked(close));
        true
    }

    /// The line at the candle to choose, a tint over what would be hidden, and how to choose.
    pub(super) fn paint_picker(&mut self, cx: &mut Cx2d) {
        if !self.picking {
            return;
        }
        let inside = self.crosshair.filter(|at| self.plot.contains(*at));
        let Some(index) = self.picked_index(inside.map(|at| at.x)) else {
            return;
        };
        let plot = self.plot;
        let x = plot.pos.x + self.view.width - (self.view.right - index as f64) * self.view.spacing;
        let palette = self.palette;
        self.paint.layer(cx);
        cx.push_clip_rect(plot);
        let right = plot.pos.x + plot.size.x;
        if x < right {
            let tint = rect(x, plot.pos.y, right - x, plot.size.y);
            self.paint.face(cx, tint, palette.accent_tint, 0.0);
        }
        let line = rect(x.round() - 0.5, plot.pos.y, 1.0, plot.size.y);
        self.paint.face(cx, line, palette.accent, 0.0);
        let hint = self.locale.text(Message::ReplayPickHint);
        let size = 10.0;
        let wide = self.paint.measure(cx, hint, size, Weight::Regular).x + 16.0;
        let card = rect(
            plot.pos.x + (plot.size.x - wide) / 2.0,
            plot.pos.y + 44.0,
            wide,
            22.0,
        );
        self.paint
            .outlined(cx, card, palette.surface, 4.0, palette.accent);
        self.paint
            .text(cx, hint, card, 0.5, (size, Weight::Regular, palette.accent));
        cx.pop_clip_rect();
    }
}
