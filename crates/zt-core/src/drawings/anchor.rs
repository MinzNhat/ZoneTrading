//! A point drawn at a candle stays with that candle on every other interval: on a longer one it
//! moves to the candle around it, on a shorter one to the candle that made the same price.
//! Only the place on screen follows; what is saved never changes by itself.
use super::plane::{Anchor, Field, Origin, Plane};
use crate::market::{Candle, Timeframe};

fn same_price(one: f64, other: f64) -> bool {
    let size = one.abs().max(other.abs()).max(1.0);
    (one - other).abs() <= size * 1e-10
}

fn time_of(candle: &Candle) -> f64 {
    candle.time.value() as f64
}

/// Where a candle ends: at the next one, but not across a closed market.
pub fn end_of(plane: &Plane<'_>, index: usize) -> f64 {
    let time = time_of(&plane.candles[index]);
    let bar = plane.bar as f64;
    let next = plane.candles.get(index + 1).map(time_of);
    next.filter(|next| next - time <= bar * 1.5)
        .unwrap_or(time + bar)
}

fn around(plane: &Plane<'_>, time: f64) -> f64 {
    let after = plane.first_from(time);
    if plane.candles.get(after).map(time_of) == Some(time) {
        return time;
    }
    match after.checked_sub(1) {
        Some(index) if time < end_of(plane, index) => time_of(&plane.candles[index]),
        _ => time,
    }
}

impl Origin {
    fn is_of(&self, anchor: &Anchor) -> bool {
        anchor.time == self.time
            && same_price(anchor.price, self.price)
            && self.end > self.time
            && self.value.is_finite()
    }
}

/// An older drawing only tells its price: it was drawn at a candle when that is exactly the
/// highest, lowest, first or last one of it.
fn guessed(candles: &[Candle], price: f64) -> Option<Field> {
    let highest = candles.iter().map(|one| one.high).fold(f64::MIN, f64::max);
    let lowest = candles.iter().map(|one| one.low).fold(f64::MAX, f64::min);
    [
        (Field::High, highest),
        (Field::Low, lowest),
        (Field::Open, candles.first()?.open),
        (Field::Close, candles.last()?.close),
    ]
    .into_iter()
    .find(|(_, value)| same_price(price, *value))
    .map(|(field, _)| field)
}

pub fn shown_time(plane: &Plane<'_>, anchor: &Anchor, created: Option<&str>) -> f64 {
    let origin = anchor.origin.as_ref().filter(|one| one.is_of(anchor));
    let source = match origin {
        Some(origin) => origin.end - origin.time,
        None => created
            .and_then(Timeframe::parse)
            .map_or(0.0, |one| one.seconds() as f64),
    };
    let bar = plane.bar as f64;
    if plane.candles.is_empty() || source == 0.0 || source == bar {
        return anchor.time;
    }
    if source < bar {
        return around(plane, anchor.time);
    }
    if anchor.origin.is_some() && origin.is_none() {
        return anchor.time;
    }
    let end = origin.map_or(anchor.time + source, |one| one.end);
    let range = plane.first_from(anchor.time)..plane.first_from(end);
    let candles = plane.candles.get(range).unwrap_or_default();
    let value = origin.map_or(anchor.price, |one| one.value);
    let field = match origin {
        Some(origin) => Some(origin.field),
        None => guessed(candles, value),
    };
    let Some(field) = field else {
        return anchor.time;
    };
    let mut fitting = candles
        .iter()
        .filter(|one| same_price(field.of(one), value));
    let found = match field {
        Field::Close => fitting.next_back(),
        _ => fitting.next(),
    };
    found.map_or(anchor.time, time_of)
}

#[cfg(test)]
mod tests {
    use super::super::plane::tests::{candles, plane};
    use super::*;

    #[test]
    fn a_longer_interval_shows_it_at_the_candle_around_it() {
        let mut candles = candles();
        candles.retain(|one| one.time.value() % 300 == 0);
        let mut plane = plane(&candles);
        plane.bar = 300;
        let anchor = Anchor::new(60_120.0, 5.0);
        assert_eq!(shown_time(&plane, &anchor, Some("1m")), 60_000.0);
        assert_eq!(shown_time(&plane, &anchor, Some("5m")), 60_120.0);
    }

    #[test]
    fn a_shorter_interval_shows_it_at_the_candle_with_its_price() {
        let mut candles = candles();
        candles[3].high = 140.0;
        let plane = plane(&candles);
        let mut anchor = Anchor::new(60_000.0, 140.0);
        // Guessed from the price alone, as for older drawings.
        assert_eq!(shown_time(&plane, &anchor, Some("5m")), 60_180.0);
        anchor.price = 139.0;
        assert_eq!(shown_time(&plane, &anchor, Some("5m")), 60_000.0);
        // Known from the magnet, with a price of its own.
        anchor.origin = Some(Origin {
            time: 60_000.0,
            end: 60_300.0,
            field: Field::High,
            value: 140.0,
            price: 139.0,
        });
        assert_eq!(shown_time(&plane, &anchor, Some("5m")), 60_180.0);
        // Moved since: it belongs to no candle any more.
        anchor.time = 60_060.0;
        assert_eq!(shown_time(&plane, &anchor, Some("5m")), 60_060.0);
    }
}
