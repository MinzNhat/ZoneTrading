//! What a person draws on a chart. A drawing stays the JSON object both apps share, so every
//! option this app does not know yet survives; the rules read it through [`Drawing`].
//! Times are unix seconds, prices those of the broker.
pub mod alerts;
mod anchor;
mod annotations;
mod board;
mod build;
mod edit;
mod fib_tools;
mod fibonacci;
mod gann;
mod geometry;
mod lines;
mod options;
mod pitchforks;
mod plane;
mod position;
pub mod position_levels;
pub use position::{progress as position_progress, Progress as PositionProgress};
pub mod presets;
mod ranges;
pub mod settings;
mod shape;
mod shapes;
mod stickers;
mod sync;
pub mod templates;
mod tools;
mod volume;

pub use board::{Board, Cursor, Magnet, Pointer};
pub use geometry::{Pt, Zone};
pub use plane::Plane;
pub use shape::{Looks, Mark, Measure, Shape, Tag};
pub use stickers::{StickerSet, FIRST_STICKER, STICKER_SETS};
pub use sync::{add, rebase, Mutation, Rebased};
pub use tools::{Group, Points, Tool, GROUPS, MEASURE};

use serde_json::{Map, Value};

/// Red, green, blue and opacity, 0 to 1.
pub type Colour = [f32; 4];

/// The types this app can draw. Each variant is the drawing tool of the same name; the saved
/// `type` names map to them in `Kind::of`.
#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Trendline,
    Horizontal,
    Vertical,
    Channel,
    Rectangle,
    Fibonacci,
    Extension,
    Position,
    Ellipse,
    Triangle,
    Arrow,
    Path,
    Text,
    Note,
    PriceNote,
    InfoLine,
    TrendAngle,
    HorizontalRay,
    CrossLine,
    FlatChannel,
    DisjointChannel,
    DateRange,
    PriceRange,
    DatePriceRange,
    Forecast,
    Projection,
    Regression,
    Pitchfork,
    GannBox,
    GannSquare,
    GannFan,
    CyclicLines,
    TimeCycles,
    SineLine,
    FibChannel,
    FibTimeZone,
    FibSpeedFan,
    FibCircles,
    FibArcs,
    FibWedge,
    FibSpiral,
    Circle,
    TurnedRectangle,
    Arc,
    Curve,
    ArrowMarker,
    ArrowUp,
    ArrowDown,
    Callout,
    Comment,
    PriceLabel,
    Signpost,
    Flag,
    /// A picture: a rocket, a star, a flame.
    Sticker,
    BarsPattern,
    AnchoredVwap,
    FixedProfile,
    AnchoredProfile,
    /// Kept as it is, and not drawn.
    Unknown,
}

impl Kind {
    fn of(name: &str) -> Self {
        match name {
            "trendline" => Self::Trendline,
            "horizontal" => Self::Horizontal,
            "vertical" => Self::Vertical,
            "channel" => Self::Channel,
            "rectangle" => Self::Rectangle,
            "fibonacci" => Self::Fibonacci,
            "fibextension" => Self::Extension,
            "position" => Self::Position,
            "ellipse" => Self::Ellipse,
            "triangle" => Self::Triangle,
            "arrow" => Self::Arrow,
            "path" => Self::Path,
            "text" => Self::Text,
            "note" => Self::Note,
            "price-note" => Self::PriceNote,
            "info-line" => Self::InfoLine,
            "trend-angle" => Self::TrendAngle,
            "horizontal-ray" => Self::HorizontalRay,
            "cross-line" => Self::CrossLine,
            "flat-top-bottom" => Self::FlatChannel,
            "disjoint-channel" => Self::DisjointChannel,
            "date-range" => Self::DateRange,
            "price-range" => Self::PriceRange,
            "date-price-range" => Self::DatePriceRange,
            "forecast" => Self::Forecast,
            "projection" => Self::Projection,
            "regression-trend" => Self::Regression,
            "pitchfork" | "schiff-pitchfork" | "modified-schiff-pitchfork" | "inside-pitchfork" => {
                Self::Pitchfork
            }
            "gann-box" => Self::GannBox,
            "gann-square" => Self::GannSquare,
            "gann-fan" => Self::GannFan,
            "cyclic-lines" => Self::CyclicLines,
            "time-cycles" => Self::TimeCycles,
            "sine-line" => Self::SineLine,
            "fib-channel" => Self::FibChannel,
            "fib-time-zone" => Self::FibTimeZone,
            "fib-speed-fan" => Self::FibSpeedFan,
            "fib-circles" => Self::FibCircles,
            "fib-arcs" => Self::FibArcs,
            "fib-wedge" => Self::FibWedge,
            "fib-spiral" => Self::FibSpiral,
            "circle" => Self::Circle,
            "rotated-rectangle" => Self::TurnedRectangle,
            "arc" => Self::Arc,
            "curve" => Self::Curve,
            "arrow-marker" => Self::ArrowMarker,
            "arrow-mark-up" => Self::ArrowUp,
            "arrow-mark-down" => Self::ArrowDown,
            "callout" => Self::Callout,
            "comment" => Self::Comment,
            "price-label" => Self::PriceLabel,
            "signpost" => Self::Signpost,
            "flag-mark" => Self::Flag,
            "sticker" => Self::Sticker,
            "bars-pattern" => Self::BarsPattern,
            "anchored-vwap" => Self::AnchoredVwap,
            "fixed-range-volume-profile" => Self::FixedProfile,
            "anchored-volume-profile" => Self::AnchoredProfile,
            _ => Self::Unknown,
        }
    }

    /// A Fibonacci retracement or extension.
    pub fn is_fib(self) -> bool {
        matches!(self, Self::Fibonacci | Self::Extension)
    }
}

/// A dash pattern of a drawing's line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dash {
    /// A continuous line.
    #[default]
    Solid,
    /// Dashes.
    Dashed,
    /// Dots.
    Dotted,
    /// Dashes and dots.
    DashDot,
}

impl Dash {
    /// Every pattern, in menu order.
    pub const ALL: [Self; 4] = [Self::Solid, Self::Dashed, Self::Dotted, Self::DashDot];

    /// Its name, as saved in `lineStyle`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Dashed => "dashed",
            Self::Dotted => "dotted",
            Self::DashDot => "dash-dot",
        }
    }

    fn of(name: Option<&str>) -> Option<Self> {
        Self::ALL.into_iter().find(|one| Some(one.as_str()) == name)
    }

    /// Drawn and left out, in turn. All zero is a whole line.
    pub fn pattern(self) -> [f64; 4] {
        match self {
            Self::Solid => [0.0; 4],
            Self::Dashed => [6.0, 6.0, 6.0, 6.0],
            Self::Dotted => [2.0, 3.0, 2.0, 3.0],
            Self::DashDot => [6.0, 3.0, 1.0, 3.0],
        }
    }
}

/// `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(…)` and `rgba(…)`.
pub fn read_colour(text: &str) -> Option<Colour> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix('#') {
        let long: String = match hex.len() {
            3 | 4 => hex.chars().flat_map(|one| [one, one]).collect(),
            _ => hex.to_string(),
        };
        let part = |at: usize| u8::from_str_radix(long.get(at..at + 2)?, 16).ok();
        let whole = long.is_ascii() && matches!(long.len(), 6 | 8);
        let alpha = if long.len() == 8 { part(6)? } else { 255 };
        let all = [part(0)?, part(2)?, part(4)?, alpha];
        return whole.then(|| all.map(|one| f32::from(one) / 255.0));
    }
    let inner = text.strip_prefix("rgb")?.trim_start_matches('a');
    let inner = inner.strip_prefix('(')?.strip_suffix(')')?;
    let mut parts = inner
        .split([',', ' ', '/'])
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<f32>().ok());
    let mut next = || parts.next().flatten().filter(|one| one.is_finite());
    let (red, green, blue) = (next()?, next()?, next()?);
    let alpha = next().unwrap_or(1.0).clamp(0.0, 1.0);
    Some([red / 255.0, green / 255.0, blue / 255.0, alpha])
}

/// A colour `0xrrggbb` as `#rrggbb`.
pub fn write_colour(colour: u32) -> String {
    format!("#{colour:06x}")
}

fn faded(colour: Colour, opacity: f64) -> Colour {
    let [red, green, blue, alpha] = colour;
    [red, green, blue, alpha * opacity.clamp(0.0, 1.0) as f32]
}

/// A whole number is written as one, as the old app does.
pub fn number(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 9e15 {
        return (value as i64).into();
    }
    value.into()
}

/// One drawing: the saved JSON object, read through methods.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing(Map<String, Value>);

impl Drawing {
    /// Anything with a name: what this app does not know is kept for the one that does.
    pub fn read(value: &Value) -> Option<Self> {
        let drawing = Self(value.as_object()?.clone());
        (!drawing.id().is_empty()).then_some(drawing)
    }

    /// The saved object, as it is stored and shared.
    pub fn value(&self) -> Value {
        Value::Object(self.0.clone())
    }

    /// Its id; empty when it has none.
    pub fn id(&self) -> &str {
        self.word("id").unwrap_or_default()
    }

    /// What type it is; [`Kind::Unknown`] for a type this app does not draw.
    pub fn kind(&self) -> Kind {
        Kind::of(self.word("type").unwrap_or_default())
    }

    /// One field, or one of a group: `noteSettings/offsetX`.
    fn get(&self, path: &str) -> Option<&Value> {
        let mut parts = path.split('/');
        let first = self.0.get(parts.next()?)?;
        let found = parts.try_fold(first, |one, key| one.get(key))?;
        Some(found).filter(|one| !one.is_null())
    }

    /// A finite number at `path`, such as `noteSettings/offsetX`.
    pub fn number(&self, path: &str) -> Option<f64> {
        self.get(path)?.as_f64().filter(|one| one.is_finite())
    }

    /// A number inside its limits.
    fn within(&self, path: &str, fallback: f64, least: f64, most: f64) -> f64 {
        self.number(path).unwrap_or(fallback).clamp(least, most)
    }

    /// A text at `path`.
    pub fn word(&self, path: &str) -> Option<&str> {
        self.get(path)?.as_str()
    }

    /// The levels it shows (its own, or its tool's defaults), lowest first as stored.
    pub fn levels(&self) -> Vec<f64> {
        if matches!(self.kind(), Kind::Fibonacci | Kind::Extension) {
            return fibonacci::stored(self)
                .iter()
                .filter(|one| one["enabled"].as_bool().unwrap_or(true))
                .filter_map(|one| one["value"].as_f64())
                .collect();
        }
        options::Options::of(self)
            .rungs("levels")
            .into_iter()
            .map(|rung| rung.value)
            .collect()
    }

    /// A switch at `path`, or `fallback` when it is not set.
    pub fn flag(&self, path: &str, fallback: bool) -> bool {
        self.get(path).and_then(Value::as_bool).unwrap_or(fallback)
    }

    /// A colour at `path`.
    pub fn colour(&self, path: &str) -> Option<Colour> {
        read_colour(self.word(path)?)
    }

    /// The colour of the drawing itself.
    pub fn ink(&self) -> Colour {
        self.colour("color").unwrap_or([0.94, 0.725, 0.043, 1.0])
    }

    /// Line width in pixels, 0.1 to 60; `fallback` when not set.
    pub fn width(&self, fallback: f64) -> f64 {
        self.within("width", fallback, 0.1, 60.0)
    }

    /// Line dash pattern; solid when not set.
    pub fn dash(&self) -> Dash {
        Dash::of(self.word("lineStyle")).unwrap_or_default()
    }

    fn opacity(&self) -> f64 {
        self.within("opacity", 1.0, 0.0, 1.0)
    }

    /// Locked: it cannot be moved or changed.
    pub fn is_locked(&self) -> bool {
        self.flag("locked", false)
    }

    /// Hidden on every chart.
    pub fn is_hidden(&self) -> bool {
        self.flag("hidden", false)
    }

    /// Sets one top-level field.
    pub fn set(&mut self, key: &str, value: impl Into<Value>) {
        self.0.insert(key.to_string(), value.into());
    }

    fn set_number(&mut self, key: &str, value: f64) {
        self.set(key, number(value));
    }

    /// Removes one top-level field.
    pub fn remove(&mut self, key: &str) {
        self.0.remove(key);
    }

    /// One field of a group; the others of it stay.
    fn set_in(&mut self, group: &str, key: &str, value: impl Into<Value>) {
        let all = self.0.entry(group).or_insert(Value::Null);
        if !all.is_object() {
            *all = Value::Object(Map::new());
        }
        all[key] = value.into();
    }

    /// Whether this tool supports projecting to the current bar + N bars.
    pub fn supports_current_bar_extension(&self) -> bool {
        matches!(
            self.kind(),
            Kind::Trendline | Kind::Fibonacci | Kind::Extension | Kind::Rectangle | Kind::Position
        ) && !self.flag("measure", false)
    }

    /// Current-bar projection flag and bar offset (`0..=5000`, default `15`).
    pub fn current_bar_extension(&self) -> (bool, u32) {
        let group = if self.kind().is_fib() {
            "fibSettings/"
        } else {
            ""
        };
        let enabled = self.flag(&format!("{group}extendFromCurrent"), false);
        let bars = self
            .within(&format!("{group}extendBars"), 15.0, 0.0, 5_000.0)
            .round() as u32;
        (enabled, bars)
    }

    /// Updates current-bar projection, clearing `extendRight` when enabled as the old app does.
    pub fn set_current_bar_extension(&mut self, enabled: bool, bars: u32) {
        let count = bars.min(5_000);
        if self.kind().is_fib() {
            self.set_in("fibSettings", "extendFromCurrent", enabled);
            self.set_in("fibSettings", "extendBars", count);
            if enabled {
                self.set_in("fibSettings", "extendRight", false);
            }
        } else {
            self.set("extendFromCurrent", enabled);
            self.set("extendBars", count);
            if enabled {
                self.set("extendRight", false);
                if self.kind() == Kind::Position {
                    self.set_in("positionSettings", "extendRight", false);
                }
            }
        }
    }

    /// Whether its sides reach the edges of the plot, or the newest candle and some bars more.
    fn reach(&self) -> Reach {
        let group = match self.kind() {
            kind if kind.is_fib() => "fibSettings/",
            _ => "",
        };
        let flag = |name: &str| self.flag(&format!("{group}{name}"), false);
        let bars = self.within(&format!("{group}extendBars"), 15.0, 0.0, 5_000.0);
        Reach {
            left: flag("extendLeft"),
            right: flag("extendRight"),
            ahead: flag("extendFromCurrent").then_some(bars.round()),
        }
    }

    /// The list of intervals it is limited to; `None` shows it on all.
    pub fn timeframes(&self) -> Option<Vec<&str>> {
        if let Some(own) = self.0.get("visibleTimeframes") {
            return (!own.is_null()).then(|| names(own));
        }
        let group = match self.kind() {
            kind if kind.is_fib() => "fibSettings",
            Kind::Position => "positionSettings",
            _ => "",
        };
        let chosen = self.0.get(group).and_then(|group| group.get("timeframes"));
        let chosen = chosen.map(names).unwrap_or_default();
        let filled = self.kind().is_fib() && !chosen.is_empty();
        let limited = self.flag(&format!("{group}/restrictTimeframes"), filled);
        let chosen = limited.then_some(chosen);
        if self.word("visibility") != Some("tf") {
            return chosen;
        }
        let created = self.word("createdTf");
        let created = created.filter(|one| chosen.as_ref().is_none_or(|all| all.contains(one)));
        Some(created.into_iter().collect())
    }

    /// Whether the person can type words directly on the chart for this drawing.
    pub fn has_words(&self) -> bool {
        match self.kind() {
            Kind::Text
            | Kind::Note
            | Kind::PriceNote
            | Kind::Callout
            | Kind::Comment
            | Kind::Signpost
            | Kind::PriceLabel
            | Kind::Arrow
            | Kind::Horizontal
            | Kind::HorizontalRay
            | Kind::Vertical
            | Kind::CrossLine
            | Kind::InfoLine
            | Kind::TrendAngle
            | Kind::Rectangle
            | Kind::Ellipse
            | Kind::Triangle
            | Kind::Circle
            | Kind::Arc
            | Kind::Curve
            | Kind::TurnedRectangle
            | Kind::ArrowMarker
            | Kind::ArrowUp
            | Kind::ArrowDown => true,
            Kind::Trendline => !self.flag("measure", false),
            Kind::Path => {
                self.word("elliottPattern").is_none()
                    && self.word("pathPattern").is_none()
                    && !matches!(self.word("pathKind"), Some("brush" | "highlighter"))
            }
            _ => false,
        }
    }

    /// Whether the drawing shows text or wave/pattern labels whose colour and size can be styled.
    pub fn has_text_style(&self) -> bool {
        self.has_words()
            || self.word("elliottPattern").is_some()
            || self.word("pathPattern").is_some()
    }

    /// Current text content of this drawing, checking both top-level and `toolOptions/text`.
    pub fn text_words(&self) -> &str {
        if let Some(text) = self.word("text").filter(|one| !one.is_empty()) {
            return text;
        }
        self.word("toolOptions/text")
            .or_else(|| self.word("text"))
            .unwrap_or("")
    }

    /// Current text colour of this drawing, checking tool-specific paths before falling back to ink.
    pub fn text_colour(&self) -> Colour {
        let own = match self.kind() {
            Kind::Note | Kind::PriceNote => self
                .colour("noteSettings/textColor")
                .or_else(|| self.colour("textColor")),
            Kind::InfoLine | Kind::TrendAngle | Kind::HorizontalRay | Kind::CrossLine => self
                .colour("toolOptions/textColor")
                .or_else(|| self.colour("textColor")),
            _ => self.colour("textColor"),
        };
        own.unwrap_or_else(|| self.ink())
    }

    /// Current font size of this drawing's text or wave/pattern labels.
    pub fn font_size(&self) -> f64 {
        let fallback = 8.0;
        match self.kind() {
            Kind::InfoLine | Kind::TrendAngle | Kind::HorizontalRay | Kind::CrossLine => self
                .number("toolOptions/fontSize")
                .or_else(|| self.number("fontSize"))
                .unwrap_or(fallback)
                .clamp(6.0, 72.0),
            _ => self.within("fontSize", fallback, 6.0, 72.0),
        }
    }

    /// A text that has no words yet.
    pub fn is_blank(&self) -> bool {
        self.kind() == Kind::Text && self.word("text").is_none_or(str::is_empty)
    }

    /// Shown on charts of this interval: not hidden, and the interval is among its chosen ones.
    pub fn is_on(&self, timeframe: &str) -> bool {
        let chosen = self.timeframes();
        !self.is_hidden() && chosen.is_none_or(|all| all.contains(&timeframe))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Reach {
    left: bool,
    right: bool,
    ahead: Option<f64>,
}

fn names(list: &Value) -> Vec<&str> {
    let list = list.as_array().into_iter().flatten();
    list.filter_map(Value::as_str).collect()
}

/// The drawings in a document, in the order they are drawn.
pub fn read_all(list: &Value) -> Vec<Drawing> {
    let list = list.as_array().into_iter().flatten();
    let mut all: Vec<Drawing> = list.filter_map(Drawing::read).collect();
    in_order(&mut all);
    all
}

fn in_order(all: &mut [Drawing]) {
    all.sort_by(|one, other| {
        let place = |one: &Drawing| one.number("zIndex").unwrap_or(0.0);
        place(one).total_cmp(&place(other))
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn colours_are_read_in_every_form() {
        assert_eq!(read_colour("#fff"), Some([1.0; 4]));
        assert_eq!(read_colour("#ff000080").unwrap()[3], 128.0 / 255.0);
        assert_eq!(
            read_colour("rgba(255, 0, 0, .5)"),
            Some([1.0, 0.0, 0.0, 0.5])
        );
        assert_eq!(read_colour("red"), None);
        assert_eq!(read_colour("#ééé"), None);
    }

    #[test]
    fn a_drawing_keeps_what_it_does_not_know() {
        let value = json!({ "id": "a", "type": "later", "price": 5, "more": { "x": [1] } });
        let drawing = Drawing::read(&value).unwrap();
        assert_eq!(drawing.kind(), Kind::Unknown);
        assert_eq!(drawing.value(), value);
    }

    #[test]
    fn intervals_limit_where_it_shows() {
        let drawing = |more: Value| {
            let mut value = json!({ "id": "a", "type": "fibonacci" });
            for (key, one) in more.as_object().unwrap() {
                value[key] = one.clone();
            }
            Drawing::read(&value).unwrap()
        };
        assert!(drawing(json!({ "visibleTimeframes": null })).is_on("1h"));
        assert!(!drawing(json!({ "visibleTimeframes": ["5m"] })).is_on("1h"));
        assert!(drawing(json!({ "fibSettings": { "timeframes": ["1h"] } })).is_on("1h"));
        assert!(!drawing(json!({ "fibSettings": { "timeframes": ["1h"] } })).is_on("5m"));
        let old = json!({ "visibility": "tf", "createdTf": "5m" });
        assert!(drawing(old.clone()).is_on("5m"));
        assert!(!drawing(old).is_on("1h"));
        assert!(!drawing(json!({ "hidden": true })).is_on("1h"));
    }

    #[test]
    fn current_bar_extension_matches_supported_tools_and_clears_extend_right() {
        let mut trend =
            Drawing::read(&json!({ "id": "t", "type": "trendline", "extendRight": true })).unwrap();
        assert!(trend.supports_current_bar_extension());
        assert_eq!(trend.current_bar_extension(), (false, 15));
        trend.set_current_bar_extension(true, 30);
        assert_eq!(trend.current_bar_extension(), (true, 30));
        assert!(!trend.flag("extendRight", true));

        let mut fib = Drawing::read(
            &json!({ "id": "f", "type": "fibonacci", "fibSettings": { "extendRight": true } }),
        )
        .unwrap();
        assert!(fib.supports_current_bar_extension());
        fib.set_current_bar_extension(true, 9_999);
        assert_eq!(fib.current_bar_extension(), (true, 5_000));
        assert!(!fib.flag("fibSettings/extendRight", true));

        let mut pos = Drawing::read(
            &json!({ "id": "p", "type": "position", "positionSettings": { "extendRight": true } }),
        )
        .unwrap();
        assert!(pos.supports_current_bar_extension());
        pos.set_current_bar_extension(true, 20);
        assert_eq!(pos.current_bar_extension(), (true, 20));
        assert!(!pos.flag("positionSettings/extendRight", true));

        let rect = Drawing::read(&json!({ "id": "r", "type": "rectangle" })).unwrap();
        assert!(rect.supports_current_bar_extension());
        let measure =
            Drawing::read(&json!({ "id": "m", "type": "trendline", "measure": true })).unwrap();
        assert!(!measure.supports_current_bar_extension());
        let horiz = Drawing::read(&json!({ "id": "h", "type": "horizontal" })).unwrap();
        assert!(!horiz.supports_current_bar_extension());
    }
}
