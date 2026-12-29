//! Closing positions, or cancelling pending orders, of one kind together from the bottom panel,
//! as MT5 mobile offers: all, the profitable or losing ones, all pending, limits or stops.
use crate::app::{App, BottomTab};
use crate::features::trading::Sweep;
use crate::i18n::{Locale, Message};
use makepad_widgets::*;
use zt_ui::components::{Icon, MenuEntry, MenuItem, ZtButtonWidgetRefExt, ZtMenuWidgetRefExt};

pub(super) fn sweep_id(sweep: Sweep) -> LiveId {
    match sweep {
        Sweep::All => live_id!(sweep_all),
        Sweep::Profitable => live_id!(sweep_profit),
        Sweep::Losing => live_id!(sweep_loss),
        Sweep::Orders => live_id!(sweep_orders),
        Sweep::Limits => live_id!(sweep_limits),
        Sweep::Stops => live_id!(sweep_stops),
    }
}

fn sweep_message(sweep: Sweep) -> Message {
    match sweep {
        Sweep::All => Message::SweepAll,
        Sweep::Profitable => Message::SweepProfitable,
        Sweep::Losing => Message::SweepLosing,
        Sweep::Orders => Message::SweepOrders,
        Sweep::Limits => Message::SweepLimits,
        Sweep::Stops => Message::SweepStops,
    }
}

fn sweep_icon(sweep: Sweep) -> Icon {
    match sweep {
        Sweep::All | Sweep::Orders => Icon::Close,
        Sweep::Profitable => Icon::ArrowUp,
        Sweep::Losing => Icon::ArrowDown,
        Sweep::Limits | Sweep::Stops => Icon::Clock,
    }
}

impl App {
    /// Without MT5's fast EA, orders and sweeps go one after another: a quiet note by
    /// the menu says so (no pop-up in the way of trading), and turns the EA on.
    fn show_fast_note(&mut self, cx: &mut Cx, shown: bool, narrow: bool) {
        let slow = shown && self.trading.slow_sweeps();
        if !slow {
            self.desk.fast_asking = false;
        }
        let note = self.ui.zt_button(cx, ids!(bottom_fast));
        note.set_visible(cx, slow);
        let (short, again, tip) = match self.locale {
            Locale::Vi => (
                "Giao dịch nhanh chưa bật",
                "Bấm lần nữa: MT5 khởi động lại",
                "MT5 chưa chạy EA giao dịch nhanh (hoặc đang chạy bản cũ), nên đặt và đóng \
                 nhiều lệnh sẽ đi lần lượt từng lệnh và có thể chậm hơn. Bấm để bật: MT5 khởi \
                 động lại trong vài giây.",
            ),
            Locale::En => (
                "Fast trading is off",
                "Press again: MT5 restarts",
                "MT5 is not running the fast trading EA (or runs an older one), so placing and \
                 closing many trades goes one by one and can be slower. Press to turn it on: \
                 MT5 restarts for a few seconds.",
            ),
        };
        let words = match (self.desk.fast_asking, narrow) {
            (true, _) => again,
            (false, true) => "",
            (false, false) => short,
        };
        note.set_text(cx, words);
        note.set_tooltip(cx, tip);
    }

    /// The note's presses: the second turns the EA on.
    pub(in crate::app) fn press_fast_note(&mut self, cx: &mut Cx, bearer: Option<String>) {
        if self.desk.fast_asking {
            self.desk.fast_asking = false;
            self.trading.enable_fast(cx, bearer);
            let words = match self.locale {
                Locale::Vi => "Đang khởi động lại MT5 với EA giao dịch nhanh…",
                Locale::En => "Restarting MT5 with the fast trading EA…",
            };
            self.notify(cx, words);
        } else {
            self.desk.fast_asking = true;
        }
    }

    /// The menu on the positions and orders tabs, and the button that confirms what it picked.
    /// With the panel folded the bar stays, and the menu offers every sweep there, so a quick
    /// close or cancel never needs the panel opened first.
    pub(in crate::app) fn show_sweep(&mut self, cx: &mut Cx, lists: bool, narrow: bool) {
        let locale = self.locale;
        let text = |message| locale.text(message);
        let tab = self.panels.bottom_tab;
        let folded = !self.panels.bottom_open;
        let on_tab = folded || lists && matches!(tab, BottomTab::Positions | BottomTab::Orders);
        let wanted: &[Sweep] = match (folded, tab) {
            (true, _) => &Sweep::EVERY,
            (false, BottomTab::Orders) => &Sweep::EVERY[3..],
            (false, _) => &Sweep::EVERY[..3],
        };
        let counts: Vec<(Sweep, usize)> = wanted
            .iter()
            .map(|one| (*one, self.trading.sweep_tickets(*one).len()))
            .collect();
        let shown = on_tab && counts.iter().any(|(_, count)| *count > 0);
        if self.desk.sweeping.is_some_and(|one| {
            !shown || !wanted.contains(&one) || counts.iter().all(|(s, c)| *s != one || *c == 0)
        }) {
            self.desk.sweeping = None;
        }
        let entries = counts
            .iter()
            .map(|(sweep, count)| {
                MenuEntry::Row(MenuItem {
                    hint: count.to_string(),
                    faint: *count == 0,
                    ..MenuItem::new(
                        sweep_id(*sweep),
                        sweep_icon(*sweep),
                        text(sweep_message(*sweep)),
                    )
                })
            })
            .collect();
        self.ui
            .zt_menu(cx, ids!(bottom_sweep.menu))
            .set_entries(cx, entries);
        // Many phone traders close in bulk: the button keeps its word there too.
        let words = match (if folded { None } else { Some(tab) }, self.locale, narrow) {
            (None, Locale::Vi, true) => "Đóng",
            (None, Locale::Vi, false) => "Đóng / Huỷ",
            (None, Locale::En, true) => "Close",
            (None, Locale::En, false) => "Close / Cancel",
            (Some(BottomTab::Orders), Locale::Vi, true) => "Huỷ",
            (Some(BottomTab::Orders), Locale::Vi, false) => "Huỷ lệnh",
            (Some(BottomTab::Orders), Locale::En, _) => "Cancel",
            (_, Locale::Vi, true) => "Đóng",
            (_, Locale::Vi, false) => "Đóng lệnh",
            (_, Locale::En, _) => "Close",
        };
        let pick = self.ui.zt_button(cx, ids!(bottom_sweep.trigger_button));
        pick.set_text(cx, words);
        pick.set_tooltip(cx, text(Message::SweepMenu));
        self.show_fast_note(cx, shown, narrow);
        let waiting = self.desk.sweeping;
        self.ui
            .widget(cx, ids!(bottom_sweep))
            .set_visible(cx, shown && waiting.is_none());
        let confirm = self.ui.zt_button(cx, ids!(bottom_close_all));
        confirm.set_visible(cx, waiting.is_some());
        if let Some(sweep) = waiting {
            let count = self.trading.sweep_tickets(sweep).len();
            let label = match narrow {
                true => format!("{} ({count})", text(Message::SweepConfirm)),
                false => format!(
                    "{}: {} ({count})",
                    text(Message::SweepConfirm),
                    text(sweep_message(sweep))
                ),
            };
            confirm.set_text(cx, &label);
        }
    }
}
