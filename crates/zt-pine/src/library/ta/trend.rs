//! Trend followers that keep their own position from bar to bar.
use super::{state, Run};

/// Parabolic SAR. State: sar, extreme point, acceleration, long (1/0), last bar.
pub(super) fn sar(run: &mut Run, key: u64, start: f64, step: f64, most: f64) -> f64 {
    if run.bar == 0 {
        return f64::NAN;
    }
    let bar = run.bar;
    let now = run.candles[bar];
    let before = run.candles[bar - 1];
    let older = run.candles[bar.saturating_sub(2)];
    let found = state(run, key);
    // extra: [bar, sar, ep, af, long] and the same of the bar before, to redo a bar.
    if found.extra.len() < 10 {
        found.extra = vec![f64::NAN; 10];
    }
    if found.extra[0] != bar as f64 {
        let (left, right) = found.extra.split_at_mut(5);
        right.copy_from_slice(left);
        found.extra[0] = bar as f64;
    }
    let (sar_before, ep_before, af_before, long_before) = (
        found.extra[6],
        found.extra[7],
        found.extra[8],
        found.extra[9],
    );
    let (sar, ep, af, long) = if sar_before.is_nan() {
        let long = now.close > before.close;
        let sar = if long { before.low } else { before.high };
        let ep = if long { now.high } else { now.low };
        (sar, ep, start, long)
    } else {
        let mut long = long_before == 1.0;
        let mut sar = sar_before + af_before * (ep_before - sar_before);
        let (mut ep, mut af) = (ep_before, af_before);
        if long {
            sar = sar.min(before.low).min(older.low);
            if now.low < sar {
                long = false;
                sar = ep;
                ep = now.low;
                af = start;
            } else if now.high > ep {
                ep = now.high;
                af = most.min(af + step);
            }
        } else {
            sar = sar.max(before.high).max(older.high);
            if now.high > sar {
                long = true;
                sar = ep;
                ep = now.high;
                af = start;
            } else if now.low < ep {
                ep = now.low;
                af = most.min(af + step);
            }
        }
        (sar, ep, af, long)
    };
    found.extra[1] = sar;
    found.extra[2] = ep;
    found.extra[3] = af;
    found.extra[4] = f64::from(u8::from(long));
    sar
}
