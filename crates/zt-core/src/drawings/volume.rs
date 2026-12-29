//! What was traded where: the average price from a point on, and the volume at each price.
//! Both count with the candles of the chart.
use super::{
    faded,
    gann::short,
    geometry::{pt, Pt, Zone},
    options::Options,
    pitchforks::source,
    shape::{Align, Builder, Grip, Pen, TimeKey},
    Colour, Dash,
};
use crate::market::Candle;

const GREY: Colour = [0.471, 0.482, 0.525, 1.0];
const MOST_ROWS: usize = 2_000;
/// So many steps at most for the lines that show how a profile came about.
const MOST_STEPS: usize = 1_000_000;

/// The volume of a candle; every one counts the same where no volume is known.
fn weigh(candles: &[Candle]) -> impl Fn(&Candle) -> f64 {
    let known = candles.iter().any(|one| one.volume > 0.0);
    move |one| if known { one.volume.max(0.0) } else { 1.0 }
}

/// The average price so far at each candle, and how far prices lie from it.
fn averages(candles: &[Candle], name: &str) -> Vec<(usize, f64, f64)> {
    let volume = weigh(candles);
    let (mut sum, mut squares, mut total) = (0.0, 0.0, 0.0);
    let mut all = Vec::with_capacity(candles.len());
    for (at, one) in candles.iter().enumerate() {
        let (price, volume) = (source(one, name), volume(one));
        sum += price * volume;
        squares += price * price * volume;
        total += volume;
        if total > 0.0 {
            let average: f64 = sum / total;
            let spread: f64 = squares / total - average * average;
            all.push((at, average, spread.max(0.0).sqrt()));
        }
    }
    all
}

pub fn average(b: &mut Builder<'_, '_>) -> Option<()> {
    let options = Options::of(b.drawing);
    let plane = b.plane;
    let from = plane.first_from(b.drawing.number("time")?);
    let grip = Grip::Point(Some(TimeKey::First), None);
    let mut all = averages(&plane.candles[from..], options.word("source"));
    let Some((first, last)) = all.first().copied().zip(all.last().copied()) else {
        let at = b.anchor(TimeKey::First)?;
        b.trace(&[at, at.moved(1.0, 0.0)], b.pen(0.5), true);
        b.knob(grip, at);
        return Some(());
    };
    let x_of = |at: usize| plane.view.x_of((from + at) as f64);
    b.knob(grip, pt(x_of(first.0), plane.y_of(first.1)));
    // One more at each side, so the line runs on to the edges.
    let before = all.partition_point(|one| x_of(one.0) < 0.0);
    let after = all.partition_point(|one| x_of(one.0) <= b.width());
    all.truncate((after + 1).min(all.len()));
    let all = all.split_off(before.saturating_sub(1).min(all.len()));
    let line = |times: f64| -> Vec<Pt> {
        let place = |one: &(usize, f64, f64)| pt(x_of(one.0), plane.y_of(one.1 + times * one.2));
        all.iter().map(place).collect()
    };
    let middle = line(0.0);
    let mut bands: Vec<(Pen, f64)> = ["band1", "band2", "band3"]
        .into_iter()
        .filter_map(|key| {
            let times = options.number(&format!("{key}Multiplier"), 0.1, 10.0);
            Some((options.switched(key)?, times))
        })
        .collect();
    bands.sort_by(|one, other| one.1.total_cmp(&other.1));
    let strength = options.number("bandFillOpacity", 0.0, 100.0) / 100.0;
    for side in [1.0, -1.0] {
        let mut inner = middle.clone();
        for (pen, times) in &bands {
            let outer = line(times * side);
            if options.flag("fillBands") {
                b.strip(&inner, &outer, faded(pen.colour, strength));
            }
            b.trace(&outer, *pen, true);
            inner = outer;
        }
    }
    let pen = b.pen(0.5);
    b.trace(&middle, pen, true);
    if let Some(end) = middle.last().filter(|_| options.flag("priceLabel")) {
        let text = format!("VWAP {}", plane.price_text(last.1));
        let at = pt(end.x.min(b.width()) - 4.0, end.y - 6.0);
        let align = (Align::End, Align::End);
        b.plate(&text, at, align, 10.0, b.drawing.ink());
    }
    Some(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Row {
    up: f64,
    down: f64,
}

impl Row {
    fn whole(self) -> f64 {
        self.up + self.down
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Profile {
    low: f64,
    step: f64,
    rows: Vec<Row>,
    /// The row with the most volume.
    peak: usize,
}

impl Profile {
    /// `step` is the height of a row, or `count` how many there are.
    fn empty(candles: &[Candle], count: usize, step: Option<f64>) -> Self {
        let low = candles.iter().map(|one| one.low).fold(f64::MAX, f64::min);
        let high = candles.iter().map(|one| one.high).fold(f64::MIN, f64::max);
        let wanted = step.map(|step| (((high - low) / step - 1e-9).ceil().max(1.0), step));
        let (count, step) = match wanted {
            Some((count, step)) if count <= MOST_ROWS as f64 => (count as usize, step),
            Some(_) => (MOST_ROWS, (high - low) / MOST_ROWS as f64),
            None => (count, (high - low) / count as f64),
        };
        Self {
            low,
            step: if step > 0.0 { step } else { 1.0 },
            rows: vec![Row::default(); count],
            peak: 0,
        }
    }

    /// Shares a candle among the rows it went through.
    fn add(&mut self, one: &Candle, volume: f64) {
        let last = self.rows.len() - 1;
        let row = |price: f64| ((price - self.low) / self.step).floor().max(0.0) as usize;
        let (from, to) = (row(one.low).min(last), row(one.high).min(last));
        let span = one.high - one.low;
        for at in from..=to {
            let low = self.price(at as f64);
            let share = match span > 0.0 {
                true => (one.high.min(low + self.step) - one.low.max(low)) / span,
                false => 1.0 / (to - from + 1) as f64,
            };
            let part = volume * share.max(0.0);
            if one.close >= one.open {
                self.rows[at].up += part;
            } else {
                self.rows[at].down += part;
            }
            let (own, peak) = (self.rows[at].whole(), self.rows[self.peak].whole());
            if own > peak || (own == peak && at < self.peak) {
                self.peak = at;
            }
        }
    }

    fn price(&self, row: f64) -> f64 {
        self.low + row * self.step
    }

    /// The rows around the peak that hold this part of the volume.
    fn area(&self, part: f64) -> (usize, usize) {
        let whole: f64 = self.rows.iter().map(|one| one.whole()).sum();
        let (mut low, mut high) = (self.peak, self.peak);
        let mut held = self.rows[self.peak].whole();
        while held < whole * part && (low > 0 || high + 1 < self.rows.len()) {
            let below = low.checked_sub(1).map_or(-1.0, |at| self.rows[at].whole());
            let above = self.rows.get(high + 1).map_or(-1.0, |one| one.whole());
            if above >= below {
                high += 1;
                held += above;
            } else {
                low -= 1;
                held += below;
            }
        }
        (low, high)
    }
}

/// A volume in a few letters: 1.2K, 3.4M.
fn amount(value: f64) -> String {
    let size = value.abs();
    let sign = if value < 0.0 { "−" } else { "" };
    for (unit, name) in [(1e9, "B"), (1e6, "M"), (1e3, "K")] {
        if size >= unit {
            let part = size / unit;
            let digits = usize::from(part < 100.0);
            return format!("{sign}{part:.digits$}{name}");
        }
    }
    match size >= 10.0 {
        true => format!("{sign}{}", size.round()),
        false => format!("{sign}{}", short(size, 1)),
    }
}

/// The steps a value went through while the candles came in.
struct Growth {
    peak: Vec<Pt>,
    high: Vec<Pt>,
    low: Vec<Pt>,
}

fn onto(line: &mut Vec<Pt>, at: Pt) {
    if let Some(last) = line.last() {
        line.push(pt(at.x, last.y));
    }
    line.push(at);
}

/// `fixed` runs between two points, the other from one to the newest candle.
pub fn profile(b: &mut Builder<'_, '_>, fixed: bool) -> Option<()> {
    let options = Options::of(b.drawing);
    let plane = b.plane;
    let first = b.drawing.number("time")?;
    let mut x = (b.x_of(TimeKey::First)?, None);
    let mut range = plane.first_from(first)..plane.candles.len();
    if fixed {
        let second = b.drawing.number("time2")?;
        x.1 = Some(b.x_of(TimeKey::Second)?);
        range = plane.between(first.min(second), first.max(second));
    }
    let candles = &plane.candles[range.clone()];
    if candles.is_empty() {
        let from = b.anchor(TimeKey::First)?;
        let to = b.anchor(TimeKey::Second).unwrap_or(from);
        let dash = Dash::Dashed;
        b.trace(&[from, to], Pen { dash, ..b.pen(0.5) }, true);
        b.knobs(&TimeKey::ALL[..if fixed { 2 } else { 1 }]);
        return Some(());
    }
    let newest = plane.view.x_of(range.end as f64 - 1.0);
    let other = x.1.unwrap_or(newest);
    let (start, end) = (x.0.min(other), x.0.max(other));
    let size = options.number("rowSize", 1.0, 1_000.0);
    let tick = 10f64.powi(-(plane.decimals as i32));
    let step = (options.word("rowsLayout") == "ticks-per-row").then_some(size * tick);
    let mut profile = Profile::empty(candles, size.round() as usize, step);
    let part = options.number("valueAreaVolume", 1.0, 100.0) / 100.0;
    let grows = options.switched("developingPoc").is_some()
        || options.switched("developingValueArea").is_some();
    let stride = (candles.len() * profile.rows.len()).div_ceil(MOST_STEPS);
    let mut growth = Growth {
        peak: Vec::new(),
        high: Vec::new(),
        low: Vec::new(),
    };
    let volume = weigh(candles);
    for (at, one) in candles.iter().enumerate() {
        profile.add(one, volume(one));
        if grows && (at % stride == 0 || at + 1 == candles.len()) {
            let (low, high) = profile.area(part);
            let x = plane.view.x_of((range.start + at) as f64);
            let y = |row: f64| plane.y_of(profile.price(row));
            onto(&mut growth.peak, pt(x, y(profile.peak as f64 + 0.5)));
            onto(&mut growth.high, pt(x, y(high as f64 + 1.0)));
            onto(&mut growth.low, pt(x, y(low as f64)));
        }
    }
    let area = profile.area(part);
    let whole = Zone::around(
        pt(start, plane.y_of(profile.price(profile.rows.len() as f64))),
        pt(end, plane.y_of(profile.low)),
    );
    let percent = options.number("widthPercent", 1.0, 100.0);
    // Small ones stay readable.
    let wide = ((end - start) * percent / 100.0).max(48.0 * percent / 30.0);
    let (base, way) = match options.word("placement") {
        "right" => (end, -1.0),
        _ => (start, 1.0),
    };
    if options.flag("showHistogram") {
        rows(b, &options, &profile, area, (base, way, wide));
    }
    let left = start.min(base + way * wide);
    let right = end.max(base + way * wide);
    let edge = b.width().max(right);
    let y = |row: f64| plane.y_of(profile.price(row));
    if options.flag("showValueArea") {
        let on = options.flag("extendValueAreaRight");
        let to = if on { edge } else { right };
        for (key, row) in [("vah", area.1 as f64 + 1.0), ("val", area.0 as f64)] {
            if let Some(pen) = options.switched(key) {
                b.trace(&[pt(left, y(row)), pt(to, y(row))], pen, true);
            }
        }
    }
    if let Some(pen) = options.switched("poc") {
        let on = options.flag("extendPocRight");
        let to = if on { edge } else { right };
        let row = profile.peak as f64 + 0.5;
        b.trace(&[pt(left, y(row)), pt(to, y(row))], pen, true);
        if options.flag("pocLabel") {
            let x = if on { to.min(b.width() - 60.0) } else { to };
            let text = format!("POC {}", plane.price_text(profile.price(row)));
            let align = (Align::Start, Align::Middle);
            b.caption(&text, pt(x + 4.0, y(row)), align, 10.0, pen.colour);
        }
    }
    if let Some(pen) = options.switched("developingPoc") {
        b.trace(&growth.peak, pen, true);
    }
    if let Some(pen) = options.switched("developingValueArea") {
        b.trace(&growth.high, pen, true);
        b.trace(&growth.low, pen, true);
    }
    b.area(whole);
    let knob = |key| Grip::Point(Some(key), None);
    b.knob(knob(TimeKey::First), pt(x.0, whole.top));
    if let Some(second) = x.1 {
        let pen = Pen {
            colour: faded(b.pen(0.5).colour, 0.5),
            width: 1.0,
            dash: Dash::Dashed,
        };
        for x in [start, end] {
            b.trace(&[pt(x, whole.top), pt(x, whole.bottom)], pen, true);
        }
        b.knob(knob(TimeKey::Second), pt(second, whole.top));
    }
    Some(())
}

/// The bars of a profile; they begin at `base` and the longest is so wide.
fn rows(
    b: &mut Builder<'_, '_>,
    options: &Options,
    profile: &Profile,
    area: (usize, usize),
    (base, way, wide): (f64, f64, f64),
) {
    let mode = options.word("volume");
    let parts = |row: Row| match mode {
        "total" => [row.whole(), 0.0],
        "delta" => [(row.up - row.down).max(0.0), (row.down - row.up).max(0.0)],
        _ => [row.up, row.down],
    };
    let most = profile.rows.iter().map(|one| parts(*one).iter().sum());
    let most = most.fold(0.0, f64::max);
    if most <= 0.0 {
        return;
    }
    let outside = ["upColor", "downColor"].map(|key| options.colour(key));
    let inside = ["valueAreaUpColor", "valueAreaDownColor"].map(|key| options.colour(key));
    for (at, row) in profile.rows.iter().enumerate() {
        let y = |row: usize| b.plane.y_of(profile.price(row as f64));
        let (top, bottom) = (y(at + 1).min(y(at)), y(at + 1).max(y(at)));
        if bottom < 0.0 || top > b.height() {
            continue;
        }
        let within = options.flag("showValueArea") && (area.0..=area.1).contains(&at);
        let colours = if within { inside } else { outside };
        let mut off = 0.0;
        for (value, colour) in parts(*row).into_iter().zip(colours) {
            let long = value / most * wide;
            if long > 0.0 {
                let upper = top + 0.5;
                let from = pt(base + way * off, upper);
                let to = pt(base + way * (off + long), (bottom - 0.5).max(upper + 1.0));
                b.band(Zone::around(from, to), (colour, colour), false);
                off += long;
            }
        }
        if options.flag("showValues") && bottom - top >= 8.0 {
            let value = match mode {
                "delta" => row.up - row.down,
                _ => row.whole(),
            };
            let side = if way > 0.0 { Align::Start } else { Align::End };
            let at = pt(base + way * (off + 3.0), (top + bottom) * 0.5);
            b.caption(&amount(value), at, (side, Align::Middle), 9.0, GREY);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::market::UtcSeconds;

    fn candle(at: i64, open: f64, close: f64, volume: f64) -> Candle {
        Candle {
            time: UtcSeconds::new(at).unwrap(),
            open,
            high: open.max(close),
            low: open.min(close),
            close,
            volume,
        }
    }

    #[test]
    fn the_average_is_weighed_by_volume() {
        let all = [candle(60, 10.0, 10.0, 1.0), candle(120, 20.0, 20.0, 3.0)];
        let found = averages(&all, "close");
        assert_eq!(found[0], (0, 10.0, 0.0));
        assert_eq!(found[1].1, 17.5);
        assert!((found[1].2 - 18.75_f64.sqrt()).abs() < 1e-9);
        let blind = all.map(|one| Candle { volume: 0.0, ..one });
        assert_eq!(averages(&blind, "close")[1].1, 15.0);
    }

    #[test]
    fn volume_is_shared_among_the_rows_of_a_candle() {
        let all = [candle(60, 0.0, 4.0, 8.0), candle(120, 2.0, 1.0, 2.0)];
        let mut profile = Profile::empty(&all, 4, None);
        for one in &all {
            profile.add(one, one.volume);
        }
        let up: Vec<f64> = profile.rows.iter().map(|one| one.up).collect();
        assert_eq!(up, [2.0, 2.0, 2.0, 2.0]);
        assert_eq!(profile.rows[1].down, 2.0);
        assert_eq!(profile.peak, 1);
        assert_eq!(profile.area(0.4), (1, 1));
        assert_eq!(profile.area(0.5), (1, 2));
        assert_eq!(profile.area(1.0), (0, 3));
    }

    #[test]
    fn rows_can_have_a_height() {
        let all = [candle(60, 0.0, 1.0, 1.0)];
        assert_eq!(Profile::empty(&all, 24, Some(0.1)).rows.len(), 10);
        assert_eq!(Profile::empty(&all, 24, Some(1e-6)).rows.len(), MOST_ROWS);
    }

    #[test]
    fn amounts_are_short() {
        assert_eq!(amount(1_250.0), "1.2K");
        assert_eq!(amount(340_000_000.0), "340M");
        assert_eq!(amount(-12.4), "−12");
        assert_eq!(amount(2.5), "2.5");
    }
}
