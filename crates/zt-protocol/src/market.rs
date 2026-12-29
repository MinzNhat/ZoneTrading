//! Market data contracts (`/api/market/*`, `/api/mt5/depth/*`).

use serde::{Deserialize, Serialize};

/// `GET /api/market/sources` — one market data source entry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MarketSource {
    /// Stable source identifier (`"mt5"`, `"vn-stock"`, `"mt5:<id>"`, etc.).
    pub id: String,
    /// Human-readable label shown in symbol pickers.
    pub label: String,
    /// Current availability status (`"available"`, `"unavailable"`, etc.).
    pub status: String,
    /// Source capabilities.
    pub capabilities: SourceCapabilities,
    /// Optional broker server name for MT5 sources.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    /// Optional broker company name for MT5 sources.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub company: Option<String>,
}

/// Capabilities declared by a [`MarketSource`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SourceCapabilities {
    /// Whether bars carry volume values.
    pub has_volume: bool,
    /// Volume kind (`"tick"`, `"real"`, `"none"`).
    pub volume_kind: String,
    /// Whether live bid/ask quotes are available.
    pub has_bid_ask: bool,
    /// Whether tick history is available.
    pub has_ticks: bool,
    /// Whether market depth (DOM) is available.
    pub has_depth: bool,
    /// Whether footprint aggregation is supported.
    pub has_footprint: bool,
    /// Whether live order placement is supported.
    pub trading_supported: bool,
    /// Whether paper trading is supported on this source.
    pub paper_supported: bool,
    /// Supported timeframe codes.
    pub timeframes: Vec<String>,
}

/// `GET /api/market/symbols` — one instrument description.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MarketSymbol {
    /// Qualified symbol identifier (e.g. `"vn-stock:VNM"`, `"XAUUSD"`).
    pub id: String,
    /// Short name on its source.
    pub name: String,
    /// Human-readable description.
    pub display_name: String,
    /// Category/group name (e.g. `"STOCK"`, `"FOREX"`, `"METALS"`).
    pub category: String,
    /// Decimal precision for price display.
    pub digits: u32,
    /// Minimum price increment (point).
    pub point: f64,
    /// Whether the symbol is active/visible.
    pub is_active: bool,
    /// Unprefixed symbol code on the provider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Source identifier owning this symbol.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Optional broker server name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    /// Optional contract size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract_size: Option<f64>,
    /// Optional tick size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tick_size: Option<f64>,
    /// Optional tick value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tick_value: Option<f64>,
    /// Optional minimum trade volume.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume_min: Option<f64>,
    /// Optional maximum trade volume.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume_max: Option<f64>,
    /// Optional volume step.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume_step: Option<f64>,
    /// Optional minimum stop distance in price units.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stops_level: Option<f64>,
}

/// One OHLCV candle as returned on the wire by `GET /api/market/candles/{symbol}`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MarketCandle {
    /// Bar open time in Unix seconds (UTC).
    pub time: i64,
    /// Optional ISO-8601 UTC timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    /// Open price.
    pub open: f64,
    /// High price.
    pub high: f64,
    /// Low price.
    pub low: f64,
    /// Close price.
    pub close: f64,
    /// Bar volume (tick or real).
    pub volume: f64,
}

/// `GET /api/market/candles/{symbol}` — OHLCV candle response.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CandlesResponse {
    /// Resolved symbol identifier.
    pub symbol: String,
    /// Timeframe code (e.g. `"1m"`, `"1h"`, `"1d"`).
    pub timeframe: String,
    /// Ordered candles (oldest first).
    pub candles: Vec<MarketCandle>,
    /// Optional source identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// `GET /api/market/tick/{symbol}` — latest quote snapshot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MarketTick {
    /// Requested symbol identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requested_symbol: Option<String>,
    /// Resolved symbol identifier.
    pub symbol: String,
    /// Bid price.
    pub bid: f64,
    /// Ask price.
    pub ask: f64,
    /// Last traded price, when reported.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<f64>,
    /// Quote timestamp in Unix seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<i64>,
    /// Quote timestamp in Unix milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_msc: Option<i64>,
    /// Optional ISO-8601 timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
}

/// One bid/ask level in [`MarketDepth`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DepthLevel {
    /// Price level.
    pub price: f64,
    /// Resting volume at this level.
    pub volume: f64,
}

/// `GET /api/market/depth/{symbol}` and `GET /api/mt5/depth/{symbol}` — order-book snapshot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MarketDepth {
    /// Symbol identifier.
    pub symbol: String,
    /// Whether the broker/source provides depth for this symbol.
    pub available: bool,
    /// Bid levels (highest price first).
    pub bids: Vec<DepthLevel>,
    /// Ask levels (lowest price first).
    pub asks: Vec<DepthLevel>,
    /// Optional snapshot timestamp in Unix milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub as_of: Option<i64>,
}

/// One price row in a [`FootprintResponse`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FootprintRow {
    /// Quantized price level.
    pub price: f64,
    /// Volume traded at bid (sell-initiated).
    pub bid: f64,
    /// Volume traded at ask (buy-initiated).
    pub ask: f64,
}

/// `GET /api/market/footprint/{symbol}` — aggregated footprint ladder for one time window.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FootprintResponse {
    /// Resolved symbol identifier.
    pub symbol: String,
    /// Price quantization step.
    pub step: f64,
    /// Aggregated price rows.
    pub rows: Vec<FootprintRow>,
    /// Optional tick count processed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticks: Option<u64>,
}

/// `GET /api/market/forex-factory` — one economic calendar event.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarEvent {
    /// Event title.
    pub title: String,
    /// Currency or country code (e.g. `"USD"`).
    pub country: String,
    /// ISO-8601 event date/time.
    pub date: String,
    /// Impact level (`"High"`, `"Medium"`, `"Low"`, `"Holiday"`).
    pub impact: String,
    /// Forecast figure, if published.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forecast: Option<String>,
    /// Previous figure, if published.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous: Option<String>,
    /// Actual figure, if released.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actual: Option<String>,
}
