//! The Fibonacci ratios as channel, time zones, fan, circles, arcs, spiral and wedge.
use super::{
    faded,
    gann::short,
    geometry::{bow, pt, Pt, Zone},
    options::{rising, Options, Rung},
    shape::{Align, Builder, Grip, Pen, PriceKey, TimeKey},
};
use std::f64::consts::{PI, TAU};

const BOTH: [TimeKey; 2] = [TimeKey::First, TimeKey::Second];
const SMALL: f64 = 10.0;
const GOLDEN: f64 = std::f64::consts::GOLDEN_RATIO;

fn says(options: &Options, value: f64) -> String {
    match options.word("levelFormat") {
        "percents" => format!("{}%", short(value * 100.0, 2)),
        _ => short(value, 6),
    }
}

fn pen_of(options: &Options, rung: &Rung) -> Pen {
    Pen {
        colour: rung.colour,
        ..options.line("levelsLine")
    }
}

fn trend(b: &mut Builder<'_, '_>, options: &Options, ends: &[Pt], strength: f64) {
    if let Some(pen) = options.switched("trendLine") {
        let colour = faded(pen.colour, strength);
        b.trace(ends, Pen { colour, ..pen }, true);
    }
}

pub fn channel(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let third = b.anchor(TimeKey::Third).map_or(from.y + 40.0, |one| one.y);
    let dy = third - from.y;
    let step = b.drawing.number("price3")? - b.drawing.number("price")?;
    let reverse = options.flag("reverse");
    let part = |value: f64| if reverse { 1.0 - value } else { value };
    let reach = (options.flag("extendLeft"), options.flag("extendRight"));
    let right = options.word("labelsHorizontal") == "right";
    let (above, shift) = match options.word("labelsVertical") {
        "top" => (Align::End, -2.0),
        "bottom" => (Align::Start, 2.0),
        _ => (Align::Middle, 0.0),
    };
    let base = b.drawing.number(if right { "price2" } else { "price" })?;
    let rungs = options.rungs("levels");
    if options.flag("background") {
        let strength = b.strength(0.06);
        let field = |one: f64, other: f64| {
            [
                from.moved(0.0, dy * one),
                to.moved(0.0, dy * one),
                to.moved(0.0, dy * other),
                from.moved(0.0, dy * other),
            ]
        };
        if options.word("backgroundColors") == "single" {
            let ground = b.filling(0.06);
            b.fill(&field(0.0, 1.0), ground, true);
        } else {
            for pair in rising(&rungs).windows(2) {
                let field = field(part(pair[0].value), part(pair[1].value));
                b.fill(&field, faded(pair[1].colour, strength), true);
            }
        }
    }
    for rung in &rungs {
        let at = part(rung.value);
        let (start, end) = (from.moved(0.0, dy * at), to.moved(0.0, dy * at));
        let line = b.plane.lengthened(start, end, reach);
        b.trace(&line, pen_of(&options, rung), true);
        let mut text = Vec::new();
        if options.flag("showLabels") {
            text.push(says(&options, rung.value));
        }
        if options.flag("showPrices") {
            text.push(format!("({})", b.plane.price_text(base + step * at)));
        }
        let (at, side) = match right {
            true => (end.moved(4.0, shift), Align::Start),
            false => (start.moved(-4.0, shift), Align::End),
        };
        b.caption(&text.join(" "), at, (side, above), SMALL, rung.colour);
    }
    b.knobs(&BOTH);
    let grip = Grip::Point(None, Some(PriceKey::Third));
    b.knob(grip, from.moved(0.0, dy));
    b.knob(
        Grip::Point(Some(TimeKey::Second), Some(PriceKey::Third)),
        to.moved(0.0, dy),
    );
    Some(())
}

pub fn time_zone(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let unit = to.x - from.x;
    let (width, height) = (b.width(), b.height());
    let mut shown = Vec::new();
    for rung in options.rungs("levels") {
        let x = from.x + rung.value * unit;
        let crowded = unit.abs() < 1.0 && rung.value.abs() > 1.0;
        if !crowded && (-width..=width * 2.0).contains(&x) {
            shown.push((x, rung));
        }
    }
    if options.flag("background") {
        let (single, strength) = (b.filling(0.08), b.strength(0.08));
        let mut sorted = shown.clone();
        sorted.sort_by(|one, other| one.0.total_cmp(&other.0));
        for pair in sorted.windows(2) {
            let colour = match options.word("backgroundColors") {
                "single" => single,
                _ => faded(pair[1].1.colour, strength),
            };
            let zone = Zone::around(pt(pair[0].0, 0.0), pt(pair[1].0, height));
            b.area(zone);
            b.band(zone, (colour, colour), false);
        }
    }
    let (side, away) = match options.word("labelsHorizontal") {
        "left" => (Align::End, -3.0),
        _ => (Align::Start, 3.0),
    };
    let (above, y) = match options.word("labelsVertical") {
        "top" => (Align::Start, 6.0),
        "bottom" => (Align::End, height - 6.0),
        _ => (Align::Middle, height * 0.5),
    };
    for (x, rung) in &shown {
        b.trace(&[pt(*x, 0.0), pt(*x, height)], pen_of(&options, rung), true);
        if options.flag("showLabels") {
            let text = short(rung.value, 6);
            b.caption(&text, pt(x + away, y), (side, above), SMALL, rung.colour);
        }
    }
    trend(b, &options, &[from, to], 0.5);
    b.knobs(&BOTH);
    Some(())
}

pub fn speed_fan(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    // The other way round it is the same box upside down.
    let (origin, end) = match options.flag("reverse") {
        true => (pt(from.x, to.y), pt(to.x, from.y)),
        false => (from, to),
    };
    let zone = Zone::around(from, to);
    let (prices, times) = (options.rungs("priceLevels"), options.rungs("timeLevels"));
    let y_at = |value: f64| origin.y + (end.y - origin.y) * value;
    let x_at = |value: f64| origin.x + (end.x - origin.x) * value;
    if options.flag("background") {
        if options.word("backgroundColors") == "single" {
            let ground = b.filling(0.05);
            b.fill(&[origin, pt(end.x, origin.y), end], ground, true);
        } else {
            let strength = b.strength(0.05);
            for pair in rising(&prices).windows(2) {
                let (one, other) = (y_at(pair[0].value), y_at(pair[1].value));
                let field = [origin, pt(end.x, one), pt(end.x, other)];
                b.fill(&field, faded(pair[1].colour, strength), true);
            }
        }
    }
    let line = options.line("grid");
    let grid = Pen {
        colour: faded(line.colour, 0.5),
        ..line
    };
    let corners = [from, pt(to.x, from.y), to, pt(from.x, to.y)];
    b.outline(&corners, grid, true);
    if options.switched("grid").is_some() {
        let inner = |one: &&Rung| one.value > 0.0 && one.value < 1.0;
        for rung in prices.iter().filter(inner) {
            let y = y_at(rung.value);
            b.trace(&[pt(from.x, y), pt(to.x, y)], grid, true);
        }
        for rung in times.iter().filter(inner) {
            let x = x_at(rung.value);
            b.trace(&[pt(x, from.y), pt(x, to.y)], grid, true);
        }
    }
    let ray = |target: Pt| {
        let way = pt(target.x - origin.x, target.y - origin.y);
        [origin, b.plane.beyond(origin, way)]
    };
    let mut rays = Vec::new();
    let mut words = Vec::new();
    for rung in &prices {
        let y = y_at(rung.value);
        rays.push((ray(pt(end.x, y)), pen_of(&options, rung)));
        let middle = Align::Middle;
        for (key, at, side) in [
            ("leftLabels", pt(from.x - 4.0, y), Align::End),
            ("rightLabels", pt(to.x + 4.0, y), Align::Start),
        ] {
            words.push((key, rung, at, (side, middle)));
        }
    }
    let diagonal = prices.iter().any(|one| one.value == 1.0);
    for rung in &times {
        let x = x_at(rung.value);
        // One of time and one of price are the same ray.
        if !(diagonal && rung.value == 1.0) {
            let pen = pen_of(&options, rung);
            let colour = faded(pen.colour, 0.6);
            rays.push((ray(pt(x, end.y)), Pen { colour, ..pen }));
        }
        let middle = Align::Middle;
        for (key, at, above) in [
            ("topLabels", pt(x, zone.top - 4.0), Align::End),
            ("bottomLabels", pt(x, zone.bottom + 4.0), Align::Start),
        ] {
            words.push((key, rung, at, (middle, above)));
        }
    }
    for (ray, pen) in rays {
        b.trace(&ray, pen, true);
    }
    for (key, rung, at, align) in words {
        if options.flag(key) {
            let text = says(&options, rung.value);
            b.caption(&text, at, align, SMALL, rung.colour);
        }
    }
    b.knobs(&BOTH);
    Some(())
}

/// Concentric ellipses (or circles when `radii.0 == radii.1`) around a centre, or the arc
/// between two angles. Using separate X/Y radii keeps Fibonacci price/time levels locked to
/// their chart coordinates when zooming either axis independently.
struct Rings {
    centre: Pt,
    radii: (f64, f64),
    turn: (f64, f64),
}

impl Rings {
    fn at(&self, value: f64) -> Vec<Pt> {
        let rx = (self.radii.0 * value).abs();
        let ry = (self.radii.1 * value).abs();
        bow(self.centre, (rx, ry), self.turn)
    }

    /// The bands between them and their lines.
    fn draw(&self, b: &mut Builder<'_, '_>, options: &Options, opacity: f64) {
        let mut rungs = options.rungs("levels");
        if options.flag("background") {
            let mut sorted = rising(&rungs);
            sorted.retain(|one| one.value > 0.0);
            let single = options.word("backgroundColors") == "single";
            if single {
                sorted = sorted.split_off(sorted.len().saturating_sub(1));
            }
            let (ground, strength) = (b.filling(opacity), b.strength(opacity));
            let mut inner = vec![self.centre];
            for rung in &sorted {
                let outer = self.at(rung.value);
                let colour = match single {
                    true => ground,
                    false => faded(rung.colour, strength),
                };
                b.strip(&inner, &outer, colour);
                inner = outer;
            }
            if let Some(edge) = sorted.last().map(|one| self.at(one.value)) {
                b.covers(self.centre, edge);
            }
        }
        rungs.retain(|one| one.value != 0.0);
        for rung in &rungs {
            b.trace(&self.at(rung.value), pen_of(options, rung), true);
        }
    }

    fn labels(
        &self,
        b: &mut Builder<'_, '_>,
        options: &Options,
        align: (Align, Align),
        place: impl Fn(f64) -> Pt,
    ) {
        if options.flag("showLabels") {
            for rung in options.rungs("levels") {
                let text = says(options, rung.value);
                let at = place(rung.value);
                b.caption(&text, at, align, SMALL, rung.colour);
            }
        }
    }
}

pub fn circles(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let rx = (to.x - from.x).abs();
    let ry = (to.y - from.y).abs();
    let rings = Rings {
        centre: from,
        radii: (rx, ry),
        turn: (0.0, TAU),
    };
    rings.draw(b, &options, 0.08);
    let align = (Align::Start, Align::Middle);
    let centre = rings.centre;
    rings.labels(b, &options, align, |level| {
        centre.moved((rx * level).abs() + 3.0, 0.0)
    });
    trend(b, &options, &[from, to], 0.6);
    b.knobs(&BOTH);
    Some(())
}

pub fn arcs(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let rx = (to.x - from.x).abs();
    let ry = (to.y - from.y).abs();
    // Semicircles open toward `from` across the horizontal line through `to`,
    // matching TradingView so the cut line stays locked to `to`'s price when zooming.
    let down = from.y >= to.y;
    let rings = Rings {
        centre: to,
        radii: (rx, ry),
        turn: match (options.flag("fullCircles"), down) {
            (true, _) => (0.0, TAU),
            (false, true) => (0.0, PI),
            (false, false) => (-PI, 0.0),
        },
    };
    rings.draw(b, &options, 0.08);
    let (align, sign) = if down {
        ((Align::Middle, Align::Start), 1.0)
    } else {
        ((Align::Middle, Align::End), -1.0)
    };
    rings.labels(b, &options, align, |level| {
        to.moved(0.0, sign * (ry * level + 3.0))
    });
    trend(b, &options, &[from, to], 0.6);
    b.knobs(&BOTH);
    Some(())
}

pub fn wedge(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let third = b.anchor(TimeKey::Third).unwrap_or(to);
    let first = (to.y - from.y).atan2(to.x - from.x);
    let turn = (third.y - from.y).atan2(third.x - from.x) - first;
    // The short way round.
    let last = first + turn - (turn / TAU).round() * TAU;
    let radius = from.to(to);
    let rings = Rings {
        centre: from,
        radii: (radius, radius),
        turn: (first, last),
    };
    rings.draw(b, &options, 0.06);
    let edge = from.moved(last.cos() * radius, last.sin() * radius);
    trend(b, &options, &[to, from, edge], 1.0);
    let align = (Align::Start, Align::Middle);
    rings.labels(b, &options, align, |level| {
        from.moved(last.cos() * radius * level, last.sin() * radius * level)
    });
    b.knobs(&TimeKey::ALL);
    Some(())
}

pub fn spiral(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    trend(b, &options, &[from, to], 0.6);
    b.knobs(&BOTH);
    let start = from.to(to);
    if start < 1.0 {
        return Some(());
    }
    let quarter = PI / 2.0;
    let angle = (to.y - from.y).atan2(to.x - from.x);
    let far = (b.width() + b.height()) * 2.0;
    let out = (quarter * (far / start).ln() / GOLDEN.ln()).max(0.0);
    let whole = quarter * 12.0 + out;
    let steps = (whole / quarter * 32.0).ceil().min(2_400.0) as usize;
    let back = options.flag("counterClockwise");
    let points: Vec<Pt> = (0..=steps)
        .map(|at| {
            let turn = whole * at as f64 / steps as f64 - quarter * 12.0;
            let radius = start * GOLDEN.powf(turn / quarter);
            let turn = angle + if back { -turn } else { turn };
            from.moved(turn.cos() * radius, turn.sin() * radius)
        })
        .collect();
    let pen = b.pen(0.5);
    b.trace(&points, pen, true);
    Some(())
}
