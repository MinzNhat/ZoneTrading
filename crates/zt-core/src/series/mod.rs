//! Normalized candle series and live candle merging.
//!
//! Migration: moved verbatim from `foundation/src/domain/{series,live_candle}.rs`.
#![allow(missing_docs, clippy::unwrap_used)]

pub mod history;
pub mod live_candle;

pub use history::*;
