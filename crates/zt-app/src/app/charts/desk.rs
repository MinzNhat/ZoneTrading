//! Chart view, drawing hand, and editor target state grouped out of `App`.

use crate::features::drawings::Hand;
use zt_core::drawings::Tool;

#[derive(Default)]
pub(in crate::app) struct ChartDesk {
    /// The chart the Pine editor adds to.
    pub(in crate::app) pine_place: usize,
    /// The symbol the bar and the settings were last drawn for.
    pub(in crate::app) shown_symbol: String,
    pub(in crate::app) typed: String,
    /// Drawings a guest made, by symbol, waiting to join the account that signed in. They go
    /// in once a chart of that symbol is on screen and its account drawings are known.
    pub(in crate::app) guest_drawings: Vec<(String, Vec<serde_json::Value>)>,
    /// The drawing or the indicator whose settings are open.
    pub(in crate::app) open_thing: String,
    pub(in crate::app) open_indicator: bool,
    /// The tool in hand and how it works, kept on this device but for the tool.
    pub(in crate::app) hand: Hand,
    /// The tool a person starred while the tools were docked, until they answer.
    pub(in crate::app) asking: Option<Tool>,
    /// Whose drawings each chart on screen shows.
    pub(in crate::app) drawn: Vec<String>,
}
