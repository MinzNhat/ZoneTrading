//! The keyboard shortcuts page of the account menu, as the old app's Shortcuts tab: every
//! action with its keys; a click records new keys, Backspace removes them, a key another
//! action had moves over, and reserved keys are refused.
use crate::i18n::{Locale, Message};
use makepad_widgets::{modal::ModalWidgetExt, *};
use zt_application::preferences::shortcuts::{actions, Check, Chord, Group, Keymap, GROUPS};
use zt_ui::components::{
    Icon, MenuEntry, MenuItem, Trailing, ZtButtonWidgetExt, ZtDialogWidgetExt, ZtLabelWidgetExt,
    ZtMenuWidgetExt,
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.ShortcutsDialogBase = #(ShortcutsDialog::register_widget(vm))
        mod.widgets.ShortcutsDialog = set_type_default() do mod.widgets.ShortcutsDialogBase{
            width: Fit height: Fit
            modal := ZtModal{
                bg_view.draw_bg.color: #00000066
                content := ZtDialog{
                    wide: 460 tall: 600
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
                    ZtPanel{
                        width: Fill height: Fill
                        edges: Inset{top: 1}
                        ScrollYView{
                            width: Fill height: Fill
                            padding: Inset{left: 6 right: 6 top: 4 bottom: 4}
                            rows := ZtMenu{ row_height: 30 padding_x: 8 }
                        }
                    }
                    note_box := View{
                        width: Fill height: Fit
                        padding: Inset{left: 14 right: 14 top: 6 bottom: 2}
                        note := ZtLabel{ width: Fill wrap: true size: 10 tone: Tone.Muted }
                    }
                    ZtPanel{
                        width: Fill height: 43
                        flow: Right spacing: 6
                        padding: Inset{bottom: 0.4 left: 12 right: 12}
                        align: Align{x: 1.0 y: 0.5}
                        edges: Inset{top: 1}
                        reset_all := ZtButton{ height: 28 radius: 5 padding_x: 12 variant: ButtonVariant.Outline }
                        View{ width: Fill height: 1 }
                        reset := ZtButton{ height: 28 radius: 5 padding_x: 12 weight: Weight.Regular }
                        done := ZtButton{ height: 28 radius: 5 padding_x: 12 variant: ButtonVariant.Primary }
                    }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as shortcuts_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    shortcuts_script_mod(vm);
}

#[derive(Clone, Debug, Default)]
pub enum ShortcutsAction {
    /// The keys changed; save them.
    Changed(Keymap),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ShortcutsDialog {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    map: Keymap,
    #[rust]
    locale: Locale,
    /// The action whose row was clicked: the next key goes to it.
    #[rust]
    recording: Option<&'static str>,
    /// The last row clicked, for Reset.
    #[rust]
    chosen: Option<&'static str>,
    #[rust]
    open: bool,
}

/// The key a key event names, as the web names it, with the keys held; `None` for a
/// modifier alone.
pub fn chord_of(key: &KeyEvent) -> Option<Chord> {
    let name = format!("{:?}", key.key_code);
    let code = match name.as_str() {
        "Control" | "Alt" | "Shift" | "Logo" | "Capslock" | "Unknown" => return None,
        "LBracket" => "BracketLeft".to_string(),
        "RBracket" => "BracketRight".to_string(),
        "Equals" => "Equal".to_string(),
        "Backtick" => "Backquote".to_string(),
        "ReturnKey" | "NumpadEnter" => "Enter".to_string(),
        other => match other.strip_prefix("Key") {
            Some(digit) if digit.len() == 1 && digit.chars().all(|c| c.is_ascii_digit()) => {
                format!("Digit{digit}")
            }
            _ => match other.strip_prefix("Numpad") {
                Some(digit) if digit.len() == 1 && digit.chars().all(|c| c.is_ascii_digit()) => {
                    format!("Digit{digit}")
                }
                _ => other.to_string(),
            },
        },
    };
    let held = key.modifiers;
    Some(Chord {
        code,
        command: held.control || held.logo,
        shift: held.shift,
        alt: held.alt,
    })
}

fn group_name(group: Group) -> Message {
    match group {
        Group::Navigation => Message::KeysNavigation,
        Group::Chart => Message::KeysChart,
        Group::Drawing => Message::KeysDrawing,
        Group::Tools => Message::KeysTools,
        Group::Replay => Message::KeysReplay,
    }
}

impl ShortcutsDialog {
    pub fn open(&mut self, cx: &mut Cx, map: &Keymap, locale: Locale) {
        self.map = map.clone();
        self.locale = locale;
        self.recording = None;
        self.chosen = None;
        self.open = true;
        let text = |message| locale.text(message);
        self.view
            .zt_label(cx, ids!(title))
            .set_text(cx, text(Message::KeyboardShortcuts));
        self.view
            .zt_label(cx, ids!(hint))
            .set_text(cx, text(Message::KeysHint));
        self.view
            .zt_button(cx, ids!(reset_all))
            .set_text(cx, text(Message::KeysResetAll));
        self.view
            .zt_button(cx, ids!(reset))
            .set_text(cx, text(Message::KeysReset));
        self.view
            .zt_button(cx, ids!(done))
            .set_text(cx, text(Message::KeysDone));
        self.say(cx, "");
        self.fill(cx);
        self.view.zt_dialog(cx, ids!(content)).reset();
        self.view.modal(cx, ids!(modal)).open(cx);
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    fn say(&mut self, cx: &mut Cx, note: &str) {
        self.view.zt_label(cx, ids!(note)).set_text(cx, note);
    }

    fn label(&self, id: &str) -> String {
        if let Some(tool) = zt_application::preferences::shortcuts::tool_of(id) {
            return self.locale.drawing_tool(tool).to_string();
        }
        self.locale.shortcut(id).to_string()
    }

    fn fill(&mut self, cx: &mut Cx) {
        let all = actions();
        let mut entries = Vec::new();
        for group in GROUPS {
            entries.push(MenuEntry::Heading(
                self.locale.text(group_name(group)).to_string(),
            ));
            for one in all.iter().filter(|one| one.group == group) {
                let keys = if self.recording == Some(one.id) {
                    Trailing::Pill(self.locale.text(Message::KeysPress).to_string())
                } else if let Some(shown) = one.display {
                    Trailing::Keys(vec![shown.to_string()])
                } else {
                    let list: Vec<String> =
                        self.map.chords(one.id).iter().map(Chord::label).collect();
                    if list.is_empty() {
                        Trailing::Keys(vec!["—".to_string()])
                    } else {
                        Trailing::Keys(list)
                    }
                };
                let mut item =
                    MenuItem::new(LiveId::from_str(one.id), Icon::None, self.label(one.id))
                        .trailing(keys);
                item.faint = !one.rebindable;
                item.active = self.recording == Some(one.id);
                if self.map.is_changed(one.id) {
                    item.hint = self.locale.text(Message::KeysChanged).to_string();
                }
                entries.push(MenuEntry::Row(item));
            }
        }
        self.view.zt_menu(cx, ids!(rows)).set_entries(cx, entries);
    }

    fn changed(&mut self, cx: &mut Cx) {
        self.fill(cx);
        let map = self.map.clone();
        cx.widget_action(self.widget_uid(), ShortcutsAction::Changed(map));
    }

    fn record(&mut self, cx: &mut Cx, id: &'static str, key: &KeyEvent) {
        let locale = self.locale;
        if matches!(key.key_code, KeyCode::Escape) {
            self.recording = None;
            self.say(cx, "");
            return self.fill(cx);
        }
        if matches!(key.key_code, KeyCode::Backspace | KeyCode::Delete) {
            self.recording = None;
            for chord in self.map.chords(id) {
                self.map.unbind(id, &chord);
            }
            self.say(cx, "");
            return self.changed(cx);
        }
        let Some(chord) = chord_of(key) else {
            return;
        };
        let note = match self.map.check(id, &chord) {
            Check::Reserved | Check::Fixed => {
                let text = locale
                    .text(Message::KeysReserved)
                    .replace("{}", &chord.label());
                return self.say(cx, &text);
            }
            Check::Typing => {
                let text = locale
                    .text(Message::KeysTyping)
                    .replace("{}", &chord.label());
                return self.say(cx, &text);
            }
            Check::Taken(others) => {
                let names: Vec<String> = others.iter().map(|one| self.label(one)).collect();
                locale
                    .text(Message::KeysMoved)
                    .replace("{}", &chord.label())
                    .replace("{name}", &names.join(", "))
            }
            Check::Ok => String::new(),
        };
        self.map.bind(id, chord);
        self.recording = None;
        self.say(cx, &note);
        self.changed(cx);
    }

    fn close(&mut self, cx: &mut Cx) {
        self.open = false;
        self.recording = None;
        self.view.modal(cx, ids!(modal)).close(cx);
    }
}

impl Widget for ShortcutsDialog {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if let (Some(id), Event::KeyDown(key)) = (self.recording, event) {
            if self.open {
                return self.record(cx, id, key);
            }
        }
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        if let Some(row) = self.view.zt_menu(cx, ids!(rows)).selected(actions) {
            let found = actions_list()
                .into_iter()
                .find(|(id, rebindable)| LiveId::from_str(id) == row && *rebindable);
            if let Some((id, _)) = found {
                self.recording = Some(id);
                self.chosen = Some(id);
                self.say(cx, "");
                self.fill(cx);
            }
        }
        if self.view.zt_button(cx, ids!(reset)).clicked(actions) {
            if let Some(id) = self.chosen {
                self.recording = None;
                self.map.reset(id);
                self.changed(cx);
            }
        }
        if self.view.zt_button(cx, ids!(reset_all)).clicked(actions) {
            self.recording = None;
            self.map.reset_all();
            self.say(cx, "");
            self.changed(cx);
        }
        for id in [ids!(close), ids!(done)] {
            if self.view.zt_button(cx, id).clicked(actions) {
                self.close(cx);
            }
        }
        if self.view.modal(cx, ids!(modal)).dismissed(actions) {
            self.open = false;
            self.recording = None;
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

fn actions_list() -> Vec<(&'static str, bool)> {
    actions()
        .into_iter()
        .map(|one| (one.id, one.rebindable))
        .collect()
}

impl ShortcutsDialogRef {
    pub fn open(&self, cx: &mut Cx, map: &Keymap, locale: Locale) {
        if let Some(mut inner) = self.borrow_mut() {
            inner.open(cx, map, locale);
        }
    }

    pub fn is_open(&self) -> bool {
        self.borrow().is_some_and(|inner| inner.is_open())
    }

    pub fn changed(&self, actions: &Actions) -> Option<Keymap> {
        let item = actions.find_widget_action(self.widget_uid())?;
        match item.cast() {
            ShortcutsAction::Changed(map) => Some(map),
            ShortcutsAction::None => None,
        }
    }
}
