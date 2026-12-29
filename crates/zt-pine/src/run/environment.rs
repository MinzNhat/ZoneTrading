//! What a script reads about its chart: the bar's time, the symbol, the timeframe, the
//! bar state, and the `request.*` / `ticker.*` calls built on them.
use super::eval::{Args, Done, Run, Value};
use crate::{
    library::builtins::text,
    library::time::{
        date_text_ms, days_from_civil, in_session, period_of, period_seconds, zone_minutes,
        zone_offset,
    },
};
use zt_core::market::UtcSeconds;
use zt_core::time::clock::CivilTime;

pub(crate) fn constant(run: &mut Run, name: &str) -> Option<Value> {
    if let Some(found) = name.strip_prefix("syminfo.") {
        return symbol_fact(run, found);
    }
    let candle = run.candles.get(run.bar).copied();
    let civil = candle
        .and_then(|one| UtcSeconds::new(one.time.value()))
        .map(CivilTime::from_utc);
    let last = run.candles.len().saturating_sub(1);
    Some(match name {
        "math.pi" => Value::Num(std::f64::consts::PI),
        "math.e" => Value::Num(std::f64::consts::E),
        "math.phi" => Value::Num(std::f64::consts::GOLDEN_RATIO),
        "math.rphi" => Value::Num(1.0 / std::f64::consts::GOLDEN_RATIO),
        "last_bar_index" => Value::Num(last as f64),
        // Every drawing of a kind that is still on the chart, oldest first.
        "label.all" => all_of("label", run.out.labels.iter().map(Option::is_some)),
        "line.all" => all_of("line", run.out.lines.iter().map(Option::is_some)),
        "box.all" => all_of("box", run.out.boxes.iter().map(Option::is_some)),
        "polyline.all" => all_of("polyline", run.out.polylines.iter().map(Option::is_some)),
        "table.all" => all_of("table", run.out.tables.iter().map(Option::is_some)),
        "linefill.all" => all_of("linefill", run.out.linefills.iter().map(Option::is_some)),
        "zt.position.all" => all_of("zt.position", run.out.positions.iter().map(Option::is_some)),
        "barstate.islast" | "barstate.isrealtime" => Value::Bool(run.bar == last),
        "barstate.isfirst" => Value::Bool(run.bar == 0),
        "barstate.ishistory" => Value::Bool(run.bar < last),
        "barstate.isconfirmed" => Value::Bool(run.bar < last),
        "barstate.isnew" => Value::Bool(true),
        "barstate.islastconfirmedhistory" => Value::Bool(run.bar + 1 == last),
        "chart.fg_color" => Value::Colour(0xd1d4_dcff),
        "chart.bg_color" => Value::Colour(0x1317_22ff),
        "chart.is_standard" => Value::Bool(true),
        "chart.is_heikinashi"
        | "chart.is_renko"
        | "chart.is_kagi"
        | "chart.is_linebreak"
        | "chart.is_pnf"
        | "chart.is_range" => Value::Bool(false),
        "chart.left_visible_bar_time" => Value::Num(
            run.candles
                .first()
                .map_or(0.0, |c| (c.time.value() * 1000) as f64),
        ),
        "chart.right_visible_bar_time" => Value::Num(
            run.candles
                .last()
                .map_or(0.0, |c| (c.time.value() * 1000) as f64),
        ),
        "timeframe.period" => text(&run.period),
        "timeframe.multiplier" => {
            let digits: String = run
                .period
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            Value::Num(digits.parse().unwrap_or(1.0))
        }
        "timeframe.isintraday" => Value::Bool(period_seconds(&run.period) < 86_400),
        "timeframe.isdaily" => Value::Bool(run.period.ends_with('D')),
        "timeframe.isweekly" => Value::Bool(run.period.ends_with('W')),
        "timeframe.ismonthly" => Value::Bool(run.period.ends_with('M')),
        "timeframe.isminutes" => Value::Bool(run.period.chars().all(|c| c.is_ascii_digit())),
        "timeframe.isseconds" => Value::Bool(run.period.ends_with('S')),
        "timeframe.isticks" => Value::Bool(run.period.ends_with('T')),
        "timeframe.isdwm" => Value::Bool(period_seconds(&run.period) >= 86_400),
        "timeframe.main_period" => text(&run.period),
        "year" => Value::Num(civil?.year as f64),
        "month" => Value::Num(civil?.month as f64),
        "dayofmonth" => Value::Num(civil?.day as f64),
        "hour" => Value::Num(civil?.hour as f64),
        "minute" => Value::Num(civil?.minute as f64),
        "second" => Value::Num(civil?.second as f64),
        "dayofweek" => {
            let days = candle?.time.value().div_euclid(86_400);
            Value::Num(((days + 4).rem_euclid(7) + 1) as f64)
        }
        // The ISO week of the bar's day: Monday starts it, week 1 holds the first Thursday.
        "weekofyear" => {
            let days = candle?.time.value().div_euclid(86_400);
            Value::Num(iso_week(days) as f64)
        }
        // The trading day as midnight UTC of the bar's day.
        "time_tradingday" => {
            let days = candle?.time.value().div_euclid(86_400);
            Value::Num((days * 86_400_000) as f64)
        }
        "dayofweek.sunday" => Value::Num(1.0),
        "dayofweek.monday" => Value::Num(2.0),
        "dayofweek.tuesday" => Value::Num(3.0),
        "dayofweek.wednesday" => Value::Num(4.0),
        "dayofweek.thursday" => Value::Num(5.0),
        "dayofweek.friday" => Value::Num(6.0),
        "dayofweek.saturday" => Value::Num(7.0),
        // The close of the last bar stands for "now": the script sees no clock of its own.
        "timenow" => {
            let last = run.candles.last()?;
            Value::Num(((last.time.value() + period_seconds(&run.period)) * 1000) as f64)
        }
        _ => {
            if let Some(val) = crate::library::strategy::strategy_constant(run, name) {
                return Some(val);
            }
            // Words Pine keeps as names: plot.style_line, shape.triangleup, location.abovebar…
            let (space, word) = name.split_once('.')?;
            match space {
                "plot" | "shape" | "location" | "size" | "line" | "label" | "extend" | "xloc"
                | "yloc" | "hline" | "position" | "text" | "display" | "format" | "dayofweek"
                | "currency" | "barmerge" | "order" | "font" | "alert" | "scale" | "adjustment"
                | "session" | "strategy" => text(&format!("{space}.{word}")),
                _ => return None,
            }
        }
    })
}

pub(crate) fn call(run: &mut Run, name: &str, args: &Args) -> Option<Done<Value>> {
    if let Some(found) = name.strip_prefix("ticker.") {
        return Some(Ok(ticker(found, args)));
    }
    if let Some(found) = name.strip_prefix("request.") {
        return Some(Ok(request(run, found, args)));
    }
    let known = matches!(
        name,
        "timestamp"
            | "timeframe.in_seconds"
            | "timeframe.change"
            | "timeframe.from_seconds"
            | "time"
            | "time_close"
            | "year"
            | "month"
            | "dayofmonth"
            | "dayofweek"
            | "weekofyear"
            | "hour"
            | "minute"
            | "second"
    );
    known.then(|| dated(run, name, args))
}

fn dated(run: &mut Run, name: &str, args: &Args) -> Done<Value> {
    match name {
        "timestamp" => {
            // A date written out: "2024-01-01 00:00", "2020-02-20T15:30:00+02:00",
            // "20 Feb 2020 15:30 +0200".
            if let Some(Value::Text(first)) = args.list.first() {
                if let Some(ms) = date_text_ms(first) {
                    return Ok(Value::Num(ms));
                }
            }
            // timestamp(timezone, year, ...) gives the zone first.
            let zone = match args.list.first() {
                Some(Value::Text(zone)) => zone_minutes(zone),
                _ => 0,
            };
            let nums: Vec<f64> = args
                .list
                .iter()
                .map(Value::num)
                .filter(|n| !n.is_nan())
                .collect();
            let [y, mo, d] =
                [nums.first(), nums.get(1), nums.get(2)].map(|one| one.copied().unwrap_or(1.0));
            let (h, mi, s) = (
                nums.get(3).copied().unwrap_or(0.0),
                nums.get(4).copied().unwrap_or(0.0),
                nums.get(5).copied().unwrap_or(0.0),
            );
            let days = days_from_civil(y as i64, mo as i64, d as i64);
            let seconds = (days * 86_400) as f64 + h * 3600.0 + mi * 60.0 + s - zone as f64 * 60.0;
            Ok(Value::Num(seconds * 1000.0))
        }
        "timeframe.from_seconds" => Ok(text(&from_seconds(args.num(0, "seconds")))),
        "timeframe.in_seconds" => {
            let tf = args.text(0, "timeframe").filter(|one| !one.is_empty());
            let tf = tf.unwrap_or_else(|| run.period.to_string());
            Ok(Value::Num(period_seconds(&tf) as f64))
        }
        "timeframe.change" => {
            let tf = args.text(0, "timeframe").unwrap_or_default();
            let now = run.candles.get(run.bar).map(|c| c.time.value());
            let before = run.bar.checked_sub(1).and_then(|at| run.candles.get(at));
            Ok(Value::Bool(match (now, before) {
                (Some(now), Some(before)) => {
                    let before = before.time.value();
                    match tf.trim().is_empty() {
                        true => period_of(now, &tf) != period_of(before, &tf),
                        false => run.period_number(now, &tf) != run.period_number(before, &tf),
                    }
                }
                _ => true,
            }))
        }
        // `time(tf, session, zone)`: the bar's time when it is inside the session, else na.
        "time" | "time_close" => {
            let Some(candle) = run.candles.get(run.bar) else {
                return Ok(Value::Na);
            };
            let t = candle.time.value();
            let session = args.text(1, "session").unwrap_or_default();
            let zone = args.text(2, "timezone").unwrap_or_default();
            if !session.is_empty() && !in_session(t, &session, &zone) {
                return Ok(Value::Na);
            }
            let close = if name == "time_close" {
                period_seconds(&run.period)
            } else {
                0
            };
            Ok(Value::Num(((t + close) * 1000) as f64))
        }
        // `hour(time, zone)` and the like, read in that zone.
        "year" | "month" | "dayofmonth" | "dayofweek" | "weekofyear" | "hour" | "minute"
        | "second" => {
            let ms = args.num(0, "time");
            if ms.is_nan() {
                return Ok(Value::Na);
            }
            let zone = args.text(1, "timezone").unwrap_or_default();
            let local = (ms / 1000.0).floor() as i64 + zone_offset(&zone);
            if name == "weekofyear" {
                return Ok(Value::Num(iso_week(local.div_euclid(86_400)) as f64));
            }
            if name == "dayofweek" {
                let day = (local.div_euclid(86_400) + 4).rem_euclid(7) + 1;
                return Ok(Value::Num(day as f64));
            }
            let Some(at) = UtcSeconds::new(local) else {
                return Ok(Value::Na);
            };
            let civil = CivilTime::from_utc(at);
            Ok(Value::Num(match name {
                "year" => civil.year,
                "month" => civil.month,
                "dayofmonth" => civil.day,
                "hour" => civil.hour,
                "minute" => civil.minute,
                _ => civil.second,
            } as f64))
        }
        _ => Ok(Value::Na),
    }
}

/// The shortest timeframe text for a number of seconds: 60 → "1", 3600 → "60", 86400 → "1D".
fn from_seconds(seconds: f64) -> String {
    let s = seconds.max(1.0).round() as i64;
    const WEEK: i64 = 604_800;
    const DAY: i64 = 86_400;
    if s % (WEEK * 4) == 0 && s >= 2_592_000 {
        return format!("{}M", s / (WEEK * 4));
    }
    if s % WEEK == 0 {
        format!("{}W", s / WEEK)
    } else if s % DAY == 0 {
        format!("{}D", s / DAY)
    } else if s % 60 == 0 {
        (s / 60).to_string()
    } else {
        format!("{s}S")
    }
}

/// `ticker.*` builds a symbol text; only this chart's plain bars are here, so a
/// Heikin Ashi or Renko ticker reads the same bars as the chart.
fn ticker(name: &str, args: &Args) -> Value {
    let symbol = args.text(0, "symbol").unwrap_or_default();
    match name {
        "new" => {
            let prefix = args.text(0, "prefix").unwrap_or_default();
            let ticker = args.text(1, "ticker").unwrap_or_default();
            if prefix.is_empty() {
                text(&ticker)
            } else {
                text(&format!("{prefix}:{ticker}"))
            }
        }
        _ => text(&symbol),
    }
}

/// Data the chart's own bars do not carry (financials, earnings, other symbols) reads
/// as na, so a script runs without it instead of failing.
fn request(run: &mut Run, name: &str, args: &Args) -> Value {
    match name {
        "currency_rate" => {
            let from = args
                .text(0, "from")
                .unwrap_or_default()
                .to_ascii_uppercase();
            let to = args.text(1, "to").unwrap_or_default().to_ascii_uppercase();
            run.currency_rate(&from, &to)
        }
        _ => {
            run.warn(format!(
                "request.{name} has no data here: it returns na (no value)"
            ));
            Value::Na
        }
    }
}

/// The symbol without its source: "binance-futures:XAUUSDT" → "XAUUSDT".
fn short(symbol: &str) -> &str {
    symbol.rsplit(':').next().unwrap_or(symbol)
}

/// The quote and base currencies read from a pair such as EURUSD or BTCUSDT.
fn currencies(symbol: &str) -> (String, String) {
    let name = short(symbol).to_ascii_uppercase();
    let name = name.trim_end_matches(".M").trim_end_matches('M');
    for quote in [
        "USDT", "USDC", "USD", "EUR", "JPY", "GBP", "AUD", "CAD", "CHF", "NZD", "VND",
    ] {
        if let Some(base) = name.strip_suffix(quote) {
            if !base.is_empty() {
                let quote = if quote.starts_with("USD") {
                    "USD"
                } else {
                    quote
                };
                return (quote.to_string(), base.to_string());
            }
        }
    }
    ("USD".into(), name.to_string())
}

/// The kind of market a symbol trades on, as `syminfo.type` names it.
fn market_kind(symbol: &str) -> &'static str {
    let lower = symbol.to_ascii_lowercase();
    let name = short(&lower);
    if lower.starts_with("binance") || name.ends_with("usdt") {
        "crypto"
    } else if lower.starts_with("vn-") {
        "stock"
    } else if name.starts_with("xau") || name.starts_with("xag") || name.starts_with("xpt") {
        "commodity"
    } else if [
        "us30", "us100", "us500", "ustec", "nas", "ger", "uk100", "jp225", "spx",
    ]
    .iter()
    .any(|one| name.starts_with(one))
    {
        "index"
    } else {
        "forex"
    }
}

/// `syminfo.*`, read from the symbol's name since the chart carries no contract sheet.
fn symbol_fact(run: &Run, name: &str) -> Option<Value> {
    let (quote, base) = currencies(&run.symbol);
    Some(match name {
        "ticker" | "description" => text(short(&run.symbol)),
        "tickerid" => text(&run.symbol),
        "prefix" => text(run.symbol.split_once(':').map_or("", |(prefix, _)| prefix)),
        "root" => text(short(&run.symbol).trim_end_matches(|c: char| c.is_ascii_digit())),
        "mintick" => Value::Num(run.tick),
        "timezone" => text("Etc/UTC"),
        "currency" => text(&quote),
        "basecurrency" => text(&base),
        "type" => text(market_kind(&run.symbol)),
        "session" => text("regular"),
        "volumetype" => text("base"),
        "pointvalue" => Value::Num(1.0),
        "mincontract" => Value::Num(0.01),
        "country" | "sector" | "industry" | "isin" | "cusip" => text(""),
        _ => return None,
    })
}

fn all_of(kind: &'static str, live: impl Iterator<Item = bool>) -> Value {
    let handles = live
        .enumerate()
        .filter(|(_, on)| *on)
        .map(|(at, _)| Value::Handle(kind, at))
        .collect();
    Value::List(std::rc::Rc::new(std::cell::RefCell::new(handles)))
}

/// The ISO week number of a day counted from 1970-01-01.
fn iso_week(days: i64) -> i64 {
    // Monday is 0; the Thursday of this week decides its year.
    let weekday = (days + 3).rem_euclid(7);
    let thursday = days - weekday + 3;
    let Some(at) = UtcSeconds::new(thursday * 86_400) else {
        return 1;
    };
    let civil = CivilTime::from_utc(at);
    let leap = (civil.year % 4 == 0 && civil.year % 100 != 0) || civil.year % 400 == 0;
    let before = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let mut day_of_year = before[(civil.month as usize).clamp(1, 12) - 1] + civil.day;
    if leap && civil.month > 2 {
        day_of_year += 1;
    }
    (day_of_year - 1) / 7 + 1
}
