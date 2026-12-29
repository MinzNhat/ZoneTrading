//! The quant library: strategies, signals and backtests over the same candles the chart shows.
//!
//! It depends only on `zt-core` and `zt-studies`, never on the user interface or on a network,
//! so it can run inside the app, in a test, on a server or from Python (a later `bindings/python`
//! crate wraps it with PyO3). See docs/adr/0004-quant-library.md.

/// One bar given to a strategy: open, high, low and close prices and the traded volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    /// Seconds since 1970-01-01 UTC at the bar's open.
    pub time: i64,
    /// Price at the open.
    pub open: f64,
    /// Highest price.
    pub high: f64,
    /// Lowest price.
    pub low: f64,
    /// Price at the close.
    pub close: f64,
    /// Traded volume.
    pub volume: f64,
}

/// What a strategy wants to hold after seeing a bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// No position.
    Flat,
    /// A long position of this size.
    Long(f64),
    /// A short position of this size.
    Short(f64),
}

/// A strategy sees bars one by one, oldest first, and says what it wants to hold.
pub trait Strategy {
    /// Called once per closed bar; `history` ends with `bar`.
    fn on_bar(&mut self, bar: &Bar, history: &[Bar]) -> Target;
}

/// The outcome of a backtest.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// Profit or loss in price units times size, summed over every closed trade.
    pub net: f64,
    /// How many times the position changed.
    pub trades: usize,
}

/// Runs `strategy` over `bars`, filling every change at the next bar's open. Costs, slippage
/// and sizing rules come later as their own types; this is the seam they plug into.
pub fn backtest(strategy: &mut impl Strategy, bars: &[Bar]) -> Report {
    let mut report = Report::default();
    let mut held = 0.0_f64;
    let mut entry = 0.0_f64;
    for (index, bar) in bars.iter().enumerate() {
        let Some(next) = bars.get(index + 1) else {
            break;
        };
        let wanted = match strategy.on_bar(bar, &bars[..=index]) {
            Target::Flat => 0.0,
            Target::Long(size) => size,
            Target::Short(size) => -size,
        };
        if (wanted - held).abs() > f64::EPSILON {
            report.net += held * (next.open - entry);
            held = wanted;
            entry = next.open;
            report.trades += 1;
        }
    }
    if let Some(last) = bars.last() {
        report.net += held * (last.close - entry);
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    struct BuyOnce;

    impl Strategy for BuyOnce {
        fn on_bar(&mut self, _: &Bar, _: &[Bar]) -> Target {
            Target::Long(1.0)
        }
    }

    fn bar(time: i64, price: f64) -> Bar {
        Bar {
            time,
            open: price,
            high: price,
            low: price,
            close: price,
            volume: 0.0,
        }
    }

    #[test]
    fn a_long_held_to_the_end_earns_the_move_from_its_fill() {
        let bars = [bar(0, 10.0), bar(60, 11.0), bar(120, 15.0)];
        let report = backtest(&mut BuyOnce, &bars);
        assert_eq!(report.trades, 1);
        assert!((report.net - 4.0).abs() < 1e-9);
    }
}
