//! What moving a knob or a whole drawing changes in it.
use super::{
    build::{set_origin, set_path},
    geometry::{pt, Pt},
    number,
    plane::{Anchor, Plane},
    position, position_levels,
    shape::{anchor_of, path_of, Grip, PriceKey, TimeKey},
    Drawing, Kind,
};
use serde_json::Value;

/// The same price so many points lower.
fn lowered(plane: &Plane<'_>, price: f64, dy: f64) -> f64 {
    if dy == 0.0 {
        return price;
    }
    price + plane.price_at(dy) - plane.price_at(0.0)
}

fn shifted(
    plane: &Plane<'_>,
    anchor: &Anchor,
    created: Option<&str>,
    by: (f64, f64),
) -> Option<Anchor> {
    let price = lowered(plane, anchor.price, by.1);
    if by.0 == 0.0 {
        return Some(Anchor::new(anchor.time, price));
    }
    let x = plane.place_of(anchor, created)?;
    Some(Anchor::new(plane.time_at(x + by.0)?, price))
}

/// Moves the card of a note; its point stays.
fn offset(drawing: &Drawing, by: (f64, f64)) -> Drawing {
    let mut next = drawing.clone();
    for (key, fallback, by) in [
        ("offsetX", 28.0, by.0),
        ("offsetY", -28.0, by.1),
        ("connectorX", 28.0, by.0),
        ("connectorY", -28.0, by.1),
    ] {
        let old = drawing.number(&format!("noteSettings/{key}"));
        let moved = number(old.unwrap_or(fallback) + by);
        next.set_in("noteSettings", key, moved);
    }
    next
}

/// Moves the whole drawing by so many points.
pub fn shift(drawing: &Drawing, plane: &Plane<'_>, by: (f64, f64)) -> Option<Drawing> {
    let created = drawing.word("createdTf");
    let mut next = drawing.clone();
    let mut by = by;
    match drawing.kind() {
        Kind::Horizontal => by.0 = 0.0,
        Kind::Vertical => by.1 = 0.0,
        Kind::Note | Kind::PriceNote => return Some(offset(drawing, by)),
        Kind::Path => {
            let points: Option<Vec<Anchor>> = path_of(drawing)
                .iter()
                .map(|one| shifted(plane, one, created, by))
                .collect();
            set_path(&mut next, &points?);
            return Some(next);
        }
        Kind::Position => {
            // Its width stays the same number of seconds.
            let first = anchor_of(drawing, TimeKey::First)?;
            let moved = shifted(plane, &first, created, by)?;
            let later = moved.time - first.time;
            next.set_number("time2", drawing.number("time2")? + later);
            next.set_number("time", moved.time);
            for key in ["price", "stopPrice", "targetPrice"] {
                if let Some(price) = drawing.number(key) {
                    next.set_number(key, lowered(plane, price, by.1));
                }
            }
            let delta = lowered(plane, 0.0, by.1);
            position_levels::shift_levels(&mut next, delta);
            return Some(next);
        }
        _ => {}
    }
    for key in TimeKey::ALL {
        let name = key.price().as_str();
        if let Some(anchor) = anchor_of(drawing, key) {
            let moved = shifted(plane, &anchor, created, by)?;
            next.set_number(key.as_str(), moved.time);
            next.set_number(name, moved.price);
        } else if let Some(price) = drawing.number(name) {
            next.set_number(name, lowered(plane, price, by.1));
        }
    }
    if by != (0.0, 0.0) {
        next.remove("candleAnchors");
    }
    Some(next)
}

/// A side that goes on beyond its point and is dragged there. Pulled sideways it ends where the
/// pointer is; whether it still goes on after that.
fn goes_on(
    next: &mut Drawing,
    plane: &Plane<'_>,
    key: TimeKey,
    at: &Anchor,
    sideways: bool,
) -> bool {
    let reach = next.reach();
    let pair = match next.kind() {
        Kind::Extension => (TimeKey::Second, TimeKey::Third),
        Kind::Trendline | Kind::Rectangle | Kind::Fibonacci | Kind::Position => {
            (TimeKey::First, TimeKey::Second)
        }
        _ => return false,
    };
    if key != pair.0 && key != pair.1 {
        return false;
    }
    let time = |key: TimeKey| next.number(key.as_str()).unwrap_or_default();
    let right = (key == pair.1) == (time(pair.0) <= time(pair.1));
    // A trend line goes on from its own end point; the others from their right side.
    let trend = next.word("type") == Some("trendline");
    let ahead = reach.ahead.is_some() && if trend { key == pair.1 } else { right };
    if !ahead && !(if right { reach.right } else { reach.left }) {
        return false;
    }
    if !sideways {
        return true;
    }
    let fib = next.kind().is_fib();
    let mut put = |key: &str, value: Value| match fib {
        true => next.set_in("fibSettings", key, value),
        false => next.set(key, value),
    };
    if ahead {
        let newest = plane.candles.len() as f64 - 1.0;
        let bars = plane.index_of(at.time).unwrap_or(newest) - newest;
        if bars >= 0.0 {
            put("extendBars", number(bars.round()));
            return true;
        }
        put("extendFromCurrent", false.into());
    }
    let flag = if right { "extendRight" } else { "extendLeft" };
    put(flag, false.into());
    false
}

/// The edge of the plot was pulled: the point itself turns along around the other end.
fn turned(drawing: &Drawing, plane: &Plane<'_>, key: TimeKey, to: Pt) -> Option<f64> {
    let other = match key {
        TimeKey::First => TimeKey::Second,
        _ => TimeKey::First,
    };
    let created = drawing.word("createdTf");
    let place = |key| {
        let anchor = anchor_of(drawing, key)?;
        let x = plane.place_of(&anchor, created)?;
        Some(pt(x, plane.y_of(anchor.price)))
    };
    let (own, other) = (place(key)?, place(other)?);
    let slope = (to.y - other.y) / (to.x - other.x);
    let y = other.y + (own.x - other.x) * slope;
    y.is_finite().then(|| plane.price_at(y))
}

/// A corner of a sticker sets its size, the knob above it its angle, both around its centre.
fn sticker_drag(drawing: &Drawing, plane: &Plane<'_>, grip: Grip, to: Pt) -> Option<Drawing> {
    let anchor = anchor_of(drawing, TimeKey::First)?;
    let x = plane.place_of(&anchor, drawing.word("createdTf"))?;
    let centre = pt(x, plane.y_of(anchor.price));
    let (dx, dy) = (to.x - centre.x, to.y - centre.y);
    let mut next = drawing.clone();
    if grip == Grip::Turn {
        // Upright when the knob is straight above the centre.
        let angle = dx.atan2(-dy);
        next.set_number("angle", (angle * 1_000.0).round() / 1_000.0);
    } else {
        // A corner lies half a diagonal from the centre.
        let side = dx.hypot(dy) * std::f64::consts::SQRT_2;
        let side = side.clamp(
            super::annotations::STICKER_LEAST,
            super::annotations::STICKER_MOST,
        );
        let scale = side / super::annotations::sticker_base(drawing);
        next.set_number("stickerScale", (scale * 1_000.0).round() / 1_000.0);
    }
    Some(next)
}

/// Puts a knob at a place. The pointer went from one point to the other, and `at` is where it
/// is now as an anchor, after the magnet.
pub fn drag(
    drawing: &Drawing,
    plane: &Plane<'_>,
    grip: Grip,
    (from, to): (Pt, Pt),
    at: &Anchor,
) -> Option<Drawing> {
    let by = (to.x - from.x, to.y - from.y);
    let mut next = drawing.clone();
    let (time, price) = match grip {
        Grip::Body => return shift(drawing, plane, by),
        Grip::Card => return Some(offset(drawing, by)),
        Grip::Scale | Grip::Turn => return sticker_drag(drawing, plane, grip, to),
        Grip::Path(index) => {
            let mut points = path_of(drawing);
            *points.get_mut(index)? = at.clone();
            set_path(&mut next, &points);
            return Some(next);
        }
        Grip::Point(time, price) => (time, price),
    };
    let beyond = time.filter(|key| goes_on(&mut next, plane, *key, at, by.0.abs() >= 1.0));
    if let Some(key) = time.filter(|_| beyond.is_none()) {
        next.set_number(key.as_str(), at.time);
        set_origin(&mut next, key.as_str(), at);
    }
    let Some(key) = price else {
        return Some(next);
    };
    match (drawing.kind(), key, beyond) {
        (Kind::Position, PriceKey::Stop, _) => position::move_stop(&mut next, at.price),
        (Kind::Position, PriceKey::Target, _) => position::move_target(&mut next, at.price),
        (Kind::Position, PriceKey::BreakEven, _) => {
            position_levels::move_be_target(&mut next, at.price);
        }
        (Kind::Position, PriceKey::PartialTarget(index), _) => {
            position_levels::move_partial_target(&mut next, index, at.price);
        }
        (Kind::Position, ..) => position::move_entry(&mut next, at.price),
        (Kind::Trendline, key, Some(end)) => {
            next.set_number(key.as_str(), turned(drawing, plane, end, to)?);
        }
        (Kind::Channel | Kind::FibChannel, PriceKey::Third, _) if time == Some(TimeKey::Second) => {
            let first = drawing.number("price")?;
            let second = drawing.number("price2")?;
            next.set_number("price3", first + (at.price - second));
        }
        (Kind::DisjointChannel, PriceKey::Third, _) if time == Some(TimeKey::Second) => {
            let first = drawing.number("price")?;
            let second = drawing.number("price2")?;
            next.set_number("price3", at.price + (second - first));
        }
        _ => next.set_number(key.as_str(), at.price),
    }
    Some(next)
}
