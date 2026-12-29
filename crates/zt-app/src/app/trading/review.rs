//! Order review and closing confirmation sheets.
use crate::app::App;
use crate::features::trading::{
    review::{Review, ReviewDialogWidgetRefExt},
    ticket::kind_message,
    Note,
};
use crate::i18n::Message;
use zt_core::market::symbols::short_name;
use zt_core::trading::check;
use zt_core::trading::Kind;
use zt_core::trading::Ticket;

use super::*;
use zt_application::format::*;

impl App {
    /// The old review dialog, after the same checks the order would meet.
    pub(super) fn review(&mut self, cx: &mut Cx, orders: Vec<Ticket>) {
        let locale = self.locale;
        let text = |message| locale.text(message);
        let (quote, digits) = self.quote(cx);
        let (bid, ask) = quote.unwrap_or((0.0, 0.0));
        let snapshot = self.trading.snapshot.as_ref();
        let account = snapshot.map(|one| &one.account);
        for order in &orders {
            if let Err(why) = check(order, account, bid, ask) {
                self.trading.note = Some(Note::Wrong(why));
                return;
            }
        }
        let (Some(first), Some(snapshot)) = (orders.first(), snapshot) else {
            return;
        };
        let shown = |value: Option<f64>| value.map_or("—".to_string(), |one| price(one, digits));
        let lots: f64 = orders.iter().map(|one| one.lots).sum();
        let side = if first.buy {
            Message::TradeBuy
        } else {
            Message::TradeSell
        };
        let mut details = Vec::new();
        let what = if let [one] = orders.as_slice() {
            let entry = match one.kind {
                Kind::Market => text(Message::TradeCurrentMarket).to_string(),
                _ => shown(one.price),
            };
            details.push((text(Message::TradeEntry).to_string(), entry));
            details.push((
                text(Message::TradeStopLoss).to_string(),
                shown(one.stop_loss),
            ));
            details.push((
                text(Message::TradeTakeProfit).to_string(),
                shown(one.take_profit),
            ));
            for (at, (target, size)) in one.targets.iter().enumerate() {
                let value = format!(
                    "{} · {size} {}",
                    price(*target, digits),
                    text(Message::TradeLots).to_lowercase()
                );
                details.push((format!("TP {}", at + 1), value));
            }
            format!("{} · {}", text(side), text(kind_message(one.kind)))
        } else {
            for (at, one) in orders.iter().enumerate() {
                let mut value = format!(
                    "{} · {}",
                    shown(one.price.or(Some(if one.buy { ask } else { bid }))),
                    one.lots
                );
                if let Some(stop) = one.stop_loss {
                    value += &format!(" · SL {}", price(stop, digits));
                }
                if let Some(target) = one.take_profit {
                    value += &format!(" · TP {}", price(target, digits));
                }
                details.push((
                    format!("{} · {}", at + 1, text(kind_message(one.kind))),
                    value,
                ));
            }
            format!(
                "{} · {} ({})",
                text(side),
                text(Message::TradeGrid),
                orders.len()
            )
        };
        let paper = snapshot.mode != "live";
        let account = match paper {
            true => text(Message::TradePaper).to_string(),
            false => format!("{} · {}", snapshot.account.login, snapshot.account.server),
        };
        let review = Review {
            paper,
            symbol: short_name(&first.symbol).to_string(),
            buy: first.buy,
            what,
            lots: format!("{}", (lots * 100.0).round() / 100.0),
            account,
            details,
            note: String::new(),
            ending: None,
        };
        self.desk.ending = None;
        self.desk.reviewing = Some(orders);
        self.ui
            .review_dialog(cx, ids!(trade_review))
            .open(cx, review, locale);
    }

    /// Asks before the chart's × closes a position or cancels an order.
    pub(super) fn review_ending(
        &mut self,
        cx: &mut Cx,
        snapshot: &zt_core::trading::Snapshot,
        ticket: i64,
        order: bool,
    ) {
        let locale = self.locale;
        let text = |message| locale.text(message);
        let digits = self.quote(cx).1;
        let found = match order {
            true => snapshot
                .orders
                .iter()
                .find(|one| one.ticket == ticket)
                .map(|one| {
                    (
                        one.symbol.clone(),
                        one.buy,
                        one.kind.clone(),
                        one.quantity,
                        one.price,
                    )
                }),
            false => snapshot
                .positions
                .iter()
                .find(|one| one.ticket == ticket)
                .map(|one| {
                    let side = match one.long {
                        true => text(Message::TradeBuy),
                        false => text(Message::TradeSell),
                    };
                    (
                        one.symbol.clone(),
                        one.long,
                        side.to_string(),
                        one.quantity,
                        one.entry,
                    )
                }),
        };
        let Some((symbol, buy, what, lots, at)) = found else {
            return;
        };
        let paper = snapshot.mode != "live";
        let account = match paper {
            true => text(Message::TradePaper).to_string(),
            false => format!("{} · {}", snapshot.account.login, snapshot.account.server),
        };
        let (title, button) = match order {
            true => (Message::TradeReviewCancel, Message::TradeCancel),
            false => (Message::TradeReviewClose, Message::TradeClose),
        };
        let review = Review {
            paper,
            symbol: short_name(&symbol).to_string(),
            buy,
            what: format!("#{ticket} · {what}"),
            lots: format!("{}", (lots * 100.0).round() / 100.0),
            account,
            details: vec![(text(Message::TradePrice).to_string(), price(at, digits))],
            note: String::new(),
            ending: Some((title, button)),
        };
        self.desk.reviewing = None;
        self.desk.ending = Some((ticket, order));
        self.ui
            .review_dialog(cx, ids!(trade_review))
            .open(cx, review, locale);
    }
}
