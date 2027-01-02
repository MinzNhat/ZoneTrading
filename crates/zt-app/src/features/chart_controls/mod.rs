//! What changes the open chart without its settings: the kinds of chart, the menu of the right
//! mouse button and typing an interval.
mod interval;
mod picker;

pub use interval::IntervalPromptWidgetRefExt;
pub use picker::{MenuPickerWidgetExt, MenuPickerWidgetRefExt};

use crate::i18n::{Locale, Message};
use makepad_widgets::*;
use zt_core::market::ChartKind;
use zt_core::time::time_zone;
use zt_core::time::time_zone::ZoneChoice;
use zt_ui::components::{Icon, MenuEntry, MenuItem, Trailing};

pub fn script_mod(vm: &mut ScriptVm) {
    interval::script_mod(vm);
    picker::script_mod(vm);
}

fn kind_icon(kind: ChartKind) -> Icon {
    match kind {
        ChartKind::Candles => Icon::Candles,
        ChartKind::HeikinAshi => Icon::HeikinAshi,
        ChartKind::Line => Icon::LineChart,
        ChartKind::Area => Icon::AreaChart,
        ChartKind::Bars => Icon::Bars,
        ChartKind::Bubble => Icon::ToolCircle,
        ChartKind::Footprint => Icon::Footprint,
        ChartKind::Heatmap => Icon::BarChart,
    }
}

fn kind_name(kind: ChartKind) -> Message {
    match kind {
        ChartKind::Candles => Message::KindCandles,
        ChartKind::HeikinAshi => Message::KindHeikinAshi,
        ChartKind::Line => Message::KindLine,
        ChartKind::Area => Message::KindArea,
        ChartKind::Bars => Message::KindBars,
        ChartKind::Bubble => Message::KindBubble,
        ChartKind::Footprint => Message::KindFootprint,
        ChartKind::Heatmap => Message::KindHeatmap,
    }
}

fn kind_entries(open: ChartKind, footprint: bool, locale: Locale) -> Vec<MenuEntry> {
    let row = |kind: ChartKind| {
        let name = locale.text(kind_name(kind));
        let mut item = MenuItem::new(LiveId::from_str(kind.as_str()), kind_icon(kind), name)
            .trailing(Trailing::Check);
        item.active = kind == open;
        item.hint = match kind {
            ChartKind::Candles => "C",
            ChartKind::Line => "L",
            _ => "",
        }
        .to_string();
        MenuEntry::Row(item)
    };
    ChartKind::ALL
        .into_iter()
        .filter(|kind| {
            footprint || !matches!(kind, ChartKind::Footprint | ChartKind::Heatmap) || *kind == open
        })
        .map(row)
        .collect()
}

fn picked_kind(id: LiveId) -> Option<ChartKind> {
    let mut all = ChartKind::ALL.into_iter();
    all.find(|kind| LiveId::from_str(kind.as_str()) == id)
}

fn zones() -> impl Iterator<Item = ZoneChoice> {
    let cities = time_zone::cities(Cx::time_now() as i64);
    let fixed = time_zone::fixed_offsets();
    time_zone::utc_choice()
        .into_iter()
        .chain(cities)
        .chain(fixed)
}

/// Every time zone a chart can show.
pub fn zone_entries(open: &str, locale: Locale) -> Vec<MenuEntry> {
    let row = |choice: ZoneChoice| {
        let mut item = MenuItem::new(LiveId::from_str(&choice.id), Icon::None, choice.label);
        item.active = choice.id == open;
        MenuEntry::Row(item.trailing(Trailing::Check))
    };
    let heading = |message| MenuEntry::Heading(locale.text(message).to_string());
    let cities = time_zone::cities(Cx::time_now() as i64);
    let mut entries: Vec<MenuEntry> = time_zone::utc_choice().into_iter().map(row).collect();
    entries.push(heading(Message::ZoneCities));
    entries.extend(cities.into_iter().map(row));
    entries.push(heading(Message::ZoneFixed));
    entries.extend(time_zone::fixed_offsets().into_iter().map(row));
    entries
}

pub fn picked_zone(picked: LiveId) -> Option<String> {
    let found = zones().find(|choice| LiveId::from_str(&choice.id) == picked);
    found.map(|choice| choice.id)
}

pub fn zone_label(zone: &str) -> String {
    let found = zones().find(|choice| choice.id == zone);
    found.map_or(zone.to_string(), |choice| choice.label)
}

/// The menu at the pointer. Over the axes there is no price to copy.
/// The chart's menu at a price; `above` says whether that price is over the market, which
/// decides the pending orders offered there (limit against it, stop with it).
/// `compact` is the "+" of the price axis: only the alert and the orders.
pub fn chart_entries(
    price: Option<&str>,
    above: Option<bool>,
    compact: bool,
    drawings: usize,
    prices_set: bool,
    locale: Locale,
) -> Vec<MenuEntry> {
    let row = |id, icon, label: String| MenuEntry::Row(MenuItem::new(id, icon, label));
    let text = |message| locale.text(message).to_string();
    let mut entries = Vec::new();
    if !compact {
        entries.push(row(live_id!(reset), Icon::Undo, text(Message::ResetView)));
        if prices_set {
            entries.push(row(
                live_id!(fit_prices),
                Icon::ArrowUpDown,
                text(Message::FitPrices),
            ));
        }
        entries.push(row(
            live_id!(go_to_date),
            Icon::CalendarDays,
            text(Message::GoToDate),
        ));
    }
    if let Some(price) = price {
        let label = text(Message::CopyPrice).replace("{}", price);
        if !compact {
            entries.push(MenuEntry::Separator);
            entries.push(row(live_id!(copy), Icon::Copy, label));
        }
        let alert = text(Message::AlertAt).replace("{}", price);
        entries.push(row(live_id!(alert_here), Icon::Bell, alert));
        if let Some(above) = above {
            let order = |buy, kind| {
                let side = text(if buy {
                    Message::TradeBuy
                } else {
                    Message::TradeSell
                });
                format!("{side} {} @ {price}", text(kind))
            };
            let (first, second) = match above {
                true => (
                    (live_id!(sell_limit), order(false, Message::TradeLimit)),
                    (live_id!(buy_stop), order(true, Message::TradeStop)),
                ),
                false => (
                    (live_id!(buy_limit), order(true, Message::TradeLimit)),
                    (live_id!(sell_stop), order(false, Message::TradeStop)),
                ),
            };
            if !compact {
                entries.push(MenuEntry::Separator);
            }
            entries.push(row(first.0, Icon::ArrowUpDown, first.1));
            entries.push(row(second.0, Icon::ArrowUpDown, second.1));
        }
    }
    if compact {
        return entries;
    }
    entries.push(MenuEntry::Separator);
    let tree = text(Message::DrawingTree);
    entries.push(row(live_id!(tree), Icon::ListTree, tree));
    if drawings > 0 {
        let label = text(Message::RemoveDrawings).replace("{}", &drawings.to_string());
        entries.push(row(live_id!(remove_all), Icon::Trash, label));
    }
    entries.push(row(
        live_id!(settings),
        Icon::Settings,
        text(Message::ChartSettings),
    ));
    entries
}

/// What a key does while the keyboard belongs to the chart.
#[derive(Clone, Debug, PartialEq)]
pub enum ChartKey {
    /// Starts typing an interval.
    Interval(char),
    /// Starts searching a symbol.
    Symbol(char),
}

pub fn chart_key(key: &KeyEvent) -> Option<ChartKey> {
    let held = key.modifiers;
    if key.is_repeat || held.shift || held.control || held.alt || held.logo {
        return None;
    }
    let one = key.key_code.to_char(false)?.to_ascii_uppercase();
    // The keys of the chart types are in the keyboard shortcuts.
    match one {
        '0'..='9' => Some(ChartKey::Interval(one)),
        'A'..='Z' => Some(ChartKey::Symbol(one)),
        _ => None,
    }
}
