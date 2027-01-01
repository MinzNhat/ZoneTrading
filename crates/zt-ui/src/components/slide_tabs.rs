//! A row of tab buttons whose chosen ground slides from the old tab to the new one.
use super::button::ZtButton;
use super::DrawBox;
use crate::tokens::{vec, Theme};
use makepad_widgets::*;

/// Seconds the chosen ground takes to slide to the new tab.
const SLIDE_SECS: f64 = 0.2;

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.ZtSlideTabsBase = #(ZtSlideTabs::register_widget(vm))
    /** Tab buttons with one chosen ground that slides to the chosen tab. Give the buttons
        `slid: true` so they leave that ground to this row. */
    mod.widgets.ZtSlideTabs = set_type_default() do mod.widgets.ZtSlideTabsBase{
        width: Fit
        height: Fit
        flow: Right
        align: Align{y: 0.5}
        radius: 4.0
    }
}

/// A row of tab buttons with one ground under the chosen tab, sliding when the choice changes.
#[derive(Script, ScriptHook, Widget)]
pub struct ZtSlideTabs {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[live]
    draw_pill: DrawBox,
    /// Corner radius of the ground, the same as the buttons'.
    #[live]
    radius: f64,
    /// Where the ground was last drawn.
    #[rust]
    shown: Option<Rect>,
    #[rust]
    from: Rect,
    #[rust]
    to: Rect,
    /// The chosen tab's place among the buttons: the ground slides only when it changes.
    #[rust]
    chosen: Option<usize>,
    #[rust]
    started: f64,
    #[rust]
    sliding: bool,
    #[rust]
    frame: NextFrame,
    /// The chosen tab and its place, read right after the buttons were drawn: a place read
    /// later, once the next draw has begun, is no longer valid.
    #[rust]
    laid: Option<(usize, Rect)>,
}

impl ZtSlideTabs {
    /// The chosen tab and where the last frame laid it out.
    fn chosen_tab(&self, cx: &Cx) -> Option<(usize, Rect)> {
        self.view
            .children
            .iter()
            .enumerate()
            .find_map(|(index, (_, child))| {
                let active = child
                    .borrow::<ZtButton>()
                    .is_some_and(|one| one.active && one.slid);
                let place = child.area().rect(cx);
                (active && child.visible() && place.size.x > 0.0).then_some((index, place))
            })
    }

    fn eased(&self, now: f64) -> (Rect, bool) {
        let t = ((now - self.started) / SLIDE_SECS).clamp(0.0, 1.0);
        let k = 1.0 - (1.0 - t).powi(3);
        let mix = |a: f64, b: f64| a + (b - a) * k;
        let at = Rect {
            pos: dvec2(
                mix(self.from.pos.x, self.to.pos.x),
                mix(self.from.pos.y, self.to.pos.y),
            ),
            size: dvec2(
                mix(self.from.size.x, self.to.size.x),
                mix(self.from.size.y, self.to.size.y),
            ),
        };
        (at, t >= 1.0)
    }
}

impl Widget for ZtSlideTabs {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope<'_, '_>) {
        if self.frame.is_event(event).is_some() {
            self.frame = NextFrame::default();
            self.view.redraw(cx);
        }
        self.view.handle_event(cx, event, scope);
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        // The row draws in a turtle of its own, the ground first: a parent that aligns the row
        // moves the ground with the buttons. Places are kept from this turtle's corner.
        cx.begin_turtle(walk, Layout::flow_overlay());
        let origin = cx.turtle().inner_rect().pos;
        let found = self.laid;
        let now = Cx::time_now();
        match found {
            Some((index, place)) => {
                if self.chosen.is_some_and(|before| before != index) && self.shown.is_some() {
                    // Another tab was chosen: slide there from where the ground is now.
                    self.from = self.shown.unwrap_or(place);
                    self.started = now;
                    self.sliding = true;
                }
                self.to = place;
                self.chosen = Some(index);
                let at = if self.sliding {
                    let (at, done) = self.eased(now);
                    self.sliding = !done;
                    at
                } else {
                    place
                };
                self.shown = Some(at);
            }
            None => {
                self.shown = None;
                self.chosen = None;
                self.sliding = false;
            }
        }
        if let Some(at) = self.shown {
            // Drawn before the buttons, so it sits under their text and icons.
            self.draw_pill.color = vec(Theme::current(cx).palette().accent_tint);
            self.draw_pill.border = 0.0;
            self.draw_pill.radius = self.radius as f32;
            self.draw_pill.draw_abs(
                cx,
                Rect {
                    pos: origin + at.pos,
                    size: at.size,
                },
            );
        }
        let inner = |size: Size| match size {
            Size::Fit { .. } => Size::fit(),
            _ => Size::fill(),
        };
        let inner_walk = Walk {
            width: inner(walk.width),
            height: inner(walk.height),
            ..Walk::default()
        };
        self.view.draw_walk_all(cx, scope, inner_walk);
        // Read now, before any parent moves the row, so the places match `origin`.
        let after = self.chosen_tab(cx).map(|(index, place)| {
            (
                index,
                Rect {
                    pos: place.pos - origin,
                    size: place.size,
                },
            )
        });
        cx.end_turtle();
        self.laid = after;
        let moved = match (found, after) {
            (Some((_, before)), Some((_, place))) => place != before,
            (None, Some(_)) | (Some(_), None) => true,
            _ => false,
        };
        if (self.sliding || moved) && self.frame == NextFrame::default() {
            self.frame = cx.new_next_frame();
        }
        DrawStep::done()
    }
}
