//! An on/off switch.
use super::{paint::Painter, rect, DrawBox};
use crate::tokens::{Palette, Theme, CLEAR, WHITE};
use makepad_widgets::*;

pub(super) const TRACK: (f64, f64) = (30.0, 17.0);

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.ZtSwitchBase = #(ZtSwitch::register_widget(vm))
    mod.widgets.ZtSwitch = set_type_default() do mod.widgets.ZtSwitchBase{
        width: 30
        height: 26
    }
}

#[derive(Clone, Debug, Default)]
pub enum ZtSwitchAction {
    Changed(bool),
    #[default]
    None,
}

/// The switch itself, in the middle of the height of `at`. Returns where its track is.
pub(super) fn draw_switch(
    paint: &mut Painter,
    cx: &mut Cx2d<'_, '_>,
    at: Rect,
    on: bool,
    look: &Palette,
) -> Rect {
    let top = at.pos.y + (at.size.y - TRACK.1) * 0.5;
    let ground = if on {
        look.accent
    } else {
        look.secondary_hover
    };
    let track = rect(at.pos.x, top, TRACK.0, TRACK.1);
    paint.face(cx, track, ground, TRACK.1 * 0.5);
    let knob = TRACK.1 - 4.0;
    let x = if on { TRACK.0 - knob - 2.0 } else { 2.0 };
    let place = rect(at.pos.x + x, top + 2.0, knob, knob);
    paint.face(cx, place, WHITE, knob * 0.5);
    track
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtSwitch {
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
    draw_bg: DrawBox,
    #[live]
    paint: Painter,
    /// What a screen reader says.
    #[live]
    name: String,
    #[live]
    on: bool,
    #[live(true)]
    #[visible]
    visible: bool,
    #[rust]
    focus_ring: bool,
}

impl ZtSwitch {
    fn toggle(&mut self, cx: &mut Cx) {
        self.on = !self.on;
        cx.widget_action(self.uid, ZtSwitchAction::Changed(self.on));
        self.redraw(cx);
    }
}

impl Widget for ZtSwitch {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope<'_, '_>) {
        if !self.visible {
            return;
        }
        let reach = HitOptions::new().with_touch_margin(Inset {
            left: 8.0,
            right: 8.0,
            top: 8.0,
            bottom: 8.0,
        });
        match event.hits_with_options(cx, self.draw_bg.area(), reach) {
            Hit::FingerHoverIn(_) => cx.set_cursor(MouseCursor::Hand),
            Hit::FingerDown(press) if press.is_primary_hit() => {
                cx.set_key_focus(self.draw_bg.area());
            }
            Hit::FingerUp(press) if press.is_over && !press.cancelled => self.toggle(cx),
            Hit::KeyFocus(_) => {
                self.focus_ring = true;
                self.redraw(cx);
            }
            Hit::KeyFocusLost(_) => {
                self.focus_ring = false;
                self.redraw(cx);
            }
            Hit::KeyDown(key)
                if !key.is_repeat
                    && [KeyCode::Space, KeyCode::ReturnKey].contains(&key.key_code) =>
            {
                self.toggle(cx);
            }
            _ => {}
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        _scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        if !self.visible {
            return DrawStep::done();
        }
        let look = Theme::current(cx).palette();
        let at = cx.walk_turtle(walk);
        self.draw_bg.draw_abs(cx, at);
        cx.add_nav_stop(self.draw_bg.area(), NavRole::DropDown, Inset::default());
        let ring = if self.focus_ring && !self.on {
            look.accent
        } else {
            CLEAR
        };
        let track = draw_switch(&mut self.paint, cx, at, self.on, &look);
        if ring != CLEAR {
            self.paint.outlined(cx, track, CLEAR, TRACK.1 * 0.5, ring);
        }
        DrawStep::done()
    }

    fn semantics(&self, _cx: &Cx, node: &mut a11y_tree::Node) {
        node.role = a11y_tree::Role::Button;
        makepad_platform::a11y::set_string(&mut node.name, &self.name);
        node.actions = a11y_tree::Actions::PRESS;
        node.states.set(a11y_tree::States::PRESSED, self.on);
    }

    fn handle_action(
        &mut self,
        cx: &mut Cx,
        action: &a11y_tree::ActionRequest,
        _scope: &mut Scope<'_, '_>,
    ) -> a11y_tree::ActionResult {
        if action.action != a11y_tree::Actions::PRESS {
            return a11y_tree::ActionResult::Unhandled;
        }
        self.toggle(cx);
        a11y_tree::ActionResult::Handled
    }
}

impl ZtSwitchRef {
    pub fn show(&self, cx: &mut Cx, on: bool, name: &str) {
        if let Some(mut switch) = self.borrow_mut() {
            switch.on = on;
            switch.name = name.to_string();
            switch.redraw(cx);
        }
    }

    pub fn changed(&self, actions: &Actions) -> Option<bool> {
        actions
            .filter_widget_actions_cast::<ZtSwitchAction>(self.widget_uid())
            .find_map(|action| match action {
                ZtSwitchAction::Changed(on) => Some(on),
                ZtSwitchAction::None => None,
            })
    }
}
