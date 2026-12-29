//! The eighteen ICT modules of the old app: one engine, each module showing its own part. Their
//! settings live under `inputs.settings` (`inputs`, `appearance`, `visible`, `timeframes`), as
//! the old app saves them, so a module saved by either app opens in the other.
pub mod engine;
pub mod params;
pub mod table;

use super::{Dash, Field, Line, Scene, Spot, Table, Words};
use crate::{Definition, Indicator, Kind, Place};
use engine::{bias, Engine, IctBox, IctLine, Market};
use params::Params;
use serde_json::{json, Map, Value};
use zt_core::{
    drawings::{read_colour, Colour},
    market::Candle,
};

/// One ICT module the user can add: an id and the engine parts it turns on.
pub struct Module {
    /// Id of its definition, such as `ict.swing`.
    pub id: &'static str,
    /// The switches of the engine this module turns on.
    gates: &'static [&'static str],
    /// Shows only the volume rows and their POC.
    profile_only: bool,
}

const fn module(id: &'static str, gates: &'static [&'static str]) -> Module {
    Module {
        id,
        gates,
        profile_only: false,
    }
}

/// Every ICT module, in menu order.
pub const MODULES: [Module; 18] = [
    module("ict.swing", &["showSwingLines"]),
    module("ict.equal", &["showEqhl"]),
    module("ict.previous-day", &["showPDH_L"]),
    module("ict.previous-week", &["showPWH_L"]),
    module("ict.previous-month", &["showPMH_L"]),
    module("ict.session-liquidity", &["showSessLiqLines"]),
    module("ict.session-background", &[]),
    module("ict.midnight", &["showMidnightOpen"]),
    module("ict.nwog", &["showNWOG"]),
    module("ict.fvg", &["showFvg"]),
    module("ict.ifvg", &["showIfvg"]),
    Module {
        id: "ict.fvg-profile",
        gates: &["showFvg", "showIfvg", "enableFvgVp"],
        profile_only: true,
    },
    module("ict.smt", &["showSmt"]),
    module("ict.ema-1", &["showEMA1"]),
    module("ict.ema-2", &["showEMA2"]),
    module("ict.ema-3", &["showEMA3"]),
    module("ict.ema-4", &["showEMA4"]),
    module("ict.mtf-bias", &["show_mtf_table"]),
];

/// The switches of the engine that modules turn on or off.
pub const GATES: [&str; 20] = [
    "showSwingLines",
    "showEqhl",
    "showPDH_L",
    "showPWH_L",
    "showPMH_L",
    "showSessLiqLines",
    "showAsiaBg",
    "showLonBg",
    "showNyBg",
    "showMidnightOpen",
    "showNWOG",
    "showFvg",
    "showIfvg",
    "enableFvgVp",
    "showSmt",
    "showEMA1",
    "showEMA2",
    "showEMA3",
    "showEMA4",
    "show_mtf_table",
];

/// The ICT module with this definition id.
pub fn module_of(id: &str) -> Option<&'static Module> {
    MODULES.iter().find(|one| one.id == id)
}

impl Module {
    /// Whether the module's own settings choose this switch instead of the module itself.
    pub fn chooses(&self, gate: &str) -> bool {
        let backgrounds = ["showAsiaBg", "showLonBg", "showNyBg"];
        (self.id == "ict.session-background" && backgrounds.contains(&gate))
            || (self.profile_only && ["showFvg", "showIfvg"].contains(&gate))
    }
}

const fn definition(
    id: &'static str,
    name: &'static str,
    inputs: &'static [super::super::Input],
) -> Definition {
    Definition {
        id,
        name,
        version: 1,
        place: Place::Chart,
        kind: Kind::Ict,
        inputs,
        lines: &[],
        alone: true,
    }
}

/// The definitions of the ICT modules, in the same order as `MODULES`.
pub const DEFINITIONS: [Definition; 18] = [
    definition("ict.swing", "ICT Swing Liquidity", table::SWING),
    definition("ict.equal", "ICT Equal Highs / Lows", table::EQUAL),
    definition("ict.previous-day", "ICT Previous Day Levels", table::HTF),
    definition("ict.previous-week", "ICT Previous Week Levels", table::HTF),
    definition(
        "ict.previous-month",
        "ICT Previous Month Levels",
        table::HTF,
    ),
    definition(
        "ict.session-liquidity",
        "ICT Session Liquidity",
        table::SESSIONS,
    ),
    definition(
        "ict.session-background",
        "ICT Session Backgrounds",
        table::BACKGROUND,
    ),
    definition("ict.midnight", "ICT Midnight Open", table::MIDNIGHT),
    definition("ict.nwog", "ICT New Week Opening Gap", table::NWOG),
    definition("ict.fvg", "ICT Fair Value Gaps", table::GAPS),
    definition("ict.ifvg", "ICT Inversion Gaps", table::GAPS),
    definition(
        "ict.fvg-profile",
        "ICT Gap Volume Profile / POC",
        table::PROFILE,
    ),
    definition("ict.smt", "ICT SMT Divergence", table::SMT),
    definition("ict.ema-1", "ICT EMA 1", table::EMA_1),
    definition("ict.ema-2", "ICT EMA 2", table::EMA_2),
    definition("ict.ema-3", "ICT EMA 3", table::EMA_3),
    definition("ict.ema-4", "ICT EMA 4", table::EMA_4),
    definition("ict.mtf-bias", "ICT Multi-Timeframe Bias", table::BIAS),
];

/// The section of the old settings an input belongs to.
pub fn section(key: &str) -> Option<&'static str> {
    table::ALL.iter().find(|one| one.0 == key).map(|one| one.2)
}

const LEVEL: &str = "#3179f5";
const LEVELS: [&str; 13] = [
    "pdh", "pdl", "pwh", "pwl", "pmh", "pml", "asiaHigh", "asiaLow", "lonHigh", "lonLow", "nyHigh",
    "nyLow", "midnight",
];

/// The lines each module draws, for the looks a new module starts with.
fn lines_of(id: &str) -> &'static [&'static str] {
    match id {
        "ict.previous-day" => &["pdh", "pdl"],
        "ict.previous-week" => &["pwh", "pwl"],
        "ict.previous-month" => &["pmh", "pml"],
        "ict.session-liquidity" => &[
            "asiaHigh", "asiaLow", "lonHigh", "lonLow", "nyHigh", "nyLow",
        ],
        "ict.midnight" => &["midnight"],
        "ict.fvg" | "ict.ifvg" | "ict.fvg-profile" => {
            &["fvgBull", "fvgBear", "ifvgBull", "ifvgBear"]
        }
        _ => &[],
    }
}

/// The settings a module has when it is added, as the old app seeds them.
pub fn fresh(id: &str) -> Value {
    let mut inputs = Map::new();
    inputs.insert("midnightHistoryDays".into(), 2.into());
    for key in ["asiaBgColor", "lonBgColor", "nyBgColor"] {
        inputs.insert(key.into(), "#2962ff26".into());
    }
    if let Some(module) = module_of(id) {
        for gate in GATES.iter().filter(|gate| !module.chooses(gate)) {
            inputs.insert((*gate).into(), module.gates.contains(gate).into());
        }
    }
    let mut lines = Map::new();
    for key in lines_of(id) {
        let style = if LEVELS.contains(key) {
            let low = key.ends_with('l') || key.ends_with("Low");
            let mut style = json!({
                "lineColor": LEVEL, "textColor": LEVEL, "fontSize": 6, "offsetX": 11
            });
            if low && *key != "midnight" {
                style["offsetY"] = 2.into();
            }
            style
        } else {
            json!({ "fontSize": 6 })
        };
        lines.insert((*key).into(), style);
    }
    json!({
        "inputs": inputs,
        "appearance": { "lines": lines },
        "visible": true,
        "timeframes": [],
    })
}

/// How one line or box looks, after the general, group and own choices.
#[derive(Clone, Debug)]
struct Look {
    line_scale: f64,
    text_scale: f64,
    font_size: f64,
    text_anchor: String,
    text_align: String,
    text_position: String,
    offset_x: f64,
    offset_y: f64,
    show_text: bool,
    line_width: f64,
    line_pattern: String,
    line_color: String,
    text_color: String,
    label_text: Option<String>,
    offset_px: Option<f64>,
}

fn group_of(id: &str) -> &'static str {
    let starts = |all: &[&str]| all.iter().any(|one| id.starts_with(one));
    if starts(&["bsl", "ssl"]) {
        "Swing"
    } else if starts(&["eq"]) {
        "Equal highs/lows"
    } else if starts(&["pdh", "pdl", "pwh", "pwl", "pmh", "pml"]) {
        "HTF levels"
    } else if ["asia", "lon", "ny"].iter().any(|one| {
        let rest = id.strip_prefix(one).unwrap_or("-");
        rest.starts_with(':') || rest.starts_with("High") || rest.starts_with("Low")
    }) {
        "Sessions"
    } else if starts(&["mo:", "midnight"]) {
        "Midnight open"
    } else if starts(&["nwog"]) {
        "NWOG"
    } else if starts(&["zone:", "fvg", "ifvg"]) {
        "FVG / IFVG"
    } else if starts(&["smt"]) {
        "SMT"
    } else {
        "EMAs"
    }
}

fn line_key(id: &str) -> String {
    for session in ["asia", "lon", "ny"] {
        match id
            .strip_prefix(session)
            .and_then(|rest| rest.strip_prefix(':'))
        {
            Some("true") => return format!("{session}High"),
            Some("false") => return format!("{session}Low"),
            _ => {}
        }
    }
    if id.starts_with("nwog:") {
        return if id.ends_with(":true") {
            "nwogHigh"
        } else {
            "nwogLow"
        }
        .into();
    }
    if id.starts_with("mo:") {
        return "midnight".into();
    }
    if id.starts_with("smt:") {
        return if id.starts_with("smt:h:") {
            "smtHigh"
        } else {
            "smtLow"
        }
        .into();
    }
    id.split(':').next().unwrap_or_default().into()
}

struct Looks(Value);

impl Looks {
    fn of(appearance: Option<&Value>) -> Self {
        Self(appearance.cloned().unwrap_or(Value::Null))
    }

    fn merge_liquidity(&self) -> bool {
        self.0.get("mergeLiquidity") != Some(&Value::Bool(false))
    }

    fn look(&self, id: &str) -> Look {
        let mut all = Map::new();
        let parts = [
            self.0.get("base"),
            self.0.get("groups").and_then(|one| one.get(group_of(id))),
            self.0.get("lines").and_then(|one| one.get(line_key(id))),
        ];
        for part in parts.into_iter().flatten().filter_map(Value::as_object) {
            let mut part = part.clone();
            if !part.contains_key("offsetPx") {
                if let Some(ticks) = part.remove("offsetTicks") {
                    part.insert("offsetPx".into(), ticks);
                }
            }
            all.extend(part);
        }
        let number = |key: &str, usual: f64, least: f64, most: f64| {
            let value = all
                .get(key)
                .and_then(Value::as_f64)
                .filter(|one| one.is_finite());
            value.map_or(usual, |one| one.clamp(least, most))
        };
        let word = |key: &str, allowed: &[&str]| {
            let value = all.get(key).and_then(Value::as_str);
            value
                .filter(|one| allowed.contains(one))
                .unwrap_or(allowed[0])
                .to_string()
        };
        let colour = |key: &str| {
            let value = all.get(key).and_then(Value::as_str).unwrap_or_default();
            let fine = value.is_empty() || read_colour(value).is_some();
            if fine { value } else { "" }.to_string()
        };
        Look {
            line_scale: number("lineScale", 0.65, 0.01, 4.0),
            text_scale: number("textScale", 0.8, 0.1, 3.0),
            font_size: number("fontSize", 0.0, 0.0, 64.0),
            text_anchor: word("textAnchor", &["auto", "start", "middle", "end"]),
            text_align: word("textAlign", &["auto", "left", "center", "right"]),
            text_position: word("textPosition", &["auto", "above", "on", "below"]),
            offset_x: number("offsetX", 0.0, -500.0, 500.0),
            offset_y: number("offsetY", 0.0, -500.0, 500.0),
            show_text: all.get("showText").and_then(Value::as_bool).unwrap_or(true),
            line_width: number("lineWidth", 0.0, 0.0, 10.0),
            line_pattern: word(
                "linePattern",
                &["auto", "solid", "dashed", "dotted", "dash-dot"],
            ),
            line_color: colour("lineColor"),
            text_color: colour("textColor"),
            label_text: all.get("labelText").and_then(Value::as_str).map(Into::into),
            offset_px: all.get("offsetPx").and_then(Value::as_f64),
        }
    }
}

fn text_pixels(option: &str) -> f64 {
    match option {
        "micro" => 6.0,
        "tiny" => 10.0,
        "small" => 12.0,
        "normal" => 14.0,
        "large" => 18.0,
        "huge" => 24.0,
        other => {
            let number: String = other
                .chars()
                .take_while(|one| one.is_ascii_digit() || *one == '.')
                .collect();
            number
                .parse()
                .ok()
                .filter(|one: &f64| *one > 0.0)
                .unwrap_or(10.0)
        }
    }
}

fn font_size(option: &str, look: &Look) -> f64 {
    if look.font_size > 0.0 {
        return look.font_size.max(1.0);
    }
    let named = !option.starts_with(|one: char| one.is_ascii_digit());
    let scale = if named { look.text_scale } else { 1.0 };
    (text_pixels(option) * scale).max(1.0)
}

fn dash(style: &str) -> Dash {
    match style {
        "┈" | "dotted" => Dash::Dotted,
        "╌" | "dashed" | "dash-dot" => Dash::Dashed,
        _ => Dash::Solid,
    }
}

fn ink(text: &str) -> Colour {
    read_colour(text).unwrap_or([0.5, 0.5, 0.5, 1.0])
}

struct Styled {
    line: IctLine,
    look: Look,
}

/// Same-price liquidity levels whose times overlap are one line with all their names.
fn prepare(source: Vec<IctLine>, looks: &Looks, tick: f64) -> Vec<Styled> {
    let styled: Vec<Styled> = source
        .into_iter()
        .map(|mut line| {
            let look = looks.look(line.style_key.as_deref().unwrap_or(&line.id));
            line.width = if look.line_width > 0.0 {
                look.line_width
            } else {
                line.width * look.line_scale
            };
            if !look.line_color.is_empty() {
                line.color = look.line_color.clone();
            }
            if look.line_pattern != "auto" {
                line.style = look.line_pattern.clone();
            }
            if !line.id.ends_with(":poc") {
                if let Some(text) = &look.label_text {
                    line.text = text.clone();
                }
            }
            if !look.text_color.is_empty() {
                line.text_color = look.text_color.clone();
            }
            if let Some(offset) = look.offset_px {
                line.offset = offset;
            }
            Styled { line, look }
        })
        .collect();
    if !looks.merge_liquidity() {
        return styled;
    }
    let liquid = |id: &str| {
        let plain = ["bsl", "ssl", "pdh", "pdl", "pwh", "pwl", "pmh", "pml"].contains(&id);
        let session = ["asia:", "lon:", "ny:"].iter().any(|one| {
            id.strip_prefix(one)
                .is_some_and(|rest| rest == "true" || rest == "false")
        });
        let prefix = ["eqh:", "eql:", "mo:", "nwog:"]
            .iter()
            .any(|one| id.starts_with(one));
        plain || session || prefix
    };
    let mut result = Vec::new();
    let mut prices: Vec<(i64, Vec<usize>)> = Vec::new();
    for (at, one) in styled.iter().enumerate() {
        if one.line.y1 != one.line.y2 || !liquid(&one.line.id) {
            continue;
        }
        let price = (one.line.y1 / tick.max(1e-10) * 10_000.0).round() as i64;
        match prices.iter_mut().find(|bucket| bucket.0 == price) {
            Some(bucket) => bucket.1.push(at),
            None => prices.push((price, vec![at])),
        }
    }
    let merged: Vec<usize> = prices.iter().flat_map(|one| one.1.clone()).collect();
    for (at, one) in styled.iter().enumerate() {
        if !merged.contains(&at) {
            result.push(Styled {
                line: one.line.clone(),
                look: one.look.clone(),
            });
        }
    }
    for (_, bucket) in prices {
        let mut sorted = bucket.clone();
        sorted.sort_by(|a, b| {
            let (a, b) = (&styled[*a].line, &styled[*b].line);
            a.x1.total_cmp(&b.x1).then(a.x2.total_cmp(&b.x2))
        });
        let mut component: Vec<usize> = Vec::new();
        let mut end = f64::NEG_INFINITY;
        let mut flush = |component: &mut Vec<usize>, end: f64| {
            if component.len() == 1 {
                let one = &styled[component[0]];
                result.push(Styled {
                    line: one.line.clone(),
                    look: one.look.clone(),
                });
            } else if !component.is_empty() {
                let mut ids: Vec<&str> = component
                    .iter()
                    .map(|one| styled[*one].line.id.as_str())
                    .collect();
                ids.sort();
                let mut hash: u32 = 2_166_136_261;
                for byte in ids.join("|").bytes() {
                    hash = (hash ^ u32::from(byte)).wrapping_mul(16_777_619);
                }
                let mut by_id = component.clone();
                by_id.sort_by(|a, b| styled[*a].line.id.cmp(&styled[*b].line.id));
                let winner = &styled[by_id[hash as usize % component.len()]];
                let mut ordered = component.clone();
                ordered.sort();
                let mut labels: Vec<String> = Vec::new();
                for one in ordered {
                    let one = &styled[one];
                    let text = one.line.text.trim();
                    if one.look.show_text && !text.is_empty() && !labels.iter().any(|l| l == text) {
                        labels.push(text.into());
                    }
                }
                let mut line = winner.line.clone();
                line.x1 = component
                    .iter()
                    .map(|one| styled[*one].line.x1)
                    .fold(f64::INFINITY, f64::min);
                line.x2 = end;
                (line.text_x, line.text_y) = (None, None);
                line.text = labels.join("/");
                let mut look = winner.look.clone();
                look.show_text = !labels.is_empty();
                result.push(Styled { line, look });
            }
            component.clear();
        };
        for at in sorted {
            if !component.is_empty() && styled[at].line.x1 > end {
                flush(&mut component, end);
                end = f64::NEG_INFINITY;
            }
            component.push(at);
            end = end.max(styled[at].line.x2);
        }
        flush(&mut component, end);
    }
    result
}

fn words_of(line: &IctLine, look: &Look) -> Option<Words> {
    if line.text.is_empty() || !look.show_text {
        return None;
    }
    let (anchor, price) = match look.text_anchor.as_str() {
        "start" => (line.x1, line.y1),
        "middle" => ((line.x1 + line.x2) / 2.0, (line.y1 + line.y2) / 2.0),
        "end" => (line.x2, line.y2),
        _ => (
            line.text_x.unwrap_or(line.x2),
            line.text_y.unwrap_or(line.y2),
        ),
    };
    let fraction = if line.x2 == line.x1 {
        0.5
    } else {
        (anchor - line.x1) / (line.x2 - line.x1)
    };
    let along = look.text_anchor == "auto" || look.text_anchor == "middle";
    let price = if along && line.x2 != line.x1 {
        line.y1 + (line.y2 - line.y1) * fraction
    } else {
        price
    };
    let key = line_key(&line.id);
    let smt = key == "smtHigh" || key == "smtLow";
    let position = match (smt, look.text_position.as_str()) {
        (true, "auto") if key == "smtHigh" => "above",
        (true, "auto") => "below",
        (_, other) => other,
    };
    let distance = line.offset.abs();
    let lift = if smt {
        match position {
            "above" => -distance,
            "below" => distance,
            _ => 0.0,
        }
    } else {
        -line.offset
            + match position {
                "above" => -2.0,
                "below" => 2.0,
                _ => 0.0,
            }
    };
    let size = font_size(&line.text_size, look);
    let baseline = match position {
        "above" => -size * 0.5,
        "below" => size * 0.5,
        _ => 0.0,
    };
    let align = match look.text_align.as_str() {
        "left" => 0.0,
        "center" => 0.5,
        "right" => 1.0,
        _ if line.text_back.is_some() => 0.0,
        _ if line.text_x.is_some() => 0.5,
        _ => 1.0,
    };
    let colour = if line.text_color.is_empty() {
        &line.color
    } else {
        &line.text_color
    };
    Some(Words {
        at: Spot { bar: anchor, price },
        text: line.text.clone(),
        colour: ink(colour),
        size,
        bold: false,
        align,
        back: line.text_back.as_deref().map(ink),
        shift: (look.offset_x, look.offset_y + lift + baseline),
    })
}

fn is_zone(key: Option<&str>) -> bool {
    key.is_some_and(|one| one.starts_with("fvg") || one.starts_with("ifvg"))
}

fn add_box(scene: &mut Scene, one: &IctBox, looks: &Looks) {
    let look = looks.look(one.style_key.as_deref().unwrap_or(&one.id));
    let colour = if is_zone(one.style_key.as_deref()) {
        let source = if look.line_color.is_empty() {
            &one.color
        } else {
            &look.line_color
        };
        ink(source)
    } else if look.line_color.is_empty() {
        ink(&one.color)
    } else {
        let alpha = one.color.get(7..9).unwrap_or("33");
        ink(&format!(
            "{}{alpha}",
            &look.line_color[..look.line_color.len().min(7)]
        ))
    };
    let corners = [
        (one.x1, one.top),
        (one.x2, one.top),
        (one.x2, one.bottom),
        (one.x1, one.bottom),
    ];
    let corners = corners.map(|(bar, price)| Spot { bar, price }).to_vec();
    scene.fields.push(Field { corners, colour });
    let text = look.label_text.as_ref().unwrap_or(&one.text);
    if text.is_empty() || !look.show_text || one.id.ends_with(":old") {
        return;
    }
    let (bar, align) = match (look.text_anchor.as_str(), look.text_align.as_str()) {
        ("start", _) => (one.x1, 0.0),
        ("middle", _) => ((one.x1 + one.x2) / 2.0, 0.5),
        (_, "left") => (one.x1, 0.0),
        (_, "center") => ((one.x1 + one.x2) / 2.0, 0.5),
        _ => (one.x2, 1.0),
    };
    let price = match look.text_position.as_str() {
        "above" => one.top,
        "below" => one.bottom,
        _ => (one.top + one.bottom) / 2.0,
    };
    let colour = [&look.text_color, &one.text_color]
        .into_iter()
        .find(|one| !one.is_empty())
        .map_or([1.0; 4], |one| ink(one));
    let size = font_size(
        if one.text_size.is_empty() {
            "tiny"
        } else {
            &one.text_size
        },
        &look,
    );
    scene.words.push(Words {
        at: Spot { bar, price },
        text: text.clone(),
        colour,
        size,
        bold: false,
        align,
        back: None,
        shift: (look.offset_x, look.offset_y),
    });
}

/// Candles of a longer interval made of these, the last one only when it is complete.
fn longer(candles: &[Candle], seconds: i64, every: i64) -> Vec<Candle> {
    if every < seconds {
        return Vec::new();
    }
    let mut all: Vec<Candle> = Vec::new();
    for one in candles {
        let start = one.time.value().div_euclid(every) * every;
        match all.last_mut() {
            Some(last) if last.time.value() == start => {
                last.high = last.high.max(one.high);
                last.low = last.low.min(one.low);
                last.close = one.close;
                last.volume += one.volume;
            }
            _ => {
                let mut fresh = *one;
                if let Some(time) = zt_core::market::UtcSeconds::new(start) {
                    fresh.time = time;
                }
                all.push(fresh);
            }
        }
    }
    let complete = candles
        .last()
        .is_some_and(|one| (one.time.value() + seconds) % every == 0);
    if !complete {
        all.pop();
    }
    all
}

/// What a module draws over these closed candles.
pub fn scene(closed: &[Candle], one: &Indicator, market: &Market) -> Scene {
    let Some(module) = module_of(one.definition_id()) else {
        return Scene::default();
    };
    let settings = one.settings();
    let params = Params::of(settings.and_then(|one| one.get("inputs")), module);
    let looks = Looks::of(settings.and_then(|one| one.get("appearance")));
    let mut scene = Scene::default();
    if module.id == "ict.mtf-bias" {
        let rows = [
            ("M1", 60),
            ("M5", 300),
            ("M15", 900),
            ("M30", 1800),
            ("H1", 3600),
            ("H4", 14_400),
        ];
        let cursor = closed
            .last()
            .map_or(0, |one| one.time.value() + market.seconds);
        let rows = rows.map(|(name, every)| {
            let bars = match market.side.frame(every) {
                Some(fetched) => fetched
                    .iter()
                    .filter(|one| one.time.value() + every <= cursor)
                    .copied()
                    .collect(),
                None => longer(closed, market.seconds, every),
            };
            let (text, direction) = bias(&bars);
            vec![(name.to_string(), 0), (text.to_string(), direction)]
        });
        scene.table = Some(Table {
            corner: params.word("tbl_pos_str"),
            title: Vec::new(),
            head: vec!["Timeframe".into(), "ICT Flow".into()],
            fresh: vec![false; rows.len()],
            rows: rows.to_vec(),
            grid: None,
        });
        return scene;
    }
    let made = Engine::new(&params, market).run(closed);
    let (mut lines, mut boxes) = (made.lines, made.boxes);
    if module.profile_only {
        lines.retain(|one| one.id.ends_with(":poc"));
        boxes.retain(|one| one.id.contains(":vp:"));
    }
    for one in &boxes {
        add_box(&mut scene, one, &looks);
    }
    for Styled { line, look } in prepare(lines, &looks, market.tick) {
        scene.lines.push(Line {
            from: Spot {
                bar: line.x1,
                price: line.y1,
            },
            to: Spot {
                bar: line.x2,
                price: line.y2,
            },
            colour: ink(&line.color),
            width: line.width,
            dash: dash(&line.style),
        });
        scene.words.extend(words_of(&line, &look));
    }
    for (at, (colour, points)) in made.emas.into_iter().enumerate() {
        let look = looks.look(&format!("ema{}", at + 1));
        let width = if look.line_width > 0.0 {
            look.line_width
        } else {
            look.line_scale
        };
        let colour = ink(if look.line_color.is_empty() {
            &colour
        } else {
            &look.line_color
        });
        let dash = dash(&look.line_pattern);
        for pair in points.windows(2) {
            scene.lines.push(Line {
                from: Spot {
                    bar: pair[0].0,
                    price: pair[0].1,
                },
                to: Spot {
                    bar: pair[1].0,
                    price: pair[1].1,
                },
                colour,
                width,
                dash,
            });
        }
    }
    scene
}

/// The intervals of the multi-timeframe table, in seconds.
pub const TABLE_FRAMES: [i64; 6] = [60, 300, 900, 1800, 3600, 14_400];

/// What candles a module reads besides the chart's: minutes, the second symbol of SMT, and
/// other intervals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wants {
    /// One-minute candles of the chart's symbol.
    pub minutes: bool,
    /// Ticker of the second symbol SMT compares with, when it is on.
    pub smt: Option<String>,
    /// Other intervals, in seconds.
    pub frames: Vec<i64>,
}

/// What candles this indicator reads besides the chart's own, at a chart of this many seconds.
pub fn wants(one: &Indicator, seconds: i64) -> Wants {
    if one.definition_id() == super::watch::DEFINITION.id {
        let frames = super::watch::frames(one)
            .into_iter()
            .map(|one| one.1)
            .collect();
        return Wants {
            frames,
            ..Wants::default()
        };
    }
    let Some(module) = module_of(one.definition_id()) else {
        return Wants::default();
    };
    let params = Params::of(one.settings().and_then(|one| one.get("inputs")), module);
    let mut wants = Wants::default();
    match module.id {
        "ict.mtf-bias" => wants.frames = TABLE_FRAMES.to_vec(),
        "ict.smt" => wants.smt = Some(params.word("smtTicker")),
        _ => {}
    }
    let opens = ["ict.midnight", "ict.nwog"].contains(&module.id);
    let periods = module.id.starts_with("ict.previous-");
    wants.minutes = (opens || periods) && (60..86_400).contains(&seconds);
    wants
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::market::waves;
    use zt_core::layout::Ids;

    #[test]
    fn a_new_module_turns_on_only_its_own_part() {
        let one = Indicator::new(&DEFINITIONS[9], &mut Ids::new(1));
        let settings = one.settings().unwrap();
        assert_eq!(settings["inputs"]["showFvg"], true);
        assert_eq!(settings["inputs"]["showSwingLines"], false);
        let market = Market {
            seconds: 3600,
            ..Market::default()
        };
        let scene = scene(&waves(), &one, &market);
        assert!(!scene.fields.is_empty());
        let swing = Indicator::new(&DEFINITIONS[0], &mut Ids::new(1));
        let scene = super::scene(&waves(), &swing, &market);
        assert!(scene.fields.is_empty() && !scene.lines.is_empty());
    }

    #[test]
    fn levels_at_one_price_are_one_line() {
        let line = |id: &str, x1: f64, x2: f64| IctLine {
            id: id.into(),
            style_key: None,
            x1,
            x2,
            y1: 10.0,
            y2: 10.0,
            color: "#000000".into(),
            width: 1.0,
            style: "─".into(),
            text: id.to_uppercase(),
            text_color: String::new(),
            text_size: "tiny".into(),
            offset: 0.0,
            text_x: None,
            text_y: None,
            text_back: None,
        };
        let looks = Looks::of(None);
        let all = prepare(
            vec![line("pdh", 0.0, 5.0), line("bsl", 3.0, 9.0)],
            &looks,
            0.01,
        );
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].line.text, "PDH/BSL");
        assert_eq!((all[0].line.x1, all[0].line.x2), (0.0, 9.0));
    }
}
