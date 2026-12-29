//! The lines between paired symbols in the matching view: from a source row on the left to
//! the MT5 row it trades on, drawn in the gap between the two columns.
use makepad_widgets::*;
use zt_ui::{components::Painter, tokens::Theme};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.MapLinksBase = #(MapLinks::register_widget(vm))
        mod.widgets.MapLinks = set_type_default() do mod.widgets.MapLinksBase{
            width: 28 height: Fill
        }
    }
}
use dsl::script_mod as links_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    links_script_mod(vm);
}

/// The width of a line.
const STROKE: f64 = 1.5;

/// One pair on screen: the middles of its two rows, measured from the top of the columns
/// (which the gap the lines are drawn in shares, so a dialog's own offset never shifts them),
/// and whether it is the chosen source's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub left: f64,
    pub right: f64,
    pub chosen: bool,
}

#[derive(Script, ScriptHook, Widget)]
pub struct MapLinks {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[live]
    paint: Painter,
    #[rust]
    links: Vec<Link>,
}

impl Widget for MapLinks {
    fn handle_event(&mut self, _cx: &mut Cx, _event: &Event, _scope: &mut Scope) {}

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let at = cx.walk_turtle(walk);
        let look = Theme::current(cx).palette();
        let count = self.links.len().max(1) as f64;
        // Each pair turns at its own place across the gap, so lines that cross stay apart.
        for (index, link) in self.links.iter().enumerate() {
            let colour = if link.chosen { look.accent } else { look.muted };
            let turn = at.pos.x + 4.0 + (at.size.x - 8.0) * (index as f64 + 1.0) / (count + 1.0);
            let (left, right) = (
                at.pos.y + link.left - STROKE / 2.0,
                at.pos.y + link.right - STROKE / 2.0,
            );
            let (top, bottom) = (left.min(right), left.max(right));
            let segments = [
                Rect {
                    pos: dvec2(at.pos.x, left),
                    size: dvec2(turn - at.pos.x + STROKE, STROKE),
                },
                Rect {
                    pos: dvec2(turn, top),
                    size: dvec2(STROKE, bottom - top + STROKE),
                },
                Rect {
                    pos: dvec2(turn, right),
                    size: dvec2(at.pos.x + at.size.x - turn, STROKE),
                },
            ];
            for segment in segments {
                self.paint.face(cx, segment, colour, 0.0);
            }
        }
        DrawStep::done()
    }
}

impl MapLinksRef {
    /// The pairs on screen. True when they changed, so the view holding them draws again.
    pub fn set(&self, links: Vec<Link>) -> bool {
        let Some(mut inner) = self.borrow_mut() else {
            return false;
        };
        let changed = inner.links != links;
        inner.links = links;
        changed
    }
}
