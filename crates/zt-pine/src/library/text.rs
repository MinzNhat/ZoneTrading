//! `str.*` and how numbers read as text.
use crate::{
    library::builtins::text,
    run::eval::{Args, Run, Value},
};
use std::{cell::RefCell, rc::Rc};

pub fn number_text(value: f64, decimals: Option<usize>) -> String {
    match decimals {
        Some(places) => format!("{value:.places$}"),
        None if value.fract() == 0.0 && value.abs() < 1e15 => format!("{value:.0}"),
        None => {
            let text = format!("{value:.8}");
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        }
    }
}

pub(crate) fn format_text(run: &Run, args: &Args) -> String {
    let value = args.get(0, "value").unwrap_or_default();
    let format = args.text(1, "format").unwrap_or_default();
    match (&value, format.as_str()) {
        (Value::Num(n), "format.mintick") => {
            let places = (-run.tick.log10()).ceil().max(0.0) as usize;
            number_text(*n, Some(places))
        }
        (Value::Num(n), "format.percent") => format!("{}%", number_text(*n, Some(2))),
        (Value::Num(n), "format.volume") => compact(*n),
        (Value::Num(n), pattern) if pattern.starts_with('#') || pattern.starts_with('0') => {
            patterned(*n, pattern)
        }
        _ => value.text(),
    }
}

pub(crate) fn compact(n: f64) -> String {
    let (value, unit) = match n.abs() {
        a if a >= 1e9 => (n / 1e9, "B"),
        a if a >= 1e6 => (n / 1e6, "M"),
        a if a >= 1e3 => (n / 1e3, "K"),
        _ => (n, ""),
    };
    format!(
        "{}{unit}",
        number_text((value * 100.0).round() / 100.0, None)
    )
}

pub(crate) fn string(run: &Run, name: &str, args: &Args) -> Option<Value> {
    let first = args
        .get(0, "source")
        .map(|one| one.text())
        .unwrap_or_default();
    Some(match name {
        "tostring" => text(&format_text(run, args)),
        "format" => text(&formatted(&first, &args.list[1.min(args.list.len())..])),
        "format_time" => {
            let ms = args.num(0, "time");
            let pattern = args
                .text(1, "format")
                .unwrap_or("yyyy-MM-dd'T'HH:mm:ssZ".into());
            let zone = args.text(2, "timezone").unwrap_or_default();
            text(&super::time::format_time(ms, &pattern, &zone))
        }
        "match" => {
            let pattern = args.text(1, "regex").unwrap_or_default();
            text(&super::regex::find(&pattern, &first).unwrap_or_default())
        }
        "length" => Value::Num(first.chars().count() as f64),
        "contains" => Value::Bool(first.contains(&args.text(1, "str").unwrap_or_default())),
        "startswith" => Value::Bool(first.starts_with(&args.text(1, "str").unwrap_or_default())),
        "endswith" => Value::Bool(first.ends_with(&args.text(1, "str").unwrap_or_default())),
        "upper" => text(&first.to_uppercase()),
        "lower" => text(&first.to_lowercase()),
        "trim" => text(first.trim()),
        "replace_all" | "replace" => {
            let from = args.text(1, "target").unwrap_or_default();
            let to = args.text(2, "replacement").unwrap_or_default();
            text(&first.replace(&from, &to))
        }
        "tonumber" => Value::Num(first.trim().parse().unwrap_or(f64::NAN)),
        "split" => {
            let by = args.text(1, "separator").unwrap_or_default();
            let parts: Vec<Value> = if by.is_empty() {
                first.chars().map(|c| text(&c.to_string())).collect()
            } else {
                first.split(by.as_str()).map(text).collect()
            };
            Value::List(Rc::new(RefCell::new(parts)))
        }
        "pos" => {
            let wanted = args.text(1, "str").unwrap_or_default();
            match first.find(&wanted) {
                Some(at) => Value::Num(first[..at].chars().count() as f64),
                None => Value::Na,
            }
        }
        "repeat" => {
            let times = args.num_or(1, "repeat", 0.0).max(0.0) as usize;
            let between = args.text(2, "separator").unwrap_or_default();
            text(&vec![first.clone(); times].join(&between))
        }
        "substring" => {
            let from = args.num_or(1, "begin_pos", 0.0) as usize;
            let to = args
                .num_or(2, "end_pos", f64::MAX)
                .min(first.chars().count() as f64) as usize;
            text(
                &first
                    .chars()
                    .skip(from)
                    .take(to.saturating_sub(from))
                    .collect::<String>(),
            )
        }
        _ => return None,
    })
}

/// A number written by a pattern like `#.##`, `0.00` or `#,##0.0`: `0` digits always show,
/// `#` digits only when they are not zero, a comma groups the thousands.
pub(crate) fn patterned(n: f64, pattern: &str) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    let (percent, pattern) = match pattern.strip_suffix('%') {
        Some(rest) => (true, rest),
        None => (false, pattern),
    };
    let n = if percent { n * 100.0 } else { n };
    let (whole, tail) = pattern.split_once('.').unwrap_or((pattern, ""));
    let places = tail.chars().filter(|c| matches!(c, '0' | '#')).count();
    let must = tail.chars().filter(|&c| c == '0').count();
    let least_whole = whole.chars().filter(|&c| c == '0').count();
    let mut digits = format!("{:.*}", places, n.abs());
    if places > must {
        // Optional places drop their trailing zeros.
        let keep = digits.len() - (places - must);
        while digits.len() > keep && digits.ends_with('0') {
            digits.pop();
        }
        if digits.ends_with('.') {
            digits.pop();
        }
    }
    let (int_part, frac) = match digits.split_once('.') {
        Some((i, f)) => (i.to_string(), format!(".{f}")),
        None => (digits.clone(), String::new()),
    };
    let mut int_part = format!("{:0>width$}", int_part, width = least_whole.max(1));
    if least_whole == 0 && int_part == "0" && !frac.is_empty() {
        int_part = "0".into();
    }
    if whole.contains(',') {
        let chars: Vec<char> = int_part.chars().collect();
        let mut grouped = String::new();
        for (at, c) in chars.iter().enumerate() {
            if at > 0 && (chars.len() - at).is_multiple_of(3) {
                grouped.push(',');
            }
            grouped.push(*c);
        }
        int_part = grouped;
    }
    let sign = if n < 0.0
        && (int_part.chars().any(|c| c.is_ascii_digit() && c != '0')
            || frac.chars().any(|c| c.is_ascii_digit() && c != '0'))
    {
        "-"
    } else {
        ""
    };
    format!("{sign}{int_part}{frac}{}", if percent { "%" } else { "" })
}

/// `str.format`: `{0}`, `{1,number,#.##}`, `{0,number,percent}`, `{0,number,integer}` and
/// `{0,date,HH:mm}` placeholders; quoted braces stay as they are.
pub(crate) fn formatted(source: &str, values: &[Value]) -> String {
    let mut out = String::new();
    let mut rest = source;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let inside = &after[..close];
        let mut parts = inside.splitn(3, ',').map(str::trim);
        let index = parts.next().and_then(|i| i.parse::<usize>().ok());
        match index.and_then(|i| values.get(i)) {
            Some(value) => {
                let kind = parts.next().unwrap_or("");
                let style = parts.next().unwrap_or("");
                out.push_str(&placed(value, kind, style));
            }
            None => {
                out.push('{');
                out.push_str(inside);
                out.push('}');
            }
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

fn placed(value: &Value, kind: &str, style: &str) -> String {
    match (value, kind, style) {
        (Value::Num(n), "number", "integer") => patterned(n.round(), "#,##0"),
        (Value::Num(n), "number", "percent") => patterned(*n, "#,##0%"),
        (Value::Num(n), "number", "currency") => format!("${}", patterned(*n, "#,##0.00")),
        (Value::Num(n), "number", "") => patterned(*n, "#,##0.###"),
        (Value::Num(n), "number", pattern) => patterned(*n, pattern),
        (Value::Num(n), "date" | "time", pattern) => {
            let pattern = if pattern.is_empty() {
                "yyyy-MM-dd HH:mm"
            } else {
                pattern
            };
            super::time::format_time(*n, pattern, "UTC")
        }
        (Value::Num(n), _, _) => number_text(*n, None),
        (other, _, _) => other.text(),
    }
}
