use super::*;

#[derive(Default)]
pub(in crate::app) struct NoticeDesk {
    /// This session's notifications, newest first; in memory only, so they end with the app.
    pub(in crate::app) notices: Vec<Notice>,
    pub(in crate::app) notice_seq: u64,
    pub(in crate::app) notices_unread: usize,
}

impl App {
    /// The Windows update's card: a bar of the bytes downloaded, then "installing", or why
    /// it failed (that one goes to the bell's history like any problem).
    pub(in crate::app) fn show_update_progress(&mut self, cx: &mut Cx) {
        use crate::features::updates::Progress;
        let Some(progress) = self.updates.progress().cloned() else {
            return;
        };
        let megabytes = |bytes: u64| bytes as f64 / 1_048_576.0;
        let (title, body, done) = match progress {
            Progress::Downloading(done, total) if total > 0 => (
                Message::UpdateDownloading,
                format!(
                    "{:.1} / {:.1} MB · {:.0}%",
                    megabytes(done),
                    megabytes(total),
                    done as f64 / total as f64 * 100.0
                ),
                done as f32 / total as f32,
            ),
            Progress::Downloading(done, _) => (
                Message::UpdateDownloading,
                format!("{:.1} MB", megabytes(done)),
                0.0,
            ),
            Progress::Installing => (Message::UpdateRunning, String::new(), 1.0),
            Progress::Failed(why) => {
                self.ui
                    .zt_notices(cx, ids!(notices))
                    .remove(cx, UPDATE_NOTICE);
                let body = self.locale.text(Message::UpdateFailedBody);
                let body = if why.is_empty() {
                    body.to_string()
                } else {
                    format!("{body}\n{why}")
                };
                let title = self.locale.text(Message::UpdateFailed).to_string();
                self.notify_error(cx, &title, &body);
                return;
            }
        };
        let notice = Notice {
            id: UPDATE_NOTICE,
            tone: NoticeTone::Info,
            title: self.locale.text(title).to_string(),
            body,
            time: String::new(),
            progress: Some(done),
        };
        self.ui.zt_notices(cx, ids!(notices)).set(cx, notice);
    }

    /// A short note, as "Saved".
    pub(in crate::app) fn notify(&mut self, cx: &mut Cx, text: &str) {
        self.notify_as(cx, NoticeTone::Info, text, "");
    }

    pub(in crate::app) fn notify_ok(&mut self, cx: &mut Cx, text: &str) {
        self.notify_as(cx, NoticeTone::Success, text, "");
    }

    /// Something did not work: its title and what to do, as the old app's error cards.
    pub(in crate::app) fn notify_error(&mut self, cx: &mut Cx, title: &str, body: &str) {
        self.notify_as(cx, NoticeTone::Danger, title, body);
    }

    /// A card in the corner, kept in the bell's history until the app ends.
    pub(in crate::app) fn notify_as(
        &mut self,
        cx: &mut Cx,
        tone: NoticeTone,
        title: &str,
        body: &str,
    ) {
        if title.trim().is_empty() {
            return;
        }
        self.inbox.notice_seq += 1;
        let now = Cx::time_now() as i64;
        let local = now + time_zone::offset(&self.prefs.zone, now).unwrap_or(0) * 60;
        let minute = local.rem_euclid(86_400) / 60;
        let notice = Notice {
            id: self.inbox.notice_seq,
            tone,
            title: title.to_string(),
            body: body.to_string(),
            time: format!("{:02}:{:02}", minute / 60, minute % 60),
            progress: None,
        };
        self.ui
            .zt_notices(cx, ids!(notices))
            .push(cx, notice.clone());
        // The same words again only refresh the newest one.
        let repeat = self
            .inbox
            .notices
            .first()
            .is_some_and(|last| last.title == notice.title && last.body == notice.body);
        if repeat {
            self.inbox.notices[0].time = notice.time;
        } else {
            self.inbox.notices.insert(0, notice);
            self.inbox.notices.truncate(NOTICE_HISTORY);
            self.inbox.notices_unread += 1;
        }
        self.show_notices(cx);
    }

    /// The phone's notification dialog: close, clear, and removing one.
    pub(in crate::app) fn handle_notice_dialog(&mut self, cx: &mut Cx, actions: &Actions) {
        if self
            .ui
            .zt_button(cx, ids!(notice_dialog_close))
            .clicked(actions)
        {
            self.ui.modal(cx, ids!(notice_dialog)).close(cx);
        }
        if self
            .ui
            .zt_button(cx, ids!(notice_dialog_clear))
            .clicked(actions)
        {
            self.inbox.notices.clear();
            self.inbox.notices_unread = 0;
            self.show_notices(cx);
        }
        let list = self.ui.zt_notices(cx, ids!(notice_dialog_list));
        if let Some(id) = list.closed(actions) {
            self.inbox.notices.retain(|one| one.id != id);
            self.show_notices(cx);
        }
    }

    pub(in crate::app) fn show_notices(&mut self, cx: &mut Cx) {
        let vi = self.locale == Locale::Vi;
        let words = |en: &'static str, vi_text: &'static str| if vi { vi_text } else { en };
        self.ui
            .widget(cx, ids!(notice_dialog_title))
            .set_text(cx, self.locale.text(Message::Notifications));
        self.ui
            .zt_button(cx, ids!(notice_dialog_clear))
            .set_text(cx, words("Clear", "Xoá hết"));
        self.ui
            .widget(cx, ids!(notice_dialog_clear))
            .set_visible(cx, !self.inbox.notices.is_empty());
        let empty = words(
            "No notifications in this session",
            "Chưa có thông báo nào trong phiên này",
        );
        self.ui.zt_notices(cx, ids!(notice_dialog_list)).set_list(
            cx,
            self.inbox.notices.clone(),
            empty,
        );
        self.ui.navbar(cx, ids!(navbar)).show_notices(
            cx,
            self.inbox.notices.clone(),
            self.inbox.notices_unread,
            self.locale,
        );
    }
}
