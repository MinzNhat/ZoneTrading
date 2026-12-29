//! The quick ring's settings: the seven places a right-button drag on the chart can pick,
//! each holding an interval, a drawing tool or a symbol. A row opens its choices; picking
//! one fills the place. The bottom place always opens this dialog.
use crate::i18n::{Locale, Message};
use editor::{RingEditorAction, RingEditorWidgetExt};
use makepad_widgets::{modal::ModalWidgetExt, *};
use zt_application::preferences::quick_ring::Ring;
use zt_application::preferences::quick_ring::Slot;
use zt_application::preferences::quick_ring::SLOTS;
use zt_core::market::symbols::short_name;
use zt_ui::components::{ZtButtonWidgetExt, ZtDialogWidgetExt, ZtInputWidgetExt, ZtLabelWidgetExt};

/// Narrower windows show only the ring; a blade then opens the table.
const NARROW: f64 = 560.0;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.QuickRingDialogBase = #(QuickRingDialog::register_widget(vm))
        mod.widgets.QuickRingDialog = set_type_default() do mod.widgets.QuickRingDialogBase{
            width: Fit height: Fit
            modal := ZtModal{
                bg_view.draw_bg.color: #00000066
                content := ZtDialog{
                    wide: 720 tall: 520
                    flow: Overlay
                    View{
                    width: Fill height: Fill
                    flow: Down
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
                        padding: Inset{left: 14 right: 14 bottom: 8}
                        hint := ZtLabel{ width: Fill wrap: true size: 10 tone: Tone.Muted }
                    }
                    board := View{
                        width: Fill height: Fill
                        flow: Overlay
                        padding: Inset{left: 12 right: 12 top: 4 bottom: 12}
                        // First, so a press on the search reaches it before the editor below.
                        search_box := View{
                            width: 320 height: Fit
                            search := ZtField{ width: Fill height: 30 icon.icon: IconName.Search }
                        }
                        editor := RingEditor{}
                    }
                    ZtPanel{
                        width: Fill height: 43
                        flow: Right spacing: 6
                        padding: Inset{bottom: 0.4 left: 12 right: 12}
                        align: Align{x: 1.0 y: 0.5}
                        edges: Inset{top: 1}
                        reset := ZtButton{ height: 28 radius: 5 padding_x: 12 variant: ButtonVariant.Outline }
                        View{ width: Fill height: 1 }
                        back := ZtButton{ visible: false height: 28 radius: 5 padding_x: 12 weight: Weight.Regular }
                        done := ZtButton{ height: 28 radius: 5 padding_x: 12 variant: ButtonVariant.Primary }
                    }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as quick_ring_script_mod;

pub mod editor;

pub fn script_mod(vm: &mut ScriptVm) {
    editor::script_mod(vm);
    quick_ring_script_mod(vm);
}

#[derive(Clone, Debug, Default)]
pub enum QuickRingAction {
    /// The ring changed; save it.
    Changed(Ring),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct QuickRingDialog {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    ring: Option<Ring>,
    #[rust]
    locale: Locale,
    /// The slot whose choices are shown; `None` shows the seven places.
    #[rust]
    editing: Option<usize>,
    /// Symbols offered as choices: the watchlist and the open charts.
    #[rust]
    symbols: Vec<String>,
    #[rust]
    open: bool,
}

/// Where each slot sits on the ring, in words.
const DIRECTIONS: [Message; SLOTS] = [
    Message::QuickRingTop,
    Message::QuickRingTopRight,
    Message::QuickRingRight,
    Message::QuickRingBottomRight,
    Message::QuickRingBottomLeft,
    Message::QuickRingLeft,
    Message::QuickRingTopLeft,
];

/// What the chart's ring is told for a blade that opens the chart settings: it draws an icon.
pub const CHART_SETTINGS_MARK: &str = "\u{1}chart-settings";
/// Put before a drawing tool's id: the chart's ring draws the tool's icon, no words.
pub const TOOL_MARK: &str = "\u{1}tool:";

/// What a slot shows: the interval, the tool's name or the symbol's short name.
pub fn slot_label(slot: &Slot, locale: Locale) -> String {
    match slot {
        Slot::Empty => String::new(),
        Slot::Timeframe(one) => one.as_str().to_string(),
        Slot::Tool(id) => locale.drawing_tool(id).to_string(),
        Slot::Symbol(name) => short_name(name).to_string(),
        Slot::ChartSettings => locale.text(Message::QuickRingChartSettings).to_string(),
    }
}

impl QuickRingDialog {
    pub fn open(&mut self, cx: &mut Cx, ring: &Ring, symbols: Vec<String>, locale: Locale) {
        self.ring = Some(ring.clone());
        self.symbols = symbols;
        self.locale = locale;
        self.editing = None;
        self.open = true;
        let text = |message| locale.text(message);
        self.view
            .zt_label(cx, ids!(title))
            .set_text(cx, text(Message::QuickRing));
        self.view
            .zt_label(cx, ids!(hint))
            .set_text(cx, text(Message::QuickRingHint));
        for (id, message) in [
            (ids!(reset), Message::QuickRingReset),
            (ids!(back), Message::QuickRingBack),
            (ids!(done), Message::KeysDone),
        ] {
            self.view.zt_button(cx, id).set_text(cx, text(message));
        }
        self.view
            .zt_input(cx, ids!(search.input))
            .set_placeholder(cx, text(Message::QuickRingSymbolHint));
        self.view
            .ring_editor(cx, ids!(editor))
            .set(cx, ring, &self.symbols, locale);
        self.fill(cx);
        self.view.zt_dialog(cx, ids!(content)).reset();
        self.view.modal(cx, ids!(modal)).open(cx);
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    fn fill(&mut self, cx: &mut Cx) {
        let locale = self.locale;
        let text = |message| locale.text(message).to_string();
        let Some(ring) = self.ring.clone() else {
            return;
        };
        let editing = self.editing;
        let title = match editing {
            Some(slot) => format!("{} · {}", text(Message::QuickRing), text(DIRECTIONS[slot])),
            None => text(Message::QuickRing),
        };
        self.view.zt_label(cx, ids!(title)).set_text(cx, &title);
        self.view
            .ring_editor(cx, ids!(editor))
            .set(cx, &ring, &self.symbols, locale);
        self.view
            .zt_button(cx, ids!(back))
            .set_visible(cx, editing.is_some());
        self.view
            .zt_button(cx, ids!(reset))
            .set_visible(cx, editing.is_none());
        self.view.redraw(cx);
    }

    fn put(&mut self, cx: &mut Cx, slot: usize, held: Slot) {
        let Some(ring) = self.ring.as_mut() else {
            return;
        };
        ring.slots[slot] = held;
        let ring = ring.clone();
        self.choose(cx, None);
        cx.widget_action(self.widget_uid(), QuickRingAction::Changed(ring));
    }

    /// Shows the table for one blade, or the ring again; the search starts empty either way.
    fn choose(&mut self, cx: &mut Cx, slot: Option<usize>) {
        self.editing = slot;
        self.view.widget(cx, ids!(search.input)).set_text(cx, "");
        self.view.ring_editor(cx, ids!(editor)).set_query(cx, "");
        self.fill(cx);
    }

    fn close(&mut self, cx: &mut Cx) {
        self.open = false;
        self.editing = None;
        self.view.modal(cx, ids!(modal)).close(cx);
    }
}

impl Widget for QuickRingDialog {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        for action in self.view.ring_editor(cx, ids!(editor)).actions(actions) {
            match action {
                RingEditorAction::Changed(ring) => {
                    self.ring = Some(ring.clone());
                    cx.widget_action(self.widget_uid(), QuickRingAction::Changed(ring));
                }
                RingEditorAction::Pick(slot) => self.choose(cx, Some(slot)),
                RingEditorAction::Search => self.view.zt_input(cx, ids!(search.input)).focus(cx),
                RingEditorAction::Picked(held) => {
                    if let Some(slot) = self.editing {
                        self.put(cx, slot, held);
                    }
                }
                RingEditorAction::None => {}
            }
        }
        let input = self.view.zt_input(cx, ids!(search.input));
        let typed = actions
            .filter_widget_actions_cast::<TextInputAction>(input.widget_uid())
            .any(|action| matches!(action, TextInputAction::Changed(..)));
        if typed {
            let query = self.view.widget(cx, ids!(search.input)).text();
            self.view
                .ring_editor(cx, ids!(editor))
                .set_query(cx, &query);
        }
        if self.view.zt_button(cx, ids!(back)).clicked(actions) {
            self.choose(cx, None);
        }
        if self.view.zt_button(cx, ids!(reset)).clicked(actions) {
            let ring = Ring::default();
            self.ring = Some(ring.clone());
            self.fill(cx);
            cx.widget_action(self.widget_uid(), QuickRingAction::Changed(ring));
        }
        for id in [ids!(close), ids!(done)] {
            if self.view.zt_button(cx, id).clicked(actions) {
                self.close(cx);
            }
        }
        if self.view.modal(cx, ids!(modal)).dismissed(actions) {
            self.open = false;
            self.editing = None;
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let narrow = cx.current_pass_size().x < NARROW;
        self.view
            .ring_editor(cx, ids!(editor))
            .set_layout(cx, narrow, self.editing);
        let search = self.view.view(cx, ids!(search_box));
        search.set_visible(cx, !narrow || self.editing.is_some());
        let width = match self.editing {
            Some(_) => Size::fill(),
            None => Size::Fixed(editor::LEFT),
        };
        search.set_walk(
            cx,
            Walk {
                width,
                height: Size::fit(),
                ..Walk::default()
            },
        );
        self.view.draw_walk(cx, scope, walk)
    }
}

impl QuickRingDialogRef {
    pub fn open(&self, cx: &mut Cx, ring: &Ring, symbols: Vec<String>, locale: Locale) {
        if let Some(mut inner) = self.borrow_mut() {
            inner.open(cx, ring, symbols, locale);
        }
    }

    pub fn is_open(&self) -> bool {
        self.borrow().is_some_and(|inner| inner.is_open())
    }

    pub fn changed(&self, actions: &Actions) -> Option<Ring> {
        let item = actions.find_widget_action(self.widget_uid())?;
        match item.cast() {
            QuickRingAction::Changed(ring) => Some(ring),
            QuickRingAction::None => None,
        }
    }
}
