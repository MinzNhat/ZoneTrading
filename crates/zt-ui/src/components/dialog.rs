//! The panel of a dialog: as high as what is in it, up to a limit, until the person drags one of
//! its edges. It needs a scroll view `list` that fills the room and a `fitted` view
//! inside it.
use super::ZtPanel;
use makepad_widgets::*;

/// How close to an edge a press resizes the panel; a finger needs more room.
const REACH: f64 = 6.0;
const TOUCH_REACH: f64 = 14.0;
/// Kept free around the panel.
const MARGIN: f64 = 16.0;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.ZtDialogBase = #(ZtDialog::register_widget(vm))
        mod.widgets.ZtDialog = set_type_default() do mod.widgets.ZtDialogBase{
            width: 440 height: 300
            show_bg: true
            draw_bg: PanelGround{}
            surface: Surface.Card
            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
            radius: 10
        }
    }
}
use dsl::script_mod as dialog_script_mod;

pub fn script_mod(vm: &mut ScriptVm<'_>) {
    dialog_script_mod(vm);
}

/// The edges that follow the pointer: -1, 0 or 1 across and down.
type Edge = (f64, f64);

/// A modal dialog over the page: a title, a body and buttons.
#[derive(Script, ScriptHook, Widget)]
pub struct ZtDialog {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    panel: ZtPanel,
    /// The size it opens with and does not pass by itself.
    #[live(440.0)]
    wide: f64,
    #[live(600.0)]
    tall: f64,
    /// Never opens lower than this: for dialogs whose tabs differ in height.
    #[live(0.0)]
    lowest: f64,
    #[live(300.0)]
    min_wide: f64,
    #[live(200.0)]
    min_tall: f64,

    /// What the content needs, measured when it was drawn.
    #[rust]
    content: f64,
    #[rust]
    chosen: (Option<f64>, Option<f64>),
    #[rust]
    size: Vec2d,
    #[rust]
    drag: Option<(Edge, Vec2d, Vec2d)>,
}

fn edge_at(place: Rect, point: Vec2d, reach: f64) -> Edge {
    let side = |from: f64, size: f64, at: f64| {
        if at < from + reach {
            -1.0
        } else if at > from + size - reach {
            1.0
        } else {
            0.0
        }
    };
    (
        side(place.pos.x, place.size.x, point.x),
        side(place.pos.y, place.size.y, point.y),
    )
}

fn cursor(edge: Edge) -> Option<MouseCursor> {
    match edge {
        (0.0, 0.0) => None,
        (_, 0.0) => Some(MouseCursor::EwResize),
        (0.0, _) => Some(MouseCursor::NsResize),
        (x, y) if x == y => Some(MouseCursor::NwseResize),
        _ => Some(MouseCursor::NeswResize),
    }
}

impl ZtDialog {
    fn fit(&self, room: Vec2d) -> Vec2d {
        let natural = if self.content > 0.0 {
            self.content.max(self.lowest).min(self.tall)
        } else {
            self.tall
        };
        let wide = self.chosen.0.unwrap_or(self.wide);
        let tall = self.chosen.1.unwrap_or(natural);
        dvec2(
            wide.max(self.min_wide).min(room.x),
            tall.min(room.y).max(1.0),
        )
    }
}

impl Widget for ZtDialog {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope<'_, '_>) {
        if self.drag.is_none() {
            self.panel.handle_event(cx, event, scope);
        }
        let place = self.panel.area().rect(cx);
        match event.hits(cx, self.panel.area()) {
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                let edge = edge_at(place, hover.abs, REACH);
                cx.set_cursor(cursor(edge).unwrap_or(MouseCursor::Default));
            }
            Hit::FingerDown(press) => {
                let reach = if press.device.is_touch() {
                    TOUCH_REACH
                } else {
                    REACH
                };
                let edge = edge_at(place, press.abs, reach);
                if edge != (0.0, 0.0) {
                    self.drag = Some((edge, press.abs, self.size));
                }
            }
            Hit::FingerMove(press) => {
                if let Some((edge, from, size)) = self.drag {
                    // The dialog stays centred, so both sides move.
                    let moved = (press.abs - from) * 2.0;
                    if edge.0 != 0.0 {
                        self.chosen.0 = Some((size.x + moved.x * edge.0).max(self.min_wide));
                    }
                    if edge.1 != 0.0 {
                        self.chosen.1 = Some((size.y + moved.y * edge.1).max(self.min_tall));
                    }
                    cx.set_cursor(cursor(edge).unwrap_or(MouseCursor::Default));
                    self.panel.redraw(cx);
                }
            }
            Hit::FingerUp(_) => self.drag = None,
            _ => {}
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        scope: &mut Scope<'_, '_>,
        _walk: Walk,
    ) -> DrawStep {
        let room = cx.current_pass_size() - dvec2(MARGIN, MARGIN * 2.0);
        self.size = self.fit(room);
        self.panel.set_width(self.size.x);
        self.panel.set_height(self.size.y);
        let walk = self.panel.walk(cx);
        self.panel.draw_walk_all(cx, scope, walk);
        let shown = self.panel.widget(cx, ids!(list)).area().rect(cx).size.y;
        let body = self.panel.widget(cx, ids!(fitted)).area().rect(cx).size.y;
        let needed = (self.size.y - shown + body).ceil();
        if body > 0.0 && (needed - self.content).abs() > 0.5 {
            self.content = needed;
            cx.redraw_all();
        }
        DrawStep::done()
    }
}

impl ZtDialogRef {
    /// Opens with its own size again.
    pub fn reset(&self) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.chosen = (None, None);
        }
    }

    /// For content without a `fitted` view, whose height is known beforehand.
    pub fn set_natural(&self, wide: f64, tall: f64) {
        if let Some(mut dialog) = self.borrow_mut() {
            (dialog.wide, dialog.tall) = (wide, tall);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_are_found_near_the_border_only() {
        let place = Rect {
            pos: dvec2(10.0, 10.0),
            size: dvec2(100.0, 50.0),
        };
        assert_eq!(edge_at(place, dvec2(108.0, 30.0), REACH), (1.0, 0.0));
        assert_eq!(edge_at(place, dvec2(12.0, 58.0), REACH), (-1.0, 1.0));
        assert_eq!(edge_at(place, dvec2(60.0, 30.0), REACH), (0.0, 0.0));
    }
}
