//! Pure footprint order-flow calculations matching the old Web app (`terminal/lib/footprint`).
//! Data arrives only from Core `GET /api/market/footprint`; unrecorded bars remain empty.
use serde_json::Value;
use std::collections::BTreeMap;

/// Minimum column width for bid × ask pairs; narrower columns aggregate to delta.
pub const PAIR_SPACING: f64 = 68.0;
/// Below this column width cells are unreadable: draw OHLC candles + floating hover window.
pub const WINDOW_SPACING: f64 = 20.0;
/// Core rejects footprint windows longer than one hour.
pub const MAX_WINDOW_MS: i64 = 3_600_000;

/// Where the volumes of a footprint came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FootprintSource {
    /// Real trades, split by aggressor side.
    Trades,
    /// Quote ticks standing in for trades, when the broker sends no trades.
    QuoteTicks,
    /// Nothing was recorded for these bars.
    Empty,
}

/// Volumes traded at one price of a footprint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FootprintRow {
    /// Price of the row.
    pub price: f64,
    /// Volume sold at this price.
    pub sell: f64,
    /// Volume bought at this price.
    pub buy: f64,
    /// Volume whose side is not known.
    pub neutral: f64,
}

impl FootprintRow {
    /// All volume at this price.
    pub fn total(self) -> f64 {
        self.sell + self.buy + self.neutral
    }

    /// Bought minus sold volume.
    pub fn delta(self) -> f64 {
        self.buy - self.sell
    }
}

/// The footprint of one bar or window as Core sends it.
#[derive(Clone, Debug, PartialEq)]
pub struct FootprintBlock {
    /// Start, milliseconds since 1970.
    pub from: i64,
    /// End, milliseconds since 1970.
    pub to: i64,
    /// Price step between rows.
    pub step: f64,
    /// Where the volumes came from.
    pub source: FootprintSource,
    /// Trades or ticks counted.
    pub count: u64,
    /// Rows by price, lowest first.
    pub rows: Vec<FootprintRow>,
}

/// How footprint cells are drawn at the current zoom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FootprintRenderMode {
    /// Bid × ask pairs in each row.
    BidAsk,
    /// One delta value in each row.
    Delta,
    /// Plain candles, with a floating footprint window under the pointer.
    Window,
}

/// Totals of one footprint.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FootprintSummary {
    /// Volume sold.
    pub sell: f64,
    /// Volume bought.
    pub buy: f64,
    /// Volume whose side is not known.
    pub neutral: f64,
    /// All volume.
    pub total: f64,
    /// Bought minus sold volume.
    pub delta: f64,
    /// Index of the row with the most volume (point of control); `None` with no rows.
    pub poc: Option<usize>,
    /// Largest volume of one row.
    pub maximum: f64,
}

/// Which rows outweigh their diagonal neighbour on each side, by row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FootprintImbalances {
    /// The row's buying outweighs the selling one row below.
    pub buy: Vec<bool>,
    /// The row's selling outweighs the buying one row above.
    pub sell: Vec<bool>,
}

/// Whether the chart type menu offers footprint for `symbol`: the same sources as
/// Whether this symbol's feed supports Footprint (`MT5` and `Binance`; bar-only sources like
/// `vn-stock` and `us-stock` do not).
pub fn offers_footprint(symbol: &str) -> bool {
    has_order_flow_source(symbol)
}

/// Whether this symbol's feed supports Liquidity Heatmap (`MT5` and `Binance`; bar-only
/// sources like `vn-stock` and `us-stock` have no order book depth).
pub fn offers_heatmap(symbol: &str) -> bool {
    has_order_flow_source(symbol)
}

/// MT5 sources (host or user connector) and Binance (client-direct public `aggTrades`)
/// provide order flow for Footprint and Heatmap; bar-only sources (`vn-stock`, `us-stock`)
/// keep them off.
pub fn has_order_flow_source(symbol: &str) -> bool {
    let trimmed = symbol.trim();
    if trimmed.is_empty() {
        return false;
    }
    let Some((prefix, _)) = trimmed.split_once(':') else {
        // Bare symbol without a source prefix belongs to the default MT5 feed.
        return true;
    };
    let lower = prefix.to_ascii_lowercase();
    if lower == "vn-stock"
        || lower.starts_with("vn-")
        || lower == "us-stock"
        || lower.starts_with("us-")
        || lower == "none"
    {
        return false;
    }
    // `conn-<id>`: the user's own MT5 through ZoneTrading Connector;
    // `binance*`: client-direct public Binance aggTrades.
    lower == "mt5"
        || lower.starts_with("mt5-")
        || lower.starts_with("conn-")
        || lower == "binance"
        || lower == "binance-spot"
        || lower == "binance-futures"
}

/// Auto zoom ladder from the old app: wide bid×ask, medium delta, narrowest hover window.
pub fn render_mode(spacing: f64, pane_width: f64) -> FootprintRenderMode {
    if spacing < WINDOW_SPACING {
        FootprintRenderMode::Window
    } else if spacing < PAIR_SPACING || pane_width < 520.0 {
        FootprintRenderMode::Delta
    } else {
        FootprintRenderMode::BidAsk
    }
}

/// Automatic price bucket step so adjacent footprint rows stay readable (~14 px apart).
pub fn auto_step(tick_size: f64, pixels_per_price: f64) -> f64 {
    let tick = if tick_size.is_finite() && tick_size > 0.0 {
        tick_size
    } else {
        0.01
    };
    let ticks = (14.0 / pixels_per_price.max(1e-10) / tick).max(1.0);
    let power = 10f64.powf(ticks.log10().floor());
    let factor = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .find(|&n| n * power >= ticks)
        .unwrap_or(10.0);
    round_price(factor * power * tick)
}

fn round_price(value: f64) -> f64 {
    (value * 1e10).round() / 1e10
}

/// Decode a Core `GET /api/market/footprint/{symbol}` JSON payload.
pub fn decode_block(bytes: &[u8]) -> Option<FootprintBlock> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    let source = match value.get("source")?.as_str()? {
        "trades" => FootprintSource::Trades,
        "quote-ticks" => FootprintSource::QuoteTicks,
        "empty" => FootprintSource::Empty,
        _ => return None,
    };
    let from = value.get("from")?.as_i64()?;
    let to = value.get("to")?.as_i64()?;
    let step = value.get("step")?.as_f64()?;
    if !step.is_finite() || step <= 0.0 {
        return None;
    }
    let count = value.get("count")?.as_u64().unwrap_or(0);
    let raw_rows = value.get("rows")?.as_array()?;
    let mut rows = Vec::with_capacity(raw_rows.len());
    for item in raw_rows {
        let price = item.get("price")?.as_f64()?;
        let sell = item.get("sell")?.as_f64()?;
        let buy = item.get("buy")?.as_f64()?;
        let neutral = item.get("neutral")?.as_f64()?;
        if ![price, sell, buy, neutral].into_iter().all(f64::is_finite)
            || price <= 0.0
            || sell < 0.0
            || buy < 0.0
            || neutral < 0.0
        {
            return None;
        }
        rows.push(FootprintRow {
            price,
            sell,
            buy,
            neutral,
        });
    }
    rows.sort_by(|a, b| a.price.total_cmp(&b.price));
    Some(FootprintBlock {
        from,
        to,
        step,
        source,
        count,
        rows,
    })
}

/// Re-bucket rows into coarser multiples of `step`.
pub fn group_rows(rows: &[FootprintRow], step: f64) -> Vec<FootprintRow> {
    if !step.is_finite() || step <= 0.0 {
        return Vec::new();
    }
    let mut levels: BTreeMap<i64, FootprintRow> = BTreeMap::new();
    for &row in rows {
        let index = (row.price / step + 1e-7).floor() as i64;
        levels
            .entry(index)
            .and_modify(|existing| {
                existing.sell += row.sell;
                existing.buy += row.buy;
                existing.neutral += row.neutral;
            })
            .or_insert(FootprintRow {
                price: round_price(index as f64 * step),
                sell: row.sell,
                buy: row.buy,
                neutral: row.neutral,
            });
    }
    levels.into_values().collect()
}

/// Bar totals, net delta and Point of Control index.
pub fn summary(rows: &[FootprintRow]) -> FootprintSummary {
    let mut out = FootprintSummary::default();
    for (index, &row) in rows.iter().enumerate() {
        out.sell += row.sell;
        out.buy += row.buy;
        out.neutral += row.neutral;
        let vol = row.total();
        if vol > out.maximum {
            out.maximum = vol;
            out.poc = Some(index);
        }
    }
    out.total = out.sell + out.buy + out.neutral;
    out.delta = out.buy - out.sell;
    out
}

/// Diagonal imbalances: buy at level N vs sell at N-1, sell at level N vs buy at N+1.
pub fn imbalances(rows: &[FootprintRow], step: f64, ratio_percent: f64) -> FootprintImbalances {
    if rows.is_empty() || !step.is_finite() || step <= 0.0 {
        return FootprintImbalances::default();
    }
    let ratio = (ratio_percent / 100.0).max(1.0);
    let keys: Vec<i64> = rows
        .iter()
        .map(|r| (r.price / step).round() as i64)
        .collect();
    let by_key: BTreeMap<i64, FootprintRow> =
        keys.iter().copied().zip(rows.iter().copied()).collect();
    let buy = rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let sell_below = by_key.get(&(keys[i] - 1)).map_or(0.0, |r| r.sell);
            sell_below > 0.0 && row.buy >= sell_below * ratio
        })
        .collect();
    let sell = rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let buy_above = by_key.get(&(keys[i] + 1)).map_or(0.0, |r| r.buy);
            buy_above > 0.0 && row.sell >= buy_above * ratio
        })
        .collect();
    FootprintImbalances { buy, sell }
}

/// Compact volume number matching the old app (`1.2M`, `4.7k`, `12`).
pub fn format_number(value: f64) -> String {
    let abs = value.abs();
    if abs >= 1e6 {
        format!("{}M", trim_decimals(value / 1e6, 1))
    } else if abs >= 1e3 {
        format!("{}k", trim_decimals(value / 1e3, 1))
    } else {
        trim_decimals(value, 2)
    }
}

/// Compact signed delta (`+4.7k`, `-109`, `0`).
pub fn format_signed(value: f64) -> String {
    if value > 0.0 {
        format!("+{}", format_number(value))
    } else {
        format_number(value)
    }
}

fn trim_decimals(value: f64, places: usize) -> String {
    let formatted = format!("{value:.places$}");
    if !formatted.contains('.') {
        return formatted;
    }
    let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connector_mt5_and_binance_offer_footprint() {
        assert!(has_order_flow_source("conn-1e9811be3b64:BTCUSD"));
        assert!(offers_footprint("conn-1e9811be3b64:XAUUSD.r"));
        assert!(offers_footprint("binance:BTCUSDT"));
        assert!(offers_footprint("binance-futures:XAUUSDT"));
        assert!(offers_footprint("binance-spot:ETHUSDT"));
    }

    #[test]
    fn order_flow_source_blocks_vn_stock_and_allows_mt5_and_binance() {
        assert!(!has_order_flow_source("vn-stock:VCB"));
        assert!(!has_order_flow_source("vn-stock:VN30F1M"));
        assert!(!has_order_flow_source("us-stock:AAPL"));
        assert!(!offers_footprint("us-stock:NVDA"));
        assert!(!offers_heatmap("us-stock:MSFT"));
        assert!(!offers_heatmap("vn-stock:FPT"));
        assert!(offers_heatmap("binance-futures:BTCUSDT"));
        assert!(!has_order_flow_source("none:XAUUSD"));
        assert!(!has_order_flow_source(""));
        assert!(has_order_flow_source("binance-futures:XAUUSDT"));
        assert!(has_order_flow_source("binance-spot:BTCUSDT"));
        assert!(has_order_flow_source("mt5:XAUUSD"));
        assert!(has_order_flow_source("mt5-demo:EURUSD"));
        assert!(has_order_flow_source("XAUUSD"));
    }

    #[test]
    fn zoom_ladder_matches_old_app_thresholds() {
        assert_eq!(render_mode(19.9, 1000.0), FootprintRenderMode::Window);
        assert_eq!(render_mode(20.0, 1000.0), FootprintRenderMode::Delta);
        assert_eq!(render_mode(67.9, 1000.0), FootprintRenderMode::Delta);
        assert_eq!(render_mode(68.0, 519.0), FootprintRenderMode::Delta);
        assert_eq!(render_mode(68.0, 520.0), FootprintRenderMode::BidAsk);
    }

    #[test]
    fn decode_and_summarize_footprint_block() {
        let json = br#"{
            "from": 1000, "to": 61000, "step": 0.5, "source": "trades", "count": 4,
            "rows": [
                {"price": 100.5, "sell": 2.0, "buy": 10.0, "neutral": 0.0},
                {"price": 100.0, "sell": 3.0, "buy": 1.0, "neutral": 0.5}
            ]
        }"#;
        let block = decode_block(json).expect("valid block");
        assert_eq!(block.source, FootprintSource::Trades);
        assert_eq!(block.rows.len(), 2);
        assert_eq!(block.rows[0].price, 100.0);
        let stats = summary(&block.rows);
        assert_eq!(stats.poc, Some(1));
        assert!((stats.delta - 6.0).abs() < 1e-9);
        let imb = imbalances(&block.rows, 0.5, 300.0);
        assert_eq!(imb.buy, vec![false, true]);
        assert_eq!(imb.sell, vec![false, false]);
    }

    #[test]
    fn compact_numbers_format_like_old_app() {
        assert_eq!(format_number(12.0), "12");
        assert_eq!(format_number(4700.0), "4.7k");
        assert_eq!(format_signed(1_250_000.0), "+1.2M");
        assert_eq!(format_signed(-150.0), "-150");
    }
}
