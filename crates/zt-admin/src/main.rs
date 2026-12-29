//! ZoneTrading Admin: starts the self-host server, shows its state, and makes app builds that
//! open on this host for the owner and the few members the owner invites.
//!
//! A self-hosted server is personal: public sign-up does not exist in this build and the
//! number of members is capped (docs/adr/0002-personal-hosting.md).
//!
//! Runs and manages the host. Core is a program of its own in the same download; this one only
//! shows it and talks to it (see `host.rs`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// Required because `makepad_widgets::app_main!` expands top-level `pub fn` entry points without
// doc comments and Rust ignores `#[allow]` on macro invocations.
#![allow(missing_docs)]

/// Makepad widgets re-exported for live DSL macro resolution.
pub use makepad_widgets;
use makepad_widgets::*;

#[allow(clippy::unwrap_used, elided_lifetimes_in_paths)]
mod app;
#[allow(clippy::unwrap_used)]
mod console;
#[allow(clippy::unwrap_used)]
mod host;
mod product;
mod text;
#[allow(clippy::unwrap_used)]
mod tray;
mod updates;

use app::App;
app_main!(App, font_assets: [INTER_FONT_ASSET]);
