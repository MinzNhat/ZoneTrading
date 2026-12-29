//! A small dialog of up to three labelled fields: modifying an order's prices, and the bot and
//! chat of Telegram alerts. The caller says what the fields mean and reads them on Save.
use super::slider::LotSliderWidgetExt;
use crate::i18n::{Locale, Message};
use makepad_widgets::{modal::ModalWidgetExt, *};
use zt_ui::components::{
    ZtButtonWidgetExt, ZtInputWidgetRefExt, ZtLabelWidgetExt, ZtLabelWidgetRefExt,
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Line = View{
            width: Fill height: Fit
            flow: Down spacing: 4
            caption := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
            field := ZtField{ width: Fill height: 30 radius: 5 surface: Surface.Field spacing: 0 icon.visible: false }
        }

        mod.widgets.FormDialogBase = #(FormDialog::register_widget(vm))
        mod.widgets.FormDialog = set_type_default() do mod.widgets.FormDialogBase{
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
                        close := ZtIconButton{ icon: IconName.Close radius: 5 tone: Tone.Muted }
                    }
                    View{
                        width: Fill height: Fit
                        flow: Down spacing: 10
                        padding: Inset{left: 12 right: 12 bottom: 12}
                        hint := ZtLabel{ width: Fill wrap: true size: 10 tone: Tone.Muted }
                        lot_slider_wrap := View{
                            visible: false
                            width: Fill height: Fit
                            lot_slider := LotSlider{}
                        }
                        first := Line{}
                        second := Line{}
                        third := Line{}
                        note := ZtLabel{ width: Fill wrap: true size: 11 tone: Tone.Muted }
                    }
                    ZtPanel{
                        width: Fill height: 43
                        flow: Right spacing: 6
                        padding: Inset{bottom: 0.4 left: 12 right: 12}
                        align: Align{x: 1.0 y: 0.5}
                        edges: Inset{top: 1}
                        extra := ZtButton{ visible: false height: 28 radius: 5 padding_x: 12 variant: ButtonVariant.Outline }
                        remove := ZtButton{ visible: false height: 28 radius: 5 padding_x: 12 variant: ButtonVariant.Outline tone: Tone.Error }
                        View{ width: Fill height: 1 }
                        cancel := ZtButton{ height: 28 radius: 5 padding_x: 12 weight: Weight.Regular }
                        save := ZtButton{ height: 28 radius: 5 padding_x: 12 variant: ButtonVariant.Primary }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as form_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    form_script_mod(vm);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum FormAction {
    Save([String; 3]),
    Extra([String; 3]),
    /// The footer's remove button, such as forgetting saved Telegram settings.
    Remove,
    #[default]
    None,
}

pub type SliderConfig = (Vec<(f64, String)>, f64, f64);

/// What a dialog asks: its title, a hint, and up to three captions with their first values.
pub struct Form<'a> {
    pub title: &'a str,
    pub hint: &'a str,
    pub fields: Vec<(&'a str, String)>,
    /// A button at the left of the footer, such as a test.
    pub extra: Option<&'a str>,
    /// The first field hides what is typed.
    pub secret: bool,
    /// Optional notched slider `(notches, step, initial)` synced with field 0 (e.g. Partial Close).
    pub slider: Option<SliderConfig>,
}

#[derive(Script, ScriptHook, Widget)]
pub struct FormDialog {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
}

const LINES: [&[LiveId]; 3] = [ids!(first), ids!(second), ids!(third)];

impl FormDialog {
    fn values(&self, cx: &Cx) -> [String; 3] {
        LINES.map(|line| {
            let field = self.view.widget(cx, line).zt_input(cx, ids!(field.input));
            field.text().trim().to_string()
        })
    }
}

impl Widget for FormDialog {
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
        if let Some(val) = self.view.lot_slider(cx, ids!(lot_slider)).changed(actions) {
            let input = self
                .view
                .widget(cx, ids!(first))
                .zt_input(cx, ids!(field.input));
            input.set_text(cx, &format!("{val:.2}"));
        }
        if self.view.zt_button(cx, ids!(save)).clicked(actions) {
            let values = self.values(cx);
            self.view.modal(cx, ids!(modal)).close(cx);
            cx.widget_action(self.widget_uid(), FormAction::Save(values));
        }
        if self.view.zt_button(cx, ids!(remove)).clicked(actions) {
            self.view.modal(cx, ids!(modal)).close(cx);
            cx.widget_action(self.widget_uid(), FormAction::Remove);
        }
        if self.view.zt_button(cx, ids!(extra)).clicked(actions) {
            let values = self.values(cx);
            cx.widget_action(self.widget_uid(), FormAction::Extra(values));
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

impl FormDialogRef {
    pub fn open(&self, cx: &mut Cx, form: Form, locale: Locale) {
        let Some(dialog) = self.borrow() else {
            return;
        };
        let view = &dialog.view;
        view.zt_label(cx, ids!(title)).set_text(cx, form.title);
        view.zt_label(cx, ids!(hint)).set_text(cx, form.hint);
        view.widget(cx, ids!(hint))
            .set_visible(cx, !form.hint.is_empty());
        let slider = view.lot_slider(cx, ids!(lot_slider));
        view.widget(cx, ids!(lot_slider_wrap))
            .set_visible(cx, form.slider.is_some());
        if let Some((notches, step, initial)) = form.slider {
            slider.set_config(cx, notches, step, initial);
        }
        view.zt_label(cx, ids!(note)).set_text(cx, "");
        for (at, line) in LINES.into_iter().enumerate() {
            let row = view.widget(cx, line);
            let field = form.fields.get(at);
            row.set_visible(cx, field.is_some());
            if let Some((caption, value)) = field {
                row.zt_label(cx, ids!(caption)).set_text(cx, caption);
                let input = row.zt_input(cx, ids!(field.input));
                input.set_text(cx, value);
                input.set_placeholder(cx, locale.text(Message::TradeOptional));
            }
        }
        let first = view.widget(cx, ids!(first)).zt_input(cx, ids!(field.input));
        first.set_secret(cx, form.secret);
        let extra = view.zt_button(cx, ids!(extra));
        extra.set_visible(cx, form.extra.is_some());
        extra.set_text(cx, form.extra.unwrap_or(""));
        view.zt_button(cx, ids!(remove)).set_visible(cx, false);
        view.zt_button(cx, ids!(cancel))
            .set_text(cx, locale.text(Message::Cancel));
        view.zt_button(cx, ids!(save))
            .set_text(cx, locale.text(Message::Save));
        view.modal(cx, ids!(modal)).open(cx);
    }

    /// Shows a remove button in the footer, after `open`.
    pub fn show_remove(&self, cx: &mut Cx, text: &str) {
        if let Some(dialog) = self.borrow() {
            let remove = dialog.view.zt_button(cx, ids!(remove));
            remove.set_text(cx, text);
            remove.set_visible(cx, true);
        }
    }

    /// A line under the fields, such as the answer of a test.
    pub fn tell(&self, cx: &mut Cx, text: &str) {
        if let Some(dialog) = self.borrow() {
            dialog.view.zt_label(cx, ids!(note)).set_text(cx, text);
        }
    }

    pub fn actions(&self, actions: &Actions) -> Vec<FormAction> {
        actions
            .filter_widget_actions_cast::<FormAction>(self.widget_uid())
            .filter(|one| *one != FormAction::None)
            .collect()
    }
}
