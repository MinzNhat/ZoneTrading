//! The quick ring on the chart: a right-button drag opens eight places around where it began;
//! letting go over one picks it. The app says what each place shows and does what was picked.
use super::{stroke::Blade, CandleChart, ChartAction};
use makepad_widgets::*;
use zt_application::preferences::quick_ring::{place_at, PLACES, SETTINGS};
use zt_ui::{
    components::{rect, Icon, Weight},
    tokens::{alpha, WHITE},
};

/// How far the pointer travels before a right press becomes the ring rather than the menu.
const OPEN_AFTER: f64 = 10.0;
/// The empty middle of the ring.
const INNER: f64 = 34.0;
/// The ring's outer edge.
const OUTER: f64 = 104.0;
/// Pixels between neighbouring blades.
const GAP: f64 = 4.0;
/// Within this of the centre nothing is picked.
const DEAD: f64 = 24.0;
/// The pointer's dot stays this far inside the outer edge.
const KNOB_REACH: f64 = OUTER - 10.0;
const KNOB_SIZE: f64 = 10.0;
/// Seconds the ring takes to open, and to fade once let go.
const OPEN_TIME: f64 = 0.16;
const FADE_TIME: f64 = 0.18;

/// A right press on the chart: where it began, where the pointer is, whether the ring has
/// opened and when.
#[derive(Clone, Copy, Debug)]
pub(super) struct RingDrag {
    pub from: DVec2,
    pub at: DVec2,
    pub open: bool,
    pub opened: f64,
    /// Where the pointer's dot is, from the ring's centre: it follows each move of the
    /// pointer but never leaves the ring, so coming back from far away needs no long trip.
    pub knob: DVec2,
    /// Where the real pointer was pinned when the ring opened.
    pub pinned: DVec2,
}

/// The dot moved by `by`, kept inside the ring.
fn kept(knob: DVec2, by: DVec2) -> DVec2 {
    let next = knob + by;
    let reach = next.length();
    if reach > KNOB_REACH {
        next * (KNOB_REACH / reach)
    } else {
        next
    }
}

impl CandleChart {
    /// What each place shows, from the top clockwise; the settings place needs no words.
    pub fn set_ring_labels(&mut self, cx: &mut Cx, labels: [String; PLACES]) {
        if self.ring_labels != labels {
            self.ring_labels = labels;
            if self.ring.is_some_and(|one| one.open) {
                self.redraw(cx);
            }
        }
    }

    pub(super) fn ring_begin(&mut self, at: DVec2) {
        self.ring = Some(RingDrag {
            from: at,
            at,
            open: false,
            opened: 0.0,
            knob: DVec2::default(),
            pinned: at,
        });
    }

    /// The pointer moved with the right button held; whether the ring is (now) open.
    pub(super) fn ring_move(&mut self, cx: &mut Cx, at: DVec2) -> bool {
        let Some(mut ring) = self.ring else {
            return false;
        };
        if ring.open {
            ring.knob = kept(ring.knob, at - ring.at);
        } else if (at - ring.from).length() >= OPEN_AFTER {
            ring.open = true;
            ring.opened = Cx::time_now();
            // From the centre the ring is drawn at, which an edge may have moved.
            ring.knob = kept(DVec2::default(), at - self.ring_centre(ring.from));
            // The real pointer stays where the press began, hidden, and comes back there
            // when the button is let go; only its moves reach the dot.
            cx.pin_pointer_capture();
            ring.pinned = at;
            self.crosshair = None;
            self.ring_fade = None;
            self.ring_frame = Some(cx.new_next_frame());
        }
        ring.at = at;
        self.ring = Some(ring);
        if ring.open {
            // The dot stands for the pointer while the ring is open.
            cx.set_cursor(MouseCursor::Hidden);
            self.redraw(cx);
        }
        ring.open
    }

    /// A ring whose release never came (Android can keep the up of a captured pointer):
    /// dropped without picking, so it no longer takes the moves of the next press.
    pub(super) fn ring_drop(&mut self, cx: &mut Cx) {
        if let Some(ring) = self.ring.take() {
            if ring.open {
                cx.unpin_pointer_capture();
                cx.set_cursor(MouseCursor::Default);
            }
            self.redraw(cx);
        }
    }

    /// The right button let go: the place picked, if the ring was open. `None` for a press
    /// that never moved: the menu then opens as before.
    pub(super) fn ring_end(&mut self, cx: &mut Cx) -> Option<Option<usize>> {
        let ring = self.ring.take()?;
        if !ring.open {
            return None;
        }
        // Makepad lets a pinned pointer go by itself only for the left button. It comes
        // back where it was pinned; the next frame moves it on to where the dot was.
        cx.unpin_pointer_capture();
        let dot = self.ring_centre(ring.from) + ring.knob;
        self.ring_warp = Some(dot - ring.pinned);
        cx.set_cursor(MouseCursor::Default);
        let picked = place_at(ring.knob.x, ring.knob.y, DEAD);
        self.ring_fade = Some((ring, Cx::time_now(), picked));
        self.ring_frame = Some(cx.new_next_frame());
        self.redraw(cx);
        if let Some(place) = picked {
            cx.widget_action(self.uid, ChartAction::Ring(place));
        }
        Some(picked)
    }

    /// Whether the ring is still opening or fading.
    pub(super) fn ring_animating(&mut self) -> bool {
        let now = Cx::time_now();
        if let Some((_, began, _)) = self.ring_fade {
            if now - began >= FADE_TIME {
                self.ring_fade = None;
            } else {
                return true;
            }
        }
        self.ring
            .is_some_and(|one| one.open && now - one.opened < OPEN_TIME)
    }

    /// The ring kept inside the chart, so a press near an edge still shows every place.
    fn ring_centre(&self, from: DVec2) -> DVec2 {
        let room = self.plot;
        let edge = OUTER + 4.0;
        let x = from
            .x
            .clamp(room.pos.x + edge, room.pos.x + room.size.x - edge);
        let y = from
            .y
            .clamp(room.pos.y + edge, room.pos.y + room.size.y - edge);
        dvec2(x, y)
    }

    pub(super) fn paint_ring(&mut self, cx: &mut Cx2d) {
        let now = Cx::time_now();
        // Opening: grows and fades in; let go: the picked blade stays lit while it all fades.
        let (ring, shown, lit) = match (self.ring.filter(|one| one.open), self.ring_fade) {
            (Some(ring), _) => {
                let t = ((now - ring.opened) / OPEN_TIME).clamp(0.0, 1.0);
                let lit = place_at(ring.knob.x, ring.knob.y, DEAD);
                (ring, 1.0 - (1.0 - t).powi(3), lit)
            }
            (None, Some((ring, began, picked))) => {
                let t = ((now - began) / FADE_TIME).clamp(0.0, 1.0);
                (ring, 1.0 - t * t, picked)
            }
            _ => return,
        };
        if shown <= 0.0 {
            return;
        }
        let palette = self.palette;
        let centre = self.ring_centre(ring.from);
        let grow = 0.82 + 0.18 * shown;
        let (inner, outer) = (INNER * grow, OUTER * grow);
        let step = std::f64::consts::TAU / PLACES as f64;
        self.draw_sector.new_draw_call(cx);
        for place in 0..PLACES {
            let chosen = lit == Some(place);
            let (fill, edge) = match chosen {
                true => (palette.accent, palette.accent),
                false => (alpha(palette.surface, 0.94), alpha(palette.border, 1.0)),
            };
            let blade = Blade {
                inner,
                outer,
                mid: step * place as f64,
                half: step * 0.5,
                gap: GAP,
                fill,
                edge,
                fade: shown,
            };
            self.draw_sector.blade(cx, centre, &blade);
        }
        self.paint.layer(cx);
        // A little past the middle of the blade, toward its outer edge, so it looks centred.
        let middle_reach = (inner + outer) * 0.5 + 3.0 * grow;
        for place in 0..PLACES {
            let turn = step * place as f64;
            let middle = centre + dvec2(turn.sin(), -turn.cos()) * middle_reach;
            let chosen = lit == Some(place);
            let label = &self.ring_labels[place];
            let empty = place != SETTINGS && label.is_empty();
            let ink = match (chosen, empty) {
                (true, _) => WHITE,
                (false, true) => palette.muted,
                (false, false) => palette.foreground,
            };
            let ink = alpha(ink, ink[3] * shown as f32);
            if place == SETTINGS {
                let icon = rect(middle.x - 8.0, middle.y - 8.0, 16.0, 16.0);
                self.paint.icon(cx, Icon::Settings, icon, 1.6, ink);
                continue;
            }
            let tool = label
                .strip_prefix(crate::features::quick_ring::TOOL_MARK)
                .and_then(zt_core::drawings::Tool::of);
            if let Some(tool) = tool {
                let icon = rect(middle.x - 9.0, middle.y - 9.0, 18.0, 18.0);
                self.paint.icon(cx, Icon::of_tool(tool.id), icon, 1.5, ink);
                continue;
            }
            if label == crate::features::quick_ring::CHART_SETTINGS_MARK {
                let icon = rect(middle.x - 8.0, middle.y - 8.0, 16.0, 16.0);
                self.paint.icon(cx, Icon::Sliders, icon, 1.6, ink);
                continue;
            }
            let spot = rect(middle.x - 30.0, middle.y - 10.0, 60.0, 20.0);
            let words = if empty { "–" } else { label.as_str() };
            let size = if words.chars().count() > 6 { 9.0 } else { 11.0 };
            self.paint
                .text(cx, words, spot, 0.5, (size, Weight::Semibold, ink));
        }
        // The pointer's dot, only while the ring is held; in the empty middle it says
        // that letting go there picks nothing.
        if self.ring.is_some_and(|one| one.open) {
            let at = centre + ring.knob * grow;
            let ink = match lit {
                Some(_) => WHITE,
                None => palette.foreground,
            };
            let dot = rect(
                at.x - KNOB_SIZE / 2.0,
                at.y - KNOB_SIZE / 2.0,
                KNOB_SIZE,
                KNOB_SIZE,
            );
            let fade = shown as f32;
            let rim = alpha(palette.background, 0.8 * fade);
            self.paint
                .outlined(cx, dot, alpha(ink, 0.95 * fade), KNOB_SIZE / 2.0, rim);
        }
    }
}

/// Moves the system pointer by `by` device pixels. Only Windows lets the app place it;
/// elsewhere it stays where the ring's press began.
#[cfg(windows)]
// Win32 GetCursorPos/SetCursorPos FFI; Makepad has no pointer-warp API.
#[allow(unsafe_code)]
pub(super) fn nudge_pointer(by: DVec2) {
    use makepad_windows_sys::Win32::{
        Foundation::POINT,
        UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos},
    };
    let mut at = POINT::default();
    // SAFETY: plain Win32 calls with a valid out-pointer.
    unsafe {
        if GetCursorPos(&mut at).is_ok() {
            let _ = SetCursorPos(at.x + by.x.round() as i32, at.y + by.y.round() as i32);
        }
    }
}

#[cfg(not(windows))]
pub(super) fn nudge_pointer(_by: DVec2) {}
