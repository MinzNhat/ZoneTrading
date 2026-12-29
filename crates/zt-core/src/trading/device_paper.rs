//! Paper trading kept on the device, for hosts that keep no paper accounts (Cloudflare): the
//! replay broker's book, fed with live quotes instead of historical ones and saved as JSON.
//! No order ever leaves the device.
use super::{
    replay_trading::{valid_quote, Book, Command, Entry, Quote},
    Deal, Refusal, Snapshot,
};
use serde::{Deserialize, Serialize};

/// Server name the device's paper account shows.
pub const SERVER: &str = "ZoneTrading Paper";
const START_BALANCE: f64 = 100_000.0;
/// The most deals kept, newest first.
const MOST_DEALS: usize = 2_000;

/// A paper account kept on this device.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct DevicePaper {
    version: u32,
    next_id: i64,
    book: Book,
}

impl Default for DevicePaper {
    fn default() -> Self {
        let mut book = Book::default();
        book.restart(START_BALANCE);
        Self {
            version: 1,
            next_id: 0,
            book,
        }
    }
}

impl DevicePaper {
    /// An account as [`DevicePaper::write`] saved it.
    pub fn read(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    /// The account as saved.
    pub fn write(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// A live quote at `at` seconds: fills pending orders and closes stops and targets.
    /// Whether the book changed.
    pub fn tick(&mut self, quote: Quote, at: i64) -> bool {
        if !valid_quote(&quote) || !self.holds(&quote.symbol) {
            return false;
        }
        let before = self.write();
        self.book.tick(quote, at);
        self.write() != before
    }

    /// Keeps the price of a symbol without trading on it, so the next order has one.
    pub fn quote(&mut self, quote: Quote, at: i64) {
        if valid_quote(&quote) {
            if self.holds(&quote.symbol) {
                self.tick(quote, at);
            } else {
                self.book.remember(quote);
            }
        }
    }

    fn holds(&self, symbol: &str) -> bool {
        self.book.holds(symbol)
    }

    /// Runs a command at `at`, seconds since 1970.
    pub fn submit(&mut self, command: Command, at: i64) -> Result<(), Refusal> {
        if let Command::Reset = command {
            self.book.restart(START_BALANCE);
            return Ok(());
        }
        let one = Entry {
            at,
            id: self.next_id + 1,
            quote: self.book.quote_for(&command),
            command,
        };
        self.book.command(&one)?;
        self.next_id = one.id;
        self.book.history.truncate(MOST_DEALS);
        Ok(())
    }

    /// Starts again with this balance.
    pub fn reset(&mut self, balance: f64) {
        self.book.restart(balance);
    }

    /// The account, positions and orders now.
    pub fn snapshot(&self) -> Snapshot {
        let mut snapshot = self.book.snapshot();
        snapshot.account.server = SERVER.into();
        snapshot.account.company = "ZoneTrading".into();
        snapshot
    }

    /// Closed trades, newest first.
    pub fn history(&self) -> Vec<Deal> {
        self.book.history.clone()
    }

    /// The symbols with a position or a pending order: the ones that need live prices.
    pub fn symbols(&self) -> Vec<String> {
        self.book.symbols()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::trading::order_planning::Spec;
    use crate::trading::{Kind, Ticket};

    fn quote(bid: f64) -> Quote {
        Quote {
            symbol: "BTCUSDT".into(),
            bid,
            ask: bid + 1.0,
            spec: Spec {
                tick_size: 0.01,
                value_per_price: 1.0,
                min_lot: 0.001,
                lot_step: 0.001,
                max_lot: 1_000.0,
            },
        }
    }

    fn buy(stop: Option<f64>, target: Option<f64>) -> Command {
        Command::Place(Ticket {
            symbol: "BTCUSDT".into(),
            buy: true,
            kind: Kind::Market,
            lots: 0.5,
            price: None,
            stop_loss: stop,
            take_profit: target,
            targets: Vec::new(),
            group: None,
        })
    }

    #[test]
    fn trades_on_live_quotes_and_survives_saving() {
        let mut paper = DevicePaper::default();
        assert_eq!(paper.submit(buy(None, None), 10), Err(Refusal::NoPrice));
        paper.quote(quote(100.0), 10);
        paper.submit(buy(Some(90.0), Some(120.0)), 11).unwrap();
        let snapshot = paper.snapshot();
        assert_eq!(snapshot.positions.len(), 1);
        assert_eq!(snapshot.positions[0].entry, 101.0);
        assert_eq!(snapshot.account.server, SERVER);
        let mut again = DevicePaper::read(&paper.write()).unwrap();
        assert!(again.tick(quote(125.0), 20));
        assert!(again.snapshot().positions.is_empty());
        let deal = &again.history()[0];
        assert_eq!(deal.exit, 125.0);
        assert!((again.snapshot().account.balance - (START_BALANCE + 12.0)).abs() < 1e-9);
        again.submit(Command::Reset, 21).unwrap();
        assert!(again.history().is_empty());
        assert_eq!(again.snapshot().account.balance, START_BALANCE);
    }
}
