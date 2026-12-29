//! Asks for the name of a new template.
use crate::i18n::{Locale, Message};
use makepad_widgets::{modal::ModalWidgetExt, text_input::TextInputAction, *};
use zt_core::layout::clean_name;
use zt_ui::components::{ZtButtonWidgetExt, ZtInputWidgetExt};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.SaveTemplateDialogBase = #(SaveTemplateDialog::register_widget(vm))
        mod.widgets.SaveTemplateDialog = set_type_default() do mod.widgets.SaveTemplateDialogBase{
            width: Fit height: Fit
            modal := ZtModal{
                bg_view.draw_bg.color: #00000066
                content := ZtPanel{
                    width: 340 height: Fit
                    flow: Down
                    surface: Surface.Card
                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                    radius: 10
                    View{
                        width: Fill height: 42
                        flow: Right
                        padding: Inset{left: 12 right: 8}
                        align: Align{x: 0.0 y: 0.5}
                        title := ZtLabel{ width: Fill size: 13 weight: Weight.Medium }
                        close := ZtIconButton{ icon: IconName.Close radius: 5 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 4 left: 8 right: 8} }
                    }
                    View{
                        width: Fill height: Fit
                        flow: Down spacing: 8
                        padding: Inset{left: 12 right: 12 bottom: 12}
                        field := ZtField{ width: Fill height: 30 radius: 5 surface: Surface.Field spacing: 0 icon.visible: false }
                        hint := ZtLabel{ width: Fill wrap: true size: 10 tone: Tone.Muted }
                        problem := ZtLabel{ visible: false width: Fill wrap: true tone: Tone.Error }
                    }
                    ZtPanel{
                        width: Fill height: 43
                        flow: Right spacing: 6
                        padding: Inset{bottom: 0.4 left: 12 right: 12}
                        align: Align{x: 1.0 y: 0.5}
                        edges: Inset{top: 1}
                        cancel := ZtButton{ height: 28 radius: 5 padding_x: 12 weight: Weight.Regular }
                        save := ZtButton{ height: 28 radius: 5 padding_x: 12 gap: 6 icon: IconName.Save icon_stroke: 1.7 icon_size: 13 variant: ButtonVariant.Primary }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as dialog_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    dialog_script_mod(vm);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum SaveTemplateAction {
    Save(String),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct SaveTemplateDialog {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    name: String,
    #[rust]
    saving: bool,
    #[rust]
    failed: bool,
    #[rust]
    locale: Locale,
    #[rust]
    wants_keyboard: bool,
}

impl SaveTemplateDialog {
    fn refresh(&mut self, cx: &mut Cx) {
        let text = |message| self.locale.text(message);
        let save = if self.saving {
            Message::Saving
        } else {
            Message::KeepTemplate
        };
        for (id, message) in [
            (ids!(title), Message::SaveTemplate),
            (ids!(hint), Message::TemplateHint),
            (ids!(problem), Message::TemplateNotSaved),
            (ids!(cancel), Message::Cancel),
            (ids!(save), save),
        ] {
            let value = text(message).trim_end_matches('…');
            self.view.widget(cx, id).set_text(cx, value);
        }
        let ready = !self.saving && !clean_name(&self.name).is_empty();
        self.view
            .zt_button(cx, ids!(save))
            .update(cx, |button| button.enabled = ready);
        self.view
            .widget(cx, ids!(problem))
            .set_visible(cx, self.failed);
        self.view
            .zt_button(cx, ids!(close))
            .set_tooltip(cx, text(Message::CloseDialog));
        self.view
            .zt_input(cx, ids!(field.input))
            .set_placeholder(cx, text(Message::TemplateName));
    }

    fn save(&mut self, cx: &mut Cx) {
        let name = clean_name(&self.name);
        if !self.saving && !name.is_empty() {
            (self.saving, self.failed) = (true, false);
            self.refresh(cx);
            cx.widget_action(self.widget_uid(), SaveTemplateAction::Save(name));
        }
    }
}

impl Widget for SaveTemplateDialog {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        for id in [ids!(close), ids!(cancel)] {
            if self.view.zt_button(cx, id).clicked(actions) {
                self.view.modal(cx, ids!(modal)).close(cx);
            }
        }
        if self.view.zt_button(cx, ids!(save)).clicked(actions) {
            self.save(cx);
        }
        let input = self.view.zt_input(cx, ids!(field.input)).widget_uid();
        for action in actions.filter_widget_actions_cast::<TextInputAction>(input) {
            match action {
                TextInputAction::Changed(text) => {
                    self.name = text;
                    self.failed = false;
                    self.refresh(cx);
                }
                TextInputAction::Returned(..) => self.save(cx),
                TextInputAction::Escaped => self.view.modal(cx, ids!(modal)).close(cx),
                _ => {}
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let step = self.view.draw_walk(cx, scope, walk);
        if self.wants_keyboard && self.view.modal(cx, ids!(modal)).is_open() {
            self.wants_keyboard = false;
            self.view.zt_input(cx, ids!(field.input)).edit(cx);
        }
        step
    }
}

impl SaveTemplateDialogRef {
    pub fn open(&self, cx: &mut Cx, name: &str, locale: Locale) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.name = name.to_string();
            (dialog.saving, dialog.failed) = (false, false);
            dialog.locale = locale;
            dialog.wants_keyboard = true;
            dialog.view.widget(cx, ids!(field.input)).set_text(cx, name);
            dialog.refresh(cx);
            dialog.view.modal(cx, ids!(modal)).open(cx);
        }
    }

    pub fn finish(&self, cx: &mut Cx, saved: bool) {
        if let Some(mut dialog) = self.borrow_mut() {
            (dialog.saving, dialog.failed) = (false, !saved);
            dialog.refresh(cx);
            if saved {
                dialog.view.modal(cx, ids!(modal)).close(cx);
            }
        }
    }

    pub fn wanted(&self, actions: &Actions) -> Option<String> {
        actions
            .filter_widget_actions_cast::<SaveTemplateAction>(self.widget_uid())
            .find_map(|action| match action {
                SaveTemplateAction::Save(name) => Some(name),
                SaveTemplateAction::None => None,
            })
    }
}
