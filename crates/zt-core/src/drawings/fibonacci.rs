//! The levels of a Fibonacci drawing with what each one says and looks like.
use super::{
    faded,
    geometry::{pt, Zone},
    plane::Plane,
    read_colour,
    shape::{Align, Builder, Grip, Label, Pen, TimeKey},
    Colour, Dash, Drawing, Kind,
};
use serde_json::{json, Value};

const RETRACEMENT: [f64; 7] = [0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0];
const EXTENSION: [f64; 5] = [0.0, 0.618, 1.0, 1.618, 2.618];
const COLOURS: [&str; 7] = [
    "#e91e63", "#ff5722", "#ff9800", "#ffc107", "#4caf50", "#2196f3", "#9c27b0",
];
const MOST_LEVELS: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fill {
    Solid,
    Gradient,
    Alternating,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    Left,
    Center,
    Right,
    OutsideLeft,
    OutsideRight,
}

/// One level on the plot.
#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub price: f64,
    pub y: f64,
    pub colour: Colour,
    pub line: bool,
    pub width: f64,
    pub dash: Dash,
    /// Empty for none.
    pub label: String,
    pub label_colour: Colour,
    pub size: f64,
    /// The band to the next level: its two colours.
    pub fill: Option<(Colour, Colour)>,
}

/// The options of one drawing, read once.
pub struct Fib<'a> {
    drawing: &'a Drawing,
    pub lines: bool,
    pub trend: Option<(Colour, f64, Dash)>,
    pub beside: Beside,
    /// Above, at or below the line: 0, 0.5, 1.
    pub height: f64,
    pub shift: (f64, f64),
    pub padding: f64,
    pub avoid: bool,
    pub bold: bool,
    pub ground: Option<Colour>,
}

fn key(name: &str) -> String {
    format!("fibSettings/{name}")
}

/// The stored levels, or those a drawing without any begins with.
pub fn stored(drawing: &Drawing) -> Vec<Value> {
    let own = drawing.get("fibSettings/levels");
    if let Some(own) = own.and_then(Value::as_array) {
        return own.iter().take(MOST_LEVELS).cloned().collect();
    }
    let older = drawing.get("fibLevels").and_then(Value::as_array);
    let older: Vec<f64> = older
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .take(MOST_LEVELS)
        .collect();
    let values = match drawing.kind() {
        _ if !older.is_empty() => &older[..],
        Kind::Extension => &EXTENSION,
        _ => &RETRACEMENT,
    };
    let level = |(at, value): (usize, &f64)| {
        let colour = COLOURS[at % COLOURS.len()];
        json!({ "value": value, "color": colour, "colorMode": "palette" })
    };
    values.iter().enumerate().map(level).collect()
}

impl<'a> Fib<'a> {
    pub fn of(drawing: &'a Drawing) -> Self {
        let flag = |name: &str, fallback| drawing.flag(&key(name), fallback);
        let within =
            |name: &str, fallback, least, most| drawing.within(&key(name), fallback, least, most);
        let word = |name: &str| drawing.word(&key(name));
        let colour = |name: &str| drawing.colour(&key(name));
        let trend = flag("showTrendLine", true).then(|| {
            let ink = colour("trendColor").unwrap_or(drawing.ink());
            let dash = Dash::of(word("trendStyle")).unwrap_or(Dash::Dashed);
            let ink = faded(ink, within("trendOpacity", 1.0, 0.0, 1.0));
            (ink, within("trendWidth", 0.5, 0.1, 10.0), dash)
        });
        let ground = colour("labelBackgroundColor").unwrap_or([0.075, 0.09, 0.133, 1.0]);
        let ground = faded(ground, within("labelBackgroundOpacity", 0.85, 0.0, 1.0));
        Self {
            drawing,
            lines: flag("showLines", true),
            trend: trend.filter(|one| one.0[3] > 0.0),
            beside: match word("labelHorizontal") {
                Some("left") => Beside::Left,
                Some("center") => Beside::Center,
                Some("right") => Beside::Right,
                Some("outside-right") => Beside::OutsideRight,
                _ => Beside::OutsideLeft,
            },
            height: match word("labelVertical") {
                Some("above") => 0.0,
                Some("below") => 1.0,
                _ => 0.5,
            },
            shift: (
                within("labelOffsetX", 0.0, -500.0, 500.0),
                within("labelOffsetY", 0.0, -500.0, 500.0),
            ),
            padding: within("labelPadding", 6.0, 0.0, 40.0),
            avoid: flag("avoidLabelOverlap", true),
            bold: flag("bold", false),
            ground: flag("labelBackground", false).then_some(ground),
        }
    }

    /// 0 lies at the second point and 1 at the first; after a third one it counts from there.
    pub fn price(&self, value: f64, offset: f64) -> Option<f64> {
        let reverse = self.drawing.flag(&key("reverse"), false);
        let logarithmic = self.drawing.word(&key("scale")) == Some("log");
        let shown = |name| self.drawing.number(name).map(|price| price + offset);
        let (first, second) = (shown("price")?, shown("price2")?);
        let third = match self.drawing.kind() {
            Kind::Extension => shown("price3"),
            _ => None,
        };
        let (from, way, ratio) = match third {
            Some(third) => (third, (first, second), if reverse { -value } else { value }),
            None => {
                let ratio = if reverse { 1.0 - value } else { value };
                (second, (second, first), ratio)
            }
        };
        if ratio == 0.0 {
            return Some(from - offset);
        }
        let price = if logarithmic {
            if from <= 0.0 || way.0 <= 0.0 || way.1 <= 0.0 {
                return None;
            }
            (from.ln() + (way.1.ln() - way.0.ln()) * ratio).exp()
        } else {
            from + (way.1 - way.0) * ratio
        };
        price.is_finite().then_some(price - offset)
    }

    fn label(&self, level: &Value, value: f64, price: f64, plane: &Plane<'_>) -> String {
        let flag = |name: &str| self.drawing.flag(&key(name), true);
        let digits = self.drawing.within(&key("ratioPrecision"), 3.0, 0.0, 10.0) as usize;
        let short = |value: f64| {
            let text = format!("{value:.digits$}");
            match text.contains('.') {
                true => text.trim_end_matches('0').trim_end_matches('.').to_string(),
                false => text,
            }
        };
        let seen = |shown: bool, text: String| if shown { text } else { String::new() };
        let values = flag("showValues");
        let ratio = seen(values, short(value));
        let percent = seen(values, format!("{}%", short(value * 100.0)));
        let decimals = self.drawing.number(&key("pricePrecision"));
        let price = match decimals.filter(|one| *one >= 0.0) {
            Some(decimals) => format!("{:.*}", decimals.min(12.0) as usize, price + plane.offset),
            None => plane.price_text(price),
        };
        let price = seen(flag("showPrices"), price);
        let text = level.get("text").and_then(Value::as_str);
        let text = seen(flag("showText"), text.unwrap_or_default().to_string());
        let format = self.drawing.word(&key("labelFormat")).unwrap_or_default();
        if !format.is_empty() {
            return format
                .replace("{ratio}", &ratio)
                .replace("{percent}", &percent)
                .replace("{price}", &price)
                .replace("{text}", &text)
                .trim()
                .to_string();
        }
        let value = match self.drawing.word(&key("valueFormat")) {
            Some("percent") => percent,
            _ => ratio,
        };
        let stacked = self.drawing.word(&key("labelLayout")) == Some("stacked");
        let parts = if stacked {
            vec![value, price, text]
        } else {
            let price = match (value.is_empty(), price.is_empty()) {
                (false, false) => format!(" ({price})"),
                _ => price,
            };
            vec![value + &price, text]
        };
        let parts: Vec<String> = parts.into_iter().filter(|one| !one.is_empty()).collect();
        parts.join(if stacked { "\n" } else { " · " })
    }

    /// The shown levels from the smallest to the largest.
    pub fn levels(&self, plane: &Plane<'_>) -> Vec<Level> {
        let flag = |name: &str, fallback| self.drawing.flag(&key(name), fallback);
        let single = flag("singleColor", false);
        let style = |word: Option<&str>| match word {
            Some("gradient") => Fill::Gradient,
            Some("alternating") => Fill::Alternating,
            _ => Fill::Solid,
        };
        let common_style = style(self.drawing.word(&key("fillStyle")));
        let common_fill = self.drawing.within(&key("fillOpacity"), 0.08, 0.0, 1.0);
        let size = self.drawing.within(&key("fontSize"), 8.0, 6.0, 48.0);
        let shown = |one: &Value, name: &str| one.get(name) != Some(&Value::Bool(false));
        let number = |one: &Value, name: &str| one.get(name).and_then(Value::as_f64);
        let colour = |one: &Value, name: &str| read_colour(one.get(name)?.as_str()?);
        // What each one is worth, where it lies and how it is stored.
        let mut stored: Vec<(f64, f64, Value)> = stored(self.drawing)
            .into_iter()
            .filter(|one| shown(one, "enabled"))
            .filter_map(|one| {
                let value = number(&one, "value")?;
                Some((value, self.price(value, plane.offset)?, one))
            })
            .collect();
        stored.sort_by(|one, other| one.0.total_cmp(&other.0));
        let mut levels: Vec<Level> = stored
            .iter()
            .map(|(value, price, one)| {
                let mode = one.get("colorMode").and_then(Value::as_str);
                let plain = mode == Some("inherit") || mode == Some("palette") && single;
                let own = colour(one, "color").filter(|_| !plain);
                let ink = own.unwrap_or(self.drawing.ink());
                let label = match flag("showLabels", true) && shown(one, "labelVisible") {
                    true => self.label(one, *value, *price, plane),
                    false => String::new(),
                };
                let opacity = number(one, "opacity").unwrap_or(self.drawing.opacity());
                let text = colour(one, "textColor").or(self.drawing.colour("textColor"));
                let dash = Dash::of(one.get("lineStyle").and_then(Value::as_str));
                let width = number(one, "width").unwrap_or(self.drawing.width(0.5));
                Level {
                    price: *price,
                    y: plane.y_of(*price),
                    colour: faded(ink, opacity),
                    line: self.lines && shown(one, "lineVisible"),
                    width: width.clamp(0.1, 10.0),
                    dash: dash.unwrap_or(self.drawing.dash()),
                    label,
                    label_colour: text.unwrap_or(ink),
                    size: number(one, "fontSize").unwrap_or(size).clamp(6.0, 48.0),
                    fill: None,
                }
            })
            .collect();
        for at in 0..levels.len().saturating_sub(1) {
            let one = &stored[at].2;
            let kind = match one.get("fillStyle").and_then(Value::as_str) {
                None => common_style,
                own => style(own),
            };
            let strength = number(one, "fillOpacity").unwrap_or(common_fill);
            let left_out = kind == Fill::Alternating && at % 2 == 1;
            if !flag("showFills", true) || !shown(one, "fillVisible") || strength <= 0.0 || left_out
            {
                continue;
            }
            let first = colour(one, "fillColor").unwrap_or(levels[at + 1].colour);
            let last = match kind {
                Fill::Gradient => colour(one, "fillColor2").unwrap_or(levels[at].colour),
                _ => first,
            };
            levels[at].fill = Some((faded(first, strength), faded(last, strength)));
        }
        levels
    }
}

/// The levels between the points the drawing spans, with bands, lines and what they say.
pub fn draw(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = (b.anchor(TimeKey::First)?, b.anchor(TimeKey::Second)?);
    // While the second point is being placed the preview fills the third with the pointer,
    // on top of the second: that is no third point yet.
    let third = match b.drawing.kind() {
        Kind::Extension => b
            .anchor(TimeKey::Third)
            .filter(|third| (third.x - to.x).abs() > 0.5 || (third.y - to.y).abs() > 0.5),
        _ => None,
    };
    let fib = Fib::of(b.drawing);
    if b.drawing.kind() == Kind::Extension && third.is_none() {
        // While the second point is being placed only the trend shows; the levels come
        // once the third point is being looked for.
        if let Some((colour, width, dash)) = fib.trend {
            let pen = Pen {
                colour,
                width,
                dash,
            };
            b.trace(&[from, to], pen, true);
        }
        // The points placed so far keep their knobs, as on every other tool.
        for (key, at) in [(TimeKey::First, from), (TimeKey::Second, to)] {
            b.knob(Grip::Point(Some(key), Some(key.price())), at);
        }
        return Some(());
    }
    let levels = fib.levels(b.plane);
    let (one, other) = third.map_or((from, to), |third| (to, third));
    let reach = b.drawing.reach();
    let mut left = one.x.min(other.x);
    let mut right = one.x.max(other.x);
    if let Some(bars) = reach.ahead {
        right = b.plane.ahead(bars).max(left + 1.0);
    } else if reach.right {
        right = right.max(b.width());
    }
    if reach.left {
        left = left.min(0.0);
    }
    let across = b.drawing.word(&key("gradientDirection")) == Some("horizontal");
    for pair in levels.windows(2) {
        let Some((first, last)) = pair[0].fill else {
            continue;
        };
        let zone = Zone::around(pt(left, pair[0].y), pt(right, pair[1].y));
        // The gradient runs from the first level to the next one, up or down.
        let colours = match across || pair[0].y <= pair[1].y {
            true => (last, first),
            false => (first, last),
        };
        b.band(zone, colours, across);
        b.area(zone);
    }
    // Reaching the newest candle, the right knob sits where the levels end, as on a position:
    // pulled sideways it sets how many bars they go on.
    let right_key = match (reach.ahead, third.is_some()) {
        (None, _) => None,
        (Some(_), true) if other.x >= one.x => Some(TimeKey::Third),
        (Some(_), true) => Some(TimeKey::Second),
        (Some(_), false) if to.x >= from.x => Some(TimeKey::Second),
        (Some(_), false) => Some(TimeKey::First),
    };
    let moved = |key: TimeKey, at: super::Pt| match right_key == Some(key) {
        true => pt(right, at.y),
        false => at,
    };
    if let Some((colour, width, dash)) = fib.trend {
        let pen = Pen {
            colour,
            width,
            dash,
        };
        // The diagonal follows the knob that moved with the levels.
        let (a, c) = (moved(TimeKey::First, from), moved(TimeKey::Second, to));
        b.trace(&[a, c], pen, true);
        if let Some(third) = third {
            b.trace(&[c, moved(TimeKey::Third, third)], pen, true);
        }
    }
    let mut taken: Vec<Zone> = Vec::new();
    for level in &levels {
        let (beside, x) = match fib.beside {
            Beside::Left => (Align::Start, left + fib.padding),
            Beside::Center => (Align::Middle, (left + right) * 0.5),
            Beside::Right => (Align::End, right - fib.padding),
            Beside::OutsideLeft => (Align::End, left - fib.padding),
            Beside::OutsideRight => (Align::Start, right + fib.padding),
        };
        let mut gap = None;
        if !level.label.is_empty() {
            let above = match fib.height {
                height if height < 0.5 => (Align::End, -2.0),
                height if height > 0.5 => (Align::Start, 2.0),
                _ => (Align::Middle, 0.0),
            };
            let lines = level.label.split('\n').count() as f64;
            let widest = level
                .label
                .split('\n')
                .map(|one| (b.measure)(one, level.size, fib.bold))
                .fold(0.0, f64::max);
            let (width, height) = (widest, lines * level.size * 1.35);
            let mut at = pt(x + fib.shift.0, level.y + above.1 + fib.shift.1);
            let zone_at = |at: super::Pt| {
                let left = at.x - width * beside.part();
                Zone::sized(left, at.y - height * above.0.part(), width, height)
            };
            if fib.avoid {
                // The next one goes below or above those that are there already.
                let up = levels.last().is_some_and(|last| last.y < levels[0].y);
                for _ in 0..taken.len() {
                    let zone = zone_at(at);
                    let Some(other) = taken.iter().find(|one| one.meets(&zone)) else {
                        break;
                    };
                    at.y += match up {
                        true => other.top - zone.bottom - 2.0,
                        false => other.bottom - zone.top + 2.0,
                    };
                }
            }
            let zone = b.label(Label {
                text: &level.label,
                at,
                align: (beside, above.0),
                size: level.size,
                bold: fib.bold,
                colour: level.label_colour,
                card: fib.ground,
            });
            taken.push(zone);
            let cuts = (zone.top..=zone.bottom).contains(&level.y);
            gap = cuts.then_some((zone.left - 3.0, zone.right + 3.0));
        }
        if !level.line {
            continue;
        }
        let pen = Pen {
            colour: level.colour,
            width: level.width,
            dash: level.dash,
        };
        let (from, to) = gap.unwrap_or((right, right));
        for (start, end) in [(left, right.min(from)), (left.max(to), right)] {
            if end > start {
                b.trace(&[pt(start, level.y), pt(end, level.y)], pen, true);
            }
        }
    }
    let tagged = match b.drawing.word(&key("axisLabels")) {
        Some("all" | "always") => true,
        Some("selected") => b.looks.chosen,
        _ => false,
    };
    if tagged {
        for level in levels.iter().filter(|one| one.line) {
            b.tag(level.price, level.colour);
        }
    }
    let count = if third.is_some() { 3 } else { 2 };
    for key in &TimeKey::ALL[..count] {
        let Some(at) = b.anchor(*key) else {
            continue;
        };
        let at = moved(*key, at);
        b.knob(Grip::Point(Some(*key), Some(key.price())), at);
    }
    Some(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::plane::tests::{candles, plane};
    use super::*;

    fn drawing(value: Value) -> Drawing {
        Drawing::read(&value).unwrap()
    }

    #[test]
    fn a_retracement_counts_from_its_second_point() {
        let drawing = drawing(json!({
            "id": "f", "type": "fibonacci", "price": 100, "price2": 200, "color": "#f0b90b",
        }));
        let fib = Fib::of(&drawing);
        assert_eq!(fib.price(0.0, 0.0), Some(200.0));
        assert_eq!(fib.price(1.0, 0.0), Some(100.0));
        assert_eq!(fib.price(0.5, 0.0), Some(150.0));
        let candles = candles();
        let levels = fib.levels(&plane(&candles));
        assert_eq!(levels.len(), 7);
        assert_eq!(levels[1].label, "0.236 (176.40)");
        assert_eq!(levels[0].fill.unwrap().0[0], levels[1].colour[0]);
        assert_eq!(levels[6].fill, None);
    }

    #[test]
    fn an_extension_counts_from_its_third_point() {
        let mut one = drawing(json!({
            "id": "f", "type": "fibextension", "price": 10, "price2": 30, "price3": 20,
        }));
        assert_eq!(Fib::of(&one).price(1.0, 0.0), Some(40.0));
        one.set_in("fibSettings", "reverse", true);
        assert_eq!(Fib::of(&one).price(1.0, 0.0), Some(0.0));
        one.remove("price3");
        assert_eq!(Fib::of(&one).price(0.0, 0.0), Some(10.0));
    }

    #[test]
    fn a_logarithmic_one_needs_prices_above_zero() {
        let mut one = drawing(json!({
            "id": "f", "type": "fibonacci", "price": 1, "price2": 100,
            "fibSettings": { "scale": "log" },
        }));
        assert!((Fib::of(&one).price(0.5, 0.0).unwrap() - 10.0).abs() < 1e-9);
        one.set("price", -1.0);
        assert_eq!(Fib::of(&one).price(0.5, 0.0), None);
    }

    #[test]
    fn older_lists_and_hidden_levels_are_read() {
        let older = drawing(json!({
            "id": "f", "type": "fibonacci", "price": 1, "price2": 2, "fibLevels": [0, 0.7],
        }));
        let candles = candles();
        let plane = plane(&candles);
        assert_eq!(Fib::of(&older).levels(&plane).len(), 2);
        let own = drawing(json!({
            "id": "f", "type": "fibonacci", "price": 1, "price2": 2, "color": "#ffffff",
            "fibSettings": { "valueFormat": "percent", "levels": [
                { "value": 1, "enabled": false },
                { "value": 0.5, "text": "half" },
            ] },
        }));
        let levels = Fib::of(&own).levels(&plane);
        assert_eq!(levels.len(), 1);
        assert_eq!(levels[0].label, "50% (1.50) · half");
        assert_eq!(levels[0].colour, [1.0; 4]);
    }
}
