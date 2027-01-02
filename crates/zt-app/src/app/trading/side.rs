//! Right-side trading panel tabs (ticket, watchlist, DOM, analysis).
use crate::app::App;
use crate::features::{
    symbol_search::{source_label, tag_label},
    trading::{
        table::{Column, Row, Tint},
        ticket::TradeTicketRef,
        Side, TradeTicketWidgetRefExt,
    },
};
use crate::i18n::{Locale, Message};
use zt_application::panels::analyse;
use zt_application::panels::Signal;
use zt_application::panels::Verdict;
use zt_core::market::symbols::short_name;
use zt_core::market::symbols::source_choices;
use zt_ui::components::Tone;

use super::*;
use zt_application::format::*;

impl App {
    pub(super) fn fill_side(&mut self, cx: &mut Cx, side: Side, symbol: &str, digits: usize) {
        let locale = self.locale;
        let ticket = self.ui.trade_ticket(cx, ids!(trade_ticket));
        let card = (side == Side::Watch).then(|| self.symbol_card(cx, symbol, digits));
        ticket.show_card(cx, card);
        if side != Side::Dom {
            ticket.centre_side(cx, None, 0.0);
        }
        match side {
            Side::Watch => self.fill_side_watch(cx, &ticket, locale, symbol, digits),
            Side::Dom => self.fill_side_dom(cx, &ticket, locale, symbol, digits),
            Side::Analysis => self.fill_side_analysis(cx, &ticket, locale, symbol),
            Side::Order => {}
        }
    }

    /// The logo of a symbol by its key, else the mark drawn in its place and its colour.
    fn symbol_badge(&self, one: &str) -> (String, String, Option<zt_ui::tokens::Rgba>) {
        let found = self.instrument(one);
        let source_id = found
            .map(|one| one.source.as_str())
            .unwrap_or_else(|| zt_core::market::symbols::source_of(one));
        let sym_name = found
            .map(|one| one.name.as_str())
            .unwrap_or_else(|| short_name(one));
        let logo_source = if found.is_some_and(|one| one.is_vn_stock()) {
            zt_core::market::symbols::VN_STOCK
        } else {
            found
                .and_then(|one| one.server.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(source_id)
        };
        let (mark, mark_tint) =
            if let Some((m, c)) = zt_core::market::symbols::symbol_mark(sym_name) {
                (m.to_string(), Some(zt_ui::tokens::rgb(c)))
            } else {
                let brand = found
                    .and_then(|one| one.server.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| found.map_or("", |one| one.source_name()));
                let (m, c) = zt_core::market::symbols::broker_mark(source_id, brand);
                (m, Some(zt_ui::tokens::rgb(c)))
            };
        (format!("{logo_source}|{sym_name}"), mark, mark_tint)
    }

    /// What the watchlist tells about the chart's symbol: its daily candles are asked for once.
    fn symbol_card(
        &mut self,
        cx: &mut Cx,
        symbol: &str,
        digits: usize,
    ) -> crate::features::trading::symbol_card::Card {
        use crate::features::trading::symbol_card::{periods, Card};
        let daily_tf = zt_core::market::Timeframe::parse("1d");
        if let Some(tf) = daily_tf {
            self.market
                .fetch_analysis_candles(cx, symbol, tf, 400, false);
        }
        let daily = daily_tf
            .and_then(|tf| self.market.side(symbol, tf))
            .unwrap_or(&[]);
        let tick = self.trading.ticks.get(symbol).map(|one| one.bid);
        let last = tick
            .filter(|one| *one > 0.0)
            .or_else(|| daily.last().map(|one| one.close))
            .unwrap_or(0.0);
        let found = self.instrument(symbol);
        let digits = found
            .and_then(|one| one.digits)
            .map_or(digits, |one| one as usize);
        let before = daily.len().checked_sub(2).map(|at| daily[at].close);
        let change = before.filter(|one| *one > 0.0 && last > 0.0).map(|before| {
            let moved = last - before;
            let text = format!("{moved:+.digits$} ({:+.2}%)", moved / before * 100.0);
            (text, moved >= 0.0)
        });
        let (logo_key, mark, mark_tint) = self.symbol_badge(symbol);
        Card {
            name: found.map_or_else(|| short_name(symbol).to_string(), |one| one.name.clone()),
            about: found
                .and_then(|one| one.display_name.clone())
                .unwrap_or_default(),
            source: found.map_or(String::new(), |one| one.source_name().to_string()),
            logo_key,
            mark,
            mark_tint,
            price: if last > 0.0 {
                trim(price(last, digits))
            } else {
                "—".into()
            },
            change,
            periods: periods(daily, last),
            performance: self.locale.text(Message::SymbolPerformance).to_string(),
        }
    }

    /// Populates the right-side Watchlist tab.
    fn fill_side_watch(
        &mut self,
        cx: &mut Cx,
        ticket: &TradeTicketRef,
        locale: Locale,
        symbol: &str,
        digits: usize,
    ) {
        let text = |message| locale.text(message);
        let total = self.market.symbols().map_or(0, |all| all.len());
        let rows = self
            .watched(cx)
            .iter()
            .map(|one| {
                let tick = self.trading.ticks.get(one).copied();
                let found = self.instrument(one);
                let digits = match found.and_then(|one| one.digits) {
                    Some(digits) => digits as usize,
                    None if one == symbol => digits,
                    None => 5,
                };
                let about = found
                    .and_then(|one| one.display_name.clone())
                    .unwrap_or_else(|| {
                        found.map_or(String::new(), |one| one.source_name().to_string())
                    });
                let quote = |value: Option<f64>| match value.filter(|one| *one > 0.0) {
                    Some(value) => trim(price(value, digits)),
                    None => "—".into(),
                };
                let (logo_key, mark, mark_tint) = self.symbol_badge(one);
                Row {
                    cells: vec![
                        (short_name(one).to_string(), Tint::Plain),
                        (quote(tick.map(|one| one.bid)), Tint::Up),
                    ],
                    under: vec![
                        (about, Tint::Muted),
                        (quote(tick.map(|one| one.ask)), Tint::Down),
                    ],
                    star: Some(self.desk.favourites.contains(one)),
                    logo_key,
                    mark,
                    mark_tint,
                    ..Default::default()
                }
            })
            .collect();
        let columns = vec![
            column(locale, Message::TradeSymbol, 1.6, false),
            Column {
                title: format!("{} / {}", text(Message::Bid), text(Message::Ask)),
                weight: 1.0,
                right: true,
            },
        ];
        let count = total.to_string();
        let title = (text(Message::Watchlist), count.as_str());
        let all = self.market.symbols().unwrap_or_default();
        let labels: Vec<String> = watch_markets(all)
            .iter()
            .map(|one| match one {
                Market::All => text(Message::WatchAllMarkets).to_string(),
                Market::Source(key) => {
                    let found = source_choices(all).into_iter().find(|one| one.key == *key);
                    found.map_or(key.clone(), |one| {
                        source_label(&one.source, &one.label, locale)
                    })
                }
                Market::Tag(tag) => tag_label(tag, locale),
            })
            .collect();
        let chosen = self.desk.watch_market.min(labels.len().saturating_sub(1));
        let markets = Some((labels.as_slice(), chosen));
        let table = (columns, rows, text(Message::NoData));
        ticket.show_side(cx, title, "", markets, table);
    }

    /// Populates the right-side Depth of Market (DOM) tab.
    fn fill_side_dom(
        &mut self,
        cx: &mut Cx,
        ticket: &TradeTicketRef,
        locale: Locale,
        symbol: &str,
        digits: usize,
    ) {
        let text = |message| locale.text(message);
        let levels = &self.trading.depth;
        let asks: Vec<_> = levels.iter().filter(|one| one.ask).collect();
        let bids: Vec<_> = levels.iter().filter(|one| !one.ask).collect();
        let asks = &asks[asks.len().saturating_sub(DEPTH_ROWS)..];
        let bids = &bids[..bids.len().min(DEPTH_ROWS)];
        let max_vol = asks
            .iter()
            .chain(bids.iter())
            .map(|one| one.volume)
            .fold(0.0_f64, f64::max)
            .max(1.0);
        let rows = asks
            .iter()
            .chain(bids.iter())
            .map(|one| {
                let frac = (one.volume / max_vol).clamp(0.0, 1.0);
                let (bid_txt, ask_txt, bars) = if one.ask {
                    (String::new(), format!("{}", one.volume), (0.0, frac))
                } else {
                    (format!("{}", one.volume), String::new(), (frac, 0.0))
                };
                Row {
                    cells: vec![
                        (bid_txt, Tint::Up),
                        (price(one.price, digits), Tint::Plain),
                        (ask_txt, Tint::Down),
                    ],
                    dom_bars: Some(bars),
                    ..Default::default()
                }
            })
            .collect();
        let ask_rows = asks.len();
        let has_book = !asks.is_empty() || !bids.is_empty();
        let best_bid = bids.first().map(|one| one.price);
        let best_ask = asks.last().map(|one| one.price);
        let spread = best_ask.zip(best_bid).map(|(ask, bid)| ask - bid);
        let detail = match spread {
            Some(spread) => format!("{} {}", text(Message::Spread), price(spread, digits)),
            None => String::new(),
        };
        let columns = vec![
            column(locale, Message::Bid, 1.0, true),
            column(locale, Message::Price, 1.1, false),
            column(locale, Message::Ask, 1.0, false),
        ];
        let empty = text(Message::NoDepth);
        let title = (text(Message::Depth), short_name(symbol));
        let quote = self.quote(cx).0;
        let bid_s = best_bid
            .or_else(|| quote.map(|q| q.0))
            .map_or("—".to_string(), |v| price(v, digits));
        let ask_s = best_ask
            .or_else(|| quote.map(|q| q.1))
            .map_or("—".to_string(), |v| price(v, digits));
        let footer = Some((
            text(Message::Bid),
            bid_s.as_str(),
            text(Message::Ask),
            ask_s.as_str(),
        ));
        ticket.show_side_rich(
            cx,
            title,
            Tone::Muted,
            &detail,
            None,
            footer,
            (columns, rows, empty),
        );
        // Opens on where the asks meet the bids; the person's scrolling is left alone after.
        if has_book {
            let line = crate::features::trading::table::line_after(ask_rows);
            ticket.centre_side(cx, Some(symbol), line);
        }
    }

    /// Populates the right-side Technical Analysis tab and meter.
    fn fill_side_analysis(
        &mut self,
        cx: &mut Cx,
        ticket: &TradeTicketRef,
        locale: Locale,
        symbol: &str,
    ) {
        let text = |message| locale.text(message);
        let place = self.place(cx);
        let mut found = None;
        self.with_chart(cx, place, |_, chart| found = Some(analyse(chart.candles())));
        let Some(found) = found else {
            return;
        };
        let signal = |one: Option<Signal>| match one {
            Some(Signal::Buy) => (text(Message::TradeBuy).to_string(), Tint::Up),
            Some(Signal::Sell) => (text(Message::TradeSell).to_string(), Tint::Down),
            Some(Signal::Neutral) => (text(Message::Neutral).to_string(), Tint::Muted),
            None => ("—".into(), Tint::Muted),
        };
        let mut rows = Vec::new();
        let group_counts = |items: &[zt_application::panels::Reading]| {
            let sell = items
                .iter()
                .filter(|r| r.signal == Some(Signal::Sell))
                .count();
            let neut = items
                .iter()
                .filter(|r| r.signal == Some(Signal::Neutral))
                .count();
            let buy = items
                .iter()
                .filter(|r| r.signal == Some(Signal::Buy))
                .count();
            format!(
                "{} {sell} · {} {neut} · {} {buy}",
                text(Message::TradeSell),
                text(Message::Neutral),
                text(Message::TradeBuy),
            )
        };
        if !found.oscillators.is_empty() {
            rows.push(Row {
                cells: vec![(
                    format!("OSCILLATORS  ·  {}", group_counts(&found.oscillators)),
                    Tint::Muted,
                )],
                section_header: true,
                ..Default::default()
            });
            for one in &found.oscillators {
                rows.push(Row {
                    cells: vec![
                        (one.name.clone(), Tint::Plain),
                        (
                            one.value.map_or("—".into(), |v| format!("{v:.2}")),
                            Tint::Plain,
                        ),
                        signal(one.signal),
                    ],
                    badge_col: Some(2),
                    bold_tints: true,
                    ..Default::default()
                });
            }
        }
        if !found.averages.is_empty() {
            rows.push(Row {
                cells: vec![(
                    format!("MOVING AVERAGES  ·  {}", group_counts(&found.averages)),
                    Tint::Muted,
                )],
                section_header: true,
                ..Default::default()
            });
            for one in &found.averages {
                rows.push(Row {
                    cells: vec![
                        (one.name.clone(), Tint::Plain),
                        (
                            one.value.map_or("—".into(), |v| format!("{v:.2}")),
                            Tint::Plain,
                        ),
                        signal(one.signal),
                    ],
                    badge_col: Some(2),
                    bold_tints: true,
                    ..Default::default()
                });
            }
        }
        let (verdict, verdict_tone) = match found.verdict {
            Verdict::NoData => (Message::NoData, Tone::Muted),
            Verdict::StrongBuy => (Message::StrongBuy, Tone::Positive),
            Verdict::Buy => (Message::TradeBuy, Tone::Positive),
            Verdict::Neutral => (Message::Neutral, Tone::Muted),
            Verdict::Sell => (Message::TradeSell, Tone::Error),
            Verdict::StrongSell => (Message::StrongSell, Tone::Error),
        };
        let detail = format!(
            "{} {} · {} {} · {} {}",
            text(Message::TradeBuy),
            found.buy,
            text(Message::Neutral),
            found.neutral,
            text(Message::TradeSell),
            found.sell
        );
        let columns = vec![
            column(locale, Message::Indicator, 1.6, false),
            column(locale, Message::Value, 0.9, true),
            column(locale, Message::Action, 0.9, true),
        ];
        let title = (short_name(symbol), text(verdict));
        ticket.show_side_rich(
            cx,
            title,
            verdict_tone,
            &detail,
            None,
            None,
            (columns, rows, ""),
        );
        ticket.set_analysis_meter(cx, found.sell, found.neutral, found.buy);
    }
}
