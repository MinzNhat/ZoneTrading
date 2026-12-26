//! The ZoneTrading app for Windows, Android and the web.
//!
//! This crate is the presentation layer and the adapters: Makepad screens grouped by feature,
//! and the platform implementations of the `zt-application` ports. Business rules do not live
//! here; a feature module that grows rules hands them down to `zt-application` or `zt-core`.
//!
//! Migration: from `frontend/app`.

use zt_ui as _;

fn main() {}
