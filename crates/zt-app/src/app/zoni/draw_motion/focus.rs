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
            self.enter_sub_wave(app, cx, w_idx, 0, now);
        }
        (cursors, None)
    }
}
