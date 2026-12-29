//! Notched quick-lot slider, matching the old terminal's `NotchedSlider`:
//! notches act as visual references with gentle magnetic snap, while dragging between
//! notches smoothly interpolates any intermediate volume rounded to `step`.
use makepad_widgets::*;
use zt_ui::{
    components::{rect, DrawBox, Painter, Weight},
    tokens::{alpha, Theme},
};

pub const DEFAULT_NOTCHES: &[(f64, &str)] = &[
    (0.01, "0.01"),
    (0.05, "0.05"),
    (0.1, "0.1"),
    (0.25, "0.25"),
    (0.5, "0.5"),
    (1.0, "1"),
    (2.0, "2"),
    (5.0, "5"),
];

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.LotSliderBase = #(LotSlider::register_widget(vm))
        mod.widgets.LotSlider = set_type_default() do mod.widgets.LotSliderBase{
            width: Fill height: 32
        }
    }
}
use dsl::script_mod as slider_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    slider_script_mod(vm);
}

#[derive(Clone, Debug, Default)]
pub enum LotSliderAction {
    Changed(f64),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct LotSlider {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    #[redraw]
    #[live]
    draw_area: DrawBox,
    #[live]
    paint: Painter,
    #[rust(0.01)]
    value: f64,
    #[rust(0.01)]
    step: f64,
    #[rust]
    custom_notches: Vec<(f64, String)>,
    #[rust]
    dragging: bool,
    #[rust]
    hover: bool,
}

impl LotSlider {
    fn notch_count(&self) -> usize {
        if self.custom_notches.len() >= 2 {
            self.custom_notches.len()
        } else {
            DEFAULT_NOTCHES.len()
        }
    }

    fn notch(&self, idx: usize) -> (f64, &str) {
        if self.custom_notches.len() >= 2 {
            let (v, ref s) = self.custom_notches[idx];
            (v, s.as_str())
        } else {
            DEFAULT_NOTCHES[idx]
        }
    }

    /// Maps `value` piecewise-linearly onto `0.0..=1.0` across the notches.
    fn frac_of(&self, value: f64) -> f64 {
        let n = self.notch_count();
        if n < 2 {
            return 0.0;
        }
        let first = self.notch(0).0;
        let last = self.notch(n - 1).0;
        if (last - first).abs() <= 1e-12 {
            return 1.0;
        }
        if value <= first {
            return 0.0;
        }
        if value >= last {
            return 1.0;
        }
        for i in 0..n - 1 {
            let a = self.notch(i).0;
            let b = self.notch(i + 1).0;
            if value >= a && value <= b && (b - a).abs() > 1e-12 {
                let local = (value - a) / (b - a);
                return (i as f64 + local) / (n - 1) as f64;
            }
        }
        ((value - first) / (last - first)).clamp(0.0, 1.0)
    }

    /// Maps pointer `abs_x` onto a value: gently snaps within 6px of a notch,
    /// otherwise interpolates smoothly between adjacent notches rounded to `step`.
    fn value_at(&self, cx: &Cx, abs_x: f64) -> f64 {
        let area = self.draw_area.area().rect(cx);
        let pad = 10.0;
        let span = (area.size.x - pad * 2.0).max(1.0);
        let n = self.notch_count();
        let min_v = self.notch(0).0;
        let max_v = self.notch(n - 1).0;
        if (max_v - min_v).abs() <= 1e-12 {
            return min_v;
        }
        let x = (abs_x - (area.pos.x + pad)).clamp(0.0, span);
        // Gentle magnetic snap within 6px of any notch.
        for i in 0..n {
            let nx = span * (i as f64 / (n - 1) as f64);
            if (x - nx).abs() <= 6.0 {
                return self.notch(i).0;
            }
        }
        let pos = (x / span) * (n - 1) as f64;
        let i = (pos.floor() as usize).min(n - 2);
        let local = (pos - i as f64).clamp(0.0, 1.0);
        let a = self.notch(i).0;
        let b = self.notch(i + 1).0;
        let raw = if (b - a).abs() > 1e-12 {
            a + (b - a) * local
        } else {
            min_v + (max_v - min_v) * (x / span)
        };
        let step = self.step.max(1e-6);
        let snapped = (raw / step).round() * step;
        ((snapped.clamp(min_v, max_v)) * 100_000.0).round() / 100_000.0
    }

    fn pick_at(&mut self, cx: &mut Cx, abs_x: f64) {
        let next = self.value_at(cx, abs_x);
        if (next - self.value).abs() > 1e-9 {
            self.value = next;
            cx.widget_action(self.uid, LotSliderAction::Changed(next));
            self.redraw(cx);
        }
    }
}

impl Widget for LotSlider {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        match event.hits(cx, self.draw_area.area()) {
            Hit::FingerHoverIn(_) | Hit::FingerHoverOver(_) => {
                cx.set_cursor(MouseCursor::Hand);
                if !self.hover {
                    self.hover = true;
                    self.redraw(cx);
                }
            }
            Hit::FingerHoverOut(_) => {
                if self.hover {
                    self.hover = false;
                    self.redraw(cx);
                }
            }
            Hit::FingerDown(press) if press.is_primary_hit() => {
                self.dragging = true;
                cx.claim_finger_drag(press.digit_id);
                cx.set_cursor(MouseCursor::Grabbing);
                self.pick_at(cx, press.abs.x);
            }
            Hit::FingerMove(press) if self.dragging => {
                cx.set_cursor(MouseCursor::Grabbing);
                self.pick_at(cx, press.abs.x);
            }
            Hit::FingerUp(_) if self.dragging => {
                self.dragging = false;
                cx.set_cursor(MouseCursor::Default);
                self.redraw(cx);
            }
            _ => {}
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let at = cx.walk_turtle(walk);
        self.draw_area.draw_abs(cx, at);
        let look = Theme::current(cx).palette();
        let pad = 10.0;
        let track_x = at.pos.x + pad;
        let track_w = (at.size.x - pad * 2.0).max(1.0);
        let track_y = at.pos.y + 9.0;
        let n = self.notch_count();
        let frac = self.frac_of(self.value);
        let thumb_x = track_x + track_w * frac;

        // Background track
        self.paint.face(
            cx,
            rect(track_x, track_y - 1.5, track_w, 3.0),
            alpha(look.foreground, 0.14),
            1.5,
        );
        // Active track
        if thumb_x > track_x {
            self.paint.face(
                cx,
                rect(track_x, track_y - 1.5, thumb_x - track_x, 3.0),
                look.accent,
                1.5,
            );
        }
        // Notches and labels
        for i in 0..n {
            let (nv, lbl) = self.notch(i);
            let lbl = lbl.to_string();
            let nf = i as f64 / (n - 1) as f64;
            let nx = track_x + track_w * nf;
            let active = nf <= frac + 1e-4;
            let exact = (self.value - nv).abs() <= self.step * 0.4;
            let dot_col = if active {
                look.accent
            } else {
                alpha(look.foreground, 0.25)
            };
            self.paint
                .face(cx, rect(nx - 1.5, track_y - 2.5, 3.0, 5.0), dot_col, 1.5);
            let ink = if exact { look.foreground } else { look.muted };
            let weight = if exact {
                Weight::Medium
            } else {
                Weight::Regular
            };
            let align = if i == 0 {
                0.0
            } else if i == n - 1 {
                1.0
            } else {
                0.5
            };
            let lx = if i == 0 {
                track_x - 4.0
            } else if i == n - 1 {
                nx - 26.0
            } else {
                nx - 15.0
            };
            self.paint.text(
                cx,
                &lbl,
                rect(lx, at.pos.y + 17.0, 30.0, 13.0),
                align,
                (9.0, weight, ink),
            );
        }
        // Thumb
        let r = if self.dragging || self.hover {
            6.5
        } else {
            5.5
        };
        self.paint.outlined(
            cx,
            rect(thumb_x - r, track_y - r, r * 2.0, r * 2.0),
            look.surface,
            r,
            look.accent,
        );
        self.paint.face(
            cx,
            rect(thumb_x - 2.5, track_y - 2.5, 5.0, 5.0),
            look.accent,
            2.5,
        );
        DrawStep::done()
    }
}

impl LotSliderRef {
    pub fn set_value(&self, cx: &mut Cx, value: f64) {
        if let Some(mut slider) = self.borrow_mut() {
            if !slider.dragging && (slider.value - value).abs() > 1e-6 {
                slider.value = value;
                slider.redraw(cx);
            }
        }
    }

    pub fn set_config(&self, cx: &mut Cx, notches: Vec<(f64, String)>, step: f64, value: f64) {
        if let Some(mut slider) = self.borrow_mut() {
            if slider.dragging {
                return;
            }
            let changed = slider.custom_notches != notches
                || (slider.step - step).abs() > 1e-9
                || (slider.value - value).abs() > 1e-6;
            if changed {
                slider.custom_notches = notches;
                slider.step = step.max(1e-6);
                slider.value = value;
                slider.redraw(cx);
            }
        }
    }

    pub fn changed(&self, actions: &Actions) -> Option<f64> {
        actions
            .filter_widget_actions_cast::<LotSliderAction>(self.widget_uid())
            .find_map(|action| match action {
                LotSliderAction::Changed(v) => Some(v),
                _ => None,
            })
    }
}
