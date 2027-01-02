//! The button at the end of the bar that says how many charts are shown, and how: ready-made or
//! drawn on a board.
use super::board::{ChartBoardWidgetRefExt, Drawn};
use crate::i18n::{Locale, Message};
use makepad_widgets::{popover::PopoverWidgetExt, *};
use zt_core::layout::arrangement::{Arrangement, Shape, MOST_CHARTS};
use zt_ui::components::{Icon, ZtButtonWidgetExt, ZtButtonWidgetRefExt, ZtSwitchWidgetRefExt};

const CHOICES: [&[LiveId]; 10] = [
    ids!(choice_0),
    ids!(choice_1),
    ids!(choice_2),
    ids!(choice_3),
    ids!(choice_4),
    ids!(choice_5),
    ids!(choice_6),
    ids!(choice_7),
    ids!(choice_8),
    ids!(choice_9),
];

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Choice = ZtIconButton{ width: 30 height: 30 icon_size: 20 icon_stroke: 1.2 radius: 4 tone: Tone.Muted }
        let Row = ZtPanel{
            width: Fill height: 39
            flow: Right spacing: 3
            padding: Inset{left: 2 right: 2}
            align: Align{x: 0.0 y: 0.5}
        }
        let Count = ZtLabel{ width: 19 size: 10 tone: Tone.Muted justify: 0.5 }

        mod.widgets.ArrangementPickerBase = #(ArrangementPicker::register_widget(vm))
        mod.widgets.ArrangementPicker = set_type_default() do mod.widgets.ArrangementPickerBase{
            width: Fit height: Fit
            popup := ZtPopover{
                placement: BottomEnd
                button := ZtIconButton{ width: 28 height: 24 icon_size: 14 icon_stroke: 1.7 radius: 5 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 6 right: 6} }
                content := ZtPanel{
                    width: 268 height: Fit
                    flow: Down
                    padding: 5
                    surface: Surface.Card
                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                    radius: 6
                    Row{ Count{ text: "1" } choice_0 := Choice{} }
                    Row{ edges: Inset{top: 1} Count{ text: "2" } choice_1 := Choice{} choice_2 := Choice{} }
                    Row{
                        edges: Inset{top: 1}
                        Count{ text: "3" }
                        choice_3 := Choice{} choice_4 := Choice{} choice_5 := Choice{}
                        choice_6 := Choice{} choice_7 := Choice{} choice_8 := Choice{}
                    }
                    Row{ edges: Inset{top: 1} Count{ text: "4" } choice_9 := Choice{} }
                    // Several charts scroll and zoom together, at the same moments. A press
                    // anywhere on the row turns it on or off, not only on its switch.
                    link_row := ZtPanel{
                        width: Fill height: 36
                        flow: Right spacing: 8
                        padding: Inset{left: 4 right: 4}
                        align: Align{x: 0.0 y: 0.5}
                        edges: Inset{top: 1}
                        link_text := ZtLabel{ width: Fill size: 11 }
                        link_time := ZtSwitch{}
                    }
                    ZtPanel{
                        width: Fill height: Fit
                        flow: Down spacing: 7
                        padding: Inset{top: 7}
                        edges: Inset{top: 1}
                        View{
                            width: Fill height: Fit
                            flow: Right
                            padding: Inset{left: 3 right: 3}
                            draw_title := ZtLabel{ width: Fill weight: Weight.Medium }
                            draw_count := ZtLabel{ tone: Tone.Muted }
                        }
                        board := ChartBoard{}
                        View{
                            width: Fill height: 28
                            flow: Right spacing: 6
                            draw_clear := ZtButton{ width: Fill height: 28 radius: 4 variant: ButtonVariant.Outline }
                            draw_apply := ZtButton{ width: Fill height: 28 radius: 4 variant: ButtonVariant.Primary }
                        }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as picker_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    picker_script_mod(vm);
}

fn look(arrangement: Arrangement) -> (Icon, Message) {
    match arrangement {
        Arrangement::One => (Icon::OneChart, Message::ChartsOne),
        Arrangement::TwoColumns => (Icon::TwoColumns, Message::ChartsTwoColumns),
        Arrangement::TwoRows => (Icon::TwoRows, Message::ChartsTwoRows),
        Arrangement::ThreeColumns => (Icon::ThreeColumns, Message::ChartsThreeColumns),
        Arrangement::ThreeRows => (Icon::ThreeRows, Message::ChartsThreeRows),
        Arrangement::ThreeLeft => (Icon::ThreeLeft, Message::ChartsThreeLeft),
        Arrangement::ThreeRight => (Icon::ThreeRight, Message::ChartsThreeRight),
        Arrangement::ThreeTop => (Icon::ThreeTop, Message::ChartsThreeTop),
        Arrangement::ThreeBottom => (Icon::ThreeBottom, Message::ChartsThreeBottom),
        Arrangement::Four => (Icon::FourCharts, Message::ChartsFour),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    Preset(Arrangement),
    Drawn(Vec<Drawn>),
}

#[derive(Clone, Debug, Default)]
pub enum ArrangementAction {
    Picked(Picked),
    /// The charts share one time axis, or each has its own.
    LinkTime(bool),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ArrangementPicker {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    shape: Shape,
    /// Whether the charts share one time axis, as the switch shows it.
    #[rust]
    link_on: bool,
    #[rust]
    link_name: String,
}

impl ArrangementPicker {
    /// Start with a clean board each time the custom layout dropdown opens.
    fn show_board(&mut self, cx: &mut Cx) {
        let content = self.view.popover(cx, ids!(popup)).content();
        let board = content.chart_board(cx, ids!(board));
        board.set_blocks(cx, Vec::new());
        self.show_count(cx);
    }

    fn show_count(&mut self, cx: &mut Cx) {
        let content = self.view.popover(cx, ids!(popup)).content();
        let count = content.chart_board(cx, ids!(board)).blocks().len();
        let text = format!("{count}/{MOST_CHARTS}");
        content.widget(cx, ids!(draw_count)).set_text(cx, &text);
        for id in [ids!(draw_clear), ids!(draw_apply)] {
            let button = content.zt_button(cx, id);
            button.update(cx, |button| button.enabled = count > 0);
        }
    }

    fn pick(&self, cx: &mut Cx, picked: Picked) {
        self.view.popover(cx, ids!(popup)).close(cx);
        cx.widget_action(self.widget_uid(), ArrangementAction::Picked(picked));
    }
}

impl Widget for ArrangementPicker {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        // Before what is inside: the row takes the press, also on its switch.
        let row = self
            .view
            .popover(cx, ids!(popup))
            .content()
            .widget(cx, ids!(link_row));
        match event.hits(cx, row.area()) {
            Hit::FingerHoverIn(_) | Hit::FingerHoverOver(_) => cx.set_cursor(MouseCursor::Hand),
            Hit::FingerUp(press) if press.is_over && !press.cancelled && press.is_primary_hit() => {
                let on = !self.link_on;
                self.link_on = on;
                let content = self.view.popover(cx, ids!(popup)).content();
                let text = self.link_name.clone();
                content.zt_switch(cx, ids!(link_time)).show(cx, on, &text);
                cx.widget_action(self.widget_uid(), ArrangementAction::LinkTime(on));
            }
            _ => {}
        }
        self.view.handle_event(cx, event, scope);
        if let Event::Actions(actions) = event {
            let popup = self.view.popover(cx, ids!(popup));
            let button = self.view.zt_button(cx, ids!(button));
            if popup.opened(actions) {
                button.set_open(cx, true);
                self.show_board(cx);
            }
            if popup.closed(actions) || popup.dismissed(actions) {
                button.set_open(cx, false);
                button.set_active(cx, self.shape.count() > 1);
            }
            let content = popup.content();
            for (id, arrangement) in CHOICES.iter().zip(Arrangement::ALL) {
                if content.zt_button(cx, id).clicked(actions) {
                    self.pick(cx, Picked::Preset(arrangement));
                }
            }
            if let Some(on) = content.zt_switch(cx, ids!(link_time)).changed(actions) {
                self.link_on = on;
                cx.widget_action(self.widget_uid(), ArrangementAction::LinkTime(on));
            }
            let board = content.chart_board(cx, ids!(board));
            if content.zt_button(cx, ids!(draw_clear)).clicked(actions) {
                board.set_blocks(cx, Vec::new());
                self.show_count(cx);
            }
            if board.changed(actions) {
                self.show_count(cx);
            }
            if content.zt_button(cx, ids!(draw_apply)).clicked(actions) {
                self.pick(cx, Picked::Drawn(board.blocks()));
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

impl ArrangementPickerRef {
    pub fn show(
        &self,
        cx: &mut Cx,
        shape: &Shape,
        preset: Option<Arrangement>,
        link_time: bool,
        locale: Locale,
    ) {
        let Some(mut picker) = self.borrow_mut() else {
            return;
        };
        picker.shape = shape.clone();
        picker.link_on = link_time;
        let button = picker.view.zt_button(cx, ids!(button));
        button.update(cx, |button| {
            button.icon = preset.map_or(Icon::Grid, |one| look(one).0)
        });
        button.set_active(cx, shape.count() > 1);
        button.set_tooltip(cx, locale.text(Message::ChartArrangement));
        let content = picker.view.popover(cx, ids!(popup)).content();
        for (id, arrangement) in CHOICES.iter().zip(Arrangement::ALL) {
            let (icon, name) = look(arrangement);
            let choice = content.zt_button(cx, id);
            choice.update(cx, |button| button.icon = icon);
            choice.set_active(cx, Some(arrangement) == preset);
            choice.set_tooltip(cx, locale.text(name));
        }
        let text = locale.text(Message::LinkTime);
        picker.link_name = text.to_string();
        content
            .zt_switch(cx, ids!(link_time))
            .show(cx, link_time, text);
        for (id, message) in [
            (ids!(link_text), Message::LinkTime),
            (ids!(draw_title), Message::DrawCharts),
            (ids!(draw_clear), Message::DrawClear),
            (ids!(draw_apply), Message::DrawApply),
        ] {
            content.widget(cx, id).set_text(cx, locale.text(message));
        }
    }

    pub fn picked(&self, actions: &Actions) -> Option<Picked> {
        let action = actions.find_widget_action(self.widget_uid())?;
        match action.cast() {
            ArrangementAction::Picked(picked) => Some(picked),
            _ => None,
        }
    }

    /// The charts were set to share one time axis, or not.
    pub fn link_time(&self, actions: &Actions) -> Option<bool> {
        let action = actions.find_widget_action(self.widget_uid())?;
        match action.cast() {
            ArrangementAction::LinkTime(on) => Some(on),
            _ => None,
        }
    }
}
