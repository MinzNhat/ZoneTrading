//! Time zone conversion, session windows, pivot checks, and volume profile helpers.

use super::DAY;
use zt_core::{market::Candle, time::time_zone};

/// The local date (as UTC seconds of its midnight), minutes after midnight and weekday (0 is
/// Sunday) of a moment in a zone.
pub fn clock(time: i64, zone: &str) -> (i64, i64, i64) {
    let local = time + time_zone::offset(zone, time).unwrap_or(0) * 60;
    let date = local.div_euclid(DAY) * DAY;
    let weekday = (local.div_euclid(DAY) + 4).rem_euclid(7);
    (date, local.rem_euclid(DAY) / 60, weekday)
}

/// Whether a moment is inside `HHMM-HHMM[:days]` in a zone.
pub(super) fn in_session(time: i64, hours: &str, zone: &str) -> bool {
    let (span, days) = hours.split_once(':').unwrap_or((hours, ""));
    let Some((from, to)) = span.split_once('-') else {
        return false;
    };
    let minutes = |text: &str| -> Option<i64> {
        let all = text.as_bytes();
        (all.len() == 4 && all.iter().all(u8::is_ascii_digit)).then(|| {
            let number: i64 = text.parse().unwrap_or(0);
            number / 100 * 60 + number % 100
        })
    };
    let (Some(start), Some(end)) = (minutes(from), minutes(to)) else {
        return false;
    };
    let (_, now, weekday) = clock(time, zone);
    let weekday = if start > end && now >= start {
        (weekday + 1) % 7
    } else {
        weekday
    };
    if !days.is_empty() && !days.contains(char::from(b'1' + weekday as u8)) {
        return false;
    }
    start == end
        || if start < end {
            now >= start && now < end
        } else {
            now >= start || now < end
        }
}

/// The value of a swing confirmed by `lookback` candles on each side, at `index - lookback`.
pub fn confirmed_pivot(bars: &[Candle], index: usize, lookback: usize, high: bool) -> Option<f64> {
    let mid = index.checked_sub(lookback)?;
    if mid < lookback || index >= bars.len() {
        return None;
    }
    let pick = |at: usize| if high { bars[at].high } else { bars[at].low };
    let value = pick(mid);
    for at in mid - lookback..=index {
        if at == mid {
            continue;
        }
        let other = pick(at);
        let beyond = match (high, at < mid) {
            (true, true) => other > value,
            (true, false) => other >= value,
            (false, true) => other < value,
            (false, false) => other <= value,
        };
        if beyond {
            return None;
        }
    }
    Some(value)
}

pub(super) fn lower_bound(bars: &[Candle], time: i64) -> usize {
    bars.partition_point(|one| one.time.value() < time)
}

pub(super) fn utc_hour(time: i64) -> i64 {
    time.rem_euclid(DAY) / 3600
}

/// A volume written short: `1.25B`, `3.40M`, `12.5K` and so on.
pub fn volume_label(value: f64) -> String {
    if value >= 1e9 {
        format!("{:.2}B", value / 1e9)
    } else if value >= 1e6 {
        format!("{:.2}M", value / 1e6)
    } else if value >= 1e3 {
        format!("{:.2}K", value / 1e3)
    } else {
        let value = (value * 100.0).round() / 100.0;
        format!("{value}")
    }
}

/// A volume spread over the rows of a range, as the old app's `VolumeAccumulator` does.
pub(super) fn spread(rows: &mut [f64], base: f64, step: f64, (low, high, volume): (f64, f64, f64)) {
    let count = rows.len();
    let top = base + step * count as f64;
    if volume <= 0.0 || step <= 0.0 || high < base || low > top || count == 0 {
        return;
    }
    let row = |price: f64| (((price - base) / step).floor().max(0.0) as usize).min(count - 1);
    let first = row(low);
    let last = row(high).max(first);
    if high <= low {
        rows[first] += volume;
        return;
    }
    let span = high - low;
    let part = |from: f64, to: f64| volume * (to - from).max(0.0) / span;
    let edge = |at: usize| base + at as f64 * step;
    if first == last {
        rows[first] += part(low.max(edge(first)), high.min(edge(first + 1)));
        return;
    }
    rows[first] += part(low.max(base), high.min(edge(first + 1)));
    rows[last] += part(low.max(edge(last)), high.min(top));
    for one in rows.iter_mut().take(last).skip(first + 1) {
        *one += volume * step / span;
    }
}

pub(super) fn capital(word: &str) -> String {
    let mut all = word.chars();
    all.next()
        .map(|first| first.to_uppercase().chain(all).collect())
        .unwrap_or_default()
}

/// Year, month and day of a count of days since 1970-01-01.
pub(super) fn civil(seconds: i64) -> (i64, i64, i64) {
    let z = seconds.div_euclid(DAY) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

pub(super) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_sessions_are_those_of_the_zone() {
        // 2024-03-12 13:30 UTC is 09:30 in New York (summer time).
        let time = 1_710_250_200;
        let (date, minutes, weekday) = clock(time, "America/New_York");
        assert_eq!((minutes, weekday), (570, 2));
        assert_eq!(civil(date), (2024, 3, 12));
        assert_eq!(days_from_civil(2024, 3, 1) * DAY, date - 11 * DAY);
        assert!(in_session(time, "0930-1600", "America/New_York"));
        assert!(!in_session(time, "0930-1600:1", "America/New_York"));
        assert!(!in_session(time, "2000-1000", "UTC"));
    }

    #[test]
    fn volume_words_are_short() {
        assert_eq!(volume_label(1_234_567.0), "1.23M");
        assert_eq!(volume_label(12.345), "12.35");
    }
}
