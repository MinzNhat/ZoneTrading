//! Every message that crosses a process: REST and WebSocket bodies between the app and the
//! self-host server, frames between the server and the MT5 connector, and the MCP tool list
//! offered to AI clients. Types here are plain serde data with versioned names; changing one is
//! a contract change (`docs/contracts.md`).

pub mod account;
pub mod api;
pub mod apps;
pub mod auth;
pub mod connector;
pub mod market;
pub mod mcp;
pub mod profile;
pub mod trading;
pub mod workspaces;
pub mod ws;
