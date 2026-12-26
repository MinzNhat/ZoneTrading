//! Market primitives: timeframes, candles, chart kinds, symbol matching and broker connections.
//!
//! Migration: moved verbatim from `foundation/src/domain/{market,symbol_match,connections}.rs`.
//! Note: `symbols.rs` is blocked on `application::direct_feed` (Phase 4) and remains pending.
#![allow(missing_docs, clippy::unwrap_used)]

pub mod connections;
pub mod symbol_match;
pub mod types;

pub use types::*;
