//! The classic studies, one value for each candle and `NaN` where there is none yet. Seeds and
//! rounding are those of the old app, so both show the same numbers on the same candles.
use zt_core::market::Candle;

/// One value for each candle.
pub type Series = Vec<f64>;

/// The average of the last `period` values. It starts where so many values are known.
pub fn mean(source: &[f64], period: usize) -> Series {
    let mut out = vec![f64::NAN; source.len()];
    let Some(first) = source.iter().position(|one| one.is_finite()) else {
        return out;
    };
    let known = &source[first..];
    if period == 0 || known.len() < period {
        return out;
    }
    let mut sum: f64 = known[..period].iter().sum();
    out[first + period - 1] = sum / period as f64;
    for at in period..known.len() {
        sum += known[at] - known[at - period];
        out[first + at] = sum / period as f64;
    }
    out
}

/// Runs on from the plain average of the first `period` values, taking in `weight` of each next.
fn running(source: &[f64], period: usize, weight: f64) -> Series {
    let mut out = vec![f64::NAN; source.len()];
    let Some(first) = source.iter().position(|one| one.is_finite()) else {
        return out;
    };
    let known = &source[first..];
    if period == 0 || known.len() < period {
        return out;
    }
    let mut last = known[..period].iter().sum::<f64>() / period as f64;
    out[first + period - 1] = last;
    for at in period..known.len() {
        last = known[at] * weight + last * (1.0 - weight);
        out[first + at] = last;
    }
    out
}

/// Exponential moving average of `source` over `period` values; NaN until it has enough.
pub fn exponential(source: &[f64], period: usize) -> Series {
    running(source, period, 2.0 / (period as f64 + 1.0))
}

/// Wilder's average, which RSI and ATR use.
pub fn smoothed(source: &[f64], period: usize) -> Series {
    running(source, period, 1.0 / period as f64)
}

/// Close of every candle, as a series.
pub fn closes(candles: &[Candle]) -> Series {
    candles.iter().map(|candle| candle.close).collect()
}

/// Upper, middle and lower band.
pub fn bollinger(candles: &[Candle], period: usize, deviations: f64) -> [Series; 3] {
    let middle = mean(&closes(candles), period);
    let (mut upper, mut lower) = (middle.clone(), middle.clone());
    for (at, average) in middle.iter().enumerate().filter(|(_, one)| one.is_finite()) {
        let last = &candles[at + 1 - period..=at];
        let apart = last.iter().map(|one| (one.close - average).powi(2));
        let spread = (apart.sum::<f64>() / period as f64).sqrt() * deviations;
        upper[at] = average + spread;
        lower[at] = average - spread;
    }
    [upper, middle, lower]
}

/// Relative strength index of the closes over `period` candles, 0 to 100; NaN until it has enough.
pub fn rsi(candles: &[Candle], period: usize) -> Series {
    let change = |at: usize| match at {
        0 => f64::NAN,
        _ => candles[at].close - candles[at - 1].close,
    };
    let changes: Series = (0..candles.len()).map(change).collect();
    let side = |sign: f64| -> Series {
        let part = changes.iter().map(|one| match one.is_nan() {
            true => f64::NAN,
            false => (one * sign).max(0.0),
        });
        smoothed(&part.collect::<Series>(), period)
    };
    let (gain, loss) = (side(1.0), side(-1.0));
    let strength = |(gain, loss): (&f64, &f64)| match *loss {
        0.0 => 100.0,
        loss => 100.0 - 100.0 / (1.0 + gain / loss),
    };
    gain.iter().zip(&loss).map(strength).collect()
}

/// The first candle has none before it and does not count, as in the old app.
pub fn atr(candles: &[Candle], period: usize) -> Series {
    let range = |at: usize| {
        let one = &candles[at];
        let before = match at {
            0 => return f64::NAN,
            _ => candles[at - 1].close,
        };
        let gap = (one.high - before).abs().max((one.low - before).abs());
        (one.high - one.low).max(gap)
    };
    smoothed(&(0..candles.len()).map(range).collect::<Series>(), period)
}

/// The line, its signal and what lies between.
pub fn macd(candles: &[Candle], fast: usize, slow: usize, signal: usize) -> [Series; 3] {
    let closes = closes(candles);
    let apart = |a: &Series, b: &Series| a.iter().zip(b).map(|(a, b)| a - b).collect::<Series>();
    let line = apart(&exponential(&closes, fast), &exponential(&closes, slow));
    let signal = exponential(&line, signal);
    let between = apart(&line, &signal);
    [line, signal, between]
}

/// The line and its average.
pub fn stochastic(candles: &[Candle], period: usize, smoothing: usize) -> [Series; 2] {
    let mut line = vec![f64::NAN; candles.len()];
    for at in period.max(1) - 1..candles.len() {
        let last = &candles[at + 1 - period.max(1)..=at];
        let high = last.iter().map(|one| one.high).fold(f64::MIN, f64::max);
        let low = last.iter().map(|one| one.low).fold(f64::MAX, f64::min);
        line[at] = match high - low {
            0.0 => 50.0,
            range => (candles[at].close - low) / range * 100.0,
        };
    }
    let average = mean(&line, smoothing);
    [line, average]
}

/// Over all candles that are here; it does not begin anew with a session.
pub fn vwap(candles: &[Candle]) -> Series {
    let (mut money, mut volume) = (0.0, 0.0);
    let next = |one: &Candle| {
        let weight = if one.volume > 0.0 { one.volume } else { 1.0 };
        money += (one.high + one.low + one.close) / 3.0 * weight;
        volume += weight;
        money / volume
    };
    candles.iter().map(next).collect()
}

/// The weighted average: the newest value counts `period` times, the oldest once.
pub fn weighted(source: &[f64], period: usize) -> Series {
    let mut out = vec![f64::NAN; source.len()];
    if period == 0 {
        return out;
    }
    let weights = (period * (period + 1) / 2) as f64;
    for at in period - 1..source.len() {
        let last = &source[at + 1 - period..=at];
        if last.iter().all(|one| one.is_finite()) {
            let sum: f64 = last
                .iter()
                .enumerate()
                .map(|(k, v)| v * (k + 1) as f64)
                .sum();
            out[at] = sum / weights;
        }
    }
    out
}

/// Hull's average: quick like a short one, smooth like a long one.
pub fn hull(candles: &[Candle], period: usize) -> Series {
    let closes = closes(candles);
    let half = weighted(&closes, (period / 2).max(1));
    let full = weighted(&closes, period.max(1));
    let raw: Series = half.iter().zip(&full).map(|(h, f)| 2.0 * h - f).collect();
    weighted(&raw, ((period as f64).sqrt().round() as usize).max(1))
}

fn highest(candles: &[Candle], at: usize, period: usize) -> f64 {
    candles[at + 1 - period..=at]
        .iter()
        .map(|one| one.high)
        .fold(f64::MIN, f64::max)
}

fn lowest(candles: &[Candle], at: usize, period: usize) -> f64 {
    candles[at + 1 - period..=at]
        .iter()
        .map(|one| one.low)
        .fold(f64::MAX, f64::min)
}

/// Upper, middle and lower: the highest high and lowest low of the last `period` candles.
pub fn donchian(candles: &[Candle], period: usize) -> [Series; 3] {
    let mut out = [
        vec![f64::NAN; candles.len()],
        vec![f64::NAN; candles.len()],
        vec![f64::NAN; candles.len()],
    ];
    let period = period.max(1);
    for at in period - 1..candles.len() {
        let (high, low) = (highest(candles, at, period), lowest(candles, at, period));
        out[0][at] = high;
        out[1][at] = (high + low) / 2.0;
        out[2][at] = low;
    }
    out
}

/// An EMA of the close with ATR bands around it.
pub fn keltner(candles: &[Candle], period: usize, multiplier: f64) -> [Series; 3] {
    let middle = exponential(&closes(candles), period);
    let range = atr(candles, period);
    let upper = middle
        .iter()
        .zip(&range)
        .map(|(m, r)| m + r * multiplier)
        .collect();
    let lower = middle
        .iter()
        .zip(&range)
        .map(|(m, r)| m - r * multiplier)
        .collect();
    [upper, middle, lower]
}

/// Conversion, base, leading span A and B (drawn `base` candles ahead in the classic chart;
/// here at the candle they are worked out on) and the lagging close.
pub fn ichimoku(candles: &[Candle], conversion: usize, base: usize, span: usize) -> [Series; 5] {
    let n = candles.len();
    let middle = |period: usize| -> Series {
        let period = period.max(1);
        (0..n)
            .map(|at| match at + 1 >= period {
                true => (highest(candles, at, period) + lowest(candles, at, period)) / 2.0,
                false => f64::NAN,
            })
            .collect()
    };
    let tenkan = middle(conversion);
    let kijun = middle(base);
    let shift = |line: Series, by: usize| -> Series {
        (0..n)
            .map(|at| if at >= by { line[at - by] } else { f64::NAN })
            .collect()
    };
    let lead_a: Series = tenkan
        .iter()
        .zip(&kijun)
        .map(|(a, b)| (a + b) / 2.0)
        .collect();
    let lead_b = middle(span);
    let behind: Series = (0..n)
        .map(|at| candles.get(at + base).map_or(f64::NAN, |one| one.close))
        .collect();
    let lead_a = shift(lead_a, base.saturating_sub(1));
    let lead_b = shift(lead_b, base.saturating_sub(1));
    [tenkan, kijun, lead_a, lead_b, behind]
}

/// Wilder's parabolic stop and reverse.
pub fn parabolic(candles: &[Candle], step: f64, most: f64) -> Series {
    let mut out = vec![f64::NAN; candles.len()];
    if candles.len() < 2 {
        return out;
    }
    let mut long = candles[1].close >= candles[0].close;
    let mut stop = if long {
        candles[0].low
    } else {
        candles[0].high
    };
    let mut far = if long {
        candles[0].high
    } else {
        candles[0].low
    };
    let mut speed = step;
    for at in 1..candles.len() {
        let one = &candles[at];
        stop += speed * (far - stop);
        let before = &candles[at - 1];
        if long {
            stop = stop.min(before.low).min(candles[at.saturating_sub(2)].low);
            if one.low < stop {
                long = false;
                stop = far;
                far = one.low;
                speed = step;
            } else if one.high > far {
                far = one.high;
                speed = (speed + step).min(most);
            }
        } else {
            stop = stop
                .max(before.high)
                .max(candles[at.saturating_sub(2)].high);
            if one.high > stop {
                long = true;
                stop = far;
                far = one.high;
                speed = step;
            } else if one.low < far {
                far = one.low;
                speed = (speed + step).min(most);
            }
        }
        out[at] = stop;
    }
    out
}

/// The line that trails price by ATR bands and flips when it is crossed.
pub fn supertrend(candles: &[Candle], period: usize, multiplier: f64) -> Series {
    let range = atr(candles, period);
    let mut out = vec![f64::NAN; candles.len()];
    let (mut upper, mut lower, mut up) = (f64::NAN, f64::NAN, true);
    for (at, one) in candles.iter().enumerate() {
        if !range[at].is_finite() {
            continue;
        }
        let middle = (one.high + one.low) / 2.0;
        let (mut band_up, mut band_down) = (
            middle + multiplier * range[at],
            middle - multiplier * range[at],
        );
        let before = if at > 0 {
            candles[at - 1].close
        } else {
            one.close
        };
        if upper.is_finite() && !(band_up < upper || before > upper) {
            band_up = upper;
        }
        if lower.is_finite() && !(band_down > lower || before < lower) {
            band_down = lower;
        }
        if up && one.close < band_down {
            up = false;
        } else if !up && one.close > band_up {
            up = true;
        }
        upper = band_up;
        lower = band_down;
        out[at] = if up { band_down } else { band_up };
    }
    out
}

/// How far the typical price is from its average, against its mean deviation.
pub fn cci(candles: &[Candle], period: usize) -> Series {
    let typical: Series = candles
        .iter()
        .map(|one| (one.high + one.low + one.close) / 3.0)
        .collect();
    let average = mean(&typical, period);
    let mut out = vec![f64::NAN; candles.len()];
    for (at, avg) in average
        .iter()
        .enumerate()
        .filter(|(_, one)| one.is_finite())
    {
        let last = &typical[at + 1 - period..=at];
        let deviation = last.iter().map(|one| (one - avg).abs()).sum::<f64>() / period as f64;
        out[at] = match deviation {
            0.0 => 0.0,
            deviation => (typical[at] - avg) / (0.015 * deviation),
        };
    }
    out
}

/// Where the close is in the range of the last `period` candles, from 0 down to -100.
pub fn williams(candles: &[Candle], period: usize) -> Series {
    let period = period.max(1);
    let mut out = vec![f64::NAN; candles.len()];
    for at in period - 1..candles.len() {
        let (high, low) = (highest(candles, at, period), lowest(candles, at, period));
        out[at] = match high - low {
            0.0 => -50.0,
            range => (high - candles[at].close) / range * -100.0,
        };
    }
    out
}

/// +DI, -DI and ADX, Wilder's directional movement.
pub fn adx(candles: &[Candle], period: usize) -> [Series; 3] {
    let n = candles.len();
    let (mut plus, mut minus, mut range) =
        (vec![f64::NAN; n], vec![f64::NAN; n], vec![f64::NAN; n]);
    for at in 1..n {
        let (one, before) = (&candles[at], &candles[at - 1]);
        let up = one.high - before.high;
        let down = before.low - one.low;
        plus[at] = if up > down && up > 0.0 { up } else { 0.0 };
        minus[at] = if down > up && down > 0.0 { down } else { 0.0 };
        let gap = (one.high - before.close)
            .abs()
            .max((one.low - before.close).abs());
        range[at] = (one.high - one.low).max(gap);
    }
    let (plus, minus, range) = (
        smoothed(&plus, period),
        smoothed(&minus, period),
        smoothed(&range, period),
    );
    let di = |part: &Series| -> Series {
        part.iter()
            .zip(&range)
            .map(|(p, r)| if *r > 0.0 { p / r * 100.0 } else { f64::NAN })
            .collect()
    };
    let (plus, minus) = (di(&plus), di(&minus));
    let index: Series = plus
        .iter()
        .zip(&minus)
        .map(|(p, m)| match p + m {
            sum if sum > 0.0 => (p - m).abs() / sum * 100.0,
            _ => f64::NAN,
        })
        .collect();
    [plus, minus, smoothed(&index, period)]
}

/// RSI weighted by volume.
pub fn mfi(candles: &[Candle], period: usize) -> Series {
    let typical: Series = candles
        .iter()
        .map(|one| (one.high + one.low + one.close) / 3.0)
        .collect();
    let mut out = vec![f64::NAN; candles.len()];
    let period = period.max(1);
    for (at, slot) in out.iter_mut().enumerate().skip(period) {
        let (mut up, mut down) = (0.0, 0.0);
        for k in at + 1 - period..=at {
            let money = typical[k] * candles[k].volume.max(0.0);
            if typical[k] > typical[k - 1] {
                up += money;
            } else if typical[k] < typical[k - 1] {
                down += money;
            }
        }
        *slot = match down {
            0.0 => 100.0,
            down => 100.0 - 100.0 / (1.0 + up / down),
        };
    }
    out
}

/// Volume added on up closes and taken away on down ones.
pub fn obv(candles: &[Candle]) -> Series {
    let mut total = 0.0;
    let mut out = Vec::with_capacity(candles.len());
    for (at, one) in candles.iter().enumerate() {
        if at > 0 {
            let before = candles[at - 1].close;
            if one.close > before {
                total += one.volume;
            } else if one.close < before {
                total -= one.volume;
            }
        }
        out.push(total);
    }
    out
}

/// The change of the close over `period` candles, in percent.
pub fn roc(candles: &[Candle], period: usize) -> Series {
    (0..candles.len())
        .map(
            |at| match at >= period && candles[at - period].close != 0.0 {
                true => (candles[at].close / candles[at - period].close - 1.0) * 100.0,
                false => f64::NAN,
            },
        )
        .collect()
}

/// The change of the close over `period` candles, in price.
pub fn momentum(candles: &[Candle], period: usize) -> Series {
    (0..candles.len())
        .map(|at| match at >= period {
            true => candles[at].close - candles[at - period].close,
            false => f64::NAN,
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use zt_core::market::UtcSeconds;

    /// The same candles went through the old app's `calculations.ts`; the numbers below are its.
    fn candles() -> Vec<Candle> {
        let one = |at: i64| {
            let close = 100.0 + ((at * 37) % 23) as f64 * 0.5 - ((at * 11) % 7) as f64 * 0.3;
            let open = 100.0 + (((at + 5) * 37) % 23) as f64 * 0.5;
            Candle {
                time: UtcSeconds::new(1_700_000_000 + at * 60).unwrap(),
                open,
                high: open.max(close) + 0.4,
                low: open.min(close) - 0.6,
                close,
                volume: ((at * 13) % 9) as f64,
            }
        };
        (0..60).map(one).collect()
    }

    fn near(found: &Series, first: usize, last: f64) {
        assert_eq!(found.iter().position(|one| one.is_finite()), Some(first));
        let end = *found.last().unwrap();
        assert!((end - last).abs() < 1e-9, "{end} is not {last}");
    }

    #[test]
    fn the_numbers_are_those_of_the_old_app() {
        let all = candles();
        near(&mean(&closes(&all), 20), 19, 104.60999999999974);
        near(&exponential(&closes(&all), 20), 19, 104.78963957724068);
        near(&rsi(&all, 14), 14, 53.33568945930474);
        near(&atr(&all, 14), 14, 6.370999920288456);
        near(&vwap(&all), 0, 104.70202429149795);
        near(&macd(&all, 12, 26, 9)[0], 25, 0.2745684888799218);
        near(&macd(&all, 12, 26, 9)[1], 33, -0.021444634884171095);
        near(&macd(&all, 12, 26, 9)[2], 33, 0.2960131237640929);
        near(&bollinger(&all, 20, 2.0)[0], 19, 111.13254551536437);
        near(&bollinger(&all, 20, 2.0)[2], 19, 98.0874544846356);
        near(&stochastic(&all, 14, 3)[0], 13, 80.95238095238089);
        near(&stochastic(&all, 14, 3)[1], 15, 61.14390659845199);
    }

    #[test]
    fn too_few_candles_give_nothing() {
        let few = &candles()[..5];
        assert!(rsi(few, 14).iter().all(|one| one.is_nan()));
        assert!(mean(&closes(few), 20).iter().all(|one| one.is_nan()));
        assert!(atr(&[], 14).is_empty());
        assert!(stochastic(&[], 14, 3)[0].is_empty());
    }

    #[test]
    fn the_standard_studies_give_numbers_once_they_have_enough_candles() {
        let all = candles();
        let last = all.len() - 1;
        let finite = |series: &Series| series[last].is_finite();
        assert!(finite(&weighted(&closes(&all), 10)));
        assert!(finite(&hull(&all, 9)));
        assert!(donchian(&all, 20).iter().all(finite));
        assert!(keltner(&all, 20, 2.0).iter().all(finite));
        assert!(finite(&parabolic(&all, 0.02, 0.2)));
        assert!(finite(&supertrend(&all, 10, 3.0)));
        assert!(finite(&cci(&all, 20)));
        assert!(adx(&all, 14).iter().all(finite));
        let r = williams(&all, 14)[last];
        assert!((-100.0..=0.0).contains(&r));
        assert!((0.0..=100.0).contains(&mfi(&all, 14)[last]));
        assert_eq!(obv(&all).len(), all.len());
        assert!(finite(&roc(&all, 9)) && finite(&momentum(&all, 10)));
        let cloud = ichimoku(&all, 9, 26, 52);
        assert!(finite(&cloud[0]) && finite(&cloud[1]));
        // Weighted: 1·1 + 2·2 + 3·3 over 6.
        assert_eq!(weighted(&[1.0, 2.0, 3.0], 3)[2], 14.0 / 6.0);
    }
}
