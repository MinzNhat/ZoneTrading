//! Looks that come with the app, for a person who does not want to make their own: one list per
//! type of drawing, each named by a key the app puts in words. They are never stored; picking
//! one dresses a drawing like a template of the person's own.
use serde_json::{json, Map, Value};

/// A look that comes with the app.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    /// The key of its name in the dictionaries.
    pub key: &'static str,
    /// Fields of the drawing it sets.
    pub style: Map<String, Value>,
}

const GREEN: &str = "#089981";
const RED: &str = "#f23645";
const BLUE: &str = "#2962ff";
const GOLD: &str = "#f0b90b";
const ORANGE: &str = "#ff9800";
const GREY: &str = "#787b86";
const PURPLE: &str = "#9c27b0";
const TEAL: &str = "#00bcd4";

fn preset(key: &'static str, style: Value) -> Preset {
    let style = match style {
        Value::Object(all) => all,
        _ => Map::new(),
    };
    Preset { key, style }
}

fn line(colour: &str, width: f64, style: &str) -> Value {
    json!({ "color": colour, "width": width, "lineStyle": style })
}

fn labelled(colour: &str, style: &str, text: &str) -> Value {
    json!({ "color": colour, "width": 0.5, "lineStyle": style, "text": text, "textColor": colour })
}

/// Lines of every kind.
fn lines() -> Vec<Preset> {
    vec![
        preset("tpl.support", line(GREEN, 1.0, "solid")),
        preset("tpl.resistance", line(RED, 1.0, "solid")),
        preset("tpl.trend", line(BLUE, 0.5, "solid")),
        preset("tpl.key-level", line(GOLD, 1.5, "solid")),
        preset("tpl.liquidity", line(ORANGE, 0.5, "dotted")),
        preset("tpl.muted", line(GREY, 0.5, "dashed")),
    ]
}

/// Levels across the chart that carry a name.
fn named_levels() -> Vec<Preset> {
    vec![
        preset("tpl.bsl", labelled(RED, "dotted", "BSL")),
        preset("tpl.ssl", labelled(GREEN, "dotted", "SSL")),
        preset("tpl.pdh", labelled(GREY, "dashed", "PDH")),
        preset("tpl.pdl", labelled(GREY, "dashed", "PDL")),
        preset("tpl.eq", labelled(GOLD, "dashed", "EQ 50%")),
        preset("tpl.poc", labelled(GOLD, "solid", "POC")),
    ]
}

fn zone(colour: &str, opacity: f64, border: &str, text: &str) -> Value {
    json!({
        "color": colour,
        "width": 0.5,
        "lineStyle": border,
        "fillColor": colour,
        "fillOpacity": opacity,
        "text": text,
        "textColor": colour,
    })
}

fn boxes() -> Vec<Preset> {
    let mut reaching = zone(GREY, 0.12, "dashed", "FVG");
    reaching["extendFromCurrent"] = true.into();
    reaching["extendBars"] = 10.into();
    let mut range = zone(BLUE, 0.06, "solid", "");
    range["rectangleSettings"] = json!({
        "showCenterLine": true,
        "centerLineColor": GOLD,
        "centerLineWidth": 0.5,
        "centerLineStyle": "dashed",
    });
    vec![
        preset("tpl.demand", zone(GREEN, 0.14, "solid", "Demand")),
        preset("tpl.supply", zone(RED, 0.14, "solid", "Supply")),
        preset("tpl.bull-ob", zone(TEAL, 0.16, "solid", "Bull OB")),
        preset("tpl.bear-ob", zone(PURPLE, 0.16, "solid", "Bear OB")),
        preset("tpl.fvg", reaching),
        preset("tpl.range-eq", range),
        preset("tpl.asia", zone(PURPLE, 0.07, "dotted", "Asia")),
        preset("tpl.london", zone(BLUE, 0.07, "dotted", "London")),
        preset("tpl.new-york", zone(ORANGE, 0.07, "dotted", "New York")),
    ]
}

fn ratios(values: &[(f64, &str)]) -> Value {
    let all = values.iter();
    all.map(|(value, colour)| json!({ "value": value, "color": colour, "enabled": true }))
        .collect()
}

fn fib(values: &[(f64, &str)], fill: f64, extend: bool) -> Value {
    json!({
        "color": GREY,
        "width": 0.5,
        "fibSettings": {
            "levels": ratios(values),
            "showBackground": fill > 0.0,
            "fillOpacity": fill,
            "extendFromCurrent": extend,
            "extendBars": 15,
        },
    })
}

fn retracements() -> Vec<Preset> {
    vec![
        preset(
            "tpl.fib-classic",
            fib(
                &[
                    (0.0, GREY),
                    (0.236, RED),
                    (0.382, ORANGE),
                    (0.5, GREEN),
                    (0.618, TEAL),
                    (0.786, BLUE),
                    (1.0, GREY),
                ],
                0.08,
                false,
            ),
        ),
        preset(
            "tpl.fib-ote",
            fib(
                &[
                    (0.0, GREY),
                    (0.5, GOLD),
                    (0.62, BLUE),
                    (0.705, BLUE),
                    (0.79, BLUE),
                    (1.0, GREY),
                ],
                0.0,
                true,
            ),
        ),
        preset(
            "tpl.fib-golden",
            fib(
                &[
                    (0.0, GREY),
                    (0.5, GREY),
                    (0.618, GOLD),
                    (0.65, GOLD),
                    (1.0, GREY),
                ],
                0.1,
                false,
            ),
        ),
        preset(
            "tpl.fib-premium",
            fib(&[(0.0, RED), (0.5, GOLD), (1.0, GREEN)], 0.06, true),
        ),
        preset(
            "tpl.fib-targets",
            fib(
                &[
                    (0.0, GREY),
                    (1.0, GREY),
                    (-0.27, GREEN),
                    (-0.62, GREEN),
                    (-1.0, GOLD),
                    (-2.0, RED),
                ],
                0.0,
                false,
            ),
        ),
    ]
}

fn extensions() -> Vec<Preset> {
    vec![
        preset(
            "tpl.ext-classic",
            fib(
                &[
                    (0.0, GREY),
                    (0.618, ORANGE),
                    (1.0, GREEN),
                    (1.618, BLUE),
                    (2.618, RED),
                ],
                0.06,
                false,
            ),
        ),
        preset(
            "tpl.ext-targets",
            fib(
                &[
                    (1.0, GREY),
                    (1.272, GREEN),
                    (1.618, GOLD),
                    (2.0, ORANGE),
                    (2.618, RED),
                ],
                0.0,
                true,
            ),
        ),
    ]
}

fn plan(profit: &str, loss: &str, fill: f64, extend: bool) -> Value {
    json!({
        "profitColor": profit,
        "lossColor": loss,
        "positionFillOpacity": fill,
        "extendFromCurrent": extend,
        "extendBars": 10,
    })
}

fn positions() -> Vec<Preset> {
    vec![
        preset("tpl.pos-classic", plan(GREEN, RED, 0.22, false)),
        preset("tpl.pos-light", plan(GREEN, RED, 0.08, false)),
        preset("tpl.pos-live", plan(GREEN, RED, 0.16, true)),
        preset("tpl.pos-mono", plan("#b2b5be", "#5d606b", 0.14, false)),
        preset("tpl.pos-blue", plan(BLUE, ORANGE, 0.16, false)),
    ]
}

fn words(size: f64, colour: &str, bold: bool) -> Value {
    json!({ "fontSize": size, "textColor": colour, "color": colour, "bold": bold })
}

fn texts() -> Vec<Preset> {
    vec![
        preset("tpl.text-heading", words(16.0, "#d1d4dc", true)),
        preset("tpl.text-note", words(11.0, GREY, false)),
        preset("tpl.text-bull", words(12.0, GREEN, true)),
        preset("tpl.text-bear", words(12.0, RED, true)),
        preset("tpl.text-warning", words(12.0, GOLD, true)),
        preset("tpl.text-small", words(6.0, GREY, false)),
    ]
}

fn moves() -> Vec<Preset> {
    vec![
        preset("tpl.bullish", line(GREEN, 0.5, "solid")),
        preset("tpl.bearish", line(RED, 0.5, "solid")),
        preset("tpl.projection", line(BLUE, 0.5, "dashed")),
        preset("tpl.muted", line(GREY, 0.5, "dotted")),
    ]
}

fn fields() -> Vec<Preset> {
    let field = |colour: &str, opacity: f64| json!({ "color": colour, "width": 0.5, "fillColor": colour, "fillOpacity": opacity });
    vec![
        preset("tpl.bullish", field(GREEN, 0.12)),
        preset("tpl.bearish", field(RED, 0.12)),
        preset("tpl.neutral", field(BLUE, 0.1)),
        preset("tpl.highlight", field(GOLD, 0.16)),
        preset("tpl.muted", field(GREY, 0.08)),
    ]
}

/// What comes with the app for drawings of this type.
pub fn presets(kind: &str) -> Vec<Preset> {
    match kind {
        "trendline"
        | "info-line"
        | "trend-angle"
        | "vertical"
        | "cross-line"
        | "arrow"
        | "channel"
        | "regression-trend"
        | "pitchfork"
        | "schiff-pitchfork"
        | "modified-schiff-pitchfork"
        | "inside-pitchfork"
        | "gann-fan"
        | "fib-speed-fan" => lines(),
        "horizontal" | "horizontal-ray" => {
            let mut all = named_levels();
            all.extend(lines());
            all
        }
        "rectangle" | "rotated-rectangle" => boxes(),
        "fibonacci" => retracements(),
        "fibextension" => extensions(),
        "position" => positions(),
        "text" | "note" | "price-note" | "callout" | "comment" | "price-label" | "signpost" => {
            texts()
        }
        "path" | "polyline" | "brush" | "curve" | "arc" | "forecast" | "projection"
        | "bars-pattern" => moves(),
        "circle" | "ellipse" | "triangle" | "flat-top-bottom" | "disjoint-channel"
        | "date-range" | "price-range" | "date-price-range" | "gann-box" | "gann-square" => {
            fields()
        }
        _ => moves(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawings::{templates::dress, Drawing};

    #[test]
    fn every_type_has_looks_and_they_dress_a_drawing() {
        for kind in [
            "trendline",
            "horizontal",
            "rectangle",
            "fibonacci",
            "position",
            "text",
        ] {
            assert!(presets(kind).len() >= 4, "{kind}");
        }
        let plain = json!({ "id": "a", "type": "rectangle", "time": 1, "price": 1,
            "time2": 2, "price2": 2 });
        let mut one = Drawing::read(&plain).expect("drawing");
        let fresh = one.clone();
        let fvg = presets("rectangle")
            .into_iter()
            .find(|one| one.key == "tpl.fvg");
        dress(&mut one, &fresh, fvg.as_ref().map(|one| &one.style));
        assert!(one.flag("extendFromCurrent", false));
        assert_eq!(one.word("text"), Some("FVG"));
        let ote = presets("fibonacci")
            .into_iter()
            .find(|one| one.key == "tpl.fib-ote");
        let mut fib = Drawing::read(&json!({ "id": "f", "type": "fibonacci" })).expect("fib");
        let fresh = fib.clone();
        dress(&mut fib, &fresh, ote.as_ref().map(|one| &one.style));
        let levels = fib
            .get("fibSettings/levels")
            .and_then(Value::as_array)
            .map(Vec::len);
        assert_eq!(levels, Some(6));
    }
}
