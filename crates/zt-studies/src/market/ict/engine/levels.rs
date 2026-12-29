//! ICT period highs/lows, session boxes/profiles, weekend gaps, and key opens.

use super::{
    time::{capital, civil, clock, days_from_civil, in_session, lower_bound, utc_hour},
    Engine, IctBox, Level, Period, State, DAY,
};
use zt_core::market::Candle;

impl<'a> Engine<'a> {
    pub(super) fn periods(&self, state: &mut State, bar: &Candle, at: usize) {
        let (date, minutes, _) = clock(bar.time.value(), &self.market.session_zone);
        let open = self.market.session_open;
        let day = date - if minutes < open { DAY } else { 0 } + if open >= 720 { DAY } else { 0 };
        let weekday = (day.div_euclid(DAY) + 4).rem_euclid(7);
        let week = day - ((weekday + 6) % 7) * DAY;
        let (year, month, _) = civil(day);
        let month = days_from_civil(year, month, 1) * DAY;
        let seconds = self.market.seconds;
        let all = [
            (day, self.b("showPDH_L") && seconds < DAY, "pdh", "pdl"),
            (week, self.b("showPWH_L") && seconds < 7 * DAY, "pwh", "pwl"),
            (
                month,
                self.b("showPMH_L") && seconds < 30 * DAY,
                "pmh",
                "pml",
            ),
        ];
        for (kind, (key, enabled, hi, lo)) in all.into_iter().enumerate() {
            if !enabled {
                continue;
            }
            match &mut state.periods[kind] {
                Some(prev) if prev.key == key => {
                    if bar.high > prev.high {
                        prev.high = bar.high;
                        prev.hi = at;
                    }
                    if bar.low < prev.low {
                        prev.low = bar.low;
                        prev.lo = at;
                    }
                }
                slot => {
                    if let Some(prev) = *slot {
                        for (name, high) in [(hi, true), (lo, false)] {
                            let keys = [
                                &format!("{name}Color")[..],
                                "htfLineStyleOpt",
                                "htfLineWidth",
                                &format!("{name}Text"),
                                "htfTextColor",
                                "htfTextSizeOpt",
                                if high {
                                    "htfHighOffsetTicks"
                                } else {
                                    "htfLowOffsetTicks"
                                },
                            ];
                            let (index, price) = if high {
                                (prev.hi, prev.high)
                            } else {
                                (prev.lo, prev.low)
                            };
                            let line = self.line(name.into(), index as f64, price, 0.0, keys);
                            let level = Level {
                                line,
                                high,
                                swept: false,
                            };
                            match state.htf.iter_mut().find(|one| one.0 == name) {
                                Some(found) => found.1 = level,
                                None => state.htf.push((name, level)),
                            }
                        }
                    }
                    *slot = Some(Period {
                        key,
                        high: bar.high,
                        low: bar.low,
                        hi: at,
                        lo: at,
                    });
                }
            }
            let extend = self.n("htfExtendBars");
            for (name, level) in &mut state.htf {
                if *name == hi || *name == lo {
                    Self::advance(level, bar, at, extend);
                }
            }
        }
    }

    pub(super) fn sessions(&self, state: &mut State, bars: &[Candle], at: usize) {
        if self.market.seconds >= DAY {
            return;
        }
        let bar = &bars[at];
        let zone = match self.s("sessTimezoneOpt") {
            word if word == "Exchange" => self.market.exchange_zone.clone(),
            word => word,
        };
        let extend = self.n("sessExtendBars");
        for (slot, key) in ["asia", "lon", "ny"].into_iter().enumerate() {
            let session = &mut state.sessions[slot];
            let active = in_session(bar.time.value(), &self.s(&format!("{key}Time")), &zone);
            let gap = at > 0 && bar.time.value() - bars[at - 1].time.value() >= DAY;
            if active && (!session.active || gap) {
                session.period = Some(Period {
                    key: bar.time.value(),
                    high: bar.high,
                    low: bar.low,
                    hi: at,
                    lo: at,
                });
                let liquid = format!("show{}Liq", capital(key));
                if self.b("showSessLiqLines") && self.b(&liquid) {
                    for high in [true, false] {
                        let side = if high { "High" } else { "Low" };
                        let keys = [
                            &format!("{key}Color")[..],
                            "sessLineStyleOpt",
                            "sessLineWidth",
                            &format!("{key}{side}Text"),
                            "sessTextColor",
                            "sessTextSizeOpt",
                            &format!("sess{side}OffsetTicks"),
                        ];
                        let price = if high { bar.high } else { bar.low };
                        let line =
                            self.line(format!("{key}:{high}"), at as f64, price, extend, keys);
                        let level = Some(Level {
                            line,
                            high,
                            swept: false,
                        });
                        if high {
                            session.high = level;
                        } else {
                            session.low = level;
                        }
                    }
                }
                if self.b(&format!("show{}Bg", capital(key))) {
                    session.boxes.push(IctBox {
                        id: format!("{key}:bg:{at}"),
                        style_key: None,
                        x1: at as f64,
                        x2: at as f64,
                        top: bar.high,
                        bottom: bar.low,
                        color: self.s(&format!("{key}BgColor")),
                        text: String::new(),
                        text_color: String::new(),
                        text_size: String::new(),
                    });
                    if session.boxes.len() as f64 > self.n(&format!("{key}MaxHist")) {
                        session.boxes.remove(0);
                    }
                }
            } else if active && session.period.is_some() {
                let p = session.period.as_mut().expect("checked");
                if bar.high > p.high {
                    p.high = bar.high;
                    p.hi = at;
                }
                if bar.low < p.low {
                    p.low = bar.low;
                    p.lo = at;
                }
                let p = *p;
                let right = at as f64 + extend;
                if let Some(high) = &mut session.high {
                    (high.line.x1, high.line.x2) = (p.hi as f64, right);
                    (high.line.y1, high.line.y2) = (p.high, p.high);
                }
                if let Some(low) = &mut session.low {
                    (low.line.x1, low.line.x2) = (p.lo as f64, right);
                    (low.line.y1, low.line.y2) = (p.low, p.low);
                }
                if let Some(last) = session.boxes.last_mut() {
                    (last.x2, last.top, last.bottom) = (at as f64, p.high, p.low);
                }
            } else if !active {
                for level in [&mut session.high, &mut session.low].into_iter().flatten() {
                    Self::advance(level, bar, at, extend);
                }
            }
            session.active = active;
        }
    }

    pub(super) fn weekend_gap(&self, state: &mut State, prev: &Candle, minute: &Candle, at: usize) {
        let (before, now) = (prev.time.value(), minute.time.value());
        if now - before < DAY || now - before >= 3 * DAY || state.nwog_stamp == now {
            return;
        }
        let york = "America/New_York";
        if clock(now, york).2 != 0 || clock(before, york).2 != 5 {
            return;
        }
        for high in [true, false] {
            let price = if high {
                prev.close.max(minute.open)
            } else {
                prev.close.min(minute.open)
            };
            let keys = [
                if high {
                    "nwogHighColor"
                } else {
                    "nwogLowColor"
                },
                "nwogLineStyleOpt",
                "nwogLineWidth",
                if high { "nwogHighText" } else { "nwogLowText" },
                "nwogTextColor",
                "nwogTextSizeOpt",
                if high {
                    "nwogHighOffsetTicks"
                } else {
                    "nwogLowOffsetTicks"
                },
            ];
            let id = format!("nwog:{now}:{high}");
            let line = self.line(id, at as f64, price, self.n("nwogExtendBars"), keys);
            state.nwog.push((line, now));
        }
        state.nwog_stamp = now;
    }

    /// Midnight opens and weekend gaps from the minutes of a candle. Before the first fetched
    /// minute, the chart's own candle stands in.
    pub(super) fn opens(&self, state: &mut State, bars: &[Candle], at: usize) {
        let seconds = self.market.seconds;
        if !(60..DAY).contains(&seconds) {
            return;
        }
        let bar = &bars[at];
        let all = &self.market.side.minutes;
        let start = bar.time.value();
        let covered = all.first().is_some_and(|one| one.time.value() <= start);
        let (from, to) = if covered {
            (lower_bound(all, start), lower_bound(all, start + seconds))
        } else {
            (0, 0)
        };
        if covered {
            for j in from..to {
                let prev = j.checked_sub(1).map(|one| &all[one]);
                self.open_minute(state, &all[j], prev, at);
            }
        } else {
            let prev = at.checked_sub(1).map(|one| &bars[one]);
            self.open_minute(state, bar, prev, at);
        }
        if let Some(last) = state.midnight.last_mut() {
            last.x2 = at as f64 + self.n("midnightExtendBars");
        }
        let kept = bar.time.value() as f64 - self.n("nwogHistoryDays") * DAY as f64;
        state.nwog.retain(|one| one.1 as f64 >= kept);
        for (line, _) in &mut state.nwog {
            line.x2 = at as f64 + self.n("nwogExtendBars");
        }
    }

    pub(super) fn open_minute(
        &self,
        state: &mut State,
        minute: &Candle,
        prev: Option<&Candle>,
        at: usize,
    ) {
        let time = minute.time.value();
        let midnight = time % 3600 == 0
            && [4, 5].contains(&utc_hour(time))
            && clock(time, "America/New_York").1 == 0;
        if self.b("showMidnightOpen") && midnight && time != state.midnight_stamp {
            if let Some(prev) = state.midnight.last_mut() {
                prev.x2 = at as f64;
            }
            let keys = [
                "midnightOpenColor",
                "midnightOpenStyleOpt",
                "midnightOpenWidth",
                "midnightOpenText",
                "midnightOpenTextColor",
                "midnightOpenTextSizeOpt",
                "midnightOpenOffsetTicks",
            ];
            let extend = self.n("midnightExtendBars");
            let line = self.line(format!("mo:{time}"), at as f64, minute.open, extend, keys);
            state.midnight.push(line);
            state.midnight_stamp = time;
            if state.midnight.len() as f64 > self.n("midnightHistoryDays") {
                state.midnight.remove(0);
            }
        }
        if let Some(prev) = prev.filter(|_| self.b("showNWOG")) {
            self.weekend_gap(state, prev, minute, at);
        }
    }
}
