//! Invisible keyboard/IME collector for true WYSIWYG inline drawing text editing.
//! The chart canvas itself renders the live text, rotation, line gap, and caret directly so
//! what you see while typing is 100% identical to the final drawing.
use makepad_widgets::{text_input::TextInputAction, *};
use zt_ui::components::ZtInputWidgetExt;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.WordsEditorBase = #(WordsEditor::register_widget(vm))
        mod.widgets.WordsEditor = set_type_default() do mod.widgets.WordsEditorBase{
            width: 1 height: 1
            visible: false
            input := ZtInput{
                width: 1 height: 1
                is_multiline: true
                submit_on_enter: true
            }
        }
    }
}
use dsl::script_mod as words_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    words_script_mod(vm);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum WordsAction {
    Live(String, String, (usize, usize)),
    Done(String, String),
    Cancel(String),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct WordsEditor {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    /// The drawing being edited and its original words before editing.
    #[rust]
    edited: Option<(String, String)>,
    #[rust]
    typed: String,
    #[rust]
    last_selection: (usize, usize),
    #[rust]
    wants_keyboard: bool,
}

impl WordsEditor {
    fn finish(&mut self, cx: &mut Cx, keep: bool) {
        let Some((id, before)) = self.edited.take() else {
            return;
        };
        let words = if keep {
            std::mem::take(&mut self.typed)
        } else {
            before
        };
        self.view.set_visible(cx, false);
        self.view.redraw(cx);
        let action = if keep {
            WordsAction::Done(id, words)
        } else {
            WordsAction::Cancel(id)
        };
        cx.widget_action(self.widget_uid(), action);
    }
}

impl Widget for WordsEditor {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.edited.is_none() {
            return;
        }
        self.view.handle_event(cx, event, scope);
        let sel = self.view.zt_input(cx, ids!(input)).selection_bytes();
        let mut emitted_live = false;
        if let Event::Actions(actions) = event {
            let input = self.view.zt_input(cx, ids!(input)).widget_uid();
            for action in actions.filter_widget_actions_cast::<TextInputAction>(input) {
                match action {
                    TextInputAction::Changed(text) => {
                        self.typed = text.clone();
                        self.last_selection = sel;
                        if let Some((id, _)) = &self.edited {
                            cx.widget_action(
                                self.widget_uid(),
                                WordsAction::Live(id.clone(), text, sel),
                            );
                            emitted_live = true;
                        }
                    }
                    TextInputAction::Returned(..) => {
                        self.finish(cx, true);
                        return;
                    }
                    TextInputAction::KeyFocusLost if !self.wants_keyboard => {
                        self.finish(cx, true);
                        return;
                    }
                    TextInputAction::Escaped => {
                        self.finish(cx, false);
                        return;
                    }
                    _ => {}
                }
            }
        }
        if !emitted_live && sel != self.last_selection {
            self.last_selection = sel;
            if let Some((id, _)) = &self.edited {
                cx.widget_action(
                    self.widget_uid(),
                    WordsAction::Live(id.clone(), self.typed.clone(), sel),
                );
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let step = self.view.draw_walk(cx, scope, walk);
        if self.edited.is_some() && std::mem::take(&mut self.wants_keyboard) {
            self.view.zt_input(cx, ids!(input)).focus_end(cx);
        }
        step
    }
}

impl WordsEditorRef {
    /// Begins capturing keyboard/IME input for the drawing `id`.
    pub fn open(&self, cx: &mut Cx, id: String, words: &str) {
        self.open_inner(cx, id, words, true);
    }

    /// Opens inline editing visuals for automated typing (Zoni) without taking OS keyboard/IME focus.
    pub fn open_silent(&self, cx: &mut Cx, id: String, words: &str) {
        self.open_inner(cx, id, words, false);
    }

    fn open_inner(&self, cx: &mut Cx, id: String, words: &str, focus: bool) {
        let Some(mut editor) = self.borrow_mut() else {
            return;
        };
        editor.finish(cx, true);
        editor.edited = Some((id, words.to_string()));
        editor.typed = words.to_string();
        editor.last_selection = (words.len(), words.len());
        editor.wants_keyboard = focus;
        let input = editor.view.zt_input(cx, ids!(input));
        input.set_text(cx, words);
        input.set_placeholder(cx, "");
        input.set_style(cx, Some([0.0; 4]), Some(1.0));
        editor.view.set_visible(cx, true);
        editor.view.redraw(cx);
    }

    /// Closes the hidden IME collector silently (without emitting a stale `WordsAction::Done`).
    pub fn close_silent(&self, cx: &mut Cx) {
        if let Some(mut editor) = self.borrow_mut() {
            editor.edited = None;
            editor.typed.clear();
            editor.wants_keyboard = false;
            editor.view.set_visible(cx, false);
            editor.view.redraw(cx);
        }
    }

    pub fn is_open(&self) -> bool {
        self.borrow().is_some_and(|editor| editor.edited.is_some())
    }

    /// Puts `words` in the open editor as if they had been typed, so finishing keeps them.
    pub fn type_in(&self, cx: &mut Cx, words: &str) {
        let Some(mut editor) = self.borrow_mut() else {
            return;
        };
        if editor.edited.is_none() {
            return;
        }
        editor.typed = words.to_string();
        editor.view.zt_input(cx, ids!(input)).set_text(cx, words);
    }

    /// Finishes the open edit and keeps what it holds, as Enter does.
    pub fn commit(&self, cx: &mut Cx) {
        if let Some(mut editor) = self.borrow_mut() {
            editor.finish(cx, true);
        }
    }

    pub fn actions(&self, actions: &Actions) -> Vec<WordsAction> {
        actions
            .filter_widget_actions_cast::<WordsAction>(self.widget_uid())
            .collect()
    }
}
