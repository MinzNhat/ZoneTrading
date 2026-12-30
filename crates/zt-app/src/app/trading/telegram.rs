//! Telegram alert settings dialog and notifications.
use crate::app::App;
use crate::features::trading::form::{Form, FormAction, FormDialogWidgetRefExt};
use crate::i18n::Message;

use super::*;

impl App {
    pub(super) fn handle_telegram_form(&mut self, cx: &mut Cx, action: FormAction) {
        let text = |message| self.locale.text(message);
        match action {
            FormAction::Save([token, chat, _], _) => {
                self.telegram.save(cx, &token, &chat);
                let state = match self.telegram.enabled() {
                    true => Message::TelegramOn,
                    false => Message::TelegramOff,
                };
                self.notify(cx, text(state));
            }
            FormAction::Extra([token, chat, _]) => {
                let message = text(Message::TelegramTestText);
                self.telegram.test(cx, &token, &chat, message);
            }
            FormAction::Remove => {
                self.telegram.save(cx, "", "");
                self.notify(cx, text(Message::TelegramRemoved));
            }
            FormAction::None => {}
        }
    }

    pub(in crate::app) fn open_telegram(&mut self, cx: &mut Cx) {
        let locale = self.locale;
        let text = |message| locale.text(message);
        self.desk.editing = Some(Editing::Telegram);
        let form = Form {
            title: text(Message::TelegramAlerts),
            hint: text(match self.auth.bearer().is_some() {
                true => Message::TelegramHint,
                false => Message::TelegramHintGuest,
            }),
            fields: vec![
                (text(Message::TelegramToken), String::new()),
                (
                    text(Message::TelegramChat),
                    self.telegram.chat().to_string(),
                ),
            ],
            extra: Some(text(Message::TelegramTest)),
            secret: true,
            slider: None,
            targets: None,
        };
        let dialog = self.ui.form_dialog(cx, ids!(trade_form));
        dialog.open(cx, form, locale);
        if self.telegram.saved() {
            dialog.show_remove(cx, text(Message::TelegramRemove));
        }
    }

    /// The host's copy arrived while the dialog is open: it can be removed from there.
    pub(in crate::app) fn telegram_found(&mut self, cx: &mut Cx) {
        if matches!(self.desk.editing, Some(Editing::Telegram)) {
            let remove = self.locale.text(Message::TelegramRemove);
            self.ui
                .form_dialog(cx, ids!(trade_form))
                .show_remove(cx, remove);
        }
    }

    /// The answer of a Telegram test, under the dialog's fields.
    pub(in crate::app) fn tell_telegram(&mut self, cx: &mut Cx, taken: bool) {
        let message = match taken {
            true => Message::TelegramSent,
            false => Message::TelegramFailed,
        };
        let line = self.locale.text(message);
        self.ui.form_dialog(cx, ids!(trade_form)).tell(cx, line);
    }
}
