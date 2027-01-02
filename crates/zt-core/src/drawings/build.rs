//! A new drawing from its tool and its points, as the old app makes it.
use super::{
    number, options,
    plane::{Anchor, Plane},
    position,
    tools::{Points, Tool},
    Drawing,
};
use serde_json::{json, Map, Value};

fn origin(anchor: &Anchor) -> Option<Value> {
    let origin = anchor.origin.as_ref()?;
    Some(json!({
        "time": number(origin.time),
        "endTime": number(origin.end),
        "field": origin.field.as_str(),
        "value": number(origin.value),
        "price": number(origin.price),
    }))
}

/// One point of a path.
fn point(anchor: &Anchor) -> Value {
    let mut point = json!({ "time": number(anchor.time), "price": number(anchor.price) });
    if let Some(origin) = origin(anchor) {
        point["candleAnchor"] = origin;
    }
    point
}

/// Sets the points of a path, and with them where it begins and ends.
pub fn set_path(drawing: &mut Drawing, points: &[Anchor]) {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return;
    };
    drawing.set_number("time", first.time);
    drawing.set_number("price", first.price);
    drawing.set_number("time2", last.time);
    drawing.set_number("price2", last.price);
    let points: Vec<Value> = points.iter().map(point).collect();
    drawing.set("pathPoints", points);
}

/// Remembers the candle an anchor was put on, or forgets the one it was on before.
pub fn set_origin(drawing: &mut Drawing, key: &str, anchor: &Anchor) {
    let all = drawing.get("candleAnchors").and_then(Value::as_object);
    let mut all = all.cloned().unwrap_or_default();
    match origin(anchor) {
        Some(origin) => all.insert(key.to_string(), origin),
        None => all.remove(key),
    };
    if all.is_empty() {
        drawing.remove("candleAnchors");
    } else {
        drawing.set("candleAnchors", all);
    }
}

fn note(price: Option<String>) -> Value {
    let mut look = json!({
        "backgroundColor": "#2962ff",
        "backgroundOpacity": 0.95,
        "textColor": "#ffffff",
        "lineColor": "#2962ff",
        "showLine": true,
        "offsetX": 28,
        "offsetY": -28,
        "connectorX": 28,
        "connectorY": -28,
    });
    let mut note = json!({ "color": "#2962ff", "text": "Note" });
    if let Some(price) = price {
        look["backgroundOpacity"] = 1.into();
        look["decimalPlaces"] = 3.into();
        note["text"] = price.into();
        note["fontSize"] = 8.into();
    }
    note["noteSettings"] = look;
    note
}

/// The least a new position spans on the screen, in points.
const MIN_POSITION_WIDTH: f64 = 110.0;
const MIN_POSITION_HEIGHT: f64 = 36.0;

fn trade(long: bool, first: &Anchor, second: &Anchor, plane: &Plane<'_>) -> Value {
    let sign = if long { 1.0 } else { -1.0 };
    let tick = 10f64.powi(-(plane.decimals as i32));
    // A tap, or a short pull, still gives a box big enough to take hold of.
    let tall = (plane.price_at(0.0) - plane.price_at(MIN_POSITION_HEIGHT)).abs();
    let away = (second.price - first.price).abs().max(tick).max(tall);
    let (start, mut end) = (first.time.min(second.time), first.time.max(second.time));
    if let Some(x) = plane.x_of(start) {
        let wide = plane.time_at(x + MIN_POSITION_WIDTH);
        if let Some(wide) = wide.filter(|wide| {
            plane.x_of(end).is_none_or(|e| e < x + MIN_POSITION_WIDTH) && *wide > end
        }) {
            end = wide;
        }
    }
    json!({
        "side": if long { "long" } else { "short" },
        "color": "#787b86",
        "time": number(start),
        "time2": number(end),
        "targetPrice": number(first.price + sign * away),
        "stopPrice": number(first.price - sign * away),
        "riskPct": 1,
        "tickSize": number(tick),
        "showPositionPrices": true,
        "showPositionStats": true,
        "profitColor": "#089981",
        "lossColor": "#f23645",
        "positionFillOpacity": 0.16,
        "showPositionPriceLine": true,
        "positionPriceLineColor": "#d1d4dc",
        "positionPriceLineStyle": "dashed",
        "stopMode": "price",
        "targetMode": "price",
    })
}

/// The colour, the strength of the fields and the words of the later tools.
fn plain(id: &str) -> Option<(&'static str, Option<f64>, &'static str)> {
    const GREY: &str = "#787b86";
    const RED: &str = "#f23645";
    const GREEN: &str = "#089981";
    const BLUE: &str = "#2962ff";
    const PURPLE: &str = "#9c27b0";
    Some(match id {
        "regression-trend" => (BLUE, Some(0.08), ""),
        "pitchfork" | "schiff-pitchfork" | "modified-schiff-pitchfork" | "inside-pitchfork" => {
            (RED, Some(0.08), "")
        }
        "gann-box" | "fib-channel" | "fib-wedge" => (GREY, Some(0.06), ""),
        "gann-square" | "fib-speed-fan" => (GREY, Some(0.05), ""),
        "fib-time-zone" | "fib-circles" | "fib-arcs" => (GREY, Some(0.08), ""),
        "gann-fan" | "fib-spiral" => (GREY, None, ""),
        "cyclic-lines" | "sine-line" | "anchored-vwap" => (BLUE, None, ""),
        "time-cycles" => (BLUE, Some(0.06), ""),
        "bars-pattern" => (BLUE, Some(0.35), ""),
        "fixed-range-volume-profile" | "anchored-volume-profile" => (BLUE, Some(0.4), ""),
        "circle" | "rotated-rectangle" => (PURPLE, Some(0.14), ""),
        "arc" => (PURPLE, Some(0.1), ""),
        "curve" => (BLUE, Some(0.14), ""),
        "arrow-marker" | "price-label" => (BLUE, Some(1.0), ""),
        "arrow-mark-up" => (GREEN, Some(1.0), ""),
        "arrow-mark-down" | "flag-mark" => (RED, Some(1.0), ""),
        "callout" => (BLUE, Some(1.0), "Callout"),
        "signpost" => (BLUE, Some(1.0), "Signpost"),
        "comment" => (BLUE, Some(1.0), "Comment"),
        _ => return None,
    })
}

/// How strong the field of a new drawing is, if it has one.
pub fn strength(id: &str) -> Option<f64> {
    plain(id)?.1
}

fn plain_look(id: &str) -> Option<Value> {
    let (colour, strength, text) = plain(id)?;
    let mut look = json!({ "color": colour, "width": 0.5 });
    if let Some(strength) = strength {
        look["fillOpacity"] = number(strength);
    }
    if !text.is_empty() {
        look["text"] = text.into();
    }
    match id {
        "callout" | "price-label" | "signpost" => look["textColor"] = "#ffffff".into(),
        "comment" => {
            look["fillColor"] = "#ffffff".into();
            look["textColor"] = "#131722".into();
        }
        _ => {}
    }
    Some(look)
}

/// What a tool begins with besides its points.
fn look(tool: Tool, first: &Anchor, second: &Anchor, plane: &Plane<'_>) -> Value {
    match tool.id {
        "trendline" => json!({ "color": "#2196F3", "width": 0.5 }),
        "ray" => json!({ "extendRight": true, "width": 0.5 }),
        "extended" => json!({ "extendLeft": true, "extendRight": true, "width": 0.5 }),
        "measure" => json!({
            "measure": true,
            "color": "#b2b5be",
            "lineStyle": "solid",
            "width": 0.5,
            "arrowEnd": true,
            "measureSettings": {
                "lineColor": "#b2b5be",
                "showBackground": true,
                "backgroundColor": "#b2b5be",
                "backgroundOpacity": 0.12,
                "showHorizontal": true,
                "showVertical": true,
                "showArrows": true,
                "arrowColor": "#b2b5be",
            },
        }),
        "info-line" | "trend-angle" | "cross-line" | "forecast" => {
            json!({ "color": "#2962ff", "width": 0.5 })
        }
        "horizontal-ray" => json!({ "width": 0.5 }),
        "flat-top-bottom" | "disjoint-channel" => {
            json!({ "color": "#ff9800", "width": 0.5, "fillOpacity": 0.12 })
        }
        "date-range" | "price-range" | "date-price-range" => {
            json!({ "color": "#2962ff", "width": 0.5, "fillOpacity": 0.16 })
        }
        "projection" => json!({ "color": "#2962ff", "width": 0.5, "fillOpacity": 0.12 }),
        // The other line begins below, where it can be seen and dragged.
        // Its far side comes from the third point, set above: a mirror here would hide it.
        "channel" => json!({ "width": 0.5 }),
        "path" => json!({ "color": "#2196F3", "width": 0.5, "arrowEnd": true }),
        "polyline" => json!({ "pathKind": "polyline", "fillOpacity": 0.15, "width": 0.5 }),
        "brush" => json!({ "pathKind": "brush", "width": 0.5 }),
        "highlighter" => json!({ "pathKind": "highlighter", "width": 14, "opacity": 0.35 }),
        "text" => json!({
            "text": "",
            "toolOptions": { "horizontalAnchor": "left", "verticalAlign": "top" },
        }),
        "note" => note(None),
        "price-note" => note(Some(plane.price_text(first.price))),
        "sticker" => json!({ "sticker": super::stickers::FIRST_STICKER, "size": "normal" }),
        "long-position" => trade(true, first, second, plane),
        "short-position" => trade(false, first, second, plane),
        id if tool.is_path() => match id.strip_prefix("elliott-") {
            Some(wave) => json!({ "elliottPattern": wave, "color": "#2196F3", "width": 0.5 }),
            None => json!({ "pathPattern": id, "color": "#2196F3", "width": 0.5 }),
        },
        id => plain_look(id).unwrap_or_else(|| json!({ "width": 0.5 })),
    }
}

/// `style` is what the person last chose for this tool.
pub fn new(
    tool: Tool,
    id: &str,
    points: &[Anchor],
    plane: &Plane<'_>,
    style: Option<&Map<String, Value>>,
) -> Drawing {
    let first = &points[0];
    let second = points.get(1).unwrap_or(first);
    let third = points.get(2).unwrap_or(second);
    let kind = match tool.id {
        "ray" | "extended" | "measure" => "trendline",
        "long-position" | "short-position" => "position",
        _ if tool.is_path() => "path",
        id => id,
    };
    let mut drawing = Drawing::default();
    drawing.set("id", id);
    drawing.set("type", kind);
    drawing.set("color", "#f0b90b");
    drawing.set("createdTf", plane.timeframe);
    drawing.set("visibleTimeframes", Value::Null);
    drawing.set("visibility", "all");
    drawing.set_number("price", first.price);
    if tool.id != "horizontal" {
        drawing.set_number("time", first.time);
    }
    if tool.points != Points::One {
        drawing.set_number("time2", second.time);
        if kind != "position" {
            drawing.set_number("price2", second.price);
        }
    }
    if tool.points == Points::Three {
        drawing.set_number("time3", third.time);
        drawing.set_number("price3", third.price);
    }
    // A channel is its line and then how far the other side lies, as on other charts: the third
    // point only says the distance, measured where the line is under it.
    if tool.id == "channel" {
        let run = second.time - first.time;
        let on_line = match run.abs() > f64::EPSILON {
            true => first.price + (second.price - first.price) * (third.time - first.time) / run,
            false => second.price,
        };
        drawing.set_number("time3", first.time);
        drawing.set_number("price3", first.price + third.price - on_line);
    }
    if let Value::Object(look) = look(tool, first, second, plane) {
        drawing.0.extend(look);
    }
    if let Some(style) = style {
        drawing.0.extend(style.clone());
    }
    // A ray and an extended line share the trendline's remembered look, but their reach is
    // what makes them: a trendline's ends or its stop at the newest bar must not come along.
    match tool.id {
        "ray" | "extended" => {
            drawing.set("extendRight", true);
            drawing.set("extendLeft", tool.id == "extended");
            drawing.set("extendFromCurrent", false);
        }
        _ => {}
    }
    // Without any option it would look as those from before there were options.
    if options::is_before(&drawing) {
        if let Some(all) = options::fresh(&drawing) {
            drawing.set("toolOptions", all);
        }
    }
    if tool.is_path() {
        set_path(&mut drawing, points);
        return drawing;
    }
    for (key, at) in ["time", "time2", "time3"].into_iter().zip(points) {
        if at.origin.is_some() && drawing.number(key) == Some(at.time) {
            set_origin(&mut drawing, key, at);
        }
    }
    if kind == "position" {
        position::settle(&mut drawing);
    }
    drawing
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{
        geometry::pt,
        plane::tests::{candles, plane},
        shape::{Looks, Mark, Shape},
    };
    use super::*;

    /// Every tool of the menu, drawn with four points in sight.
    fn all(plane: &Plane<'_>) -> Vec<Drawing> {
        let points = [(300.0, 150.0), (500.0, 60.0), (560.0, 120.0), (700.0, 90.0)];
        let points: Vec<Anchor> = points
            .iter()
            .filter_map(|(x, y)| plane.point_at(pt(*x, *y)))
            .collect();
        let count = |tool: Tool| match tool.points {
            Points::One => 1,
            Points::Two => 2,
            Points::Three => 3,
            Points::Path(_) | Points::Freehand => 4,
        };
        Tool::all()
            .map(|tool| new(tool, tool.id, &points[..count(tool)], plane, None))
            .collect()
    }

    #[test]
    fn every_tool_draws_something_where_it_is_put() {
        let candles = candles();
        let plane = plane(&candles);
        let looks = Looks {
            active: true,
            chosen: true,
            ..Looks::default()
        };
        for mut drawing in all(&plane) {
            let id = drawing.id().to_string();
            if drawing.word("text") == Some("") {
                drawing.set("text", "words");
            }
            let mut measure = |text: &str, size: f64, _| text.chars().count() as f64 * size * 0.6;
            let shape = Shape::of(&drawing, &plane, looks, &mut measure).expect(&id);
            let mut knobs = 0;
            for mark in &shape.marks {
                let points = match mark {
                    Mark::Line { from, to, .. } => vec![*from, *to],
                    Mark::Face { corners, .. } => corners.to_vec(),
                    Mark::Text { at, .. } => vec![*at],
                    Mark::Knob { at, .. } => {
                        knobs += 1;
                        vec![*at]
                    }
                    Mark::Band { .. } | Mark::Card { .. } => Vec::new(),
                };
                let sound = points
                    .iter()
                    .all(|one| one.x.is_finite() && one.y.is_finite());
                assert!(sound, "{id}");
            }
            assert!(
                (knobs > 0 || id == "text") && shape.marks.len() > knobs,
                "{id}"
            );
            assert!(Tool::made(&drawing).is_some_and(|one| one.id == id), "{id}");
        }
    }

    #[test]
    fn a_new_fibonacci_drawing_has_its_options() {
        let candles = candles();
        let plane = plane(&candles);
        let all = all(&plane);
        let circles = all.iter().find(|one| one.id() == "fib-circles").unwrap();
        assert!(circles.flag("toolOptions/background", false));
        assert_eq!(circles.word("color"), Some("#787b86"));
    }

    #[test]
    fn a_ray_keeps_its_reach_under_the_trendline_look() {
        let candles = candles();
        let plane = plane(&candles);
        let a = plane.point_at(pt(300.0, 150.0)).unwrap();
        let b = plane.point_at(pt(500.0, 60.0)).unwrap();
        let mut look = Map::new();
        look.insert("extendRight".into(), Value::Bool(false));
        look.insert("extendFromCurrent".into(), Value::Bool(true));
        look.insert("extendBars".into(), Value::from(15));
        for (id, left) in [("ray", false), ("extended", true)] {
            let tool = Tool::of(id).unwrap();
            let made = new(tool, "x", &[a.clone(), b.clone()], &plane, Some(&look));
            assert!(made.flag("extendRight", false), "{id}");
            assert_eq!(made.flag("extendLeft", false), left, "{id}");
            assert!(!made.flag("extendFromCurrent", false), "{id}");
            assert_eq!(Tool::made(&made).map(|one| one.id), Some(id));
        }
    }
}
