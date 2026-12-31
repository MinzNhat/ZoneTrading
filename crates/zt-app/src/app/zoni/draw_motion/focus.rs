//! Wait, initial focus, and wave scrolling phases of `DrawMotion`.

use super::*;

impl DrawMotion {
    /// Waits for active user chart interaction to finish before starting wave 0.
    pub(super) fn tick_wait_user(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        now: f64,
        mut cursors: Vec<CursorLook>,
        place: usize,
    ) -> (Vec<CursorLook>, Option<DrawOutcome>) {
        let mut busy = false;
        app.with_pane(cx, place, |cx, pane| {
            busy = pane.is_user_interacting(cx);
        });
        if !busy {
            self.last_progress_at = now;
            self.phase = MotionPhase::ScrollWave {
                wave_idx: 0,
                started: false,
                began: now,
                drag_from: self.lead_pos,
                drag_to: self.lead_pos,
                history_since: None,
                pans: 0,
            };
        }
        cursors.push(CursorLook {
            at: self.lead_pos,
            label: cursor_name(0),
            shown: 1.0,
            ..CursorLook::default()
        });
        (cursors, None)
    }

    /// Runs the optional initial viewport focus animation before scrolling waves.
    pub(super) fn tick_initial_focus(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        now: f64,
        mut cursors: Vec<CursorLook>,
        place: usize,
    ) -> (Vec<CursorLook>, Option<DrawOutcome>) {
        let MotionPhase::InitialFocus {
            area,
            started,
            began,
            drag_from,
            drag_to,
        } = &mut self.phase
        else {
            return (cursors, None);
        };
        let area = *area;
        let mut busy = false;
        let mut plot = Rect::default();
        app.with_pane(cx, place, |cx, pane| {
            busy = pane.is_user_interacting(cx);
            plot = pane.plot_rect(cx);
        });
        if !*started {
            if busy {
                cursors.push(CursorLook {
                    at: self.lead_pos,
                    label: cursor_name(0),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                return (cursors, None);
            }
            *started = true;
            *began = now;
            let center = plot.pos + plot.size * 0.5;
            *drag_from = center + dvec2(36.0, 0.0);
            *drag_to = center - dvec2(36.0, 0.0);
            app.with_pane(cx, place, |cx, pane| {
                pane.focus_area_animated(
                    cx,
                    area.from_time,
                    area.to_time,
                    area.low,
                    area.high,
                    PAN_DURATION_SECS,
                );
            });
        }
        let t = ((now - *began) / PAN_DURATION_SECS).clamp(0.0, 1.0);
        self.lead_pos = lerp_pt(*drag_from, *drag_to, ease_out_cubic(t));
        let mut animating = false;
        app.with_pane(cx, place, |cx, pane| {
            animating = pane.is_viewport_animating(cx);
        });
        cursors.push(CursorLook {
            at: self.lead_pos,
            label: cursor_name(0),
            press: if t < 0.85 { 0.35 } else { 0.0 },
            shown: 1.0,
            ..CursorLook::default()
        });
        if t >= 1.0 && !animating {
            self.last_progress_at = now;
            self.phase = MotionPhase::ScrollWave {
                wave_idx: 0,
                started: false,
                began: now,
                drag_from: self.lead_pos,
                drag_to: self.lead_pos,
                history_since: None,
                pans: 0,
            };
        }
        (cursors, None)
    }

    /// Scrolls the viewport to the current wave before picking its drawing tool.
    pub(super) fn tick_scroll_wave(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        now: f64,
        mut cursors: Vec<CursorLook>,
        place: usize,
    ) -> (Vec<CursorLook>, Option<DrawOutcome>) {
        let MotionPhase::ScrollWave {
            wave_idx,
            started,
            began,
            drag_from,
            drag_to,
            history_since,
            pans,
        } = &mut self.phase
        else {
            return (cursors, None);
        };
        let w_idx = *wave_idx;
        if w_idx >= self.waves.len() {
            let target = app.ui.drawing_rail(cx, ids!(drawing_rail)).pointer_spot();
            self.phase = MotionPhase::ReturnPointer {
                target,
                began: now,
                from: self.lead_pos,
                tapped: false,
            };
            return (cursors, None);
        }
        if !*started {
            let wave = &self.waves[w_idx];
            let mut pts = Vec::new();
            for &idx in &wave.indices {
                pts.push(self.items[idx].a);
                pts.push(self.items[idx].b);
            }
            let mut inside = false;
            let mut plot = Rect::default();
            app.with_pane(cx, place, |cx, pane| {
                inside = pane.points_in_view(cx, &pts, VIEWPORT_MARGIN_FRAC);
                plot = pane.plot_rect(cx);
            });
            // A point before the oldest loaded candle cannot be reached by scrolling: the
            // chart loads older candles first, so the cursor never draws at the chart's edge.
            let earliest = pts
                .iter()
                .map(|(time, _)| *time)
                .filter(|time| time.is_finite())
                .fold(f64::INFINITY, f64::min);
            let mut oldest = None;
            app.with_chart(cx, place, |_, chart| oldest = chart.oldest_time());
            let short = oldest.is_some_and(|first| earliest < first as f64)
                && !app.market.history_complete(place);
            let waited = history_since.map_or(0.0, |since| now - since);
            if !inside && short && waited < HISTORY_WAIT_SECS {
                if history_since.is_none() {
                    *history_since = Some(now);
                }
                app.market.load_older_before(cx, place, oldest);
                self.last_progress_at = now;
                cursors.push(CursorLook {
                    at: self.lead_pos,
                    label: cursor_name(0),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                return (cursors, None);
            }
            if inside {
                self.last_progress_at = now;
                self.enter_sub_wave(app, cx, w_idx, 0, now);
                cursors.push(CursorLook {
                    at: self.lead_pos,
                    label: cursor_name(0),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                return (cursors, None);
            }
            *started = true;
            *began = now;
            *pans += 1;
            let center = plot.pos + plot.size * 0.5;
            *drag_from = center + dvec2(42.0, 0.0);
            *drag_to = center - dvec2(42.0, 0.0);
            let focus = wave.focus;
            app.with_pane(cx, place, |cx, pane| {
                pane.focus_area_animated(
                    cx,
                    focus.from_time,
                    focus.to_time,
                    focus.low,
                    focus.high,
                    PAN_DURATION_SECS,
                );
            });
        }
        let t = ((now - *began) / PAN_DURATION_SECS).clamp(0.0, 1.0);
        self.lead_pos = lerp_pt(*drag_from, *drag_to, ease_out_cubic(t));
        let mut animating = false;
        app.with_pane(cx, place, |cx, pane| {
            animating = pane.is_viewport_animating(cx);
        });
        cursors.push(CursorLook {
            at: self.lead_pos,
            label: cursor_name(0),
            press: if t < 0.85 { 0.35 } else { 0.0 },
            shown: 1.0,
            ..CursorLook::default()
        });
        if t >= 1.0 && !animating {
            self.last_progress_at = now;
            // Not in view after the first pan (the chart was still loading): pan once more.
            if *pans < 2 {
                let wave = &self.waves[w_idx];
                let pts: Vec<(f64, f64)> = wave
                    .indices
                    .iter()
                    .flat_map(|&idx| [self.items[idx].a, self.items[idx].b])
                    .collect();
                let mut inside = false;
                app.with_pane(cx, place, |cx, pane| {
                    inside = pane.points_in_view(cx, &pts, VIEWPORT_MARGIN_FRAC);
                });
                if !inside {
                    *started = false;
                    return (cursors, None);
                }
            }
            self.enter_sub_wave(app, cx, w_idx, 0, now);
        }
        (cursors, None)
    }
}

/// Longest wait for older candles before drawing a point that lies before them.
const HISTORY_WAIT_SECS: f64 = 8.0;
