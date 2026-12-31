//! What a person can set for a drawing: the rows of its settings with their values now, and how a
//! changed value is stored. A row names its values by their path in the saved drawing, so what it
//! shows is what the shape reads.
mod defaults;
mod levels;
mod rows;
mod schema;

pub use levels::{add_level, drop_level, level_lists, level_of};

use crate::drawings::{
    build::set_path, fibonacci, number, options, position, position_levels, shape::path_of,
    write_colour, Drawing, Kind,
};
pub use crate::setting_rows::{Held, Part, Row};
use rows::{is_part, limits, rows_of, value_of};
use schema::{levels, style, words};
use serde_json::{json, Value};

/// A page of a drawing's settings dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// Line, fill and colours.
    #[default]
    Style,
    /// Levels of a Fibonacci or similar tool.
    Levels,
    /// Text and its look.
    Text,
    /// Times and prices of its points.
    Coordinates,
    /// Intervals it is shown on.
    Visibility,
    /// The looks that come with the app, each with a line on what it is for.
    Templates,
}

/// Whether it is seen at all, and whether on every interval; not fields of the drawing.
const SHOWN: &str = "showDrawing";
/// Value of the visibility field that shows a drawing on every interval.
pub const EVERYWHERE: &str = "everywhere";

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

/// The rows of one page of the settings dialog of this drawing.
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
        Held::Number { value, .. }
            if is_part(path) && path.rsplit('/').next() != Some("percent") =>
        {
            number(value / 100.0)
        }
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
    if path == "positionSettings/beTarget/price" {
        position_levels::move_be_target(drawing, price);
        return true;
    }
    if let Some(rest) = path.strip_prefix("positionSettings/targets/") {
        if let Some((idx, "price")) = rest.split_once('/') {
            if let Ok(index) = idx.parse::<usize>() {
                position_levels::move_partial_target(drawing, index, price);
                return true;
            }
        }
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
    if path.starts_with("positionSettings/beTarget/")
        && drawing.get("positionSettings/beTarget").is_none()
    {
        let base = position_levels::default_be_json(drawing);
        drawing.set_in("positionSettings", "beTarget", base);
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
