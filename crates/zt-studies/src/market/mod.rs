//! Studies of the market that draw lines, words and fields over closed candles, ported from the
//! old app's `market-studies`. Only closed candles count: an open one never makes a signal.
pub mod bubbles;
pub mod footprint;
pub mod heatmap;
pub mod ict;
pub mod series;
pub mod structure;
pub mod trendlines;
pub mod watch;

use super::{Input, Setting};
use zt_core::drawings::{Colour, Drawing};

/// A place on the chart: a candle, perhaps between two, and a price.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Bar place: a candle index, fractional between candles.
    pub bar: f64,
    /// Price.
    pub price: f64,
}

/// How a line is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dash {
    /// A continuous line.
    #[default]
    Solid,
    /// Dashes.
    Dashed,
    /// Dots.
    Dotted,
}

impl Dash {
    /// The dash named `solid`, `dashed` or `dotted`; `None` for anything else.
    pub fn read(word: &str) -> Option<Self> {
        match word {
            "solid" => Some(Self::Solid),
            "dashed" => Some(Self::Dashed),
            "dotted" => Some(Self::Dotted),
            _ => None,
        }
    }

    /// Drawn, left out, drawn, left out; in pixels.
    pub fn pattern(self) -> [f64; 4] {
        match self {
            Self::Solid => [0.0; 4],
            Self::Dashed => [5.0, 4.0, 5.0, 4.0],
            Self::Dotted => [1.0, 3.0, 1.0, 3.0],
        }
    }
}

/// A straight line a study draws.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Start.
    pub from: Spot,
    /// End.
    pub to: Spot,
    /// Colour.
    pub colour: Colour,
    /// Width in pixels.
    pub width: f64,
    /// Solid, dashed or dotted.
    pub dash: Dash,
}

/// Text a study writes on the chart.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    /// Where it is anchored.
    pub at: Spot,
    /// The text.
    pub text: String,
    /// Colour of the text.
    pub colour: Colour,
    /// Font size in pixels.
    pub size: f64,
    /// Bold text.
    pub bold: bool,
    /// Where the spot is along them: 0 at their start, 0.5 in their middle, 1 at their end.
    pub align: f64,
    /// A field behind them.
    pub back: Option<Colour>,
    /// Pixels to the right and down.
    pub shift: (f64, f64),
}

/// A filled area a study draws.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// Corners of the area, in order.
    pub corners: Vec<Spot>,
    /// Fill colour.
    pub colour: Colour,
}

/// What a study draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    /// Lines.
    pub lines: Vec<Line>,
    /// Texts.
    pub words: Vec<Words>,
    /// Filled areas.
    pub fields: Vec<Field>,
    /// Read-only temporary drawings produced by Pine extensions (e.g. `zt.position`), painted
    /// via `drawings::shape::Shape::of` / `position::draw` and never persisted or editable.
    pub drawings: Vec<Drawing>,
    /// A small table in a corner of the chart: its corner and its rows.
    pub table: Option<Table>,
    /// More tables of the same study (a Pine script may make several).
    pub more_tables: Vec<Table>,
}

/// A study's table on the chart.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// As the old app writes it, such as `Top Right` or `top-right`.
    pub corner: String,
    /// Written above the table; a word starting with `study` is a dictionary name.
    pub title: Vec<String>,
    /// Column headings; a word starting with `study` is a dictionary name.
    pub head: Vec<String>,
    /// Cells: words and their direction, 1 up, -1 down, 0 neither.
    pub rows: Vec<Vec<(String, i32)>>,
    /// Rows with a fresh signal stand out.
    pub fresh: Vec<bool>,
    /// A Pine table as the script made it: then `head` and `rows` are unused.
    pub grid: Option<Grid>,
}

/// A Pine `table`: every cell with its own colours, size, alignment and tooltip.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    /// Number of columns.
    pub columns: usize,
    /// Number of rows.
    pub rows: usize,
    /// Row-major `rows * columns`.
    pub cells: Vec<GridCell>,
    /// Merged cells: first column, first row, last column, last row.
    pub spans: Vec<(usize, usize, usize, usize)>,
    /// Background of the table; `None` leaves it transparent.
    pub back: Option<Colour>,
    /// Colour of the lines between cells.
    pub border: Option<Colour>,
    /// Colour of the outer frame.
    pub frame: Option<Colour>,
}

/// One cell of a Pine table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridCell {
    /// Text of the cell.
    pub text: String,
    /// Background of the cell; `None` leaves it transparent.
    pub back: Option<Colour>,
    /// Text colour; `None` uses the default.
    pub ink: Option<Colour>,
    /// Points.
    pub size: f64,
    /// 0 left, 0.5 centre, 1 right.
    pub align: f64,
    /// Text shown when the pointer rests on the cell; empty for none.
    pub tooltip: String,
}

/// The pages of the studies.
pub const DETECTION: &str = "studyDetection";
/// Settings page for how a study's signals age and end.
pub const LIFECYCLE: &str = "studyLifecycle";
/// Settings page for colours and styles.
pub const VISUALS: &str = "studyVisuals";

/// A number input on this page, with its default and its range.
pub const fn number(
    key: &'static str,
    label: &'static str,
    usual: f64,
    least: f64,
    most: f64,
    group: &'static str,
) -> Input {
    Input {
        key,
        label,
        group,
        setting: Setting::Number {
            usual,
            least,
            most,
            whole: false,
        },
    }
}

/// An on/off input on this page.
pub const fn switch(
    key: &'static str,
    label: &'static str,
    usual: bool,
    group: &'static str,
) -> Input {
    Input {
        key,
        label,
        group,
        setting: Setting::Switch(usual),
    }
}

/// A colour input on the visuals page.
pub const fn colour(key: &'static str, label: &'static str, usual: &'static str) -> Input {
    Input {
        key,
        label,
        group: VISUALS,
        setting: Setting::Colour(usual),
    }
}

/// A choice input: one of `all`, named in the dictionaries by `names`.
pub const fn list(
    key: &'static str,
    label: &'static str,
    usual: &'static str,
    (all, names): (&'static [&'static str], &'static [&'static str]),
    group: &'static str,
) -> Input {
    Input {
        key,
        label,
        group,
        setting: Setting::Choice { usual, all, names },
    }
}

/// Line dash choices: the saved words and their dictionary names.
pub const DASHES: (&[&str], &[&str]) = (
    &["solid", "dashed", "dotted"],
    &["lineStyleSolid", "lineStyleDashed", "lineStyleDotted"],
);

/// The same candles went through the old app's engines; the expected words are what they found.
#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) fn waves() -> Vec<zt_core::market::Candle> {
    let wave = |at: f64| (at * 0.13).sin() * 6.0 + (at * 0.41).sin() * 2.5 + at * 0.03;
    (0..400)
        .map(|at| {
            let x = at as f64;
            let close = 100.0 + wave(x);
            let open = 100.0 + wave(x - 1.0) + (x * 1.7).cos() * 0.4;
            zt_core::market::Candle {
                time: zt_core::market::UtcSeconds::new(60 + at * 60).unwrap(),
                open,
                high: open.max(close) + 0.3 + ((at * 7) % 5) as f64 * 0.05,
                low: open.min(close) - 0.3 - ((at * 3) % 4) as f64 * 0.05,
                close,
                volume: 1.0 + ((at * 13) % 11) as f64,
            }
        })
        .collect()
}
