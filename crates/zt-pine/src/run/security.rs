//! `request.security` and `request.security_lower_tf`: the script's expression on the bars of
//! another interval or symbol, lined up with this chart's bars without looking ahead.
//!
//! Candles of other symbols and intervals come from the app as feeds. A script asks for one
//! it does not have by running: the call is noted in [`Output::wants`](crate::Output) and gives
//! `na` (or, for this chart's own symbol, the chart's bars grouped into the interval) until the
//! app hands the candles over and the script runs again.
use super::eval::{Done, Run, Value};
use crate::{library::time::period_seconds, source::parser::Expr};
use std::cell::RefCell;
use std::rc::Rc;
use zt_core::market::{Candle, UtcSeconds};

/// Candles of one symbol at one interval, read by `request.security`.
#[derive(Clone, Debug, PartialEq)]
pub struct Feed {
    /// The symbol as the script names it, in capitals; empty for the chart's own symbol.
    pub ticker: String,
    /// The seconds of one of its candles.
    pub seconds: i64,
    /// Candles of that symbol and interval, oldest first.
    pub candles: Rc<[Candle]>,
}

/// How a `request.*` call lines the other bars up with the chart's.
#[derive(Clone, Copy)]
struct Merge {
    /// `barmerge.lookahead_on`: the value of the bar that contains the chart's bar.
    lookahead: bool,
    /// `barmerge.gaps_on`: `na` on chart bars where no new bar of the other interval is seen.
    gaps: bool,
}

/// The ticker the script asks for, as a feed is keyed: empty for the chart's own symbol.
pub fn ticker_key(wanted: &str, own: &str) -> String {
    let short = |s: &str| {
        s.rsplit(':')
            .next()
            .unwrap_or(s)
            .trim()
            .to_ascii_uppercase()
    };
    let wanted = wanted.trim();
    if wanted.is_empty() || short(wanted) == short(own) {
        String::new()
    } else {
        wanted.to_ascii_uppercase()
    }
}

/// An argument by its name, else the `at`-th of those given without a name.
fn argument<'a>(args: &'a [(Option<String>, Expr)], at: usize, name: &str) -> Option<&'a Expr> {
    let named = args.iter().find(|(key, _)| key.as_deref() == Some(name));
    let plain = || args.iter().filter(|(key, _)| key.is_none()).nth(at);
    named.or_else(plain).map(|(_, expr)| expr)
}

impl Run {
    /// The numbered period of `tf` that second `t` falls in, for `timeframe.change`. Up to a
    /// day the edges follow the chart symbol's own feed of that interval when it has come
    /// (a broker's 4h or daily bars do not open at midnight UTC), so the change lands where
    /// `request.security` sees a new bar; else, and for weeks and months, the calendar's.
    pub(super) fn period_number(&mut self, t: i64, tf: &str) -> i64 {
        let seconds = period_seconds(tf).max(1);
        let own = period_seconds(&self.period).max(1);
        if seconds <= own || seconds > 86_400 {
            return crate::library::time::period_of(t, tf);
        }
        let Some(feed) = self.feed("", seconds) else {
            return crate::library::time::period_of(t, tf);
        };
        let first = feed[0].time.value();
        let last = feed[feed.len() - 1].time.value();
        if t < first {
            // Before the feed: numbered apart from the feed's bars, which count from 0.
            return i64::MIN / 2 + crate::library::time::period_of(t, tf);
        }
        if t >= last + seconds {
            // Past the feed's newest bar, before the feed is read again.
            return feed.len() as i64 + (t - last) / seconds;
        }
        feed.partition_point(|c| c.time.value() <= t) as i64 - 1
    }

    fn wanted_ticker(&mut self, args: &[(Option<String>, Expr)]) -> Done<String> {
        let wanted = match argument(args, 0, "symbol") {
            Some(expr) => self.expr(expr)?.text(),
            None => String::new(),
        };
        Ok(ticker_key(&wanted, &self.symbol))
    }

    fn wanted_seconds(&mut self, args: &[(Option<String>, Expr)]) -> Done<i64> {
        let text = match argument(args, 1, "timeframe") {
            Some(expr) => self.expr(expr)?.text(),
            None => String::new(),
        };
        let own = period_seconds(&self.period).max(1);
        Ok(match text.trim() {
            "" => own,
            text => period_seconds(text).max(1),
        })
    }

    fn merge(&mut self, args: &[(Option<String>, Expr)]) -> Done<Merge> {
        let mut on = |at: usize, name: &str| -> Done<bool> {
            Ok(match argument(args, at, name) {
                Some(expr) => match self.expr(expr)? {
                    Value::Bool(yes) => yes,
                    Value::Text(text) => text.ends_with("_on"),
                    _ => false,
                },
                None => false,
            })
        };
        Ok(Merge {
            gaps: on(3, "gaps")?,
            lookahead: on(4, "lookahead")?,
        })
    }

    /// The feed of this ticker and interval, if it came; either way the script is noted to
    /// read it, so the app keeps it coming.
    fn feed(&mut self, ticker: &str, seconds: i64) -> Option<Rc<[Candle]>> {
        let want = (ticker.to_string(), seconds);
        if !self.out.wants.contains(&want) {
            self.out.wants.push(want);
        }
        let found = self
            .feeds
            .iter()
            .find(|one| one.ticker == ticker && one.seconds == seconds);
        found
            .map(|one| one.candles.clone())
            .filter(|candles| !candles.is_empty())
    }

    pub(super) fn eval_security(
        &mut self,
        args: &[(Option<String>, Expr)],
        key: u64,
    ) -> Done<Value> {
        let ticker = self.wanted_ticker(args)?;
        let seconds = self.wanted_seconds(args)?;
        let merge = self.merge(args)?;
        let Some(expr) = argument(args, 2, "expression") else {
            return Ok(Value::Na);
        };
        let own = period_seconds(&self.period).max(1);
        let cache_key = (key, seconds);
        if let Some(series) = self.security_cache.get(&cache_key) {
            return Ok(series.get(self.bar).cloned().unwrap_or_default());
        }
        let feed = match ticker.is_empty() && seconds == own {
            // The chart's own bars: nothing to line up.
            true => return self.expr(expr),
            false => self.feed(&ticker, seconds),
        };
        let (other, seconds) = match feed {
            Some(candles) => (candles, seconds),
            // Until its candles come, the chart's own symbol is grouped from the chart's bars;
            // a lower interval reads the chart's bar itself.
            None if ticker.is_empty() && seconds > own => (self.grouped(seconds), seconds),
            None if ticker.is_empty() => return self.expr(expr),
            None => return Ok(Value::Na),
        };
        let mapped = self.lined_up(&other, seconds, expr, merge);
        let out = mapped.get(self.bar).cloned().unwrap_or_default();
        self.security_cache.insert(cache_key, mapped);
        Ok(out)
    }

    /// `request.security_lower_tf`: for each chart bar, the expression on every bar of the
    /// lower interval inside it, oldest first.
    pub(super) fn eval_lower_tf(
        &mut self,
        args: &[(Option<String>, Expr)],
        key: u64,
    ) -> Done<Value> {
        let ticker = self.wanted_ticker(args)?;
        let seconds = self.wanted_seconds(args)?;
        let Some(expr) = argument(args, 2, "expression") else {
            return Ok(Value::Na);
        };
        let one = |value: Value| Value::List(Rc::new(RefCell::new(vec![value])));
        let list = |values: Vec<Value>| Value::List(Rc::new(RefCell::new(values)));
        // `[open, close]` asks for a tuple of arrays, even on a bar with no finer bars.
        let width = match expr {
            Expr::List(items) => items.len(),
            _ => 0,
        };
        let empty = || match width {
            0 => list(Vec::new()),
            width => Value::Tuple(Rc::new((0..width).map(|_| list(Vec::new())).collect())),
        };
        let own = period_seconds(&self.period).max(1);
        let feed = match seconds < own {
            true => self.feed(&ticker, seconds),
            false => None,
        };
        let Some(other) = feed else {
            // No finer candles: the chart's own bar stands for them.
            if !ticker.is_empty() {
                return Ok(empty());
            }
            return Ok(match self.expr(expr)? {
                Value::Tuple(all) => Value::Tuple(Rc::new(all.iter().cloned().map(one).collect())),
                value => one(value),
            });
        };
        let cache_key = (key, -seconds);
        if !self.security_cache.contains_key(&cache_key) {
            let values = self.evaluate_on(&other, &self.period_of(seconds), expr, other.len());
            let mut grouped = Vec::with_capacity(self.candles.len());
            let mut next = 0;
            for (at, bar) in self.candles.iter().enumerate() {
                let start = bar.time.value();
                let end = self
                    .candles
                    .get(at + 1)
                    .map_or(start + own, |one| one.time.value());
                while next < other.len() && other[next].time.value() < start {
                    next += 1;
                }
                let mut inside = Vec::new();
                while next < other.len() && other[next].time.value() < end {
                    inside.push(values[next].clone());
                    next += 1;
                }
                grouped.push(Value::List(Rc::new(RefCell::new(inside))));
            }
            self.security_cache.insert(cache_key, grouped);
        }
        let found = self.security_cache[&cache_key].get(self.bar).cloned();
        let found = found.unwrap_or_else(empty);
        // A tuple expression gives a tuple of arrays.
        let Value::List(items) = &found else {
            return Ok(found);
        };
        let items = items.borrow();
        let width = match items.first() {
            Some(Value::Tuple(first)) => first.len(),
            None if width > 0 => return Ok(empty()),
            _ => return Ok(found.clone()),
        };
        let columns = (0..width)
            .map(|column| {
                let values = items.iter().map(|item| match item {
                    Value::Tuple(all) => all.get(column).cloned().unwrap_or_default(),
                    _ => Value::Na,
                });
                list(values.collect())
            })
            .collect();
        Ok(Value::Tuple(Rc::new(columns)))
    }

    /// `request.currency_rate`: what one unit of `from` is worth in `to` at this bar, read
    /// from the pair's closes (or its inverse's) at the chart's interval.
    pub(super) fn currency_rate(&mut self, from: &str, to: &str) -> Value {
        if from.is_empty() || to.is_empty() || from == to {
            return Value::Num(1.0);
        }
        let Some(at) = self.candles.get(self.bar).map(|one| one.time.value()) else {
            return Value::Na;
        };
        let seconds = period_seconds(&self.period).max(1);
        let close_at = |candles: &[Candle]| {
            let found = candles.partition_point(|one| one.time.value() <= at);
            found.checked_sub(1).map(|one| candles[one].close)
        };
        for (pair, inverse) in [
            (format!("{from}{to}"), false),
            (format!("{to}{from}"), true),
        ] {
            let ticker = ticker_key(&pair, &self.symbol);
            let close = match ticker.is_empty() {
                true => close_at(&self.candles),
                false => self.feed(&ticker, seconds).and_then(|one| close_at(&one)),
            };
            if let Some(close) = close.filter(|one| *one > 0.0) {
                return Value::Num(if inverse { 1.0 / close } else { close });
            }
        }
        Value::Na
    }

    /// The chart's bars grouped into buckets of `seconds`.
    fn grouped(&self, seconds: i64) -> Rc<[Candle]> {
        let mut out: Vec<Candle> = Vec::new();
        for c in self.candles.iter() {
            let bucket = c.time.value().div_euclid(seconds) * seconds;
            match out.last_mut().filter(|one| one.time.value() == bucket) {
                Some(last) => {
                    last.high = last.high.max(c.high);
                    last.low = last.low.min(c.low);
                    last.close = c.close;
                    last.volume += c.volume;
                }
                None => out.push(Candle {
                    time: UtcSeconds::new(bucket).unwrap_or(c.time),
                    ..*c
                }),
            }
        }
        Rc::from(out)
    }

    fn period_of(&self, seconds: i64) -> String {
        crate::period_of_seconds(seconds)
    }

    /// The expression on the first `count` bars of `other`, as a script of its own.
    fn evaluate_on(
        &self,
        other: &Rc<[Candle]>,
        period: &str,
        expr: &Expr,
        count: usize,
    ) -> Vec<Value> {
        let mut sub = Run::new(
            other.clone(),
            self.saved.clone(),
            self.symbol.clone(),
            Rc::from(period),
            self.tick,
        );
        sub.functions = self.functions.clone();
        sub.types = self.types.clone();
        sub.enums = self.enums.clone();
        sub.enum_titles = self.enum_titles.clone();
        sub.feeds = self.feeds.clone();
        self.share_names(&mut sub);
        (0..count.min(other.len()))
            .map(|bar| {
                sub.bar = bar;
                sub.ctx = 0;
                sub.expr(expr).unwrap_or(Value::Na)
            })
            .collect()
    }

    /// For every chart bar, the expression's value on the bar of `other` it sees.
    fn lined_up(
        &self,
        other: &Rc<[Candle]>,
        seconds: i64,
        expr: &Expr,
        merge: Merge,
    ) -> Vec<Value> {
        let own = period_seconds(&self.period).max(1);
        let picks = pick_bars(&self.candles, own, other, seconds, merge.lookahead);
        let reach = picks.iter().flatten().max().map_or(0, |last| last + 1);
        let values = self.evaluate_on(other, &self.period_of(seconds), expr, reach);
        let mut seen = None;
        picks
            .into_iter()
            .map(|pick| {
                let fresh = pick != seen;
                seen = pick;
                match pick {
                    Some(at) if fresh || !merge.gaps => values.get(at).cloned().unwrap_or_default(),
                    _ => Value::Na,
                }
            })
            .collect()
    }
}

/// Which bar of `other` each chart bar sees. Without lookahead it is the last one closed by
/// the time the chart's bar closes, except on the newest chart bar, which sees the one still
/// forming as TradingView does in real time. With lookahead it is the one that contains it.
fn pick_bars(
    chart: &[Candle],
    own: i64,
    other: &[Candle],
    seconds: i64,
    lookahead: bool,
) -> Vec<Option<usize>> {
    let end_of = |at: usize| {
        let start = other[at].time.value();
        let next = other.get(at + 1).map_or(i64::MAX, |one| one.time.value());
        (start + seconds).min(next)
    };
    let (mut started, mut closed) = (0usize, 0usize);
    let last = chart.len().saturating_sub(1);
    chart
        .iter()
        .enumerate()
        .map(|(at, bar)| {
            let opens = bar.time.value();
            let closes = opens + own;
            while started < other.len() && other[started].time.value() <= opens {
                started += 1;
            }
            while closed < other.len() && end_of(closed) <= closes {
                closed += 1;
            }
            let containing = started.checked_sub(1);
            let done = closed.checked_sub(1);
            match lookahead || (at == last && seconds >= own) {
                true => containing.or(done),
                false => done,
            }
        })
        .collect()
}
