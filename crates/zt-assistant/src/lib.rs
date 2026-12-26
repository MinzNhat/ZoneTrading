//! Zoni, the assistant: the MCP tools it offers, how a call becomes a checked command, and the
//! checks a drawing proposal must pass before it reaches a chart. It plans; the app's
//! presentation layer moves Zoni's own cursor and applies the plan through normal use cases.
//!
//! Zoni can change the workspace, settings, drawings and Pine scripts. It can never place,
//! change or close an order: no command here reaches the `Broker` port.
//!
//! Migration: from `frontend/foundation/src/application/assistant` and
//! `frontend/foundation/src/domain/analysis*.rs`.
