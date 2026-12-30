//! The Pine editor of a chart, laid out as the old one: the script's tab with a mark for changes
//! not yet applied and find, the full-width `PineFindBar` directly beneath the tab bar (matching
//! the old app's `PineFindBar.tsx`), the code with line numbers and colours, what the last check
//! found (a click goes to the line), the caret's line and column, and Check and Apply. Scripts are
//! only ever read by our own interpreter (`foundation::domain::pine`), never run as code of the
//! page.
pub mod code_menu;
pub mod docs;
mod fold;

use crate::{
    adapters::files::{FileEvent, FileKind, Files},
    i18n::{Locale, Message},
};
use docs::PineDocsWidgetExt;
use makepad_code_editor::{
    code_view::{CodeView, CodeViewAction},
    decoration::{Decoration, DecorationType},
    history::NewGroup,
    selection::Affinity,
    session::SelectionMode,
    text::Position,
};
use makepad_widgets::{modal::ModalWidgetExt, text_input::TextInputAction, *};
use zt_pine::editor::names::FUNCTIONS;
use zt_pine::format as tidy_pine;
use zt_pine::suggestions;
use zt_pine::Note;
use zt_pine::Problem;
use zt_studies::Indicator;
use zt_ui::components::{
    GuideAction, GuideStep, GuideWords, Mood, Tone, ZtButtonWidgetExt, ZtGuideWidgetExt,
    ZtInputWidgetExt, ZtLabelWidgetExt, ZtMenuWidgetRefExt, ZtZoniWidgetExt,
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.PineEditorBase = #(PineEditor::register_widget(vm))
        mod.widgets.PineEditor = set_type_default() do mod.widgets.PineEditorBase{
            width: Fit height: Fit
            modal := ZtModal{
                bg_view.draw_bg.color: #00000040
                content := ZtDialog{
                    wide: 1040 tall: 700
                    flow: Down
                    ZtPanel{
                        width: Fill height: 42
                        flow: Right spacing: 8
                        padding: Inset{left: 14 right: 8}
                        align: Align{x: 0.0 y: 0.5}
                        edges: Inset{bottom: 1}
                        title := ZtLabel{ width: Fit size: 12 weight: Weight.Medium }
                        context := ZtLabel{ width: Fill tone: Tone.Muted }
                        // The help of the editor sits with the close, away from the editing tools.
                        guide_btn := ZtIconButton{ width: 28 height: 28 icon: IconName.Help icon_size: 14 icon_stroke: 1.7 radius: 4 tone: Tone.Muted margin: Inset{right: -6} }
                        docs_btn := ZtIconButton{ width: 28 height: 28 icon: IconName.BookOpen icon_size: 14 icon_stroke: 1.7 radius: 4 tone: Tone.Muted margin: Inset{right: -6} }
                        close := ZtIconButton{ width: 28 height: 28 icon: IconName.Close icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                    }
                    ZtPanel{
                        width: Fill height: 38
                        flow: Right spacing: 2
                        padding: Inset{right: 8}
                        align: Align{x: 0.0 y: 0.5}
                        edges: Inset{bottom: 1}
                        ZtPanel{
                            width: Fit height: Fill
                            flow: Right spacing: 6
                            padding: Inset{left: 14 right: 14}
                            align: Align{x: 0.0 y: 0.5}
                            edges: Inset{right: 1}
                            ZtIcon{ icon: IconName.Code tone: Tone.AccentText }
                            file := ZtLabel{ width: Fit weight: Weight.Medium }
                            ZtLabel{ width: Fit tone: Tone.Muted text: ".pine" }
                            modified := ZtLabel{ width: Fit tone: Tone.Muted text: "●" }
                        }
                        View{ width: Fill height: 1 }
                        format := ZtIconButton{ width: 28 height: 26 icon: IconName.AlignLeft icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                        wrap := ZtIconButton{ width: 28 height: 26 icon: IconName.Enter icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                        open := ZtIconButton{ width: 28 height: 26 icon: IconName.FolderOpen icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                        save := ZtIconButton{ width: 28 height: 26 icon: IconName.Save icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                        find := ZtIconButton{ width: 28 height: 26 icon: IconName.Search icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                    }
                    find_row := ZtPanel{
                        visible: false
                        width: Fill height: 38
                        flow: Right spacing: 4
                        padding: Inset{left: 12 right: 8}
                        align: Align{x: 0.0 y: 0.5}
                        edges: Inset{bottom: 1}
                        ZtIcon{ icon: IconName.Search width: 13 height: 13 tone: Tone.Muted }
                        find_input := ZtInput{ width: Fill height: 26 }
                        find_count := ZtLabel{ width: 48 align: Align{x: 0.5 y: 0.5} tone: Tone.Muted text: "" }
                        find_case := ZtButton{ width: 26 height: 26 radius: 4 padding_x: 0 variant: ButtonVariant.Ghost text: "Aa" }
                        find_prev := ZtIconButton{ width: 26 height: 26 icon: IconName.ArrowUp icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                        find_next := ZtIconButton{ width: 26 height: 26 icon: IconName.ArrowDown icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                        find_close := ZtIconButton{ width: 26 height: 26 icon: IconName.Close icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                    }
                    code_menu := ZtPopover{
                        trigger: Manual
                        offset: 2
                        content := ZtPanel{
                            width: 236
                            padding: 4
                            surface: Surface.Card
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 6
                            menu := ZtMenu{ row_height: 28 row_gap: 1 padding_x: 7 gap: 8 icon_size: 15 radius: 4 }
                        }
                    }
                    code := CodeView{
                        find_open +: { visible: false }
                        editor +: {
                            width: Fill height: Fill
                            // The old editor's gutter: numbers 10px from the edge, a gap to the code.
                            pad_left_top: vec2(12.0, 12.0)
                            gutter_pad: 3
                            read_only: false
                            show_gutter: true
                            word_wrap: false
                            empty_page_at_end: true
                            // The problem's line, underlined in the app's error red.
                            token_colors +: { error_decoration: #f23645 }
                            draw_selection +: {
                                color: #3390f766
                                color_focus: #3390f799
                            }
                            draw_cursor +: {
                                color: #3390f7
                                pixel: fn() {
                                    if self.pos.x > 0.6 {
                                        return vec4(0.0, 0.0, 0.0, 0.0)
                                    }
                                    let color = theme.color_u_hidden.mix(self.color.mix(theme.color_u_hidden, self.blink), self.focus)
                                    return vec4(color.rgb * color.a, color.a) * self.content_opacity
                                }
                            }
                        }
                    }
                    ZtPanel{
                        width: Fill height: Fit
                        flow: Down spacing: 2
                        padding: Inset{top: 8 bottom: 8 left: 14 right: 14}
                        edges: Inset{top: 1}
                        // Names that start with the word being typed; a click puts one in.
                        suggest := View{
                            visible: false
                            width: Fill height: Fit
                            flow: Right spacing: 4
                            align: Align{y: 0.5}
                            s0 := ZtButton{ height: 22 radius: 4 padding_x: 6 variant: ButtonVariant.Ghost }
                            s1 := ZtButton{ height: 22 radius: 4 padding_x: 6 variant: ButtonVariant.Ghost }
                            s2 := ZtButton{ height: 22 radius: 4 padding_x: 6 variant: ButtonVariant.Ghost }
                            s3 := ZtButton{ height: 22 radius: 4 padding_x: 6 variant: ButtonVariant.Ghost }
                            s4 := ZtButton{ height: 22 radius: 4 padding_x: 6 variant: ButtonVariant.Ghost }
                            takes := ZtLabel{ width: Fill tone: Tone.Muted }
                        }
                        status_row := View{
                            width: Fill height: Fit
                            flow: Right spacing: 8
                            align: Align{y: 0.5}
                            zoni := ZtZoni{ width: 30 height: 30 }
                            status := ZtLabel{ width: Fill wrap: true }
                        }
                        problem := ZtButton{ visible: false height: 22 radius: 4 padding_x: 6 justify: 0.0 tone: Tone.Error }
                    }
                    ZtPanel{
                        width: Fill height: 45
                        flow: Right spacing: 8
                        padding: Inset{bottom: 0.4 left: 14 right: 10}
                        align: Align{x: 0.0 y: 0.5}
                        edges: Inset{top: 1}
                        caret := ZtLabel{ width: Fit tone: Tone.Muted }
                        View{ width: Fill height: 1 }
                        facts := ZtLabel{ width: Fit tone: Tone.Muted }
                        check := ZtButton{ height: 30 radius: 5 padding_x: 12 icon: IconName.Code icon_size: 13 variant: ButtonVariant.Ghost }
                        apply := ZtButton{ height: 30 radius: 5 padding_x: 12 icon: IconName.Play icon_size: 12 variant: ButtonVariant.Primary }
                    }
                    journal := ZtGuide{}
                }
            }
            docs := PineDocs{}
        }
    }
}
use dsl::script_mod as editor_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    docs::script_mod(vm);
    editor_script_mod(vm);
}

/// The controls Zoni's tour points at, step by step.
const TOUR: [&[LiveId]; 9] = [
    ids!(zoni),
    ids!(code),
    ids!(format),
    ids!(wrap),
    ids!(open),
    ids!(docs_btn),
    ids!(status_row),
    ids!(apply),
    ids!(guide_btn),
];
const TOUR_MOODS: [Mood; 9] = [
    Mood::Wave,
    Mood::Point,
    Mood::Excited,
    Mood::Point,
    Mood::Point,
    Mood::Curious,
    Mood::Thinking,
    Mood::Proud,
    Mood::Wink,
];

#[derive(Clone, Debug, Default)]
pub enum PineAction {
    /// A new script on the chart.
    Add(String),
    /// The script with this id gets this source.
    Save(String, String),
    #[default]
    None,
}

/// What the last check of a source found.
enum Checked {
    /// The script's title, what was repaired in its text and what it warned about.
    Good(String, Vec<Note>, Vec<Problem>),
    Bad(Problem),
}

#[derive(Script, ScriptHook, Widget)]
pub struct PineEditor {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    /// The clipboard read a Paste from the code menu waits for.
    #[rust]
    clip_request: u64,
    #[rust]
    locale: Locale,
    /// The source as it was opened or last applied.
    #[rust]
    baseline: String,
    /// The saved script this source came from.
    #[rust]
    target: Option<(String, String)>,
    /// The source that was checked and what was found.
    #[rust]
    checked: Option<(String, Checked)>,
    /// The foldable blocks of the source, and its line count when they were found.
    #[rust]
    folds: (Vec<fold::Block>, usize),
    /// Re-focus the code editor after the modal's first draw (which otherwise grabs focus to
    /// `content_area`).
    #[rust]
    focus_pending: bool,
    /// Tracks the last applied theme so `CodeEditor` updates syntax contrast on theme toggle.
    #[rust]
    light_theme: Option<bool>,
    /// Full-width find bar state (matching old app `PineFindBar.tsx`).
    #[rust]
    find_open: bool,
    #[rust]
    find_query: String,
    #[rust]
    find_case: bool,
    #[rust]
    find_matches: Vec<(Position, Position)>,
    #[rust]
    find_index: usize,
    /// The word before the caret and the names shown for it.
    #[rust]
    suggested: Option<(Position, String, Vec<&'static str>)>,
    #[rust]
    files: Files,
    /// Zoni's face, and when it changed (Zoni moves for a moment after).
    #[rust]
    mood: Mood,
    #[rust]
    mood_since: Option<f64>,
    #[rust]
    frame: NextFrame,
}

impl PineEditor {
    fn code(&self, cx: &Cx) -> String {
        self.view
            .widget(cx, ids!(code))
            .text()
            .replace("\r\n", "\n")
            .replace('\r', "\n")
    }

    /// Finds the foldable blocks again and shows their chevrons. When lines
    /// were added or removed the folds no longer sit on their blocks, so
    /// everything opens.
    fn refresh_folds(&mut self, cx: &mut Cx) {
        let source = self.code(cx);
        let lines = source.split('\n').count();
        let blocks = fold::blocks(&source);
        let moved = lines != self.folds.1;
        let heads = blocks.iter().map(|block| block.head).collect();
        self.folds = (blocks, lines);
        self.with_code(cx, |cx, code| {
            if moved {
                if let Some(session) = code.session.as_ref() {
                    session.unfold();
                }
            }
            code.editor.set_fold_marks(cx, heads);
            code.editor.redraw(cx);
        });
    }

    /// Folds (`Some(true)`), unfolds (`Some(false)`) or flips (`None`) the
    /// block opened on `head`.
    fn toggle_fold(&mut self, cx: &mut Cx, head: usize, fold: Option<bool>) {
        let Some(block) = self
            .folds
            .0
            .iter()
            .find(|block| block.head == head)
            .copied()
        else {
            return;
        };
        self.with_code(cx, |cx, code| {
            let Some(session) = code.session.as_ref() else {
                return;
            };
            let body = block.body();
            if fold.unwrap_or(!session.is_folded(block.head + 1)) {
                session.fold_lines(&body, 0);
            } else {
                session.unfold_lines(&body);
            }
            code.editor.redraw(cx);
        });
    }

    /// Folds or opens every top-level block.
    fn fold_all(&mut self, cx: &mut Cx, fold: bool) {
        let blocks = self.folds.0.clone();
        self.with_code(cx, |cx, code| {
            let Some(session) = code.session.as_ref() else {
                return;
            };
            if !fold {
                session.unfold();
            } else {
                let mut covered = 0;
                for block in &blocks {
                    if block.head >= covered {
                        session.fold_lines(&block.body(), 0);
                        covered = block.last + 1;
                    }
                }
            }
            code.editor.redraw(cx);
        });
    }

    /// The 0-based line of the caret.
    fn caret_line(&self, cx: &mut Cx) -> usize {
        let mut line = 0;
        self.with_code(cx, |_, code| {
            if let Some(session) = code.session.as_ref() {
                if let Some(last) = session.selections().last() {
                    line = last.cursor.position.line_index;
                }
            }
        });
        line
    }

    /// Opens the code menu at `at`, the way a right click on the code does.
    fn open_code_menu(&mut self, cx: &mut Cx, at: DVec2) {
        let mut selected = false;
        self.with_code(cx, |_, code| selected = code.has_selection());
        let popup = self.view.popover(cx, ids!(code_menu));
        popup
            .content()
            .zt_menu(cx, ids!(menu))
            .set_entries(cx, code_menu::entries(self.locale, selected));
        popup.open_at(
            cx,
            Rect {
                pos: at,
                size: dvec2(1.0, 1.0),
            },
        );
    }

    /// Does what a row of the code menu says. Zoni's paste brings its own text; a person's
    /// reads the clipboard.
    fn pick_code_menu(&mut self, cx: &mut Cx, id: LiveId, pasted: Option<&str>) {
        self.view.popover(cx, ids!(code_menu)).close(cx);
        match id {
            code_menu::UNDO => self.with_code(cx, |cx, code| code.undo(cx)),
            code_menu::REDO => self.with_code(cx, |cx, code| code.redo(cx)),
            code_menu::CUT => {
                let mut text = String::new();
                self.with_code(cx, |cx, code| text = code.cut_selection(cx));
                if !text.is_empty() {
                    cx.copy_to_clipboard(&text);
                }
            }
            code_menu::COPY => {
                let mut text = String::new();
                self.with_code(cx, |_, code| text = code.copy_selection());
                if !text.is_empty() {
                    cx.copy_to_clipboard(&text);
                }
            }
            code_menu::PASTE => match pasted {
                Some(text) => self.with_code(cx, |cx, code| code.paste_text(cx, text)),
                None => self.clip_request = cx.read_clipboard(),
            },
            code_menu::SELECT_ALL => self.with_code(cx, |cx, code| code.select_all(cx)),
            code_menu::FORMAT => self.format(cx),
            _ => {}
        }
        self.show_caret(cx);
    }

    fn with_code(&self, cx: &mut Cx, run: impl FnOnce(&mut Cx, &mut CodeView)) {
        let widget = self.view.widget(cx, ids!(code));
        if let Some(mut code) = widget.borrow_mut::<CodeView>() {
            run(cx, &mut code);
        };
    }

    fn check(&mut self, cx: &mut Cx) {
        let source = self.code(cx);
        let found = match Indicator::probe(&source) {
            Ok(output) => Checked::Good(output.declaration.title, output.notes, output.warnings),
            Err(problem) => Checked::Bad(problem),
        };
        let line = match &found {
            Checked::Bad(problem) => problem.line,
            Checked::Good(..) => 0,
        };
        self.checked = Some((source, found));
        self.underline(cx, line);
        self.show(cx);
    }

    /// Underlines the line with the problem in red; 0 clears the mark.
    fn underline(&mut self, cx: &mut Cx, line: usize) {
        let source = self.code(cx);
        self.with_code(cx, |cx, code| {
            code.lazy_init_session();
            let Some(session) = code.session.as_ref() else {
                return;
            };
            let mut document = session.document().clone();
            document.clear_decorations();
            if let Some(text) = line
                .checked_sub(1)
                .and_then(|at| source.split('\n').nth(at))
            {
                let start = text.len() - text.trim_start().len();
                let end = text
                    .trim_end()
                    .len()
                    .max(start + 1)
                    .min(text.len().max(start));
                if end > start {
                    let at = |byte_index| Position {
                        line_index: line - 1,
                        byte_index,
                    };
                    document.add_decoration(Decoration::new(
                        0,
                        at(start),
                        at(end),
                        DecorationType::Error,
                    ));
                }
            }
            code.redraw(cx);
        });
    }

    /// Valid when the source now is the one that was checked and passed.
    fn valid(&self, source: &str) -> bool {
        matches!(&self.checked, Some((checked, Checked::Good(..))) if checked == source)
    }

    fn show(&mut self, cx: &mut Cx) {
        let source = self.code(cx);
        let mood = match &self.checked {
            Some((at, Checked::Good(..))) if *at == source => Mood::Proud,
            Some((at, Checked::Bad(_))) if *at == source => Mood::Thinking,
            _ => Mood::Curious,
        };
        self.set_mood(cx, mood);
        let locale = self.locale;
        let text = |message| locale.text(message);
        let current = self
            .checked
            .as_ref()
            .filter(|(checked, _)| *checked == source);
        let status = self.view.zt_label(cx, ids!(status));
        let problem = self.view.zt_button(cx, ids!(problem));
        let mut title = self.target.as_ref().map(|(_, name)| name.clone());
        match current.map(|(_, found)| found) {
            Some(Checked::Good(name, notes, warnings)) => {
                title = Some(name.clone());
                status.set_tone(
                    cx,
                    if warnings.is_empty() {
                        Tone::Positive
                    } else {
                        Tone::Warning
                    },
                );
                let mut said = text(Message::PineCompiled).to_string();
                if !notes.is_empty() {
                    let notes: Vec<String> = notes.iter().map(|n| note_text(locale, n)).collect();
                    said = format!(
                        "{said} · {}: {}",
                        text(Message::PineRepaired),
                        notes.join("; ")
                    );
                }
                if let Some(first) = warnings.first() {
                    let more = match warnings.len() {
                        1 => String::new(),
                        n => format!(" (+{})", n - 1),
                    };
                    said = format!(
                        "{said} · {} {} {}: {}{more}",
                        text(Message::PineWarning),
                        text(Message::PineLine).to_lowercase(),
                        first.line,
                        warning_text(locale, &first.message)
                    );
                }
                status.set_text(cx, &said);
                problem.set_visible(cx, false);
            }
            Some(Checked::Bad(found)) => {
                status.set_tone(cx, Tone::Error);
                status.set_text(cx, text(Message::PineCheck));
                let at = match found.line {
                    0 => String::new(),
                    n => format!("{} {n}: ", text(Message::PineLine)),
                };
                problem.set_text(cx, &format!("{at}{}", found.message));
                problem.set_visible(cx, true);
            }
            None => {
                status.set_tone(cx, Tone::Muted);
                status.set_text(cx, text(Message::PineNotChecked));
                problem.set_visible(cx, false);
            }
        }
        let title = title.unwrap_or_else(|| text(Message::PineUntitled).to_string());
        self.view.widget(cx, ids!(file)).set_text(cx, &title);
        let changed = source != self.baseline;
        self.view
            .widget(cx, ids!(modified))
            .set_visible(cx, changed);
        if self.find_open {
            self.recompute_find(cx, false);
        }
        self.show_caret(cx);
        self.view.redraw(cx);
    }

    fn show_caret(&mut self, cx: &mut Cx) {
        let mut at = (1, 1);
        self.with_code(cx, |_, code| {
            if let Some(session) = &code.session {
                if let Some(last) = session.selections().last() {
                    let position = last.cursor.position;
                    at = (position.line_index + 1, position.byte_index + 1);
                }
            }
        });
        let locale = self.locale;
        let caret = format!(
            "{} {}, {} {}",
            locale.text(Message::PineLine),
            at.0,
            locale.text(Message::PineColumn),
            at.1
        );
        self.view.widget(cx, ids!(caret)).set_text(cx, &caret);
    }

    fn open_find_bar(&mut self, cx: &mut Cx) {
        self.find_open = true;
        self.with_code(cx, |cx, code| code.close_find(cx));
        self.view.widget(cx, ids!(find_row)).set_visible(cx, true);
        let input = self.view.zt_input(cx, ids!(find_input));
        input.set_text(cx, &self.find_query);
        input.focus(cx);
        self.recompute_find(cx, false);
        self.view.redraw(cx);
    }

    fn close_find_bar(&mut self, cx: &mut Cx) {
        if !self.find_open {
            return;
        }
        self.find_open = false;
        self.view.widget(cx, ids!(find_row)).set_visible(cx, false);
        self.with_code(cx, |cx, code| code.editor.set_key_focus(cx));
        self.view.redraw(cx);
    }

    fn recompute_find(&mut self, cx: &mut Cx, jump: bool) {
        let source = self.code(cx);
        self.find_matches = find_in_source(&source, &self.find_query, self.find_case);
        let total = self.find_matches.len();
        if total == 0 || self.find_index >= total {
            self.find_index = 0;
        }
        let label = if self.find_query.is_empty() {
            String::new()
        } else if total == 0 {
            "0 / 0".to_string()
        } else {
            format!("{} / {total}", self.find_index + 1)
        };
        self.view.widget(cx, ids!(find_count)).set_text(cx, &label);
        self.view
            .zt_button(cx, ids!(find_case))
            .set_active(cx, self.find_case);
        if jump && total > 0 {
            self.jump_to_match(cx);
        }
    }

    fn move_find(&mut self, cx: &mut Cx, delta: isize) {
        let total = self.find_matches.len();
        if total == 0 {
            return;
        }
        let next = (self.find_index as isize + delta).rem_euclid(total as isize) as usize;
        self.find_index = next;
        let label = format!("{} / {total}", self.find_index + 1);
        self.view.widget(cx, ids!(find_count)).set_text(cx, &label);
        self.jump_to_match(cx);
    }

    fn jump_to_match(&mut self, cx: &mut Cx) {
        let Some(&(start, end)) = self.find_matches.get(self.find_index) else {
            return;
        };
        self.with_code(cx, |cx, code| {
            if let Some(session) = code.session.as_mut() {
                code.editor
                    .set_selection_and_scroll(cx, start, end, session);
            }
        });
        self.show_caret(cx);
    }

    fn close(&mut self, cx: &mut Cx) {
        self.find_open = false;
        self.view.widget(cx, ids!(find_row)).set_visible(cx, false);
        cx.set_key_focus(Area::Empty);
        self.view.modal(cx, ids!(modal)).close(cx);
    }

    fn apply(&mut self, cx: &mut Cx) {
        let source = self.code(cx);
        if !self.valid(&source) {
            return self.check(cx);
        }
        let action = match &self.target {
            Some((id, _)) => PineAction::Save(id.clone(), source.clone()),
            None => PineAction::Add(source.clone()),
        };
        self.baseline = source;
        cx.widget_action(self.widget_uid(), action);
        self.close(cx);
    }

    /// The word before the caret, outside strings and comments, and where it starts.
    fn word_at_caret(&self, cx: &mut Cx) -> Option<(Position, String)> {
        let source = self.code(cx);
        let mut caret = None;
        self.with_code(cx, |_, code| {
            caret = code
                .session
                .as_ref()
                .and_then(|s| s.selections().last().map(|one| one.cursor.position));
        });
        let caret = caret?;
        let line = source.split('\n').nth(caret.line_index)?;
        let before = line.get(..caret.byte_index)?;
        let quotes = before.chars().filter(|c| *c == '"' || *c == '\'').count();
        if before.contains("//") || quotes % 2 == 1 {
            return None;
        }
        let word: String = before
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let after = line[caret.byte_index..].chars().next();
        if word.is_empty() || after.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
        let start = Position {
            line_index: caret.line_index,
            byte_index: caret.byte_index - word.len(),
        };
        Some((start, word))
    }

    /// Shows the names that fit the word being typed.
    fn suggest(&mut self, cx: &mut Cx) {
        let found = self
            .word_at_caret(cx)
            .map(|(start, word)| (start, suggestions(&word, 5), word))
            .filter(|(_, names, _)| !names.is_empty());
        let slots = [ids!(s0), ids!(s1), ids!(s2), ids!(s3), ids!(s4)];
        let shown = found.is_some();
        self.view.widget(cx, ids!(suggest)).set_visible(cx, shown);
        if let Some((start, names, word)) = found {
            for (at, slot) in slots.into_iter().enumerate() {
                let button = self.view.zt_button(cx, slot);
                button.set_visible(cx, at < names.len());
                if let Some((name, _)) = names.get(at) {
                    button.set_text(cx, name);
                }
            }
            let takes = match names[0] {
                (name, "") => name.to_string(),
                (name, takes) => format!("{name}({takes})"),
            };
            self.view.zt_label(cx, ids!(takes)).set_text(cx, &takes);
            self.suggested = Some((start, word, names.iter().map(|(name, _)| *name).collect()));
        } else {
            self.suggested = None;
        }
        self.view.redraw(cx);
    }

    /// Puts the chosen name in place of the word, with `(` after a function.
    fn take_suggestion(&mut self, cx: &mut Cx, at: usize) {
        let Some((start, word, names)) = self.suggested.take() else {
            return;
        };
        let Some(name) = names.get(at).copied() else {
            return;
        };
        let function = FUNCTIONS.iter().any(|(known, _)| *known == name);
        let text = if function {
            format!("{name}(")
        } else {
            name.to_string()
        };
        let end = Position {
            line_index: start.line_index,
            byte_index: start.byte_index + word.len(),
        };
        self.with_code(cx, |cx, code| {
            let Some(session) = code.session.as_ref() else {
                return;
            };
            session.set_selection(
                start,
                Affinity::Before,
                SelectionMode::Simple,
                NewGroup::Yes,
            );
            session.move_to(end, Affinity::Before, NewGroup::Yes);
            session.paste(text.as_str().into());
            code.redraw(cx);
        });
        self.view.widget(cx, ids!(suggest)).set_visible(cx, false);
        self.focus_pending = true;
        self.show(cx);
    }

    fn set_mood(&mut self, cx: &mut Cx, mood: Mood) {
        if self.mood != mood || self.mood_since.is_none() {
            self.mood = mood;
            self.mood_since = None;
            self.frame = cx.new_next_frame();
        }
    }

    /// Replaces the whole code, as one step that undo takes back.
    fn replace_code(&mut self, cx: &mut Cx, text: &str) {
        let source = self.code(cx);
        let lines: Vec<&str> = source.split('\n').collect();
        let end = Position {
            line_index: lines.len().saturating_sub(1),
            byte_index: lines.last().map_or(0, |line| line.len()),
        };
        self.with_code(cx, |cx, code| {
            code.lazy_init_session();
            let Some(session) = code.session.as_ref() else {
                return;
            };
            session.set_selection(
                Position::default(),
                Affinity::Before,
                SelectionMode::Simple,
                NewGroup::Yes,
            );
            session.move_to(end, Affinity::After, NewGroup::Yes);
            session.paste(text.into());
            code.redraw(cx);
        });
        self.folds.1 = usize::MAX;
        self.refresh_folds(cx);
    }

    /// Lays the script out, then checks it and, when it passes, applies it.
    fn format(&mut self, cx: &mut Cx) {
        let source = self.code(cx);
        let tidy = tidy_pine(&source);
        if tidy != source {
            self.replace_code(cx, &tidy);
        }
        self.set_mood(cx, Mood::Excited);
        self.check(cx);
        if self.valid(&self.code(cx)) {
            self.apply(cx);
        }
    }

    fn toggle_wrap(&mut self, cx: &mut Cx) {
        let mut on = false;
        self.with_code(cx, |cx, code| {
            on = !code.editor.word_wrap();
            code.editor.set_word_wrap(cx, on);
        });
        self.view.zt_button(cx, ids!(wrap)).set_active(cx, on);
    }

    fn save_file(&mut self, cx: &mut Cx) {
        let name: String = self
            .target
            .as_ref()
            .map(|(_, name)| name.clone())
            .unwrap_or_else(|| "script".into())
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let source = self.code(cx);
        self.files
            .save(cx, format!("{name}.pine"), source.into_bytes());
    }

    fn open_tour(&mut self, cx: &mut Cx) {
        let texts = docs::texts(self.locale);
        let steps = texts
            .tour
            .iter()
            .zip(TOUR_MOODS)
            .map(|((title, text), mood)| GuideStep {
                title: title.to_string(),
                text: text.to_string(),
                mood,
                action: false,
            })
            .collect();
        let say = |message| self.locale.text(message).to_string();
        let words = GuideWords {
            count: say(Message::GuideCount),
            skip: say(Message::GuideSkip),
            back: say(Message::GuideBack),
            next: say(Message::GuideNext),
            done: say(Message::GuideDone),
            act: say(Message::GuideAct),
        };
        self.view.zt_guide(cx, ids!(journal)).open(cx, steps, words);
    }

    fn go_to_problem(&mut self, cx: &mut Cx) {
        let line = match &self.checked {
            Some((_, Checked::Bad(found))) if found.line > 0 => found.line,
            _ => return,
        };
        self.with_code(cx, |cx, code| code.goto_line(cx, line, None));
    }
}

fn find_in_source(source: &str, query: &str, case_sensitive: bool) -> Vec<(Position, Position)> {
    if query.is_empty() {
        return Vec::new();
    }
    let needle = if case_sensitive {
        query.to_string()
    } else {
        query.to_lowercase()
    };
    let mut matches = Vec::new();
    for (line_index, line) in source.split('\n').enumerate() {
        let hay = if case_sensitive {
            line.to_string()
        } else {
            line.to_lowercase()
        };
        let mut from = 0usize;
        while let Some(pos) = hay[from..].find(&needle) {
            let start = from + pos;
            let end = start + needle.len();
            if line.is_char_boundary(start) && line.is_char_boundary(end) {
                matches.push((
                    Position {
                        line_index,
                        byte_index: start,
                    },
                    Position {
                        line_index,
                        byte_index: end,
                    },
                ));
            }
            from = end.max(start + 1);
            if from >= hay.len() {
                break;
            }
        }
    }
    matches
}

impl Widget for PineEditor {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        // A right click on the code opens its menu.
        if let Event::MouseDown(down) = event {
            let code = self.view.widget(cx, ids!(code)).area().rect(cx);
            if down.button.is_secondary()
                && code.contains(down.abs)
                && self.view.modal(cx, ids!(modal)).is_open()
            {
                self.open_code_menu(cx, down.abs);
            }
        }
        if let Event::Clipboard(reply) = event {
            if reply.request != 0 && reply.request == self.clip_request {
                self.clip_request = 0;
                if let Some(text) = reply.content.text.clone() {
                    self.with_code(cx, |cx, code| code.paste_text(cx, &text));
                }
            }
        }
        if let Event::KeyDown(key) = event {
            let primary = key.modifiers.control || key.modifiers.logo;
            if primary
                && !key.modifiers.shift
                && !key.modifiers.alt
                && key.key_code == KeyCode::KeyF
                && self.view.modal(cx, ids!(modal)).is_open()
            {
                self.open_find_bar(cx);
                return;
            }
            let open = self.view.modal(cx, ids!(modal)).is_open();
            if open && key.modifiers.shift && key.modifiers.alt && key.key_code == KeyCode::KeyF {
                self.format(cx);
                return;
            }
            if self.find_open && key.key_code == KeyCode::Escape {
                self.close_find_bar(cx);
                return;
            }
        }
        self.view.handle_event(cx, event, scope);
        // Never allow CodeView's built-in floating find overlay to appear alongside our bar.
        let mut had_builtin_find = false;
        self.with_code(cx, |cx, code| {
            if code.find_is_open() {
                code.close_find(cx);
                had_builtin_find = true;
            }
        });
        if had_builtin_find {
            self.open_find_bar(cx);
        }
        if matches!(event, Event::KeyDown(_) | Event::MouseUp(_)) {
            self.show_caret(cx);
        }
        if let Some(frame) = self.frame.is_event(event) {
            let since = *self.mood_since.get_or_insert(frame.time);
            let time = frame.time - since;
            self.view.zt_zoni(cx, ids!(zoni)).show(self.mood, time);
            self.view.widget(cx, ids!(zoni)).redraw(cx);
            if time < 2.4 {
                self.frame = cx.new_next_frame();
            }
        }
        let Event::Actions(actions) = event else {
            return;
        };
        for found in self.files.poll(actions) {
            if let FileEvent::Picked(bytes) = found {
                let text = String::from_utf8_lossy(&bytes).to_string();
                self.replace_code(cx, &text);
                self.check(cx);
            }
        }
        if self.view.zt_button(cx, ids!(format)).clicked(actions) {
            self.format(cx);
        }
        let menu = self
            .view
            .popover(cx, ids!(code_menu))
            .content()
            .zt_menu(cx, ids!(menu));
        if let Some(id) = menu.selected(actions) {
            self.pick_code_menu(cx, id, None);
        }
        if self.view.zt_button(cx, ids!(wrap)).clicked(actions) {
            self.toggle_wrap(cx);
        }
        if self.view.zt_button(cx, ids!(open)).clicked(actions) {
            self.files.pick(cx);
        }
        if self.view.zt_button(cx, ids!(save)).clicked(actions) {
            self.save_file(cx);
        }
        if self.view.zt_button(cx, ids!(docs_btn)).clicked(actions) {
            self.view.pine_docs(cx, ids!(docs)).open(cx, self.locale);
        }
        if self.view.zt_button(cx, ids!(guide_btn)).clicked(actions) {
            self.open_tour(cx);
        }
        for action in self.view.zt_guide(cx, ids!(journal)).actions(actions) {
            if let GuideAction::Look(step) = action {
                let place = TOUR.get(step).and_then(|target| {
                    let area = self.view.widget(cx, target).area();
                    let rect = area.rect(cx);
                    (area.is_valid(cx) && rect.size.y > 0.0).then_some(rect)
                });
                self.view.zt_guide(cx, ids!(journal)).point(cx, place);
            }
        }
        let find_uid = self.view.zt_input(cx, ids!(find_input)).widget_uid();
        for action in actions.filter_widget_actions_cast::<TextInputAction>(find_uid) {
            match action {
                TextInputAction::Changed(value) => {
                    self.find_query = value;
                    self.find_index = 0;
                    self.recompute_find(cx, true);
                }
                TextInputAction::Returned(_, modifiers) => {
                    self.move_find(cx, if modifiers.shift { -1 } else { 1 });
                }
                TextInputAction::Escaped => self.close_find_bar(cx),
                _ => {}
            }
        }
        if self.view.zt_button(cx, ids!(find_case)).clicked(actions) {
            self.find_case = !self.find_case;
            self.recompute_find(cx, true);
        }
        if self.view.zt_button(cx, ids!(find_prev)).clicked(actions) {
            self.move_find(cx, -1);
        }
        if self.view.zt_button(cx, ids!(find_next)).clicked(actions) {
            self.move_find(cx, 1);
        }
        if self.view.zt_button(cx, ids!(find_close)).clicked(actions) {
            self.close_find_bar(cx);
        }
        let code = self.view.widget(cx, ids!(code)).widget_uid();
        for action in actions.filter_widget_actions_cast::<CodeViewAction>(code) {
            match action {
                CodeViewAction::Changed => {
                    // A mark on a line that was edited no longer says anything.
                    let stale = matches!(&self.checked, Some((at, Checked::Bad(_))) if *at != self.code(cx));
                    if stale {
                        self.checked = None;
                        self.underline(cx, 0);
                    }
                    self.show(cx);
                    self.suggest(cx);
                    self.refresh_folds(cx);
                }
                CodeViewAction::FoldToggle(line) => self.toggle_fold(cx, line, None),
                CodeViewAction::UnhandledKey(key)
                    if matches!(key.key_code, KeyCode::LBracket | KeyCode::RBracket)
                        && key.modifiers.is_primary()
                        && key.modifiers.shift =>
                {
                    let fold = key.key_code == KeyCode::LBracket;
                    if key.modifiers.alt {
                        self.fold_all(cx, fold);
                    } else {
                        let line = self.caret_line(cx);
                        if let Some(block) = fold::around(&self.folds.0, line) {
                            self.toggle_fold(cx, block.head, Some(fold));
                        }
                    }
                }
                CodeViewAction::UnhandledKey(key)
                    if key.key_code == KeyCode::ReturnKey
                        && (key.modifiers.control || key.modifiers.logo) =>
                {
                    self.apply(cx);
                }
                _ => {}
            }
        }
        if self.view.zt_button(cx, ids!(close)).clicked(actions) {
            self.close(cx);
        }
        if self.view.zt_button(cx, ids!(find)).clicked(actions) {
            if self.find_open {
                self.close_find_bar(cx);
            } else {
                self.open_find_bar(cx);
            }
        }
        if self.view.zt_button(cx, ids!(check)).clicked(actions) {
            self.check(cx);
        }
        if self.view.zt_button(cx, ids!(apply)).clicked(actions) {
            self.apply(cx);
        }
        if self.view.zt_button(cx, ids!(problem)).clicked(actions) {
            self.go_to_problem(cx);
        }
        let slots = [ids!(s0), ids!(s1), ids!(s2), ids!(s3), ids!(s4)];
        for (at, slot) in slots.into_iter().enumerate() {
            if self.view.zt_button(cx, slot).clicked(actions) {
                self.take_suggestion(cx, at);
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let is_light = zt_ui::tokens::Theme::current(cx) == zt_ui::tokens::Theme::Light;
        if self.light_theme != Some(is_light) {
            self.light_theme = Some(is_light);
            self.with_code(cx, |cx, code| code.editor.set_light_theme(cx, is_light));
        }
        let narrow = cx.turtle().rect().size.x < 540.0;
        self.view.widget(cx, ids!(facts)).set_visible(cx, !narrow);
        self.view.widget(cx, ids!(caret)).set_visible(cx, !narrow);
        let step = self.view.draw_walk(cx, scope, walk);
        if self.focus_pending {
            self.focus_pending = false;
            self.with_code(cx, |cx, code| code.editor.set_key_focus(cx));
        }
        step
    }
}

impl PineEditorRef {
    /// Presses Apply, as a person would: a script that compiles goes on the chart.
    pub fn apply(&self, cx: &mut Cx) {
        if let Some(mut editor) = self.borrow_mut() {
            editor.apply(cx);
        }
    }

    pub fn close(&self, cx: &mut Cx) {
        if let Some(editor) = self.borrow() {
            editor.view.modal(cx, ids!(modal)).close(cx);
        }
    }

    pub fn open_tour(&self, cx: &mut Cx) {
        if let Some(mut editor) = self.borrow_mut() {
            editor.open_tour(cx);
        }
    }

    /// Presses Check, as a person would.
    pub fn check(&self, cx: &mut Cx) {
        if let Some(mut editor) = self.borrow_mut() {
            editor.check(cx);
        }
    }

    /// Opens the code menu at `at`, as a right click there would.
    pub fn open_code_menu(&self, cx: &mut Cx, at: DVec2) {
        if let Some(mut editor) = self.borrow_mut() {
            editor.open_code_menu(cx, at);
        }
    }

    /// Presses a row of the code menu; a paste puts `pasted` in, not the clipboard.
    pub fn pick_code_menu(&self, cx: &mut Cx, id: LiveId, pasted: Option<&str>) {
        if let Some(mut editor) = self.borrow_mut() {
            editor.pick_code_menu(cx, id, pasted);
        }
    }

    /// The script in the editor, while it is open.
    pub fn open_source(&self, cx: &mut Cx) -> Option<String> {
        let editor = self.borrow()?;
        if !editor.view.modal(cx, ids!(modal)).is_open() {
            return None;
        }
        Some(editor.view.widget(cx, ids!(code)).text())
    }

    pub fn actions(&self, actions: &Actions) -> Vec<PineAction> {
        actions
            .filter_widget_actions_cast::<PineAction>(self.widget_uid())
            .filter(|one| !matches!(one, PineAction::None))
            .collect()
    }

    /// Opens with a saved script, by its id and name, or with a new one; `context` names the
    /// chart it applies to.
    pub fn open(
        &self,
        cx: &mut Cx,
        source: &str,
        target: Option<(String, String)>,
        context: &str,
        locale: Locale,
    ) {
        let Some(mut editor) = self.borrow_mut() else {
            return;
        };
        editor.locale = locale;
        editor.baseline = source.to_string();
        editor.target = target;
        editor.checked = None;
        editor.find_open = false;
        editor
            .view
            .widget(cx, ids!(find_row))
            .set_visible(cx, false);
        let text = |message| locale.text(message);
        editor
            .view
            .widget(cx, ids!(title))
            .set_text(cx, text(Message::PineEditor));
        editor.view.widget(cx, ids!(context)).set_text(cx, context);
        editor.view.widget(cx, ids!(code)).set_text(cx, source);
        editor.folds.1 = usize::MAX;
        editor.refresh_folds(cx);
        editor
            .view
            .zt_input(cx, ids!(find_input))
            .set_placeholder(cx, text(Message::PineFind));
        let facts = format!("{}: 4   UTF-8   Pine Script", text(Message::PineSpaces));
        editor.view.widget(cx, ids!(facts)).set_text(cx, &facts);
        editor
            .view
            .zt_button(cx, ids!(check))
            .set_text(cx, text(Message::PineCheck));
        editor
            .view
            .zt_button(cx, ids!(apply))
            .set_text(cx, text(Message::PineApply));
        let tips = [
            (ids!(close), Message::CloseDialog),
            (ids!(find), Message::PineFind),
        ];
        for (id, message) in tips {
            editor.view.zt_button(cx, id).set_tooltip(cx, text(message));
        }
        let words = docs::texts(locale);
        let more = [
            (ids!(format), words.format),
            (ids!(wrap), words.wrap),
            (ids!(open), words.open),
            (ids!(save), words.save),
            (ids!(docs_btn), words.docs),
            (ids!(guide_btn), words.guide),
        ];
        for (id, tip) in more {
            editor.view.zt_button(cx, id).set_tooltip(cx, tip);
        }
        editor.files = Files::of(FileKind::Pine);
        editor.mood_since = None;
        // An opened script is checked at once, so it can be applied as it is.
        editor.check(cx);
        editor.view.modal(cx, ids!(modal)).open(cx);
        editor.focus_pending = true;
        editor.with_code(cx, |cx, code| code.editor.set_key_focus(cx));
    }

    /// Suppresses auto-focusing the code editor (used when Zoni opens Pine Editor so mobile/tablet
    /// virtual keyboards do not pop up during automated actions).
    pub fn suppress_keyboard(&self, cx: &mut Cx) {
        if let Some(mut editor) = self.borrow_mut() {
            editor.focus_pending = false;
            cx.set_key_focus(Area::Empty);
            cx.hide_text_ime();
        }
    }
}

/// A repair note in the editor's language.
/// An engine warning in the reader's language ("matrix.foo is not supported: it returns na (no value)").
pub fn warning_text(locale: Locale, message: &str) -> String {
    let said = |name: &str, kind| format!("{name} {}", locale.text(kind));
    if let Some(name) = message.strip_suffix(" is not supported: it returns na (no value)") {
        said(name, Message::PineWarnUnsupported)
    } else if let Some(name) = message.strip_suffix(" has no data here: it returns na (no value)") {
        said(name, Message::PineWarnNoData)
    } else {
        message.to_string()
    }
}

fn note_text(locale: Locale, note: &Note) -> String {
    let text = |message| locale.text(message).to_string();
    match note {
        Note::EscapedNewlines => text(Message::PineNoteEscaped),
        Note::Fences => text(Message::PineNoteFences),
        Note::SmartQuotes => text(Message::PineNoteQuotes),
        Note::UnicodeSpaces => text(Message::PineNoteSpaces),
        Note::Upgraded(version) => {
            text(Message::PineNoteUpgraded).replace("{}", &version.to_string())
        }
        Note::Renamed(names) => text(Message::PineNoteRenamed).replace("{}", &names.join(", ")),
        Note::RemovedArguments => text(Message::PineNoteArguments),
        Note::COperators => text(Message::PineNoteOperators),
        Note::BlockComments => text(Message::PineNoteComments),
        Note::Semicolons => text(Message::PineNoteSemicolons),
        Note::ForeignWords => text(Message::PineNoteWords),
        Note::Reindented => text(Message::PineNoteIndent),
    }
}
