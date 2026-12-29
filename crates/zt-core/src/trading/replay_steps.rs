//! How a replay moves, like the old terminal's Step menu: a bar of the chart at a time, a
//! tick at a time, or a fixed span. Spans shorter than a chart's bar show that bar forming,
//! built from one-minute candles; ticks walk each minute as open, one extreme, the other and
//! the close, as the old app did where the broker kept no ticks.
use crate::market::{Candle, UtcSeconds};

/// One minute, the finest candles a replay reads.
pub const FINE_SECONDS: i64 = 60;
/// A tick is a quarter of a minute: open, the first extreme, the second, the close.
pub const TICK_SECONDS: i64 = 15;

/// How far one step of the replay moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReplayStep {
    /// The next bar of the chart that leads the replay.
    #[default]
    Chart,
    /// Fifteen seconds.
    Tick,
    /// So many minutes.
    Minutes(i64),
}

impl ReplayStep {
    /// In the old menu's order.
    pub const ALL: [ReplayStep; 7] = [
        ReplayStep::Chart,
        ReplayStep::Tick,
        ReplayStep::Minutes(1),
        ReplayStep::Minutes(5),
        ReplayStep::Minutes(15),
        ReplayStep::Minutes(30),
        ReplayStep::Minutes(60),
    ];

    /// The span of one step, when it is fixed.
    pub fn seconds(self) -> Option<i64> {
        match self {
            ReplayStep::Chart => None,
            ReplayStep::Tick => Some(TICK_SECONDS),
            ReplayStep::Minutes(minutes) => Some(minutes * 60),
        }
    }

    /// Whether bars of charts must be built from one-minute candles.
    pub fn is_fine(self) -> bool {
        self != ReplayStep::Chart
    }

    /// Its name, as the menu shows it.
    pub fn label(self) -> String {
        match self {
            ReplayStep::Chart => "Chart".into(),
            ReplayStep::Tick => "Tick".into(),
            ReplayStep::Minutes(60) => "1h".into(),
            ReplayStep::Minutes(minutes) => format!("{minutes}m"),
        }
    }
}

/// A cursor on the step's grid: five minutes land on :00, :05 and so on, a tick on quarters.
pub fn snap(until: i64, step: ReplayStep) -> i64 {
    match step.seconds() {
        Some(span) => until - until.rem_euclid(span),
        None => until,
    }
}

/// What a one-minute candle has shown `phase` quarters into it: the open, then the extreme
/// met first (the low of a rising minute), then the other, then the close.
pub fn minute_at(candle: Candle, phase: i64) -> Candle {
    let rising = candle.close >= candle.open;
    let (first, second) = if rising {
        (candle.low, candle.high)
    } else {
        (candle.high, candle.low)
    };
    let path = [candle.open, first, second, candle.close];
    let seen = &path[..=(phase.clamp(0, 3) as usize)];
    let high = seen.iter().copied().fold(f64::MIN, f64::max);
    let low = seen.iter().copied().fold(f64::MAX, f64::min);
    Candle {
        time: candle.time,
        open: candle.open,
        high,
        low,
        close: *seen.last().unwrap_or(&candle.open),
        volume: candle.volume * (phase.clamp(0, 3) + 1) as f64 / 4.0,
    }
}

/// The bar that opened at `open` as it stood at `until`, built from one-minute candles
/// (oldest first). Nothing when no minute of it has started.
pub fn forming(fine: &[Candle], open: i64, until: i64) -> Option<Candle> {
    let from = fine.partition_point(|one| one.time.value() < open);
    let mut built: Option<Candle> = None;
    for minute in &fine[from..] {
        let start = minute.time.value();
        if start >= until {
            break;
        }
        let passed = until - start;
        let seen = if passed >= FINE_SECONDS {
            *minute
        } else {
            minute_at(*minute, passed / TICK_SECONDS)
        };
        built = Some(match built {
            None => Candle {
                time: UtcSeconds::new(open).unwrap_or(minute.time),
                ..seen
            },
            Some(bar) => Candle {
                high: bar.high.max(seen.high),
                low: bar.low.min(seen.low),
                close: seen.close,
                volume: bar.volume + seen.volume,
                ..bar
            },
        });
    }
    built
}

/// A start `years` back at most and a day back at least, on a whole minute, from a seed.
pub fn random_start(now: i64, years: i64, seed: u64) -> i64 {
    let day = 86_400;
    let span = (years.max(1) * 365 * day - day).max(1) as u64;
    let start = now - day - (seed % span) as i64;
    start - start.rem_euclid(FINE_SECONDS)
}

/// Days from 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let shifted = (month + 9) % 12;
    let of_year = (153 * shifted + 2) / 5 + day - 1;
    let of_era_days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + of_era_days - 719_468
}

/// "2024-03-15" or "2024-03-15 08:30", read as UTC; nothing when it is not a real moment.
pub fn parse_start(text: &str) -> Option<i64> {
    let text = text.trim();
    let (date, time) = text.split_once([' ', 'T']).unwrap_or((text, "00:00"));
    let mut parts = date.split('-').map(|one| one.trim().parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    let mut clock = time.split(':').map(|one| one.trim().parse::<i64>().ok());
    let hour = clock.next().flatten().unwrap_or(0);
    let minute = clock.next().flatten().unwrap_or(0);
    let valid = (1970..=2100).contains(&year)
        && (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && (0..24).contains(&hour)
        && (0..60).contains(&minute);
    valid.then(|| days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minute(at: i64, open: f64, high: f64, low: f64, close: f64) -> Candle {
        Candle {
            time: UtcSeconds::new(at).expect("time"),
            open,
            high,
            low,
            close,
            volume: 4.0,
        }
    }

    #[test]
    fn walks_a_minute_and_builds_a_bar() {
        let rising = minute(600, 10.0, 14.0, 9.0, 13.0);
        assert_eq!(minute_at(rising, 0).close, 10.0);
        assert_eq!(minute_at(rising, 1).close, 9.0);
        assert_eq!(minute_at(rising, 2).high, 14.0);
        assert_eq!(minute_at(rising, 3).close, 13.0);
        let fine = [
            rising,
            minute(660, 13.0, 15.0, 12.0, 12.5),
            minute(720, 12.5, 13.0, 11.0, 11.5),
        ];
        // Five minutes opened at 600; at 690 the second minute is half done.
        let bar = forming(&fine, 600, 690).expect("bar");
        assert_eq!(
            (bar.open, bar.high, bar.low, bar.close),
            (10.0, 15.0, 9.0, 12.0)
        );
        assert_eq!(bar.time.value(), 600);
        assert!(forming(&fine, 600, 600).is_none());
        let whole = forming(&fine, 600, 780).expect("bar");
        assert_eq!((whole.low, whole.close, whole.volume), (9.0, 11.5, 12.0));
    }

    #[test]
    fn snaps_and_starts_at_random() {
        assert_eq!(snap(1_000, ReplayStep::Minutes(5)), 900);
        assert_eq!(snap(1_000, ReplayStep::Tick), 990);
        assert_eq!(snap(1_000, ReplayStep::Chart), 1_000);
        let now = 2_000_000_000;
        let start = random_start(now, 1, 123_456_789);
        assert!(start <= now - 86_400 && start >= now - 365 * 86_400);
        assert_eq!(start % 60, 0);
        assert_eq!(ReplayStep::Minutes(60).label(), "1h");
        assert_eq!(parse_start("2024-03-15 08:30"), Some(1_710_491_400));
        assert_eq!(parse_start("1970-01-02"), Some(86_400));
        assert_eq!(parse_start("2024-13-01"), None);
    }
}
