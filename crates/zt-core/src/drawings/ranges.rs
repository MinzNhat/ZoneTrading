//! Measured ranges, a forecast and a projected move.
use super::{
    faded,
    geometry::{pt, Pt, Zone},
    lines::{price_line, time_line},
    read_colour,
    shape::{text_on, Align, Builder, Label, Pen, TimeKey, WHITE},
    Colour, Dash,
};

const BLUE: &str = "#2962ff";
const UP: &str = "#089981";
const DOWN: &str = "#f23645";

fn known(text: &str) -> Colour {
    read_colour(text).unwrap_or(WHITE)
}

fn short(value: f64) -> String {
    let (value, unit) = match value.abs() {
        size if size >= 1e9 => (value / 1e9, "B"),
        size if size >= 1e6 => (value / 1e6, "M"),
        size if size >= 1e3 => (value / 1e3, "K"),
        _ => (value, ""),
    };
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    format!("{text}{unit}")
}

fn volume(b: &Builder<'_, '_>) -> Option<String> {
    let (one, other) = (b.drawing.number("time")?, b.drawing.number("time2")?);
    let from = b.plane.first_from(one.min(other));
    let last = one.max(other);
    let inside = b.plane.candles.get(from..)?.iter();
    let inside = inside.take_while(|candle| candle.time.value() as f64 <= last);
    Some(format!(
        "Vol {}",
        short(inside.map(|candle| candle.volume).sum())
    ))
}

/// How far prices went, how long it took, or both.
pub fn range(b: &mut Builder<'_, '_>, dates: bool, prices: bool) -> Option<()> {
    let (from, to) = (b.anchor(TimeKey::First)?, b.anchor(TimeKey::Second)?);
    let own = Zone::around(from, to);
    let reach = |key: &str, fallback: f64, far: f64| match b.option(key, false) {
        true => far,
        false => fallback,
    };
    let zone = Zone {
        left: reach("extendLeft", own.left, 0.0),
        right: reach("extendRight", own.right, b.width()),
        top: reach("extendTop", own.top, 0.0),
        bottom: reach("extendBottom", own.bottom, b.height()),
    };
    if b.option("showBackground", true) {
        let colour = b.filling(0.16);
        b.band(zone, (colour, colour), false);
        b.area(zone);
    }
    let pen = b.pen(0.5);
    let thin = Pen { width: 1.0, ..pen };
    let middle = own.middle();
    let head = (pen.width * 4.0).max(8.0);
    if dates {
        for x in [from.x, to.x] {
            b.trace(&[pt(x, zone.top), pt(x, zone.bottom)], thin, true);
        }
        let (start, end) = (pt(from.x, middle.y), pt(to.x, middle.y));
        b.trace(&[start, end], pen, true);
        b.arrow(start, end, head, pen.colour);
    }
    if prices {
        for y in [from.y, to.y] {
            b.trace(&[pt(zone.left, y), pt(zone.right, y)], thin, true);
        }
        let (start, end) = (pt(middle.x, from.y), pt(middle.x, to.y));
        b.trace(&[start, end], pen, true);
        b.arrow(start, end, head, pen.colour);
    }
    if let Some(border) = b.option_pen("border") {
        let corners = [
            pt(zone.left, zone.top),
            pt(zone.right, zone.top),
            pt(zone.right, zone.bottom),
            pt(zone.left, zone.bottom),
        ];
        b.outline(&corners, border, false);
    }
    let mut lines = Vec::new();
    if prices {
        lines.push(price_line(
            b,
            b.option("showPriceChange", true),
            b.option("showPercent", true),
            b.option("showTicks", false),
        ));
    }
    if dates {
        lines.push(time_line(
            b,
            b.option("showBars", true),
            b.option("showTimeSpan", true),
        ));
        if b.option("showVolume", false) {
            lines.extend(volume(b));
        }
    }
    lines.retain(|one| !one.is_empty());
    if !lines.is_empty() {
        let down = to.y >= from.y;
        let (y, align) = match down {
            true => (own.bottom + 8.0, Align::Start),
            false => (own.top - 8.0, Align::End),
        };
        let card = b.option_pen("labelBackground");
        let card = card.map_or(b.drawing.ink(), |one| one.colour);
        b.label(Label {
            text: &lines.join("\n"),
            at: pt(middle.x, y),
            align: (Align::Middle, align),
            size: 11.0,
            bold: false,
            colour: b.option_colour("labelTextColor", WHITE),
            card: Some(card),
        });
    }
    if dates && prices {
        super::shapes::corner_knobs(b, from, to);
    } else {
        b.knobs(&TimeKey::ALL[..2]);
        if dates {
            b.knob(
                super::shape::Grip::Point(Some(TimeKey::First), None),
                pt(from.x, middle.y),
            );
            b.knob(
                super::shape::Grip::Point(Some(TimeKey::Second), None),
                pt(to.x, middle.y),
            );
        }
        if prices {
            b.knob(
                super::shape::Grip::Point(None, Some(super::shape::PriceKey::First)),
                pt(middle.x, from.y),
            );
            b.knob(
                super::shape::Grip::Point(None, Some(super::shape::PriceKey::Second)),
                pt(middle.x, to.y),
            );
        }
    }
    Some(())
}

/// Whether prices came to the target in time; `None` while that is open.
fn came_true(b: &Builder<'_, '_>) -> Option<bool> {
    let number = |key| b.drawing.number(key);
    let (one, other) = (number("time")?, number("time2")?);
    let (price, target) = (number("price")?, number("price2")?);
    let (start, end) = (one.min(other), one.max(other));
    let from = b.plane.first_from(start);
    for candle in b.plane.candles.get(from..)? {
        let time = candle.time.value() as f64;
        if time <= start {
            continue;
        }
        if time > end {
            return Some(false);
        }
        let reached = match target >= price {
            true => candle.high >= target,
            false => candle.low <= target,
        };
        if reached {
            return Some(true);
        }
    }
    None
}

fn ring(b: &mut Builder<'_, '_>, at: Pt, colour: Colour) {
    let zone = Zone::around(at, at).grown(4.0);
    b.card(zone, 4.0, [0.0; 4], (colour, 1.5));
}

pub fn forecast(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = (b.anchor(TimeKey::First)?, b.anchor(TimeKey::Second)?);
    let rising = to.y <= from.y;
    let came = match b.option_word("colorBy") {
        Some("outcome") => came_true(b),
        _ => Some(rising),
    };
    let tone = match came {
        Some(true) => b.option_colour("successColor", known(UP)),
        Some(false) => b.option_colour("failureColor", known(DOWN)),
        None => b.option_colour("targetColor", known(BLUE)),
    };
    if b.option("showBackground", false) {
        let ground = b.option_colour("background", faded(known(BLUE), 0.12));
        b.band(Zone::around(from, to), (ground, ground), false);
    }
    let pen = b.pen(0.5);
    let side = Pen {
        colour: faded(pen.colour, 0.5),
        width: 1.0,
        dash: Dash::Dashed,
    };
    b.trace(&[from, pt(to.x, from.y)], side, false);
    b.trace(&[from, to], pen, true);
    b.arrow(from, to, (pen.width * 4.0).max(8.0), pen.colour);
    ring(b, from, pen.colour);
    ring(b, to, tone);
    if b.option("showLabel", true) {
        let lines = [price_line(b, true, true, false), time_line(b, true, true)];
        let (away, align) = if rising {
            (-10.0, Align::End)
        } else {
            (10.0, Align::Start)
        };
        b.label(Label {
            text: &lines.join("\n"),
            at: to.moved(0.0, away),
            align: (Align::Middle, align),
            size: 11.0,
            bold: false,
            colour: b.option_colour("labelTextColor", WHITE),
            card: Some(tone),
        });
    }
    b.knobs(&TimeKey::ALL[..2]);
    Some(())
}

pub fn projection(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = (b.anchor(TimeKey::First)?, b.anchor(TimeKey::Second)?);
    let third = b.anchor(TimeKey::Third).unwrap_or(to);
    let number = |key| b.drawing.number(key);
    let (price, second) = (number("price")?, number("price2")?);
    let leg = second - price;
    let colour = match (b.option("colorByDirection", false), leg >= 0.0) {
        (false, _) => b.filling(0.12),
        (true, true) => b.option_colour("upColor", faded(known(UP), 0.12)),
        (true, false) => b.option_colour("downColor", faded(known(DOWN), 0.12)),
    };
    b.fill(&[from, to, third], colour, true);
    if b.option("showBorder", true) {
        let pen = b.pen(0.5);
        b.trace(&[from, to, third], pen, true);
        let side = Pen {
            colour: faded(pen.colour, 0.6),
            width: 1.0,
            dash: Dash::Dashed,
        };
        b.trace(&[from, third], side, true);
    }
    if b.option("showLabels", true) {
        let back = number("price3").unwrap_or(second) - second;
        let ratio = if leg == 0.0 {
            0.0
        } else {
            (back / leg).abs() * 100.0
        };
        let ink = b.drawing.ink();
        b.label(Label {
            text: &b.plane.distance_text(leg.abs()),
            at: from.middle(to).moved(0.0, -6.0),
            align: (Align::Middle, Align::End),
            size: 10.0,
            bold: false,
            colour: ink,
            card: None,
        });
        let (away, align) = if third.y >= to.y {
            (8.0, Align::Start)
        } else {
            (-8.0, Align::End)
        };
        b.label(Label {
            text: &format!("{ratio:.1}%"),
            at: third.moved(0.0, away),
            align: (Align::Middle, align),
            size: 11.0,
            bold: false,
            colour: text_on(ink),
            card: Some(ink),
        });
    }
    b.knobs(&TimeKey::ALL);
    Some(())
}
