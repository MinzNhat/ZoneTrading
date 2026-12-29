//! Where a time and a price lie on the plot. A time between two candles, or beyond the loaded
//! ones, has a place too: drawings come from other intervals and reach into the future.
use super::{
    anchor,
    geometry::{pt, Pt},
};
use crate::layout::viewport::{PriceScale, Viewport};
use crate::market::Candle;

/// The chart the drawings are on: its candles and how they are laid out in pixels.
pub struct Plane<'a> {
    /// The candles, oldest first.
    pub candles: &'a [Candle],
    /// Seconds of one candle.
    pub bar: i64,
    /// Interval of the candles, such as `1h`.
    pub timeframe: &'a str,
    /// Where the candles are across.
    pub view: Viewport,
    /// Where prices are up and down.
    pub scale: PriceScale,
    /// Digits after the decimal point of prices.
    pub decimals: usize,
    /// What the axis adds to the broker's prices.
    pub offset: f64,
    /// What a rising candle looks like.
    pub up: super::Colour,
}

impl Plane<'_> {
    /// Width of the plot in pixels.
    pub fn width(&self) -> f64 {
        self.view.width
    }

    /// Height of the plot in pixels.
    pub fn height(&self) -> f64 {
        self.scale.height
    }

    fn time_of(&self, index: usize) -> f64 {
        self.candles[index].time.value() as f64
    }

    /// The first candle at this time or later.
    pub(super) fn first_from(&self, time: f64) -> usize {
        let before = |one: &Candle| (one.time.value() as f64) < time;
        self.candles.partition_point(before)
    }

    /// The candles from one time to another, both with them.
    pub(super) fn between(&self, from: f64, to: f64) -> std::ops::Range<usize> {
        let first = self.first_from(from);
        let after = |one: &Candle| (one.time.value() as f64) <= to;
        first..self.candles.partition_point(after).max(first)
    }

    /// A point that way, beyond every edge of the plot.
    pub(super) fn beyond(&self, from: Pt, way: Pt) -> Pt {
        let long = way.x.hypot(way.y);
        if long < 1e-6 {
            return from;
        }
        let far = (self.width() + self.height()) * 2.0 / long;
        from.moved(way.x * far, way.y * far)
    }

    /// A line that goes on beyond its left or its right end.
    pub(super) fn lengthened(&self, from: Pt, to: Pt, (left, right): (bool, bool)) -> [Pt; 2] {
        let way = pt(to.x - from.x, to.y - from.y);
        let (first, last) = if from.x <= to.x {
            (left, right)
        } else {
            (right, left)
        };
        [
            if first {
                self.beyond(from, pt(-way.x, -way.y))
            } else {
                from
            },
            if last { self.beyond(to, way) } else { to },
        ]
    }

    /// Bar place of a moment in seconds, fractional between candles and beyond the newest.
    pub fn index_of(&self, time: f64) -> Option<f64> {
        let last = self.candles.len().checked_sub(1)?;
        let bar = self.bar.max(1) as f64;
        if time <= self.time_of(0) {
            return Some((time - self.time_of(0)) / bar);
        }
        if time >= self.time_of(last) {
            return Some(last as f64 + (time - self.time_of(last)) / bar);
        }
        let next = self.first_from(time);
        let (from, to) = (self.time_of(next - 1), self.time_of(next));
        Some((next - 1) as f64 + (time - from) / (to - from).max(1.0))
    }

    /// Pixels across of a moment in seconds.
    pub fn x_of(&self, time: f64) -> Option<f64> {
        Some(self.view.x_of(self.index_of(time)?))
    }

    /// Pixels down of a price.
    pub fn y_of(&self, price: f64) -> f64 {
        self.scale.y_of(price)
    }

    /// Price at pixels down.
    pub fn price_at(&self, y: f64) -> f64 {
        self.scale.price_at(y)
    }

    /// Any moment, also inside a candle.
    pub fn moment_at(&self, x: f64) -> Option<f64> {
        let last = self.candles.len().checked_sub(1)?;
        let (index, bar) = (self.view.index_at(x), self.bar as f64);
        if index <= 0.0 {
            return Some(self.time_of(0) + index * bar);
        }
        if index >= last as f64 {
            return Some(self.time_of(last) + (index - last as f64) * bar);
        }
        let from = self.time_of(index as usize);
        let to = self.time_of(index as usize + 1);
        Some(from + (to - from) * index.fract())
    }

    /// The candle under a place, or the one there would be in the future.
    pub fn time_at(&self, x: f64) -> Option<f64> {
        let last = self.candles.len().checked_sub(1)? as f64;
        let index = self.view.index_at(x).round();
        let bar = self.bar as f64;
        Some(if index > last {
            self.time_of(last as usize) + (index - last) * bar
        } else if index < 0.0 {
            self.time_of(0) + index * bar
        } else {
            self.time_of(index as usize)
        })
    }

    /// The time and price at a point; `None` without candles.
    pub fn point_at(&self, at: Pt) -> Option<Anchor> {
        Some(Anchor::new(self.time_at(at.x)?, self.price_at(at.y)))
    }

    /// Where an anchor shows on this interval.
    pub fn place_of(&self, anchor: &Anchor, created: Option<&str>) -> Option<f64> {
        self.x_of(anchor::shown_time(self, anchor, created))
    }

    /// Bars to the right of the newest candle.
    pub fn ahead(&self, bars: f64) -> f64 {
        self.view.x_of(self.candles.len() as f64 - 1.0 + bars)
    }

    /// A price as the axis writes it, with its offset and digits.
    pub fn price_text(&self, price: f64) -> String {
        format!("{:.*}", self.decimals, price + self.offset)
    }

    /// A difference between two prices has no offset.
    pub fn distance_text(&self, distance: f64) -> String {
        format!("{:.*}", self.decimals, distance)
    }

    /// Centre of the plot.
    pub fn centre(&self) -> Pt {
        pt(self.width() * 0.5, self.height() * 0.5)
    }
}

/// The part of a candle an anchor was drawn at.
#[derive(Clone, Debug, PartialEq)]
pub struct Origin {
    pub time: f64,
    pub end: f64,
    pub field: Field,
    pub value: f64,
    pub price: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    High,
    Low,
    Open,
    Close,
}

impl Field {
    pub const ALL: [Self; 4] = [Self::High, Self::Low, Self::Open, Self::Close];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Low => "low",
            Self::Open => "open",
            Self::Close => "close",
        }
    }

    pub fn of(self, candle: &Candle) -> f64 {
        match self {
            Self::High => candle.high,
            Self::Low => candle.low,
            Self::Open => candle.open,
            Self::Close => candle.close,
        }
    }
}

/// One point of a drawing in time and price.
#[derive(Clone, Debug, PartialEq)]
pub struct Anchor {
    pub time: f64,
    pub price: f64,
    pub origin: Option<Origin>,
}

impl Anchor {
    pub fn new(time: f64, price: f64) -> Self {
        Self {
            time,
            price,
            origin: None,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(super) mod tests {
    use super::*;
    use crate::market::UtcSeconds;

    /// Hundred candles of a minute, ten pixels apart, and one price for each pixel.
    pub fn candles() -> Vec<Candle> {
        (0..100)
            .map(|at| Candle {
                time: UtcSeconds::new(60_000 + at * 60).unwrap(),
                open: 100.0,
                high: 110.0,
                low: 90.0,
                close: 105.0,
                volume: 1.0,
            })
            .collect()
    }

    pub fn plane(candles: &[Candle]) -> Plane<'_> {
        let view = Viewport {
            width: 1_000.0,
            spacing: 10.0,
            right: 100.0,
        };
        let scale = PriceScale {
            top: 200.0,
            bottom: 0.0,
            height: 200.0,
        };
        Plane {
            candles,
            bar: 60,
            timeframe: "1m",
            view,
            scale,
            decimals: 2,
            offset: 0.0,
            up: [0.0, 1.0, 0.0, 1.0],
        }
    }

    #[test]
    fn times_between_and_beyond_candles_have_a_place() {
        let candles = candles();
        let plane = plane(&candles);
        assert_eq!(plane.x_of(60_000.0), Some(0.0));
        assert_eq!(plane.x_of(60_030.0), Some(5.0));
        assert_eq!(plane.x_of(60_000.0 + 101.0 * 60.0), Some(1_010.0));
        assert_eq!(plane.x_of(59_940.0), Some(-10.0));
        assert_eq!(plane.time_at(13.0), Some(60_060.0));
        assert_eq!(plane.time_at(1_011.0), Some(60_000.0 + 101.0 * 60.0));
        assert_eq!(plane.moment_at(5.0), Some(60_030.0));
    }
}
