//! WebSocket frame contracts (`/ws/market`, `/ws/mt5`, `/ws/mt5/account`, `/ws/ai`).

use crate::mcp::ToolSpec;
use crate::trading::{AccountSnapshot, OrderSnapshot, PositionSnapshot};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Client-to-server subscription frame on `/ws/market` and `/ws/mt5`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MarketSubscribe {
    /// High-frequency chart symbols to stream.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chart_symbols: Vec<String>,
    /// Lower-frequency watchlist symbols to stream.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub watchlist_symbols: Vec<String>,
    /// Optional desired chart polling interval in milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chart_poll_ms: Option<u64>,
}

/// Server-to-client frame on `/ws/market` and `/ws/mt5`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "eventType")]
pub enum MarketWsEvent {
    /// Live bid/ask quote update.
    #[serde(rename_all = "camelCase")]
    MarketTick {
        /// Resolved symbol identifier.
        symbol: String,
        /// Original symbol string requested by the client, when aliased.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        requested_symbol: Option<String>,
        /// Bid price.
        bid: f64,
        /// Ask price.
        ask: f64,
        /// Event timestamp in Unix milliseconds.
        occurred_at: i64,
    },
    /// Periodic transport keep-alive sent even when markets are closed.
    MarketHeartbeat {},
}

/// Server-to-client frame on `/ws/mt5/account`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "eventType")]
pub enum AccountWsEvent {
    /// Full live-trading account, positions, and pending orders snapshot.
    #[serde(rename_all = "camelCase")]
    TradingSnapshot {
        /// Snapshot timestamp in Unix milliseconds.
        as_of: i64,
        /// Account balance and broker info.
        account: AccountSnapshot,
        /// Open positions.
        #[serde(default)]
        positions: Vec<PositionSnapshot>,
        /// Pending orders.
        #[serde(default)]
        orders: Vec<OrderSnapshot>,
    },
    /// Keep-alive frame.
    AccountHeartbeat {},
}

/// App-to-server frame on `/ws/ai` announcing the tools the app currently exposes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiWsRegisterTools {
    /// Tools declared by the running app (filtered by the server).
    pub tools: Vec<ToolSpec>,
}

/// Server-to-app frame on `/ws/ai` forwarding one MCP `tools/call`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiWsToolCall {
    /// Correlation ID returned in [`AiWsToolResult`].
    pub id: u64,
    /// Tool name.
    pub name: String,
    /// Tool arguments object.
    #[serde(default)]
    pub arguments: Value,
}

/// App-to-server frame on `/ws/ai` answering an [`AiWsToolCall`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiWsToolResult {
    /// Correlation ID from [`AiWsToolCall`].
    pub id: u64,
    /// Result payload or text returned by the tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    /// Error message when the tool execution failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
