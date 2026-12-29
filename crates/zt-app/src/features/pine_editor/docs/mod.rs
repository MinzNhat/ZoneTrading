//! The Pine editor's Docs: what the engine runs, by subject in tabs, searchable, in the app's
//! language, with Zoni at the top; Export writes every tab (not only the open one) into one
//! PDF in the same language, for people and for other AI tools.
mod en;
mod vi;

use crate::{
    adapters::files::{FileEvent, FileKind, Files},
    i18n::Locale,
};
use makepad_widgets::{modal::ModalWidgetExt, text_input::TextInputAction, *};
use zt_application::pdf::Document;
use zt_application::pdf::Font;
use zt_application::pdf::Style;
use zt_pine::editor::catalog::signature;
use zt_pine::editor::catalog::Kind;
use zt_pine::editor::catalog::TABS;
use zt_ui::components::*;

/// The texts of the docs in one language.
pub struct Texts {
    pub title: &'static str,
    pub search: &'static str,
    pub export: &'static str,
    pub page: &'static str,
    pub nothing: &'static str,
    pub generated: &'static str,
    pub functions: &'static str,
    pub values: &'static str,
    /// Tooltips of the editor's buttons.
    pub format: &'static str,
    pub wrap: &'static str,
    pub open: &'static str,
    pub save: &'static str,
    pub docs: &'static str,
    pub guide: &'static str,
    /// Zoni's tour of the editor: (title, text) of each step.
    pub tour: &'static [(&'static str, &'static str)],
    /// (tab id, title, paragraphs).
    pub tabs: &'static [(&'static str, &'static str, &'static [&'static str])],
    /// (group id, heading, note).
    pub groups: &'static [(&'static str, &'static str, &'static str)],
}

pub fn texts(locale: Locale) -> &'static Texts {
    match locale {
        Locale::En => &en::TEXTS,
        Locale::Vi => &vi::TEXTS,
    }
}

const PLEX: &[u8] = include_bytes!(
    "../../../../../../third_party/makepad/sdk/widgets/resources/IBMPlexSans-Text.ttf"
);

impl Texts {
    fn tab(&self, id: &str) -> (&'static str, &'static [&'static str]) {
        self.tabs
            .iter()
            .find(|(known, ..)| *known == id)
            .map(|(_, title, text)| (*title, *text))
            .unwrap_or(("", &[]))
    }

    fn group(&self, id: &str) -> (&'static str, &'static str) {
        self.groups
            .iter()
            .find(|(known, ..)| *known == id)
            .map(|(_, title, note)| (*title, *note))
            .unwrap_or(("", ""))
    }
}

/// The docs as plain text for an AI chat: every tab, or only the names with `query` in them.
/// English, like the function names; at most `most` characters.
pub fn reference_text(query: Option<&str>, most: usize) -> String {
    let texts = &en::TEXTS;
    let query = query
        .map(|one| one.trim().to_lowercase())
        .filter(|one| !one.is_empty());
    let mut out = String::new();
    out.push_str(texts.generated);
    out.push('\n');
    for found in TABS {
        let (title, paragraphs) = texts.tab(found.id);
        let mut tab = String::new();
        for group in found.groups {
            let names: Vec<&str> = group
                .names
                .iter()
                .copied()
                .filter(|name| {
                    query
                        .as_ref()
                        .is_none_or(|query| name.to_lowercase().contains(query))
                })
                .collect();
            if names.is_empty() {
                continue;
            }
            let (heading, note) = texts.group(group.id);
            tab.push_str(&format!("\n## {heading}\n"));
            if !note.is_empty() {
                tab.push_str(note);
                tab.push('\n');
            }
            for line in lines(group.kind, &names) {
                tab.push_str(&line);
                tab.push('\n');
            }
        }
        if tab.is_empty() {
            continue;
        }
        out.push_str(&format!("\n# {title}\n"));
        if query.is_none() {
            for paragraph in paragraphs.iter() {
                out.push_str(paragraph);
                out.push('\n');
            }
        }
        out.push_str(&tab);
    }
    if query.is_some() && !out.contains("\n# ") {
        out.push_str(texts.nothing);
    }
    if out.len() > most {
        let mut cut = most;
        while !out.is_char_boundary(cut) {
            cut -= 1;
        }
        out.truncate(cut);
        out.push_str("\n… (cut: call again with `search` to narrow it)");
    }
    out
}

/// The lines of a group: one per function, values several to a line.
fn lines(kind: Kind, names: &[&str]) -> Vec<String> {
    match kind {
        Kind::Functions => names.iter().map(|name| signature(name)).collect(),
        Kind::Values => names.chunks(6).map(|chunk| chunk.join(", ")).collect(),
    }
}

/// The open tab, or every group with a name that has `query` in it.
fn blocks(texts: &Texts, tab: usize, query: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        let Some(found) = TABS.get(tab) else {
            return out;
        };
        let (title, paragraphs) = texts.tab(found.id);
        out.push(Block::Heading(title.to_string()));
        for paragraph in paragraphs {
            out.push(Block::Note(paragraph.to_string(), Tone::Foreground));
        }
        for group in found.groups {
            let (heading, note) = texts.group(group.id);
            out.push(Block::Space(6.0));
            out.push(Block::Heading(heading.to_string()));
            if !note.is_empty() {
                out.push(Block::Note(note.to_string(), Tone::Muted));
            }
            out.extend(lines(group.kind, group.names).into_iter().map(Block::Line));
        }
        return out;
    }
    for found in TABS {
        for group in found.groups {
            let names: Vec<&str> = group
                .names
                .iter()
                .copied()
                .filter(|name| name.to_lowercase().contains(&query))
                .collect();
            if names.is_empty() {
                continue;
            }
            let (heading, _) = texts.group(group.id);
            let (tab_title, _) = texts.tab(found.id);
            out.push(Block::Heading(format!("{tab_title} · {heading}")));
            out.extend(lines(group.kind, &names).into_iter().map(Block::Line));
        }
    }
    if out.is_empty() {
        out.push(Block::Empty(texts.nothing.to_string()));
    }
    out
}

/// Every tab in one PDF.
pub fn pdf(texts: &Texts) -> Option<Vec<u8>> {
    let font = Font::parse(PLEX)?;
    let mut doc = Document::new(font, texts.title);
    doc.add(Style::Title, texts.title);
    doc.add(Style::Muted, texts.generated);
    for found in TABS {
        let (title, paragraphs) = texts.tab(found.id);
        doc.add(Style::Heading, title);
        for paragraph in paragraphs {
            doc.add(Style::Text, paragraph);
        }
        for group in found.groups {
            let (heading, note) = texts.group(group.id);
            let kind = match group.kind {
                Kind::Functions => texts.functions,
                Kind::Values => texts.values,
            };
            doc.add(Style::Subheading, &format!("{heading} · {kind}"));
            if !note.is_empty() {
                doc.add(Style::Muted, note);
            }
            for line in lines(group.kind, group.names) {
                doc.add(Style::Code, &line);
            }
        }
    }
    Some(doc.finish(texts.page))
}

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.PineDocsBase = #(PineDocs::register_widget(vm))
        mod.widgets.PineDocs = set_type_default() do mod.widgets.PineDocsBase{
            width: Fit height: Fit
            modal := ZtModal{
                bg_view.draw_bg.color: #00000040
                content := ZtDialog{
                    wide: 820 tall: 680
                    flow: Down
                    ZtPanel{
                        width: Fill height: 52
                        flow: Right spacing: 8
                        padding: Inset{left: 10 right: 8}
                        align: Align{x: 0.0 y: 0.5}
                        edges: Inset{bottom: 1}
                        zoni := ZtZoni{ width: 40 height: 40 }
                        title := ZtLabel{ width: Fill size: 13 weight: Weight.Medium }
                        export := ZtButton{ height: 28 radius: 5 padding_x: 11 icon: IconName.Download icon_size: 13 variant: ButtonVariant.Ghost }
                        close := ZtIconButton{ width: 28 height: 28 icon: IconName.Close icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                    }
                    View{
                        width: Fill height: Fit
                        flow: Down spacing: 8
                        padding: Inset{top: 10 left: 14 right: 14}
                        ZtPanel{
                            width: Fill height: 32
                            flow: Right spacing: 6
                            padding: Inset{left: 10 right: 6}
                            align: Align{y: 0.5}
                            surface: Surface.Field
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 5
                            ZtIcon{ icon: IconName.Search width: 13 height: 13 tone: Tone.Muted }
                            search := ZtInput{ width: Fill height: 28 }
                        }
                        tabs := ZtStrip{ height: 30 size: 11 }
                    }
                    View{
                        width: Fill height: Fill
                        padding: Inset{top: 4 left: 14 right: 14 bottom: 8}
                        sheet := ZtSheet{}
                    }
                }
            }
        }
    }
}
use dsl::script_mod as docs_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    docs_script_mod(vm);
}

#[derive(Script, ScriptHook, Widget)]
pub struct PineDocs {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    locale: Locale,
    #[rust]
    tab: usize,
    #[rust]
    query: String,
    #[rust]
    files: Files,
    /// When Zoni started waving, to move it for a moment.
    #[rust]
    waved: Option<f64>,
    #[rust]
    frame: NextFrame,
}

impl PineDocs {
    fn texts(&self) -> &'static Texts {
        texts(self.locale)
    }

    fn refresh(&mut self, cx: &mut Cx) {
        let texts = self.texts();
        let choices = TABS
            .iter()
            .map(|tab| ZtChoice {
                label: texts.tab(tab.id).0.to_string(),
                ..ZtChoice::default()
            })
            .collect();
        self.view
            .zt_strip(cx, ids!(tabs))
            .show(cx, choices, self.tab);
        let sheet = self.view.zt_sheet(cx, ids!(sheet));
        sheet.show(cx, blocks(texts, self.tab, &self.query));
        self.view.redraw(cx);
    }

    fn export(&mut self, cx: &mut Cx) {
        let texts = self.texts();
        let Some(bytes) = pdf(texts) else {
            return;
        };
        let name = match self.locale {
            Locale::En => "ZoneTrading-Pine-docs.pdf",
            Locale::Vi => "ZoneTrading-Pine-tai-lieu.pdf",
        };
        self.files.save(cx, name.to_string(), bytes);
    }
}

impl Widget for PineDocs {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        if let Some(frame) = self.frame.is_event(event) {
            if let Some(start) = self.waved {
                let time = frame.time - start;
                self.view.zt_zoni(cx, ids!(zoni)).show(Mood::Wave, time);
                self.view.widget(cx, ids!(zoni)).redraw(cx);
                if time < 2.4 {
                    self.frame = cx.new_next_frame();
                } else {
                    self.waved = None;
                }
            } else {
                self.waved = Some(frame.time);
                self.frame = cx.new_next_frame();
            }
        }
        let Event::Actions(actions) = event else {
            return;
        };
        for found in self.files.poll(actions) {
            if let FileEvent::NotSaved = found {
                // The system dialog already said why.
            }
        }
        if let Some(tab) = self.view.zt_strip(cx, ids!(tabs)).picked(actions) {
            self.tab = tab;
            self.query.clear();
            self.view.zt_input(cx, ids!(search)).set_text(cx, "");
            self.refresh(cx);
            self.view.zt_sheet(cx, ids!(sheet)).scroll_to_top(cx);
        }
        let search = self.view.zt_input(cx, ids!(search)).widget_uid();
        let typed = actions
            .filter_widget_actions_cast::<TextInputAction>(search)
            .filter_map(|action| match action {
                TextInputAction::Changed(value) => Some(value),
                _ => None,
            })
            .last();
        if let Some(query) = typed {
            self.query = query;
            self.refresh(cx);
            self.view.zt_sheet(cx, ids!(sheet)).scroll_to_top(cx);
        }
        if self.view.zt_button(cx, ids!(export)).clicked(actions) {
            self.export(cx);
        }
        if self.view.zt_button(cx, ids!(close)).clicked(actions) {
            self.view.modal(cx, ids!(modal)).close(cx);
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

impl PineDocsRef {
    pub fn open(&self, cx: &mut Cx, locale: Locale) {
        let Some(mut docs) = self.borrow_mut() else {
            return;
        };
        docs.locale = locale;
        docs.files = Files::of(FileKind::Pdf);
        let texts = docs.texts();
        docs.view.widget(cx, ids!(title)).set_text(cx, texts.title);
        docs.view
            .zt_button(cx, ids!(export))
            .set_text(cx, texts.export);
        docs.view
            .zt_input(cx, ids!(search))
            .set_placeholder(cx, texts.search);
        docs.refresh(cx);
        docs.waved = None;
        docs.frame = cx.new_next_frame();
        docs.view.modal(cx, ids!(modal)).open(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{blocks, pdf, texts, TABS};
    use crate::i18n::Locale;
    use zt_pine::editor::catalog::TABS as CATALOG;

    #[test]
    fn every_tab_and_group_has_its_words_in_both_languages() {
        for locale in [Locale::En, Locale::Vi] {
            let texts = texts(locale);
            for tab in CATALOG {
                assert!(!texts.tab(tab.id).0.is_empty(), "{:?} {}", locale, tab.id);
                for group in tab.groups {
                    assert!(
                        !texts.group(group.id).0.is_empty(),
                        "{:?} {}",
                        locale,
                        group.id
                    );
                }
            }
            assert!(!blocks(texts, 2, "").is_empty());
            assert!(blocks(texts, 0, "ta.sma").len() >= 2);
        }
        assert_eq!(TABS.len(), CATALOG.len());
    }

    #[test]
    fn the_pdf_has_every_tab_in_the_chosen_language() {
        let bytes = pdf(texts(Locale::Vi)).expect("pdf");
        if let Ok(path) = std::env::var("ZT_PDF_OUT") {
            std::fs::write(path, &bytes).expect("write");
        }
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("%PDF-1.4"));
        // The Vietnamese title in the document's information, and many pages.
        assert!(text.contains("/Title <FEFF"));
        let pages: usize = text
            .split("/Count ")
            .nth(1)
            .and_then(|rest| rest.split(' ').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        assert!(pages >= 8, "{pages}");
    }
}
