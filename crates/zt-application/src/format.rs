//! Formatting and parsing helpers for trading prices, quantities, money, and timestamps.

/// Formats a positive price with `digits` decimals, or an em dash when non-positive.
pub fn price(value: f64, digits: usize) -> String {
    match value {
        value if value > 0.0 => format!("{value:.digits$}"),
        _ => "—".into(),
    }
}

/// Formats an optional price with `digits` decimals, showing an em dash when absent or non-positive.
pub fn optional(value: Option<f64>, digits: usize) -> String {
    price(value.unwrap_or(0.0), digits)
}

/// Formats an ISO-8601 timestamp up to the minute (`YYYY-MM-DD HH:MM`).
pub fn time(text: &str) -> String {
    text.replace('T', " ").chars().take(16).collect()
}

/// Parses a positive decimal number, accepting either `,` or `.` as the decimal separator.
pub fn number(text: &str) -> Option<f64> {
    let value = text.trim().replace(',', ".").parse::<f64>().ok();
    value.filter(|one| *one > 0.0)
}

/// Formats an optional price for an input field, or an empty string when absent.
pub fn value(price: Option<f64>, digits: usize) -> String {
    price.map_or(String::new(), |one| format!("{one:.digits$}"))
}

/// 100000 as 100,000.00, like the old account line.
pub fn grouped(value: f64) -> String {
    let fixed = format!("{:.2}", value.abs());
    let (whole, cents) = fixed.split_once('.').unwrap_or((&fixed, "00"));
    let mut out = String::new();
    for (at, digit) in whole.chars().enumerate() {
        if at > 0 && (whole.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    let sign = if value < 0.0 { "-" } else { "" };
    format!("{sign}{out}.{cents}")
}

/// Formats a monetary amount with thousands separators and a leading `+` when positive.
pub fn money_signed(value: f64) -> String {
    let sign = if value > 0.0 { "+" } else { "" };
    format!("{sign}{}", grouped(value))
}

/// Watched prices from other symbols carry five decimals; drop the zeros.
pub fn trim(text: String) -> String {
    match text.contains('.') {
        true => {
            let cut = text.trim_end_matches('0');
            let cut = cut.strip_suffix('.').unwrap_or(cut);
            cut.to_string()
        }
        false => text,
    }
}

/// A typed bound of the history filter as seconds.
pub fn history_secs(text: &str) -> Option<i64> {
    let text = text.trim();
    match text.len() {
        10 => parse_iso_secs(&format!("{text} 00:00:00")),
        16 => parse_iso_secs(&format!("{text}:00")),
        _ => parse_iso_secs(text),
    }
}

/// A time as the filter of the history shows it, in UTC like the deals.
pub fn minute_text(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400);
    // Civil date from days since 1970 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        rest / 3600,
        rest % 3600 / 60
    )
}

/// Parses an ISO-8601 UTC timestamp (`YYYY-MM-DD[T ]HH:MM:SS...`) into Unix seconds.
pub fn parse_iso_secs(raw: &str) -> Option<i64> {
    let bytes = raw.trim().as_bytes();
    if bytes.len() < 19 {
        return None;
    }
    let num = |a: usize, b: usize| {
        std::str::from_utf8(bytes.get(a..b)?)
            .ok()?
            .parse::<i64>()
            .ok()
    };
    let y = num(0, 4)?;
    let m = num(5, 7)?;
    let d = num(8, 10)?;
    let hh = num(11, 13)?;
    let mm = num(14, 16)?;
    let ss = num(17, 19)?;
    // Howard Hinnant's civil-to-days algorithm (UTC).
    let yr = if m <= 2 { y - 1 } else { y };
    let era = if yr >= 0 { yr } else { yr - 399 } / 400;
    let yoe = yr - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3_600 + mm * 60 + ss)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_formats_positive_and_hides_non_positive() {
        assert_eq!(price(0.0, 2), "—");
        assert_eq!(price(-1.0, 2), "—");
        assert_eq!(price(1.23456, 2), "1.23");
    }

    #[test]
    fn grouped_formats_thousands_signs_and_rounding() {
        assert_eq!(grouped(100_000.0), "100,000.00");
        assert_eq!(grouped(-1234.5), "-1,234.50");
        assert_eq!(grouped(0.0), "0.00");
        assert_eq!(grouped(999.999), "1,000.00");
    }

    #[test]
    fn money_signed_adds_plus_only_for_positive() {
        assert_eq!(money_signed(5.0), "+5.00");
        assert_eq!(money_signed(-5.0), "-5.00");
        assert_eq!(money_signed(0.0), "0.00");
    }

    #[test]
    fn trim_drops_trailing_zeros_and_decimal_point() {
        assert_eq!(trim("1.50000".into()), "1.5");
        assert_eq!(trim("2.000".into()), "2");
        assert_eq!(trim("15".into()), "15");
    }

    #[test]
    fn number_parses_positive_with_comma_or_dot() {
        assert_eq!(number(" 1,5 "), Some(1.5));
        assert_eq!(number("0"), None);
        assert_eq!(number("abc"), None);
    }

    #[test]
    fn parse_iso_secs_handles_epoch_leap_day_and_short_input() {
        assert_eq!(parse_iso_secs("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso_secs("2024-02-29 12:30:00"), Some(1_709_209_800));
        assert_eq!(parse_iso_secs("2024-02-29"), None);
    }

    #[test]
    fn minute_text_formats_epoch_leap_day_and_pre_epoch() {
        assert_eq!(minute_text(0), "1970-01-01 00:00");
        assert_eq!(minute_text(1_709_209_800), "2024-02-29 12:30");
        assert_eq!(minute_text(-60), "1969-12-31 23:59");
    }

    #[test]
    fn history_secs_accepts_date_only_and_date_with_minute() {
        assert_eq!(history_secs("2024-02-29"), history_secs("2024-02-29 00:00"));
        assert_eq!(history_secs("2024-02-29 12:30"), Some(1_709_209_800));
    }

    #[test]
    fn history_secs_and_minute_text_roundtrip() {
        for secs in [0, 60, -60, 1_700_000_040, 1_709_209_800, 2_000_000_040] {
            assert_eq!(history_secs(&minute_text(secs)), Some(secs));
        }
    }
}
