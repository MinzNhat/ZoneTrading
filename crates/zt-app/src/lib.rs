//! ZoneTrading charting and trading application library.
//!
//! Exposes [`App`] and the [`plugin`] extension seam so external deployments can wrap the
//! open-source app with their own [`plugin::HostPlugin`] via a Cargo path dependency while
//! keeping the open-source build completely independent.
#![allow(missing_docs)]

/// Makepad widgets re-exported for live DSL macro resolution.
pub use makepad_widgets;

#[allow(clippy::unwrap_used, elided_lifetimes_in_paths)]
pub(crate) mod adapters;
#[allow(clippy::unwrap_used, elided_lifetimes_in_paths)]
pub(crate) mod app;
#[allow(clippy::unwrap_used, elided_lifetimes_in_paths)]
pub(crate) mod features;
#[allow(clippy::unwrap_used, elided_lifetimes_in_paths)]
pub(crate) mod i18n;
/// Host extension seam ([`plugin::HostPlugin`] and [`plugin::NoopHostPlugin`]).
pub mod plugin;
#[allow(clippy::unwrap_used, elided_lifetimes_in_paths)]
pub(crate) mod shell;

pub use app::App;
pub use i18n::Locale;

#[cfg(feature = "entry")]
#[allow(dead_code)]
mod entry {
    use crate::App;
    use makepad_widgets::*;

    app_main!(App, font_assets: [INTER_FONT_ASSET]);
}

/// Starts the app: the binary calls this, Android and the web enter through the library itself.
#[cfg(feature = "entry")]
pub use entry::app_main;
