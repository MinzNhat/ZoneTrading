//! Indicators: which there are, how one is saved in a workspace, and what it draws. One that is
//! saved but not known here keeps everything it has and draws nothing.
//!
//! Layout:
//! - [`registry`]: indicator definitions, settings schema, and built-in catalog (`ALL`, `PINE`).
//! - [`indicator`]: saved pane indicator instances, built-in plot evaluation, and Pine storage/runs.
//! - [`averages`]: moving averages, oscillators, and classic bar series helpers.
//! - [`settings`]: indicator settings rows for the UI.
//! - [`pine`]: translating Pine outputs into chart scenes (`pine::view`) and tables (`pine::tables`).
//! - [`market`]: native market studies (`bubbles`, `footprint`, `ict`, `series`, `structure`, `trendlines`, `watch`).

pub mod averages;
pub mod indicator;
pub mod market;
pub mod pine;
pub mod registry;
pub mod settings;

pub use indicator::{bounds, can_add, change, read_all, Change, Indicator, Plot};
pub use registry::{
    choice_label, definition, offered, Definition, Input, Kind, Place, Setting, ALL, MOST,
    PARAMETERS, PINE,
};

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
