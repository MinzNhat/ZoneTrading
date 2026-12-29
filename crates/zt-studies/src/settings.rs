//! What a person can set for an indicator, as rows with their values now.
use super::{Indicator, Input, Setting};
use serde_json::{Map, Value};
use zt_core::{
    drawings::settings::stored,
    setting_rows::{Held, Part, Row},
};

/// A page of an indicator's settings dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// The inputs of one group, by the name the dictionaries know it.
    Inputs(&'static str),
    /// Colour and line width.
    Look,
    /// Intervals it is shown on.
    #[default]
    Visibility,
}

const SHOWN: &str = "showIndicator";
/// The page of a Pine script's inputs.
pub const PINE_GROUP: &str = "inputs";
const SOURCES: &[&str] = &[
    "open", "high", "low", "close", "hl2", "hlc3", "ohlc4", "hlcc4", "volume",
];

/// The intervals offered for `input.timeframe`; empty is the chart's own.
const TIMEFRAMES: &[&str] = &[
    "", "1", "3", "5", "15", "30", "45", "60", "120", "180", "240", "D", "W", "M",
];

/// A value as a list shows it: whole numbers without a point.
fn word_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", f as i64),
            Some(f) => f.to_string(),
            None => n.to_string(),
        },
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// The inputs a script declared, with the titles it gave them.
fn pine_rows(one: &Indicator) -> Vec<Row> {
    let values = one.pine_values();
    let mut last_group: Option<String> = None;
    let mut all = Vec::new();
    for spec in one.pine_inputs() {
        let text = |key: &str| {
            spec.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        let (id, kind, title) = (text("id"), text("kind"), text("title"));
        let value = values.get(&id).cloned().unwrap_or(Value::Null);
        let usual = spec.get("defval").cloned().unwrap_or(Value::Null);
        let value = if value.is_null() { usual } else { value };
        let bound = |key: &str, other: f64| spec.get(key).and_then(Value::as_f64).unwrap_or(other);
        let options: Vec<&Value> = spec
            .get("options")
            .and_then(Value::as_array)
            .map(|all| all.iter().collect())
            .unwrap_or_default();
        let held = match kind.as_str() {
            _ if !options.is_empty() => {
                let numbers = options.iter().all(|one| one.is_number());
                Held::Options {
                    now: word_of(&value),
                    all: options.iter().map(|one| word_of(one)).collect(),
                    numbers,
                }
            }
            "time" => Held::Time(value.as_f64().unwrap_or(0.0) as i64),
            "timeframe" => {
                let now = word_of(&value);
                let mut all: Vec<String> = TIMEFRAMES.iter().map(|one| one.to_string()).collect();
                if !all.contains(&now) {
                    all.push(now.clone());
                }
                Held::Options {
                    now,
                    all,
                    numbers: false,
                }
            }
            "int" | "float" | "price" => number(
                value.as_f64().unwrap_or(0.0),
                bound("min", -1e12),
                bound("max", 1e12),
            ),
            "bool" => Held::Switch(value.as_bool().unwrap_or(false)),
            "color" => Held::Colour(
                value
                    .as_str()
                    .and_then(zt_core::drawings::read_colour)
                    .unwrap_or([0.16, 0.38, 1.0, 1.0]),
            ),
            "source" => Held::Choice {
                now: value.as_str().unwrap_or("close").to_string(),
                all: SOURCES,
            },
            _ => Held::Words(match &value {
                Value::String(text) => text.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            }),
        };
        let mut row = row("pineInput", format!("inputs/{id}"), held);
        row.title = Some(if title.is_empty() { id.clone() } else { title });
        let group = text("group");
        if !group.is_empty() && last_group.as_deref() != Some(group.as_str()) {
            row.heading = None;
            row.title = row.title.map(|title| format!("{group} · {title}"));
            last_group = Some(group);
        }
        all.push(row);
    }
    all
}
pub use zt_core::drawings::settings::EVERYWHERE;

/// The pages of the settings dialog of this indicator.
pub fn pages(one: &Indicator) -> Vec<Page> {
    let Some(definition) = one.definition() else {
        return vec![Page::Visibility];
    };
    let mut all: Vec<Page> = Vec::new();
    if definition.kind == super::Kind::Pine && !one.pine_inputs().is_empty() {
        all.push(Page::Inputs(PINE_GROUP));
    }
    for input in definition.inputs {
        if !all.contains(&Page::Inputs(input.group)) {
            all.push(Page::Inputs(input.group));
        }
    }
    if definition.has_look() {
        all.push(Page::Look);
    }
    all.push(Page::Visibility);
    all
}

fn row(name: &'static str, path: String, held: Held) -> Row {
    Row {
        heading: None,
        name,
        index: None,
        title: None,
        parts: vec![Part { path, held }],
    }
}

fn number(value: f64, least: f64, most: f64) -> Held {
    Held::Number {
        value,
        least,
        most,
        percent: false,
    }
}

fn input_row(one: &Indicator, input: &Input) -> Row {
    let held = match input.setting {
        Setting::Number { least, most, .. } => number(one.number(input.key), least, most),
        Setting::Switch(_) => Held::Switch(one.flag(input.key)),
        Setting::Choice { all, .. } => Held::Choice {
            now: one.word(input.key).to_string(),
            all,
        },
        Setting::Colour(_) => Held::Colour(one.ink(input.key)),
        Setting::Words(_) => Held::Words(one.word(input.key).to_string()),
    };
    row(input.label, format!("inputs/{}", input.key), held)
}

/// The rows of one page of the settings dialog.
pub fn rows(one: &Indicator, page: Page) -> Vec<Row> {
    match page {
        Page::Inputs(PINE_GROUP) => pine_rows(one),
        Page::Inputs(group) => {
            let inputs = one.definition().map_or(&[][..], |one| one.inputs);
            let inputs = inputs.iter().filter(|input| input.group == group);
            let mut last = None;
            let mut all = Vec::new();
            for input in inputs {
                let mut row = input_row(one, input);
                // ICT inputs stand under the sections of the old settings.
                let section = super::market::ict::section(input.key);
                if section.is_some() && section != last {
                    row.heading = section;
                    last = section;
                }
                all.push(row);
            }
            all
        }
        Page::Look => vec![
            row("color", "style/color".into(), Held::Colour(one.colour(0))),
            row(
                "lineWidth",
                "style/lineWidth".into(),
                number(one.width(), 1.0, 4.0),
            ),
        ],
        Page::Visibility => vec![
            row(SHOWN, SHOWN.into(), Held::Switch(one.is_enabled())),
            row(
                EVERYWHERE,
                EVERYWHERE.into(),
                Held::Switch(one.timeframes().is_none()),
            ),
        ],
    }
}

/// Puts a value where its row says. `interval` is that of the chart: it stays when an indicator
/// is no longer shown on every one.
pub fn put(one: &mut Indicator, path: &str, held: &Held, interval: &str) {
    match (path, held) {
        (SHOWN, Held::Switch(on)) => one.enable(*on),
        (EVERYWHERE, Held::Switch(true)) => one.show_on(None),
        (EVERYWHERE, _) => one.show_on(Some(vec![interval])),
        _ => {
            if let Some((group, key)) = path.split_once('/') {
                one.put(group, key, stored(key, held));
            }
        }
    }
}

/// The open page as a new indicator has it.
pub fn reset(one: &mut Indicator, page: Page) {
    if page == Page::Visibility {
        one.enable(true);
        return one.show_on(None);
    }
    let inputs = one.definition().map_or(&[][..], |one| one.inputs);
    for input in inputs {
        let group = Page::Inputs(input.group);
        if page == group || page == Page::Look {
            one.put("inputs", input.key, input.usual());
        }
    }
    if page == Page::Look || one.definition().is_some_and(|one| !one.has_look()) {
        one.0.insert("style".into(), Value::Object(Map::new()));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::{definition, PARAMETERS};
    use zt_core::layout::Ids;

    #[test]
    fn what_is_typed_is_used_and_can_be_undone() {
        let mut one = Indicator::new(definition("builtin.ema").unwrap(), &mut Ids::new(1));
        let fresh = one.clone();
        let mut held = rows(&one, Page::Inputs(PARAMETERS))[0].parts[0]
            .held
            .clone();
        if let Held::Number { value, .. } = &mut held {
            *value = 21.0;
        }
        put(&mut one, "inputs/period", &held, "M5");
        assert_eq!(one.number("period"), 21.0);
        assert_eq!(one.label("EMA"), "EMA 21");
        put(
            &mut one,
            "style/color",
            &Held::Colour([1.0, 0.0, 0.0, 1.0]),
            "M5",
        );
        put(&mut one, EVERYWHERE, &Held::Switch(false), "M5");
        assert_eq!(one.timeframes(), Some(vec!["M5"]));
        reset(&mut one, Page::Inputs(PARAMETERS));
        reset(&mut one, Page::Look);
        reset(&mut one, Page::Visibility);
        assert_eq!(one, fresh);
    }

    #[test]
    fn an_indicator_without_inputs_has_no_page_for_them() {
        let one = Indicator::new(definition("builtin.vwap").unwrap(), &mut Ids::new(1));
        assert_eq!(pages(&one), [Page::Look, Page::Visibility]);
    }
}
