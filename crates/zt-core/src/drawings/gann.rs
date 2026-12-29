//! Gann's box, square and fan, and lines that return in time.
use super::{
    faded,
    geometry::{bow, pt, Pt, Zone},
    options::{rising, Options},
    shape::{Align, Builder, Grip, Pen, TimeKey},
    Colour, Dash,
};
use std::f64::consts::PI;

const BOTH: [TimeKey; 2] = [TimeKey::First, TimeKey::Second];
const SMALL: f64 = 10.0;
/// So many returning lines at most, however close they are.
const MOST_CYCLES: f64 = 1_000.0;

/// 0.25 and not 0.2500.
pub fn short(value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn thin(colour: Colour) -> Pen {
    Pen {
        colour,
        width: 1.0,
        dash: Dash::Solid,
    }
}

pub fn square_box(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let reverse = options.flag("reverse");
    let part = |value: f64| if reverse { 1.0 - value } else { value };
    let x_at = |value: f64| from.x + (to.x - from.x) * part(value);
    let y_at = |value: f64| from.y + (to.y - from.y) * part(value);
    let (prices, times) = (options.rungs("priceLevels"), options.rungs("timeLevels"));
    let zone = Zone::around(from, to);
    b.area(zone);
    if options.flag("background") && options.flag("zoneBackground") {
        let strength = b.strength(0.06);
        for pair in rising(&prices).windows(2) {
            let (one, other) = (y_at(pair[0].value), y_at(pair[1].value));
            let band = Zone::around(pt(from.x, one), pt(to.x, other));
            let colour = faded(pair[1].colour, strength);
            b.band(band, (colour, colour), false);
        }
    } else if options.flag("background") {
        let ground = b.filling(0.06);
        b.band(zone, (ground, ground), false);
    }
    for rung in &times {
        let (x, text) = (x_at(rung.value), short(rung.value, 4));
        b.trace(&[pt(x, from.y), pt(x, to.y)], thin(rung.colour), true);
        for (key, y, align) in [
            ("labelsTop", zone.top - 3.0, Align::End),
            ("labelsBottom", zone.bottom + 3.0, Align::Start),
        ] {
            if options.flag(key) {
                b.caption(&text, pt(x, y), (Align::Middle, align), SMALL, rung.colour);
            }
        }
    }
    for rung in &prices {
        let (y, text) = (y_at(rung.value), short(rung.value, 4));
        b.trace(&[pt(from.x, y), pt(to.x, y)], thin(rung.colour), true);
        for (key, x, align) in [
            ("labelsLeft", zone.left - 4.0, Align::End),
            ("labelsRight", zone.right + 4.0, Align::Start),
        ] {
            if options.flag(key) {
                b.caption(&text, pt(x, y), (align, Align::Middle), SMALL, rung.colour);
            }
        }
    }
    if options.flag("angles") {
        let prices = prices.iter().map(|one| (one, pt(to.x, y_at(one.value))));
        let times = times.iter().map(|one| (one, pt(x_at(one.value), to.y)));
        for (rung, end) in prices.chain(times) {
            if part(rung.value) != 0.0 {
                b.trace(&[from, end], thin(faded(rung.colour, 0.6)), true);
            }
        }
    }
    b.knobs(&BOTH);
    Some(())
}

pub fn square(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let zone = Zone::around(from, to);
    let pen = Pen {
        width: 1.0,
        ..b.pen(0.5)
    };
    b.area(zone);
    if options.flag("background") {
        let ground = b.filling(0.05);
        b.band(zone, (ground, ground), false);
    }
    // The other way round it is measured from the second corner.
    let (start, end) = match options.flag("reverse") {
        true => (to, from),
        false => (from, to),
    };
    for rung in options.rungs("levels") {
        let x = start.x + (end.x - start.x) * rung.value;
        let y = start.y + (end.y - start.y) * rung.value;
        let outer = rung.value == 0.0 || rung.value == 1.0;
        let line = thin(faded(rung.colour, if outer { 1.0 } else { 0.45 }));
        b.trace(&[pt(x, from.y), pt(x, to.y)], line, true);
        b.trace(&[pt(from.x, y), pt(to.x, y)], line, true);
        if options.flag("labels") {
            let text = short(rung.value, 4);
            for (at, align) in [
                (pt(x, zone.top - 3.0), (Align::Middle, Align::End)),
                (pt(zone.left - 4.0, y), (Align::End, Align::Middle)),
            ] {
                b.caption(&text, at, align, SMALL, rung.colour);
            }
        }
    }
    if options.flag("fans") {
        b.trace(&[from, to], pen, true);
        b.trace(&[pt(from.x, to.y), pt(to.x, from.y)], pen, true);
    }
    if options.flag("arcs") {
        let radius = (end.x - start.x, end.y - start.y);
        let line = Pen {
            colour: faded(pen.colour, 0.7),
            ..pen
        };
        b.trace(&bow(start, radius, (0.0, PI / 2.0)), line, true);
    }
    b.knobs(&BOTH);
    Some(())
}

/// Price steps for each step in time: 1/8, 1/1, 8/1.
fn ratio(value: f64) -> String {
    match value >= 1.0 {
        true => format!("{}/1", short(value, 2)),
        false => format!("1/{}", short(1.0 / value, 2)),
    }
}

pub fn fan(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let mut rungs = options.rungs("angles");
    rungs.retain(|one| one.value > 0.0);
    let plane = b.plane;
    let end = |value: f64| plane.beyond(from, pt(dx, dy * value));
    let strength = options.number("backgroundOpacity", 0.0, 100.0) / 100.0;
    if options.flag("background") && strength > 0.0 {
        for pair in rising(&rungs).windows(2) {
            let field = [from, end(pair[0].value), end(pair[1].value)];
            b.fill(&field, faded(pair[1].colour, strength), true);
        }
    }
    for rung in &rungs {
        let value = rung.value;
        let mut pen = thin(rung.colour);
        if value == 1.0 {
            pen.width = 1.5;
        }
        b.trace(&[from, end(value)], pen, true);
        if options.flag("labels") {
            let at = match value <= 1.0 {
                true => from.moved(dx, dy * value),
                false => from.moved(dx / value, dy),
            };
            let at = at.moved(4.0, 0.0);
            let align = (Align::Start, Align::Middle);
            b.caption(&ratio(value), at, align, SMALL, rung.colour);
        }
    }
    b.knobs(&BOTH);
    Some(())
}

/// Which of the returning places lie between two others.
fn cycles(start: f64, unit: f64, (from, to): (f64, f64), least: f64) -> (i64, i64) {
    let (one, other) = ((from - start) / unit, (to - start) / unit);
    let first = one.min(other).ceil().max(least);
    let last = one.max(other).floor().min(first + MOST_CYCLES - 1.0);
    (first as i64, last as i64)
}

pub fn cyclic_lines(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let pen = Options::of(b.drawing).line("cycleLine");
    let unit = to.x - from.x;
    let (width, height) = (b.width(), b.height());
    let (first, last) = match unit.abs() < 2.0 {
        true => (0, 1),
        false => cycles(from.x, unit, (-20.0, width + 20.0), 0.0),
    };
    for at in first..=last {
        let x = from.x + unit * at as f64;
        let colour = faded(pen.colour, if at == 0 { 1.0 } else { 0.8 });
        b.trace(&[pt(x, 0.0), pt(x, height)], Pen { colour, ..pen }, true);
    }
    b.knobs(&BOTH[..1]);
    let second = Grip::Point(Some(TimeKey::Second), None);
    b.knob(second, pt(to.x, from.y));
    Some(())
}

pub fn time_cycles(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let pen = options.line("cycleLine");
    let unit = (to.x - from.x).abs();
    b.knobs(&BOTH);
    if unit < 2.0 {
        return Some(());
    }
    let radius = unit * 0.5;
    let high = match (to.y - from.y).abs() {
        0.0 => radius,
        high => high.min(radius),
    };
    let width = b.width();
    let ground = b.filling(0.06);
    let (first, last) = cycles(from.x, unit, (-unit, width + unit), f64::MIN);
    for at in first..=last {
        let centre = pt(from.x + unit * at as f64 + radius, from.y);
        let arc = bow(centre, (radius, high), (PI, PI * 2.0));
        if options.flag("background") {
            b.strip(&[centre], &arc, ground);
        }
        b.trace(&arc, pen, true);
    }
    if options.flag("baseline") {
        let colour = faded(pen.colour, 0.4);
        let line = [pt(0.0, from.y), pt(width, from.y)];
        b.trace(&line, Pen { colour, ..pen }, true);
    }
    Some(())
}

pub fn sine(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let pen = b.pen(0.5);
    let half = to.x - from.x;
    b.knobs(&BOTH);
    if half.abs() < 2.0 {
        b.trace(&[from, to], pen, true);
        return Some(());
    }
    let (middle, high) = ((from.y + to.y) * 0.5, (from.y - to.y) * 0.5);
    let steps = ((b.width() + 20.0) / 3.0).ceil() as usize;
    let points: Vec<Pt> = (0..=steps)
        .map(|at| {
            let x = at as f64 * 3.0 - 10.0;
            pt(x, middle + high * (PI * (x - from.x) / half).cos())
        })
        .collect();
    b.trace(&points, pen, true);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fan_names_its_ratios() {
        assert_eq!(ratio(0.125), "1/8");
        assert_eq!(ratio(1.0 / 3.0), "1/3");
        assert_eq!(ratio(1.0), "1/1");
        assert_eq!(ratio(8.0), "8/1");
        assert_eq!(short(0.25, 4), "0.25");
        assert_eq!(short(0.0, 4), "0");
    }

    #[test]
    fn only_lines_in_sight_return() {
        assert_eq!(cycles(10.0, 100.0, (0.0, 350.0), 0.0), (0, 3));
        assert_eq!(cycles(1_000.0, -100.0, (0.0, 350.0), 0.0), (7, 10));
        let (first, last) = cycles(0.0, 0.001, (0.0, 1e6), 0.0);
        assert_eq!(last - first, 999);
    }
}
