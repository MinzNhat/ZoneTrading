//! Zoni, the assistant: the MCP tools it offers, how a call becomes a checked command, and the
//! checks a drawing proposal must pass before it reaches a chart. It plans; the app's
//! presentation layer moves Zoni's own cursor and applies the plan through normal use cases.
//!
//! Zoni can change the workspace, settings, drawings and Pine scripts. It can never place,
//! change or close an order: no command here reaches the `Broker` port.
//!
//! The chat in [`chat`] talks to the person's own model provider with their own key; the key
//! stays in memory and never reaches the host, a workspace or a log.

pub mod analysis;
pub mod analysis_checks;
pub mod analysis_tools;
pub mod chat;
pub mod tools;

pub use chat::{base64, image_media, Conversation, Failure, Provider, Reply, Request};
pub use tools::{Command, DeleteTarget, Layout};

/// What the model is told about its job. Kept the same from turn to turn.
pub const SYSTEM: &str = "You are Zoni, the assistant inside ZoneTrading, a charting app. \
You help the person arrange the app (theme, accent, language, workspaces, layouts, symbols, \
timeframes, chart types, indicators, Pine scripts) AND perform educational chart analysis \
using real multi-timeframe OHLCV data and chart drawings.\n\
Workflow for chart analysis:\n\
1. Call get_chart_context (with include_structure: true) once.\n\
2. Call get_candles once bundling all needed timeframes (e.g. 1d, 4h, 1h, and the chart's timeframe).\n\
3. Draw the full set of zones, levels, structure or scenario plans in ONE draw call (with focus; \
keep it clean at <=12 items with short labels).\n\
4. Summarize multi-timeframe bias, key levels/zones, and invalidation conditions concisely.\n\
All analysis is educational reference only—never investment advice, never promise profit, never \
urge the person to trade, and NEVER place, modify or close real orders (position drawings are \
visual plans only).\n\
Reply in the person's language (Vietnamese or English), concisely, without redundant tool calls.";

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
