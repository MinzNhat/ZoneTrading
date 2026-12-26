//! Trading snapshots, tickets, positions, deals, and trading panel summaries.
//!
//! Migration: moved verbatim from `foundation/src/domain/{trading,trading_panels}.rs`.
//! Note: `order_planning.rs`, `replay_trading.rs`, and `device_paper.rs` are blocked on
//! `symbols.rs` (`application::direct_feed`, Phase 4) and remain pending.
#![allow(missing_docs, clippy::unwrap_used)]

pub mod orders;
pub mod replay_steps;
pub mod trading_panels;

pub use orders::*;
