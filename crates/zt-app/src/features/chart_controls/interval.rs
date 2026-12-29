//! The small dialog that opens when a digit is typed over the chart.
use crate::i18n::{Locale, Message};
use makepad_widgets::{modal::ModalWidgetExt, text_input::TextInputAction, *};
use zt_core::market::{Timeframe, TIMEFRAMES};
use zt_ui::components::{Tone, ZtButtonWidgetExt, ZtInputWidgetExt, ZtLabelWidgetExt};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.IntervalPromptBase = #(IntervalPrompt::register_widget(vm))
        mod.widgets.IntervalPrompt = set_type_default() do mod.widgets.IntervalPromptBase{
            width: Fit height: Fit
            modal := ZtModal{
                bg_view.draw_bg.color: #00000040
                content := ZtPanel{
                    width: 340 height: Fit
                    flow: Down
                    surface: Surface.Card
                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                    radius: 8
                    ZtPanel{
                        width: Fill height: 40
                        flow: Right spacing: 8
                        padding: Inset{left: 14 right: 8}
                        align: Align{x: 0.0 y: 0.5}
                        edges: Inset{bottom: 1}
                        ZtIcon{ icon: IconName.Clock tone: Tone.Muted stroke: 1.7 }
                        title := ZtLabel{ width: Fill size: 13 weight: Weight.Medium }
                        close := ZtIconButton{ width: 24 height: 24 icon: IconName.Close icon_stroke: 1.7 radius: 4 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 8 right: 8} }
                    }
                    View{
                        width: Fill height: Fit
                        flow: Down spacing: 10
                        padding: 14
                        note := ZtLabel{ width: Fill tone: Tone.Muted wrap: true }
                        field := ZtField{
                            height: 40 radius: 5
                            surface: Surface.Field
                            icon.visible: false
                            spacing: 0
                            input.draw_text.text_style.font_size: 12
                            found := ZtLabel{ width: Fit tone: Tone.Muted }
                        }
                        View{
                            width: Fill height: 28
                            align: Align{x: 1.0 y: 0.5}
                            apply := ZtButton{ height: 28 radius: 4 padding_x: 14 variant: ButtonVariant.Primary touch_margin: Inset{top: 8 bottom: 8} }
                        }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as prompt_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    prompt_script_mod(vm);
}

#[derive(Clone, Debug, Default)]
pub enum IntervalAction {
    Picked(Timeframe),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct IntervalPrompt {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    locale: Locale,
    #[rust]
    typed: String,
    /// Enter was pressed on something that is no interval.
    #[rust]
    refused: bool,
    /// The field can take the keyboard only once it has been drawn.
    #[rust]
    wants_keyboard: bool,
}

impl IntervalPrompt {
    fn refresh(&mut self, cx: &mut Cx) {
        let found = Timeframe::typed(&self.typed).map_or("–", Timeframe::as_str);
        self.view.widget(cx, ids!(found)).set_text(cx, found);
        let (note, tone) = if self.refused {
            let all = TIMEFRAMES.join(", ");
            let note = self.locale.text(Message::IntervalUnknown);
            (note.replace("{}", &all), Tone::Error)
        } else {
            let note = self.locale.text(Message::IntervalHint).to_string();
            (note, Tone::Muted)
        };
        let label = self.view.zt_label(cx, ids!(note));
        label.set_tone(cx, tone);
        label.set_text(cx, &note);
        self.view.redraw(cx);
    }

    fn close(&mut self, cx: &mut Cx) {
        cx.set_key_focus(Area::Empty);
        self.view.modal(cx, ids!(modal)).close(cx);
    }

    fn apply(&mut self, cx: &mut Cx) {
        if let Some(timeframe) = Timeframe::typed(&self.typed) {
            cx.widget_action(self.widget_uid(), IntervalAction::Picked(timeframe));
            self.close(cx);
        } else {
            self.refused = true;
            self.refresh(cx);
        }
    }
}

impl Widget for IntervalPrompt {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        let input = self.view.zt_input(cx, ids!(field.input)).widget_uid();
        for action in actions.filter_widget_actions_cast::<TextInputAction>(input) {
            match action {
                TextInputAction::Changed(text) => {
                    self.typed = text;
                    self.refused = false;
                    self.refresh(cx);
                }
                TextInputAction::Returned(..) => self.apply(cx),
                TextInputAction::Escaped => self.close(cx),
                _ => {}
            }
        }
        if self.view.zt_button(cx, ids!(apply)).clicked(actions) {
            self.apply(cx);
        }
        if self.view.zt_button(cx, ids!(close)).clicked(actions) {
            self.close(cx);
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk_all(cx, scope, walk);
        let open = self.view.modal(cx, ids!(modal)).is_open();
        if open && std::mem::take(&mut self.wants_keyboard) {
            self.view.zt_input(cx, ids!(field.input)).focus_end(cx);
        }
        DrawStep::done()
    }
}

impl IntervalPromptRef {
    /// Opens with the key that was pressed already in it.
    pub fn open(&self, cx: &mut Cx, first: char, locale: Locale) {
        let Some(mut prompt) = self.borrow_mut() else {
            return;
        };
        prompt.locale = locale;
        prompt.typed = first.to_string();
        prompt.refused = false;
        prompt.wants_keyboard = true;
        for (id, message) in [
            (ids!(title), Message::ChangeInterval),
            (ids!(apply), Message::Apply),
        ] {
            let text = locale.text(message);
            prompt.view.widget(cx, id).set_text(cx, text);
        }
        let typed = prompt.typed.clone();
        prompt
            .view
            .widget(cx, ids!(field.input))
            .set_text(cx, &typed);
        prompt.refresh(cx);
        prompt.view.modal(cx, ids!(modal)).open(cx);
    }

    pub fn picked(&self, actions: &Actions) -> Option<Timeframe> {
        actions
            .filter_widget_actions_cast::<IntervalAction>(self.widget_uid())
            .find_map(|action| match action {
                IntervalAction::Picked(timeframe) => Some(timeframe),
                IntervalAction::None => None,
            })
    }
}
