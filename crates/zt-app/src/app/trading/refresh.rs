//! Refreshing trading panels, account summary, and connector notices.
use crate::app::{App, BottomTab, QuickTradePlace};
use crate::features::{
    news::NewsPageWidgetRefExt,
    replay::ReplayBarWidgetRefExt,
    trading::{slider::LotSliderWidgetRefExt, Side, TradeTicketWidgetRefExt, Wants},
};
use crate::i18n::{Locale, Message};
use makepad_widgets::popover::PopoverWidgetRefExt;
use zt_core::trading::order_planning::Spec;
use zt_ui::components::{
    Icon, MenuEntry, MenuItem, Tone, Trailing, ZtButtonWidgetRefExt, ZtLabelWidgetRefExt,
    ZtMenuWidgetRefExt,
};

use super::*;
use crate::features::navbar::Page;
use zt_application::format::*;

impl App {
    pub(in crate::app) fn refresh_trading(&mut self, cx: &mut Cx) {
        let locale = self.locale;
        if self.page == Page::News {
            // The calendar often arrives after the page opened: hand the page the new copy.
            self.ui
                .news_page(cx, ids!(news_page))
                .show(cx, true, locale, &self.trading.news);
        }
        let text = |message| locale.text(message);
        let lists = self.panels.bottom_open && self.panels.bottom_tab != BottomTab::Replay;
        let place = self.place(cx);
        let symbol = self.market.symbol(place).to_string();
        self.follow_lots_symbol(cx, &symbol);
        let ticket = self.ui.trade_ticket(cx, ids!(trade_ticket));
        let side = ticket.side();
        let open = self.panels.trade_open;
        let watched = self.watched(cx);
        let wants = Wants {
            depth: (open && side == Side::Dom).then(|| symbol.clone()),
            ticks: if open && side == Side::Watch {
                let (start, end) = ticket.visible_side_rows(cx);
                let len = watched.len();
                let from = start.min(len);
                // No rows on screen yet: the first ones from where the list is. Counting from
                // the top could end before `from` once it is scrolled, and the slice panic.
                let to = if end > from {
                    end.min(len)
                } else {
                    (from + QUOTED).min(len)
                };
                watched[from..to].iter().take(QUOTED).cloned().collect()
            } else {
                Vec::new()
            },
            news: self.page == Page::News
                || (0..self.charts(cx).len()).any(|p| {
                    let sym = self.market.symbol(p);
                    let tf = zt_core::market::Timeframe::parse("5m").unwrap();
                    zt_application::chart_settings::Look::news_shown(
                        self.settings.settings(),
                        sym,
                        tf,
                    )
                }),
            journal: lists && self.panels.bottom_tab == BottomTab::Journal,
            active_symbol: symbol.clone(),
        };
        let mut wants = wants;
        let held = self.feed_device_paper(cx, &symbol, &mut wants.ticks);
        let bearer = self.auth.bearer();
        // Signed in, the charts show the account's positions and orders even with no panel.
        let account = bearer.is_some();
        self.trading.set_active(
            cx,
            open || lists || account || held || self.page == Page::News,
            wants,
            bearer,
        );
        let quote = self.quote(cx);
        let found = self.instrument(&symbol);
        let source = found.map(|one| one.source_name().to_string());
        let spec = found.and_then(Spec::of);
        let about = (symbol.as_str(), source.as_deref(), spec);
        let narrow = self.is_narrow(cx);
        self.show_sliding_panel(cx, 1, open);
        self.ui
            .widget(cx, ids!(trade_backdrop))
            .set_visible(cx, open && narrow);
        let gap = self.ui.widget(cx, ids!(trade_bottom_gap));
        gap.set_visible(cx, open && !narrow);
        if open && !narrow {
            let account_tab = matches!(
                self.panels.bottom_tab,
                BottomTab::Positions | BottomTab::Orders | BottomTab::History
            );
            let mut bottom_h = 35.0;
            if self.panels.bottom_open && self.panels.bottom_tab == BottomTab::Replay {
                bottom_h += 38.0;
            } else if lists {
                bottom_h += 5.0 + self.panels.bottom_height;
                if account_tab {
                    bottom_h += 30.0;
                }
            }
            if let Some(mut panel) = gap.borrow_mut::<zt_ui::components::ZtPanel>() {
                panel.set_height(bottom_h);
            }
        }
        let ticket_shown = self.is_panel_shown(1, open);
        ticket.show(cx, ticket_shown, about, quote, &self.trading, locale);
        // Update MT5-mobile full-width quick Buy/Sell + Lot bar (Top / Bottom / Off).
        let qt_mode = self.quick_trade_mode(cx);
        let toggle = self.ui.zt_button(cx, ids!(quick_trade_cycle));
        let on = qt_mode != QuickTradePlace::Off;
        // Same look as the arrangement button beside it: only the active state marks it.
        toggle.update(cx, |b| {
            b.icon = if on {
                Icon::QuickBarOn
            } else {
                Icon::QuickBarOff
            };
            b.tint = None;
        });
        toggle.set_active(cx, on);
        toggle.set_tooltip(
            cx,
            if self.locale == Locale::Vi {
                if on {
                    "Buy/Sell nhanh: Bật"
                } else {
                    "Buy/Sell nhanh: Tắt"
                }
            } else if on {
                "Quick Buy/Sell: On"
            } else {
                "Quick Buy/Sell: Off"
            },
        );
        let pane_dock = self.desk.quick_dock.detached();
        self.ui
            .widget(cx, ids!(quick_trade_top))
            .set_visible(cx, qt_mode == QuickTradePlace::Top && !pane_dock);
        self.ui
            .widget(cx, ids!(quick_trade_bottom))
            .set_visible(cx, qt_mode == QuickTradePlace::Bottom && !pane_dock);
        if qt_mode != QuickTradePlace::Off {
            let quote = self.quick_quote(cx);
            let look = zt_ui::tokens::Theme::current(cx).palette();
            let bid_s = quote.0.map_or("—".to_string(), |(b, _)| price(b, quote.1));
            let ask_s = quote.0.map_or("—".to_string(), |(_, a)| price(a, quote.1));
            let bar = self.quick_bar(cx);
            let sell_btn = bar.zt_button(cx, ids!(qt_sell));
            sell_btn.set_text(cx, &format!("{}  {bid_s}", text(Message::TradeSell)));
            sell_btn.update(cx, |b| b.tint = Some(look.down));
            let buy_btn = bar.zt_button(cx, ids!(qt_buy));
            buy_btn.set_text(cx, &format!("{}  {ask_s}", text(Message::TradeBuy)));
            buy_btn.update(cx, |b| b.tint = Some(look.up));
            self.show_quick_lots(cx, &bar);
            let pop = bar.popover(cx, ids!(qt_lot_pop));
            let pop_content = pop.content();
            pop_content
                .lot_slider(cx, ids!(qt_lot_slider))
                .set_value(cx, self.desk.quick_trade_lots);
            let entries: Vec<zt_ui::components::MenuEntry> =
                [0.01, 0.02, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0]
                    .into_iter()
                    .map(|preset| {
                        let id = LiveId::from_str(&format!("qt_lot_{preset}"));
                        let mut item = zt_ui::components::MenuItem::new(
                            id,
                            Icon::None,
                            format!("{preset:.2}"),
                        );
                        item.active = (self.desk.quick_trade_lots - preset).abs() < 1e-6;
                        zt_ui::components::MenuEntry::Row(
                            item.trailing(zt_ui::components::Trailing::Check),
                        )
                    })
                    .collect();
            pop_content
                .zt_menu(cx, ids!(qt_lot_menu))
                .set_entries(cx, entries);
        }
        self.refresh_level_sheet(cx);
        if open && side != Side::Order {
            self.fill_side(cx, side, &symbol, quote.1);
        }
        let button = self.ui.zt_button(cx, ids!(trade_open));
        button.set_active(cx, open);
        button.set_tooltip(cx, text(Message::TradeOpen));
        let replay = self.panels.bottom_open && self.panels.bottom_tab == BottomTab::Replay;
        self.ui
            .replay_bar(cx, ids!(replay_bar))
            .set_visible(cx, replay);
        for (id, tab) in BOTTOM_TABS {
            let button = self.ui.zt_button(cx, id);
            button.set_text(cx, text(tab.message()));
            button.set_active(cx, self.panels.bottom_open && self.panels.bottom_tab == tab);
        }
        self.ui
            .zt_button(cx, ids!(bottom_toggle))
            .update(cx, |one| {
                one.icon = if self.panels.bottom_open {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronUp
                };
            });
        self.show_sliding_panel(cx, 2, lists);
        if lists {
            self.fill_table(cx, &symbol, quote.1);
        }
        self.fill_account(cx, lists);
        self.fill_levels(cx);
        self.ui.redraw(cx);
    }

    /// The account line under the bottom tabs, the mode menu and the positions' total.
    pub(super) fn fill_account(&mut self, cx: &mut Cx, lists: bool) {
        let locale = self.locale;
        let text = |message| locale.text(message);
        let snapshot = self.trading.snapshot.as_ref();
        let account_tab = matches!(
            self.panels.bottom_tab,
            BottomTab::Positions | BottomTab::Orders | BottomTab::History
        );
        self.ui
            .widget(cx, ids!(bottom_account))
            .set_visible(cx, lists && account_tab);
        let currency = snapshot.map_or("", |one| one.account.currency.as_str());
        for (id, name, value) in [
            (
                ids!(acc_balance),
                Message::TradeBalance,
                snapshot.map(|one| one.account.balance),
            ),
            (
                ids!(acc_equity),
                Message::TradeEquity,
                snapshot.map(|one| one.account.equity),
            ),
            (
                ids!(acc_free),
                Message::TradeFreeMargin,
                snapshot.map(|one| one.account.free_margin),
            ),
        ] {
            let row = self.ui.widget(cx, id);
            row.zt_label(cx, ids!(name)).set_text(cx, text(name));
            let value = value.map_or("—".to_string(), grouped);
            row.zt_label(cx, ids!(value)).set_text(cx, &value);
            let unit = if id == ids!(acc_balance) {
                currency
            } else {
                ""
            };
            row.zt_label(cx, ids!(unit)).set_text(cx, unit);
        }
        let connected = snapshot.is_some();
        let dot = self.ui.zt_label(cx, ids!(acc_dot));
        dot.set_tone(
            cx,
            if connected {
                Tone::Positive
            } else {
                Tone::Warning
            },
        );
        let state = if connected {
            Message::TradeConnected
        } else {
            Message::TradeDisconnected
        };
        self.ui
            .zt_label(cx, ids!(acc_state))
            .set_text(cx, text(state));
        self.ui
            .zt_button(cx, ids!(acc_refresh))
            .set_tooltip(cx, text(Message::TradeRefresh));
        // Paper or live, like the old select.
        let entries = self
            .trade_account_choices()
            .into_iter()
            .map(|(id, label, active)| {
                MenuEntry::Row(MenuItem {
                    active,
                    ..MenuItem::new(id, Icon::None, label).trailing(Trailing::Check)
                })
            })
            .collect();
        let live = snapshot.is_some_and(|one| one.mode == "live");
        let selected_mt5 = self.trading.target_instance.as_deref();
        let all_accounts = self.trading.all_trade_accounts();
        self.ui
            .zt_menu(cx, ids!(bottom_mode.menu))
            .set_entries(cx, entries);
        let narrow = self.is_narrow(cx);
        if self.panels.bottom_tab == BottomTab::News {
            self.panels.bottom_tab = BottomTab::Positions;
        }
        let mode_label = if self.trading.is_replay() {
            text(Message::Replay).to_string()
        } else if let Some(inst_id) = selected_mt5 {
            all_accounts
                .iter()
                .find(|a| a.instance_id == inst_id)
                .map(|a| a.name.clone())
                .unwrap_or_else(|| text(Message::TradeLiveMt5).to_string())
        } else if live {
            if narrow {
                "MT5".to_string()
            } else {
                text(Message::TradeLiveMt5).to_string()
            }
        } else if narrow {
            match self.locale {
                Locale::Vi => "Giả lập".to_string(),
                Locale::En => "Paper".to_string(),
            }
        } else {
            text(Message::TradePaper).to_string()
        };
        self.ui
            .zt_button(cx, ids!(bottom_mode.trigger_button))
            .set_text(cx, &mode_label);
        // A phone chooses the account from the avatar, so its narrow bar keeps the room for
        // the close and cancel menu that people reach for most there.
        let wide = !self.is_narrow(cx);
        self.ui.widget(cx, ids!(bottom_mode)).set_visible(cx, wide);
        // The open positions' total and closing them all.
        let positions = snapshot.map_or(0, |one| one.positions.len());
        let shown = lists && self.panels.bottom_tab == BottomTab::Positions && positions > 0;
        let total: f64 = snapshot.map_or(0.0, |one| one.positions.iter().map(|p| p.profit).sum());
        let pnl = self.ui.zt_label(cx, ids!(bottom_pnl));
        pnl.set_text(
            cx,
            &format!("{} {}", text(Message::TradeTotalPnl), money_signed(total)),
        );
        pnl.set_tone(
            cx,
            if total < 0.0 {
                Tone::Error
            } else {
                Tone::Positive
            },
        );
        // Folded, the bar still tells the open total.
        let folded_total = !self.panels.bottom_open && positions > 0;
        self.ui
            .widget(cx, ids!(bottom_pnl))
            .set_visible(cx, (shown || folded_total) && !narrow);
        let show_hist_btn = self.ui.zt_button(cx, ids!(bottom_show_history));
        show_hist_btn.set_visible(cx, lists && self.panels.bottom_tab == BottomTab::History);
        let active_place = self.place(cx);
        let hist_on = self.desk.history_on_chart_panes.contains(&active_place);
        show_hist_btn.set_active(cx, hist_on);
        let multi = self.charts(cx).len() > 1;
        let hist_lbl = match (self.locale, multi) {
            (Locale::Vi, true) => format!("Hiện trên chart #{}", active_place + 1),
            (Locale::Vi, false) => "Hiện trên chart".to_string(),
            (Locale::En, true) => format!("Show on chart #{}", active_place + 1),
            (Locale::En, false) => "Show on chart".to_string(),
        };
        show_hist_btn.set_text(cx, if narrow { "" } else { &hist_lbl });
        show_hist_btn.set_tooltip(cx, &hist_lbl);
        // Compact icon-only bottom tabs on narrow/mobile screens so all 7 tabs fit cleanly
        // without overlapping the account mode selector.
        let orders = snapshot.map_or(0, |one| one.orders.len());
        for (id, tab) in BOTTOM_TABS {
            let count = match tab {
                BottomTab::Positions => positions,
                BottomTab::Orders => orders,
                _ => 0,
            };
            let full = text(tab.message());
            // On a phone the total P&L hides, so the positions tab carries it: the count, then
            // the signed total in green or red.
            let with_pnl = narrow && tab == BottomTab::Positions && positions > 0;
            let label = if with_pnl {
                format!("{count} {}", money_signed(total))
            } else if narrow {
                if count > 0 {
                    count.to_string()
                } else {
                    String::new()
                }
            } else if count > 0 {
                format!("{full}  {count}")
            } else {
                full.to_string()
            };
            let btn = self.ui.zt_button(cx, id);
            btn.set_text(cx, &label);
            btn.set_tooltip(cx, full);
            btn.update(cx, |b| {
                // On a phone a tab with only its icon is as wide as it is tall (26): square.
                b.padding_x = match (narrow, label.is_empty()) {
                    (true, true) => 6.0,
                    (true, false) => 7.0,
                    _ => 8.0,
                };
                b.gap = if narrow { 3.0 } else { 5.0 };
                if tab == BottomTab::Positions {
                    b.tone = match (with_pnl, total < 0.0) {
                        (false, _) => Tone::Muted,
                        (true, true) => Tone::Error,
                        (true, false) => Tone::Positive,
                    };
                }
            });
        }
        self.show_sweep(cx, lists, narrow);
    }
}
