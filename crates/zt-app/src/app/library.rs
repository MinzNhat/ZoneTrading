use super::*;

impl App {
    pub(in crate::app) fn handle_files(&mut self, cx: &mut Cx, actions: &Actions) {
        for event in self.files.poll(actions) {
            let library = self.ui.workspace_library(cx, ids!(library));
            match event {
                FileEvent::Picked(bytes) => match layout::read_template_file(&bytes) {
                    Ok(template) => {
                        library.close(cx);
                        self.open_template(cx, &template);
                    }
                    Err(problem) => {
                        let problem = match problem {
                            FileProblem::TooLarge => Message::FileTooLarge,
                            FileProblem::Invalid => Message::FileInvalid,
                        };
                        library.show_problem(cx, problem);
                        let title = self.locale.text(Message::FileOpenFailed);
                        self.notify_error(cx, title, self.locale.text(problem));
                    }
                },
                FileEvent::Saved => self.notify_ok(cx, self.locale.text(Message::FileSaved)),
                FileEvent::NotSaved => {
                    let title = self.locale.text(Message::FileNotSaved);
                    self.notify_error(cx, title, "");
                }
            }
        }
    }

    pub(in crate::app) fn handle_library(&mut self, cx: &mut Cx, actions: &Actions) {
        let bearer = self.auth.bearer();
        let dialog = self.ui.save_template_dialog(cx, ids!(save_template));
        if let Some(name) = dialog.wanted(actions) {
            self.workspaces.save_template(cx, &name, bearer.clone());
        }
        let library = self.ui.workspace_library(cx, ids!(library));
        for action in library.actions(actions) {
            match action {
                LibraryAction::Select(id) => self.navigate(cx, NavAction::SelectTab(id)),
                LibraryAction::Delete(id) => {
                    self.workspaces.delete(cx, id, bearer.clone());
                    self.load_chart(cx);
                    self.refresh(cx);
                }
                LibraryAction::OpenTemplate(ref key) | LibraryAction::ApplyTemplate(ref key) => {
                    let open = matches!(action, LibraryAction::OpenTemplate(_));
                    let templates = self.workspaces.templates();
                    let found = templates.iter().find(|one| one.key == *key).cloned();
                    let Some(found) = found else {
                        continue;
                    };
                    if open {
                        self.open_template(cx, &found.document);
                    } else {
                        self.workspaces
                            .edit(cx, |tabs| tabs.apply_layout(found.layout()));
                        self.load_chart(cx);
                        self.refresh(cx);
                    }
                }
                LibraryAction::DeleteTemplate(key) => {
                    self.workspaces.delete_template(cx, &key, bearer.clone());
                    self.refresh_library(cx);
                }
                LibraryAction::Import => self.files.pick(cx),
                LibraryAction::None => {}
            }
        }
    }

    /// Answers about templates and deletions.
    pub(in crate::app) fn tell_outcomes(&mut self, cx: &mut Cx) {
        for outcome in self.workspaces.take_outcomes() {
            let dialog = self.ui.save_template_dialog(cx, ids!(save_template));
            match outcome {
                Outcome::TemplateSaved => {
                    dialog.finish(cx, true);
                    self.notify_ok(cx, self.locale.text(Message::TemplateSaved));
                }
                Outcome::TemplateNotSaved => dialog.finish(cx, false),
                Outcome::Problem(problem) => {
                    let library = self.ui.workspace_library(cx, ids!(library));
                    library.show_problem(cx, problem);
                }
                Outcome::GuestMoved(count, drawings) => {
                    self.chart.guest_drawings.extend(drawings);
                    let text = match self.locale {
                        Locale::Vi => {
                            format!("Đã chuyển {count} workspace của khách vào tài khoản")
                        }
                        Locale::En => format!("Moved {count} guest workspace(s) into your account"),
                    };
                    self.notify_ok(cx, &text);
                    self.refresh_drawings(cx);
                }
            }
        }
    }
}
