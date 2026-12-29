//! The right panel's tabs and the bottom panel's trading tabs, joined to the rest of the window.
use super::BottomTab;
use crate::features::trading::table::{Button, Column};
use crate::i18n::{Locale, Message};
use makepad_widgets::*;
use zt_core::market::symbols::source_choices;
use zt_core::market::symbols::tag_choices;
use zt_core::market::symbols::Symbol;
use zt_core::market::symbols::Tag;
use zt_ui::components::Icon;

mod accounts;
mod actions;
mod cluster_sheet;
pub(super) mod desk;
mod format;
mod history;
mod level_sheet;
mod levels;
mod paper;
pub(super) mod quick_dock;
mod refresh;
mod review;
mod risk;
mod side;
mod sweep;
mod table;
mod telegram;
mod watchlist;

/// What the form dialog edits.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Editing {
    Position(i64),
    Order(i64),
    PartialClose(i64),
    JournalEdit(String),
    SymbolMatch,
    Telegram,
}

/// What the watchlist's market list narrows to.
enum Market {
    All,
    Source(String),
    Tag(Tag),
}

/// All markets, then every source, then the kinds traded, as the old list had them.
fn watch_markets(symbols: &[Symbol]) -> Vec<Market> {
    let mut markets = vec![Market::All];
    let sources = source_choices(symbols);
    if sources.len() > 1 {
        markets.extend(sources.into_iter().map(|one| Market::Source(one.key)));
    }
    let tags = tag_choices(symbols, "")
        .into_iter()
        .map(|(tag, _)| Market::Tag(tag));
    markets.extend(tags);
    markets
}

/// Watchlist rows shown at most; a search narrows them.
const MOST_WATCHED: usize = 80;
/// Rows of the watchlist whose quotes are kept fresh, from the top.
const QUOTED: usize = 12;
/// Order book levels shown on each side of the spread.
const DEPTH_ROWS: usize = 20;

fn column(locale: Locale, message: Message, weight: f64, right: bool) -> Column {
    Column {
        title: locale.text(message).to_string(),
        weight,
        right,
    }
}

fn button(locale: Locale, icon: Icon, message: Message, danger: bool) -> Button {
    Button {
        icon,
        tip: locale.text(message).to_string(),
        danger,
    }
}

pub(super) const BOTTOM_TABS: [(&[LiveId], BottomTab); 6] = [
    (ids!(bottom_positions), BottomTab::Positions),
    (ids!(bottom_orders), BottomTab::Orders),
    (ids!(bottom_history), BottomTab::History),
    (ids!(bottom_journal), BottomTab::Journal),
    (ids!(bottom_replay), BottomTab::Replay),
    (ids!(bottom_stats), BottomTab::Stats),
];

impl BottomTab {
    fn message(self) -> Message {
        match self {
            BottomTab::Positions => Message::TradePositions,
            BottomTab::Orders => Message::TradeOrders,
            BottomTab::History => Message::TradeHistory,
            BottomTab::Journal => Message::Journal,
            BottomTab::News => Message::News,
            BottomTab::Replay => Message::Replay,
            BottomTab::Stats => Message::Statistics,
        }
    }
}
