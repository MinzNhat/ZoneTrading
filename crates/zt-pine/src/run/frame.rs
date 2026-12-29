//! `indicator(timeframe = …, timeframe_gaps = …)`: the whole script runs on a higher
//! timeframe built from the chart's own candles, and its outputs come back to chart bars as
//! `request.security` with lookahead off shows them. A higher bar's values sit on the chart
//! bar where it closes (the last loaded bar for a forming one); the other bars are `na`, or
//! repeat the last closed value with `timeframe_gaps = false`. Bar places of drawings move to
//! the chart bar where their bar closes, or opens for drawings placed by time.
use crate::library::time::{days_from_civil, period_seconds};
use crate::{Declaration, Output};
use zt_core::market::{Candle, UtcSeconds};
use zt_core::time::clock::CivilTime;

/// Monday 1970-01-05: weeks start on Mondays.
const WEEK_ZERO: i64 = 4 * 86_400;
const MONTH: i64 = 2_592_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// As the script wrote it, for `timeframe.period`.
    pub period: String,
    /// The seconds of one higher bar, as its feed is keyed.
    pub seconds: i64,
    gaps: bool,
}

/// The declared timeframe when it is valid and higher than the chart's.
pub fn frame_of(declaration: &Declaration, chart_period: &str) -> Option<Frame> {
    let period = declaration.timeframe.trim();
    if declaration.kind != "indicator" || period.is_empty() {
        return None;
    }
    let unit = period.trim_start_matches(|c: char| c.is_ascii_digit());
    let seconds = match unit {
        "" | "S" | "D" | "W" | "M" => period_seconds(period),
        "H" => period_seconds(period.trim_end_matches('H')) * 60,
        _ => return None,
    };
    (seconds > period_seconds(chart_period)).then(|| Frame {
        period: period.to_string(),
        seconds,
        gaps: declaration.timeframe_gaps,
    })
}

/// The open of the higher bar holding this time. `shift` moves the bars' edges off midnight
/// UTC, where a broker's own feed has them (a 4h feed on server time opens at 01:00 UTC…).
fn bucket(time: i64, frame: &Frame, shift: i64) -> i64 {
    if frame.seconds >= MONTH {
        let civil =
            CivilTime::from_utc(UtcSeconds::new(time).unwrap_or(UtcSeconds::new(0).expect("zero")));
        let count = (frame.seconds / MONTH).max(1);
        let first = (civil.year * 12 + civil.month - 1).div_euclid(count) * count;
        return days_from_civil(first.div_euclid(12), first.rem_euclid(12) + 1, 1) * 86_400;
    }
    let span = frame.seconds;
    let zero = if span % 604_800 == 0 {
        WEEK_ZERO
    } else {
        shift
    };
    (time - zero).div_euclid(span) * span + zero
}

/// How the higher bars sit on the chart's.
pub struct Mapping {
    /// The higher candles.
    pub candles: Vec<Candle>,
    /// Higher bars from the feed before the chart's first one: they have no chart bar.
    skip: usize,
    /// Per higher bar on the chart: the chart bar where it closes, and where it opens.
    closes: Vec<usize>,
    opens: Vec<usize>,
    /// Per chart bar: the higher bar whose values it shows.
    source: Vec<Option<usize>>,
    /// Chart bars per higher bar, for places past the data.
    ratio: f64,
}

/// The higher bars of these chart candles. `history`, the feed of the chart's own symbol on
/// the higher interval, supplies the bars before the chart's first one (so a 4h script on a
/// 1m chart has its full history, as TradingView's), and the first chart bar's own bar when
/// the chart starts inside it.
pub fn map(
    candles: &[Candle],
    frame: &Frame,
    chart_period: &str,
    history: Option<&[Candle]>,
) -> Mapping {
    // The feed's bars set where the higher bars start, so the chart's candles fall in the
    // same bars as the feed's and every chart interval builds the same series.
    let shift = match (history.and_then(|h| h.last()), frame.seconds) {
        (Some(last), span) if span < 604_800 => last.time.value().rem_euclid(span),
        _ => 0,
    };
    let bucket = |time: i64| bucket(time, frame, shift);
    let first = candles.first().map(|c| bucket(c.time.value()));
    let mut prefix: Vec<Candle> = match (history, first) {
        (Some(history), Some(first)) => history
            .iter()
            .filter(|c| bucket(c.time.value()) <= first)
            .copied()
            .collect(),
        _ => Vec::new(),
    };
    let joined = match prefix.last() {
        Some(last) if Some(bucket(last.time.value())) == first => prefix.pop(),
        _ => None,
    };
    let skip = prefix.len();
    let mut higher: Vec<Candle> = Vec::new();
    let (mut closes, mut opens, mut owner) = (Vec::new(), Vec::new(), Vec::new());
    let mut start = None;
    for (at, c) in candles.iter().enumerate() {
        let open = bucket(c.time.value());
        if start != Some(open) {
            start = Some(open);
            let bar = match (&joined, higher.is_empty()) {
                // The chart starts inside this bar: its open, high and low so far come
                // from the feed, its close from the chart.
                (Some(whole), true) => Candle {
                    time: UtcSeconds::new(open).unwrap_or(c.time),
                    high: whole.high.max(c.high),
                    low: whole.low.min(c.low),
                    close: c.close,
                    volume: whole.volume.max(c.volume),
                    ..*whole
                },
                _ => Candle {
                    time: UtcSeconds::new(open).unwrap_or(c.time),
                    ..*c
                },
            };
            higher.push(bar);
            closes.push(at);
            opens.push(at);
        } else if let Some(last) = higher.last_mut() {
            last.high = last.high.max(c.high);
            last.low = last.low.min(c.low);
            last.close = c.close;
            last.volume += c.volume;
            *closes.last_mut().expect("a bar") = at;
        }
        owner.push(higher.len() - 1);
    }
    // A closed higher bar the feed has is the feed's own: the chart's candles may not reach
    // its open (a chart that starts later) or hold all its ticks. The forming bar keeps the
    // chart's latest close on the feed's range so far.
    if let Some(history) = history {
        let feed: std::collections::HashMap<i64, &Candle> =
            history.iter().map(|c| (c.time.value(), c)).collect();
        let last = higher.len().saturating_sub(1);
        for (at, bar) in higher.iter_mut().enumerate() {
            let Some(whole) = feed.get(&bar.time.value()) else {
                continue;
            };
            *bar = match at == last {
                false => **whole,
                true => Candle {
                    high: whole.high.max(bar.high),
                    low: whole.low.min(bar.low),
                    close: bar.close,
                    volume: whole.volume.max(bar.volume),
                    ..**whole
                },
            };
        }
    }
    let source = owner
        .iter()
        .enumerate()
        .map(|(at, &bar)| match closes[bar] == at {
            true => Some(skip + bar),
            false if frame.gaps => None,
            false => (skip + bar).checked_sub(1),
        })
        .collect();
    let chart = period_seconds(chart_period).max(1);
    prefix.extend(higher);
    Mapping {
        candles: prefix,
        skip,
        closes,
        opens,
        source,
        ratio: (frame.seconds as f64 / chart as f64).round().max(1.0),
    }
}

impl Mapping {
    /// The chart place of a higher bar place.
    fn place(&self, at: f64, by_time: bool) -> f64 {
        if !at.is_finite() || self.closes.is_empty() {
            return at;
        }
        let anchors = if by_time { &self.opens } else { &self.closes };
        let last = anchors.len() - 1;
        let at = at - self.skip as f64;
        let whole = at.floor();
        let part = at - whole;
        if whole < 0.0 {
            return anchors[0] as f64 + at * self.ratio;
        }
        let whole = whole as usize;
        match whole <= last {
            true => anchors[whole] as f64 + part * self.ratio,
            false => anchors[last] as f64 + (at - last as f64) * self.ratio,
        }
    }

    fn spread<T: Clone>(&self, values: &[T], empty: T) -> Vec<T> {
        let pick = |at: &Option<usize>| at.and_then(|at| values.get(at).cloned());
        self.source
            .iter()
            .map(|at| pick(at).unwrap_or_else(|| empty.clone()))
            .collect()
    }

    /// The higher run's outputs on chart bars.
    pub fn remap(&self, mut out: Output) -> Output {
        for plot in &mut out.plots {
            plot.values = self.spread(&plot.values, f64::NAN);
            plot.colours = self.spread(&plot.colours, None);
        }
        for fill in &mut out.fills {
            fill.colours = self.spread(&fill.colours, None);
        }
        out.backgrounds = self.spread(&out.backgrounds, None);
        out.forced_backgrounds = self.spread(&out.forced_backgrounds, None);
        out.bar_colours = self.spread(&out.bar_colours, None);
        out.shapes.retain(|shape| shape.bar >= self.skip);
        for shape in &mut out.shapes {
            let at = shape.bar - self.skip;
            shape.bar = self.closes.get(at).copied().unwrap_or(shape.bar);
        }
        for candle in &mut out.candle_plots {
            candle.bars = self.spread(&candle.bars, None);
            candle.colours = self.spread(&candle.colours, None);
            candle.wicks = self.spread(&candle.wicks, None);
            candle.borders = self.spread(&candle.borders, None);
        }
        for label in out.labels.iter_mut().flatten() {
            label.bar = self.place(label.bar, label.by_time);
        }
        for line in out.lines.iter_mut().flatten() {
            line.from.0 = self.place(line.from.0, line.by_time);
            line.to.0 = self.place(line.to.0, line.by_time);
        }
        for one in out.boxes.iter_mut().flatten() {
            one.left = self.place(one.left, one.by_time);
            one.right = self.place(one.right, one.by_time);
        }
        for one in out.positions.iter_mut().flatten() {
            one.x1 = self.place(one.x1, one.by_time);
            one.x2 = self.place(one.x2, one.by_time);
        }
        for polyline in out.polylines.iter_mut().flatten() {
            for point in &mut polyline.points {
                point.0 = self.place(point.0, false);
            }
        }
        out
    }
}
