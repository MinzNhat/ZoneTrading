//! The options of the later tools: what each one begins with, what is stored over it, and how
//! drawings from before there were options look. The shape and the settings read the same values.
use super::{faded, read_colour, shape::Pen, Colour, Dash, Drawing};
use serde_json::{json, Map, Value};

const GREY: &str = "#787b86";
const RED: &str = "#f23645";
const BLUE: &str = "#2962ff";
const YELLOW: &str = "#f0b90b";
const MIDDLE: Colour = [0.47, 0.48, 0.53, 1.0];
const MOST_LEVELS: usize = 32;

/// One level that is switched on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rung {
    pub value: f64,
    pub colour: Colour,
}

#[derive(Clone, Debug)]
pub struct Options {
    all: Map<String, Value>,
    /// How strong the drawing as a whole is.
    opacity: f64,
}

type Steps = [(f64, &'static str, bool)];

const GANN_BOX: &Steps = &[
    (0.0, RED, true),
    (0.25, "#ff9800", true),
    (0.382, "#4caf50", true),
    (0.5, "#089981", true),
    (0.618, "#00bcd4", true),
    (0.75, BLUE, true),
    (1.0, "#9c27b0", true),
];
const GANN_FAN: &Steps = &[
    (0.125, RED, true),
    (0.25, "#ff9800", true),
    (1.0 / 3.0, "#4caf50", true),
    (0.5, "#089981", true),
    (1.0, "#00bcd4", true),
    (2.0, BLUE, true),
    (3.0, "#9c27b0", true),
    (4.0, "#e91e63", true),
    (8.0, GREY, true),
];
const PITCHFORK: &Steps = &[
    (0.25, "#ff9800", false),
    (0.382, "#4caf50", false),
    (0.5, "#089981", false),
    (0.618, "#00bcd4", false),
    (0.75, BLUE, false),
    (1.0, RED, true),
    (1.5, "#9c27b0", false),
    (1.75, "#e91e63", false),
    (2.0, GREY, false),
];
const CHANNEL: &Steps = &[
    (0.0, GREY, true),
    (0.236, RED, true),
    (0.382, "#ff9800", true),
    (0.5, "#4caf50", true),
    (0.618, "#089981", true),
    (0.786, "#00bcd4", true),
    (1.0, GREY, true),
    (1.272, "#ff9800", false),
    (1.414, RED, false),
    (1.618, BLUE, true),
    (2.0, "#089981", false),
    (2.272, "#ff9800", false),
    (2.414, "#4caf50", false),
    (2.618, RED, true),
    (3.0, "#9c27b0", false),
    (3.272, "#00bcd4", false),
    (3.414, BLUE, false),
    (3.618, "#9c27b0", true),
    (4.0, "#e91e63", false),
    (4.236, "#e91e63", true),
    (4.272, "#ff9800", false),
    (4.414, RED, false),
    (4.618, "#9c27b0", false),
    (4.764, "#089981", false),
];
const FAN: &Steps = &[
    (0.0, GREY, true),
    (0.25, RED, true),
    (0.382, "#ff9800", true),
    (0.5, "#4caf50", true),
    (0.618, "#089981", true),
    (0.75, "#00bcd4", true),
    (1.0, GREY, true),
];
const CIRCLES: &Steps = &[
    (0.236, RED, true),
    (0.382, "#ff9800", true),
    (0.5, "#4caf50", true),
    (0.618, "#089981", true),
    (0.786, "#00bcd4", true),
    (1.0, GREY, true),
    (1.618, BLUE, true),
    (2.618, RED, true),
    (3.618, "#9c27b0", true),
    (4.236, "#e91e63", true),
];
const ZONES: [f64; 12] = [
    0.0, 1.0, 2.0, 3.0, 5.0, 8.0, 13.0, 21.0, 34.0, 55.0, 89.0, 144.0,
];
const WEDGE: [f64; 6] = [0.236, 0.382, 0.5, 0.618, 0.786, 1.0];
/// The colours in turn before every ratio had its own.
const TURNS: [&str; 11] = [
    GREY, RED, "#ff9800", "#4caf50", "#089981", "#00bcd4", BLUE, "#9c27b0", "#e91e63", GREY, RED,
];

fn level(value: f64, colour: &str, on: bool) -> Value {
    json!({ "value": value, "color": colour, "enabled": on })
}

fn levels(steps: &Steps) -> Value {
    let all = steps.iter();
    all.map(|(value, colour, on)| level(*value, colour, *on))
        .collect()
}

fn in_turn(values: &[f64], from: usize) -> Value {
    let colour = |at: usize| TURNS[(at + from) % TURNS.len()];
    let all = values.iter().enumerate();
    all.map(|(at, value)| level(*value, colour(at), true))
        .collect()
}

fn line(colour: &str, width: f64, style: &str) -> Value {
    json!({ "color": colour, "width": width, "style": style })
}

fn switch(on: bool, colour: &str, width: f64, style: &str) -> Value {
    json!({ "enabled": on, "color": colour, "width": width, "style": style })
}

fn paint(colour: &str, opacity: f64) -> Value {
    json!({ "color": colour, "opacity": opacity })
}

/// `more` goes over `base`.
fn joined(mut base: Value, more: Value) -> Value {
    if let (Some(base), Value::Object(more)) = (base.as_object_mut(), more) {
        base.extend(more);
    }
    base
}

/// The look of the drawing itself, for lines that follow it until they have their own.
struct Own<'a> {
    colour: &'a str,
    width: f64,
    style: &'a str,
}

impl<'a> Own<'a> {
    fn of(drawing: &'a Drawing, fallback: &'a str) -> Self {
        let colour = drawing.word("color");
        let colour = colour.filter(|one| read_colour(one).is_some());
        Self {
            colour: colour.unwrap_or(fallback),
            width: drawing.within("width", 0.5, 0.1, 10.0),
            style: drawing.dash().as_str(),
        }
    }
}

/// Words inside a shape.
fn shape(background: bool) -> Value {
    json!({
        "background": background,
        "textVAlign": "middle",
        "textHAlign": "center",
        "wrap": false,
    })
}

/// The card of a label.
fn card(bordered: bool, colour: &str) -> Value {
    json!({
        "border": switch(bordered, colour, 1.0, "solid"),
        "borderWidth": 1,
        "wrap": false,
        "wrapWidth": 200,
    })
}

fn fib_defaults(kind: &str) -> Option<Value> {
    let trend = |style| switch(true, GREY, 1.0, style);
    let base = json!({
        "levelsLine": line(GREY, 1.0, "solid"),
        "background": true,
        "backgroundColors": "levels",
    });
    let labels = json!({ "showLabels": true, "levelFormat": "values" });
    let more = match kind {
        "fib-channel" => json!({
            "levels": levels(CHANNEL),
            "extendLeft": false,
            "extendRight": false,
            "reverse": false,
            "showLabels": true,
            "showPrices": true,
            "levelFormat": "values",
            "labelsHorizontal": "left",
            "labelsVertical": "middle",
        }),
        "fib-time-zone" => json!({
            "levels": in_turn(&ZONES, 0),
            "trendLine": trend("dashed"),
            "background": false,
            "showLabels": true,
            "labelsHorizontal": "right",
            "labelsVertical": "top",
        }),
        "fib-speed-fan" => json!({
            "priceLevels": levels(FAN),
            "timeLevels": levels(FAN),
            "grid": trend("solid"),
            "reverse": false,
            "leftLabels": true,
            "rightLabels": true,
            "topLabels": true,
            "bottomLabels": true,
            "levelFormat": "values",
        }),
        "fib-circles" => joined(
            labels,
            json!({ "levels": levels(CIRCLES), "trendLine": trend("dashed") }),
        ),
        "fib-arcs" => joined(
            labels,
            json!({
                "levels": levels(CIRCLES),
                "trendLine": trend("dashed"),
                "fullCircles": false,
            }),
        ),
        "fib-wedge" => joined(
            labels,
            json!({ "levels": in_turn(&WEDGE, 1), "trendLine": trend("solid") }),
        ),
        "fib-spiral" => {
            return Some(json!({ "counterClockwise": false, "trendLine": trend("dashed") }));
        }
        _ => return None,
    };
    Some(joined(base, more))
}

/// Fibonacci tools looked different before they had options; those drawings keep that look.
fn fib_before(kind: &str, drawing: &Drawing) -> Value {
    let own = Own::of(drawing, GREY);
    let lines = line(GREY, 1.0, own.style);
    let trend = switch(true, own.colour, 1.0, "dashed");
    match kind {
        "fib-channel" => {
            let time = |key| drawing.number(key).unwrap_or_default();
            let back = time("time2") < time("time");
            json!({
                "levels": in_turn(&[0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0, 1.618], 0),
                "levelsLine": lines,
                "extendLeft": back,
                "extendRight": !back,
                "showPrices": false,
                "backgroundColors": "single",
            })
        }
        "fib-time-zone" => json!({ "levelsLine": lines, "trendLine": trend }),
        "fib-speed-fan" => {
            let steps = in_turn(&[0.25, 0.382, 0.5, 0.618, 0.75, 1.0], 1);
            json!({
                "priceLevels": steps,
                "timeLevels": steps,
                "levelsLine": lines,
                "grid": switch(false, own.colour, 1.0, "dotted"),
                "leftLabels": false,
                "topLabels": false,
                "bottomLabels": false,
                "backgroundColors": "single",
            })
        }
        "fib-circles" => json!({
            "levels": in_turn(&[0.236, 0.382, 0.5, 0.618, 1.0, 1.618, 2.618], 1),
            "levelsLine": lines,
            "trendLine": trend,
            "background": false,
        }),
        "fib-arcs" => json!({
            "levels": in_turn(&[0.382, 0.5, 0.618, 1.0, 1.618], 1),
            "levelsLine": lines,
            "trendLine": trend,
            "background": false,
        }),
        "fib-spiral" => json!({ "trendLine": trend }),
        "fib-wedge" => json!({
            "levelsLine": lines,
            "trendLine": switch(true, own.colour, own.width, own.style),
            "backgroundColors": "single",
        }),
        _ => Value::Null,
    }
}

fn profile_defaults(drawing: &Drawing) -> Value {
    let own = drawing.word("color").unwrap_or(BLUE);
    let fill = drawing.word("fillColor");
    let up = fill.unwrap_or(own);
    let down = fill.filter(|one| *one != own).unwrap_or(YELLOW);
    let strength = drawing.within("fillOpacity", 0.4, 0.0, 1.0);
    let outside = (strength * 450.0).round() / 1000.0;
    json!({
        "rowsLayout": "number-of-rows",
        "rowSize": 24,
        "volume": "up-down",
        "valueAreaVolume": 70,
        "resolution": "chart",
        "extendPocRight": false,
        "extendValueAreaRight": false,
        "showHistogram": true,
        "upColor": paint(up, outside),
        "downColor": paint(down, outside),
        "valueAreaUpColor": paint(up, strength),
        "valueAreaDownColor": paint(down, strength),
        "placement": "left",
        "widthPercent": 30,
        "showValues": false,
        "poc": switch(true, RED, 1.5, drawing.dash().as_str()),
        "pocLabel": true,
        "developingPoc": switch(false, RED, 1.0, "solid"),
        "showValueArea": true,
        "vah": switch(false, BLUE, 1.0, "solid"),
        "val": switch(false, BLUE, 1.0, "solid"),
        "developingValueArea": switch(false, BLUE, 1.0, "dashed"),
    })
}

fn pitchfork_defaults(drawing: &Drawing, variant: &str) -> Value {
    let own = Own::of(drawing, RED);
    let mut steps = levels(PITCHFORK);
    for one in steps.as_array_mut().into_iter().flatten() {
        if one["value"] == 1.0 {
            one["color"] = own.colour.into();
        }
    }
    json!({
        "variant": variant,
        "median": switch(true, own.colour, own.width, own.style),
        "extendLines": true,
        "extendBackward": false,
        "background": true,
        "levels": steps,
    })
}

/// What a drawing of this type reads where nothing is stored; `None` for types without such
/// options.
pub fn defaults(drawing: &Drawing) -> Option<Value> {
    let own = |fallback| Own::of(drawing, fallback);
    let cycles = || {
        let own = own(BLUE);
        json!({ "cycleLine": line(own.colour, 1.0, own.style) })
    };
    Some(match drawing.word("type")? {
        "pitchfork" => pitchfork_defaults(drawing, "andrews"),
        "schiff-pitchfork" => pitchfork_defaults(drawing, "schiff"),
        "modified-schiff-pitchfork" => pitchfork_defaults(drawing, "modified"),
        "inside-pitchfork" => pitchfork_defaults(drawing, "inside"),
        "regression-trend" => {
            let own = own(BLUE);
            json!({
                "source": "close",
                "useUpperDeviation": true,
                "upperDeviation": 2,
                "useLowerDeviation": true,
                "lowerDeviation": 2,
                "baseLine": switch(true, own.colour, own.width, "dashed"),
                "upLine": switch(true, own.colour, own.width, own.style),
                "downLine": switch(true, own.colour, own.width, own.style),
                "extendLeft": false,
                "extendRight": false,
                "background": true,
                "pearsonsR": false,
            })
        }
        "gann-box" => json!({
            "priceLevels": levels(GANN_BOX),
            "timeLevels": levels(GANN_BOX),
            "angles": false,
            "reverse": false,
            "background": true,
            "zoneBackground": false,
            "labelsLeft": true,
            "labelsRight": false,
            "labelsTop": true,
            "labelsBottom": false,
        }),
        "gann-square" => {
            let own = own(GREY).colour;
            let steps = [0.0, 0.25, 0.5, 0.75, 1.0].map(|value| level(value, own, true));
            json!({
                "levels": steps,
                "fans": true,
                "arcs": true,
                "reverse": false,
                "background": true,
                "labels": false,
            })
        }
        "gann-fan" => json!({
            "angles": levels(GANN_FAN),
            "background": false,
            "backgroundOpacity": 10,
            "labels": true,
        }),
        "cyclic-lines" => cycles(),
        "time-cycles" => joined(cycles(), json!({ "baseline": true, "background": true })),
        "circle" | "arc" => shape(true),
        "rotated-rectangle" => joined(
            shape(true),
            json!({
                "middleLine": switch(false, "#9c27b0", 1.0, "dashed"),
                "extendLeft": false,
                "extendRight": false,
            }),
        ),
        "curve" => joined(
            shape(false),
            json!({ "leftEnd": "normal", "rightEnd": "normal", "controlLines": true }),
        ),
        "arrow-marker" => json!({ "textPosition": "tail" }),
        "arrow-mark-up" | "arrow-mark-down" => {
            json!({ "size": "normal", "textPosition": "tail" })
        }
        "flag-mark" | "sticker" => json!({ "size": "normal" }),
        "callout" => card(false, BLUE),
        "comment" => card(true, own(BLUE).colour),
        "price-label" => json!({
            "showPrice": true,
            "border": switch(false, BLUE, 1.0, "solid"),
            "borderWidth": 1,
        }),
        "signpost" => joined(
            card(false, BLUE),
            json!({ "plate": true, "emoji": false, "emojiChar": "📌" }),
        ),
        "bars-pattern" => json!({ "mode": "candles", "mirrored": false, "flipped": false }),
        "anchored-vwap" => {
            let band = |colour| switch(false, colour, 1.0, "solid");
            json!({
                "source": "hlc3",
                "band1": band("#4caf50"),
                "band1Multiplier": 1,
                "band2": band("#ff9800"),
                "band2Multiplier": 2,
                "band3": band("#00897b"),
                "band3Multiplier": 3,
                "fillBands": true,
                "bandFillOpacity": 10,
                "priceLabel": true,
            })
        }
        "fixed-range-volume-profile" | "anchored-volume-profile" => profile_defaults(drawing),
        kind => return fib_defaults(kind),
    })
}

/// The line that has the colour of the drawing, so the colour button changes it too.
pub fn bound(drawing: &Drawing) -> Option<&'static str> {
    Some(match drawing.word("type")? {
        "pitchfork" | "schiff-pitchfork" | "modified-schiff-pitchfork" | "inside-pitchfork" => {
            "median"
        }
        "regression-trend" => "baseLine",
        "cyclic-lines" | "time-cycles" => "cycleLine",
        "fib-time-zone" | "fib-circles" | "fib-arcs" | "fib-wedge" => "trendLine",
        "fib-speed-fan" => "grid",
        _ => return None,
    })
}

/// A stored value over its default; one of another form is left out.
pub fn overlay(base: &mut Value, stored: &Value) {
    match (base, stored) {
        (Value::Object(base), Value::Object(stored)) => base.extend(stored.clone()),
        (base, stored) if std::mem::discriminant(base) == std::mem::discriminant(stored) => {
            *base = stored.clone();
        }
        _ => {}
    }
}

/// A Fibonacci drawing from before it had options.
pub fn is_before(drawing: &Drawing) -> bool {
    let kind = drawing.word("type").unwrap_or_default();
    let stored = drawing.get("toolOptions").and_then(Value::as_object);
    let known = |all: Value| stored.is_some_and(|one| one.keys().any(|key| !all[key].is_null()));
    fib_defaults(kind).is_some_and(|all| !known(all))
}

/// What a new drawing stores at once, so that it does not look as those from before.
pub fn fresh(drawing: &Drawing) -> Option<Value> {
    fib_defaults(drawing.word("type")?)
}

/// Every option of a drawing with its value now.
pub fn read(drawing: &Drawing) -> Map<String, Value> {
    let Some(Value::Object(mut all)) = defaults(drawing) else {
        return Map::new();
    };
    let kind = drawing.word("type").unwrap_or_default();
    let stored = drawing.get("toolOptions").and_then(Value::as_object);
    for (key, value) in stored.into_iter().flatten() {
        if let Some(base) = all.get_mut(key) {
            overlay(base, value);
        }
    }
    if is_before(drawing) {
        if let Value::Object(before) = fib_before(kind, drawing) {
            all.extend(before);
        }
    }
    let colour = drawing.word("color");
    let colour = colour.filter(|one| read_colour(one).is_some());
    if let (Some(key), Some(colour)) = (bound(drawing), colour) {
        all[key]["color"] = colour.into();
    }
    all
}

impl Options {
    pub fn of(drawing: &Drawing) -> Self {
        Self {
            all: read(drawing),
            opacity: drawing.opacity(),
        }
    }

    pub fn flag(&self, key: &str) -> bool {
        self.all.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn word(&self, key: &str) -> &str {
        let word = self.all.get(key).and_then(Value::as_str);
        word.unwrap_or_default()
    }

    pub fn number(&self, key: &str, least: f64, most: f64) -> f64 {
        let value = self.all.get(key).and_then(Value::as_f64);
        value.unwrap_or(least).clamp(least, most)
    }

    pub fn colour(&self, key: &str) -> Colour {
        let Some(value) = self.all.get(key) else {
            return [0.0; 4];
        };
        let colour = value["color"].as_str().and_then(read_colour);
        let strength = value["opacity"].as_f64().unwrap_or(1.0);
        faded(colour.unwrap_or(MIDDLE), strength * self.opacity)
    }

    pub fn line(&self, key: &str) -> Pen {
        let value = self.all.get(key).unwrap_or(&Value::Null);
        Pen {
            colour: self.colour(key),
            width: value["width"].as_f64().unwrap_or(0.5).clamp(0.1, 10.0),
            dash: Dash::of(value["style"].as_str()).unwrap_or_default(),
        }
    }

    /// A line that can be switched off.
    pub fn switched(&self, key: &str) -> Option<Pen> {
        let on = self.all.get(key)?["enabled"].as_bool()?;
        on.then(|| self.line(key))
    }

    /// The levels that are switched on.
    pub fn rungs(&self, key: &str) -> Vec<Rung> {
        let all = self.all.get(key).and_then(Value::as_array);
        let all = all.into_iter().flatten().take(MOST_LEVELS);
        all.filter(|one| one["enabled"].as_bool().unwrap_or(true))
            .filter_map(|one| {
                let colour = one["color"].as_str().and_then(read_colour);
                Some(Rung {
                    value: one["value"].as_f64().filter(|one| one.is_finite())?,
                    colour: faded(colour.unwrap_or(MIDDLE), self.opacity),
                })
            })
            .collect()
    }
}

/// From the lowest to the highest, for the bands between them.
pub fn rising(rungs: &[Rung]) -> Vec<Rung> {
    let mut all = rungs.to_vec();
    all.sort_by(|one, other| one.value.total_cmp(&other.value));
    all
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn drawing(value: Value) -> Drawing {
        Drawing::read(&value).unwrap()
    }

    #[test]
    fn stored_options_go_over_the_defaults() {
        let one = drawing(json!({
            "id": "a",
            "type": "pitchfork",
            "color": "#112233",
            "toolOptions": { "median": { "width": 3 }, "extendLines": false, "background": "no" },
        }));
        let options = Options::of(&one);
        let median = options.switched("median").unwrap();
        assert_eq!(median.width, 3.0);
        assert_eq!(Some(median.colour), read_colour("#112233"));
        assert!(!options.flag("extendLines"));
        assert!(options.flag("background"));
        assert_eq!(options.rungs("levels").len(), 1);
    }

    #[test]
    fn an_older_fibonacci_drawing_keeps_its_look() {
        let old = drawing(json!({ "id": "a", "type": "fib-circles", "color": "#112233" }));
        assert!(!Options::of(&old).flag("background"));
        assert_eq!(Options::of(&old).rungs("levels").len(), 7);
        let new = drawing(json!({
            "id": "a",
            "type": "fib-circles",
            "toolOptions": fib_defaults("fib-circles").unwrap(),
        }));
        assert!(Options::of(&new).flag("background"));
        assert_eq!(Options::of(&new).rungs("levels").len(), 10);
    }
}
