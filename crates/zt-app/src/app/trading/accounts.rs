//! Trading account switching, navbar account selector, and status messages.
use crate::app::App;
use crate::features::trading::{
    risk::RiskDialogWidgetRefExt, ticket::refusal_message, Note, TradeEvent,
};
use crate::i18n::Message;
use zt_ui::components::NoticeTone;

use super::*;

impl App {
    /// The menu's reset of the paper account.
    pub(in crate::app) fn switch_trading(&mut self, cx: &mut Cx, reset: bool) {
        if reset {
            self.trading.reset_paper(cx, self.auth.bearer());
            self.notify_ok(cx, self.locale.text(Message::PaperReset));
        }
    }

    /// The accounts trading can switch to, for the bottom panel and the account menu:
    /// paper, live MT5 while it is on, and each MT5 the account may trade on by its name.
    pub(in crate::app) fn trade_account_choices(&self) -> Vec<(LiveId, String, bool)> {
        let text = |message| self.locale.text(message).to_string();
        let live = self
            .trading
            .snapshot
            .as_ref()
            .is_some_and(|one| one.mode == "live");
        let selected = self.trading.target_instance.as_deref();
        let mut all = vec![(
            live_id!(paper),
            text(Message::TradePaper),
            !live && selected.is_none(),
        )];
        // "Live MT5" only stands for itself when it is on: otherwise each MT5 the account may
        // trade on is listed by its own name, and a bare "Live MT5" says nothing more.
        if live && selected.is_none() {
            all.push((live_id!(live), text(Message::TradeLiveMt5), true));
        }
        for acc in self.trading.all_trade_accounts() {
            let label = match acc.server.is_empty() {
                true => acc.name.clone(),
                false => format!("{} ({})", acc.name, acc.server),
            };
            let chosen = selected == Some(acc.instance_id.as_str());
            all.push((
                LiveId::from_str(&format!("mt5_{}", acc.instance_id)),
                label,
                chosen,
            ));
        }
        all
    }

    /// Trading moves to this account, from the bottom panel or the account menu.
    pub(in crate::app) fn choose_trade_account(&mut self, cx: &mut Cx, id: LiveId) {
        if self.trading.is_replay() {
            return;
        }
        let bearer = self.auth.bearer();
        let account = self
            .trading
            .all_trade_accounts()
            .into_iter()
            .find(|a| LiveId::from_str(&format!("mt5_{}", a.instance_id)) == id);
        match (id, account) {
            (live_id!(paper), _) => {
                self.trading
                    .select_target_instance(cx, None, bearer.clone());
                self.trading.set_mode(cx, false, bearer);
            }
            (live_id!(live), _) => {
                self.trading
                    .select_target_instance(cx, None, bearer.clone());
                self.trading.set_mode(cx, true, bearer);
            }
            (_, Some(acc)) => {
                self.trading
                    .select_target_instance(cx, Some(acc.instance_id), bearer);
            }
            _ => return,
        }
        self.trading.switching = true;
        self.notify(cx, self.locale.text(Message::ModeSwitching));
        self.refresh(cx);
    }

    /// The account menu under the avatar lists the MT5 accounts as soon as they arrive.
    pub(in crate::app) fn refresh_nav_accounts(&mut self, cx: &mut Cx) {
        let accounts = self.trade_account_choices().len();
        if accounts != self.desk.nav_accounts {
            self.desk.nav_accounts = accounts;
            self.refresh(cx);
        }
    }

    /// What trading has to say: refusals, and how a change of account went.
    pub(in crate::app) fn tell_trading(&mut self, cx: &mut Cx) {
        self.refresh_nav_accounts(cx);
        let events = std::mem::take(&mut self.trading.events);
        for event in events {
            let text = |message| self.locale.text(message);
            match event {
                TradeEvent::Problem(Note::Refused(why)) => {
                    self.notify_error(cx, text(Message::TradeRefusedTitle), &why);
                }
                TradeEvent::Problem(Note::Wrong(why)) => {
                    let body = text(refusal_message(why));
                    self.notify_error(cx, text(Message::TradeRefusedTitle), body);
                }
                TradeEvent::Problem(_) => {}
                TradeEvent::Switched => {
                    let account = self
                        .trading
                        .account()
                        .map(|one| format!("{} · {}", one.login, one.server))
                        .unwrap_or_default();
                    let title = text(Message::ModeSwitched);
                    self.notify_as(cx, NoticeTone::Success, title, &account);
                }
                TradeEvent::SwitchFailed(why) => {
                    let body = text(Message::ModeSwitchFailedHint).replace("{why}", &why);
                    self.notify_error(cx, text(Message::ModeSwitchFailed), &body);
                }
                TradeEvent::RiskNeeded { label, real, .. } => {
                    let locale = self.locale;
                    self.ui
                        .risk_dialog(cx, ids!(trade_risk))
                        .open(cx, &label, real, locale);
                }
            }
        }
    }
}
