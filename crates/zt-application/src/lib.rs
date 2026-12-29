//! Use cases: what the app does, independent of how it is shown or where data comes from.
//!
//! The outside world is reached only through the ports in [`ports`]; the app crate and the
//! tests give their own implementations (adapters). Stores here own state such as workspaces,
//! account drawings and paper trading, with revisions and conflict handling.

pub mod auth;
pub mod candle_page;
pub mod chart_settings;
pub mod direct_feed;
pub mod drawings;
pub mod format;
pub mod panels;
pub mod pdf;
pub mod ports;
pub mod preferences;
/// Bounded memory for payload buffers: budgets, leases, queues and pane scopes.
pub mod runtime;
pub mod sample_market;
/// The app session that owns the memory budget and the preview pane.
pub mod session;
pub mod workspaces;

pub use session::ShellSession;
