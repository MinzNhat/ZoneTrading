//! `ta.pivot_point_levels`: pivot levels of the last period, from its high, low and close.
use super::state;
use crate::run::eval::{Args, Run, Value};
use std::cell::RefCell;
use std::rc::Rc;

/// The period being built and the one before: high, low, close and open of each.
const NOW: usize = 0;
const BEFORE: usize = 4;

/// `[P, R1, S1, R2, S2, R3, S3, R4, S4, R5, S5]`, na where the kind has no such level.
pub fn pivot_point_levels(run: &mut Run, args: &Args) -> Value {
    let kind = args.text(0, "type").unwrap_or_else(|| "Traditional".into());
    let anchor = args.flag(1, "anchor", false);
    let developing = args.flag(2, "developing", false);
    let bar = run.bar;
    let candle = run.candles[bar];
    let found = state(run, args.key);
    if found.extra.is_empty() {
        found.extra = vec![f64::NAN; 8];
    }
    if found.last != Some(bar) {
        found.last = Some(bar);
        let e = &mut found.extra;
        if anchor || e[NOW].is_nan() {
            if !e[NOW].is_nan() {
                for at in 0..4 {
                    e[BEFORE + at] = e[NOW + at];
                }
            }
            e[NOW] = candle.high;
            e[NOW + 1] = candle.low;
            e[NOW + 3] = candle.open;
        } else {
            e[NOW] = e[NOW].max(candle.high);
            e[NOW + 1] = e[NOW + 1].min(candle.low);
        }
        e[NOW + 2] = candle.close;
    }
    let e = &found.extra;
    let from = if developing { NOW } else { BEFORE };
    let (h, l, c) = (e[from], e[from + 1], e[from + 2]);
    // Woodie weighs the open of the period now running.
    let levels = levels(&kind, h, l, c, e[NOW + 3], e[from + 3]);
    let items = levels.into_iter().map(|one| {
        if one.is_nan() {
            Value::Na
        } else {
            Value::Num(one)
        }
    });
    Value::List(Rc::new(RefCell::new(items.collect())))
}

fn levels(kind: &str, h: f64, l: f64, c: f64, open_now: f64, open_then: f64) -> [f64; 11] {
    let na = f64::NAN;
    let range = h - l;
    let p = (h + l + c) / 3.0;
    match kind {
        "Fibonacci" => [
            p,
            p + 0.382 * range,
            p - 0.382 * range,
            p + 0.618 * range,
            p - 0.618 * range,
            p + range,
            p - range,
            na,
            na,
            na,
            na,
        ],
        "Woodie" => {
            let p = (h + l + 2.0 * open_now) / 4.0;
            let r3 = h + 2.0 * (p - l);
            let s3 = l - 2.0 * (h - p);
            [
                p,
                2.0 * p - l,
                2.0 * p - h,
                p + range,
                p - range,
                r3,
                s3,
                r3 + range,
                s3 - range,
                na,
                na,
            ]
        }
        "Classic" => [
            p,
            2.0 * p - l,
            2.0 * p - h,
            p + range,
            p - range,
            p + 2.0 * range,
            p - 2.0 * range,
            p + 3.0 * range,
            p - 3.0 * range,
            na,
            na,
        ],
        "DM" => {
            let x = if c < open_then {
                h + 2.0 * l + c
            } else if c > open_then {
                2.0 * h + l + c
            } else {
                h + l + 2.0 * c
            };
            [
                x / 4.0,
                x / 2.0 - l,
                x / 2.0 - h,
                na,
                na,
                na,
                na,
                na,
                na,
                na,
                na,
            ]
        }
        "Camarilla" => {
            let step = 1.1 * range;
            let r5 = h / l * c;
            [
                p,
                c + step / 12.0,
                c - step / 12.0,
                c + step / 6.0,
                c - step / 6.0,
                c + step / 4.0,
                c - step / 4.0,
                c + step / 2.0,
                c - step / 2.0,
                r5,
                c - (r5 - c),
            ]
        }
        // Traditional.
        _ => [
            p,
            2.0 * p - l,
            2.0 * p - h,
            p + range,
            p - range,
            h + 2.0 * (p - l),
            l - 2.0 * (h - p),
            p * 3.0 + (h - 3.0 * l),
            p * 3.0 - (3.0 * h - l),
            p * 4.0 + (h - 4.0 * l),
            p * 4.0 - (4.0 * h - l),
        ],
    }
}
