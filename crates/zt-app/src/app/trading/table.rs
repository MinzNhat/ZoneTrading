//! Bottom trading panel table rendering (positions, orders, history, journal, statistics).
use crate::app::{App, BottomTab};
use crate::features::trading::table::{Column, Row, Tint, TradeTableWidgetRefExt};
use crate::i18n::{Locale, Message};
use zt_application::panels::stats;
use zt_core::market::symbols::short_name;
use zt_core::trading::order_planning::Spec;
use zt_core::trading::Snapshot;
use zt_ui::components::Icon;

use super::{format::profit, *};
use zt_application::format::*;

impl App {
    pub(super) fn fill_table(&mut self, cx: &mut Cx, symbol: &str, digits: usize) {
        self.fill_history_filter(cx);
        let locale = self.locale;
        let text = |message| locale.text(message).to_string();
        let snapshot = self.trading.snapshot.clone().unwrap_or_default();
        let narrow = self.is_narrow(cx);
        let live_quote = self.quote(cx).0;
        let (columns, rows, empty): (Vec<Column>, Vec<Row>, Message) = match self.panels.bottom_tab
        {
            BottomTab::Positions | BottomTab::News => {
                self.table_positions(&snapshot, symbol, live_quote, digits, narrow)
            }
            BottomTab::Orders => self.table_orders(&snapshot, digits, narrow),
            BottomTab::History => self.table_history(digits, narrow),
            BottomTab::Journal => self.table_journal(digits, narrow),
            BottomTab::Stats => self.table_stats(&snapshot),
            BottomTab::Replay => return,
        };
        let empty = text(empty);
        let table = self.ui.trade_table(cx, ids!(trade_table));
        table.set_rows(cx, columns, rows, &empty);
    }

    /// Builds columns and rows for the bottom Positions tab.
    fn table_positions(
        &self,
        snapshot: &Snapshot,
        symbol: &str,
        live_quote: Option<(f64, f64)>,
        digits: usize,
        narrow: bool,
    ) -> (Vec<Column>, Vec<Row>, Message) {
        let locale = self.locale;
        let text = |message| locale.text(message).to_string();
        let col = |message, weight, right| column(locale, message, weight, right);
        let side = |long: bool| match long {
            true => (text(Message::TradeBuy), Tint::Up),
            false => (text(Message::TradeSell), Tint::Down),
        };
        let plain = |value: String| (value, Tint::Plain);
        let active_short = short_name(symbol);
        let active_spec = self.instrument(symbol).and_then(Spec::of);
        let buttons = vec![
            button(locale, Icon::Sliders, Message::TradeModify, false),
            button(locale, Icon::Shield, Message::TradeBreakEven, false),
            button(locale, Icon::PieChart, Message::TradeCloseHalf, false),
            button(locale, Icon::Close, Message::TradeClose, true),
        ];
        let rows = snapshot.positions.iter().map(|one| {
            let same = one.symbol == symbol || one.symbol == active_short;
            let (live_cur, live_pnl) = match (same, live_quote, active_spec) {
                (true, Some((bid, ask)), Some(spec)) if bid > 0.0 && ask > 0.0 => {
                    let px = if one.long { bid } else { ask };
                    let sign = if one.long { 1.0 } else { -1.0 };
                    let pnl = (px - one.entry) * sign * spec.value_per_price * one.quantity;
                    (px, pnl)
                }
                _ => (one.current, one.profit),
            };
            let cells = if narrow {
                vec![
                    plain(short_name(&one.symbol).to_string()),
                    side(one.long),
                    plain(format!("{:.2}", one.quantity)),
                    profit(live_pnl),
                ]
            } else {
                vec![
                    plain(short_name(&one.symbol).to_string()),
                    side(one.long),
                    plain(format!("{:.2}", one.quantity)),
                    plain(price(one.entry, digits)),
                    plain(price(live_cur, digits)),
                    plain(optional(one.stop_loss, digits)),
                    plain(optional(one.take_profit, digits)),
                    profit(live_pnl),
                    (time(&one.opened), Tint::Muted),
                ]
            };
            Row {
                cells,
                buttons: buttons.clone(),
                bold_first: true,
                bold_tints: true,
                badge_col: Some(1),
                ..Default::default()
            }
        });
        let columns = if narrow {
            vec![
                col(Message::TradeSymbol, 1.3, false),
                col(Message::TradeSide, 0.8, false),
                col(Message::TradeLots, 0.7, true),
                col(Message::TradeProfit, 1.1, true),
            ]
        } else {
            vec![
                col(Message::TradeSymbol, 1.2, false),
                col(Message::TradeSide, 0.7, false),
                col(Message::TradeLots, 0.6, true),
                col(Message::TradeEntry, 1.0, true),
                col(Message::TradeCurrent, 1.0, true),
                col(Message::TradeStopLoss, 1.0, true),
                col(Message::TradeTakeProfit, 1.0, true),
                col(Message::TradeProfit, 1.0, true),
                col(Message::TradeTime, 1.4, true),
            ]
        };
        (columns, rows.collect(), Message::TradeNoPositions)
    }

    /// Builds columns and rows for the bottom Orders tab.
    fn table_orders(
        &self,
        snapshot: &Snapshot,
        digits: usize,
        narrow: bool,
    ) -> (Vec<Column>, Vec<Row>, Message) {
        let locale = self.locale;
        let text = |message| locale.text(message).to_string();
        let col = |message, weight, right| column(locale, message, weight, right);
        let side = |long: bool| match long {
            true => (text(Message::TradeBuy), Tint::Up),
            false => (text(Message::TradeSell), Tint::Down),
        };
        let plain = |value: String| (value, Tint::Plain);
        let buttons = vec![
            button(locale, Icon::Sliders, Message::TradeModify, false),
            button(locale, Icon::Trash, Message::TradeCancel, true),
        ];
        let rows = snapshot.orders.iter().map(|one| {
            let cells = if narrow {
                vec![
                    plain(short_name(&one.symbol).to_string()),
                    side(one.buy),
                    plain(format!("{:.2}", one.quantity)),
                    plain(price(one.price, digits)),
                ]
            } else {
                vec![
                    plain(short_name(&one.symbol).to_string()),
                    side(one.buy),
                    plain(one.kind.clone()),
                    plain(format!("{:.2}", one.quantity)),
                    plain(price(one.price, digits)),
                    plain(optional(one.stop_loss, digits)),
                    plain(optional(one.take_profit, digits)),
                    (time(&one.created), Tint::Muted),
                ]
            };
            Row {
                cells,
                buttons: buttons.clone(),
                bold_first: true,
                badge_col: Some(1),
                ..Default::default()
            }
        });
        let columns = if narrow {
            vec![
                col(Message::TradeSymbol, 1.3, false),
                col(Message::TradeSide, 0.8, false),
                col(Message::TradeLots, 0.7, true),
                col(Message::TradePrice, 1.2, true),
            ]
        } else {
            vec![
                col(Message::TradeSymbol, 1.2, false),
                col(Message::TradeSide, 0.7, false),
                col(Message::TradeType, 0.7, false),
                col(Message::TradeLots, 0.6, true),
                col(Message::TradePrice, 1.0, true),
                col(Message::TradeStopLoss, 1.0, true),
                col(Message::TradeTakeProfit, 1.0, true),
                col(Message::TradeTime, 1.4, true),
            ]
        };
        (columns, rows.collect(), Message::TradeNoOrders)
    }

    /// Builds columns and rows for the bottom History tab.
    fn table_history(&self, digits: usize, narrow: bool) -> (Vec<Column>, Vec<Row>, Message) {
        let locale = self.locale;
        let text = |message| locale.text(message).to_string();
        let col = |message, weight, right| column(locale, message, weight, right);
        let side = |long: bool| match long {
            true => (text(Message::TradeBuy), Tint::Up),
            false => (text(Message::TradeSell), Tint::Down),
        };
        let plain = |value: String| (value, Tint::Plain);
        let add = vec![button(
            locale,
            Icon::BookOpen,
            Message::TradeToJournal,
            false,
        )];
        let rows = self.shown_history().into_iter().map(|one| {
            let cells = if narrow {
                vec![
                    plain(short_name(&one.symbol).to_string()),
                    side(one.long),
                    plain(format!("{:.2}", one.quantity)),
                    profit(one.profit),
                ]
            } else {
                vec![
                    plain(short_name(&one.symbol).to_string()),
                    side(one.long),
                    plain(format!("{:.2}", one.quantity)),
                    plain(price(one.entry, digits)),
                    plain(price(one.exit, digits)),
                    profit(one.profit),
                    (time(&one.closed), Tint::Muted),
                ]
            };
            Row {
                cells,
                buttons: add.clone(),
                bold_first: true,
                bold_tints: true,
                badge_col: Some(1),
                ..Default::default()
            }
        });
        let columns = if narrow {
            vec![
                col(Message::TradeSymbol, 1.3, false),
                col(Message::TradeSide, 0.8, false),
                col(Message::TradeLots, 0.7, true),
                col(Message::TradeProfit, 1.2, true),
            ]
        } else {
            vec![
                col(Message::TradeSymbol, 1.2, false),
                col(Message::TradeSide, 0.7, false),
                col(Message::TradeLots, 0.6, true),
                col(Message::TradeEntry, 1.0, true),
                col(Message::TradeExit, 1.0, true),
                col(Message::TradeProfit, 1.0, true),
                col(Message::TradeTime, 1.4, true),
            ]
        };
        (columns, rows.collect(), Message::TradeNoHistory)
    }

    /// Builds columns and rows for the bottom Journal tab.
    fn table_journal(&self, digits: usize, narrow: bool) -> (Vec<Column>, Vec<Row>, Message) {
        let locale = self.locale;
        let text = |message| locale.text(message).to_string();
        let col = |message, weight, right| column(locale, message, weight, right);
        let side = |long: bool| match long {
            true => (text(Message::TradeBuy), Tint::Up),
            false => (text(Message::TradeSell), Tint::Down),
        };
        let plain = |value: String| (value, Tint::Plain);
        let actions_btns = vec![
            button(locale, Icon::Pencil, Message::TradeModify, false),
            button(locale, Icon::Trash, Message::Delete, true),
        ];
        let rows = self.trading.journal.iter().map(|one| {
            let mut note_parts = Vec::new();
            if !one.emotion.is_empty() {
                note_parts.push(format!("[{}]", one.emotion));
            }
            if !one.tags.is_empty() {
                note_parts.push(
                    one.tags
                        .iter()
                        .map(|t| format!("#{t}"))
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
            if !one.notes.is_empty() {
                note_parts.push(one.notes.clone());
            }
            let summary = note_parts.join(" · ");
            // A phone keeps what tells the notes apart; the editor shows the rest.
            let (cells, badge) = if narrow {
                (
                    vec![
                        plain(short_name(&one.symbol).to_string()),
                        side(one.side == "BUY"),
                        profit(one.profit),
                        (summary, Tint::Muted),
                    ],
                    1,
                )
            } else {
                (
                    vec![
                        (time(&one.created), Tint::Muted),
                        plain(short_name(&one.symbol).to_string()),
                        side(one.side == "BUY"),
                        plain(price(one.entry, digits)),
                        plain(price(one.exit, digits)),
                        profit(one.profit),
                        (summary, Tint::Muted),
                    ],
                    2,
                )
            };
            Row {
                cells,
                buttons: actions_btns.clone(),
                bold_tints: true,
                badge_col: Some(badge),
                ..Default::default()
            }
        });
        let columns = if narrow {
            vec![
                col(Message::TradeSymbol, 1.2, false),
                col(Message::TradeSide, 0.8, false),
                col(Message::TradeProfit, 1.0, true),
                col(Message::Notes, 1.4, false),
            ]
        } else {
            vec![
                col(Message::TradeTime, 1.3, false),
                col(Message::TradeSymbol, 1.0, false),
                col(Message::TradeSide, 0.6, false),
                col(Message::TradeEntry, 1.0, true),
                col(Message::TradeExit, 1.0, true),
                col(Message::TradeProfit, 0.9, true),
                col(Message::Notes, 2.0, false),
            ]
        };
        (columns, rows.collect(), Message::JournalEmpty)
    }

    /// Builds columns and rows for the bottom Statistics tab.
    fn table_stats(&self, snapshot: &Snapshot) -> (Vec<Column>, Vec<Row>, Message) {
        let locale = self.locale;
        let text = |message| locale.text(message).to_string();
        let col = |message, weight, right| column(locale, message, weight, right);
        let found = stats(&self.trading.history);
        let currency = snapshot.account.currency.clone();
        let money = |value: f64| format!("{value:+.2} {currency}");
        let line = |label: String, value: String, tint| Row {
            cells: vec![(label, Tint::Muted), (value, tint)],
            buttons: Vec::new(),
            bold_tints: true,
            ..Default::default()
        };
        let section = |title: &str| Row {
            cells: vec![
                (title.to_string(), Tint::Muted),
                (String::new(), Tint::Muted),
            ],
            section_header: true,
            ..Default::default()
        };
        let tint = |value: f64| profit(value).1;
        let win_tint = if found.win_rate() >= 50.0 {
            Tint::Up
        } else {
            Tint::Down
        };
        let pf_tint = match found.profit_factor() {
            Some(pf) if pf >= 1.5 => Tint::Up,
            Some(pf) if pf < 1.0 => Tint::Down,
            _ => Tint::Plain,
        };
        let expectancy = if found.trades > 0 {
            found.net / found.trades as f64
        } else {
            0.0
        };
        let rows = match found.trades {
            0 => Vec::new(),
            _ => vec![
                section(match locale {
                    Locale::Vi => "TỔNG QUAN",
                    Locale::En => "OVERVIEW",
                }),
                line(
                    text(Message::StatTrades).to_string(),
                    format!("{} ({}W / {}L)", found.trades, found.wins, found.losses),
                    Tint::Plain,
                ),
                Row {
                    cells: vec![
                        (text(Message::StatWinRate).to_string(), Tint::Muted),
                        (format!("{:.1}%", found.win_rate()), win_tint),
                    ],
                    buttons: Vec::new(),
                    bold_tints: true,
                    dom_bars: Some((
                        (found.win_rate() / 100.0).clamp(0.0, 1.0),
                        (1.0 - found.win_rate() / 100.0).clamp(0.0, 1.0),
                    )),
                    ..Default::default()
                },
                line(
                    text(Message::StatNet).to_string(),
                    money(found.net),
                    tint(found.net),
                ),
                line(
                    text(Message::StatFactor).to_string(),
                    found
                        .profit_factor()
                        .map_or("—".into(), |one| format!("{one:.2}")),
                    pf_tint,
                ),
                line(
                    match locale {
                        Locale::Vi => "Kỳ vọng / lệnh".into(),
                        Locale::En => "Expectancy / trade".into(),
                    },
                    money(expectancy),
                    tint(expectancy),
                ),
                section(match locale {
                    Locale::Vi => "LÃI / LỖ & RỦI RO",
                    Locale::En => "PROFIT, LOSS & RISK",
                }),
                line(
                    text(Message::StatAverageWin).to_string(),
                    money(found.average_win()),
                    Tint::Up,
                ),
                line(
                    text(Message::StatAverageLoss).to_string(),
                    money(found.average_loss()),
                    Tint::Down,
                ),
                line(
                    text(Message::StatLargestWin).to_string(),
                    money(found.largest_win),
                    Tint::Up,
                ),
                line(
                    text(Message::StatLargestLoss).to_string(),
                    money(found.largest_loss),
                    Tint::Down,
                ),
                line(
                    text(Message::StatDrawdown).to_string(),
                    money(-found.drawdown),
                    Tint::Down,
                ),
            ],
        };
        let columns = vec![
            col(Message::Statistics, 2.0, false),
            col(Message::Value, 1.0, true),
        ];
        (columns, rows, Message::TradeNoHistory)
    }
}
