//! The words ZoneTrading is made of: symbols, timeframes, candles, series, drawings, layouts,
//! orders and positions, and the rules that hold between them.
//!
//! Nothing here reads a file, opens a socket, looks at the clock or draws a pixel. Every other
//! crate may depend on this one; this one depends on no other crate of the workspace.
//!
//! Layout: `drawings` (with `board/` and `settings/` split by concern), `layout`, `market`,
//! `series`, `setting_rows`, `time`, and `trading`.

pub mod drawings;
pub mod layout;
pub mod market;
pub mod series;
pub mod setting_rows;
pub mod time;
pub mod trading;
