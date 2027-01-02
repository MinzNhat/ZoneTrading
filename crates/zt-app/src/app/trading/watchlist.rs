//! Watchlist symbol selection, quotes, and favourites.
use crate::app::trading::desk::WatchKey;
use crate::app::App;
use zt_core::market::symbols::search;
use zt_core::market::symbols::Symbol;

use super::*;

impl App {
    pub(in crate::app) fn quote(&mut self, cx: &mut Cx) -> (Option<(f64, f64)>, usize) {
        let place = self.place(cx);
        let mut quote = (None, 2);
        if self.replay.lead.is_some()
            && (self.replay.picking || !self.replay.places.contains(&place))
        {
            return quote;
        }
        self.with_chart(cx, place, |_, chart| {
            if self.replay.lead.is_none() || chart.replay_until() == self.replay.until {
                quote = chart.quote();
                // Orders go by the chart's prices: what the axis shows, offset and all.
                // Replay fills against the candles themselves, so it keeps them as they are.
                if self.replay.lead.is_none() {
                    let offset = chart.decimals_shown().1;
                    quote.0 = quote.0.map(|(bid, ask)| (bid + offset, ask + offset));
                }
            }
        });
        quote
    }

    /// Favourites first, then the chart's and recent symbols, then every symbol; a search
    /// narrows them, like the old watchlist.
    pub(super) fn watched(&mut self, cx: &mut Cx) -> Vec<String> {
        let place = self.place(cx);
        let mut first: Vec<String> = self.desk.favourites.clone();
        let chart = self.market.symbol(place).to_string();
        for symbol in std::iter::once(&chart).chain(self.market.recent()) {
            if !first.contains(symbol) && !symbol.is_empty() {
                first.push(symbol.clone());
            }
        }
        let key = WatchKey {
            symbols: self.market.symbols_revision(),
            first,
            market: self.desk.watch_market,
            search: self.desk.watch_search.clone(),
        };
        if let Some((kept, list)) = &self.desk.watch_cache {
            if *kept == key {
                return list.clone();
            }
        }
        let Some(symbols) = self.market.symbols() else {
            return key.first;
        };
        let first = &key.first;
        let markets = watch_markets(symbols);
        let (source, tag) = match markets.get(self.desk.watch_market) {
            Some(Market::Source(key)) => (key.as_str(), None),
            Some(Market::Tag(tag)) => ("", Some(tag)),
            _ => ("", None),
        };
        let found = search(symbols, &self.desk.watch_search, source, tag, first);
        let list: Vec<String> = found
            .into_iter()
            .take(MOST_WATCHED)
            .map(|at| symbols[at].id.clone())
            .collect();
        self.desk.watch_cache = Some((key, list.clone()));
        list
    }

    /// A guest on a wide screen first sees the watchlist at the right, once the last session is
    /// known to be none.
    pub(in crate::app) fn open_guest_watchlist(&mut self, cx: &mut Cx) {
        if self.prefs.guest_watch_done || self.auth.is_restoring() {
            return;
        }
        self.prefs.guest_watch_done = true;
        let guest = self.auth.bearer().is_none() && self.auth.account().is_none();
        if guest && !self.is_narrow(cx) && !self.panels.trade_open {
            self.panels.trade_open = true;
            use crate::features::trading::TradeTicketWidgetRefExt;
            let ticket = self.ui.trade_ticket(cx, ids!(trade_ticket));
            ticket.set_side(cx, crate::features::trading::Side::Watch);
            self.refresh_replay(cx);
        }
    }

    pub(in crate::app) fn instrument(&self, id: &str) -> Option<&Symbol> {
        self.market.find(id)
    }

    pub(super) fn toggle_favourite(&mut self, cx: &mut Cx, symbol: &str) {
        match self.desk.favourites.iter().position(|one| one == symbol) {
            Some(at) => {
                self.desk.favourites.remove(at);
            }
            None => self.desk.favourites.push(symbol.to_string()),
        }
        let body = serde_json::to_vec(&self.desk.favourites).unwrap_or_default();
        self.desk.watch_store.save(cx, &body);
    }
}
