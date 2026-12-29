//! `ta.*`: each call keeps the values it was given, so it works on the series of its argument.
//! Moving averages that carry a value start from the simple mean of their first bars, as the
//! old app's built-in indicators do.
use crate::run::eval::{mix, Args, Done, Run, State, Value};
use std::rc::Rc;

mod levels;
mod stats;
mod trend;
mod volume;

pub use stats::{mode_of, percentile};
pub use volume::variable;

fn state(run: &mut Run, key: u64) -> &mut State {
    run.states.entry(key).or_default()
}

/// Gives the values so far, with `value` as the newest.
fn feed(run: &mut Run, key: u64, value: f64) -> &mut State {
    let bar = run.bar;
    let found = state(run, key);
    found.push(value, bar);
    found
}

fn window(buf: &[f64], length: usize) -> Option<&[f64]> {
    if length == 0 || buf.len() < length {
        return None;
    }
    let part = &buf[buf.len() - length..];
    part.iter().all(|one| !one.is_nan()).then_some(part)
}

fn back(buf: &[f64], bars: usize) -> f64 {
    match buf.len().checked_sub(bars + 1) {
        Some(at) => buf[at],
        None => f64::NAN,
    }
}

pub fn sma(run: &mut Run, key: u64, value: f64, length: usize) -> f64 {
    let found = feed(run, key, value);
    window(&found.buf, length).map_or(f64::NAN, |part| part.iter().sum::<f64>() / length as f64)
}

/// `alpha` 2/(n+1) for ema, 1/n for rma.
fn carried(run: &mut Run, key: u64, value: f64, length: usize, alpha: f64) -> f64 {
    let found = feed(run, key, value);
    if value.is_nan() {
        found.now = found.old;
        return f64::NAN;
    }
    let result = if found.old.is_nan() {
        match window(&found.buf, length) {
            Some(part) => part.iter().sum::<f64>() / length as f64,
            None => f64::NAN,
        }
    } else {
        alpha * value + (1.0 - alpha) * found.old
    };
    found.now = result;
    result
}

pub fn ema(run: &mut Run, key: u64, value: f64, length: usize) -> f64 {
    prime(run, key);
    carried(run, key, value, length, 2.0 / (length as f64 + 1.0))
}

pub fn rma(run: &mut Run, key: u64, value: f64, length: usize) -> f64 {
    prime(run, key);
    carried(run, key, value, length, 1.0 / length as f64)
}

/// A new carried state starts with no value.
fn prime(run: &mut Run, key: u64) {
    let found = state(run, key);
    if found.last.is_none() {
        found.now = f64::NAN;
        found.old = f64::NAN;
    }
}

fn wma(run: &mut Run, key: u64, value: f64, length: usize) -> f64 {
    let found = feed(run, key, value);
    let Some(part) = window(&found.buf, length) else {
        return f64::NAN;
    };
    let total: f64 = part
        .iter()
        .enumerate()
        .map(|(at, one)| one * (at + 1) as f64)
        .sum();
    total / (length * (length + 1) / 2) as f64
}

fn extreme(run: &mut Run, key: u64, value: f64, length: usize, most: bool) -> (f64, f64) {
    let found = feed(run, key, value);
    let Some(part) = window(&found.buf, length) else {
        return (f64::NAN, f64::NAN);
    };
    let mut best = (part[length - 1], 0usize);
    for (at, one) in part.iter().enumerate().rev() {
        let better = if most { *one > best.0 } else { *one < best.0 };
        if better {
            best = (*one, length - 1 - at);
        }
    }
    (best.0, -(best.1 as f64))
}

fn deviation(run: &mut Run, key: u64, value: f64, length: usize, kind: u8) -> f64 {
    let found = feed(run, key, value);
    let Some(part) = window(&found.buf, length) else {
        return f64::NAN;
    };
    let mean = part.iter().sum::<f64>() / length as f64;
    match kind {
        0 => (part.iter().map(|one| (one - mean).powi(2)).sum::<f64>() / length as f64).sqrt(),
        1 => part.iter().map(|one| (one - mean).abs()).sum::<f64>() / length as f64,
        _ => part.iter().map(|one| (one - mean).powi(2)).sum::<f64>() / length as f64,
    }
}

fn previous(run: &mut Run, key: u64, value: f64, bars: usize) -> f64 {
    let found = feed(run, key, value);
    back(&found.buf, bars)
}

pub fn true_range(run: &Run) -> f64 {
    let candle = run.candles[run.bar];
    match run.bar.checked_sub(1).map(|at| run.candles[at].close) {
        Some(close) => (candle.high - candle.low)
            .max((candle.high - close).abs())
            .max((candle.low - close).abs()),
        None => candle.high - candle.low,
    }
}

fn high(run: &Run) -> f64 {
    run.candles[run.bar].high
}

fn low(run: &Run) -> f64 {
    run.candles[run.bar].low
}

fn tuple(values: &[f64]) -> Value {
    Value::Tuple(Rc::new(values.iter().map(|one| Value::Num(*one)).collect()))
}

fn length(args: &Args, at: usize, name: &str) -> usize {
    let found = args.num(at, name);
    if found.is_nan() || found < 1.0 {
        1
    } else {
        found as usize
    }
}

/// Window studies first called late (inside `if barstate.islast`, say) on a series of
/// the chart still see its history, as in Pine, instead of starting empty.
fn backfill(run: &mut Run, name: &str, args: &Args) {
    const WINDOWED: [&str; 16] = [
        "sma",
        "wma",
        "highest",
        "lowest",
        "highestbars",
        "lowestbars",
        "stdev",
        "dev",
        "variance",
        "median",
        "range",
        "percentrank",
        "mode",
        "percentile_nearest_rank",
        "percentile_linear_interpolation",
        "sum",
    ];
    if run.bar == 0 || run.states.contains_key(&args.key) || !WINDOWED.contains(&name) {
        return;
    }
    let lone = args.list.len() + args.named.len() < 2;
    let series = match (name, &args.source) {
        ("highest" | "highestbars", _) if lone => "high".to_string(),
        ("lowest" | "lowestbars", _) if lone => "low".to_string(),
        (_, Some(source)) => source.clone(),
        _ => return,
    };
    let bar = run.bar;
    let earliest = bar.saturating_sub(5_000);
    let mut past = Vec::with_capacity(bar - earliest);
    for back in (1..=bar - earliest).rev() {
        match run.series(&series, back) {
            Some(Value::Num(value)) => past.push(value),
            _ => return,
        }
    }
    let found = state(run, args.key);
    for (at, value) in past.into_iter().enumerate() {
        found.push(value, earliest + at);
    }
}

pub fn call(run: &mut Run, name: &str, args: Args) -> Option<Done<Value>> {
    if name == "pivot_point_levels" {
        return Some(Ok(levels::pivot_point_levels(run, &args)));
    }
    backfill(run, name, &args);
    let key = args.key;
    let sub = |n: u64| mix(key, n);
    let src = args.num(0, "source");
    let value = match name {
        "sma" => sma(run, key, src, length(&args, 1, "length")),
        "ema" => ema(run, key, src, length(&args, 1, "length")),
        "rma" => rma(run, key, src, length(&args, 1, "length")),
        "wma" => wma(run, key, src, length(&args, 1, "length")),
        "vwma" => {
            let n = length(&args, 1, "length");
            let volume = run.candles[run.bar].volume;
            let top = sma(run, sub(1), src * volume, n);
            top / sma(run, sub(2), volume, n)
        }
        "hma" => {
            let n = length(&args, 1, "length");
            let half = wma(run, sub(1), src, (n / 2).max(1));
            let full = wma(run, sub(2), src, n);
            let root = (n as f64).sqrt().floor().max(1.0) as usize;
            wma(run, sub(3), 2.0 * half - full, root)
        }
        "swma" => {
            let found = feed(run, key, src);
            match window(&found.buf, 4) {
                Some(p) => (p[0] + 2.0 * p[1] + 2.0 * p[2] + p[3]) / 6.0,
                None => f64::NAN,
            }
        }
        "rsi" => {
            let n = length(&args, 1, "length");
            let before = previous(run, sub(1), src, 1);
            let change = src - before;
            let up = rma(
                run,
                sub(2),
                if change.is_nan() {
                    f64::NAN
                } else {
                    change.max(0.0)
                },
                n,
            );
            let down = rma(
                run,
                sub(3),
                if change.is_nan() {
                    f64::NAN
                } else {
                    (-change).max(0.0)
                },
                n,
            );
            if down == 0.0 {
                100.0
            } else if up == 0.0 {
                0.0
            } else {
                100.0 - 100.0 / (1.0 + up / down)
            }
        }
        "tr" => {
            let keep = args.flag(0, "handle_na", false);
            if run.bar == 0 && !keep {
                f64::NAN
            } else {
                true_range(run)
            }
        }
        "atr" => {
            let range = true_range(run);
            rma(run, key, range, length(&args, 0, "length"))
        }
        "highest" | "lowest" | "highestbars" | "lowestbars" => {
            let (value, n) = if args.list.len() + args.named.len() >= 2 {
                (src, length(&args, 1, "length"))
            } else {
                let series = if name.starts_with("high") {
                    high(run)
                } else {
                    low(run)
                };
                (series, length(&args, 0, "length"))
            };
            let (price, offset) = extreme(run, key, value, n, name.starts_with("high"));
            if name.ends_with("bars") {
                offset
            } else {
                price
            }
        }
        "stdev" => deviation(run, key, src, length(&args, 1, "length"), 0),
        "dev" => deviation(run, key, src, length(&args, 1, "length"), 1),
        "variance" => deviation(run, key, src, length(&args, 1, "length"), 2),
        "change" | "mom" => {
            let n = args.num_or(1, "length", 1.0).max(0.0) as usize;
            src - previous(run, key, src, n)
        }
        "roc" => {
            let n = length(&args, 1, "length");
            let before = previous(run, key, src, n);
            100.0 * (src - before) / before
        }
        "crossover" | "crossunder" | "cross" => {
            let other = args.num(1, "source2");
            let a1 = previous(run, sub(1), src, 1);
            let b1 = previous(run, sub(2), other, 1);
            let up = src > other && a1 <= b1;
            let down = src < other && a1 >= b1;
            let hit = match name {
                "crossover" => up,
                "crossunder" => down,
                _ => up || down,
            };
            return Some(Ok(Value::Bool(hit)));
        }
        // The highest / lowest value of the source over the whole history, `na` skipped.
        "max" | "min" => {
            let high = name == "max";
            let found = feed(run, key, src);
            // A new state starts at 0, not `na`: the first bar has no best yet.
            let best = if found.buf.len() > 1 {
                found.old
            } else {
                f64::NAN
            };
            found.now = match (best.is_nan(), src.is_nan()) {
                (_, true) => best,
                (true, false) => src,
                _ if high => best.max(src),
                _ => best.min(src),
            };
            found.now
        }
        "cum" => {
            let found = feed(run, key, src);
            found.now = found.old + if src.is_nan() { 0.0 } else { src };
            found.now
        }
        "macd" => {
            let fast = ema(run, sub(1), src, length(&args, 1, "fastlen"));
            let slow = ema(run, sub(2), src, length(&args, 2, "slowlen"));
            let line = fast - slow;
            let signal = ema(run, sub(3), line, length(&args, 3, "siglen"));
            return Some(Ok(tuple(&[line, signal, line - signal])));
        }
        "bb" => {
            let n = length(&args, 1, "length");
            let mult = args.num(2, "mult");
            let middle = sma(run, sub(1), src, n);
            let spread = mult * deviation(run, sub(2), src, n, 0);
            return Some(Ok(tuple(&[middle, middle + spread, middle - spread])));
        }
        "bbw" => {
            let n = length(&args, 1, "length");
            let mult = args.num(2, "mult");
            let middle = sma(run, sub(1), src, n);
            let spread = mult * deviation(run, sub(2), src, n, 0);
            2.0 * spread / middle * 100.0
        }
        "stoch" => {
            let n = length(&args, 3, "length");
            let top = extreme(run, sub(1), args.num(1, "high"), n, true).0;
            let bottom = extreme(run, sub(2), args.num(2, "low"), n, false).0;
            100.0 * (src - bottom) / (top - bottom)
        }
        "cci" => {
            let n = length(&args, 1, "length");
            let mean = sma(run, sub(1), src, n);
            let spread = deviation(run, sub(2), src, n, 1);
            (src - mean) / (0.015 * spread)
        }
        "mfi" => {
            let n = length(&args, 1, "length");
            let volume = run.candles[run.bar].volume;
            let change = src - previous(run, sub(1), src, 1);
            let up = sum(
                run,
                sub(2),
                if change > 0.0 { volume * src } else { 0.0 },
                n,
            );
            let down = sum(
                run,
                sub(3),
                if change < 0.0 { volume * src } else { 0.0 },
                n,
            );
            100.0 - 100.0 / (1.0 + up / down)
        }
        "linreg" => {
            let n = length(&args, 1, "length");
            let offset = args.num_or(2, "offset", 0.0);
            let found = feed(run, key, src);
            match window(&found.buf, n) {
                Some(part) => {
                    let count = n as f64;
                    let (mut sx, mut sy, mut sxy, mut sxx) = (0.0, 0.0, 0.0, 0.0);
                    for (at, y) in part.iter().enumerate() {
                        let x = at as f64;
                        sx += x;
                        sy += y;
                        sxy += x * y;
                        sxx += x * x;
                    }
                    let slope = (count * sxy - sx * sy) / (count * sxx - sx * sx);
                    let start = (sy - slope * sx) / count;
                    start + slope * (count - 1.0 - offset)
                }
                None => f64::NAN,
            }
        }
        "vwap" => {
            // ta.vwap(source), (source, anchor) and (source, anchor, stdev_mult): the last
            // answers [vwap, upper, lower] with bands stdev_mult volume-weighted deviations
            // away. Without an anchor the sums start again each day.
            let candle = run.candles[run.bar];
            let day = candle.time.value().div_euclid(86_400) as f64;
            let price = if args.list.is_empty() && args.named.is_empty() {
                (candle.high + candle.low + candle.close) / 3.0
            } else {
                src
            };
            let anchored = args.get(1, "anchor").filter(|one| !one.is_na());
            let bands = args.get(2, "stdev_mult").filter(|one| !one.is_na());
            let mult = bands.as_ref().map_or(f64::NAN, Value::num);
            let found = state(run, key);
            let restart = match &anchored {
                Some(anchor) => anchor.truth() || found.extra.len() < 4,
                None => found.extra.len() < 4 || found.extra[0] != day,
            };
            if restart {
                found.extra = vec![day, 0.0, 0.0, 0.0];
            }
            if !price.is_nan() && !candle.volume.is_nan() {
                found.extra[1] += price * candle.volume;
                found.extra[2] += candle.volume;
                found.extra[3] += price * price * candle.volume;
            }
            let mean = found.extra[1] / found.extra[2];
            if bands.is_none() {
                mean
            } else {
                let spread = (found.extra[3] / found.extra[2] - mean * mean)
                    .max(0.0)
                    .sqrt();
                return Some(Ok(tuple(&[
                    mean,
                    mean + mult * spread,
                    mean - mult * spread,
                ])));
            }
        }
        "pivothigh" | "pivotlow" => {
            let three = args.list.len() + args.named.len() >= 3;
            let (series, left, right) = if three {
                (
                    src,
                    length(&args, 1, "leftbars"),
                    length(&args, 2, "rightbars"),
                )
            } else {
                let series = if name == "pivothigh" {
                    high(run)
                } else {
                    low(run)
                };
                (
                    series,
                    length(&args, 0, "leftbars"),
                    length(&args, 1, "rightbars"),
                )
            };
            let found = feed(run, key, series);
            let Some(part) = window(&found.buf, left + right + 1) else {
                return Some(Ok(Value::Na));
            };
            let middle = part[left];
            let better = |one: &f64| {
                if name == "pivothigh" {
                    middle > *one
                } else {
                    middle < *one
                }
            };
            let others = part[..left].iter().chain(&part[left + 1..]);
            if others.clone().all(better) {
                middle
            } else {
                f64::NAN
            }
        }
        "barssince" => {
            let hit = args.get(0, "condition").is_some_and(|one| one.truth());
            prime(run, key);
            let found = feed(run, key, 0.0);
            found.now = if hit { 0.0 } else { found.old + 1.0 };
            found.now
        }
        "valuewhen" => {
            let hit = args.get(0, "condition").is_some_and(|one| one.truth());
            let value = args.num(1, "source");
            let nth = args.num_or(2, "occurrence", 0.0).max(0.0) as usize;
            let bar = run.bar;
            let found = state(run, key);
            if hit && found.last != Some(bar) {
                found.extra.push(value);
            } else if hit {
                if let Some(last) = found.extra.last_mut() {
                    *last = value;
                }
            }
            found.last = Some(bar);
            match found.extra.len().checked_sub(nth + 1) {
                Some(at) => found.extra[at],
                None => f64::NAN,
            }
        }
        "rising" | "falling" => {
            let n = length(&args, 1, "length");
            let found = feed(run, key, src);
            let Some(part) = window(&found.buf, n + 1) else {
                return Some(Ok(Value::Bool(false)));
            };
            let now = part[n];
            let hit = part[..n].iter().all(|one| {
                if name == "rising" {
                    now > *one
                } else {
                    now < *one
                }
            });
            return Some(Ok(Value::Bool(hit)));
        }
        "supertrend" => {
            let factor = args.num(0, "factor");
            let n = length(&args, 1, "atrPeriod");
            let candle = run.candles[run.bar];
            let range = true_range(run);
            let atr = rma(run, sub(1), range, n);
            let middle = (candle.high + candle.low) / 2.0;
            let close_before = run
                .bar
                .checked_sub(1)
                .map_or(f64::NAN, |at| run.candles[at].close);
            let bar = run.bar as f64;
            let found = state(run, sub(2));
            // bar, upper, lower, direction, then the same three of the bar before.
            if found.extra.len() < 7 {
                found.extra = vec![f64::NAN; 7];
            }
            if found.extra[0] != bar {
                found.extra[4] = found.extra[1];
                found.extra[5] = found.extra[2];
                found.extra[6] = found.extra[3];
                found.extra[0] = bar;
            }
            let (up_before, down_before, dir_before) =
                (found.extra[4], found.extra[5], found.extra[6]);
            let mut upper = middle + factor * atr;
            let mut lower = middle - factor * atr;
            if !down_before.is_nan() && !(lower > down_before || close_before < down_before) {
                lower = down_before;
            }
            if !up_before.is_nan() && !(upper < up_before || close_before > up_before) {
                upper = up_before;
            }
            let line_before = if dir_before == -1.0 {
                down_before
            } else {
                up_before
            };
            let dir = if up_before.is_nan() {
                1.0
            } else if line_before == up_before {
                if candle.close > upper {
                    -1.0
                } else {
                    1.0
                }
            } else if candle.close < lower {
                1.0
            } else {
                -1.0
            };
            found.extra[1] = upper;
            found.extra[2] = lower;
            found.extra[3] = dir;
            let line = if dir < 0.0 { lower } else { upper };
            return Some(Ok(tuple(&[line, dir])));
        }
        "dmi" => {
            let n = length(&args, 0, "diLength");
            let smooth = length(&args, 1, "adxSmoothing");
            let candle = run.candles[run.bar];
            let up = candle.high - previous(run, sub(1), candle.high, 1);
            let down = previous(run, sub(2), candle.low, 1) - candle.low;
            let plus_move = if up > down && up > 0.0 { up } else { 0.0 };
            let minus_move = if down > up && down > 0.0 { down } else { 0.0 };
            let range = true_range(run);
            let atr = rma(run, sub(3), range, n);
            let plus = 100.0 * rma(run, sub(4), plus_move, n) / atr;
            let minus = 100.0 * rma(run, sub(5), minus_move, n) / atr;
            let total = plus + minus;
            let dx = (plus - minus).abs() / if total == 0.0 { 1.0 } else { total };
            let adx = 100.0 * rma(run, sub(6), dx, smooth);
            return Some(Ok(tuple(&[plus, minus, adx])));
        }
        "median" => {
            let n = length(&args, 1, "length");
            let found = feed(run, key, src);
            match window(&found.buf, n) {
                Some(part) => {
                    let mut sorted = part.to_vec();
                    sorted.sort_by(f64::total_cmp);
                    if n % 2 == 1 {
                        sorted[n / 2]
                    } else {
                        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
                    }
                }
                None => f64::NAN,
            }
        }
        "correlation" => {
            let n = length(&args, 2, "length");
            let other = args.num(1, "source2");
            let a = feed(run, sub(1), src).buf.clone();
            let b = feed(run, sub(2), other).buf.clone();
            match (window(&a, n), window(&b, n)) {
                (Some(x), Some(y)) => {
                    let mx = x.iter().sum::<f64>() / n as f64;
                    let my = y.iter().sum::<f64>() / n as f64;
                    let cov: f64 = x.iter().zip(y).map(|(p, q)| (p - mx) * (q - my)).sum();
                    let vx: f64 = x.iter().map(|p| (p - mx).powi(2)).sum();
                    let vy: f64 = y.iter().map(|q| (q - my).powi(2)).sum();
                    cov / (vx * vy).sqrt()
                }
                _ => f64::NAN,
            }
        }
        "alma" => {
            let n = length(&args, 1, "length");
            let offset = args.num(2, "offset");
            let sigma = args.num(3, "sigma");
            let floor = args.flag(4, "floor", false);
            let found = feed(run, key, src);
            match window(&found.buf, n) {
                Some(part) => {
                    let spread = offset * (n as f64 - 1.0);
                    let m = if floor { spread.floor() } else { spread };
                    let s = n as f64 / sigma;
                    let (mut total, mut norm) = (0.0, 0.0);
                    for (at, one) in part.iter().enumerate() {
                        let weight = (-(at as f64 - m).powi(2) / (2.0 * s * s)).exp();
                        total += one * weight;
                        norm += weight;
                    }
                    total / norm
                }
                None => f64::NAN,
            }
        }
        // Spearman's rank correlation of the prices with time, times 100: rising prices
        // give 100.
        "rci" => {
            let n = length(&args, 1, "length");
            let found = feed(run, key, src);
            match window(&found.buf, n) {
                Some(part) if n > 1 && part.iter().all(|one| one.is_finite()) => {
                    let ranks = stats::ranks(part);
                    let squares: f64 = ranks
                        .iter()
                        .enumerate()
                        .map(|(at, rank)| (rank - (at + 1) as f64).powi(2))
                        .sum();
                    let n = n as f64;
                    (1.0 - 6.0 * squares / (n * (n * n - 1.0))) * 100.0
                }
                _ => f64::NAN,
            }
        }
        "range" => {
            let n = length(&args, 1, "length");
            let found = feed(run, key, src);
            window(&found.buf, n).map_or(f64::NAN, |part| {
                let most = part.iter().copied().fold(f64::MIN, f64::max);
                let least = part.iter().copied().fold(f64::MAX, f64::min);
                most - least
            })
        }
        "percentrank" => {
            let n = length(&args, 1, "length");
            let found = feed(run, key, src);
            match window(&found.buf, n + 1) {
                Some(part) => {
                    let now = part[n];
                    let below = part[..n].iter().filter(|one| **one <= now).count();
                    100.0 * below as f64 / n as f64
                }
                None => f64::NAN,
            }
        }
        "mode" => {
            let n = length(&args, 1, "length");
            let found = feed(run, key, src);
            let part = window(&found.buf, n).map(<[f64]>::to_vec);
            part.map_or(f64::NAN, |part| mode_of(&part))
        }
        "percentile_nearest_rank" | "percentile_linear_interpolation" => {
            let n = length(&args, 1, "length");
            let share = args.num(2, "percentage");
            let found = feed(run, key, src);
            let part = window(&found.buf, n).map(<[f64]>::to_vec);
            part.map_or(f64::NAN, |part| {
                percentile(&part, share, name == "percentile_linear_interpolation")
            })
        }
        "cmo" => {
            let n = length(&args, 1, "length");
            let change = src - previous(run, sub(1), src, 1);
            let up = sum(run, sub(2), if change >= 0.0 { change } else { 0.0 }, n);
            let down = sum(run, sub(3), if change >= 0.0 { 0.0 } else { -change }, n);
            100.0 * (up - down) / (up + down)
        }
        "wpr" => {
            let n = length(&args, 0, "length");
            let top = extreme(run, sub(1), high(run), n, true).0;
            let bottom = extreme(run, sub(2), low(run), n, false).0;
            let close = run.candles[run.bar].close;
            100.0 * (close - top) / (top - bottom)
        }
        "cog" => {
            let n = length(&args, 1, "length");
            let found = feed(run, key, src);
            match window(&found.buf, n) {
                Some(part) => {
                    let total: f64 = part.iter().sum();
                    let weighted: f64 = part
                        .iter()
                        .rev()
                        .enumerate()
                        .map(|(at, one)| one * (at + 1) as f64)
                        .sum();
                    -weighted / total
                }
                None => f64::NAN,
            }
        }
        "kc" | "kcw" => {
            let n = length(&args, 1, "length");
            let mult = args.num(2, "mult");
            let true_range_on = args.flag(3, "useTrueRange", true);
            let candle = run.candles[run.bar];
            let span = if true_range_on {
                if run.bar == 0 {
                    f64::NAN
                } else {
                    true_range(run)
                }
            } else {
                candle.high - candle.low
            };
            let basis = ema(run, sub(1), src, n);
            let range = ema(run, sub(2), span, n) * mult;
            if name == "kcw" {
                2.0 * range / basis
            } else {
                return Some(Ok(tuple(&[basis, basis + range, basis - range])));
            }
        }
        "tsi" => {
            let short = length(&args, 1, "short_length");
            let long = length(&args, 2, "long_length");
            let change = src - previous(run, sub(1), src, 1);
            let inner = ema(run, sub(2), change, long);
            let top = ema(run, sub(3), inner, short);
            let inner = ema(run, sub(4), change.abs(), long);
            let bottom = ema(run, sub(5), inner, short);
            top / bottom
        }
        "sar" => {
            let start = args.num(0, "start");
            let step = args.num(1, "inc");
            let most = args.num(2, "max");
            trend::sar(run, key, start, step, most)
        }
        _ => return None,
    };
    Some(Ok(Value::Num(value)))
}

pub fn sum(run: &mut Run, key: u64, value: f64, length: usize) -> f64 {
    let found = feed(run, key, value);
    window(&found.buf, length).map_or(f64::NAN, |part| part.iter().sum())
}
