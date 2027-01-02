//! What Zoni AI may do: the app's look, its workspaces, chart settings and indicators, the
//! guides, and writing Pine for the editor.
//! Nothing here reads prices for advice, draws on a chart or trades. Every change waits for the
//! person's yes; only [`Command::GetState`] runs on its own.
use crate::analysis::{DrawItem, FocusArea, MAX_DRAW_ITEMS};
use serde_json::{json, Map, Value};
use zt_application::chart_settings::{Key, Kind, Reach, Scope, KEYS};
use zt_core::{
    layout::arrangement::{Arrangement, BOARD, MOST_CHARTS},
    market::{ChartKind, Timeframe},
    time::time_zone,
};
use zt_studies::{self as indicators, Definition, Setting};

/// Which Zoni drawings to delete.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeleteTarget {
    /// These ids.
    Ids(Vec<String>),
    /// Every drawing Zoni made on the chart.
    ZoniAll,
    /// Every Zoni drawing of one analysis group.
    Group(String),
}

/// One tool as the providers are told about it.
pub struct ToolSpec {
    /// Name of the tool.
    pub name: &'static str,
    /// What the model is told it does.
    pub description: &'static str,
    /// JSON Schema of its arguments.
    pub schema: Value,
}

/// A chart layout Zoni can set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Layout {
    /// One of the app's named layouts.
    Preset(Arrangement),
    /// Columns × rows of equal charts, at most [`MOST_CHARTS`] in all.
    Grid {
        /// Columns.
        columns: usize,
        /// Rows.
        rows: usize,
    },
    /// Charts drawn one by one on the board of [`BOARD`] × [`BOARD`] cells.
    Blocks(Vec<zt_core::layout::arrangement::Block>),
}

/// The layer of the chart settings a change is written to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingLayer {
    /// Every chart.
    All,
    /// Every chart of the chart's symbol.
    Symbol,
    /// The chart's symbol at the chart's timeframe only.
    Timeframe,
}

impl SettingLayer {
    fn word(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Symbol => "symbol",
            Self::Timeframe => "symbol_timeframe",
        }
    }

    /// A stand-in scope of the same kind, to ask a key whether it may live there.
    fn scope(self) -> Scope {
        match self {
            Self::All => Scope::General,
            Self::Symbol => Scope::Symbol(String::new()),
            Self::Timeframe => Scope::Pair(String::new(), "1h"),
        }
    }
}

/// The guides of Zoni the person can be shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guide {
    /// The tour of the app.
    App,
    /// The tour of the chart settings dialog.
    ChartSettings,
    /// The tour of the Pine editor.
    PineEditor,
}

/// What Zoni asks the app to do, checked and ready to run.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// The app as it is now: workspaces, charts, settings and sources.
    GetState,
    /// What the app's Pine engine runs, all of it or the names with `search` in them.
    PineReference {
        /// Only the names with this in them; `None` is all of them.
        search: Option<String>,
    },
    /// The drawing rail's tools an AI may draw with, and their points.
    DrawingTools,
    /// Every chart setting of a chart: its value, where it comes from and what it takes.
    GetChartSettings {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
    },
    /// Changes one chart setting; a `None` value makes it follow the layer under it again.
    ChartSetting {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// The layer it is written to.
        layer: SettingLayer,
        /// The setting.
        key: Key,
        /// Its new value.
        value: Option<Value>,
    },
    /// The time zone of every chart, as the app names it.
    TimeZone(String),
    /// Timeframes put on or taken off the toolbar; `only` sets the whole list instead.
    FavouriteTimeframes {
        /// Timeframes to add.
        add: Vec<Timeframe>,
        /// Timeframes to remove.
        remove: Vec<Timeframe>,
        /// The whole list instead; `None` keeps the list and applies `add` and `remove`.
        only: Option<Vec<Timeframe>>,
    },
    /// Adds an indicator to a chart.
    AddIndicator {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// Id of its definition, such as `builtin.ema`.
        definition: &'static str,
        /// Inputs to set, by key; the rest keep their defaults.
        inputs: Vec<(String, Value)>,
    },
    /// Inputs of an indicator already on the chart, found by its id or its name.
    IndicatorInputs {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// Id or name of the indicator.
        indicator: String,
        /// Inputs to set, by key.
        inputs: Vec<(String, Value)>,
    },
    /// Removes an indicator from a chart.
    RemoveIndicator {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// Id or name of the indicator.
        indicator: String,
    },
    /// Opens one of Zoni's guides.
    OpenGuide(Guide),
    /// Closes whichever of Zoni's guides is open.
    CloseGuide,
    /// Deletes a workspace by name for good (never the last one).
    DeleteWorkspace(String),
    /// Light or dark theme.
    Theme {
        /// Light; otherwise dark.
        light: bool,
    },
    /// `None` is the theme's own accent.
    Accent(Option<u32>),
    /// How large the whole interface is drawn on this device: a percent of the system's
    /// scale, or `None` for Auto.
    InterfaceSize(Option<u16>),
    /// The app's language.
    Language {
        /// Vietnamese; otherwise English.
        vietnamese: bool,
    },
    /// Sets the layout of the charts.
    Layout(Layout),
    /// Counted from 0.
    FocusChart(usize),
    /// Enlarges one chart of several over the others, or gives the room back to all.
    ZoomChart {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// Enlarged; otherwise back among the others.
        on: bool,
    },
    /// Sets the timeframe of a chart.
    Timeframe {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// The new timeframe.
        timeframe: Timeframe,
    },
    /// Sets the chart type of a chart.
    ChartType {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// The new chart type.
        kind: ChartKind,
    },
    /// Opens a symbol on a chart.
    Symbol {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// Ticker of the symbol.
        symbol: String,
        /// `mt5`, or a source name from get_state's `sources`.
        source: Option<String>,
    },
    /// Makes a new workspace, with this name or the usual one.
    NewWorkspace(Option<String>),
    /// Renames the open workspace.
    RenameWorkspace(String),
    /// Makes a copy of the open workspace.
    DuplicateWorkspace,
    /// Opens the workspace with this name.
    SelectWorkspace(String),
    /// 0 off, 1 top, 2 bottom.
    QuickTradeBar(u8),
    /// Opens the Pine editor with this script for the chosen chart; the person adds it.
    WritePine {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// The Pine source.
        source: String,
    },
    /// Read-only multi-timeframe OHLCV candles (bounded to ~40 KB).
    GetCandles {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// Timeframes to read; empty is the chart's own.
        timeframes: Vec<Timeframe>,
        /// Candles per timeframe, 1 to 500.
        count: usize,
        /// Only candles before this time, seconds since 1970.
        before: Option<i64>,
    },
    /// Read-only chart snapshot: visible range, current price, indicators, drawings, optional structure.
    GetChartContext {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// Adds swings, breaks, gaps and liquidity to the snapshot.
        include_structure: bool,
    },
    /// A picture of one chart as it is on screen now (only the chart, no account panels).
    ScreenshotChart {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
    },
    /// Read-only order flow (buy/sell volume, delta, POC per bar) from loaded footprints.
    GetOrderFlow {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// Newest bars to return, 1 to 200.
        count: usize,
    },
    /// Read-only economic calendar the app already loaded (this week).
    GetCalendar {
        /// Country/currency codes to keep, such as `USD`; empty keeps the chart symbol's.
        currencies: Vec<String>,
        /// Lowest impact kept: `High`, `Medium` or `Low`.
        min_impact: String,
    },
    /// Read-only market structure on closed candles (swings, BOS/CHoCH, FVG, OB, EQH/EQL, PDH/PDL).
    GetMarketStructure {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// Single timeframe to read; `None` is the chart's own (when `timeframes` is also empty).
        timeframe: Option<Timeframe>,
        /// Multiple timeframes to read in one call (e.g. `["1d","4h","1h"]`).
        timeframes: Vec<Timeframe>,
        /// Closed candles to read, 20 to 500.
        count: usize,
        /// Candles on the left that make a swing, 1 to 20.
        pivot_left: usize,
        /// Candles on the right that make a swing, 1 to 20.
        pivot_right: usize,
    },
    /// Draws up to 20 Zoni-authored analysis shapes in one batch (with optional viewport focus).
    Draw {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// Where to scroll and zoom first; `None` stays where the chart is.
        focus: Option<FocusArea>,
        /// Validated items or parse error strings for skipped items.
        items: Vec<Result<DrawItem, String>>,
        /// The analysis these drawings belong to, so they can be removed together.
        group: Option<String>,
    },
    /// Updates fields of an existing Zoni-authored unlocked drawing.
    UpdateDrawing {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// Id of the drawing.
        id: String,
        /// Fields to change, as the drawing saves them.
        fields: Map<String, Value>,
    },
    /// Deletes Zoni-authored unlocked drawings by id or all Zoni drawings (`"zoni_all"`).
    DeleteDrawings {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// The ids, or every Zoni drawing.
        target: DeleteTarget,
    },
    /// Smoothly scrolls and zooms a chart to a time/price window.
    FocusArea {
        /// The chart, counted from 0; `None` is the active chart.
        chart: Option<usize>,
        /// The time and price window.
        area: FocusArea,
    },
}

impl Command {
    /// Runs without asking: it only reads.
    pub fn is_read_only(&self) -> bool {
        matches!(
            self,
            Self::GetState
                | Self::DrawingTools
                | Self::GetChartSettings { .. }
                | Self::PineReference { .. }
                | Self::GetCandles { .. }
                | Self::GetChartContext { .. }
                | Self::GetMarketStructure { .. }
                | Self::GetCalendar { .. }
                | Self::GetOrderFlow { .. }
                | Self::ScreenshotChart { .. }
        )
    }

    /// The chart a step is about, counted from 0, when it names one.
    pub fn chart(&self) -> Option<usize> {
        match self {
            Self::FocusChart(chart) => Some(*chart),
            Self::ZoomChart { chart, .. }
            | Self::Timeframe { chart, .. }
            | Self::ChartType { chart, .. }
            | Self::Symbol { chart, .. }
            | Self::WritePine { chart, .. }
            | Self::GetChartSettings { chart }
            | Self::ChartSetting { chart, .. }
            | Self::AddIndicator { chart, .. }
            | Self::IndicatorInputs { chart, .. }
            | Self::RemoveIndicator { chart, .. }
            | Self::GetCandles { chart, .. }
            | Self::GetChartContext { chart, .. }
            | Self::GetMarketStructure { chart, .. }
            | Self::GetOrderFlow { chart, .. }
            | Self::ScreenshotChart { chart }
            | Self::Draw { chart, .. }
            | Self::UpdateDrawing { chart, .. }
            | Self::DeleteDrawings { chart, .. }
            | Self::FocusArea { chart, .. } => *chart,
            _ => None,
        }
    }

    /// One line for the list the person confirms.
    pub fn describe(&self, vietnamese: bool) -> String {
        let say = |en: String, vi: String| if vietnamese { vi } else { en };
        let on = |chart: &Option<usize>| match chart {
            Some(chart) if vietnamese => format!(" (chart {})", chart + 1),
            Some(chart) => format!(" (chart {})", chart + 1),
            None => String::new(),
        };
        match self {
            Self::GetState => say(
                "Read the current setup".into(),
                "Đọc thiết lập hiện tại".into(),
            ),
            Self::CloseGuide => say("Close the guide".into(), "Đóng hướng dẫn".into()),
            Self::InterfaceSize(percent) => {
                let size = percent.map(|one| format!("{one}%"));
                say(
                    format!("Interface size {}", size.clone().unwrap_or("Auto".into())),
                    format!("Cỡ giao diện {}", size.unwrap_or("Tự động".into())),
                )
            }
            Self::DrawingTools => say(
                "Read the drawing tools".into(),
                "Đọc danh sách công cụ vẽ".into(),
            ),
            Self::DeleteWorkspace(name) => say(
                format!("Delete workspace {name}"),
                format!("Xoá workspace {name}"),
            ),
            Self::PineReference { .. } => {
                say("Read the Pine reference".into(), "Đọc tài liệu Pine".into())
            }
            Self::GetChartSettings { chart } => say(
                format!("Read the chart settings{}", on(chart)),
                format!("Đọc cài đặt chart{}", on(chart)),
            ),
            Self::ChartSetting {
                chart,
                layer,
                key,
                value,
            } => {
                let shown = value
                    .as_ref()
                    .map_or("default".to_string(), |one| match one {
                        Value::String(text) => text.clone(),
                        other => other.to_string(),
                    });
                let (en, vi) = match layer {
                    SettingLayer::All => ("all charts", "mọi chart"),
                    SettingLayer::Symbol => ("this symbol", "mã này"),
                    SettingLayer::Timeframe => ("this symbol and timeframe", "mã và khung này"),
                };
                let shown_vi = if value.is_none() {
                    "mặc định".into()
                } else {
                    shown.clone()
                };
                say(
                    format!(
                        "Chart setting {} = {shown} ({en}){}",
                        key.as_str(),
                        on(chart)
                    ),
                    format!(
                        "Cài đặt chart {} = {shown_vi} ({vi}){}",
                        key.as_str(),
                        on(chart)
                    ),
                )
            }
            Self::TimeZone(zone) => say(format!("Time zone: {zone}"), format!("Múi giờ: {zone}")),
            Self::FavouriteTimeframes { add, remove, only } => {
                let list = |all: &[Timeframe]| {
                    let names: Vec<&str> = all.iter().map(|one| one.as_str()).collect();
                    names.join(", ")
                };
                let mut en = Vec::new();
                let mut vi = Vec::new();
                if let Some(only) = only {
                    en.push(format!("only {}", list(only)));
                    vi.push(format!("chỉ {}", list(only)));
                }
                if !add.is_empty() {
                    en.push(format!("add {}", list(add)));
                    vi.push(format!("thêm {}", list(add)));
                }
                if !remove.is_empty() {
                    en.push(format!("remove {}", list(remove)));
                    vi.push(format!("bỏ {}", list(remove)));
                }
                say(
                    format!("Toolbar timeframes: {}", en.join("; ")),
                    format!("Khung thời gian yêu thích: {}", vi.join("; ")),
                )
            }
            Self::AddIndicator {
                chart,
                definition,
                inputs,
            } => {
                let name = indicators::definition(definition).map_or(*definition, |one| one.name);
                let set = inputs_text(inputs);
                say(
                    format!("Add {name}{set}{}", on(chart)),
                    format!("Thêm {name}{set}{}", on(chart)),
                )
            }
            Self::IndicatorInputs {
                chart,
                indicator,
                inputs,
            } => {
                let set = inputs_text(inputs);
                say(
                    format!("Set {indicator}{set}{}", on(chart)),
                    format!("Chỉnh {indicator}{set}{}", on(chart)),
                )
            }
            Self::RemoveIndicator { chart, indicator } => say(
                format!("Remove {indicator}{}", on(chart)),
                format!("Gỡ {indicator}{}", on(chart)),
            ),
            Self::OpenGuide(guide) => {
                let (en, vi) = match guide {
                    Guide::App => ("the app's tour", "hướng dẫn app"),
                    Guide::ChartSettings => ("the chart settings guide", "hướng dẫn cài đặt chart"),
                    Guide::PineEditor => ("the Pine editor guide", "hướng dẫn Pine editor"),
                };
                say(format!("Open {en}"), format!("Mở {vi}"))
            }
            Self::Theme { light } => say(
                format!("Theme: {}", if *light { "light" } else { "dark" }),
                format!("Giao diện: {}", if *light { "sáng" } else { "tối" }),
            ),
            Self::Accent(Some(colour)) => say(
                format!("Accent #{colour:06X}"),
                format!("Màu nhấn #{colour:06X}"),
            ),
            Self::Accent(None) => say("Default accent".into(), "Màu nhấn mặc định".into()),
            Self::Language { vietnamese: vi } => say(
                format!("Language: {}", if *vi { "Vietnamese" } else { "English" }),
                format!("Ngôn ngữ: {}", if *vi { "Tiếng Việt" } else { "English" }),
            ),
            Self::Layout(Layout::Preset(one)) => {
                let count = one
                    .cells()
                    .iter()
                    .flat_map(|row| row.iter())
                    .max()
                    .map_or(1, |n| n + 1);
                say(
                    format!(
                        "Layout: {count} chart{} ({})",
                        if count == 1 { "" } else { "s" },
                        one.as_str()
                    ),
                    format!("Bố cục: {count} chart ({})", one.as_str()),
                )
            }
            Self::Layout(Layout::Grid { columns, rows }) => say(
                format!("Layout: {columns}×{rows} charts"),
                format!("Bố cục: lưới {columns}×{rows} chart"),
            ),
            Self::Layout(Layout::Blocks(blocks)) => say(
                format!("Layout: {} drawn charts", blocks.len()),
                format!("Bố cục: tự vẽ {} chart", blocks.len()),
            ),
            Self::FocusChart(chart) => say(
                format!("Select chart {}", chart + 1),
                format!("Chọn chart {}", chart + 1),
            ),
            Self::ZoomChart { chart, on: true } => say(
                format!("Enlarge chart{}", on(chart)),
                format!("Phóng to chart{}", on(chart)),
            ),
            Self::ZoomChart { on: false, .. } => say(
                "Back to all charts".to_string(),
                "Trở lại tất cả chart".to_string(),
            ),
            Self::Timeframe { chart, timeframe } => say(
                format!("Timeframe {}{}", timeframe.as_str(), on(chart)),
                format!("Khung {}{}", timeframe.as_str(), on(chart)),
            ),
            Self::ChartType { chart, kind } => say(
                format!("Chart type: {}{}", kind.as_str(), on(chart)),
                format!("Kiểu chart: {}{}", kind.as_str(), on(chart)),
            ),
            Self::Symbol {
                chart,
                symbol,
                source,
            } => {
                let from = source
                    .as_deref()
                    .map_or(String::new(), |one| format!(" ({})", one.to_uppercase()));
                say(
                    format!("Symbol {symbol}{from}{}", on(chart)),
                    format!("Mã {symbol}{from}{}", on(chart)),
                )
            }
            Self::NewWorkspace(Some(name)) => say(
                format!("New workspace “{name}”"),
                format!("Workspace mới “{name}”"),
            ),
            Self::NewWorkspace(None) => say("New workspace".into(), "Workspace mới".into()),
            Self::RenameWorkspace(name) => say(
                format!("Rename workspace to “{name}”"),
                format!("Đổi tên workspace thành “{name}”"),
            ),
            Self::DuplicateWorkspace => say(
                "Duplicate this workspace".into(),
                "Nhân bản workspace này".into(),
            ),
            Self::SelectWorkspace(name) => say(
                format!("Open workspace “{name}”"),
                format!("Mở workspace “{name}”"),
            ),
            Self::QuickTradeBar(place) => {
                let (en, vi) = match place {
                    1 => ("top", "trên"),
                    2 => ("bottom", "dưới"),
                    _ => ("off", "tắt"),
                };
                say(
                    format!("Quick Buy/Sell bar: {en}"),
                    format!("Thanh Buy/Sell nhanh: {vi}"),
                )
            }
            Self::WritePine { chart, source } => {
                let lines = source.lines().count();
                say(
                    format!(
                        "Open a Pine script ({lines} lines) in the editor{}",
                        on(chart)
                    ),
                    format!("Mở script Pine ({lines} dòng) trong editor{}", on(chart)),
                )
            }
            Self::GetCandles { chart, .. } => say(
                format!("Read candles{}", on(chart)),
                format!("Đọc dữ liệu nến{}", on(chart)),
            ),
            Self::GetChartContext { chart, .. } => say(
                format!("Read chart context{}", on(chart)),
                format!("Đọc ngữ cảnh chart{}", on(chart)),
            ),
            Self::ScreenshotChart { chart } => say(
                format!("Take a picture of the chart{}", on(chart)),
                format!("Chụp ảnh chart{}", on(chart)),
            ),
            Self::GetOrderFlow { chart, .. } => say(
                format!("Read order flow{}", on(chart)),
                format!("Đọc dòng lệnh{}", on(chart)),
            ),
            Self::GetCalendar { .. } => say(
                "Read the economic calendar".to_string(),
                "Đọc lịch kinh tế".to_string(),
            ),
            Self::GetMarketStructure { chart, .. } => say(
                format!("Read market structure{}", on(chart)),
                format!("Đọc cấu trúc thị trường{}", on(chart)),
            ),
            Self::Draw { chart, items, .. } => {
                let n = items.iter().filter(|one| one.is_ok()).count();
                say(
                    format!("Draw {n} analysis item(s){}", on(chart)),
                    format!("Vẽ {n} đối tượng phân tích{}", on(chart)),
                )
            }
            Self::UpdateDrawing { chart, id, .. } => say(
                format!("Update Zoni drawing {id}{}", on(chart)),
                format!("Cập nhật hình vẽ Zoni {id}{}", on(chart)),
            ),
            Self::DeleteDrawings { chart, target } => match target {
                DeleteTarget::ZoniAll => say(
                    format!("Delete all Zoni drawings{}", on(chart)),
                    format!("Xoá toàn bộ hình vẽ Zoni{}", on(chart)),
                ),
                DeleteTarget::Group(group) => say(
                    format!("Delete Zoni analysis `{group}`{}", on(chart)),
                    format!("Xoá nhóm phân tích Zoni `{group}`{}", on(chart)),
                ),
                DeleteTarget::Ids(ids) => say(
                    format!("Delete {} Zoni drawing(s){}", ids.len(), on(chart)),
                    format!("Xoá {} hình vẽ Zoni{}", ids.len(), on(chart)),
                ),
            },
            Self::FocusArea { chart, .. } => say(
                format!("Focus chart viewport{}", on(chart)),
                format!("Di chuyển khung nhìn chart{}", on(chart)),
            ),
        }
    }
}

/// ` (period 14, source close)` for the list the person confirms.
fn inputs_text(inputs: &[(String, Value)]) -> String {
    if inputs.is_empty() {
        return String::new();
    }
    let all: Vec<String> = inputs
        .iter()
        .map(|(key, value)| match value {
            Value::String(text) => format!("{key} {text}"),
            other => format!("{key} {other}"),
        })
        .collect();
    format!(" ({})", all.join(", "))
}

/// What a chart setting takes, in a few words for the model.
pub fn kind_text(key: Key) -> String {
    match key.kind() {
        Kind::Colour => "colour #RRGGBB, or \"\" for the theme's".into(),
        Kind::Switch => "true or false".into(),
        Kind::Integer(low, high) => format!("whole number {low}-{high}"),
        Kind::Number(low, high) => format!("number {low}-{high}"),
        Kind::Choice(words) => format!("one of {}", words.join(", ")),
        Kind::Text(most) => format!("text of at most {most} characters"),
    }
}

/// The layers a key may be written to.
pub fn reach_text(key: Key) -> &'static str {
    match key.reach() {
        Reach::Look => "all, symbol, symbol_timeframe",
        Reach::General => "all",
        Reach::Symbol => "symbol",
        Reach::GeneralSymbol => "all, symbol",
    }
}

fn chart_field() -> Value {
    json!({ "type": "integer", "description": "Chart number from 1, as get_state lists them. Leave out for the active chart." })
}

/// Every tool Zoni offers, as the providers are told about them.
pub fn specs() -> Vec<ToolSpec> {
    let layouts: Vec<&str> = Arrangement::ALL.iter().map(|one| one.as_str()).collect();
    let frames: Vec<&str> = Timeframe::all().map(Timeframe::as_str).collect();
    let kinds: Vec<&str> = ChartKind::ALL.iter().map(|one| one.as_str()).collect();
    let keys: Vec<&str> = KEYS.iter().map(|one| one.as_str()).collect();
    let studies: Vec<&str> = indicators::ALL
        .iter()
        .filter(|one| indicators::offered(one))
        .map(|one| one.id)
        .collect();
    let object = |properties: Value, required: &[&str]| json!({ "type": "object", "properties": properties, "required": required });
    vec![
        ToolSpec {
            name: "get_state",
            description: "Read the app's current look and workspaces: theme, accent, language, workspaces, open layout, each chart's symbol, timeframe, type, indicators, and open Pine editor source. Call only when the next step actually needs current state. Runs without asking the person.",
            schema: object(json!({}), &[]),
        },
        ToolSpec {
            name: "pine_reference",
            description: "Read what this app's Pine engine supports (namespaces, signatures, built-ins). Always pass `search` (e.g. \"zt.position\", \"box\", \"ta.ema\") to look up only what the next step needs rather than reading everything upfront. Runs without asking the person.",
            schema: object(json!({ "search": { "type": "string" } }), &[]),
        },
        ToolSpec {
            name: "drawing_tools",
            description: "List every drawing tool of the app's rail Zoni can draw with through a draw item of kind `tool`: its id, group, how many points it takes and whether it needs text. Read it once before using a tool you have not used yet. Runs without asking the person.",
            schema: object(json!({}), &[]),
        },
        ToolSpec {
            name: "set_theme",
            description: "Switch the app between its dark and light theme.",
            schema: object(json!({ "theme": { "type": "string", "enum": ["dark", "light"] } }), &["theme"]),
        },
        ToolSpec {
            name: "set_accent",
            description: "Set the accent colour of buttons and highlights, as #RRGGBB, or \"default\" for the theme's own.",
            schema: object(json!({ "colour": { "type": "string", "description": "#RRGGBB or default" } }), &["colour"]),
        },
        ToolSpec {
            name: "set_interface_size",
            description: "Set how large the whole app is drawn on this device (Settings > Appearance > Interface size). \"auto\" draws at 125% on a screen Windows leaves at 100% and keeps the system's size elsewhere; a percent is of the system's own scale. Phones and tablets ignore it. Use it when the person finds the app too small or too large.",
            schema: object(json!({ "size": { "type": "string", "enum": ["auto", "100", "110", "125", "150"] } }), &["size"]),
        },
        ToolSpec {
            name: "set_language",
            description: "Set the app's language.",
            schema: object(json!({ "language": { "type": "string", "enum": ["en", "vi"] } }), &["language"]),
        },
        ToolSpec {
            name: "set_layout",
            description: "Arrange the charts of the open workspace: a preset, an even grid of columns × rows, or charts drawn freely on a 16 × 16 board (for one wide chart over smaller ones, say). At most 16 charts. Existing charts keep their symbols, in order; new places get a chart of their own.",
            schema: object(
                json!({
                    "preset": { "type": "string", "enum": layouts },
                    "columns": { "type": "integer", "description": "With rows, instead of a preset: 1-16, columns × rows at most 16" },
                    "rows": { "type": "integer", "description": "With columns, instead of a preset: 1-16" },
                    "charts": {
                        "type": "array",
                        "description": "Instead of a preset or a grid: each chart's place on the 16 × 16 board, in chart order. x and y are the top left cell (0-15); wide and tall count cells. Places must not overlap; fill the board to use all the room.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "x": { "type": "integer" },
                                "y": { "type": "integer" },
                                "wide": { "type": "integer" },
                                "tall": { "type": "integer" }
                            },
                            "required": ["x", "y", "wide", "tall"]
                        }
                    }
                }),
                &[],
            ),
        },
        ToolSpec {
            name: "focus_chart",
            description: "Make one chart of the layout the active one.",
            schema: object(json!({ "chart": chart_field() }), &["chart"]),
        },
        ToolSpec {
            name: "zoom_chart",
            description: "With several charts, enlarge one over the others (the Z key) so the work, \
                such as drawing, happens on it alone; `zoom: false` gives the room back to all. \
                The layout and the other charts stay as they are.",
            schema: object(
                json!({
                    "chart": chart_field(),
                    "zoom": { "type": "boolean", "description": "true to enlarge (the default), false to go back to all charts" }
                }),
                &[],
            ),
        },
        ToolSpec {
            name: "set_timeframe",
            description: "Set a chart's timeframe.",
            schema: object(json!({ "timeframe": { "type": "string", "enum": frames }, "chart": chart_field() }), &["timeframe"]),
        },
        ToolSpec {
            name: "set_chart_type",
            description: "Set the chart type (`candles`, `heikin-ashi`, `line`, `area`, `bars`, `bubble`, `footprint`, `heatmap`). Bubble, Footprint, and Heatmap are three separate chart types that can ALSO be freely mixed in parallel on any base chart type via set_chart_setting (`bubble.show`, `footprint.show`, `heatmap.show`). Footprint and Heatmap require MT5 or Binance order flow/depth; Vietnamese stocks (`vn-stock`) and US stocks (`us-stock`) are bar-only (OHLCV + Bubble supported; Footprint and Heatmap unavailable).",
            schema: object(json!({ "type": { "type": "string", "enum": kinds }, "chart": chart_field() }), &["type"]),
        },
        ToolSpec {
            name: "set_symbol",
            description: "Show another symbol on a chart, by its bare ticker as this app lists it (for example XAUUSD, EURUSD, BTCUSDT, FPT). Never add a vendor prefix such as FOREXCOM:, OANDA: or BINANCE:; this app has none. Its sources are the user's own MT5 (through the connector) and the shared Binance Spot, Binance Futures and Vietnamese stock feeds; get_state lists the ones available as `sources`. Give `source` (\"mt5\" or a name from `sources`) to pick one, for example XAUUSD on MT5 rather than XAUUSDT on Binance. Without it an exact ticker is preferred, on the chart's own source first, then on MT5.",
            schema: object(json!({ "symbol": { "type": "string" }, "source": { "type": "string" }, "chart": chart_field() }), &["symbol"]),
        },
        ToolSpec {
            name: "new_workspace",
            description: "Open a new, empty workspace tab, optionally named.",
            schema: object(json!({ "name": { "type": "string" } }), &[]),
        },
        ToolSpec {
            name: "rename_workspace",
            description: "Rename the open workspace.",
            schema: object(json!({ "name": { "type": "string" } }), &["name"]),
        },
        ToolSpec {
            name: "duplicate_workspace",
            description: "Copy the open workspace into a new tab.",
            schema: object(json!({}), &[]),
        },
        ToolSpec {
            name: "select_workspace",
            description: "Open another workspace tab by its name.",
            schema: object(json!({ "name": { "type": "string" } }), &["name"]),
        },
        ToolSpec {
            name: "set_quick_trade_bar",
            description: "Show the quick Buy/Sell bar at the top or bottom of the chart, or hide it. It only shows the bar; it never trades.",
            schema: object(json!({ "place": { "type": "string", "enum": ["top", "bottom", "off"] } }), &["place"]),
        },
        ToolSpec {
            name: "get_chart_settings",
            description: "Read every chart setting of a chart (candle colours, grid, price scale, crosshair, sessions, news and more): its value, the layer it comes from (all charts, the symbol, or the symbol at its timeframe), what it takes and where it may be set. Read it before set_chart_setting. Runs without asking the person.",
            schema: object(json!({ "chart": chart_field() }), &[]),
        },
        ToolSpec {
            name: "set_chart_setting",
            description: "Change one chart setting the way the person would in Chart settings. Bubble (`bubble.show`, `bubble.*`), Footprint (`footprint.show`, `footprint.*`), and Heatmap (`heatmap.show`, `heatmap.palette`, `heatmap.contrast`, `heatmap.threshold`, `heatmap.opacity`, `heatmap.extendRight`, `heatmap.showDom`) are three completely separate tabs and can be toggled ON/OFF independently to mix in any combination at any layer (`all`, `symbol`, or `symbol_timeframe`). `scope` all writes it for every chart, symbol for every chart of this chart's symbol, symbol_timeframe for this symbol at this timeframe only; get_chart_settings says which a key allows. A null `value` resets it to follow the layer under it. Call once per setting.",
            schema: object(
                json!({
                    "key": { "type": "string", "enum": keys },
                    "value": { "description": "A colour as #RRGGBB, true/false, a number or one of the words get_chart_settings names; null to reset" },
                    "scope": { "type": "string", "enum": ["all", "symbol", "symbol_timeframe"], "description": "Leave out for all" },
                    "chart": chart_field()
                }),
                &["key", "value"],
            ),
        },
        ToolSpec {
            name: "set_time_zone",
            description: "Set the time zone every chart shows times in: UTC, a fixed offset such as UTC+7 or UTC-3:30, or a city zone such as Asia/Ho_Chi_Minh, Europe/London or America/New_York.",
            schema: object(json!({ "zone": { "type": "string" } }), &["zone"]),
        },
        ToolSpec {
            name: "set_favourite_timeframes",
            description: "Put timeframes on the toolbar (`add`) or take them off (`remove`), as in Chart settings › Timeframes; the others stay as they are (get_state lists favourite_timeframes). Use `only` just when the person wants the whole list replaced. The active timeframe always shows too.",
            schema: object(
                json!({
                    "add": { "type": "array", "items": { "type": "string", "enum": frames.clone() } },
                    "remove": { "type": "array", "items": { "type": "string", "enum": frames.clone() } },
                    "only": { "type": "array", "items": { "type": "string", "enum": frames.clone() } }
                }),
                &[],
            ),
        },
        ToolSpec {
            name: "add_indicator",
            description: "Add a built-in indicator to a chart through its Indicators menu, optionally with inputs (for example period 14). get_state lists each chart's indicators with their inputs afterwards. For something else, write it in Pine with write_pine.",
            schema: object(
                json!({
                    "indicator": { "type": "string", "enum": studies },
                    "inputs": { "type": "object", "description": "Input name to value, such as {\"period\": 14}; leave out for its defaults" },
                    "chart": chart_field()
                }),
                &["indicator"],
            ),
        },
        ToolSpec {
            name: "set_indicator_inputs",
            description: "Change inputs of an indicator already on a chart, built-in or Pine, the way its settings window would. Name it by the id or the name get_state gives; the inputs by the names get_state lists.",
            schema: object(
                json!({
                    "indicator": { "type": "string" },
                    "inputs": { "type": "object" },
                    "chart": chart_field()
                }),
                &["indicator", "inputs"],
            ),
        },
        ToolSpec {
            name: "remove_indicator",
            description: "Take an indicator off a chart, by the id or the name get_state gives.",
            schema: object(json!({ "indicator": { "type": "string" }, "chart": chart_field() }), &["indicator"]),
        },
        ToolSpec {
            name: "open_guide",
            description: "Open one of Zoni's step-by-step guides for the person: app (a tour of the app), chart_settings or pine_editor.",
            schema: object(json!({ "guide": { "type": "string", "enum": ["app", "chart_settings", "pine_editor"] } }), &["guide"]),
        },
        ToolSpec {
            name: "close_guide",
            description: "Close whichever of Zoni's guides is open (app tour, chart settings, Pine editor or the Zoni chat guide).",
            schema: object(json!({}), &[]),
        },
        ToolSpec {
            name: "delete_workspace",
            description: "Delete a workspace by its name for good, as Delete in the workspace library does: its tab closes and it is gone from the saved list (get_state `workspaces`). The last workspace cannot be deleted. Only delete a workspace the person asked to delete or one you created in this session.",
            schema: object(json!({ "name": { "type": "string" } }), &["name"]),
        },
        ToolSpec {
            name: "write_pine",
            description: "Open a Pine Script indicator you wrote in the app's Pine editor for a chart. Once it compiles Zoni presses Apply, so it is added to that chart (the person can remove it like any indicator). The answer says whether the app's Pine engine compiles it, with its first error if not; fix and call again. To change the script the person has open, start from `pine_editor_source` in get_state and send the whole changed script. Write indicator() scripts (version 5 or 6); call pine_reference first (or with `search`) for the exact functions and values this engine runs, and use nothing else. To draw a trade (entry/SL/TP) like the Position tool, use zt.position.new(...) (ZoneTrading extension, see pine_reference with search \"zt.position\"). If the person needs a script that also runs on TradingView, draw it with box/line/label instead.",
            schema: object(json!({ "source": { "type": "string", "description": "The whole script" }, "chart": chart_field() }), &["source"]),
        },
        ToolSpec {
            name: "get_candles",
            description: "Read compact OHLCV tables for one or more timeframes in a SINGLE call (e.g. timeframes: [\"1d\",\"4h\",\"1h\",\"15m\"]). Always returns pure JSON (partial failures appear in `errors`). Default: the chart's timeframe, count 200 (max 500/frame, ~40 KB total). Respects replay cursor and excludes incomplete higher-timeframe bars. Each frame says `last_closed` (the newest bar has ended by the market clock) and `stale` (the newest bar is more than one bar older than the clock: the feed may have stopped or the market is closed; old stored bars are reloaded before answering), with `as_of` the UTC clock used. Results are cached for 60s; do not call repeatedly when nothing changed. Runs without asking.",
            schema: object(
                json!({
                    "chart": chart_field(),
                    "timeframes": { "type": "array", "items": { "type": "string" }, "description": "Standard timeframe names to bundle, e.g. [\"1d\",\"4h\",\"1h\",\"15m\"]" },
                    "count": { "type": "integer", "minimum": 1, "maximum": 500 },
                    "before": { "type": "integer", "description": "Optional UTC seconds upper bound" }
                }),
                &[],
            ),
        },
        ToolSpec {
            name: "get_chart_context",
            description: "Read a chart's current context in ONE call: symbol (plus normalized bare_symbol & source), timeframe, theme, candle_up_color, candle_down_color, visible time/price range, current price, active indicators with latest plot values, and existing drawings (with id, type, coords, locked, author). Pass include_structure: true to also embed market structure (swings, BOS/CHoCH, FVG, OB, liquidity, PDH/PDL). Call once before analyzing; do not repeat when nothing changed. Runs without asking.",
            schema: object(
                json!({
                    "chart": chart_field(),
                    "include_structure": { "type": "boolean", "description": "Include closed-candle market structure for the chart's timeframe" }
                }),
                &[],
            ),
        },
        ToolSpec {
            name: "get_market_structure",
            description: "Compute raw factual market structure on closed candles only for one or more timeframes (e.g. timeframes: [\"1d\",\"4h\",\"1h\"]): swing highs/lows, BOS/CHoCH by close, unfilled FVGs, nearest bullish/bearish order blocks, equal highs/lows liquidity pools, and PDH/PDL. Educational reference data, not trading advice. Runs without asking.",
            schema: object(
                json!({
                    "chart": chart_field(),
                    "timeframe": { "type": "string", "description": "Optional single timeframe, e.g. \"4h\" (defaults to chart's)" },
                    "timeframes": { "type": "array", "items": { "type": "string" }, "description": "Optional list of timeframes to compute in one call, e.g. [\"1d\",\"4h\",\"1h\"]" },
                    "count": { "type": "integer", "minimum": 20, "maximum": 500 },
                    "pivot_left": { "type": "integer", "minimum": 1, "maximum": 20 },
                    "pivot_right": { "type": "integer", "minimum": 1, "maximum": 20 }
                }),
                &[],
            ),
        },
        ToolSpec {
            name: "screenshot_chart",
            description: "A PNG picture of one chart exactly as it is on screen now (candles, indicators, drawings, price and time axes; never the account, positions or other panels). Use it to check that drawings are clean and labels do not overlap after a draw call. MCP only; read-only.",
            schema: object(json!({ "chart": chart_field() }), &[]),
        },
        ToolSpec {
            name: "get_order_flow",
            description: "Read-only order flow of a chart from the footprints the app already loaded: per bar (newest last) time, buy and sell volume, delta (buy - sell), cumulative delta (summed from the first bar of this answer, so it starts again with every call) and point of control. Footprint exists only for MT5 sources and only for bars the chart has loaded footprints for (switch the chart type to footprint, or scroll there, to load more); otherwise `bars` is empty and `available` false. Never trades.",
            schema: object(
                json!({
                    "chart": chart_field(),
                    "count": { "type": "integer", "minimum": 1, "maximum": 200 }
                }),
                &[],
            ),
        },
        ToolSpec {
            name: "get_calendar",
            description: "Read-only economic calendar for this week, as the app already loaded it (Forex Factory): title, country, UTC time, impact, forecast and previous. The feed carries no actual (released) figures, also after the release. Filters by `currencies` (e.g. [\"USD\",\"EUR\"]; empty = the active chart symbol's currencies) and `min_impact` (\"High\"|\"Medium\"|\"Low\", default Medium). Use it before analysis to warn about news times; it never trades.",
            schema: object(
                json!({
                    "currencies": { "type": "array", "items": { "type": "string" }, "maxItems": 12 },
                    "min_impact": { "type": "string", "enum": ["High", "Medium", "Low"] }
                }),
                &[],
            ),
        },
        ToolSpec {
            name: "draw",
            description: "Draw a complete set of educational analysis shapes on the chart in ONE call (up to 20 items; keep it clean at <=12 items with short labels). Zoni scrolls/zooms smoothly, picks real tools from the rail, draws each shape live, animates quick-settings (colour, line style, width, text style/alignment, extend, timeframe visibility, fib/tool settings), and saves the whole batch in one write. Defaults: width=0.5px for crisp lines; fontSize=8px for all text/labels (and 7px specifically for Long/Short Position `be_target` and `targets` lines, solid 0.5px); harmonize colors with the user's chart theme and candle colors; anchor BOS/CHoCH/MSS exactly from the broken swing pivot's timestamp & high/low price to the break candle (`extend_bars: 0`, `textAlign: \"center\"`, `textPosition: \"above\"|\"below\"`); extendFromCurrent=true with extendBars=15 on levels/zones that project forward, except ray, extended and horizontal ray, which already run on and extend only when you pass extend_bars (pass `extend_bars: 0` or `null` to disable; it must be a whole number 0-5000); `level` (PDH/PDL, PWH/PWL, session highs/lows, key levels) draws as a horizontal trendline from `from_time` with extend 15 and a right-aligned label (no infinite horizontal line unless `extend_bars: 0`); `zone` boxes align text right and vertically centered inside. Common optional style/visibility fields accepted on EVERY item: `color`, `fillColor`, `fillOpacity`, `lineStyle` (\"solid\"|\"dashed\"|\"dotted\"), `width` (0.5-10, default 0.5), `textColor`, `fontSize`/`font_size` (6-48), `textAlign` (\"left\"|\"center\"|\"right\"), `textPosition` (\"above\"|\"middle\"|\"below\"|\"top\"|\"bottom\"), `showLabel`, `extendRight`, `extendLeft`, `extendFromCurrent`, `extendBars`/`extend_bars` (0-5000), `visibleTimeframes` (array of timeframe strings, e.g. [\"15m\",\"1h\"], or null for all), `fibLevels` (numbers OR per-level objects `{value, color?, visible?, lineStyle?, width?, label?}` to style individual Fibonacci levels), `fibSettings`, `toolOptions`, `rectangleSettings`, `positionSettings`, and `alert: true` + `alertMessage` (at most 200 characters) on a `level` or `trendline` for a price alert (the app notifies the person when price crosses it; it is never an order). Optionally pass `focus` to scroll/zoom first, and `group` (a short name such as \"xau-h1-2026-12-31\") to keep this analysis together: get_chart_context shows each drawing's group and delete_drawings removes a whole group. Supported kinds: `zone` (from_time, to_time|extend_right, top, bottom, label?, color?, opacity?), `level` (price, from_time?, label?, color?, style?), `trendline` (t1, p1, t2, p2, extend?, label?, color?), `fib` (t1, p1, t2, p2, levels?, fibLevels?, color?), `text` (time, price, text, color?), `position` (side: long|short only, entry, stop, target, from_time, to_time?, targets?: up to 4 partial TPs `[{price, percent?, label?, color?, width?, style?, textColor?, fontSize?, textPosition?: \"left\"|\"center\"|\"right\"}]`, be_target?: `{price, label?, color?, width?, style?, textColor?, fontSize?, textPosition?}` or number, profitColor?, lossColor?, textColor?, textPosition?: \"left\"|\"center\"|\"right\", entryLabel?, stopLabel?, targetLabel? — a chart plan only, never an order, so never pass buy/sell), `arrow` (time, price, direction: up|down, text?, color?), and `tool` (or pass any valid tool id directly as `type`/`kind`) for ANY other tool of the rail (channels, pitchforks, fib extension/channel/fans/arcs, Gann, patterns such as xabcd, head-and-shoulders, Elliott waves, shapes, callouts, notes, ranges, anchored VWAP…): {kind:\"tool\", tool:<id>, points:[{time, price},...], text?, color?}. Call drawing_tools first for the ids and how many points each takes. Historical HTF timestamps before the currently loaded LTF bars are allowed, and projection tools (Elliott waves, path, fib/gann/channels, rays) may project up to 45 days ahead (never past the Replay cursor). Drawings belong to the symbol across charts/workspaces. Right-aligned labels end at the price axis: keep them short (about 24 characters) so none is cut. Never send one draw call per shape, and never send draw calls in parallel.",
            schema: object(
                json!({
                    "chart": chart_field(),
                    "focus": {
                        "type": "object",
                        "properties": {
                            "from_time": { "type": "number" },
                            "to_time": { "type": "number" },
                            "low": { "type": "number" },
                            "high": { "type": "number" }
                        },
                        "required": ["from_time", "to_time"]
                    },
                    "items": {
                        "type": "array",
                        "maxItems": 20,
                        "items": { "type": "object" }
                    },
                    "group": { "type": "string", "maxLength": 64 }
                }),
                &["items"],
            ),
        },
        ToolSpec {
            name: "update_drawing",
            description: "Update fields on an existing Zoni-authored drawing with live toolbar/settings animation. Supported fields: coordinates (`price`, `price2`, `time`, `time2`, `stopPrice`, `targetPrice`), text (`text`, `textColor`, `fontSize`, `textAlign`, `textPosition`, `showLabel`), stroke/fill (`color`, `fillColor`, `fillOpacity`, `lineStyle`, `width`, `profitColor`, `lossColor`), extension (`extendRight`, `extendLeft`, `extendFromCurrent`, `extendBars`), timeframe visibility (`visibleTimeframes`: array of timeframes or null), position levels (`targets` / `partial_tps`: up to 4 `{price, percent?, label?, color?, width?, style?, textColor?, textPosition?}`, `be_target`: `{price, label?, color?, width?, style?, textColor?, textPosition?}` or number, `entryLabel`, `stopLabel`, `targetLabel`), and tool/fib settings (`fibLevels` with per-level `{value, color, visible, lineStyle, width, label}`, `fibSettings`, `toolOptions`, `rectangleSettings`, `positionSettings`). User drawings and locked drawings are refused.",
            schema: object(
                json!({
                    "chart": chart_field(),
                    "id": { "type": "string" },
                    "fields": { "type": "object" }
                }),
                &["id"],
            ),
        },
        ToolSpec {
            name: "delete_drawings",
            description: "Delete Zoni-authored drawings by `ids` array, by `group` (one analysis drawn with draw's `group`), or pass `ids: \"zoni_all\"` to remove all unlocked Zoni drawings on the chart. User drawings and locked drawings are never deleted.",
            schema: object(
                json!({
                    "chart": chart_field(),
                    "ids": { "description": "Array of drawing ids, or the string \"zoni_all\"" },
                    "group": { "type": "string", "description": "Remove every Zoni drawing of this analysis group" }
                }),
                &[],
            ),
        },
        ToolSpec {
            name: "focus_area",
            description: "Smoothly scroll and zoom the chart to a time/price window when you only want to show the person an area without drawing. When drawing, prefer `focus` inside `draw`.",
            schema: object(
                json!({
                    "chart": chart_field(),
                    "from_time": { "type": "number" },
                    "to_time": { "type": "number" },
                    "low": { "type": "number" },
                    "high": { "type": "number" }
                }),
                &["from_time", "to_time"],
            ),
        },
    ]
}

fn text<'a>(input: &'a Value, key: &str) -> Result<&'a str, String> {
    input
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|one| !one.is_empty())
        .ok_or_else(|| format!("missing `{key}`"))
}

fn chart(input: &Value) -> Result<Option<usize>, String> {
    match input.get("chart") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => {
            let number = value
                .as_u64()
                .or_else(|| value.as_str().and_then(|one| one.trim().parse().ok()))
                .ok_or("`chart` must be a number from 1")?;
            if number == 0 || number as usize > MOST_CHARTS {
                return Err(format!("`chart` must be 1-{MOST_CHARTS}"));
            }
            Ok(Some(number as usize - 1))
        }
    }
}

fn colour(text: &str) -> Result<Option<u32>, String> {
    if text.eq_ignore_ascii_case("default") {
        return Ok(None);
    }
    let hex = text.trim_start_matches('#');
    if hex.len() != 6 {
        return Err("`colour` must be #RRGGBB or default".into());
    }
    u32::from_str_radix(hex, 16)
        .map(Some)
        .map_err(|_| "`colour` must be #RRGGBB or default".into())
}

/// A tool call as the model wrote it, checked before anything runs.
pub fn parse(name: &str, input: &Value) -> Result<Command, String> {
    let command = match name {
        "get_state" => Command::GetState,
        "set_theme" => match text(input, "theme")? {
            "dark" => Command::Theme { light: false },
            "light" => Command::Theme { light: true },
            _ => return Err("`theme` must be dark or light".into()),
        },
        "set_accent" => Command::Accent(colour(text(input, "colour")?)?),
        "set_interface_size" => match text(input, "size")? {
            "auto" => Command::InterfaceSize(None),
            size => match size.trim_end_matches('%').parse::<u16>() {
                Ok(percent) if [100, 110, 125, 150].contains(&percent) => {
                    Command::InterfaceSize(Some(percent))
                }
                _ => return Err("`size` must be auto, 100, 110, 125 or 150".into()),
            },
        },
        "set_language" => match text(input, "language")? {
            "en" => Command::Language { vietnamese: false },
            "vi" => Command::Language { vietnamese: true },
            _ => return Err("`language` must be en or vi".into()),
        },
        "set_layout" => {
            let number = |key: &str| {
                input
                    .get(key)
                    .and_then(Value::as_u64)
                    .map(|one| one as usize)
            };
            if let Some(charts) = input.get("charts") {
                return drawn_layout(charts);
            }
            match (
                input.get("preset").and_then(Value::as_str),
                number("columns"),
                number("rows"),
            ) {
                (Some(preset), _, _) => Command::Layout(Layout::Preset(
                    Arrangement::parse(preset).ok_or("unknown `preset`")?,
                )),
                (None, Some(columns), Some(rows)) => {
                    let fits = (1..=BOARD).contains(&columns) && (1..=BOARD).contains(&rows);
                    if !fits || columns * rows > MOST_CHARTS {
                        return Err(
                            "`columns` × `rows` must be at most 16 charts; for more varied \
                             places, draw them with `charts`"
                                .into(),
                        );
                    }
                    Command::Layout(Layout::Grid { columns, rows })
                }
                _ => return Err("give a `preset`, `columns` and `rows`, or `charts`".into()),
            }
        }
        "focus_chart" => Command::FocusChart(chart(input)?.ok_or("missing `chart`")?),
        "zoom_chart" => Command::ZoomChart {
            chart: chart(input)?,
            on: match input.get("zoom") {
                None | Some(Value::Null) => true,
                Some(Value::Bool(on)) => *on,
                Some(_) => return Err("`zoom` must be true or false".into()),
            },
        },
        "set_timeframe" => {
            let typed = text(input, "timeframe")?;
            let timeframe = Timeframe::parse(typed)
                .or_else(|| Timeframe::typed(typed))
                .ok_or("unknown `timeframe`")?;
            Command::Timeframe {
                chart: chart(input)?,
                timeframe,
            }
        }
        "set_chart_type" => Command::ChartType {
            chart: chart(input)?,
            kind: ChartKind::parse(text(input, "type")?).ok_or("unknown `type`")?,
        },
        "set_symbol" => Command::Symbol {
            chart: chart(input)?,
            symbol: text(input, "symbol")?.to_string(),
            source: input
                .get("source")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|one| !one.is_empty())
                .map(str::to_string),
        },
        "new_workspace" => {
            let name = input.get("name").and_then(Value::as_str).map(str::trim);
            Command::NewWorkspace(name.filter(|one| !one.is_empty()).map(str::to_string))
        }
        "rename_workspace" => Command::RenameWorkspace(text(input, "name")?.to_string()),
        "duplicate_workspace" => Command::DuplicateWorkspace,
        "select_workspace" => Command::SelectWorkspace(text(input, "name")?.to_string()),
        "delete_workspace" => Command::DeleteWorkspace(text(input, "name")?.to_string()),
        "close_guide" => Command::CloseGuide,
        "set_quick_trade_bar" => Command::QuickTradeBar(match text(input, "place")? {
            "top" => 1,
            "bottom" => 2,
            "off" => 0,
            _ => return Err("`place` must be top, bottom or off".into()),
        }),
        "write_pine" => {
            let source = input
                .get("source")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if source.trim().is_empty() {
                return Err("missing `source`".into());
            }
            if source.len() > 60_000 {
                return Err("`source` is too long".into());
            }
            Command::WritePine {
                chart: chart(input)?,
                source: source.to_string(),
            }
        }
        "drawing_tools" => Command::DrawingTools,
        "pine_reference" => Command::PineReference {
            search: input
                .get("search")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|one| !one.is_empty())
                .map(str::to_string),
        },
        "get_chart_settings" => Command::GetChartSettings {
            chart: chart(input)?,
        },
        "set_chart_setting" => {
            let typed = text(input, "key")?;
            let key = KEYS
                .iter()
                .copied()
                .find(|one| one.as_str() == typed)
                .ok_or("unknown `key`")?;
            let layer = match input.get("scope").and_then(Value::as_str) {
                None | Some("all") => SettingLayer::All,
                Some("symbol") => SettingLayer::Symbol,
                Some("symbol_timeframe") => SettingLayer::Timeframe,
                Some(_) => return Err("`scope` must be all, symbol or symbol_timeframe".into()),
            };
            if !key.reach().allows(&layer.scope()) {
                return Err(format!(
                    "`{typed}` cannot be set for scope {}; it takes {}",
                    layer.word(),
                    reach_text(key)
                ));
            }
            let value = match input.get("value") {
                None => return Err("missing `value` (null resets it)".into()),
                Some(Value::Null) => None,
                Some(value) => Some(setting_value(key, value)?),
            };
            Command::ChartSetting {
                chart: chart(input)?,
                layer,
                key,
                value,
            }
        }
        "set_time_zone" => {
            let zone = text(input, "zone")?;
            let known = time_zone::offset(zone, 0).is_some();
            if !known {
                return Err(format!(
                    "unknown zone `{zone}`: use UTC, UTC+7, UTC-3:30 or a city zone such as \
                     Asia/Ho_Chi_Minh"
                ));
            }
            Command::TimeZone(zone.to_string())
        }
        "set_favourite_timeframes" => {
            let add = timeframes(input, "add")?.unwrap_or_default();
            let remove = timeframes(input, "remove")?.unwrap_or_default();
            let only = timeframes(input, "only")?;
            if only.as_ref().is_some_and(Vec::is_empty) {
                return Err("`only` must name at least one timeframe".into());
            }
            if add.is_empty() && remove.is_empty() && only.is_none() {
                return Err("give `add`, `remove` or `only`".into());
            }
            if let Some(both) = add.iter().find(|one| remove.contains(one)) {
                return Err(format!("{} is both added and removed", both.as_str()));
            }
            Command::FavouriteTimeframes { add, remove, only }
        }
        "add_indicator" => {
            let definition = study(text(input, "indicator")?)?;
            let inputs = match input.get("inputs") {
                None | Some(Value::Null) => Vec::new(),
                Some(given) => study_inputs(definition, given)?,
            };
            Command::AddIndicator {
                chart: chart(input)?,
                definition: definition.id,
                inputs,
            }
        }
        "set_indicator_inputs" => {
            let given = input
                .get("inputs")
                .and_then(Value::as_object)
                .ok_or("`inputs` must be an object")?;
            if given.is_empty() {
                return Err("`inputs` names nothing to change".into());
            }
            Command::IndicatorInputs {
                chart: chart(input)?,
                indicator: text(input, "indicator")?.to_string(),
                inputs: given
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
            }
        }
        "remove_indicator" => Command::RemoveIndicator {
            chart: chart(input)?,
            indicator: text(input, "indicator")?.to_string(),
        },
        "open_guide" => Command::OpenGuide(match text(input, "guide")? {
            "app" => Guide::App,
            "chart_settings" => Guide::ChartSettings,
            "pine_editor" => Guide::PineEditor,
            _ => return Err("`guide` must be app, chart_settings or pine_editor".into()),
        }),
        "get_candles" => {
            let tfs = parse_tf_list(input, "timeframes")?;
            let count = whole(input, "count", 200, 1..=500)?;
            let before = match input.get("before") {
                None | Some(Value::Null) => None,
                Some(value) => match value.as_i64() {
                    // Seconds since 1970, after the first candles any source keeps.
                    Some(at) if at >= 86_400 => Some(at),
                    _ => {
                        return Err(
                            "`before` must be a time in UTC seconds since 1970 (for example 1767225600)"
                                .into(),
                        )
                    }
                },
            };
            Command::GetCandles {
                chart: chart(input)?,
                timeframes: tfs,
                count,
                before,
            }
        }
        "get_chart_context" => Command::GetChartContext {
            chart: chart(input)?,
            include_structure: input
                .get("include_structure")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        },
        "get_market_structure" => {
            let timeframe = match input.get("timeframe").and_then(Value::as_str) {
                Some(s) if !s.trim().is_empty() => Some(parse_one_tf(s)?),
                _ => None,
            };
            let timeframes = parse_tf_list(input, "timeframes")?;
            let count = whole(input, "count", 200, 20..=500)?;
            let pivot_left = whole(input, "pivot_left", 3, 1..=20)?;
            let pivot_right = whole(input, "pivot_right", 3, 1..=20)?;
            Command::GetMarketStructure {
                chart: chart(input)?,
                timeframe,
                timeframes,
                count,
                pivot_left,
                pivot_right,
            }
        }
        "draw" => {
            let focus = match input.get("focus").filter(|v| !v.is_null()) {
                Some(v) => Some(parse_focus(v)?),
                None => None,
            };
            let raw = input
                .get("items")
                .and_then(Value::as_array)
                .ok_or_else(|| "`items` must be an array".to_string())?;
            if raw.is_empty() {
                return Err("`items` must not be empty".into());
            }
            if raw.len() > MAX_DRAW_ITEMS {
                return Err(format!("`items` allows at most {MAX_DRAW_ITEMS} items"));
            }
            let items = raw.iter().map(parse_draw_item).collect();
            let group = input
                .get("group")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|g| !g.is_empty())
                .map(|g| g.chars().take(crate::analysis::ZONI_GROUP_MOST).collect());
            Command::Draw {
                chart: chart(input)?,
                focus,
                items,
                group,
            }
        }
        "update_drawing" => {
            let id = text(input, "id")?.to_string();
            let mut fields = input
                .get("fields")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            // Also accept flat fields directly on the object for ergonomic tool calls.
            if fields.is_empty() {
                if let Some(obj) = input.as_object() {
                    for (k, v) in obj {
                        if k != "id" && k != "chart" && k != "fields" {
                            fields.insert(k.clone(), v.clone());
                        }
                    }
                }
            }
            Command::UpdateDrawing {
                chart: chart(input)?,
                id,
                fields,
            }
        }
        "delete_drawings" => {
            let group = input
                .get("group")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|g| !g.is_empty());
            let target = match (group, input.get("ids")) {
                (Some(group), None) => DeleteTarget::Group(group.to_string()),
                (_, ids) => match ids {
                    Some(Value::String(s)) if s.trim().eq_ignore_ascii_case("zoni_all") => {
                        DeleteTarget::ZoniAll
                    }
                    Some(Value::Array(arr)) => {
                        let ids: Vec<String> = arr
                            .iter()
                            .filter_map(Value::as_str)
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        if ids.is_empty() {
                            return Err("`ids` array is empty".into());
                        }
                        DeleteTarget::Ids(ids)
                    }
                    _ => {
                        return Err("pass `ids` (an array or \"zoni_all\") or `group`".into());
                    }
                },
            };
            Command::DeleteDrawings {
                chart: chart(input)?,
                target,
            }
        }
        "screenshot_chart" => Command::ScreenshotChart {
            chart: chart(input)?,
        },
        "get_order_flow" => Command::GetOrderFlow {
            chart: chart(input)?,
            count: whole(input, "count", 60, 1..=200)?,
        },
        "get_calendar" => {
            let currencies = input
                .get("currencies")
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter_map(Value::as_str)
                        .map(|c| c.trim().to_ascii_uppercase())
                        .filter(|c| (2..=4).contains(&c.len()))
                        .take(12)
                        .collect()
                })
                .unwrap_or_default();
            let min_impact = match input.get("min_impact") {
                None | Some(Value::Null) => "Medium",
                Some(value) => match value.as_str().map(str::trim) {
                    Some(level) if level.eq_ignore_ascii_case("high") => "High",
                    Some(level) if level.eq_ignore_ascii_case("medium") => "Medium",
                    Some(level) if level.eq_ignore_ascii_case("low") => "Low",
                    _ => return Err("`min_impact` must be \"High\", \"Medium\" or \"Low\"".into()),
                },
            }
            .to_string();
            Command::GetCalendar {
                currencies,
                min_impact,
            }
        }
        "focus_area" => Command::FocusArea {
            chart: chart(input)?,
            area: parse_focus(input)?,
        },
        _ => return Err(format!("unknown tool `{name}`")),
    };
    Ok(command)
}

fn parse_one_tf(raw: &str) -> Result<Timeframe, String> {
    let trimmed = raw.trim();
    let mapped = match trimmed {
        "D" | "1D" => "1d",
        "W" | "1W" => "1w",
        "M" | "1M" => "1M",
        "240" => "4h",
        "180" => "3h",
        "120" => "2h",
        "60" => "1h",
        "45" => "45m",
        "30" => "30m",
        "15" => "15m",
        "10" => "10m",
        "5" => "5m",
        "3" => "3m",
        "1" => "1m",
        other => other,
    };
    Timeframe::parse(mapped)
        .or_else(|| Timeframe::typed(mapped))
        .ok_or_else(|| format!("unknown timeframe `{raw}`"))
}

fn parse_tf_list(input: &Value, key: &str) -> Result<Vec<Timeframe>, String> {
    let Some(list) = input.get(key).filter(|one| !one.is_null()) else {
        return Ok(Vec::new());
    };
    let arr = list
        .as_array()
        .ok_or_else(|| format!("`{key}` must be an array"))?;
    let mut out = Vec::new();
    for item in arr {
        let s = item
            .as_str()
            .ok_or_else(|| format!("`{key}` entries must be strings"))?;
        let tf = parse_one_tf(s)?;
        if !out.contains(&tf) {
            out.push(tf);
        }
    }
    Ok(out)
}

/// A whole number under `key` inside `range`, or `fallback` when it is not given. Out of range
/// is refused rather than quietly moved to the nearest edge.
fn whole(
    input: &Value,
    key: &str,
    fallback: usize,
    range: std::ops::RangeInclusive<usize>,
) -> Result<usize, String> {
    let Some(value) = input.get(key).filter(|one| !one.is_null()) else {
        return Ok(fallback);
    };
    let number = value
        .as_u64()
        .map(|n| n as usize)
        .ok_or_else(|| format!("`{key}` must be a whole number"))?;
    if range.contains(&number) {
        Ok(number)
    } else {
        Err(format!(
            "`{key}` {number} must be between {} and {}",
            range.start(),
            range.end()
        ))
    }
}

fn parse_focus(input: &Value) -> Result<FocusArea, String> {
    let num = |k: &str| input.get(k).and_then(Value::as_f64);
    let from_time = num("from_time").ok_or_else(|| "missing numeric `from_time`".to_string())?;
    let to_time = num("to_time").ok_or_else(|| "missing numeric `to_time`".to_string())?;
    if !from_time.is_finite() || !to_time.is_finite() {
        return Err("`from_time` and `to_time` must be finite numbers".into());
    }
    if to_time <= from_time {
        return Err(format!(
            "`to_time` ({to_time}) must be after `from_time` ({from_time})"
        ));
    }
    if let (Some(low), Some(high)) = (num("low"), num("high")) {
        if high <= low {
            return Err(format!("`high` ({high}) must be above `low` ({low})"));
        }
    }
    Ok(FocusArea {
        from_time,
        to_time,
        low: num("low").filter(|v| v.is_finite()),
        high: num("high").filter(|v| v.is_finite()),
    })
}

fn parse_draw_item(item: &Value) -> Result<DrawItem, String> {
    crate::analysis_checks::check_item_keys(item)?;
    let parsed = parse_draw_item_fields(item)?;
    crate::analysis_checks::check_draw_item(&parsed)?;
    Ok(parsed)
}

fn parse_draw_item_fields(item: &Value) -> Result<DrawItem, String> {
    let kind = item
        .get("type")
        .or_else(|| item.get("kind"))
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .ok_or_else(|| "missing item `type`".to_string())?;
    let num = |k: &str| item.get(k).and_then(Value::as_f64);
    let req = |k: &str| num(k).ok_or_else(|| format!("{kind}: missing numeric `{k}`"));
    let str_opt = |k: &str| {
        item.get(k)
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let extend_bars = match item.get("extend_bars").or_else(|| item.get("extendBars")) {
        None => None,
        Some(Value::Null) => Some(0),
        Some(v) => match v.as_u64() {
            Some(n) if n <= 5_000 => Some(n as u32),
            _ => {
                return Err(format!(
                    "extend_bars must be a whole number from 0 to 5000, not {v}"
                ))
            }
        },
    };
    let font_size = num("font_size")
        .or_else(|| num("fontSize"))
        .filter(|v| v.is_finite());
    let mut extras = serde_json::Map::new();
    for key in [
        "fillColor",
        "fillOpacity",
        "lineStyle",
        "width",
        "extendRight",
        "extendLeft",
        "extendFromCurrent",
        "textColor",
        "textAlign",
        "textPosition",
        "visibleTimeframes",
        "fibLevels",
        "fibSettings",
        "toolOptions",
        "positionSettings",
        "rectangleSettings",
        "alert",
        "alertMessage",
    ] {
        if let Some(val) = item.get(key) {
            extras.insert(key.into(), val.clone());
        }
    }
    if let Some(tfs) = item.get("timeframes") {
        extras
            .entry("visibleTimeframes".to_string())
            .or_insert_with(|| tfs.clone());
    }
    if let Some(size) = font_size {
        extras.insert("fontSize".into(), json!(size));
    }
    match kind.as_str() {
        "zone" | "rectangle" => Ok(DrawItem::Zone {
            from_time: req("from_time")?,
            to_time: num("to_time"),
            extend_right: item
                .get("extend_right")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            top: req("top")?,
            bottom: req("bottom")?,
            label: str_opt("label"),
            color: str_opt("color"),
            opacity: num("opacity"),
            extend_bars,
            font_size,
            extras,
        }),
        "level" | "horizontal" | "horizontal-ray" => Ok(DrawItem::Level {
            price: req("price")?,
            from_time: num("from_time"),
            label: str_opt("label"),
            color: str_opt("color"),
            style: str_opt("style"),
            extend_bars,
            font_size,
            extras,
        }),
        "trendline" => Ok(DrawItem::Trendline {
            t1: req("t1")?,
            p1: req("p1")?,
            t2: req("t2")?,
            p2: req("p2")?,
            extend: str_opt("extend"),
            label: str_opt("label"),
            color: str_opt("color"),
            extend_bars,
            font_size,
            extras,
        }),
        "fib" | "fib-retracement" => {
            let mut numeric_levels = None;
            if let Some(arr) = item.get("levels").and_then(Value::as_array) {
                if arr.iter().any(Value::is_object) {
                    extras.insert("fibLevels".into(), Value::Array(arr.clone()));
                } else {
                    numeric_levels = Some(
                        arr.iter()
                            .filter_map(Value::as_f64)
                            .filter(|v| v.is_finite())
                            .collect(),
                    );
                }
            }
            Ok(DrawItem::Fib {
                t1: req("t1")?,
                p1: req("p1")?,
                t2: req("t2")?,
                p2: req("p2")?,
                levels: numeric_levels,
                color: str_opt("color"),
                extend_bars,
                font_size,
                extras,
            })
        }
        "text" => Ok(DrawItem::Text {
            time: req("time")?,
            price: req("price")?,
            text: str_opt("text").ok_or_else(|| "text: missing `text`".to_string())?,
            color: str_opt("color"),
            font_size,
            extras,
        }),
        "position" | "long-position" | "short-position" => {
            let side = str_opt("side").unwrap_or_else(|| {
                if kind == "short-position" {
                    "short".into()
                } else {
                    "long".into()
                }
            });
            let mut extras = extras;
            for key in [
                "targets",
                "partial_tps",
                "be_target",
                "beTarget",
                "profitColor",
                "profit_color",
                "lossColor",
                "loss_color",
                "entryLabel",
                "stopLabel",
                "targetLabel",
            ] {
                if let Some(val) = item.get(key) {
                    extras.insert(key.into(), val.clone());
                }
            }
            Ok(DrawItem::Position {
                side,
                entry: req("entry")?,
                stop: req("stop")?,
                target: req("target")?,
                from_time: req("from_time")?,
                to_time: num("to_time"),
                extend_bars,
                font_size,
                extras,
            })
        }
        "arrow" | "marker" => Ok(DrawItem::Arrow {
            time: req("time")?,
            price: req("price")?,
            direction: str_opt("direction").unwrap_or_else(|| "up".into()),
            text: str_opt("text"),
            color: str_opt("color"),
            font_size,
            extras,
        }),
        "tool" => {
            let tool =
                str_opt("tool").ok_or("tool: missing `tool` (a tool id from drawing_tools)")?;
            let list = item
                .get("points")
                .and_then(Value::as_array)
                .ok_or("tool: `points` must be a list of {time, price}")?;
            let mut points = Vec::new();
            for (at, one) in list.iter().enumerate() {
                let field = |key: &str| {
                    one.get(key)
                        .and_then(Value::as_f64)
                        .ok_or_else(|| format!("tool: point {} needs numeric `{key}`", at + 1))
                };
                points.push((field("time")?, field("price")?));
            }
            Ok(DrawItem::Tool {
                tool,
                points,
                text: str_opt("text").or_else(|| str_opt("label")),
                color: str_opt("color"),
                extend_bars,
                font_size,
                extras,
            })
        }
        other if zt_core::drawings::Tool::of(other).is_some() => {
            let list = item
                .get("points")
                .and_then(Value::as_array)
                .ok_or_else(|| format!("{other}: `points` must be a list of {{time, price}}"))?;
            let mut points = Vec::new();
            for (at, one) in list.iter().enumerate() {
                let field = |key: &str| {
                    one.get(key)
                        .and_then(Value::as_f64)
                        .ok_or_else(|| format!("{other}: point {} needs numeric `{key}`", at + 1))
                };
                points.push((field("time")?, field("price")?));
            }
            Ok(DrawItem::Tool {
                tool: other.to_string(),
                points,
                text: str_opt("text").or_else(|| str_opt("label")),
                color: str_opt("color"),
                extend_bars,
                font_size,
                extras,
            })
        }
        other => Err(format!("unknown draw item type `{other}`")),
    }
}

/// A list of timeframes under `key`, when given.
fn timeframes(input: &Value, key: &str) -> Result<Option<Vec<Timeframe>>, String> {
    let Some(list) = input.get(key).filter(|one| !one.is_null()) else {
        return Ok(None);
    };
    let list = list
        .as_array()
        .ok_or_else(|| format!("`{key}` must be a list"))?;
    let mut all = Vec::new();
    for one in list {
        let typed = one.as_str().unwrap_or_default();
        let timeframe = Timeframe::parse(typed)
            .or_else(|| Timeframe::typed(typed))
            .ok_or_else(|| format!("unknown timeframe `{typed}`"))?;
        if !all.contains(&timeframe) {
            all.push(timeframe);
        }
    }
    Ok(Some(all))
}

/// The toolbar's timeframes after a [`Command::FavouriteTimeframes`]: the whole list when
/// `only` is given, then those added and those taken off. The last one always stays.
pub fn favourites_after(
    bar: zt_core::market::BarTimeframes,
    add: &[Timeframe],
    remove: &[Timeframe],
    only: Option<&[Timeframe]>,
) -> zt_core::market::BarTimeframes {
    let mut bar = bar;
    let set = |bar: &mut zt_core::market::BarTimeframes, one: Timeframe, on: bool| {
        if bar.has(one) != on {
            bar.toggle(one);
        }
    };
    if let Some(only) = only {
        // Put the wanted ones on first, so the last one left is never one of them.
        for one in only {
            set(&mut bar, *one, true);
        }
        for one in Timeframe::all().filter(|one| !only.contains(one)) {
            set(&mut bar, one, false);
        }
    }
    for one in add {
        set(&mut bar, *one, true);
    }
    for one in remove {
        set(&mut bar, *one, false);
    }
    bar
}

/// A value a chart setting accepts, from what the model wrote: `"14"` may stand for 14.
fn setting_value(key: Key, value: &Value) -> Result<Value, String> {
    let wrong = || format!("`{}` takes {}", key.as_str(), kind_text(key));
    let value = match (key.kind(), value) {
        (Kind::Switch, Value::String(text)) => match text.as_str() {
            "true" | "on" => Value::Bool(true),
            "false" | "off" => Value::Bool(false),
            _ => return Err(wrong()),
        },
        (Kind::Integer(..), Value::String(text)) => {
            Value::from(text.trim().parse::<i64>().map_err(|_| wrong())?)
        }
        (Kind::Integer(..), Value::Number(number)) if number.as_i64().is_none() => {
            let whole = number.as_f64().ok_or_else(wrong)?;
            if whole.fract() != 0.0 {
                return Err(wrong());
            }
            Value::from(whole as i64)
        }
        (Kind::Number(..), Value::String(text)) => {
            Value::from(text.trim().parse::<f64>().map_err(|_| wrong())?)
        }
        (Kind::Colour, Value::String(text)) => Value::String(text.trim().to_lowercase()),
        _ => value.clone(),
    };
    if key.accepts(&value) {
        Ok(value)
    } else {
        Err(wrong())
    }
}

/// A built-in indicator by its id, the id without `builtin.`, or its name.
fn study(name: &str) -> Result<&'static Definition, String> {
    let wanted = name.trim().to_lowercase();
    indicators::ALL
        .iter()
        .filter(|one| indicators::offered(one))
        .find(|one| {
            one.id == wanted
                || one.id.rsplit('.').next() == Some(wanted.as_str())
                || one.name.to_lowercase() == wanted
        })
        .ok_or_else(|| format!("no built-in indicator `{name}`; write it with write_pine"))
}

/// Inputs of a built-in indicator, checked against what each one takes.
pub fn study_inputs(
    definition: &Definition,
    given: &Value,
) -> Result<Vec<(String, Value)>, String> {
    let given = given.as_object().ok_or("`inputs` must be an object")?;
    let mut all = Vec::new();
    for (key, value) in given {
        let Some(input) = definition.inputs.iter().find(|one| one.key == key) else {
            let names: Vec<&str> = definition.inputs.iter().map(|one| one.key).collect();
            return Err(format!(
                "{} has no input `{key}`; it has {}",
                definition.name,
                if names.is_empty() {
                    "none".to_string()
                } else {
                    names.join(", ")
                }
            ));
        };
        all.push((key.clone(), input_value(input.setting, key, value)?));
    }
    Ok(all)
}

fn input_value(setting: Setting, key: &str, value: &Value) -> Result<Value, String> {
    match setting {
        Setting::Number {
            least, most, whole, ..
        } => {
            let number = value
                .as_f64()
                .or_else(|| value.as_str().and_then(|one| one.trim().parse().ok()))
                .filter(|one| one.is_finite())
                .ok_or_else(|| format!("`{key}` takes a number"))?;
            if !(least..=most).contains(&number) {
                return Err(format!("`{key}` takes {least}-{most}"));
            }
            Ok(if whole {
                Value::from(number.round() as i64)
            } else {
                Value::from(number)
            })
        }
        Setting::Switch(_) => value
            .as_bool()
            .map(Value::Bool)
            .ok_or_else(|| format!("`{key}` takes true or false")),
        Setting::Choice { all, .. } => {
            let word = value.as_str().unwrap_or_default();
            all.iter()
                .find(|one| one.eq_ignore_ascii_case(word))
                .map(|one| Value::from(*one))
                .ok_or_else(|| format!("`{key}` takes one of {}", all.join(", ")))
        }
        Setting::Colour(_) => {
            let text = value.as_str().unwrap_or_default().trim().to_lowercase();
            zt_application::chart_settings::parse_colour(&text)
                .map(|_| Value::String(text))
                .ok_or_else(|| format!("`{key}` takes a colour #RRGGBB"))
        }
        Setting::Words(_) => value
            .as_str()
            .map(|one| Value::String(one.chars().take(120).collect()))
            .ok_or_else(|| format!("`{key}` takes text")),
    }
}

/// Charts drawn on the board: each must fit on it and none may overlap another.
fn drawn_layout(charts: &Value) -> Result<Command, String> {
    use zt_core::layout::arrangement::Block;
    let list = charts.as_array().ok_or("`charts` must be a list")?;
    if list.is_empty() || list.len() > MOST_CHARTS {
        return Err("`charts` must hold 1-16 places".into());
    }
    let mut blocks: Vec<Block> = Vec::new();
    for (index, place) in list.iter().enumerate() {
        let field = |key: &str| {
            place
                .get(key)
                .and_then(Value::as_u64)
                .map(|one| one as usize)
        };
        let (Some(x), Some(y), Some(wide), Some(tall)) =
            (field("x"), field("y"), field("wide"), field("tall"))
        else {
            return Err(format!("chart {} needs x, y, wide and tall", index + 1));
        };
        let fits = |from: usize, long: usize| long > 0 && from < BOARD && long <= BOARD - from;
        if !fits(x, wide) || !fits(y, tall) {
            return Err(format!(
                "chart {} does not fit on the 16 × 16 board",
                index + 1
            ));
        }
        let block = Block { x, y, wide, tall };
        if let Some(other) = blocks.iter().position(|one| one.meets(&block)) {
            return Err(format!("charts {} and {} overlap", other + 1, index + 1));
        }
        blocks.push(block);
    }
    Ok(Command::Layout(Layout::Blocks(blocks)))
}

/// Board blocks of an even grid, as a drawn layout wants them: each place takes the chart
/// that was there by number, new places get a chart of their own.
pub fn grid_blocks(
    columns: usize,
    rows: usize,
    existing: usize,
) -> Vec<(zt_core::layout::arrangement::Block, Option<usize>)> {
    use zt_core::layout::arrangement::Block;
    let line = |index: usize, count: usize| (BOARD * index + count / 2) / count;
    let mut blocks = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let (x, y) = (line(column, columns), line(row, rows));
            let block = Block {
                x,
                y,
                wide: line(column + 1, columns) - x,
                tall: line(row + 1, rows) - y,
            };
            let index = blocks.len();
            blocks.push((block, (index < existing).then_some(index)));
        }
    }
    blocks
}
