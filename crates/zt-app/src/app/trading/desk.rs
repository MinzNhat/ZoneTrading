//! Trading-only state grouped out of `App`.

use super::{quick_dock, Editing};
use crate::adapters::local_store::LocalStore;
use crate::app::{ClusterSheetState, LevelSheetState, QuickTradePlace};

/// The volume each symbol was last traded or set with, like MT5 mobile.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct LotBook {
    /// The latest volume, for a symbol that has none yet.
    pub(in crate::app) last: f64,
    pub(in crate::app) by: std::collections::BTreeMap<String, f64>,
}

impl LotBook {
    /// The most symbols remembered; the store stays small.
    const MOST: usize = 200;

    /// Reads the store, also the single number older versions kept.
    pub(in crate::app) fn read(bytes: &[u8]) -> Option<Self> {
        let fine = |lots: &f64| lots.is_finite() && *lots > 0.0;
        match serde_json::from_slice::<serde_json::Value>(bytes).ok()? {
            serde_json::Value::Number(last) => Some(Self {
                last: last.as_f64().filter(fine).unwrap_or(0.0),
                by: Default::default(),
            }),
            serde_json::Value::Object(book) => Some(Self {
                last: book
                    .get("last")
                    .and_then(serde_json::Value::as_f64)
                    .filter(fine)
                    .unwrap_or(0.0),
                by: book
                    .get("by")
                    .and_then(serde_json::Value::as_object)
                    .map(|by| {
                        by.iter()
                            .filter_map(|(symbol, lots)| {
                                Some((symbol.clone(), lots.as_f64().filter(fine)?))
                            })
                            .take(Self::MOST)
                            .collect()
                    })
                    .unwrap_or_default(),
            }),
            _ => None,
        }
    }

    pub(in crate::app) fn write(&self) -> Vec<u8> {
        serde_json::json!({ "last": self.last, "by": self.by })
            .to_string()
            .into_bytes()
    }

    /// The volume for a symbol: its own, else the latest, else 0.01.
    pub(in crate::app) fn lots(&self, symbol: &str) -> f64 {
        self.by
            .get(symbol)
            .copied()
            .or((self.last > 0.0).then_some(self.last))
            .unwrap_or(0.01)
    }

    pub(in crate::app) fn remember(&mut self, symbol: &str, lots: f64) {
        self.last = lots;
        if !symbol.is_empty() {
            if !self.by.contains_key(symbol) && self.by.len() >= Self::MOST {
                return;
            }
            self.by.insert(symbol.to_string(), lots);
        }
    }
}

/// What the watchlist is worked out from.
#[derive(Clone, PartialEq)]
pub(in crate::app) struct WatchKey {
    pub(in crate::app) symbols: u64,
    pub(in crate::app) first: Vec<String>,
    pub(in crate::app) market: usize,
    pub(in crate::app) search: String,
}

pub(in crate::app) struct TradeDesk {
    /// What the form dialog is open for.
    pub(in crate::app) editing: Option<Editing>,
    /// The orders the review dialog is open for.
    pub(in crate::app) reviewing: Option<Vec<zt_core::trading::Ticket>>,
    /// A close (or cancel) from the chart's ×, waiting for the review's Confirm.
    pub(in crate::app) ending: Option<(i64, bool)>,
    /// The watchlist's search and starred symbols; the stars stay on this device.
    pub(in crate::app) watch_search: String,
    /// The market the watchlist shows; 0 is all.
    pub(in crate::app) watch_market: usize,
    /// The watchlist last worked out, with what it came from: every price tick asks for it,
    /// and working it out walks every symbol.
    pub(in crate::app) watch_cache: Option<(WatchKey, Vec<String>)>,
    /// The watchlist rows on screen when the panel was last refreshed.
    pub(in crate::app) watch_rows: (usize, usize),
    /// Connector ID currently open in the 2-column Symbol Matching view inside Accounts & MT5.
    pub(in crate::app) mapping_connector: Option<String>,
    /// A kind of positions or orders picked to close together, waiting for its confirmation.
    pub(in crate::app) sweeping: Option<crate::features::trading::Sweep>,
    /// The "fast close is off" note was pressed once: pressed again, MT5 restarts with the EA.
    pub(in crate::app) fast_asking: bool,
    /// How many trading accounts the avatar menu was last given.
    pub(in crate::app) nav_accounts: usize,
    /// User override for the MT5-mobile quick Buy/Sell bar (`None` = Top on mobile, Off on desktop).
    pub(in crate::app) quick_trade_place: Option<QuickTradePlace>,
    pub(in crate::app) quick_dock: quick_dock::QuickDock,
    pub(in crate::app) quick_drag: Option<quick_dock::QuickDrag>,
    /// Where the quick bar was pinned before it was set floating.
    pub(in crate::app) quick_last_dock: quick_dock::QuickDock,
    /// Quick Buy/Sell bar volume in lots.
    pub(in crate::app) quick_trade_lots: f64,
    pub(in crate::app) favourites: Vec<String>,
    pub(in crate::app) watch_store: LocalStore,
    /// Per-symbol weekly dismissals of the weekend Forex market-closed banner (`"SYMBOL:week_id"`).
    pub(in crate::app) closed_dismissed: Vec<String>,
    pub(in crate::app) closed_store: LocalStore,
    /// Persisted one-click trading toggle for this account/device.
    pub(in crate::app) one_click: bool,
    pub(in crate::app) one_click_store: LocalStore,
    /// Persisted lot sizes, one per symbol and the latest, so users do not have to
    /// re-enter them from 0.01 every time.
    pub(in crate::app) lot_store: LocalStore,
    pub(in crate::app) lot_book: LotBook,
    /// The symbol `quick_trade_lots` belongs to; another symbol brings its own.
    pub(in crate::app) lots_symbol: String,
    /// The deals of the history tab from and until these times, `YYYY-MM-DD HH:MM`; empty is open.
    pub(in crate::app) history_from: String,
    pub(in crate::app) history_to: String,
    /// Session-only per-pane toggle for MT5-style deal arrows on chart from the History tab.
    pub(in crate::app) history_on_chart_panes: Vec<usize>,
    /// MT5/Exness-style bottom quick-edit sheet for a tapped trade level line.
    pub(in crate::app) level_sheet: Option<LevelSheetState>,
    /// The orders of one chart cluster managed together from the bottom sheet.
    pub(in crate::app) cluster_sheet: Option<ClusterSheetState>,
    /// The cluster-sheet button waiting for its confirming second press.
    pub(in crate::app) cluster_armed: Option<u8>,
    pub(in crate::app) level_draft_partial: Option<String>,
    /// Risk disclosures accepted on this device: owner -> "server|login" -> version, date.
    pub(in crate::app) risk_store: LocalStore,
    pub(in crate::app) risk_saved: serde_json::Map<String, serde_json::Value>,
    pub(in crate::app) risk_owner: Option<String>,
    /// Focused deal marker when clicking a Journal row `(symbol, marker)`.
    pub(in crate::app) focused_journal_marker:
        Option<(String, crate::features::chart::HistoryMarker)>,
}

impl Default for TradeDesk {
    fn default() -> Self {
        Self {
            editing: Default::default(),
            reviewing: Default::default(),
            ending: Default::default(),
            watch_search: Default::default(),
            watch_market: Default::default(),
            watch_cache: None,
            watch_rows: (0, 0),
            mapping_connector: Default::default(),
            sweeping: Default::default(),
            fast_asking: Default::default(),
            nav_accounts: Default::default(),
            quick_trade_place: Default::default(),
            quick_dock: Default::default(),
            quick_drag: Default::default(),
            quick_last_dock: Default::default(),
            quick_trade_lots: 0.01,
            favourites: Default::default(),
            watch_store: LocalStore::new("watchlist"),
            closed_dismissed: Default::default(),
            closed_store: LocalStore::new("market-closed"),
            one_click: Default::default(),
            one_click_store: LocalStore::new("trade-one-click"),
            lot_store: LocalStore::new("trade-lots"),
            lot_book: Default::default(),
            lots_symbol: Default::default(),
            history_from: Default::default(),
            history_to: Default::default(),
            history_on_chart_panes: Default::default(),
            level_sheet: Default::default(),
            cluster_sheet: Default::default(),
            cluster_armed: Default::default(),
            level_draft_partial: Default::default(),
            risk_store: LocalStore::new("risk"),
            risk_saved: Default::default(),
            risk_owner: Default::default(),
            focused_journal_marker: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LotBook;

    #[test]
    fn each_symbol_keeps_its_lots() {
        // What older versions kept: one number, now the latest for every symbol.
        let old = LotBook::read(b"0.05").unwrap();
        assert_eq!(old.lots("XAUUSD"), 0.05);
        let mut book = LotBook::default();
        assert_eq!(book.lots("XAUUSD"), 0.01);
        book.remember("XAUUSD", 0.2);
        book.remember("BTCUSDT", 0.03);
        assert_eq!(book.lots("XAUUSD"), 0.2);
        assert_eq!(book.lots("BTCUSDT"), 0.03);
        // A symbol not used yet starts from the latest.
        assert_eq!(book.lots("EURUSD"), 0.03);
        let again = LotBook::read(&book.write()).unwrap();
        assert_eq!(again, book);
        assert!(LotBook::read(b"{\"last\":-1,\"by\":{\"A\":\"x\"}}")
            .unwrap()
            .by
            .is_empty());
    }
}
