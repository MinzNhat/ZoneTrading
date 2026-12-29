//! ICT imbalances (FVG/OB/breaker) and SMT divergence detection.

use super::{
    time::{confirmed_pivot, spread},
    Engine, IctLine, SmtPivot, State, Zone,
};
use zt_core::market::Candle;

impl<'a> Engine<'a> {
    pub(super) fn imbalances(&self, state: &mut State, bars: &[Candle], at: usize) {
        let filter = self.s("minTfFilterOpt");
        let least = if filter == "D" {
            1440.0
        } else {
            filter.parse().unwrap_or(0.0)
        };
        if filter != "Off" && self.market.seconds as f64 / 60.0 <= least {
            state.zones.clear();
            return;
        }
        let bar = &bars[at];
        let wick = self.s("signal_pref") == "Wick";
        let inverse = self.b("showIfvg");
        let mut kept = Vec::with_capacity(state.zones.len());
        for mut zone in std::mem::take(&mut state.zones) {
            let crossed = if zone.dir == 1 {
                (if wick { bar.low } else { bar.close }) < zone.bottom
            } else {
                (if wick { bar.high } else { bar.close }) > zone.top
            };
            if crossed {
                if zone.kind == 1 || !inverse {
                    continue;
                }
                let colour = if zone.dir == 1 {
                    "bullFvgColor"
                } else {
                    "bearFvgColor"
                };
                zone.prior_color = Some(self.s(colour));
                zone.kind = 1;
                zone.dir = -zone.dir;
                zone.invert = Some(at);
            }
            kept.push(zone);
        }
        state.zones = kept;
        if at < 2 || (!self.b("showFvg") && !inverse) {
            return;
        }
        let prev = &bars[at - 2];
        let bull = bar.low > prev.high;
        let bear = bar.high < prev.low;
        if !bull && !bear {
            return;
        }
        let (top, bottom) = if bull {
            (bar.low, prev.high)
        } else {
            (prev.low, bar.high)
        };
        let size = (top - bottom) / self.market.tick;
        if size < self.n("fvgMinSizeTicks") || size > self.n("fvgMaxSizeTicks") {
            return;
        }
        let mut profile = vec![0.0; (self.n("vpBins") as usize).max(1)];
        let rows = profile.len() as f64;
        let step = (top - bottom) / rows;
        let tall = top - bottom;
        let middle = &bars[at - 1];
        let sized = tall >= self.n("vpMinGapPoints") && tall <= self.n("vpMaxGapPoints");
        if self.b("enableFvgVp") && sized {
            // No finer candles here: the middle candle stands in, as the old app does then.
            if self.market.seconds < 900 {
                spread(
                    &mut profile,
                    bottom,
                    step,
                    (middle.low, middle.high, middle.volume),
                );
            }
            let most = profile.iter().copied().fold(f64::MIN, f64::max);
            if most <= 0.0 && middle.volume > 0.0 {
                profile.fill(middle.volume / rows);
            }
        }
        let total = profile.iter().sum();
        let poc = profile.iter().copied().fold(f64::MIN, f64::max);
        state.zones.push(Zone {
            left: at - 2,
            created: at,
            invert: None,
            top,
            bottom,
            dir: if bull { 1 } else { -1 },
            kind: 0,
            profile,
            total,
            poc,
            prior_color: None,
        });
        let most = (self.n("maxBullFvgCount") + self.n("maxBearFvgCount")) * 5.0;
        if state.zones.len() as f64 > most.max(100.0) {
            state.zones.remove(0);
        }
    }

    fn smt_line(&self, at: usize, side: &str, from: (f64, f64), to: (f64, f64)) -> IctLine {
        let keys = [
            "smtColor",
            "smtLineStyleOpt",
            "smtLineWidth",
            "smtText",
            "smtTextColor",
            "smtTextSizeOpt",
            "smtOffsetTicks",
        ];
        let mut line = self.line(format!("smt:{side}:{at}"), from.0, from.1, 0.0, keys);
        (line.x2, line.y2) = to;
        line.text_x = Some((from.0 + to.0) / 2.0);
        line.text_y = Some((from.1 + to.1) / 2.0);
        line
    }

    fn keep_smt(&self, state: &mut State, line: IctLine) {
        state.smt.push(line);
        if state.smt.len() as f64 > self.n("maxSmtCount") {
            state.smt.remove(0);
        }
    }

    pub(super) fn smt(&self, state: &mut State, bars: &[Candle], at: usize) {
        let other = &self.market.side.correlated;
        if !self.b("showSmt") || other.is_empty() {
            return;
        }
        let lookback = self.n("smtLookback").round().clamp(2.0, 30.0) as usize;
        if at < lookback * 2 {
            return;
        }
        let mut window = Vec::with_capacity(lookback * 2 + 1);
        for bar in &bars[at - lookback * 2..=at] {
            let found = other.binary_search_by_key(&bar.time.value(), |one| one.time.value());
            let Ok(found) = found else {
                return;
            };
            window.push(other[found]);
        }
        let inverse = self.b("smtInverse");
        let same_bar = self.s("smtPivotTiming") == "Same bar";
        let pivot = (at - lookback) as f64;
        for (side, high) in [(0, true), (1, false)] {
            let key = if high { "h" } else { "l" };
            let main = confirmed_pivot(bars, at, lookback, high);
            let raw = confirmed_pivot(&window, lookback * 2, lookback, high != inverse);
            let comparison = raw.map(|one| if inverse { -one } else { one });
            let pivots = &mut state.pivots[side];
            if !same_bar {
                if let Some(main) = main {
                    (pivots.main, pivots.main_index) = (Some(main), Some(pivot));
                }
                if let Some(comparison) = comparison {
                    (pivots.corr, pivots.corr_index) = (Some(comparison), Some(pivot));
                }
                let (Some(value), Some(corr), Some(index), Some(corr_index)) = (
                    pivots.main,
                    pivots.corr,
                    pivots.main_index,
                    pivots.corr_index,
                ) else {
                    continue;
                };
                if (index - corr_index).abs() > lookback as f64 {
                    continue;
                }
                let prior = state.smt_prev[side];
                if let Some(prior) = prior {
                    let used =
                        index <= prior.index || corr_index <= prior.corr_index.unwrap_or(-1.0);
                    if used {
                        continue;
                    }
                    if let Some(prior_corr) = prior.corr {
                        let (a, b) = (value - prior.value, corr - prior_corr);
                        let diverged = if high {
                            (a > 0.0 && b <= 0.0) || (b > 0.0 && a <= 0.0)
                        } else {
                            (a < 0.0 && b >= 0.0) || (b < 0.0 && a >= 0.0)
                        };
                        if diverged {
                            let line =
                                self.smt_line(at, key, (prior.index, prior.value), (index, value));
                            self.keep_smt(state, line);
                        }
                    }
                }
                state.smt_prev[side] = Some(SmtPivot {
                    value,
                    index,
                    corr: Some(corr),
                    corr_index: Some(corr_index),
                });
                continue;
            }
            let (before, before_corr) = (pivots.main, pivots.corr);
            let value = main.or(before);
            let corr = comparison.or(before_corr);
            let prior = state.smt_prev[side];
            match (value, corr) {
                (Some(value), Some(corr)) if Some(value) != before && Some(corr) != before_corr => {
                    if let Some(prior) = prior {
                        let turned = prior
                            .corr
                            .is_some_and(|one| (value - prior.value) * (corr - one) < 0.0);
                        if turned {
                            let line =
                                self.smt_line(at, key, (prior.index, prior.value), (pivot, value));
                            self.keep_smt(state, line);
                        }
                    }
                    state.smt_prev[side] = Some(SmtPivot {
                        value,
                        index: pivot,
                        corr: Some(corr),
                        corr_index: None,
                    });
                }
                (Some(value), _)
                    if before.is_some_and(|one| if high { value > one } else { value < one }) =>
                {
                    state.smt_prev[side] = Some(SmtPivot {
                        value,
                        index: pivot,
                        corr: None,
                        corr_index: None,
                    });
                }
                _ => {}
            }
            let pivots = &mut state.pivots[side];
            if value.is_some() {
                pivots.main = value;
            }
            if corr.is_some() {
                pivots.corr = corr;
            }
        }
    }
}
