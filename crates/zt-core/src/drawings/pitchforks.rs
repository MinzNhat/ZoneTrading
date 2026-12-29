//! Pitchforks and the trend of a regression.
use super::{
    faded,
    geometry::{pt, Pt},
    options::{rising, Options},
    shape::{Align, Builder, Grip, Pen, TimeKey},
    Dash,
};
use crate::market::Candle;

/// The price of a candle that a tool counts with.
pub fn source(candle: &Candle, name: &str) -> f64 {
    let Candle {
        open,
        high,
        low,
        close,
        ..
    } = *candle;
    match name {
        "open" => open,
        "high" => high,
        "low" => low,
        "hl2" => (high + low) / 2.0,
        "hlc3" => (high + low + close) / 3.0,
        "ohlc4" => (open + high + low + close) / 4.0,
        _ => close,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    slope: f64,
    start: f64,
    /// How far the values lie from the line, as one deviation.
    deviation: f64,
    correlation: f64,
}

/// The straight line nearest to the values, by their place in the row.
fn fit(values: &[f64]) -> Fit {
    let count = values.len() as f64;
    let middle = (count - 1.0) / 2.0;
    let mean = values.iter().sum::<f64>() / count;
    let (mut across, mut wide, mut high) = (0.0, 0.0, 0.0);
    for (at, value) in values.iter().enumerate() {
        let (dx, dy) = (at as f64 - middle, value - mean);
        across += dx * dy;
        wide += dx * dx;
        high += dy * dy;
    }
    let slope = if wide > 0.0 { across / wide } else { 0.0 };
    let start = mean - slope * middle;
    let off = values.iter().enumerate();
    let off = off.map(|(at, value)| (value - start - slope * at as f64).powi(2));
    let spread: f64 = wide * high;
    Fit {
        slope,
        start,
        deviation: (off.sum::<f64>() / count).sqrt(),
        correlation: match spread > 0.0 {
            true => across / spread.sqrt(),
            false => 0.0,
        },
    }
}

pub fn regression(b: &mut Builder<'_, '_>) -> Option<()> {
    let options = Options::of(b.drawing);
    let (first, second) = (b.drawing.number("time")?, b.drawing.number("time2")?);
    let plane = b.plane;
    let range = plane.between(first.min(second), first.max(second));
    let candles = &plane.candles[range.clone()];
    if candles.len() < 2 {
        let ends = [b.anchor(TimeKey::First)?, b.anchor(TimeKey::Second)?];
        let dash = Dash::Dashed;
        b.trace(&ends, Pen { dash, ..b.pen(0.5) }, true);
        b.knobs(&TimeKey::ALL[..2]);
        return Some(());
    }
    let name = options.word("source");
    let values: Vec<f64> = candles.iter().map(|one| source(one, name)).collect();
    let fit = fit(&values);
    let last = values.len() as f64 - 1.0;
    let left = plane.view.x_of(range.start as f64);
    let right = plane.view.x_of(range.end as f64 - 1.0);
    let line = |off: f64| {
        let y = |at: f64| plane.y_of(fit.start + fit.slope * at + off);
        [pt(left, y(0.0)), pt(right, y(last))]
    };
    let centre = line(0.0);
    let away = |used: &str, key: &str, sign: f64| {
        let off = options.number(key, 0.0, 50.0) * fit.deviation * sign;
        options.flag(used).then(|| line(off))
    };
    let upper = away("useUpperDeviation", "upperDeviation", 1.0);
    let lower = away("useLowerDeviation", "lowerDeviation", -1.0);
    let reach = (options.flag("extendLeft"), options.flag("extendRight"));
    let longer = |[one, other]: [Pt; 2]| plane.lengthened(one, other, reach);
    let top = longer(upper.unwrap_or(centre));
    let bottom = longer(lower.unwrap_or(centre));
    if options.flag("background") && (upper.is_some() || lower.is_some()) {
        let ground = b.filling(0.08);
        b.fill(&[top[0], top[1], bottom[1], bottom[0]], ground, true);
    }
    if let Some(pen) = options.switched("baseLine") {
        b.trace(&longer(centre), pen, true);
    }
    if let Some(pen) = options.switched("upLine").filter(|_| upper.is_some()) {
        b.trace(&top, pen, true);
    }
    if let Some(pen) = options.switched("downLine").filter(|_| lower.is_some()) {
        b.trace(&bottom, pen, true);
    }
    if options.flag("pearsonsR") {
        let at = lower.unwrap_or(centre)[0].moved(0.0, 4.0);
        let colour = options.line("downLine").colour;
        let text = format!("{:.4}", fit.correlation);
        b.caption(&text, at, (Align::Start, Align::Start), 11.0, colour);
    }
    let ends = match first <= second {
        true => centre,
        false => [centre[1], centre[0]],
    };
    b.knob(Grip::Point(Some(TimeKey::First), None), ends[0]);
    b.knob(Grip::Point(Some(TimeKey::Second), None), ends[1]);
    Some(())
}

pub fn pitchfork(b: &mut Builder<'_, '_>) -> Option<()> {
    let (a, first) = (b.anchor(TimeKey::First)?, b.anchor(TimeKey::Second)?);
    let third = b.anchor(TimeKey::Third).unwrap_or(first);
    let options = Options::of(b.drawing);
    let variant = options.word("variant");
    let origin = match variant {
        "schiff" => pt(a.x, (a.y + first.y) * 0.5),
        "modified" => a.middle(first),
        _ => a,
    };
    let median = first.middle(third);
    let way = pt(median.x - origin.x, median.y - origin.y);
    let pen = b.pen(0.5);
    b.knobs(&TimeKey::ALL);
    if way.x.hypot(way.y) < 1.0 {
        b.trace(&[a, first], pen, true);
        return Some(());
    }
    let plane = b.plane;
    let (back, on) = (options.flag("extendBackward"), options.flag("extendLines"));
    let ends = |start: Pt| {
        let before = match back {
            true => plane.beyond(start, pt(-way.x, -way.y)),
            false => start,
        };
        let after = match on {
            true => plane.beyond(start, way),
            false => start.moved(way.x, way.y),
        };
        [before, after]
    };
    // A level begins on the line between the two tines, that much of the way from the middle.
    let at = |tine: Pt, value: f64| {
        median.moved((tine.x - median.x) * value, (tine.y - median.y) * value)
    };
    let mut rungs = options.rungs("levels");
    rungs.retain(|one| one.value > 0.0);
    let tines = [first, third];
    if options.flag("background") && b.drawing.get("toolOptions/levels").is_none() {
        let (one, other) = (ends(first), ends(third));
        let ground = b.filling(0.08);
        b.fill(&[one[0], one[1], other[1], other[0]], ground, true);
    } else if options.flag("background") {
        let strength = b.strength(0.08);
        for tine in tines {
            let mut inner = 0.0;
            for rung in rising(&rungs) {
                let (one, other) = (ends(at(tine, inner)), ends(at(tine, rung.value)));
                let colour = faded(rung.colour, strength);
                b.fill(&[one[0], one[1], other[1], other[0]], colour, true);
                inner = rung.value;
            }
        }
    }
    let light = |strength: f64| Pen {
        colour: faded(pen.colour, strength),
        dash: Dash::Dashed,
        ..pen
    };
    if matches!(variant, "schiff" | "modified") {
        b.trace(&[a, origin], light(0.6), true);
    }
    if variant == "inside" {
        let thin = Pen {
            width: 1.0,
            ..light(0.8)
        };
        for tine in tines {
            b.trace(&ends(tine.middle(median)), thin, true);
        }
    }
    if let Some(pen) = options.switched("median") {
        b.trace(&ends(origin), pen, true);
    }
    for rung in &rungs {
        let colour = rung.colour;
        for tine in tines {
            b.trace(&ends(at(tine, rung.value)), Pen { colour, ..pen }, true);
        }
    }
    let reach = rungs.iter().map(|one| one.value).fold(1.0, f64::max);
    let across = Pen {
        colour: faded(pen.colour, 0.7),
        ..pen
    };
    b.trace(&[at(first, reach), at(third, reach)], across, true);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_row_fits_exactly() {
        let found = fit(&[1.0, 3.0, 5.0, 7.0]);
        assert_eq!((found.slope, found.start), (2.0, 1.0));
        assert!(found.deviation < 1e-9 && (found.correlation - 1.0).abs() < 1e-9);
        assert_eq!(fit(&[2.0, 2.0]).correlation, 0.0);
    }
}
