//! Workspace layouts, multi-chart arrangements, and chart viewports.
//!
//! Migration: moved verbatim from `foundation/src/domain/{arrangement,layout,viewport}.rs`.
//! Note: `chart_settings.rs` is blocked on `indicators::studies::bubbles::Rules` (Phase 3)
//! and remains pending.
#![allow(missing_docs, clippy::unwrap_used)]

pub mod arrangement;
pub mod document;
pub mod quick_ring;
pub mod setting_rows;
pub mod shortcuts;
pub mod viewport;

pub use document::*;
