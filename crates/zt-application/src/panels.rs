//! What the trading panels show beside the order ticket: the order book, the news calendar, the
//! last prices of watched symbols, the trade journal, statistics of closed trades and the
//! technical summary of the old Analysis tab. Pure: callers fetch, these read and compute.
use serde_json::{json, Value};
use zt_core::market::Candle;
use zt_core::trading::Deal;

fn number(value: &Value, key: &str) -> f64 {
    match value.get(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(text)) => text.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn text(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// One price level of the order book.
#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    /// Price of the level.
    pub price: f64,
    /// Volume waiting at it.
    pub volume: f64,
    /// An ask (sell) level; otherwise a bid.
    pub ask: bool,
}

/// Levels from the highest price down. Empty when the broker gives no depth.
pub fn read_depth(body: &[u8]) -> Vec<Level> {
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    let list = value
        .get("levels")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut levels: Vec<Level> = list
        .iter()
        .map(|one| Level {
            price: number(one, "price"),
            volume: number(one, "volume"),
            ask: matches!(text(one, "side").as_str(), "ask" | "sell" | "1"),
        })
        .filter(|one| one.price > 0.0 && one.volume > 0.0)
        .collect();
    levels.sort_by(|a, b| b.price.total_cmp(&a.price));
    levels
}

/// One item of the economic news calendar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    /// What is announced.
    pub title: String,
    /// Country code, such as `US`.
    pub country: String,
    /// As the calendar gives it, with its offset.
    pub date: String,
    /// `High`, `Medium` or `Low`, as the calendar gives it.
    pub impact: String,
    /// Forecast value, as text; empty when none.
    pub forecast: String,
    /// Previous value, as text; empty when none.
    pub previous: String,
    /// Actual value, as text; empty until it is out.
    pub actual: String,
}

impl News {
    /// Parses ISO-8601 `YYYY-MM-DDTHH:MM:SS[Z|+HH:MM|-HH:MM]` into UTC unix seconds.
    pub fn utc_seconds(&self) -> Option<i64> {
        let s = self.date.trim();
        if s.len() < 19 {
            return None;
        }
        let year: i64 = s.get(0..4)?.parse().ok()?;
        let month: i64 = s.get(5..7)?.parse().ok()?;
        let day: i64 = s.get(8..10)?.parse().ok()?;
        let hour: i64 = s.get(11..13)?.parse().ok()?;
        let min: i64 = s.get(14..16)?.parse().ok()?;
        let sec: i64 = s.get(17..19)?.parse().ok()?;
        let days = days_from_civil(year, month, day);
        let mut ts = days * 86_400 + hour * 3_600 + min * 60 + sec;
        let tail = s.get(19..)?.trim();
        if let Some(rest) = tail.strip_prefix('+').or_else(|| tail.strip_prefix('-')) {
            let sign = if tail.starts_with('+') { 1 } else { -1 };
            let oh: i64 = rest.get(0..2)?.parse().ok()?;
            let om: i64 = rest.get(3..5).and_then(|v| v.parse().ok()).unwrap_or(0);
            ts -= sign * (oh * 3_600 + om * 60);
        }
        Some(ts)
    }
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// News items from Core's calendar answer; empty when it cannot be read.
pub fn read_news(body: &[u8]) -> Vec<News> {
    let Ok(Value::Array(list)) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    list.iter()
        .map(|one| News {
            title: text(one, "title"),
            country: text(one, "country"),
            date: text(one, "date"),
            impact: text(one, "impact"),
            forecast: text(one, "forecast"),
            previous: text(one, "previous"),
            actual: text(one, "actual"),
        })
        .collect()
}

/// The currencies a symbol depends on: its first and last three letters, and USD for metals,
/// indices and crypto quoted in USDT.
pub fn currencies_of(symbol: &str) -> Vec<String> {
    let code = symbol.rsplit(':').next().unwrap_or(symbol).to_uppercase();
    let letters: String = code.chars().filter(char::is_ascii_alphabetic).collect();
    let mut found = Vec::new();
    if letters.len() >= 6 {
        found.push(letters[..3].to_string());
        found.push(letters[3..6].to_string());
    }
    if letters.contains("USD") || found.is_empty() {
        found.push("USD".into());
    }
    found.dedup();
    found
}

/// The last bid and ask of a symbol.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tick {
    /// Bid price.
    pub bid: f64,
    /// Ask price.
    pub ask: f64,
}

/// The tick in Core's answer; `None` when it has no price.
pub fn read_tick(body: &[u8]) -> Option<Tick> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let tick = Tick {
        bid: number(&value, "bid"),
        ask: number(&value, "ask"),
    };
    (tick.bid > 0.0 || tick.ask > 0.0).then_some(tick)
}

/// One journal entry of a closed trade.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// Core's id of the entry.
    pub id: String,
    /// Ticket of the position it is about.
    pub position_id: String,
    /// Symbol traded.
    pub symbol: String,
    /// `BUY` or `SELL`.
    pub side: String,
    /// Entry price.
    pub entry: f64,
    /// Exit price.
    pub exit: f64,
    /// Profit or loss, in the account's currency.
    pub profit: f64,
    /// How the trader felt; empty when not said.
    pub emotion: String,
    /// Rating from 1 to 5; 0 when not rated.
    pub rating: i64,
    /// Tags.
    pub tags: Vec<String>,
    /// Notes.
    pub notes: String,
    /// When the position opened, as Core wrote it.
    pub opened: String,
    /// When it closed, as Core wrote it.
    pub closed: String,
    /// When the entry was written, as Core wrote it.
    pub created: String,
}

/// Journal entries from Core's answer; empty when it cannot be read.
pub fn read_journal(body: &[u8]) -> Vec<Note> {
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    let list = match &value {
        Value::Array(list) => list.clone(),
        other => other
            .get("entries")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
    };
    list.iter()
        .map(|one| Note {
            id: text(one, "id"),
            position_id: text(one, "positionId"),
            symbol: text(one, "symbolName"),
            side: text(one, "side"),
            entry: number(one, "entryPrice"),
            exit: number(one, "exitPrice"),
            profit: number(one, "pnl"),
            emotion: text(one, "emotion"),
            rating: one.get("rating").and_then(Value::as_i64).unwrap_or(0),
            tags: one
                .get("tags")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
            notes: text(one, "notes"),
            opened: text(one, "openedAt"),
            closed: text(one, "closedAt"),
            created: text(one, "createdAt"),
        })
        .collect()
}

/// A journal entry for a closed trade of `account` (its login), in Core's journal form.
pub fn journal_of(account: &str, deal: &Deal) -> Value {
    json!({
        "accountId": account,
        "positionId": deal.ticket.to_string(),
        "symbolName": deal.symbol,
        "side": if deal.long { "BUY" } else { "SELL" },
        "entryPrice": deal.entry,
        "exitPrice": deal.exit,
        "pnl": deal.profit,
        "openedAt": if deal.opened.is_empty() { Value::Null } else { json!(deal.opened) },
        "closedAt": if deal.closed.is_empty() { Value::Null } else { json!(deal.closed) },
        "notes": "",
        "tags": [],
        "actor_type": "human",
    })
}

/// Payload for `PATCH /api/trading/journal/{id}`.
pub fn journal_update(notes: &str, emotion: &str, rating: Option<i64>, tags: &[String]) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("notes".into(), json!(notes));
    if !emotion.trim().is_empty() {
        map.insert("emotion".into(), json!(emotion.trim()));
    } else {
        map.insert("emotion".into(), Value::Null);
    }
    if let Some(r) = rating.filter(|&r| (1..=5).contains(&r)) {
        map.insert("rating".into(), json!(r));
    }
    map.insert("tags".into(), json!(tags));
    Value::Object(map)
}

/// Statistics of closed trades.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// Closed trades.
    pub trades: usize,
    /// Trades that made money.
    pub wins: usize,
    /// Trades that lost money.
    pub losses: usize,
    /// Net result, in the account's currency.
    pub net: f64,
    /// Sum of the winning trades.
    pub gross_profit: f64,
    /// Sum of the losing trades, a negative number.
    pub gross_loss: f64,
    /// Best trade.
    pub largest_win: f64,
    /// Worst trade, a negative number.
    pub largest_loss: f64,
    /// Deepest fall of the running result from its high, closed trades in order.
    pub drawdown: f64,
}

impl Stats {
    /// Share of winning trades, in percent.
    pub fn win_rate(&self) -> f64 {
        match self.trades {
            0 => 0.0,
            trades => self.wins as f64 * 100.0 / trades as f64,
        }
    }

    /// Gross profit over gross loss; `None` without a losing trade.
    pub fn profit_factor(&self) -> Option<f64> {
        (self.gross_loss < 0.0).then_some(self.gross_profit / -self.gross_loss)
    }

    /// Average winning trade.
    pub fn average_win(&self) -> f64 {
        match self.wins {
            0 => 0.0,
            wins => self.gross_profit / wins as f64,
        }
    }

    /// Average losing trade, a negative number.
    pub fn average_loss(&self) -> f64 {
        match self.losses {
            0 => 0.0,
            losses => self.gross_loss / losses as f64,
        }
    }
}

/// Statistics of these closed trades.
pub fn stats(deals: &[Deal]) -> Stats {
    let mut ordered: Vec<&Deal> = deals.iter().collect();
    ordered.sort_by(|a, b| a.closed.cmp(&b.closed));
    let mut found = Stats::default();
    let (mut running, mut high) = (0.0_f64, 0.0_f64);
    for deal in ordered {
        found.trades += 1;
        found.net += deal.profit;
        if deal.profit > 0.0 {
            found.wins += 1;
            found.gross_profit += deal.profit;
            found.largest_win = found.largest_win.max(deal.profit);
        } else if deal.profit < 0.0 {
            found.losses += 1;
            found.gross_loss += deal.profit;
            found.largest_loss = found.largest_loss.min(deal.profit);
        }
        running += deal.profit;
        high = high.max(running);
        found.drawdown = found.drawdown.max(high - running);
    }
    found
}

/// What one reading of the technical summary suggests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// Buy.
    Buy,
    /// Sell.
    Sell,
    /// Neither.
    Neutral,
}

/// One oscillator or moving average of the technical summary.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// Its name, such as `RSI (14)`.
    pub name: String,
    /// Its value; `None` without enough candles.
    pub value: Option<f64>,
    /// What it suggests; `None` without enough candles.
    pub signal: Option<Signal>,
}

/// The overall verdict of the technical summary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Not enough candles.
    NoData,
    /// Strong sell.
    StrongSell,
    /// Sell.
    Sell,
    /// Neutral.
    Neutral,
    /// Buy.
    Buy,
    /// Strong buy.
    StrongBuy,
}

/// The technical summary of the old Analysis tab.
#[derive(Clone, Debug, PartialEq)]
pub struct Analysis {
    /// Oscillator readings.
    pub oscillators: Vec<Reading>,
    /// Moving average readings.
    pub averages: Vec<Reading>,
    /// Readings that suggest buying.
    pub buy: usize,
    /// Readings that suggest selling.
    pub sell: usize,
    /// Readings that suggest neither.
    pub neutral: usize,
    /// Overall verdict.
    pub verdict: Verdict,
}

fn compare(a: f64, b: f64) -> Signal {
    if a > b {
        Signal::Buy
    } else if a < b {
        Signal::Sell
    } else {
        Signal::Neutral
    }
}

fn average(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn ema(values: &[f64], period: usize) -> Vec<f64> {
    if values.len() < period {
        return Vec::new();
    }
    let mut found = vec![average(&values[..period])];
    let alpha = 2.0 / (period as f64 + 1.0);
    for value in &values[period..] {
        let last = found[found.len() - 1];
        found.push(last + alpha * (value - last));
    }
    found
}

fn rsi(values: &[f64], period: usize) -> Option<f64> {
    if values.len() <= period {
        return None;
    }
    let (mut gain, mut loss) = (0.0, 0.0);
    for i in 1..=period {
        let change = values[i] - values[i - 1];
        gain += change.max(0.0);
        loss += (-change).max(0.0);
    }
    gain /= period as f64;
    loss /= period as f64;
    for i in period + 1..values.len() {
        let change = values[i] - values[i - 1];
        gain = (gain * (period as f64 - 1.0) + change.max(0.0)) / period as f64;
        loss = (loss * (period as f64 - 1.0) + (-change).max(0.0)) / period as f64;
    }
    Some(if loss == 0.0 {
        if gain == 0.0 {
            50.0
        } else {
            100.0
        }
    } else {
        100.0 - 100.0 / (1.0 + gain / loss)
    })
}

fn reading(name: &str, value: Option<f64>, signal: Option<Signal>) -> Reading {
    match value.filter(|one| one.is_finite()) {
        Some(value) => Reading {
            name: name.into(),
            value: Some(value),
            signal,
        },
        None => Reading {
            name: name.into(),
            value: None,
            signal: None,
        },
    }
}

/// The old Analysis tab: five oscillators and ten averages over the last 500 closed or open
/// candles, counted into one verdict.
pub fn analyse(candles: &[Candle]) -> Analysis {
    let bars = &candles[candles.len().saturating_sub(500)..];
    let closes: Vec<f64> = bars.iter().map(|one| one.close).collect();
    let last = closes.last().copied();
    let mut oscillators = Vec::new();
    let r = rsi(&closes, 14);
    let signal = r.map(|r| match r {
        r if r < 30.0 => Signal::Buy,
        r if r > 70.0 => Signal::Sell,
        _ => Signal::Neutral,
    });
    oscillators.push(reading("RSI (14)", r, signal));
    let (fast, slow) = (ema(&closes, 12), ema(&closes, 26));
    let macd: Vec<f64> = slow
        .iter()
        .enumerate()
        .map(|(i, v)| fast[i + 14] - v)
        .collect();
    let line = ema(&macd, 9);
    let (m, s) = (macd.last().copied(), line.last().copied());
    let signal = m.zip(s).map(|(m, s)| compare(m, s));
    oscillators.push(reading("MACD (12, 26, 9)", m, signal));
    let mut k = Vec::new();
    for i in 13..bars.len() {
        let window = &bars[i - 13..=i];
        let low = window
            .iter()
            .map(|one| one.low)
            .fold(f64::INFINITY, f64::min);
        let high = window
            .iter()
            .map(|one| one.high)
            .fold(f64::NEG_INFINITY, f64::max);
        k.push(match high == low {
            true => 50.0,
            false => 100.0 * (bars[i].close - low) / (high - low),
        });
    }
    let kv = k.last().copied();
    let signal = kv
        .filter(|_| k.len() >= 3)
        .map(|kv| compare(kv, average(&k[k.len() - 3..])));
    oscillators.push(reading("Stochastic (14, 3)", kv, signal));
    let typical: Vec<f64> = bars[bars.len().saturating_sub(20)..]
        .iter()
        .map(|one| (one.high + one.low + one.close) / 3.0)
        .collect();
    let cci = (typical.len() == 20).then(|| {
        let mean = average(&typical);
        let dev = average(&typical.iter().map(|v| (v - mean).abs()).collect::<Vec<_>>());
        match dev {
            0.0 => 0.0,
            dev => (typical[19] - mean) / (0.015 * dev),
        }
    });
    let signal = cci.map(|cci| match cci {
        cci if cci < -100.0 => Signal::Buy,
        cci if cci > 100.0 => Signal::Sell,
        _ => Signal::Neutral,
    });
    oscillators.push(reading("CCI (20)", cci, signal));
    let momentum =
        (closes.len() > 10).then(|| closes[closes.len() - 1] - closes[closes.len() - 11]);
    let signal = momentum.map(|one| compare(one, 0.0));
    oscillators.push(reading("Momentum (10)", momentum, signal));
    let mut averages = Vec::new();
    for period in [10, 20, 50, 100, 200] {
        let sma = (closes.len() >= period).then(|| average(&closes[closes.len() - period..]));
        let exp = ema(&closes, period).last().copied();
        let signal = sma.zip(last).map(|(sma, last)| compare(last, sma));
        averages.push(reading(&format!("SMA ({period})"), sma, signal));
        let signal = exp.zip(last).map(|(exp, last)| compare(last, exp));
        averages.push(reading(&format!("EMA ({period})"), exp, signal));
    }
    let all = oscillators.iter().chain(&averages);
    let count = |wanted| all.clone().filter(|one| one.signal == Some(wanted)).count();
    let (buy, sell, neutral) = (
        count(Signal::Buy),
        count(Signal::Sell),
        count(Signal::Neutral),
    );
    let total = buy + sell + neutral;
    let score = match total {
        0 => 0.0,
        total => (buy as f64 - sell as f64) / total as f64,
    };
    let verdict = match score {
        _ if total == 0 => Verdict::NoData,
        score if score >= 0.6 => Verdict::StrongBuy,
        score if score > 0.1 => Verdict::Buy,
        score if score <= -0.6 => Verdict::StrongSell,
        score if score < -0.1 => Verdict::Sell,
        _ => Verdict::Neutral,
    };
    Analysis {
        oscillators,
        averages,
        buy,
        sell,
        neutral,
        verdict,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zt_core::market::UtcSeconds;

    fn deal(profit: f64, closed: &str) -> Deal {
        Deal {
            ticket: 1,
            symbol: "XAUUSD".into(),
            long: true,
            quantity: 0.1,
            entry: 1.0,
            exit: 1.0,
            profit,
            opened: closed.into(),
            closed: closed.into(),
        }
    }

    #[test]
    fn counts_closed_trades() {
        let found = stats(&[
            deal(10.0, "1"),
            deal(-4.0, "2"),
            deal(-6.0, "3"),
            deal(5.0, "4"),
        ]);
        assert_eq!((found.trades, found.wins, found.losses), (4, 2, 2));
        assert_eq!(found.net, 5.0);
        assert_eq!(found.drawdown, 10.0);
        assert_eq!(found.profit_factor(), Some(1.5));
        assert_eq!(found.win_rate(), 50.0);
    }

    #[test]
    fn reads_depth_news_and_currencies() {
        let depth = br#"{"levels":[{"price":1,"volume":2,"side":"bid"},{"price":3,"volume":1,"side":"ask"}]}"#;
        let levels = read_depth(depth);
        assert!(levels[0].ask && levels[0].price == 3.0);
        assert_eq!(currencies_of("mt5:XAUUSD"), vec!["XAU", "USD"]);
        assert_eq!(currencies_of("binance-futures:BTCUSDT"), vec!["BTC", "USD"]);
        let news = br#"[{"title":"CPI","country":"USD","date":"x","impact":"High"}]"#;
        assert_eq!(read_news(news)[0].impact, "High");
    }

    #[test]
    fn analyses_a_rising_market() {
        let candles: Vec<Candle> = (0..300)
            .map(|i| {
                let close = 100.0 + i as f64;
                Candle {
                    time: UtcSeconds::new(1_700_000_000 + i * 60).expect("time"),
                    open: close - 0.5,
                    high: close + 1.0,
                    low: close - 1.0,
                    close,
                    volume: 1.0,
                }
            })
            .collect();
        let found = analyse(&candles);
        assert_eq!(found.averages.len(), 10);
        assert!(found
            .averages
            .iter()
            .all(|one| one.signal == Some(Signal::Buy)));
        assert!(matches!(found.verdict, Verdict::Buy | Verdict::StrongBuy));
        assert_eq!(analyse(&[]).verdict, Verdict::NoData);
    }
}
