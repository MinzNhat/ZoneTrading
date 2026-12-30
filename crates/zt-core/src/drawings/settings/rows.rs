//! Converting drawing option descriptors into UI `Row` and `Part` values.

use super::defaults::{builtin, fallback};
use crate::{
    drawings::{fibonacci, options, read_colour, Drawing},
    setting_rows::{Held, Part, Row},
};
use serde_json::{Map, Value};

/// A value as it is now, stored or not.
pub(super) fn value_of(
    drawing: &Drawing,
    options: &Map<String, Value>,
    path: &str,
) -> Option<Value> {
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
pub(super) fn rows_of(drawing: &Drawing, list: &[&'static str]) -> Vec<Row> {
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
                Value::Array(steps) if path == "positionSettings/targets" => {
                    for (at, step) in steps.iter().enumerate() {
                        push_position_level_rows(
                            &mut rows,
                            heading.take(),
                            "partialTarget",
                            Some(at + 1),
                            &format!("{path}/{at}"),
                            step,
                            true,
                        );
                    }
                }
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
                Value::Object(_) if path == "positionSettings/beTarget" => {
                    push_position_level_rows(
                        &mut rows,
                        heading.take(),
                        "beTarget",
                        None,
                        &path,
                        &value,
                        false,
                    );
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

/// Emits the editable rows for one Position extra level (`beTarget` or `targets/{i}`):
/// 1) Main row: enabled switch, price, optional % volume, line color (deletable for targets)
/// 2) Line style row: line width, line style, text color
/// 3) Label row: label text, horizontal text position
fn push_position_level_rows(
    rows: &mut Vec<Row>,
    heading: Option<&'static str>,
    name: &'static str,
    index: Option<usize>,
    base_path: &str,
    raw: &Value,
    has_percent: bool,
) {
    let get = |k: &str, fallback: Value| raw.get(k).cloned().unwrap_or(fallback);
    let mut main_parts = Vec::new();
    for (k, val) in [
        ("enabled", get("enabled", Value::Bool(true))),
        ("price", get("price", Value::from(0.0))),
    ] {
        if let Some(p) = part(&format!("{base_path}/{k}"), &val) {
            main_parts.push(p);
        }
    }
    if has_percent {
        let pct_val = get("percent", Value::from(30.0));
        if let Some(p) = part(&format!("{base_path}/percent"), &pct_val) {
            main_parts.push(p);
        }
    }
    let col_val = get(
        "color",
        Value::String(if has_percent { "#00bcd4" } else { "#f59e0b" }.into()),
    );
    if let Some(p) = part(&format!("{base_path}/color"), &col_val) {
        main_parts.push(p);
    }
    rows.push(Row {
        heading,
        name,
        index,
        title: None,
        parts: main_parts,
    });

    let mut line_parts = Vec::new();
    for (k, val) in [
        ("width", get("width", Value::from(0.5))),
        ("style", get("style", Value::String("solid".into()))),
        ("textColor", get("textColor", col_val)),
    ] {
        if let Some(p) = part(&format!("{base_path}/{k}"), &val) {
            line_parts.push(p);
        }
    }
    rows.push(Row {
        heading: None,
        name: "levelLine",
        index: None,
        title: None,
        parts: line_parts,
    });

    let mut text_parts = Vec::new();
    let default_lbl = match index {
        Some(n) => format!("TP{n}"),
        None => "BE".to_string(),
    };
    for (k, val) in [
        ("label", get("label", Value::String(default_lbl))),
        ("fontSize", get("fontSize", Value::from(7.0))),
        (
            "textPosition",
            get("textPosition", Value::String("right".into())),
        ),
    ] {
        if let Some(p) = part(&format!("{base_path}/{k}"), &val) {
            text_parts.push(p);
        }
    }
    rows.push(Row {
        heading: None,
        name: "levelText",
        index: None,
        title: None,
        parts: text_parts,
    });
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
            let scale = if percent && key != "percent" {
                100.0
            } else {
                1.0
            };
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

/// Stored from zero to one and typed in percent (or stored directly as `1..=100` for `percent`).
pub(super) fn is_part(path: &str) -> bool {
    let typed = [
        "toolOptions/backgroundOpacity",
        "toolOptions/bandFillOpacity",
    ];
    let key = path.rsplit('/').next().unwrap_or(path);
    key == "percent" || (path.to_lowercase().ends_with("opacity") && !typed.contains(&path))
}

pub(super) fn limits(key: &str) -> (f64, f64) {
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
        "percent" => (1.0, 100.0),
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
        "textPosition" if path.starts_with("positionSettings") => &["left", "center", "right"],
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
