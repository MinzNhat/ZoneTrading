//! Every message that crosses a process: REST and WebSocket bodies between the app and the
//! self-host server, frames between the server and the MT5 connector, and the MCP tool list
//! offered to AI clients. Types here are plain serde data with versioned names; changing one is
//! a contract change (docs/contracts.md).
//!
//! Migration: request and response shapes now spread over `frontend/app/src/infrastructure`,
//! `frontend/foundation/src/application` and the Python Core routes.

pub mod api;
pub mod connector;
pub mod mcp;
