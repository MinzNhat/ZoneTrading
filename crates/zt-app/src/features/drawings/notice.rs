//! Says that drawings also changed on another device, and asks which ones to keep.
use crate::i18n::{Locale, Message};
use makepad_widgets::*;
use zt_ui::components::ZtButtonWidgetExt;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.DrawingNoticeBase = #(DrawingNotice::register_widget(vm))
        mod.widgets.DrawingNotice = set_type_default() do mod.widgets.DrawingNoticeBase{
            width: Fill height: Fill
            visible: false
            padding: 12
            align: Align{x: 0.0 y: 1.0}
            // The old app's warning card: an icon in a tinted square, a title, what to do.
            ZtPanel{
                width: 336 height: Fit
                flow: Right spacing: 9
                padding: 10
                surface: Surface.Card
                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                radius: 6
                ZtPanel{
                    width: 26 height: 26
                    radius: 5
                    surface: Surface.Field
                    align: Align{x: 0.5 y: 0.5}
                    ZtIcon{ icon: IconName.TriangleAlert width: 15 height: 15 tone: Tone.Warning }
                }
                View{
                    width: Fill height: Fit
                    flow: Down spacing: 3
                    title := ZtLabel{ width: Fill size: 11 weight: Weight.Semibold }
                    hint := ZtLabel{ width: Fill wrap: true size: 11 tone: Tone.Muted }
                    View{
                        width: Fill height: Fit
                        flow: Right spacing: 6
                        margin: Inset{top: 5}
                        copies := ZtButton{ height: 24 padding_x: 8 radius: 4 size: 10.5 variant: ButtonVariant.Primary }
                        saved := ZtButton{ height: 24 padding_x: 8 radius: 4 size: 10.5 variant: ButtonVariant.Outline }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as notice_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    notice_script_mod(vm);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoticeAction {
    /// The own ones are added beside what Core has.
    Copies,
    Saved,
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct DrawingNotice {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
}

impl Widget for DrawingNotice {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        for (id, action) in [
            (ids!(copies), NoticeAction::Copies),
            (ids!(saved), NoticeAction::Saved),
        ] {
            if self.view.zt_button(cx, id).clicked(actions) {
                cx.widget_action(self.widget_uid(), action);
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

impl DrawingNoticeRef {
    pub fn show(&self, cx: &mut Cx, visible: bool, locale: Locale) {
        let Some(mut notice) = self.borrow_mut() else {
            return;
        };
        notice.view.set_visible(cx, visible);
        for (id, message) in [
            (ids!(title), Message::DrawingChanged),
            (ids!(hint), Message::DrawingChangedHint),
            (ids!(copies), Message::KeepAsCopies),
            (ids!(saved), Message::UseSavedDrawings),
        ] {
            notice
                .view
                .widget(cx, id)
                .set_text(cx, locale.text(message));
        }
        notice.view.redraw(cx);
    }

    /// Asks whether the docked tools should float, for a favourite.
    pub fn ask_float(&self, cx: &mut Cx, locale: Locale) {
        let Some(mut notice) = self.borrow_mut() else {
            return;
        };
        notice.view.set_visible(cx, true);
        for (id, message) in [
            (ids!(title), Message::FloatAsk),
            (ids!(hint), Message::FloatAskHint),
            (ids!(copies), Message::MakeFloat),
            (ids!(saved), Message::KeepDocked),
        ] {
            notice
                .view
                .widget(cx, id)
                .set_text(cx, locale.text(message));
        }
        notice.view.redraw(cx);
    }

    pub fn picked(&self, actions: &Actions) -> Option<NoticeAction> {
        let found = actions.filter_widget_actions_cast::<NoticeAction>(self.widget_uid());
        found.into_iter().find(|one| *one != NoticeAction::None)
    }
}
