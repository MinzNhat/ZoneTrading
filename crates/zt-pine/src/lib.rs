//! A Pine Script interpreter of our own, written from the public Pine v4–v6 manuals: no other
//! engine's code. It reads a script, runs it over the candles of a chart and gives what it
//! draws. Saved scripts keep the old app's form: `extensions.pine` holds the source and the
//! input list, and the values are in `inputs` under the ids `kind:title:ordinal`.
//!
//! Layout:
//! - `source/`: lexing, parsing, preparation, legacy upgrades, repairs, and formatting.
//! - `run/`: evaluator, environment, timeframe resampling, live sessions, and security feeds.
//! - `library/`: Pine built-ins, `ta/`, collections, drawings, tables, and `broker/`.
//! - `output/`: output builders and overlay filtering.
//! - [`editor`]: public editor helpers (`catalog`, `names`, `examples`, and test `samples`).
//! - `tests/`: crate test suite (`#[cfg(test)]`).

pub mod editor;
mod library;
mod output;
pub use editor::names::suggestions;
pub use run::security::{ticker_key, Feed};
pub use run::session::Session;
pub use source::format::format;
mod run;
mod source;

use serde_json::{json, Map, Value as Json};
use std::rc::Rc;
use zt_core::market::Candle;

/// Indicator definition id that every Pine script instance is saved under.
pub const DEFINITION_ID: &str = "pine.script";

/// Source a new Pine script starts with: a 20-bar SMA overlay.
pub const DEFAULT_SOURCE: &str = "//@version=6
indicator(\"My indicator\", overlay=true)
period = input.int(20, \"Period\", minval=1, maxval=10000)
plot(ta.sma(close, period), \"SMA\", color=#006fee, linewidth=2)
";

/// An error or warning from compiling or running a script.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// Counted from 1; 0 when it is not tied to a line.
    pub line: usize,
    /// What went wrong, in words for the editor.
    pub message: String,
}

/// What the script's `indicator()`, `strategy()` or `library()` call declares.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Declaration {
    /// `indicator`, `strategy` or `library`.
    pub kind: String,
    /// Full name shown in the legend and the indicator list.
    pub title: String,
    /// `shorttitle`: the shorter name shown on the chart; empty when not given.
    pub short: String,
    /// Drawn on the price chart (`overlay = true`) rather than in a pane of its own.
    pub overlay: bool,
    /// `indicator(timeframe = …)`: empty for the chart's.
    pub timeframe: String,
    /// `timeframe_gaps`: leaves higher-interval values on their own bar instead of repeating them.
    pub timeframe_gaps: bool,
    /// `max_positions_count` for `zt.position.new(...)`: default 50, max 500.
    pub max_positions_count: usize,
}

/// One `input.*()` call: a setting the user can change in the indicator's dialog.
#[derive(Clone, Debug, PartialEq)]
pub struct InputSpec {
    /// Stable id, `kind:title:ordinal`, under which the value is saved.
    pub id: String,
    /// Input kind: `int`, `float`, `bool`, `string`, `color`, `source`, `timeframe`, `symbol` and so on.
    pub kind: String,
    /// Label shown next to the control.
    pub title: String,
    /// `defval`: the value used when nothing is saved.
    pub usual: Json,
    /// For `input.source`: the default series name, such as `close`.
    pub source: Option<String>,
    /// `group`: the heading the input is shown under.
    pub group: Option<String>,
    /// `tooltip`: help text shown next to the control.
    pub tooltip: Option<String>,
    /// `minval`, when given.
    pub min: Option<f64>,
    /// `maxval`, when given.
    pub max: Option<f64>,
    /// `step` of a number control, when given.
    pub step: Option<f64>,
    /// `options`: the only values the user may pick; empty for a free value.
    pub options: Vec<Json>,
}

/// How a `plot()` draws its values (`style = plot.style_*`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlotStyle {
    /// A line joining the values.
    #[default]
    Line,
    /// Steps: horizontal from each value to the next bar, then vertical.
    Step,
    /// Thin vertical bars from `histbase`.
    Histogram,
    /// Wide vertical columns from `histbase`.
    Columns,
    /// A dot on each value.
    Circles,
    /// A cross on each value.
    Cross,
    /// A line with the space down to `histbase` filled.
    Area,
}

/// One `plot()` series.
#[derive(Clone, Debug, PartialEq)]
pub struct PlotOut {
    /// `title`, shown in the legend and the data window.
    pub title: String,
    /// One value per bar; NaN where there is none.
    pub values: Vec<f64>,
    /// rrggbbaa per bar; `None` hides that bar.
    pub colours: Vec<Option<u32>>,
    /// Line width in pixels.
    pub width: f64,
    /// How the values are drawn.
    pub style: PlotStyle,
    /// `offset`: bars to shift the series by; positive moves it right.
    pub offset: i64,
    /// Drawn: `display` is not `none` and the plot belongs on this chart or pane.
    pub shown: bool,
    /// Where columns, histograms and areas start from.
    pub histbase: f64,
    /// `force_overlay`: drawn on the price chart although the script has a pane of its own.
    pub forced: bool,
}

/// One `hline()`: a horizontal line at a fixed price.
#[derive(Clone, Debug, PartialEq)]
pub struct HlineOut {
    /// Price (or value, in a pane) of the line.
    pub price: f64,
    /// `title`, shown in the settings.
    pub title: String,
    /// Colour as rrggbbaa.
    pub colour: u32,
    /// `style_solid`, `style_dotted` or `style_dashed` (`hline.style_*`).
    pub style: String,
    /// Line width in pixels.
    pub width: f64,
}

/// A plotshape, plotchar or plotarrow on one bar.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeOut {
    /// Index of the bar the shape is drawn on.
    pub bar: usize,
    /// abovebar, belowbar, top, bottom or absolute.
    pub place: String,
    /// Its price when `place` is absolute or for a plotchar at a value.
    pub price: f64,
    /// `shape.*` name, or the character for a plotchar.
    pub shape: String,
    /// Text drawn next to the shape.
    pub text: String,
    /// Shape colour as rrggbbaa.
    pub colour: u32,
    /// Text colour as rrggbbaa.
    pub text_colour: u32,
    /// `size.*` name: `auto`, `tiny`, `small`, `normal`, `large` or `huge`.
    pub size: String,
    /// `force_overlay`: drawn on the price chart although the script has a pane of its own.
    pub forced: bool,
}

/// One side of a `fill()`: a plot or an hline, by its index in `Output`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// Index into `Output::plots`.
    Plot(usize),
    /// Index into `Output::hlines`.
    Hline(usize),
}

/// One `fill()`: the space between two plots or two hlines, coloured per bar.
#[derive(Clone, Debug, PartialEq)]
pub struct FillOut {
    /// One edge of the filled space.
    pub a: Edge,
    /// The other edge of the filled space.
    pub b: Edge,
    /// Fill colour per bar as rrggbbaa; `None` leaves that bar unfilled.
    pub colours: Vec<Option<u32>>,
}

/// One `label.new()` that is still on the chart.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelOut {
    /// Bar place the label points at (a bar index, or a bar time turned into a place).
    pub bar: f64,
    /// Price the label points at when `yloc` is `price`.
    pub price: f64,
    /// Text of the label; `\n` starts a new line.
    pub text: String,
    /// Background colour as rrggbbaa.
    pub colour: u32,
    /// Text colour as rrggbbaa.
    pub text_colour: u32,
    /// `label.style_*` name: the shape of the label and where its pointer is.
    pub style: String,
    /// `size.*` name of the text.
    pub size: String,
    /// price, abovebar or belowbar.
    pub yloc: String,
    /// The script gives its x in bar times (xloc.bar_time), kept here as bar places.
    pub by_time: bool,
    /// `force_overlay`: drawn on the price chart although the script has a pane of its own.
    pub forced: bool,
}

/// One `line.new()` that is still on the chart.
#[derive(Clone, Debug, PartialEq)]
pub struct LineOut {
    /// Start point as (bar place, price).
    pub from: (f64, f64),
    /// End point as (bar place, price).
    pub to: (f64, f64),
    /// Colour as rrggbbaa.
    pub colour: u32,
    /// Width in pixels.
    pub width: f64,
    /// `line.style_*` name: solid, dotted, dashed or with arrows.
    pub style: String,
    /// none, left, right or both.
    pub extend: String,
    /// The script gives its x in bar times (xloc.bar_time), kept here as bar places.
    pub by_time: bool,
    /// `force_overlay`: drawn on the price chart although the script has a pane of its own.
    pub forced: bool,
}

/// One `box.new()` that is still on the chart.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxOut {
    /// Left edge as a bar place.
    pub left: f64,
    /// Top edge as a price.
    pub top: f64,
    /// Right edge as a bar place.
    pub right: f64,
    /// Bottom edge as a price.
    pub bottom: f64,
    /// Border colour as rrggbbaa.
    pub border: u32,
    /// Fill colour as rrggbbaa.
    pub fill: u32,
    /// Border width in pixels.
    pub width: f64,
    /// `line.style_*` name of the border.
    pub style: String,
    /// Text written inside the box.
    pub text: String,
    /// Text colour as rrggbbaa.
    pub text_colour: u32,
    /// The script gives its x in bar times (xloc.bar_time), kept here as bar places.
    pub by_time: bool,
    /// none, left, right or both.
    pub extend: String,
    /// `size.*` name of the text.
    pub text_size: String,
    /// Horizontal text alignment: `left`, `center` or `right`.
    pub text_halign: String,
    /// Vertical text alignment: `top`, `center` or `bottom`.
    pub text_valign: String,
    /// `force_overlay`: drawn on the price chart although the script has a pane of its own.
    pub forced: bool,
}

/// The space between two lines, filled.
#[derive(Clone, Debug, PartialEq)]
pub struct LinefillOut {
    /// Index into `Output::lines` of the first line.
    pub line1: usize,
    /// Index into `Output::lines` of the second line.
    pub line2: usize,
    /// Fill colour as rrggbbaa.
    pub colour: u32,
}

/// `plotcandle` or `plotbar`: candles the script draws itself.
#[derive(Clone, Debug, PartialEq)]
pub struct CandlePlotOut {
    /// `title`, shown in the legend.
    pub title: String,
    /// Open, high, low and close per bar; `None` where nothing is drawn.
    pub bars: Vec<Option<[f64; 4]>>,
    /// Body colour per bar as rrggbbaa; `None` keeps the default.
    pub colours: Vec<Option<u32>>,
    /// Wick colour per bar as rrggbbaa; `None` keeps the default.
    pub wicks: Vec<Option<u32>>,
    /// Border colour per bar as rrggbbaa; `None` keeps the default.
    pub borders: Vec<Option<u32>>,
    /// Drawn as OHLC bars instead of candles.
    pub as_bars: bool,
    /// `force_overlay`: drawn on the price chart although the script has a pane of its own.
    pub forced: bool,
}

/// One cell of a `table`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableCellOut {
    /// Text of the cell.
    pub text: String,
    /// Background colour as rrggbbaa; `None` leaves it transparent.
    pub bgcolor: Option<u32>,
    /// Text colour as rrggbbaa; `None` uses the default.
    pub text_colour: Option<u32>,
    /// `size.*` name of the text.
    pub text_size: String,
    /// Horizontal text alignment: `left`, `center` or `right`.
    pub halign: String,
    /// Text shown when the pointer rests on the cell; empty for none.
    pub tooltip: String,
}

/// One `table.new()` that is still on the chart: a panel fixed to a corner or side.
#[derive(Clone, Debug, PartialEq)]
pub struct TableOut {
    /// e.g. `"top_right"`, `"bottom_left"`, `"middle_center"`.
    pub position: String,
    /// Number of columns.
    pub columns: usize,
    /// Number of rows.
    pub rows: usize,
    /// Background colour as rrggbbaa; `None` leaves it transparent.
    pub bgcolor: Option<u32>,
    /// Colour of the lines between cells as rrggbbaa.
    pub border_colour: Option<u32>,
    /// Colour of the outer frame as rrggbbaa.
    pub frame_colour: Option<u32>,
    /// Row-major `rows * columns`.
    pub cells: Vec<TableCellOut>,
    /// Merged spans: start column, start row, end column, end row.
    pub merges: Vec<(usize, usize, usize, usize)>,
    /// `force_overlay`: drawn on the price chart although the script has a pane of its own.
    pub forced: bool,
}

/// One `polyline.new()` that is still on the chart.
#[derive(Clone, Debug, PartialEq)]
pub struct PolylineOut {
    /// Points as (bar place, price), in drawing order.
    pub points: Vec<(f64, f64)>,
    /// The last point joins back to the first.
    pub closed: bool,
    /// Line colour as rrggbbaa.
    pub colour: u32,
    /// Fill colour inside the shape as rrggbbaa; `None` for no fill.
    pub fill: Option<u32>,
    /// Line width in pixels.
    pub width: f64,
    /// `line.style_*` name of the line.
    pub style: String,
    /// `force_overlay`: drawn on the price chart although the script has a pane of its own.
    pub forced: bool,
}

/// A ZoneTrading extension (`zt.position`) drawing: read-only Position tool output.
#[derive(Clone, Debug, PartialEq)]
pub struct PositionOut {
    /// Left edge as a bar place.
    pub x1: f64,
    /// Right edge as a bar place.
    pub x2: f64,
    /// The script gives its x in bar times (xloc.bar_time), kept here as bar places.
    pub by_time: bool,
    /// The right edge follows the current bar instead of staying at `x2`.
    pub extend_from_current: bool,
    /// Entry price.
    pub entry: f64,
    /// Stop-loss price.
    pub stop: f64,
    /// Take-profit price.
    pub target: f64,
    /// Reward-to-risk ratio between target and stop.
    pub reward_risk: f64,
    /// Moving the stop or target keeps this ratio.
    pub lock_reward_risk: bool,
    /// `"long"` or `"short"`.
    pub side: String,
    /// Colour of the profit area as rrggbbaa.
    pub profit_color: u32,
    /// Colour of the loss area as rrggbbaa.
    pub loss_color: u32,
    /// Opacity of the profit area, 0 to 1.
    pub profit_opacity: f64,
    /// Opacity of the loss area, 0 to 1.
    pub loss_opacity: f64,
    /// `gradient` or `solid` fill of the two areas.
    pub fill_style: String,
    /// The profit and loss areas are filled.
    pub show_fills: bool,
    /// The two areas have a border.
    pub show_borders: bool,
    /// Opacity of the borders, 0 to 1.
    pub border_opacity: f64,
    /// Colour of the entry line as rrggbbaa.
    pub entry_line_color: u32,
    /// Width of the entry line in pixels.
    pub entry_line_width: f64,
    /// `solid`, `dotted` or `dashed` entry line.
    pub entry_line_style: String,
    /// Colour of the stop line as rrggbbaa; `None` uses the loss colour.
    pub stop_line_color: Option<u32>,
    /// Width of the stop line in pixels.
    pub stop_line_width: f64,
    /// `solid`, `dotted` or `dashed` stop line.
    pub stop_line_style: String,
    /// The stop line is drawn.
    pub stop_line_visible: bool,
    /// Colour of the target line as rrggbbaa; `None` uses the profit colour.
    pub target_line_color: Option<u32>,
    /// Width of the target line in pixels.
    pub target_line_width: f64,
    /// `solid`, `dotted` or `dashed` target line.
    pub target_line_style: String,
    /// The target line is drawn.
    pub target_line_visible: bool,
    /// Shades how far price has moved from the entry.
    pub show_progress_fill: bool,
    /// Opacity of that progress shading, 0 to 1.
    pub progress_opacity: f64,
    /// Width of the progress shading in pixels.
    pub progress_width: f64,
    /// Text shown on the entry line instead of the default.
    pub entry_label: Option<String>,
    /// Text shown on the stop line instead of the default.
    pub stop_label: Option<String>,
    /// Text shown on the target line instead of the default.
    pub target_label: Option<String>,
    /// The statistics show the entry, stop and target prices.
    pub show_prices: bool,
    /// The statistics show the reward-to-risk ratio.
    pub show_risk_reward: bool,
    /// The statistics show distances in ticks.
    pub show_ticks: bool,
    /// The statistics show distances in percent.
    pub show_percent: bool,
    /// The statistics show amounts in account currency.
    pub show_cash: bool,
    /// The statistics show the position size.
    pub show_quantity: bool,
    /// The statistics show the open profit or loss.
    pub show_pnl: bool,
    /// The statistics show whether the position is open, won or lost.
    pub show_status: bool,
    /// `always` or `off`: when the statistics box is shown.
    pub stats_visibility: String,
    /// `full` or `compact` statistics box.
    pub stats_format: String,
    /// `all` or `off`: price tags on the price axis.
    pub axis_labels: String,
    /// Text size of the labels in pixels.
    pub font_size: f64,
    /// Account balance the size and cash amounts are worked out from.
    pub account_size: f64,
    /// `percent`, `cash` or `quantity`: how the risk is set.
    pub risk_mode: String,
    /// Risk as a percent of the account, for `percent`.
    pub risk_pct: f64,
    /// Risk in account currency, for `cash`.
    pub risk_amount: f64,
    /// Position size, for `quantity`.
    pub quantity: f64,
    /// Units in one lot.
    pub lot_size: f64,
    /// Account-currency value of one point of price.
    pub point_value: f64,
    /// Least price step.
    pub tick_size: f64,
    /// Leverage used for the margin figure.
    pub leverage: f64,
    /// Commission per lot, in account currency.
    pub commission_per_lot: f64,
    /// Slippage assumed on fills, in ticks.
    pub slippage_ticks: f64,
    /// Step the position size is rounded to.
    pub quantity_step: f64,
    /// Decimals shown for the position size.
    pub quantity_precision: u32,
    /// `force_overlay`: drawn on the price chart although the script has a pane of its own.
    pub forced: bool,
}

/// Everything a script run draws and declares, for the chart and the editor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    /// What the script declares about itself.
    pub declaration: Declaration,
    /// What was repaired or upgraded in the text before it compiled.
    pub notes: Vec<Note>,
    /// The script's inputs, in the order they appear.
    pub inputs: Vec<InputSpec>,
    /// `plot()` series.
    pub plots: Vec<PlotOut>,
    /// `hline()` lines.
    pub hlines: Vec<HlineOut>,
    /// `plotshape`, `plotchar` and `plotarrow` marks.
    pub shapes: Vec<ShapeOut>,
    /// `bgcolor()` per bar as rrggbbaa; `None` leaves that bar alone.
    pub backgrounds: Vec<Option<u32>>,
    /// `bgcolor(force_overlay = true)` of a script in its own pane: the price chart's.
    pub forced_backgrounds: Vec<Option<u32>>,
    /// `barcolor()` per bar as rrggbbaa; `None` keeps the candle's own colour.
    pub bar_colours: Vec<Option<u32>>,
    /// `fill()` areas.
    pub fills: Vec<FillOut>,
    /// Drawings that are still there after the last bar; `None` once deleted.
    pub labels: Vec<Option<LabelOut>>,
    /// Lines still on the chart after the last bar; `None` once deleted.
    pub lines: Vec<Option<LineOut>>,
    /// Boxes still on the chart after the last bar; `None` once deleted.
    pub boxes: Vec<Option<BoxOut>>,
    /// Tables still on the chart after the last bar; `None` once deleted.
    pub tables: Vec<Option<TableOut>>,
    /// Polylines still on the chart after the last bar; `None` once deleted.
    pub polylines: Vec<Option<PolylineOut>>,
    /// Linefills still on the chart after the last bar; `None` once deleted.
    pub linefills: Vec<Option<LinefillOut>>,
    /// `zt.position` drawings still on the chart after the last bar; `None` once deleted.
    pub positions: Vec<Option<PositionOut>>,
    /// `plotcandle` and `plotbar` series.
    pub candle_plots: Vec<CandlePlotOut>,
    /// Candles `request.*` calls read, whether they came or not: the ticker as the script
    /// names it, in capitals (empty for the chart's own symbol), and the seconds of one candle.
    pub wants: Vec<(String, i64)>,
    /// The strategy's filled orders, for its marks on the chart.
    pub orders: Vec<OrderMark>,
    /// Problems that did not stop the script (a name it does not know gives `na`):
    /// each message once, with the line it was first met on.
    pub warnings: Vec<Problem>,
}

/// A filled strategy order: where, which way, whether it opened trades, its signal and size.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderMark {
    /// Index of the bar the order filled on.
    pub bar: usize,
    /// A buy (otherwise a sell).
    pub buy: bool,
    /// Opened or added to a trade (otherwise closed or reduced one).
    pub entry: bool,
    /// The order's id or comment, shown with its mark.
    pub signal: String,
    /// Quantity filled.
    pub qty: f64,
}

impl Output {
    /// Makes room for this many bars in every per-bar list.
    fn grow(&mut self, bars: usize) {
        self.backgrounds.resize(bars, None);
        self.forced_backgrounds.resize(bars, None);
        self.bar_colours.resize(bars, None);
        for one in &mut self.plots {
            one.values.resize(bars, f64::NAN);
            one.colours.resize(bars, None);
        }
        for one in &mut self.fills {
            one.colours.resize(bars, None);
        }
        for one in &mut self.candle_plots {
            one.bars.resize(bars, None);
            one.colours.resize(bars, None);
            one.wicks.resize(bars, None);
            one.borders.resize(bars, None);
        }
    }

    fn new(bars: usize) -> Self {
        Self {
            backgrounds: vec![None; bars],
            forced_backgrounds: vec![None; bars],
            bar_colours: vec![None; bars],
            declaration: Declaration {
                kind: "indicator".into(),
                title: "Pine Script".into(),
                overlay: false,
                max_positions_count: 50,
                ..Declaration::default()
            },
            ..Self::default()
        }
    }
}

/// The longest script Pine reads.
const MOST_SOURCE: usize = 200_000;

/// Something changed in a script's text before it compiled.
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    /// Written `\n` sequences turned into real line breaks.
    EscapedNewlines,
    /// Markdown code fences (```) removed.
    Fences,
    /// Curly quotes turned into straight ones.
    SmartQuotes,
    /// Non-breaking and other unusual spaces turned into plain spaces.
    UnicodeSpaces,
    /// A v1–v4 script brought to v5 words.
    Upgraded(u32),
    /// v4 names inside a v5 or v6 script.
    Renamed(Vec<String>),
    /// `transp` or `when =`, which v5 and v6 removed.
    RemovedArguments,
    /// `&&`, `||` and `!` turned into `and`, `or` and `not`.
    COperators,
    /// `/* … */` comments turned into `//` comments.
    BlockComments,
    /// Semicolons at the end of lines removed.
    Semicolons,
    /// Words from other languages (`elif`, `null`, `None`, `True`, `False`) turned into Pine's.
    ForeignWords,
    /// Blocks indented with two spaces brought to four.
    Reindented,
}

/// A script read into a tree, ready to run on any candles.
#[derive(Clone, Debug)]
pub struct Script {
    pub(crate) program: Vec<source::parser::Stmt>,
    /// What was repaired or upgraded before the script compiled, for the editor to show.
    pub notes: Vec<Note>,
}

/// Reads a script after cleaning what chat pages and clipboards leave in it and bringing
/// v1–v4 words up to v5. Forms TradingView rejects (C operators, two-space blocks) are
/// repaired only when the script does not compile as written.
pub fn compile(source: &str) -> Result<Script, Problem> {
    if source.chars().count() > MOST_SOURCE {
        let message = "The script is too long: at most 200,000 characters".into();
        return Err(Problem { line: 0, message });
    }
    let (clean, mut notes) = source::prepare::prepare(source);
    let mut first_problem = None;
    for (candidate, more) in source::prepare::candidates(&clean) {
        match parse(&candidate) {
            Ok(program) => {
                notes.extend(more);
                return Ok(Script { program, notes });
            }
            Err(problem) => {
                first_problem.get_or_insert(problem);
            }
        }
    }
    Err(first_problem.unwrap_or(Problem {
        line: 0,
        message: "Empty script".into(),
    }))
}

fn parse(source: &str) -> Result<Vec<source::parser::Stmt>, Problem> {
    let tokens = source::lexer::lex(source)?;
    Ok(source::parser::parse(tokens)?.0)
}

/// What the script runs on besides its candles.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    /// Ticker of the chart's symbol, as `syminfo.tickerid` gives it.
    pub symbol: &'a str,
    /// The chart's interval as Pine writes it: `1`, `60`, `D`, `W`, `M`.
    pub period: &'a str,
    /// The least price step.
    pub tick: f64,
}

/// Runs a compiled script over these candles with the saved input values, and higher-interval
/// candles too when the script declares its own `timeframe`. Fails when the script stops on an error.
pub fn run(
    script: &Script,
    candles: &[Candle],
    saved: &Map<String, Json>,
    context: Context<'_>,
) -> Result<Output, Problem> {
    let mut run = run::eval::Run::new(
        Rc::from(candles),
        Rc::new(saved.clone()),
        Rc::from(context.symbol),
        Rc::from(context.period),
        context.tick,
    );
    run.run(&script.program)?;
    let mut out = run.finish();
    if let Some(frame) = run::frame::frame_of(&out.declaration, context.period) {
        let mapping = run::frame::map(candles, &frame, context.period, None);
        let higher = Context {
            period: &frame.period,
            ..context
        };
        let mut run = run::eval::Run::new(
            Rc::from(mapping.candles.as_slice()),
            Rc::new(saved.clone()),
            Rc::from(higher.symbol),
            Rc::from(higher.period),
            higher.tick,
        );
        run.run(&script.program)?;
        out = mapping.remap(run.finish());
    }
    out.notes = script.notes.clone();
    Ok(out)
}

/// An interval of this many seconds as Pine writes it: `1`, `60`, `D`, `W`, `M`.
pub fn period_of_seconds(seconds: i64) -> String {
    match seconds {
        s if s < 60 => format!("{s}S"),
        s if s < 86_400 => (s / 60).to_string(),
        86_400 => "D".into(),
        s if s % 2_592_000 == 0 => format!("{}M", s / 2_592_000).replace("1M", "M"),
        s if s % 604_800 == 0 => format!("{}W", s / 604_800).replace("1W", "W"),
        s => format!("{}D", s / 86_400),
    }
}

/// The interval of a chart, `5m` or `4h`, as Pine writes it.
pub fn period_of(label: &str) -> String {
    let (number, unit) = label.split_at(label.len().saturating_sub(1));
    let count: i64 = number.parse().unwrap_or(1);
    match unit {
        "s" => format!("{count}S"),
        "m" => count.to_string(),
        "h" => (count * 60).to_string(),
        "d" if count == 1 => "D".into(),
        "d" => format!("{count}D"),
        "w" if count == 1 => "W".into(),
        "w" => format!("{count}W"),
        "M" if count == 1 => "M".into(),
        "M" => format!("{count}M"),
        _ => label.to_string(),
    }
}

/// What `extensions.pine` keeps after a script is applied, as the old app writes it.
pub fn document(source: &str, output: &Output) -> Json {
    let inputs: Vec<Json> = output.inputs.iter().map(input_json).collect();
    json!({
        "source": source,
        "title": output.declaration.title,
        "overlay": output.declaration.overlay,
        "kind": output.declaration.kind,
        "inputs": inputs,
    })
}

fn input_json(input: &InputSpec) -> Json {
    let mut found = Map::new();
    found.insert("id".into(), input.id.clone().into());
    found.insert("kind".into(), input.kind.clone().into());
    found.insert("title".into(), input.title.clone().into());
    found.insert("defval".into(), input.usual.clone());
    if let Some(source) = &input.source {
        found.insert("sourceName".into(), source.clone().into());
    }
    if let Some(group) = &input.group {
        found.insert("group".into(), group.clone().into());
    }
    if let Some(tooltip) = &input.tooltip {
        found.insert("tooltip".into(), tooltip.clone().into());
    }
    for (key, value) in [("min", input.min), ("max", input.max), ("step", input.step)] {
        if let Some(value) = value {
            found.insert(key.into(), json!(value));
        }
    }
    if !input.options.is_empty() {
        found.insert("options".into(), input.options.clone().into());
    }
    Json::Object(found)
}

/// The input values to keep when a script changes: the old value of an input with the same
/// kind and title, otherwise its default.
pub fn carry_inputs(
    old_values: &Map<String, Json>,
    old_specs: &[Json],
    output: &Output,
) -> Map<String, Json> {
    let mut values = Map::new();
    for input in &output.inputs {
        let matches = |spec: &&Json| {
            spec.get("kind").and_then(Json::as_str) == Some(input.kind.as_str())
                && spec.get("title").and_then(Json::as_str) == Some(input.title.as_str())
                && spec.get("group").and_then(Json::as_str) == input.group.as_deref()
        };
        let same: Vec<&Json> = old_specs.iter().filter(matches).collect();
        let old = same
            .iter()
            .find(|spec| spec.get("id").and_then(Json::as_str) == Some(input.id.as_str()))
            .or(if same.len() == 1 { same.first() } else { None })
            .and_then(|spec| spec.get("id").and_then(Json::as_str))
            .and_then(|id| old_values.get(id));
        let usual = match &input.source {
            Some(source) => Json::from(source.clone()),
            None => input.usual.clone(),
        };
        values.insert(input.id.clone(), old.cloned().unwrap_or(usual));
    }
    values
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
