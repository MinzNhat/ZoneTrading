//! Time in Pine: periods, sessions, zones and written dates.
use zt_core::market::UtcSeconds;
use zt_core::time::clock::CivilTime;

pub fn period_seconds(period: &str) -> i64 {
    let digits: String = period.chars().take_while(char::is_ascii_digit).collect();
    let count: i64 = digits.parse().unwrap_or(1);
    match period.trim_start_matches(char::is_numeric) {
        "" => count * 60,
        "S" => count,
        "D" => count * 86_400,
        "W" => count * 604_800,
        "M" => count * 2_592_000,
        _ => 60,
    }
}

/// Seconds east of UTC for a time zone: `UTC`, `GMT+7`, `UTC-03:30`, `+05:00`, or a few
/// common IANA names (standard time; summer time is not followed).
pub fn zone_offset(zone: &str) -> i64 {
    let named = match zone {
        "Asia/Karachi" | "Asia/Tashkent" => Some(5 * 3600),
        "Asia/Kolkata" | "Asia/Calcutta" => Some(5 * 3600 + 1800),
        "Asia/Dhaka" => Some(6 * 3600),
        "Asia/Ho_Chi_Minh" | "Asia/Saigon" | "Asia/Bangkok" | "Asia/Jakarta" => Some(7 * 3600),
        "Asia/Singapore" | "Asia/Hong_Kong" | "Asia/Shanghai" | "Asia/Taipei" | "Asia/Manila"
        | "Australia/Perth" => Some(8 * 3600),
        "Asia/Tokyo" | "Asia/Seoul" => Some(9 * 3600),
        "Australia/Sydney" => Some(10 * 3600),
        "Asia/Dubai" => Some(4 * 3600),
        "Europe/Moscow" | "Europe/Istanbul" | "Asia/Riyadh" => Some(3 * 3600),
        "Europe/Athens" | "Africa/Cairo" | "Africa/Johannesburg" => Some(2 * 3600),
        "Europe/Berlin" | "Europe/Paris" | "Europe/Madrid" | "Europe/Rome" | "Europe/Zurich"
        | "Europe/Amsterdam" => Some(3600),
        "Europe/London" | "Etc/UTC" | "UTC" | "GMT" => Some(0),
        "America/New_York" | "America/Toronto" => Some(-5 * 3600),
        "America/Chicago" => Some(-6 * 3600),
        "America/Denver" => Some(-7 * 3600),
        "America/Los_Angeles" => Some(-8 * 3600),
        "America/Sao_Paulo" => Some(-3 * 3600),
        _ => None,
    };
    if let Some(found) = named {
        return found;
    }
    let rest = zone.trim_start_matches("UTC").trim_start_matches("GMT");
    let sign = match rest.chars().next() {
        Some('+') => 1,
        Some('-') => -1,
        _ => return 0,
    };
    let (h, m) = rest[1..].split_once(':').unwrap_or((&rest[1..], "0"));
    let (h, m): (i64, i64) = (h.parse().unwrap_or(0), m.parse().unwrap_or(0));
    sign * (h * 3600 + m * 60)
}

/// The period of `tf` that UTC second `t` falls in, numbered: two bars in the same one share it.
pub(crate) fn period_of(t: i64, tf: &str) -> i64 {
    if tf.ends_with('M') {
        let civil = CivilTime::from_utc(
            UtcSeconds::new(t).unwrap_or(UtcSeconds::new(0).expect("0 is a valid UTC second")),
        );
        let count = period_seconds(tf) / 2_592_000;
        return (civil.year * 12 + civil.month - 1).div_euclid(count.max(1));
    }
    let length = period_seconds(tf).max(1);
    // Weeks begin on Monday; 1970-01-01 was a Thursday.
    let shift = if tf.ends_with('W') { 3 * 86_400 } else { 0 };
    (t + shift).div_euclid(length)
}

/// Whether UTC second `t` is inside `session` ("0930-1600", "2200-0200", with ":1234567" days).
pub(crate) fn in_session(t: i64, session: &str, zone: &str) -> bool {
    let local = t + zone_offset(zone);
    let (spans, days) = session.split_once(':').unwrap_or((session, ""));
    if !days.is_empty() {
        let day = ((local.div_euclid(86_400) + 4).rem_euclid(7) + 1).to_string();
        if !days.contains(day.as_str()) {
            return false;
        }
    }
    let minute = local.rem_euclid(86_400) / 60;
    spans.split(',').any(|span| {
        let Some((from, to)) = span.split_once('-') else {
            return false;
        };
        let at = |hhmm: &str| -> Option<i64> {
            let n: i64 = hhmm.trim().parse().ok()?;
            Some((n / 100) * 60 + n % 100)
        };
        let (Some(from), Some(to)) = (at(from), at(to)) else {
            return false;
        };
        if from <= to {
            minute >= from && minute < to
        } else {
            minute >= from || minute < to
        }
    })
}

/// Minutes east of UTC of a zone such as `UTC`, `GMT+3`, `UTC-05:30` or `+0200`.
pub(crate) fn zone_minutes(zone: &str) -> i64 {
    let zone = zone.trim();
    let rest = zone
        .strip_prefix("UTC")
        .or_else(|| zone.strip_prefix("GMT"))
        .unwrap_or(zone)
        .trim();
    let Some(sign) = rest.chars().next().filter(|one| *one == '+' || *one == '-') else {
        return 0;
    };
    let digits: String = rest[1..].chars().filter(char::is_ascii_digit).collect();
    let (hours, minutes) = match digits.len() {
        1 | 2 => (digits.parse::<i64>().unwrap_or(0), 0),
        3 => (
            digits[..1].parse().unwrap_or(0),
            digits[1..].parse().unwrap_or(0),
        ),
        4 => (
            digits[..2].parse().unwrap_or(0),
            digits[2..].parse().unwrap_or(0),
        ),
        _ => (0, 0),
    };
    let whole = hours * 60 + minutes;
    if sign == '-' {
        -whole
    } else {
        whole
    }
}

/// A written date as milliseconds since 1970, in the forms Pine's `timestamp` reads.
pub(crate) fn date_text_ms(text: &str) -> Option<f64> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let text = text.trim();
    let number = |part: &str| part.parse::<i64>().ok();
    let clock = |part: &str| -> Option<(i64, i64, i64)> {
        let mut pieces = part.split(':');
        let h = number(pieces.next()?)?;
        let m = pieces.next().map_or(Some(0), number)?;
        let s = pieces
            .next()
            .map_or(Some(0), |one| number(one.split('.').next().unwrap_or("0")))?;
        Some((h, m, s))
    };
    let (date, time, zone) = if text.len() >= 10 && text.as_bytes()[4] == b'-' {
        // ISO: the date, then a time after a space or T, perhaps with a zone.
        let (date, rest) = text.split_at(10);
        let rest = rest.trim_start_matches(['T', ' ']);
        let cut = rest[1.min(rest.len())..]
            .find(['+', '-', 'Z'])
            .map(|at| at + 1.min(rest.len()));
        let (time, zone) = match cut {
            Some(at) => rest.split_at(at),
            None => (rest, ""),
        };
        let mut parts = date.split('-');
        let ymd = (
            number(parts.next()?)?,
            number(parts.next()?)?,
            number(parts.next()?)?,
        );
        (ymd, time.trim().to_string(), zone.trim().to_string())
    } else {
        // "20 Feb 2020 15:30 +0200"
        let mut parts = text.split_whitespace();
        let day = number(parts.next()?)?;
        let month = parts.next()?.to_ascii_lowercase();
        let month = MONTHS.iter().position(|one| month.starts_with(one))? as i64 + 1;
        let year = number(parts.next()?)?;
        let time = parts.next().unwrap_or("").to_string();
        let zone = parts.next().unwrap_or("").to_string();
        ((year, month, day), time, zone)
    };
    let (h, m, s) = if time.is_empty() {
        (0, 0, 0)
    } else {
        clock(&time)?
    };
    let zone = match zone.as_str() {
        "" | "Z" => 0,
        other => zone_minutes(other),
    };
    let days = days_from_civil(date.0, date.1, date.2);
    let seconds = days * 86_400 + h * 3600 + m * 60 + s - zone * 60;
    Some(seconds as f64 * 1000.0)
}

pub(crate) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod date_tests {
    use super::{date_text_ms, zone_minutes};

    #[test]
    fn written_dates_read_as_pine_reads_them() {
        let jan_first = 1_704_067_200_000.0;
        assert_eq!(date_text_ms("2024-01-01 00:00"), Some(jan_first));
        assert_eq!(date_text_ms("2024-01-01"), Some(jan_first));
        assert_eq!(date_text_ms("2024-01-01T02:00:00+02:00"), Some(jan_first));
        assert_eq!(date_text_ms("01 Jan 2024 00:00 +0000"), Some(jan_first));
        assert_eq!(date_text_ms("1 January 2024 03:00 GMT+3"), Some(jan_first));
        assert_eq!(zone_minutes("UTC-05:30"), -330);
        assert_eq!(zone_minutes("GMT+7"), 420);
        assert_eq!(date_text_ms("not a date"), None);
    }
}

/// `str.format_time`: a time in ms written with a pattern such as "yyyy-MM-dd HH:mm".
pub(crate) fn format_time(ms: f64, pattern: &str, zone: &str) -> String {
    if ms.is_nan() {
        return String::new();
    }
    let local = (ms / 1000.0).floor() as i64 + zone_offset(zone);
    let Some(at) = UtcSeconds::new(local) else {
        return String::new();
    };
    let civil = CivilTime::from_utc(at);
    let weekday = (local.div_euclid(86_400) + 4).rem_euclid(7) as usize;
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    const DAYS: [&str; 7] = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // Text in single quotes is written as it is.
        if c == '\'' {
            let end = chars[i + 1..].iter().position(|one| *one == '\'');
            let end = end.map_or(chars.len(), |end| i + 1 + end);
            out.extend(&chars[i + 1..end]);
            i = end + 1;
            continue;
        }
        let run = chars[i..].iter().take_while(|one| **one == c).count();
        let pad = |value: i64| format!("{value:0run$}");
        let hour12 = (civil.hour + 11) % 12 + 1;
        let piece = match c {
            'y' if run == 2 => format!("{:02}", civil.year % 100),
            'y' => pad(civil.year),
            'M' if run >= 4 => MONTHS[(civil.month - 1) as usize].to_string(),
            'M' if run == 3 => MONTHS[(civil.month - 1) as usize][..3].to_string(),
            'M' => pad(civil.month),
            'd' => pad(civil.day),
            'H' => pad(civil.hour),
            'h' => pad(hour12),
            'm' => pad(civil.minute),
            's' => pad(civil.second),
            'S' => "0".repeat(run),
            'a' => if civil.hour < 12 { "AM" } else { "PM" }.to_string(),
            'E' if run >= 4 => DAYS[weekday].to_string(),
            'E' => DAYS[weekday][..3].to_string(),
            'Z' => {
                let offset = zone_offset(zone) / 60;
                let sign = if offset < 0 { '-' } else { '+' };
                format!("{sign}{:02}{:02}", offset.abs() / 60, offset.abs() % 60)
            }
            other => other.to_string().repeat(run),
        };
        out.push_str(&piece);
        i += run;
    }
    out
}

#[cfg(test)]
mod format_tests {
    use super::format_time;

    #[test]
    fn writes_the_pattern() {
        // 2024-03-05 14:07:09 UTC, a Tuesday.
        let ms = 1_709_647_629_000.0;
        assert_eq!(
            format_time(ms, "yyyy-MM-dd HH:mm:ss", ""),
            "2024-03-05 14:07:09"
        );
        assert_eq!(
            format_time(ms, "dd MMM yy, h:mm a", ""),
            "05 Mar 24, 2:07 PM"
        );
        assert_eq!(format_time(ms, "EEEE 'at' HH", ""), "Tuesday at 14");
    }
}
