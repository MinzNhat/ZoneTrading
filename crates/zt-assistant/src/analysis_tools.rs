//! Every tool of the drawing rail for an AI: which ones it may use, how many points each takes,
//! and the checks on a `tool` draw item before the chart builds it.
//!
//! The chart itself builds the drawing from the points (as the tool would), so its form is
//! always the app's own; this module only decides what may be asked and finishes the result.
use crate::analysis::{DrawItem, DEFAULT_ZONI_EXTEND_BARS, MAX_FUTURE_BARS};
use crate::analysis_checks::{check_price_in_band, is_hex_colour, price_band};
use serde_json::{json, Value};
use zt_core::drawings::{Drawing, Points, Tool, GROUPS};
use zt_core::market::Candle;

/// Tools with a kind of their own, or that are not drawings to keep.
const ELSEWHERE: [(&str, &str); 3] = [
    ("long-position", "use kind `position` with side long"),
    ("short-position", "use kind `position` with side short"),
    ("measure", "a measurement is never kept on the chart"),
];

/// Tools that show nothing without words.
const NEEDS_TEXT: [&str; 4] = ["text", "note", "callout", "comment"];

/// Points a path takes at most, and a freehand stroke.
const MOST_PATH_POINTS: usize = 20;
const MOST_FREEHAND_POINTS: usize = 200;
const MOST_TEXT: usize = 200;

/// How many points a tool takes: at least, at most.
pub fn point_range(tool: Tool) -> (usize, usize) {
    match tool.points {
        Points::One => (1, 1),
        Points::Two => (2, 2),
        Points::Three => (3, 3),
        Points::Path(Some(count)) => (count, count),
        Points::Path(None) => (2, MOST_PATH_POINTS),
        Points::Freehand => (2, MOST_FREEHAND_POINTS),
    }
}

/// The tool an item names, when an AI may draw with it.
pub fn usable(id: &str) -> Result<Tool, String> {
    let id = id.trim().to_ascii_lowercase();
    if let Some((_, why)) = ELSEWHERE.iter().find(|(one, _)| *one == id) {
        return Err(format!("tool `{id}`: {why}"));
    }
    Tool::of(&id)
        .ok_or_else(|| format!("unknown tool `{id}`; call drawing_tools for the list of tool ids"))
}

/// The tool asks for text, such as a note or a callout.
pub fn needs_text(id: &str) -> bool {
    NEEDS_TEXT.contains(&id)
}

/// The list `drawing_tools` answers: each tool with its group and points.
pub fn catalogue() -> Value {
    let tools: Vec<Value> = GROUPS
        .iter()
        .flat_map(|group| group.tools.iter().map(move |tool| (group.id, *tool)))
        .filter(|(_, tool)| !ELSEWHERE.iter().any(|(id, _)| *id == tool.id))
        .map(|(group, tool)| {
            let (least, most) = point_range(tool);
            json!({
                "tool": tool.id,
                "group": group,
                "points": if least == most { json!(least) } else { json!([least, most]) },
                "needs_text": needs_text(tool.id),
            })
        })
        .collect();
    json!({
        "usage": "draw item {\"kind\":\"tool\",\"tool\":<id>,\"points\":[{\"time\":<unix s>,\"price\":<p>},...], \
                  \"text\"?, \"color\"?:\"#rrggbb\", \"extend_bars\"?, \"font_size\"?}. Points go in the order \
                  the tool asks for them: one-point tools one, two-point tools start then end, three-point \
                  tools in drawing order (channel: line start, line end, the other side), patterns every \
                  pivot in order. For zones, levels, trendlines, fib retracements, text, positions and \
                  arrows the dedicated kinds stay simpler.",
        "tools": tools,
    })
}

/// What a `tool` item says on its own, before any candle is known.
pub fn check_tool_item(item: &DrawItem) -> Result<(), String> {
    let DrawItem::Tool {
        tool,
        points,
        text,
        color,
        ..
    } = item
    else {
        return Ok(());
    };
    let found = usable(tool)?;
    let (least, most) = point_range(found);
    if points.len() < least || points.len() > most {
        let wanted = if least == most {
            format!("{least}")
        } else {
            format!("{least} to {most}")
        };
        return Err(format!(
            "tool `{}` takes {wanted} point(s), got {}",
            found.id,
            points.len()
        ));
    }
    for (at, (time, price)) in points.iter().enumerate() {
        if !time.is_finite() || !price.is_finite() {
            return Err(format!("point {}: time and price must be numbers", at + 1));
        }
    }
    if points.len() >= 2 && points.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(format!(
            "tool `{}`: two following points are the same; each point must differ",
            found.id
        ));
    }
    let words = text.as_deref().map(str::trim).unwrap_or_default();
    if needs_text(found.id) && words.is_empty() {
        return Err(format!("tool `{}` needs a non-empty `text`", found.id));
    }
    if words.chars().count() > MOST_TEXT {
        return Err(format!("text: at most {MOST_TEXT} characters"));
    }
    if let Some(colour) = color {
        if !is_hex_colour(colour) {
            return Err(format!("color `{colour}` must be #rrggbb or #rrggbbaa"));
        }
    }
    Ok(())
}

/// Finishes the drawing the chart built for a `tool` item: Zoni's id and mark, the asked words,
/// colour, size and reach, after checking its points against the candles.
pub fn finish_tool_drawing(
    id: &str,
    item: &DrawItem,
    mut built: Drawing,
    candles: &[Candle],
    bar_seconds: i64,
    replay_now: Option<i64>,
) -> Result<Drawing, String> {
    let DrawItem::Tool {
        tool,
        points,
        text,
        color,
        extend_bars,
        font_size,
        ..
    } = item
    else {
        return Err("not a tool item".into());
    };
    let (Some(first), Some(last)) = (candles.first(), candles.last()) else {
        return Err("Chart has no candle data.".into());
    };
    let first_t = first.time.value() as f64;
    let last_t = last.time.value() as f64;
    let bar = bar_seconds.max(60) as f64;
    let latest = replay_now.map_or(last_t + bar * MAX_FUTURE_BARS as f64, |r| r as f64);
    let band = price_band(candles);
    for (at, (time, price)) in points.iter().enumerate() {
        let name = format!("point {}", at + 1);
        if *time < first_t - bar * 100.0 {
            return Err(format!("{name}: time {time} is before the loaded candles"));
        }
        if *time > latest {
            return Err(match replay_now {
                Some(_) => format!("{name}: time {time} is past the Replay cursor"),
                None => format!(
                    "{name}: time {time} is too far in the future; the latest allowed time is \
                     {latest} ({MAX_FUTURE_BARS} bars after the last candle)"
                ),
            });
        }
        check_price_in_band(&format!("{name} price"), *price, band)?;
    }
    built.set("id", id);
    let mut extensions = built
        .value()
        .get("extensions")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    extensions.insert(
        crate::analysis::ZONI_AUTHOR_KEY.into(),
        crate::analysis::ZONI_AUTHOR_VALUE.into(),
    );
    built.set("extensions", Value::Object(extensions));
    if let Some(words) = text.as_deref().map(str::trim).filter(|one| !one.is_empty()) {
        built.set("text", words);
        built.set("showLabel", true);
    }
    if let Some(colour) = color {
        built.set("color", colour.as_str());
    }
    built.set(
        "fontSize",
        font_size.unwrap_or(crate::analysis::DEFAULT_ZONI_FONT_SIZE),
    );
    // A ray or an extended line already runs on by itself: capping it at the newest bar
    // would turn it into a plain trendline, so it is extended only when asked.
    let runs_on = matches!(tool.as_str(), "ray" | "extended" | "horizontal-ray");
    if built.supports_current_bar_extension() {
        match extend_bars {
            Some(0) => {}
            None if runs_on => {}
            wanted => {
                let bars = wanted.unwrap_or(DEFAULT_ZONI_EXTEND_BARS).min(5_000);
                built.set_current_bar_extension(true, bars);
            }
        }
    }
    crate::analysis::apply_drawing_fields(&mut built, item.extras());
    Ok(built)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn item(tool: &str, points: Vec<(f64, f64)>, text: Option<&str>) -> DrawItem {
        DrawItem::Tool {
            tool: tool.into(),
            points,
            text: text.map(str::to_string),
            color: None,
            extend_bars: None,
            font_size: None,
            extras: serde_json::Map::new(),
        }
    }

    #[test]
    fn tool_items_are_checked_before_the_chart() {
        assert!(check_tool_item(&item(
            "channel",
            vec![(1.0, 1.0), (2.0, 2.0), (3.0, 1.5)],
            None
        ))
        .is_ok());
        assert!(check_tool_item(&item("channel", vec![(1.0, 1.0), (2.0, 2.0)], None)).is_err());
        assert!(check_tool_item(&item("xabcd", vec![(1.0, 1.0); 5], None)).is_err());
        assert!(
            check_tool_item(&item("long-position", vec![(1.0, 1.0), (2.0, 2.0)], None)).is_err()
        );
        assert!(check_tool_item(&item("measure", vec![(1.0, 1.0), (2.0, 2.0)], None)).is_err());
        assert!(check_tool_item(&item("nonsense", vec![(1.0, 1.0)], None)).is_err());
        assert!(check_tool_item(&item("note", vec![(1.0, 1.0)], None)).is_err());
        assert!(check_tool_item(&item("note", vec![(1.0, 1.0)], Some("Hi"))).is_ok());
        assert!(check_tool_item(&item("path", vec![(1.0, 1.0)], None)).is_err());
        assert!(check_tool_item(&item("path", vec![(1.0, 1.0), (2.0, f64::NAN)], None)).is_err());
    }

    #[test]
    fn the_catalogue_lists_every_drawable_tool_once() {
        let all = catalogue();
        let tools = all["tools"].as_array().unwrap();
        assert!(tools.len() > 60);
        assert!(tools
            .iter()
            .all(|one| one["tool"] != "measure" && one["tool"] != "long-position"));
        assert!(tools
            .iter()
            .all(|one| usable(one["tool"].as_str().unwrap()).is_ok()));
    }
}
