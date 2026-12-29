//! "Open layout" and "Saved templates": one dialog with a search field and a list.
use super::list::{Button, LibraryListWidgetExt, Press, Row};
use super::{TemplatesState, WorkspacesController};
use crate::i18n::{Locale, Message};
use makepad_widgets::{modal::ModalWidgetExt, text_input::TextInputAction, *};
use serde_json::Value;
use zt_application::workspaces::plain;
use zt_application::workspaces::WorkspaceId;
use zt_core::layout;
use zt_core::market::symbols::short_name;
use zt_ui::components::{Icon, ZtButtonWidgetExt, ZtDialogWidgetExt, ZtInputWidgetExt};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.WorkspaceLibraryBase = #(WorkspaceLibrary::register_widget(vm))
        mod.widgets.WorkspaceLibrary = set_type_default() do mod.widgets.WorkspaceLibraryBase{
            width: Fit height: Fit
            modal := ZtModal{
                bg_view.draw_bg.color: #00000066
                content := ZtDialog{
                    wide: 520 tall: 470
                    flow: Down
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
                        padding: Inset{left: 8 right: 8}
                        field := ZtField{ width: Fill height: 30 radius: 5 surface: Surface.Field icon.width: 13 icon.height: 13 }
                    }
                    View{
                        width: Fill height: 30
                        flow: Right
                        padding: Inset{left: 12 right: 12}
                        align: Align{x: 0.0 y: 0.5}
                        group := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
                        count := ZtLabel{ size: 10 tone: Tone.Muted }
                    }
                    list := ScrollYView{
                        width: Fill height: Fill
                        flow: Down
                        fitted := View{
                            width: Fill height: Fit
                            padding: Inset{left: 8 right: 8 bottom: 8}
                            rows := LibraryList{}
                        }
                    }
                    problem := ZtLabel{ visible: false width: Fill wrap: true tone: Tone.Error margin: Inset{left: 12 right: 12 bottom: 8} }
                    footer := ZtPanel{
                        width: Fill height: 43
                        padding: Inset{bottom: 0.4 left: 8 right: 8}
                        align: Align{x: 0.0 y: 0.5}
                        edges: Inset{top: 1}
                        import := ZtButton{ height: 28 radius: 5 icon: IconName.Upload icon_stroke: 1.7 gap: 7 padding_x: 8 weight: Weight.Regular touch_margin: Inset{top: 6 bottom: 6} }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as library_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    library_script_mod(vm);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum LibraryAction {
    Select(WorkspaceId),
    Delete(WorkspaceId),
    OpenTemplate(String),
    ApplyTemplate(String),
    DeleteTemplate(String),
    Import,
    #[default]
    None,
}

#[derive(Clone, Debug, PartialEq)]
enum Subject {
    Workspace(WorkspaceId),
    Template(String),
}

#[derive(Clone, Debug)]
struct Item {
    subject: Subject,
    name: String,
    detail: String,
    active: bool,
    can_delete: bool,
}

pub struct LibraryState<'a> {
    pub workspaces: &'a WorkspacesController,
    /// What a chart without a symbol of its own shows.
    pub symbol: &'a str,
    pub locale: Locale,
}

#[derive(Script, ScriptHook, Widget)]
pub struct WorkspaceLibrary {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    /// Templates instead of workspaces.
    #[rust]
    templates: bool,
    #[rust]
    items: Vec<Item>,
    /// The items on screen, row by row.
    #[rust]
    shown: Vec<usize>,
    #[rust]
    loading: TemplatesState,
    #[rust]
    text: String,
    /// Its deletion waits for a second press.
    #[rust]
    asked: Option<Subject>,
    #[rust]
    problem: Option<Message>,
    #[rust]
    locale: Locale,
    #[rust]
    wants_keyboard: bool,
}

fn charts_of(layout: &Value, default: &str) -> String {
    let charts = layout::shown_charts(layout).into_iter().map(|chart| {
        let symbol = match layout::symbol_of(chart) {
            "" => default,
            symbol => symbol,
        };
        let timeframe = layout::timeframe_of(chart).map_or("", |one| one.as_str());
        format!("{} · {timeframe}", short_name(symbol))
    });
    charts.collect::<Vec<_>>().join(" / ")
}

impl WorkspaceLibrary {
    fn refresh(&mut self, cx: &mut Cx) {
        let locale = self.locale;
        let text = |message| locale.text(message);
        let wanted = plain(&self.text);
        let items = self.items.iter().enumerate();
        self.shown = items
            .filter(|(_, item)| plain(&item.name).contains(&wanted))
            .map(|(index, _)| index)
            .collect();
        let button = |press, icon, label: Message, named: bool, disabled| Button {
            press,
            icon,
            label: if named {
                text(label).to_string()
            } else {
                String::new()
            },
            tip: text(label).to_string(),
            disabled,
        };
        let rows = self.shown.iter().map(|index| {
            let item = &self.items[*index];
            let mut buttons = if self.asked.as_ref() == Some(&item.subject) {
                vec![
                    button(
                        Press::Confirm,
                        Icon::Check,
                        Message::ConfirmDelete,
                        false,
                        false,
                    ),
                    button(Press::Cancel, Icon::Close, Message::Cancel, false, false),
                ]
            } else {
                let off = !item.can_delete;
                vec![button(
                    Press::Delete,
                    Icon::Trash,
                    Message::Delete,
                    false,
                    off,
                )]
            };
            if self.templates {
                buttons.push(button(
                    Press::Open,
                    Icon::FolderOpen,
                    Message::OpenAsWorkspace,
                    true,
                    false,
                ));
                buttons.push(button(
                    Press::Apply,
                    Icon::Template,
                    Message::ApplyHere,
                    true,
                    false,
                ));
            }
            Row {
                name: item.name.clone(),
                detail: item.detail.clone(),
                active: item.active,
                selectable: !self.templates,
                buttons,
            }
        });
        let rows: Vec<Row> = rows.collect();
        let failed = self.templates && self.loading == TemplatesState::Failed;
        let empty = match () {
            _ if self.templates && self.loading == TemplatesState::Loading => Message::Loading,
            _ if self.templates && self.items.is_empty() && !failed => Message::NoTemplates,
            _ => Message::NothingFound,
        };
        let empty = if failed { "" } else { text(empty) };
        let count = rows.len().to_string();
        let (title, group) = if self.templates {
            (Message::SavedTemplates, Message::SavedTemplates)
        } else {
            (Message::OpenLayout, Message::SavedLayouts)
        };
        self.view
            .library_list(cx, ids!(rows))
            .set_rows(cx, rows, empty);
        let problem = self
            .problem
            .or(failed.then_some(Message::TemplatesNotLoaded));
        for (id, value) in [
            (ids!(title), text(title).trim_end_matches('…')),
            (ids!(group), text(group)),
            (ids!(count), count.as_str()),
            (ids!(problem), problem.map_or("", text)),
            (ids!(import), text(Message::ImportTemplate)),
        ] {
            self.view.widget(cx, id).set_text(cx, value);
        }
        for (id, visible) in [
            (ids!(problem), problem.is_some()),
            (ids!(footer), self.templates),
        ] {
            self.view.widget(cx, id).set_visible(cx, visible);
        }
        self.view
            .zt_button(cx, ids!(close))
            .set_tooltip(cx, text(Message::CloseDialog));
        self.view
            .zt_input(cx, ids!(field.input))
            .set_placeholder(cx, text(Message::SearchLayouts));
    }

    fn close(&mut self, cx: &mut Cx) {
        self.view.modal(cx, ids!(modal)).close(cx);
    }

    fn press(&mut self, cx: &mut Cx, row: usize, press: Press) {
        let Some(item) = self.shown.get(row).map(|index| self.items[*index].clone()) else {
            return;
        };
        let action = match (press, item.subject) {
            (Press::Delete, subject) => {
                self.asked = Some(subject);
                self.problem = None;
                return self.refresh(cx);
            }
            (Press::Cancel, _) => {
                self.asked = None;
                return self.refresh(cx);
            }
            (Press::Confirm, subject) => {
                self.asked = None;
                self.refresh(cx);
                match subject {
                    Subject::Workspace(id) => LibraryAction::Delete(id),
                    Subject::Template(key) => LibraryAction::DeleteTemplate(key),
                }
            }
            (press, subject) => {
                self.close(cx);
                match subject {
                    Subject::Workspace(id) => LibraryAction::Select(id),
                    Subject::Template(key) if press == Press::Apply => {
                        LibraryAction::ApplyTemplate(key)
                    }
                    Subject::Template(key) => LibraryAction::OpenTemplate(key),
                }
            }
        };
        cx.widget_action(self.widget_uid(), action);
    }
}

impl Widget for WorkspaceLibrary {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        if self.view.zt_button(cx, ids!(close)).clicked(actions) {
            self.close(cx);
        }
        if self.view.zt_button(cx, ids!(import)).clicked(actions) {
            cx.widget_action(self.widget_uid(), LibraryAction::Import);
        }
        let input = self.view.zt_input(cx, ids!(field.input)).widget_uid();
        for action in actions.filter_widget_actions_cast::<TextInputAction>(input) {
            match action {
                TextInputAction::Changed(text) => {
                    self.text = text;
                    self.asked = None;
                    self.refresh(cx);
                }
                TextInputAction::Escaped => self.close(cx),
                _ => {}
            }
        }
        let pressed = self.view.library_list(cx, ids!(rows)).pressed(actions);
        if let Some((row, press)) = pressed {
            self.press(cx, row, press);
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let step = self.view.draw_walk(cx, scope, walk);
        // A widget takes the keyboard only after it was drawn once.
        if self.wants_keyboard && self.view.modal(cx, ids!(modal)).is_open() {
            self.wants_keyboard = false;
            self.view.zt_input(cx, ids!(field.input)).edit(cx);
        }
        step
    }
}

impl WorkspaceLibraryRef {
    pub fn open(&self, cx: &mut Cx, templates: bool) {
        if let Some(mut library) = self.borrow_mut() {
            library.templates = templates;
            library.text.clear();
            library.asked = None;
            library.problem = None;
            library.wants_keyboard = !cfg!(target_os = "android");
            library.view.widget(cx, ids!(field.input)).set_text(cx, "");
            library.view.zt_dialog(cx, ids!(content)).reset();
            library.view.modal(cx, ids!(modal)).open(cx);
        }
    }

    pub fn close(&self, cx: &mut Cx) {
        if let Some(mut library) = self.borrow_mut() {
            library.close(cx);
        }
    }

    pub fn show_problem(&self, cx: &mut Cx, problem: Message) {
        if let Some(mut library) = self.borrow_mut() {
            library.problem = Some(problem);
            library.refresh(cx);
        }
    }

    /// Fills it; cheap while it is closed.
    pub fn show(&self, cx: &mut Cx, state: LibraryState) {
        let Some(mut library) = self.borrow_mut() else {
            return;
        };
        if !library.view.modal(cx, ids!(modal)).is_open() {
            return;
        }
        library.locale = state.locale;
        library.loading = state.workspaces.templates_state();
        let tabs = state.workspaces.tabs();
        library.items = if library.templates {
            let templates = state.workspaces.templates().iter();
            templates
                .map(|one| {
                    let count = layout::shown_charts(one.layout()).len();
                    Item {
                        subject: Subject::Template(one.key.clone()),
                        name: one.name().to_string(),
                        detail: format!("{count} chart"),
                        active: false,
                        can_delete: true,
                    }
                })
                .collect()
        } else {
            let all = tabs.all().iter();
            all.map(|one| Item {
                subject: Subject::Workspace(one.id),
                name: one.name.clone(),
                detail: charts_of(one.layout(), state.symbol),
                active: one.id == tabs.active().id,
                can_delete: state.workspaces.can_delete(one.id),
            })
            .collect()
        };
        library.refresh(cx);
    }

    pub fn actions(&self, actions: &Actions) -> Vec<LibraryAction> {
        actions
            .filter_widget_actions_cast::<LibraryAction>(self.widget_uid())
            .filter(|action| *action != LibraryAction::None)
            .collect()
    }
}
