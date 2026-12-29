//! When markets trade: the time left until a candle closes, where a trading day begins and which
//! of the large sessions are open. Ported from candleCountdown.ts, sessionBreakSchedule.ts and
//! forex-sessions.ts.
use super::time_zone::offset;
use crate::market::Timeframe;

const DAY: i64 = 86_400;
const HOUR: i64 = 3_600;
const NEW_YORK: &str = "America/New_York";
/// What metals and currencies are traded in.
const CURRENCIES: [&str; 25] = [
    "USD", "EUR", "GBP", "JPY", "AUD", "NZD", "CAD", "CHF", "CNH", "CNY", "HKD", "SGD", "SEK",
    "NOK", "DKK", "ZAR", "MXN", "TRY", "PLN", "HUF", "CZK", "XAU", "XAG", "XPT", "XPD",
];

/// When a market trades, for day breaks and closed hours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Market {
    /// Crypto, and everything nothing is known about.
    #[default]
    Always,
    /// Currencies and metals: a day ends at 17:00 in New York, and weekends are closed.
    Forex,
    /// A day begins at 9:30 in New York.
    Stocks,
}

impl Market {
    /// The market of a symbol from its source, category and name.
    pub fn of(source: &str, category: &str, name: &str) -> Self {
        let category = category.to_lowercase();
        let holds = |words: &[&str]| words.iter().any(|word| category.contains(word));
        if source.starts_with("binance") || holds(&["crypto"]) {
            return Self::Always;
        }
        if holds(&["stock", "equit", "share", "etf", "index", "indices"]) {
            return Self::Stocks;
        }
        let name = name.to_uppercase();
        let known = |part: Option<&str>| part.is_some_and(|part| CURRENCIES.contains(&part));
        let pair = known(name.get(..3)) && known(name.get(3..6));
        if pair || holds(&["forex", "metal"]) {
            return Self::Forex;
        }
        Self::Always
    }

    /// The same number for every moment of one trading day.
    pub fn trading_day(self, time: i64) -> i64 {
        let here = |from: i64| (local(NEW_YORK, time) - from).div_euclid(DAY);
        match self {
            Self::Always => time.div_euclid(DAY),
            Self::Forex => here(17 * HOUR),
            Self::Stocks => here(9 * HOUR + HOUR / 2),
        }
    }

    /// The end of the trading week after `time`, and whether it is already over.
    fn week_end(self, time: i64) -> Option<(i64, bool)> {
        if self != Self::Forex {
            return None;
        }
        // 1970-01-01 was a Thursday, so 0 is the Friday whose trading ends the week.
        let here = local(NEW_YORK, time);
        let into = (here - DAY - 17 * HOUR).rem_euclid(7 * DAY);
        Some((time + 7 * DAY - into, into < 2 * DAY))
    }

    /// When this market is in its weekend closure, returns `(week_id, seconds_until_open)`.
    pub fn weekend_closed(self, now: i64) -> Option<(i64, i64)> {
        if self != Self::Forex {
            return None;
        }
        let here = local(NEW_YORK, now);
        let shifted = here - DAY - 17 * HOUR;
        let into = shifted.rem_euclid(7 * DAY);
        if into < 2 * DAY {
            let week_id = shifted.div_euclid(7 * DAY);
            Some((week_id, 2 * DAY - into))
        } else {
            None
        }
    }
}

fn local(zone: &str, time: i64) -> i64 {
    time + offset(zone, time).unwrap_or_default() * 60
}

/// Seconds until the candle closes; `None` when it has, or while its market is closed.
pub fn time_left(open: i64, timeframe: Timeframe, market: Market, now: i64) -> Option<i64> {
    let mut end = open + timeframe.seconds();
    if timeframe.as_str() == "4h" {
        // Core counts these by the clock of New York.
        end += local(NEW_YORK, open) - open - (local(NEW_YORK, end) - end);
    }
    if let Some((close, closed)) = market.week_end(now) {
        if closed {
            return None;
        }
        end = end.min(close);
    }
    (open..end).contains(&now).then_some(end - now)
}

/// `4:05`, `1:04:05`.
pub fn countdown(seconds: i64) -> String {
    let (hours, minutes, seconds) = (seconds / HOUR, seconds % HOUR / 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// The trading session a moment falls in, where they overlap too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sessions {
    /// Asia.
    Asia,
    /// London.
    London,
    /// New York.
    NewYork,
    /// Asia and London at once.
    AsiaLondon,
    /// London and New York at once.
    LondonNewYork,
}

/// The large sessions that are open; each follows the clock of its own city.
pub fn sessions_at(time: i64) -> Option<Sessions> {
    let open = |zone: &str, from: i64, to: i64| {
        let here = local(zone, time);
        // Thursday is 0, so the weekend is 2 and 3.
        let weekend = matches!(here.div_euclid(DAY).rem_euclid(7), 2 | 3);
        !weekend && (from..to).contains(&(here.rem_euclid(DAY) / HOUR))
    };
    let asia = open("Asia/Tokyo", 9, 18);
    let london = open("Europe/London", 8, 17);
    let york = open(NEW_YORK, 8, 17);
    match (asia, london, york) {
        (_, true, true) => Some(Sessions::LondonNewYork),
        (true, true, _) => Some(Sessions::AsiaLondon),
        (true, ..) => Some(Sessions::Asia),
        (_, true, _) => Some(Sessions::London),
        (.., true) => Some(Sessions::NewYork),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Thursday 17 December 2026, 00:00 UTC.
    const THURSDAY: i64 = 1_797_465_600;

    fn frame(name: &str) -> Timeframe {
        Timeframe::parse(name).unwrap()
    }

    #[test]
    fn the_market_is_known_by_category_or_name() {
        assert_eq!(Market::of("mt5", "", "XAUUSDm"), Market::Forex);
        assert_eq!(Market::of("mt5", "Forex\\Major", "x"), Market::Forex);
        assert_eq!(Market::of("mt5", "Indices", "USTEC"), Market::Stocks);
        let gold = Market::of("binance-futures", "", "XAUUSDT");
        assert_eq!(gold, Market::Always);
        assert_eq!(Market::of("mt5", "", "Vàng"), Market::Always);
    }

    #[test]
    fn a_candle_counts_down_until_it_closes() {
        let left = |name, market, after| time_left(THURSDAY, frame(name), market, THURSDAY + after);
        assert_eq!(left("15m", Market::Always, 1), Some(899));
        assert_eq!(left("15m", Market::Always, 900), None);
        assert_eq!(left("15m", Market::Always, -1), None);
        // The week of a currency ends on Friday, 22:00 UTC in winter.
        assert_eq!(left("1w", Market::Forex, 0), Some(DAY + 22 * HOUR));
        assert_eq!(left("1w", Market::Forex, 2 * DAY), None);
        assert_eq!(left("1w", Market::Always, 2 * DAY), Some(5 * DAY));
        assert_eq!(
            (countdown(245), countdown(3_845)),
            ("4:05".into(), "1:04:05".into())
        );
    }

    #[test]
    fn days_and_sessions_follow_their_cities() {
        let day = |market: Market, hour: i64| market.trading_day(THURSDAY + hour * HOUR);
        assert_eq!(day(Market::Forex, 21) + 1, day(Market::Forex, 22));
        assert_eq!(day(Market::Always, 23) + 1, day(Market::Always, 24));
        assert_eq!(day(Market::Stocks, 14) + 1, day(Market::Stocks, 15));
        let at = |hour: i64| sessions_at(THURSDAY + hour * HOUR);
        assert_eq!(at(2), Some(Sessions::Asia));
        assert_eq!(at(8), Some(Sessions::AsiaLondon));
        assert_eq!(at(10), Some(Sessions::London));
        assert_eq!(at(14), Some(Sessions::LondonNewYork));
        assert_eq!(at(19), Some(Sessions::NewYork));
        assert_eq!((at(23), at(58)), (None, None));
    }
}
