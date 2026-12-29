//! Trading session, state, history, orders, symbol mapping, and journal contracts
//! (`/api/trading/*`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// `GET /api/trading/session` — active trading session mode and target instance.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TradingSession {
    /// Active mode (`"paper"`, `"live"`, `"connector"`).
    pub mode: String,
    /// Selected MT5 instance or connector identifier, when in live/connector mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    /// Whether live trading on the host terminal is allowed for this user.
    pub live_allowed: bool,
}

/// `PUT /api/trading/session` — switch trading session mode/instance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TradingSessionWrite {
    /// Target mode (`"paper"`, `"live"`, `"connector"`).
    pub mode: String,
    /// Optional target instance or connector identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
}

/// Account balance and broker metadata inside [`TradingState`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountSnapshot {
    /// Broker account login number.
    pub login: i64,
    /// Broker server name.
    pub server: String,
    /// Broker company name.
    pub company: String,
    /// Optional broker favicon/logo URL.
    pub broker_logo_url: Option<String>,
    /// MT5 trade mode (0 = demo, 1 = contest, 2 = real).
    pub trade_mode: i32,
    /// Account currency code (e.g. `"USD"`).
    pub currency: String,
    /// Account balance.
    pub balance: f64,
    /// Account equity.
    pub equity: f64,
    /// Used margin.
    pub margin: f64,
    /// Free margin.
    pub free_margin: f64,
    /// Whether trading is enabled on the terminal/account.
    #[serde(default)]
    pub trading_allowed: bool,
}

/// One open position inside [`TradingState`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PositionSnapshot {
    /// Position ticket identifier.
    pub id: String,
    /// Symbol name.
    pub symbol_name: String,
    /// Direction (`"LONG"` or `"SHORT"`).
    pub side: String,
    /// Volume in lots.
    pub quantity: f64,
    /// Entry price.
    pub entry_price: f64,
    /// Current mark price.
    pub current_price: f64,
    /// Floating profit/loss in account currency.
    pub unrealized_pnl: f64,
    /// Stop-loss price, if set.
    pub stop_loss: Option<f64>,
    /// Take-profit price, if set.
    pub take_profit: Option<f64>,
    /// ISO-8601 open time.
    pub opened_at: String,
    /// Accumulated swap.
    #[serde(default)]
    pub swap: f64,
    /// Optional broker comment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

/// One pending order inside [`TradingState`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OrderSnapshot {
    /// Order ticket identifier.
    pub id: String,
    /// Symbol name.
    pub symbol_name: String,
    /// Direction (`"LONG"` or `"SHORT"`).
    pub side: String,
    /// Order type (e.g. `"BUY_LIMIT"`, `"SELL_STOP"`).
    #[serde(rename = "type")]
    pub order_type: String,
    /// Volume in lots.
    pub quantity: f64,
    /// Trigger/limit price.
    pub price: f64,
    /// Stop-loss price, if set.
    pub stop_loss: Option<f64>,
    /// Take-profit price, if set.
    pub take_profit: Option<f64>,
    /// Optional ISO-8601 placement timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placed_at: Option<String>,
}

/// `GET /api/trading/state` and `GET /api/trading/instances/{id}/state` — account snapshot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TradingState {
    /// Event discriminator (`"TradingSnapshot"`).
    pub event_type: String,
    /// Snapshot timestamp in Unix milliseconds.
    pub as_of: i64,
    /// Active mode (`"paper"` or `"live"`).
    pub mode: String,
    /// Whether live trading is allowed on this host.
    pub live_allowed: bool,
    /// Account balance/metadata.
    pub account: AccountSnapshot,
    /// Currently open positions.
    pub positions: Vec<PositionSnapshot>,
    /// Currently pending orders.
    pub orders: Vec<OrderSnapshot>,
}

/// `GET /api/trading/history` and `GET /api/trading/instances/{id}/history` — one closed deal.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DealRecord {
    /// Deal identifier.
    pub id: String,
    /// Symbol name.
    pub symbol_name: String,
    /// Direction (`"LONG"` or `"SHORT"`).
    pub side: String,
    /// Volume in lots.
    pub quantity: f64,
    /// Entry price, when paired with an opening deal.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry_price: Option<f64>,
    /// Exit/fill price.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_price: Option<f64>,
    /// Realized profit/loss.
    pub pnl: f64,
    /// Optional ISO-8601 open timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opened_at: Option<String>,
    /// Optional ISO-8601 close timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<String>,
    /// Optional position identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position_id: Option<String>,
}

/// `POST /api/trading/trade` and `POST /api/trading/instances/{id}/trade` — trade action request.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TradeRequest {
    /// Client-generated idempotency request ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    /// Action verb (`"open"`, `"modify"`, `"close"`, `"cancel"`, `"bulk_close"`, etc.).
    pub action: String,
    /// Action-specific fields forwarded verbatim.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// `POST /api/trading/trade` — trade action response.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TradeResult {
    /// Echoed client request ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    /// Broker/paper return code (`0` or `10009` on success).
    pub retcode: i64,
    /// Optional order/position identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,
    /// Optional human-readable message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// `POST /api/trading/paper/reset` — reset paper account balance.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PaperResetRequest {
    /// Optional new starting balance.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balance: Option<f64>,
}

/// `GET /api/trading/summary` — summary of trading accounts and copy-trading state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TradingSummary {
    /// Available account/instance summaries.
    pub accounts: Vec<Value>,
}

/// `GET /api/trading/copy/mapping/{inst}/resolve` — resolved target symbol on an instance.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MappingResolveResponse {
    /// Source symbol requested.
    pub source: String,
    /// Resolved symbol on the target instance, if found.
    pub target: Option<String>,
}

/// `POST /api/trading/copy/mapping/{inst}/suggest` — request symbol mapping suggestions.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MappingSuggestRequest {
    /// Source symbols to match against the instance's broker catalog.
    pub symbols: Vec<String>,
}

/// `POST /api/trading/copy/mapping/{inst}/confirm` — persist confirmed symbol mapping.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MappingConfirmRequest {
    /// Source symbol identifier.
    pub source: String,
    /// Confirmed target symbol on the trading instance.
    pub target: String,
}

/// `GET/POST/PATCH /api/trading/journal[/{id}]` — one trade journal entry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct JournalEntry {
    /// Stable entry identifier.
    pub id: String,
    /// Trading account identifier.
    pub account_id: Option<String>,
    /// Associated position/deal identifier.
    pub position_id: Option<String>,
    /// Symbol name.
    pub symbol_name: Option<String>,
    /// Trade direction (`"LONG"` or `"SHORT"`).
    pub side: Option<String>,
    /// Entry price.
    pub entry_price: Option<f64>,
    /// Exit price.
    pub exit_price: Option<f64>,
    /// Realized profit/loss.
    pub pnl: Option<f64>,
    /// ISO-8601 open timestamp.
    pub opened_at: Option<String>,
    /// ISO-8601 close timestamp.
    pub closed_at: Option<String>,
    /// Optional emotion label.
    pub emotion: Option<String>,
    /// Optional 1–5 self-rating.
    pub rating: Option<u8>,
    /// User-assigned tags.
    pub tags: Vec<String>,
    /// Free-form notes.
    pub notes: String,
    /// ISO-8601 creation timestamp.
    pub created_at: Option<String>,
}

/// `POST /api/trading/journal` and `PATCH /api/trading/journal/{id}` — create/update request.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct JournalWrite {
    /// Trading account identifier (required on create).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
    /// Associated position/deal identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position_id: Option<String>,
    /// Symbol name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol_name: Option<String>,
    /// Trade direction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    /// Entry price.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry_price: Option<f64>,
    /// Exit price.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_price: Option<f64>,
    /// Realized profit/loss.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pnl: Option<f64>,
    /// ISO-8601 open timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opened_at: Option<String>,
    /// ISO-8601 close timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<String>,
    /// Emotion label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emotion: Option<String>,
    /// 1–5 self-rating.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<u8>,
    /// Tags list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    /// Free-form notes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// `GET /api/trading/journal` — paginated journal entries response.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct JournalListResponse {
    /// Entries for the requested page.
    pub entries: Vec<JournalEntry>,
    /// Total matching entries across all pages.
    pub total: usize,
}
