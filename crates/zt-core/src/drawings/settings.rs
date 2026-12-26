//! What a person can set for a drawing: the rows of its settings with their values now, and how a
//! changed value is stored. A row names its values by their path in the saved drawing, so what it
//! shows is what the shape reads.
use super::{
    build::{self, set_path},
    fibonacci, number, options, position, read_colour,
    shape::path_of,
    write_colour, Drawing, Kind,
};
pub use crate::layout::setting_rows::{Held, Part, Row};
use serde_json::{json, Map, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Style,
    Levels,
    Text,
    Coordinates,
    Visibility,
    /// The looks that come with the app, each with a line on what it is for.
    Templates,
}

/// Whether it is seen at all, and whether on every interval; not fields of the drawing.
const SHOWN: &str = "showDrawing";
pub const EVERYWHERE: &str = "everywhere";

const STATS: &str = "#stats @showPriceRange @showPercentChange @showTicks @showBars \
    @showDateRange @showDistance @showAngle @statsPosition @alwaysShowStats";
const STATS_CARD: &str = "#statsLabel @statsBackground @statsTextColor";
const LINE: &str = "line:color+width+lineStyle";
const FILL: &str = "fill:fillColor+fillOpacity";
const BACKED: &str = "fill:@background+fillColor+fillOpacity";
const SHOWN_FILL: &str = "fill:@showBackground+fillColor+fillOpacity";
const REACH: &str = "extendLeft extendRight extendFromCurrent+extendBars";
const OWN_WORDS: &str = "text fontSize bold textColor";
const INNER_WORDS: &str = "text fontSize bold textColor @textVAlign @textHAlign @wrap";
const LABEL: &str = "fill:fillColor+fillOpacity \
    border:@border/enabled+@border/color+@borderWidth";
const LABEL_WORDS: &str = "text fontSize bold textColor @wrap @wrapWidth";
const CHANNEL: &str = "@middleLine @extendLeft @extendRight @priceLabels";
const RANGE_LABEL: &str = "#label @labelBackground @labelTextColor #stats";
const NOTE: &str = "#noteCard \
    fill:noteSettings/backgroundColor+noteSettings/backgroundOpacity \
    border:noteSettings/showBorder+noteSettings/borderColor+noteSettings/borderWidth \
    noteSettings/padding \
    connector:noteSettings/showLine+noteSettings/lineColor+noteSettings/lineWidth";
const PROFILE: &str = "#inputs @rowsLayout @rowSize @volume @valueAreaVolume #histogram \
    @showHistogram @upColor @downColor @valueAreaUpColor @valueAreaDownColor @placement \
    @widthPercent @showValues #lines @poc @pocLabel @extendPocRight @showValueArea @vah @val \
    @extendValueAreaRight @developingPoc @developingValueArea";
const PLAN: &str = "positionSettings/showFills positionSettings/fillStyle \
    profit:profitColor+positionSettings/profitOpacity \
    loss:lossColor+positionSettings/lossOpacity \
    border:positionSettings/showBorders+positionSettings/borderOpacity positionSettings/showProgressFill \
    extendFromCurrent \
    #priceLine priceLine:showPositionPriceLine+positionPriceLineColor+positionPriceLineStyle \
    #stats positionSettings/statsVisibility positionSettings/statsFormat \
    positionSettings/showPrice positionSettings/showPercent positionSettings/showTicks \
    positionSettings/showCash positionSettings/showQuantity positionSettings/showRiskReward \
    positionSettings/showPnl positionSettings/showStatus positionSettings/axisLabels";
const RATIOS: &str = "fibSettings/showLines \
    trendLine:fibSettings/showTrendLine+fibSettings/trendColor+fibSettings/trendWidth+\
fibSettings/trendStyle fibSettings/singleColor fibSettings/reverse fibSettings/scale \
    fibSettings/extendLeft fibSettings/extendRight \
    fibSettings/extendFromCurrent+fibSettings/extendBars \
    #fill fill:fibSettings/showFills+fibSettings/fillOpacity fibSettings/fillStyle \
    #labels fibSettings/showLabels fibSettings/showValues fibSettings/showPrices \
    fibSettings/showText fibSettings/valueFormat fibSettings/labelLayout \
    fibSettings/labelHorizontal fibSettings/labelVertical fibSettings/fontSize \
    fibSettings/bold fibSettings/avoidLabelOverlap \
    fibSettings/labelBackground+fibSettings/labelBackgroundColor fibSettings/axisLabels";

/// The rows of the page for how it looks.
#[rustfmt::skip]
fn style(drawing: &Drawing) -> Vec<&'static str> {
    match drawing.kind() {
        Kind::Trendline if drawing.flag("measure", false) => vec![
            LINE,
            "#measure measureSettings/showBackground+measureSettings/backgroundColor+\
measureSettings/backgroundOpacity measureSettings/showHorizontal \
             measureSettings/showVertical measureSettings/showArrows",
            STATS, STATS_CARD,
        ],
        Kind::Trendline => vec![
            LINE, "opacity", REACH, "arrowStart arrowEnd @middlePoint @priceLabels",
            STATS, STATS_CARD,
        ],
        Kind::Arrow | Kind::SineLine => vec![LINE],
        Kind::Horizontal | Kind::HorizontalRay | Kind::CrossLine => vec![LINE, "@showPriceLabel"],
        Kind::Vertical => vec![LINE, "@extend"],
        Kind::Channel | Kind::FlatChannel | Kind::DisjointChannel => vec![LINE, SHOWN_FILL, CHANNEL],
        Kind::InfoLine | Kind::TrendAngle => vec![
            LINE, "@leftEnd @rightEnd @extendLeft @extendRight @middlePoint @priceLabels", STATS,
        ],
        Kind::Ellipse => vec![
            LINE, SHOWN_FILL, "@border @middleLine @extendLeft @extendRight",
        ],
        Kind::Triangle => vec![LINE, SHOWN_FILL, "@border"],
        Kind::Rectangle => vec![
            "border:rectangleSettings/showBorder+color+width+lineStyle",
            "fill:rectangleSettings/showFill+fillColor+fillOpacity",
            "rectangleSettings/fillStyle rectangleSettings/fillColor2",
            REACH,
            "middleLine:rectangleSettings/showCenterLine+rectangleSettings/centerLineColor+\
rectangleSettings/centerLineWidth+rectangleSettings/centerLineStyle",
        ],
        Kind::Path => path_style(drawing),
        Kind::Text => vec![
            "textBg+textBgColor textBorder+textBorderColor",
            "@horizontalAnchor @verticalAlign @wordWrap @maxWidth",
        ],
        Kind::Note => vec![NOTE, "@wordWrap @maxWidth"],
        Kind::PriceNote => vec![
            NOTE, "noteSettings/decimalPlaces @priceDisplay @wordWrap @maxWidth",
        ],
        Kind::Fibonacci | Kind::Extension => vec![LINE, RATIOS],
        Kind::Position => vec![LINE, PLAN],
        Kind::DateRange => vec![
            LINE, SHOWN_FILL, "@border @extendTop @extendBottom",
            RANGE_LABEL, "@showBars @showTimeSpan @showVolume",
        ],
        Kind::PriceRange => vec![
            LINE, SHOWN_FILL, "@border @extendLeft @extendRight",
            RANGE_LABEL, "@showPriceChange @showPercent @showTicks",
        ],
        Kind::DatePriceRange => vec![
            LINE, SHOWN_FILL, "@border @extendLeft @extendRight", RANGE_LABEL,
            "@showPriceChange @showPercent @showTicks @showBars @showTimeSpan @showVolume",
        ],
        Kind::Forecast => vec![
            LINE, "#colours @colorBy @targetColor @successColor @failureColor @labelTextColor",
            "@showLabel @showBackground @background",
        ],
        Kind::Projection => vec![
            LINE, FILL, "#colours @colorByDirection @upColor @downColor @showBorder @showLabels",
        ],
        Kind::Regression => vec![
            "#inputs @source @useUpperDeviation @upperDeviation @useLowerDeviation",
            "@lowerDeviation #lines @baseLine @upLine @downLine @extendLeft @extendRight",
            BACKED, "@pearsonsR",
        ],
        Kind::Pitchfork => vec![
            LINE, "@variant @median @extendLines @extendBackward", BACKED,
        ],
        Kind::GannBox => vec![
            "@angles @reverse @zoneBackground", BACKED,
            "#labels @labelsLeft @labelsRight @labelsTop @labelsBottom",
        ],
        Kind::GannSquare => vec![LINE, "@fans @arcs @reverse", BACKED, "@labels"],
        Kind::GannFan => vec!["@background @backgroundOpacity @labels"],
        Kind::CyclicLines => vec!["@cycleLine"],
        Kind::TimeCycles => vec!["@cycleLine @baseline", BACKED],
        Kind::FibChannel => vec![
            "@levelsLine @extendLeft @extendRight @reverse @backgroundColors", BACKED,
            "#labels @showLabels @showPrices @levelFormat @labelsHorizontal @labelsVertical",
        ],
        Kind::FibTimeZone => vec![
            "@levelsLine @trendLine @backgroundColors", BACKED,
            "#labels @showLabels @labelsHorizontal @labelsVertical",
        ],
        Kind::FibSpeedFan => vec![
            "@levelsLine @grid @reverse @backgroundColors", BACKED,
            "#labels @leftLabels @rightLabels @topLabels @bottomLabels @levelFormat",
        ],
        Kind::FibCircles | Kind::FibArcs | Kind::FibWedge => vec![
            "@levelsLine @trendLine @fullCircles @backgroundColors", BACKED,
            "#labels @showLabels @levelFormat",
        ],
        Kind::FibSpiral => vec![LINE, "@counterClockwise @trendLine"],
        Kind::Circle | Kind::Arc => vec![LINE, BACKED],
        Kind::TurnedRectangle => vec![
            LINE, BACKED, "@middleLine @extendLeft @extendRight",
        ],
        Kind::Curve => vec![LINE, "@leftEnd @rightEnd @controlLines", BACKED],
        Kind::ArrowMarker => vec![FILL],
        Kind::ArrowUp | Kind::ArrowDown => vec![FILL, "@size"],
        Kind::Flag => vec![LINE, FILL, "@size"],
        Kind::Callout | Kind::Comment => vec![LABEL],
        Kind::PriceLabel => vec!["@showPrice", LABEL],
        Kind::Signpost => vec!["color @plate", LABEL, "@emoji @emojiChar"],
        Kind::BarsPattern => vec![LINE, FILL, "@mode @mirrored @flipped"],
        Kind::AnchoredVwap => vec![
            LINE, "@source #bands @band1 @band1Multiplier @band2 @band2Multiplier @band3",
            "@band3Multiplier @fillBands @bandFillOpacity #labels @priceLabel",
        ],
        Kind::FixedProfile | Kind::AnchoredProfile => vec![PROFILE],
        Kind::Unknown => Vec::new(),
    }
}

fn path_style(drawing: &Drawing) -> Vec<&'static str> {
    if drawing.word("elliottPattern").is_some() {
        return vec![LINE, "showWaveLabels"];
    }
    match (drawing.word("pathPattern"), drawing.word("pathKind")) {
        (Some("head-and-shoulders"), _) => vec![LINE, "showPatternLabels showNeckline"],
        (Some("xabcd" | "cypher" | "triangle-pattern"), _) => {
            vec![LINE, "showPatternLabels", FILL]
        }
        (Some(_), _) => vec![LINE, "showPatternLabels"],
        (_, Some("brush" | "highlighter")) => vec![LINE, "opacity"],
        (_, Some("polyline")) => vec![LINE, "@closePath @fill", FILL],
        _ => vec![LINE, "arrowStart arrowEnd @closePath @fill", FILL],
    }
}

fn levels(drawing: &Drawing) -> &'static str {
    match drawing.kind() {
        Kind::Fibonacci | Kind::Extension => "fibSettings/levels",
        Kind::Pitchfork
        | Kind::GannSquare
        | Kind::FibChannel
        | Kind::FibTimeZone
        | Kind::FibCircles
        | Kind::FibArcs
        | Kind::FibWedge => "@levels",
        Kind::GannBox | Kind::FibSpeedFan => "#priceLevels @priceLevels #timeLevels @timeLevels",
        Kind::GannFan => "@angles",
        _ => "",
    }
}

fn words(drawing: &Drawing) -> Vec<&'static str> {
    match drawing.kind() {
        Kind::Trendline if !drawing.flag("measure", false) => {
            vec![OWN_WORDS, "textAlign textPosition textOffsetX textOffsetY"]
        }
        Kind::Horizontal | Kind::Vertical | Kind::Arrow => {
            vec![OWN_WORDS, "textAlign textPosition textOffsetX textOffsetY"]
        }
        Kind::InfoLine | Kind::TrendAngle | Kind::HorizontalRay | Kind::CrossLine => {
            vec!["@text @fontSize @bold @textColor @textAlign @textPosition"]
        }
        Kind::Rectangle => vec![
            OWN_WORDS,
            "textAlign rectangleSettings/textPlacement rectangleSettings/textVertical",
        ],
        Kind::Ellipse | Kind::Triangle => vec![OWN_WORDS, "textAlign textPosition"],
        Kind::Path => {
            if drawing.word("elliottPattern").is_some() || drawing.word("pathPattern").is_some() {
                vec!["fontSize bold textColor textPosition"]
            } else if matches!(drawing.word("pathKind"), Some("brush" | "highlighter")) {
                Vec::new()
            } else {
                vec![OWN_WORDS, "textAlign textPosition"]
            }
        }
        Kind::Text => vec![OWN_WORDS, "textAlign"],
        Kind::Note | Kind::PriceNote => {
            vec!["text fontSize bold noteSettings/textColor noteSettings/textAlign"]
        }
        Kind::Circle | Kind::Arc | Kind::Curve | Kind::TurnedRectangle => vec![INNER_WORDS],
        Kind::ArrowMarker | Kind::ArrowUp | Kind::ArrowDown => vec![OWN_WORDS, "@textPosition"],
        Kind::Callout | Kind::Comment | Kind::Signpost => vec![LABEL_WORDS],
        Kind::PriceLabel => vec![OWN_WORDS],
        Kind::Position => vec![
            "positionSettings/targetLabel positionSettings/stopLabel",
            "positionSettings/entryLabel positionSettings/fontSize",
        ],
        _ => Vec::new(),
    }
}

/// A value as it is now, stored or not.
fn value_of(drawing: &Drawing, options: &Map<String, Value>, path: &str) -> Option<Value> {
    if let Some((key, inner)) = path.split_once('/').filter(|_| path.starts_with('@')) {
        return value_of(drawing, options, key)?.get(inner).cloned();
    }
    if let Some(key) = path.strip_prefix('@') {
        let mut base = match options.get(key) {
            Some(own) => return Some(own.clone()),
            None => builtin(drawing, key)?,
        };
        if options.is_empty() {
            if let Some(own) = drawing.get(&format!("toolOptions/{key}")) {
                options::overlay(&mut base, own);
            }
            return Some(base);
        }
        // An option that this tool does not have.
        return None;
    }
    if path == "fibSettings/levels" {
        return Some(Value::Array(fibonacci::stored(drawing)));
    }
    let own = drawing.get(path).cloned();
    own.or_else(|| fallback(drawing, path))
}

/// The words of a list: `#` begins a group, `@` is an option of the tool, `+` goes on in the
/// same row, and a name before `:` replaces that of the first value.
fn rows_of(drawing: &Drawing, list: &[&'static str]) -> Vec<Row> {
    let options = options::read(drawing);
    let mut rows: Vec<Row> = Vec::new();
    let mut heading = None;
    for one in list.iter().flat_map(|one| one.split_whitespace()) {
        if let Some(name) = one.strip_prefix('#') {
            heading = Some(name);
            continue;
        }
        let (name, paths) = match one.split_once(':') {
            Some((name, paths)) => (name, paths),
            None => {
                let first = one.split('+').next().unwrap_or(one);
                let name = first.trim_start_matches('@');
                (name.rsplit('/').next().unwrap_or(name), one)
            }
        };
        let mut parts = Vec::new();
        for path in paths.split('+') {
            let Some(value) = value_of(drawing, &options, path) else {
                continue;
            };
            let path = path.replace('@', "toolOptions/");
            match &value {
                Value::Array(steps) if name != "angles" || steps.len() > 1 => {
                    for (at, step) in steps.iter().enumerate() {
                        rows.push(Row {
                            heading: heading.take(),
                            name: "level",
                            index: Some(at + 1),
                            title: None,
                            parts: rung(&format!("{path}/{at}"), step),
                        });
                    }
                }
                Value::Object(group) => {
                    let keys = ["enabled", "color", "opacity", "width", "style"];
                    let keys = keys
                        .into_iter()
                        .filter_map(|key| Some((key, group.get(key)?)));
                    parts.extend(keys.filter_map(|(key, one)| part(&format!("{path}/{key}"), one)));
                }
                value => parts.extend(part(&path, value)),
            }
        }
        if !parts.is_empty() {
            rows.push(Row {
                heading: heading.take(),
                name,
                index: None,
                title: None,
                parts,
            });
        }
    }
    rows
}

/// A level: whether it shows, its ratio and its colour.
fn rung(path: &str, step: &Value) -> Vec<Part> {
    let on = step.get("enabled").cloned().unwrap_or(Value::Bool(true));
    let parts = [
        ("enabled", Some(on)),
        ("value", step.get("value").cloned()),
        ("color", step.get("color").cloned()),
    ];
    let parts = parts.into_iter();
    parts
        .filter_map(|(key, value)| part(&format!("{path}/{key}"), &value?))
        .collect()
}

fn part(path: &str, value: &Value) -> Option<Part> {
    let key = path.rsplit('/').next().unwrap_or(path);
    let held = match value {
        Value::Bool(on) => Held::Switch(*on),
        Value::Number(one) => {
            let percent = is_part(path);
            let scale = if percent { 100.0 } else { 1.0 };
            let (least, most) = limits(key);
            Held::Number {
                value: one.as_f64()? * scale,
                least,
                most,
                percent,
            }
        }
        Value::String(text) => match choices(path, text) {
            Some(all) => Held::Choice {
                now: text.clone(),
                all,
            },
            None if key.to_lowercase().contains("color") => Held::Colour(read_colour(text)?),
            None => Held::Words(text.clone()),
        },
        _ => return None,
    };
    let path = path.to_string();
    Some(Part { path, held })
}

/// Stored from zero to one and typed in percent.
fn is_part(path: &str) -> bool {
    let typed = [
        "toolOptions/backgroundOpacity",
        "toolOptions/bandFillOpacity",
    ];
    path.to_lowercase().ends_with("opacity") && !typed.contains(&path)
}

fn limits(key: &str) -> (f64, f64) {
    match key {
        "width" | "trendWidth" | "centerLineWidth" | "lineWidth" => (0.1, 60.0),
        "borderWidth" => (0.5, 6.0),
        "fontSize" => (6.0, 72.0),
        "padding" => (0.0, 40.0),
        "maxWidth" => (20.0, 2_000.0),
        "wrapWidth" => (40.0, 1_000.0),
        "decimalPlaces" => (0.0, 8.0),
        "rowSize" => (1.0, 1_000.0),
        "valueAreaVolume" | "widthPercent" => (1.0, 100.0),
        "upperDeviation" | "lowerDeviation" => (0.0, 50.0),
        "band1Multiplier" | "band2Multiplier" | "band3Multiplier" => (0.1, 10.0),
        "textOffsetX" | "textOffsetY" => (-500.0, 500.0),
        "extendBars" => (0.0, 5_000.0),
        "value" => (-100.0, 1_000.0),
        "riskPct" => (0.0, 100.0),
        _ if key.to_lowercase().ends_with("opacity") => (0.0, 100.0),
        _ => (f64::MIN, f64::MAX),
    }
}

#[rustfmt::skip]
fn choices(path: &str, now: &str) -> Option<&'static [&'static str]> {
    let on_arrow = ["head", "tail"].contains(&now);
    let key = path.rsplit('/').next().unwrap_or(path);
    Some(match key {
        "fillStyle" if path.starts_with("fib") => &["solid", "gradient", "alternating"],
        "fillStyle" => &["solid", "gradient"],
        "lineStyle" | "style" | "trendStyle" | "centerLineStyle" | "positionPriceLineStyle" => {
            &["solid", "dashed", "dotted", "dash-dot"]
        }
        "textPosition" if on_arrow => &["head", "tail"],
        "textPosition" if path.starts_with("tool") => &["top", "middle", "bottom"],
        "textPosition" => &["above", "middle", "below"],
        "textAlign" | "textHAlign" | "horizontalAnchor" => &["left", "center", "right"],
        "textVAlign" | "verticalAlign" | "labelsVertical" | "textVertical" => {
            &["top", "middle", "bottom"]
        }
        "textPlacement" => &["inside", "above", "below"],
        "labelsHorizontal" | "placement" | "statsPosition" => &["left", "right"],
        "leftEnd" | "rightEnd" => &["normal", "arrow"],
        "size" => &["small", "normal", "large"],
        "source" => &["close", "open", "high", "low", "hl2", "hlc3", "ohlc4"],
        "axisLabels" => &["off", "selected", "always"],
        "statsVisibility" => &["selected", "hover", "always", "off"],
        "statsFormat" => &["full", "compact", "minimal"],
        "extend" => &["both", "up", "down"],
        "variant" => &["andrews", "schiff", "modified", "inside"],
        "backgroundColors" => &["levels", "single"],
        "levelFormat" => &["values", "percents"],
        "rowsLayout" => &["number-of-rows", "ticks-per-row"],
        "volume" => &["up-down", "total", "delta"],
        "colorBy" => &["direction", "outcome"],
        "priceDisplay" => &["auto", "always", "never"],
        "mode" => &[
            "candles", "hl-bars", "oc-bars", "line-open", "line-high", "line-low", "line-close",
        ],
        "scale" => &["linear", "log"],
        "valueFormat" => &["ratio", "percent"],
        "labelLayout" => &["inline", "stacked"],
        "labelHorizontal" => &["outside-left", "left", "center", "right", "outside-right"],
        "labelVertical" => &["above", "middle", "below"],
        _ => return None,
    })
}

/// What a drawing reads where nothing is stored, outside the options of its tool.
fn fallback(drawing: &Drawing, path: &str) -> Option<Value> {
    let key = path.rsplit('/').next().unwrap_or(path);
    let group = path.split('/').next().unwrap_or(path);
    let kind = drawing.kind();
    let ink = drawing.word("color").unwrap_or("#f0b90b");
    let own = drawing.word("type").and_then(build::strength);
    let later = options::defaults(drawing).is_some();
    // Every line starts hairline thin, whatever the tool.
    let wide = 0.5;
    let field = match kind {
        _ if own.is_some() => own.unwrap_or_default(),
        Kind::Channel | Kind::FlatChannel | Kind::DisjointChannel | Kind::Projection => 0.12,
        Kind::DateRange | Kind::PriceRange | Kind::DatePriceRange => 0.16,
        _ => 0.14,
    };
    Some(match (group, key) {
        ("measureSettings", "backgroundOpacity") => 0.12.into(),
        ("measureSettings", "backgroundColor") => ink.into(),
        ("rectangleSettings", "showCenterLine") => false.into(),
        ("rectangleSettings", "fillStyle") => "solid".into(),
        ("rectangleSettings", "fillColor2") => "#ffffff".into(),
        ("rectangleSettings", "centerLineColor") => ink.into(),
        ("rectangleSettings", "centerLineWidth") => json!(0.5),
        ("rectangleSettings", "centerLineStyle") => "dashed".into(),
        ("rectangleSettings", "textPlacement") => "inside".into(),
        ("rectangleSettings", "textVertical") => "middle".into(),
        ("measureSettings" | "rectangleSettings", _) => true.into(),
        ("noteSettings", "textColor") => "#ffffff".into(),
        ("noteSettings", "textAlign") => "center".into(),
        ("noteSettings", "showBorder") => false.into(),
        ("noteSettings", "showLine") => true.into(),
        ("noteSettings", "borderWidth" | "lineWidth") => json!(0.5),
        ("noteSettings", "backgroundOpacity") => json!(1),
        ("noteSettings", "padding") => json!(8),
        ("noteSettings", "decimalPlaces") => json!(3),
        ("noteSettings", _) => ink.into(),
        ("positionSettings", _) => return plan(drawing, key),
        ("fibSettings", _) => return ratios(drawing, key),
        ("color" | "fillColor" | "textColor" | "textBgColor" | "textBorderColor", _) => ink.into(),
        ("width", _) => wide.into(),
        ("lineStyle", _) => "solid".into(),
        ("opacity" | "riskPct", _) => json!(1),
        ("fillOpacity", _) => field.into(),
        ("fontSize", _) if kind == Kind::Text => json!(14),
        ("fontSize", _) => json!(if later { 11 } else { 12 }),
        ("text", _) => "".into(),
        ("textAlign", _) if kind == Kind::Text => "left".into(),
        ("textAlign", _) => "center".into(),
        ("textPosition", _) => "above".into(),
        ("textOffsetX" | "textOffsetY", _) => json!(0),
        ("extendBars", _) => json!(15),
        ("profitColor", _) => "#089981".into(),
        ("lossColor", _) => "#f23645".into(),
        ("positionPriceLineColor", _) => "#d1d4dc".into(),
        ("positionPriceLineStyle", _) => "dashed".into(),
        _ => key.starts_with("show").into(),
    })
}

fn plan(drawing: &Drawing, key: &str) -> Option<Value> {
    let shown = |flag: &str| match drawing.flag(flag, true) {
        true => "selected",
        false => "off",
    };
    Some(match key {
        "profitOpacity" | "lossOpacity" => {
            let strength = drawing.within("positionFillOpacity", 0.16, 0.0, 1.0);
            strength.into()
        }
        "borderOpacity" => 0.35.into(),
        "fontSize" => json!(11),
        "fillStyle" => "solid".into(),
        "statsVisibility" => shown("showPositionStats").into(),
        "axisLabels" => shown("showPositionPrices").into(),
        "statsFormat" => "full".into(),
        "targetLabel" => "Target".into(),
        "stopLabel" => "Stop".into(),
        "entryLabel" if drawing.word("side") == Some("short") => "Short".into(),
        "entryLabel" => "Long".into(),
        "showTicks" | "showProgressFill" => false.into(),
        _ => true.into(),
    })
}

fn ratios(drawing: &Drawing, key: &str) -> Option<Value> {
    Some(match key {
        "trendColor" => drawing.word("color").unwrap_or("#f0b90b").into(),
        "trendWidth" => json!(0.5),
        "trendStyle" => "dashed".into(),
        "fillOpacity" => 0.08.into(),
        "fillStyle" => "solid".into(),
        "scale" => "linear".into(),
        "valueFormat" => "ratio".into(),
        "labelLayout" => "inline".into(),
        "labelHorizontal" => "outside-left".into(),
        "labelVertical" => "middle".into(),
        "axisLabels" => "off".into(),
        "labelBackgroundColor" => "#131722".into(),
        "fontSize" => json!(10),
        "extendBars" => json!(15),
        "avoidLabelOverlap" => true.into(),
        _ => key.starts_with("show").into(),
    })
}

/// The options of the first tools.
fn builtin(drawing: &Drawing, key: &str) -> Option<Value> {
    let kind = drawing.kind();
    let ink = drawing.word("color").unwrap_or("#2962ff");
    let line = |colour: &str, style: &str| json!({ "enabled": false, "color": colour, "width": 0.5, "style": style });
    let paint = |colour: &str, opacity: f64| json!({ "color": colour, "opacity": opacity });
    let newer = matches!(kind, Kind::InfoLine | Kind::TrendAngle);
    let range = matches!(
        kind,
        Kind::DateRange | Kind::PriceRange | Kind::DatePriceRange
    );
    Some(match key {
        "showPriceRange" | "showPercentChange" => (kind != Kind::TrendAngle).into(),
        "showBars" => (kind != Kind::TrendAngle).into(),
        "showDateRange" => (kind == Kind::InfoLine).into(),
        "alwaysShowStats" => newer.into(),
        "showPriceLabel" => (kind == Kind::Horizontal).into(),
        "closePath" | "fill" => (drawing.word("pathKind") == Some("polyline")).into(),
        "showBackground" => (kind != Kind::Forecast).into(),
        "border" if range => line("#2962ff", "solid"),
        "middleLine" => line(ink, "dashed"),
        "labelBackground" => line(ink, "solid"),
        "statsPosition" => "right".into(),
        "statsBackground" => paint("#141823", 0.92),
        "statsTextColor" => paint("#e0e3ea", 1.0),
        "textColor" => paint(ink, 1.0),
        "labelTextColor" => paint("#ffffff", 1.0),
        "targetColor" => paint("#787b86", 1.0),
        "successColor" => paint("#089981", 1.0),
        "failureColor" => paint("#f23645", 1.0),
        "background" => paint("#2962ff", 0.1),
        "upColor" => paint("#089981", 0.2),
        "downColor" => paint("#f23645", 0.2),
        "text" => "".into(),
        "fontSize" => json!(12),
        "textAlign" | "horizontalAnchor" => "center".into(),
        "textPosition" => "top".into(),
        "verticalAlign" => "middle".into(),
        "leftEnd" | "rightEnd" => "normal".into(),
        "extend" => "both".into(),
        "colorBy" => "direction".into(),
        "priceDisplay" => "auto".into(),
        "maxWidth" => json!(200),
        "border" | "showAngle" | "showTimeSpan" | "showPriceChange" | "showPercent"
        | "showLabel" | "showLabels" | "showBorder" => true.into(),
        _ => false.into(),
    })
}

/// The pages that have something for this drawing.
pub fn pages(drawing: &Drawing) -> Vec<Page> {
    let mut all = vec![Page::Style];
    if !levels(drawing).is_empty() {
        all.push(Page::Levels);
    }
    if !words(drawing).is_empty() {
        all.push(Page::Text);
    }
    all.extend([Page::Coordinates, Page::Visibility]);
    let kind = drawing.word("type").unwrap_or_default();
    if !super::presets::presets(kind).is_empty() {
        all.push(Page::Templates);
    }
    all
}

pub fn rows(drawing: &Drawing, page: Page) -> Vec<Row> {
    match page {
        Page::Style => rows_of(drawing, &style(drawing)),
        Page::Levels => rows_of(drawing, &[levels(drawing)]),
        Page::Text => rows_of(drawing, &words(drawing)),
        Page::Coordinates => coordinates(drawing),
        Page::Templates => Vec::new(),
        Page::Visibility => {
            let shown = !drawing.flag("hidden", false);
            let row = |name: &'static str, on| Row {
                heading: None,
                name,
                index: None,
                title: None,
                parts: vec![Part {
                    path: name.to_string(),
                    held: Held::Switch(on),
                }],
            };
            vec![
                row(SHOWN, shown),
                row(EVERYWHERE, drawing.timeframes().is_none()),
            ]
        }
    }
}

fn coordinates(drawing: &Drawing) -> Vec<Row> {
    let row = |name, index, path: String, value: f64| {
        let percent = false;
        let (least, most) = limits(&path);
        let held = Held::Number {
            value,
            least,
            most,
            percent,
        };
        Row {
            heading: None,
            name,
            index,
            title: None,
            parts: vec![Part { path, held }],
        }
    };
    if drawing.kind() == Kind::Path {
        let points = path_of(drawing).into_iter().enumerate();
        let price = |at: usize| format!("pathPoints/{at}/price");
        return points
            .map(|(at, one)| row("price", Some(at + 1), price(at), one.price))
            .collect();
    }
    let names = match drawing.kind() {
        Kind::Position => [
            ("entry", None, "price"),
            ("stop", None, "stopPrice"),
            ("target", None, "targetPrice"),
            ("risk", None, "riskPct"),
        ],
        _ => [
            ("price", Some(1), "price"),
            ("price", Some(2), "price2"),
            ("price", Some(3), "price3"),
            ("price", Some(4), "price4"),
        ],
    };
    let known = names.into_iter().filter_map(|(name, index, path)| {
        let value = drawing.number(path)?;
        Some(row(name, index, path.to_string(), value))
    });
    known.collect()
}

/// The value as it is stored for what was typed or chosen.
pub fn stored(path: &str, held: &Held) -> Value {
    match held {
        Held::Switch(on) => (*on).into(),
        Held::Colour([red, green, blue, _]) => {
            let byte = |one: &f32| (one * 255.0).round() as u32;
            write_colour(byte(red) << 16 | byte(green) << 8 | byte(blue)).into()
        }
        Held::Number { value, .. } if is_part(path) => number(value / 100.0),
        Held::Number { value, .. } => number(*value),
        Held::Choice { now, .. } => now.clone().into(),
        Held::Words(text) => text.clone().into(),
        Held::Options { now, numbers, .. } => match (numbers, now.parse::<f64>()) {
            (true, Ok(value)) => number(value),
            _ => now.clone().into(),
        },
        Held::Time(at) => Value::from(*at),
    }
}

/// Prices follow the rules of dragging; whether this was one.
fn put_price(drawing: &mut Drawing, path: &str, price: f64) -> bool {
    if let Some(at) = path.strip_prefix("pathPoints/") {
        let at = at.split('/').next().and_then(|at| at.parse::<usize>().ok());
        let mut points = path_of(drawing);
        if let Some(one) = at.and_then(|at| points.get_mut(at)) {
            (one.price, one.origin) = (price, None);
            set_path(drawing, &points);
        }
        return true;
    }
    match path {
        "price" if drawing.kind() == Kind::Position => position::move_entry(drawing, price),
        "stopPrice" => position::move_stop(drawing, price),
        "targetPrice" => position::move_target(drawing, price),
        "price" | "price2" | "price3" => {
            drawing.set_number(path, price);
            drawing.remove("candleAnchors");
        }
        _ => return false,
    }
    true
}

/// Puts a value at its path; what it stands in is stored with it.
pub fn put(drawing: &mut Drawing, path: &str, value: Value) {
    if value
        .as_f64()
        .is_some_and(|one| put_price(drawing, path, one))
    {
        return;
    }
    if path == SHOWN {
        return drawing.set("hidden", value == Value::Bool(false));
    }
    if path == EVERYWHERE {
        return drawing.set("visibleTimeframes", Value::Null);
    }
    if let Some(inner) = path.strip_prefix("toolOptions/") {
        let key = inner.split('/').next().unwrap_or(inner);
        // The line that has the colour of the drawing gives it on.
        if options::bound(drawing) == Some(key) && inner.ends_with("/color") {
            return drawing.set("color", value);
        }
        let all = options::read(drawing);
        if options::is_before(drawing) {
            drawing.set("toolOptions", all);
        } else if let Some(now) = value_of(drawing, &all, &format!("@{key}")) {
            drawing.set_in("toolOptions", key, now);
        }
    }
    let level = path.strip_prefix("fibSettings/levels/");
    if level.is_some() {
        let all = fibonacci::stored(drawing);
        drawing.set_in("fibSettings", "levels", all);
    }
    if path == "color" && drawing.kind().is_fib() {
        drawing.set_in("fibSettings", "trendColor", value.clone());
    }
    set_at(drawing, path, value);
    // A level whose colour was chosen has its own from now on.
    if let Some((at, "color")) = level.and_then(|one| one.split_once('/')) {
        let mode = format!("fibSettings/levels/{at}/colorMode");
        set_at(drawing, &mode, "custom".into());
    }
}

fn set_at(drawing: &mut Drawing, path: &str, value: Value) {
    let mut whole = drawing.value();
    let mut place = &mut whole;
    for step in path.split('/') {
        let at = step.parse::<usize>().ok().filter(|_| place.is_array());
        if at.is_none() && !place.is_object() {
            *place = json!({});
        }
        let found = match at {
            Some(at) => place.get_mut(at),
            None => Some(&mut place[step]),
        };
        let Some(found) = found else {
            return;
        };
        place = found;
    }
    *place = value;
    if let Some(next) = Drawing::read(&whole) {
        *drawing = next;
    }
}

/// Its options as a new drawing has them; its points, colour and words stay.
pub fn reset(drawing: &mut Drawing) {
    for group in ["toolOptions", "fibSettings", "rectangleSettings"] {
        drawing.remove(group);
    }
    drawing.remove("positionSettings");
    if let Some(all) = options::fresh(drawing) {
        drawing.set("toolOptions", all);
    }
}

/// The lists of levels a person may make longer or shorter: their stored paths.
const LISTS: [&str; 5] = [
    "fibSettings/levels",
    "toolOptions/levels",
    "toolOptions/priceLevels",
    "toolOptions/timeLevels",
    "toolOptions/angles",
];
/// Ratios a new level takes in turn, the first one a drawing does not have yet.
const NEXT_RATIOS: [f64; 22] = [
    0.0, 0.236, 0.382, 0.5, 0.618, 0.705, 0.786, 0.886, 1.0, 1.272, 1.414, 1.618, 2.0, 2.272,
    2.414, 2.618, 3.0, 3.618, 4.236, 4.618, -0.272, -0.618,
];
const LEVEL_COLOURS: [&str; 10] = [
    "#787b86", "#f23645", "#ff9800", "#4caf50", "#089981", "#00bcd4", "#2962ff", "#9c27b0",
    "#e91e63", "#f0b90b",
];
const MOST_LEVELS: usize = 40;

/// The list a level row belongs to and its place in it, from the path of one of its values.
pub fn level_of(path: &str) -> Option<(&'static str, usize)> {
    LISTS.into_iter().find_map(|list| {
        let rest = path.strip_prefix(list)?.strip_prefix('/')?;
        let at = rest.split('/').next()?.parse().ok()?;
        Some((list, at))
    })
}

/// The lists of this drawing that can take another level.
pub fn level_lists(drawing: &Drawing) -> Vec<&'static str> {
    let wanted = levels(drawing);
    let mut all = Vec::new();
    for one in wanted
        .split_whitespace()
        .filter(|one| !one.starts_with('#'))
    {
        let path = one.replace('@', "toolOptions/");
        if let Some(list) = LISTS.into_iter().find(|list| *list == path) {
            all.push(list);
        }
    }
    all
}

fn level_values(drawing: &Drawing, list: &str) -> Vec<Value> {
    let options = options::read(drawing);
    let path = list.replace("toolOptions/", "@");
    let all = value_of(drawing, &options, &path);
    all.and_then(|one| one.as_array().cloned())
        .unwrap_or_default()
}

fn store_levels(drawing: &mut Drawing, list: &str, all: Vec<Value>) {
    match list.strip_prefix("toolOptions/") {
        Some(key) => {
            let options = options::read(drawing);
            if options::is_before(drawing) {
                drawing.set("toolOptions", options);
            }
            drawing.set_in("toolOptions", key, Value::Array(all));
        }
        None => drawing.set_in("fibSettings", "levels", Value::Array(all)),
    }
}

/// One more level at the end of a list: the next usual ratio this drawing lacks.
pub fn add_level(drawing: &mut Drawing, list: &str) {
    let mut all = level_values(drawing, list);
    if all.len() >= MOST_LEVELS {
        return;
    }
    let value_of = |one: &Value| one.get("value").and_then(Value::as_f64).or(one.as_f64());
    let taken: Vec<f64> = all.iter().filter_map(value_of).collect();
    let fresh = |ratio: &&f64| !taken.iter().any(|one| (one - **ratio).abs() < 1e-9);
    let last = taken.iter().copied().fold(f64::MIN, f64::max);
    let value = NEXT_RATIOS.iter().find(fresh).copied();
    let value = value.unwrap_or(if last.is_finite() { last + 1.0 } else { 1.0 });
    let colour = LEVEL_COLOURS[all.len() % LEVEL_COLOURS.len()];
    let mut level = all.last().cloned().unwrap_or_else(|| json!({}));
    if !level.is_object() {
        level = json!({});
    }
    level["value"] = json!(value);
    level["color"] = colour.into();
    level["enabled"] = true.into();
    if let Some(one) = level.as_object_mut() {
        one.remove("colorMode");
        one.remove("label");
    }
    all.push(level);
    store_levels(drawing, list, all);
}

/// Takes the level at this place out of its list; the last one stays.
pub fn drop_level(drawing: &mut Drawing, list: &str, at: usize) {
    let mut all = level_values(drawing, list);
    if all.len() <= 1 || at >= all.len() {
        return;
    }
    all.remove(at);
    store_levels(drawing, list, all);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawings::{Tool, GROUPS};

    fn drawing(value: Value) -> Drawing {
        Drawing::read(&value).unwrap()
    }

    fn find(rows: &[Row], path: &str) -> Held {
        let mut parts = rows.iter().flat_map(|one| &one.parts);
        let found = parts.find(|one| one.path == path);
        found.unwrap_or_else(|| panic!("{path}")).held.clone()
    }

    #[test]
    fn every_tool_has_settings() {
        for tool in GROUPS.iter().flat_map(|one| one.tools) {
            let mut value = json!({ "id": "a", "type": tool.id, "price": 1, "color": "#112233" });
            if tool.is_path() {
                value["type"] = "path".into();
                value["pathPattern"] = tool.id.into();
                value["pathPoints"] = json!([{ "time": 1, "price": 1 }]);
            }
            if ["ray", "extended", "measure"].contains(&tool.id) {
                value["type"] = "trendline".into();
                value["measure"] = (tool.id == "measure").into();
            }
            if tool.id.ends_with("position") {
                value["type"] = "position".into();
            }
            let one = drawing(value);
            // The page of looks shows a list of its own rather than rows.
            for page in pages(&one)
                .into_iter()
                .filter(|page| *page != Page::Templates)
            {
                let rows = rows(&one, page);
                assert!(!rows.is_empty(), "{} {page:?}", tool.id);
                for part in rows.iter().flat_map(|one| &one.parts) {
                    // What is shown is what is stored when it is given back unchanged.
                    let mut next = one.clone();
                    put(&mut next, &part.path, stored(&part.path, &part.held));
                    let again = rows_again(&next, page, &part.path);
                    assert_eq!(
                        again.as_ref(),
                        Some(&part.held),
                        "{} {}",
                        tool.id,
                        part.path
                    );
                }
            }
        }
        assert!(Tool::of("pitchfork").is_some());
    }

    fn rows_again(one: &Drawing, page: Page, path: &str) -> Option<Held> {
        let rows = rows(one, page);
        let mut parts = rows.into_iter().flat_map(|one| one.parts);
        parts.find(|one| one.path == path).map(|one| one.held)
    }

    #[test]
    fn one_level_is_changed_among_the_others() {
        let mut one = drawing(json!({ "id": "a", "type": "fibonacci", "price": 1, "price2": 2 }));
        put(&mut one, "fibSettings/levels/1/enabled", false.into());
        put(&mut one, "fibSettings/levels/2/color", "#010203".into());
        let rows = rows(&one, Page::Levels);
        assert_eq!(rows.len(), 7);
        assert_eq!(
            find(&rows, "fibSettings/levels/1/enabled"),
            Held::Switch(false)
        );
        assert_eq!(one.word("fibSettings/levels/2/colorMode"), None);
        assert_eq!(
            one.value()["fibSettings"]["levels"][2]["colorMode"],
            "custom"
        );
    }

    #[test]
    fn the_line_of_a_tool_gives_its_colour_to_the_drawing() {
        let mut one = drawing(json!({ "id": "a", "type": "pitchfork", "color": "#112233" }));
        put(&mut one, "toolOptions/median/color", "#445566".into());
        assert_eq!(one.word("color"), Some("#445566"));
        put(&mut one, "toolOptions/median/width", 4.into());
        assert_eq!(one.number("toolOptions/median/width"), Some(4.0));
        assert!(one.get("toolOptions/levels").is_none());
    }

    #[test]
    fn an_older_drawing_keeps_its_look_when_one_option_changes() {
        let mut one = drawing(json!({ "id": "a", "type": "fib-circles", "color": "#112233" }));
        put(&mut one, "toolOptions/showLabels", false.into());
        assert!(!one.flag("toolOptions/background", true));
    }

    #[test]
    fn a_part_is_typed_in_percent() {
        let one = drawing(json!({ "id": "a", "type": "circle", "fillOpacity": 0.14 }));
        let rows = rows(&one, Page::Style);
        let Held::Number { value, percent, .. } = find(&rows, "fillOpacity") else {
            panic!();
        };
        assert!(percent && (value - 14.0).abs() < 1e-9);
    }
    #[test]
    fn levels_can_be_added_and_dropped() {
        let mut one = drawing(json!({ "id": "f", "type": "fibonacci", "price": 1 }));
        let before = level_values(&one, "fibSettings/levels").len();
        add_level(&mut one, "fibSettings/levels");
        let after = level_values(&one, "fibSettings/levels");
        assert_eq!(after.len(), before + 1);
        assert_eq!(
            after.last().and_then(|one| one["value"].as_f64()),
            Some(0.705)
        );
        assert_eq!(
            level_of("fibSettings/levels/3/color"),
            Some(("fibSettings/levels", 3))
        );
        drop_level(&mut one, "fibSettings/levels", 0);
        assert_eq!(level_values(&one, "fibSettings/levels").len(), before);
        assert_eq!(level_lists(&one), vec!["fibSettings/levels"]);
    }
}
