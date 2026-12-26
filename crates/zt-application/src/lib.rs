//! Use cases: what the app does, independent of how it is shown or where data comes from.
//!
//! The outside world is reached only through the ports in [`ports`]; the app crate and the
//! tests give their own implementations (adapters). Stores here own state such as workspaces,
//! account drawings and paper trading, with revisions and conflict handling.
//!
//! Migration: from `frontend/foundation/src/application` and the state that now lives in
//! `frontend/app/src/features/*` without drawing anything.

pub mod ports;
