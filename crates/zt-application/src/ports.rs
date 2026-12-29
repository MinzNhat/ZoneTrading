//! The ports: everything the use cases need from outside, as traits.
//!
//! An adapter implements a port for one platform (WinHTTP, Android, the browser) or for a test.
//! Use cases take ports as generic parameters or trait objects and never name an adapter.

/// The current time, given rather than read, so replay and tests control it.
pub trait Clock {
    /// Seconds since 1970-01-01 UTC.
    fn now(&self) -> i64;
}

/// Candles and quotes, from the self-host server, a user's connector or a public exchange.
pub trait MarketData {
    /// The error this source reports.
    type Error: std::error::Error;
}

/// Orders on a real or paper account. Only the trading use cases reach it; the assistant never
/// does (docs/adr/0002-personal-hosting.md).
pub trait Broker {
    /// The error this broker reports.
    type Error: std::error::Error;
}

/// Where a signed-in account keeps its documents (workspaces, drawings, settings).
pub trait Store {
    /// The error this store reports.
    type Error: std::error::Error;
}
