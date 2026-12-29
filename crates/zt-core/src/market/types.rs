//! Contract seam for the next read-only market slice. No transport or chart engine.
//! Source: shared/types/market.ts + market-data/normalizeCandles.ts in the source FE.
/// Seconds since 1970, in UTC; always positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct UtcSeconds(i64);
/// Milliseconds since 1970, in UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct UtcMillis(i64);
impl UtcSeconds {
    /// `None` unless the value is positive and fits in a JavaScript number.
    pub fn new(value: i64) -> Option<Self> {
        (value > 0 && value <= 9_007_199_254_740_991).then_some(Self(value))
    }
    /// The seconds.
    pub fn value(self) -> i64 {
        self.0
    }
    /// The same moment in milliseconds; `None` when it does not fit.
    pub fn checked_millis(self) -> Option<UtcMillis> {
        self.0.checked_mul(1000).map(UtcMillis)
    }
}
impl UtcMillis {
    /// The milliseconds.
    pub fn value(self) -> i64 {
        self.0
    }
}

/// Every interval the app knows, shortest first.
pub const TIMEFRAMES: [&str; 24] = [
    "1s", "5s", "15s", "30s", "1m", "2m", "3m", "4m", "5m", "6m", "10m", "12m", "15m", "20m",
    "30m", "1h", "2h", "3h", "4h", "6h", "8h", "12h", "1d", "1w",
];
/// One interval of [`TIMEFRAMES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeframe(usize);
impl Timeframe {
    /// The interval with this exact name, such as `1h`.
    pub fn parse(value: &str) -> Option<Self> {
        TIMEFRAMES
            .iter()
            .position(|label| *label == value)
            .map(Self)
    }
    /// Every interval, shortest first.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..TIMEFRAMES.len()).map(Self)
    }
    /// What a person types: bare numbers are minutes, `1h` and `H1` are the same.
    pub fn typed(text: &str) -> Option<Self> {
        let text: String = text.split_whitespace().collect::<String>().to_lowercase();
        let unit = |one: char| "smhdw".contains(one);
        let number = text.trim_start_matches(unit).trim_end_matches(unit);
        let units: Vec<char> = text.chars().filter(|one| unit(*one)).collect();
        let name = match (units.as_slice(), number) {
            ([], _) => format!("{number}m"),
            ([unit], "") => format!("1{unit}"),
            ([unit], _) => format!("{number}{unit}"),
            _ => return None,
        };
        let (count, unit) = name.split_at(name.len() - 1);
        let count: i64 = count.parse().ok()?;
        let seconds = count.checked_mul(Self::parse(&format!("1{unit}"))?.seconds())?;
        Self::all().find(|one| one.seconds() == seconds)
    }
    /// Its name, such as `1h`.
    pub fn as_str(self) -> &'static str {
        TIMEFRAMES[self.0]
    }
    /// Nominal bar length. Sessions and weekends still leave real gaps between bars.
    pub fn seconds(self) -> i64 {
        let label = self.as_str();
        let (count, unit) = label.split_at(label.len() - 1);
        let unit = match unit {
            "s" => 1,
            "m" => 60,
            "h" => 3_600,
            "d" => 86_400,
            _ => 604_800,
        };
        count.parse::<i64>().unwrap_or(1) * unit
    }
}

/// Which intervals the bar over the chart shows, in their usual order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarTimeframes([bool; TIMEFRAMES.len()]);
impl Default for BarTimeframes {
    /// The old app's first choice.
    fn default() -> Self {
        Self::parse("1s,5s,15s,30s,1m,5m,15m,30m,1h,4h,1d,1w").unwrap_or(Self([true; 24]))
    }
}
impl BarTimeframes {
    /// `None` when nothing in it is known.
    pub fn parse(list: &str) -> Option<Self> {
        let names: Vec<&str> = list.split(',').collect();
        let chosen = TIMEFRAMES.map(|name| names.contains(&name));
        chosen.contains(&true).then_some(Self(chosen))
    }
    /// This interval is on the bar.
    pub fn has(&self, timeframe: Timeframe) -> bool {
        self.0[timeframe.0]
    }
    /// The last one stays.
    pub fn toggle(&mut self, timeframe: Timeframe) {
        let others =
            self.0.iter().filter(|chosen| **chosen).count() - usize::from(self.has(timeframe));
        self.0[timeframe.0] = !self.has(timeframe) || others == 0;
    }
    /// The intervals on the bar, as saved: names joined by commas.
    pub fn text(&self) -> String {
        let names: Vec<&str> = Timeframe::all()
            .filter(|one| self.has(*one))
            .map(Timeframe::as_str)
            .collect();
        names.join(",")
    }
}

/// How the prices are drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ChartKind {
    /// Japanese candlesticks.
    #[default]
    Candles,
    /// Heikin Ashi candles.
    HeikinAshi,
    /// A line through the closes.
    Line,
    /// A filled area under the closes.
    Area,
    /// OHLC bars.
    Bars,
    /// Candles with the liquidity bubbles of the old app.
    Bubble,
    /// Order-flow footprint ladder from Core's `/api/market/footprint`.
    Footprint,
    /// Bookmap-style live Liquidity Heatmap (Beta).
    Heatmap,
}
impl ChartKind {
    /// Every chart type, in menu order.
    pub const ALL: [Self; 8] = [
        Self::Candles,
        Self::HeikinAshi,
        Self::Line,
        Self::Area,
        Self::Bars,
        Self::Bubble,
        Self::Footprint,
        Self::Heatmap,
    ];
    /// Its name, as saved.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Candles => "candles",
            Self::HeikinAshi => "heikin-ashi",
            Self::Line => "line",
            Self::Area => "area",
            Self::Bars => "bars",
            Self::Bubble => "bubble",
            Self::Footprint => "footprint",
            Self::Heatmap => "heatmap",
        }
    }
    /// The chart type with this name.
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }
}

/// Preserve the full source/provider-qualified ID. Never normalize to bare broker code.
#[derive(Debug, Clone, Copy)]
pub struct MarketIdentity<'a> {
    /// Full symbol id, with its source.
    pub symbol: &'a str,
    /// Interval of the candles.
    pub timeframe: Timeframe,
}

/// One candle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candle {
    /// When it opens.
    pub time: UtcSeconds,
    /// Opening price.
    pub open: f64,
    /// Highest price.
    pub high: f64,
    /// Lowest price.
    pub low: f64,
    /// Closing price.
    pub close: f64,
    /// Volume traded in it.
    pub volume: f64,
}
impl Candle {
    /// Every price and the volume are finite numbers, and the volume is not negative.
    pub fn is_valid(self) -> bool {
        [self.open, self.high, self.low, self.close, self.volume]
            .iter()
            .all(|x| x.is_finite())
            && self.volume >= 0.0
            && self.high >= self.open.max(self.close).max(self.low)
            && self.low <= self.open.min(self.close)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    #[test]
    fn wire_time_units_and_provider_identity_are_explicit() {
        assert!(UtcSeconds::new(0).is_none());
        let time = UtcSeconds::new(1_700_000_000).unwrap();
        assert_eq!(time.checked_millis().unwrap().value(), 1_700_000_000_000);
        let identity = MarketIdentity {
            symbol: "binance-futures:XAUUSDT",
            timeframe: Timeframe::parse("1h").unwrap(),
        };
        assert_eq!(identity.symbol, "binance-futures:XAUUSDT");
        assert!(Timeframe::parse("1M").is_none());
        for label in TIMEFRAMES {
            assert_eq!(Timeframe::parse(label).unwrap().as_str(), label);
        }
        for (label, seconds) in [("15s", 15), ("12m", 720), ("4h", 14_400), ("1w", 604_800)] {
            assert_eq!(Timeframe::parse(label).unwrap().seconds(), seconds);
        }
    }
    #[test]
    fn typed_intervals_are_understood() {
        let typed = |text| Timeframe::typed(text).map(Timeframe::as_str);
        for (text, name) in [
            ("15", "15m"),
            ("H1", "1h"),
            ("60", "1h"),
            ("s30", "30s"),
            ("d", "1d"),
            ("7D", "1w"),
            (" 4 h ", "4h"),
        ] {
            assert_eq!(typed(text), Some(name), "{text}");
        }
        for text in ["", "7", "0", "hh1", "h1h", "x", "99999999999999999999h"] {
            assert_eq!(typed(text), None, "{text}");
        }
    }
    #[test]
    fn the_bar_always_keeps_one_interval() {
        let one = |name| Timeframe::parse(name).unwrap();
        let mut bar = BarTimeframes::parse("5m,nothing").unwrap();
        bar.toggle(one("5m"));
        assert_eq!(bar.text(), "5m");
        bar.toggle(one("1s"));
        bar.toggle(one("5m"));
        assert_eq!(bar.text(), "1s");
        assert!(BarTimeframes::parse("").is_none());
        assert!(BarTimeframes::default().has(one("1w")));
    }
    #[test]
    fn malformed_ohlcv_is_rejected_without_inventing_candles() {
        let valid = Candle {
            time: UtcSeconds::new(1).unwrap(),
            open: 10.0,
            high: 12.0,
            low: 9.0,
            close: 11.0,
            volume: 0.0,
        };
        assert!(valid.is_valid());
        assert!(!Candle {
            volume: f64::NAN,
            ..valid
        }
        .is_valid());
        assert!(!Candle {
            high: 10.0,
            ..valid
        }
        .is_valid());
        assert!(!Candle {
            volume: -1.0,
            ..valid
        }
        .is_valid());
    }
}
