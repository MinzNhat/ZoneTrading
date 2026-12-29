//! Volume studies that run as series variables (ta.accdist, ta.nvi…).
use super::{call, feed, true_range, Args, Run, Value};
use crate::run::eval::mix;

/// A running total that adds `step` once a bar.
fn running(run: &mut Run, key: u64, step: f64) -> f64 {
    let found = feed(run, key, step);
    let base = if found.old.is_nan() { 0.0 } else { found.old };
    found.now = base + if step.is_nan() { 0.0 } else { step };
    found.now
}

/// Moves by its own share only on bars whose volume rose (`positive`) or fell.
fn volume_index(run: &mut Run, key: u64, positive: bool) -> f64 {
    let bar = run.bar;
    let step = match bar.checked_sub(1).map(|at| run.candles[at]) {
        Some(before) => {
            let now = run.candles[bar];
            let moved = if positive {
                now.volume > before.volume
            } else {
                now.volume < before.volume
            };
            if moved {
                (now.close - before.close) / before.close
            } else {
                0.0
            }
        }
        None => 0.0,
    };
    let found = feed(run, key, step);
    let base = if found.old.is_nan() || found.old == 0.0 {
        1.0
    } else {
        found.old
    };
    found.now = base + step * base;
    found.now
}

/// The value of a `ta.*` series variable on this bar.
pub fn variable(run: &mut Run, name: &str) -> Option<Value> {
    let bar = run.bar;
    let now = *run.candles.get(bar)?;
    let before = bar.checked_sub(1).map(|at| run.candles[at]);
    let key = |n: u64| mix(0x7a, n);
    let range = now.high - now.low;
    let value = match name {
        "tr" => true_range(run),
        "vwap" => {
            let args = Args {
                key: key(1),
                ..Args::default()
            };
            return call(run, "vwap", args).and_then(Result::ok);
        }
        "obv" => {
            let step = match before {
                Some(before) if now.close > before.close => now.volume,
                Some(before) if now.close < before.close => -now.volume,
                _ => 0.0,
            };
            running(run, key(2), step)
        }
        "accdist" => {
            let share = if range == 0.0 {
                0.0
            } else {
                (2.0 * now.close - now.low - now.high) / range
            };
            running(run, key(3), share * now.volume)
        }
        "pvt" => {
            let step = before.map_or(0.0, |before| {
                (now.close - before.close) / before.close * now.volume
            });
            running(run, key(4), step)
        }
        "wad" => {
            let step = before.map_or(0.0, |before| {
                let true_high = now.high.max(before.close);
                let true_low = now.low.min(before.close);
                if now.close > before.close {
                    now.close - true_low
                } else if now.close < before.close {
                    now.close - true_high
                } else {
                    0.0
                }
            });
            running(run, key(5), step)
        }
        "nvi" => volume_index(run, key(6), false),
        "pvi" => volume_index(run, key(7), true),
        "iii" => (2.0 * now.close - now.high - now.low) / (range * now.volume),
        "wvad" => (now.close - now.open) / range * now.volume,
        _ => return None,
    };
    Some(Value::Num(value))
}
