//! The ICT engine of the old app (`ict/engine.ts`, ported from the user-supplied ICT.pine,
//! MPL-2.0), candle by candle with the same state, limits and labels.
mod imbalances;
mod levels;
mod scene;
mod time;

pub use time::{clock, confirmed_pivot, volume_label};

use super::params::Params;
use time::{lower_bound, utc_hour};
use zt_core::market::Candle;

pub(super) const DAY: i64 = 86_400;

/// What the chart tells the engine.
#[derive(Clone, Debug, PartialEq)]
pub struct Market {
    /// The seconds of one candle.
    pub seconds: i64,
    /// Least price step of the symbol.
    pub tick: f64,
    /// Time zone of the exchange, as an IANA name.
    pub exchange_zone: String,
    /// Time zone the sessions are counted in, as an IANA name.
    pub session_zone: String,
    /// Minutes after midnight in the session zone at which a trading day opens.
    pub session_open: i64,
    /// Candles studies read besides the chart's own.
    pub side: std::sync::Arc<SideCandles>,
    /// Ticker of the chart's symbol.
    pub symbol: String,
    /// Seconds since 1970 now, or the replay's cursor.
    pub now: i64,
    /// Replay: other candles end at `now`, without the ones still forming then.
    pub replay: bool,
}

/// Candles of other intervals and symbols, fetched for the studies of one chart.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SideCandles {
    /// One-minute candles of the chart's symbol, for midnight opens and weekend gaps.
    pub minutes: Vec<Candle>,
    /// Candles of the second symbol of SMT at the chart's interval.
    pub correlated: Vec<Candle>,
    /// Candles of the chart's symbol at other intervals, by their seconds.
    pub frames: Vec<(i64, Vec<Candle>)>,
    /// Candles Pine scripts read through `request.*`: the ticker as the script names it
    /// (empty for the chart's symbol), the seconds of one candle, and the candles.
    pub pine: Vec<(String, i64, Vec<Candle>)>,
}

impl SideCandles {
    /// Candles of the chart's symbol at the interval of this many seconds, when they came.
    pub fn frame(&self, seconds: i64) -> Option<&[Candle]> {
        let found = self.frames.iter().find(|one| one.0 == seconds);
        found.map(|one| one.1.as_slice())
    }
}

impl Default for Market {
    fn default() -> Self {
        Self {
            seconds: 60,
            tick: 0.01,
            exchange_zone: "UTC".into(),
            session_zone: "UTC".into(),
            session_open: 0,
            side: Default::default(),
            symbol: String::new(),
            now: 0,
            replay: false,
        }
    }
}

/// A line the ICT engine draws, in bar places and prices.
#[derive(Clone, Debug, PartialEq)]
pub struct IctLine {
    /// Id of the line; also its look's key unless `style_key` names another.
    pub id: String,
    /// Key of the look (colour, width, style) to use instead of the id's.
    pub style_key: Option<String>,
    /// Start as a bar place.
    pub x1: f64,
    /// End as a bar place.
    pub x2: f64,
    /// Price at the start.
    pub y1: f64,
    /// Price at the end.
    pub y2: f64,
    /// Colour as the old app writes it.
    pub color: String,
    /// Width in pixels.
    pub width: f64,
    /// `solid`, `dashed` or `dotted`.
    pub style: String,
    /// Text drawn by the line; empty for none.
    pub text: String,
    /// Colour of the text as the old app writes it.
    pub text_color: String,
    /// Text size as the old app writes it.
    pub text_size: String,
    /// Pixels above the line; below when negative.
    pub offset: f64,
    /// Bar place of the text when it does not follow the line's text anchor.
    pub text_x: Option<f64>,
    /// Price of the text when it does not follow the line's text anchor.
    pub text_y: Option<f64>,
    /// Colour behind the text, when it has one.
    pub text_back: Option<String>,
}

/// A box the ICT engine draws, in bar places and prices.
#[derive(Clone, Debug, PartialEq)]
pub struct IctBox {
    /// Id of the box; also its look's key unless `style_key` names another.
    pub id: String,
    /// Key of the look to use instead of the id's.
    pub style_key: Option<String>,
    /// Left edge as a bar place.
    pub x1: f64,
    /// Right edge as a bar place.
    pub x2: f64,
    /// Top price.
    pub top: f64,
    /// Bottom price.
    pub bottom: f64,
    /// Fill colour as the old app writes it.
    pub color: String,
    /// Text written in the box; empty for none.
    pub text: String,
    /// Colour of the text as the old app writes it.
    pub text_color: String,
    /// Text size as the old app writes it.
    pub text_size: String,
}

/// Everything one run of the ICT engine draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IctScene {
    /// Lines.
    pub lines: Vec<IctLine>,
    /// Boxes.
    pub boxes: Vec<IctBox>,
    /// Each EMA: its colour and its points.
    pub emas: Vec<(String, Vec<(f64, f64)>)>,
}

#[derive(Clone, Debug)]
pub(super) struct Level {
    pub(super) line: IctLine,
    pub(super) high: bool,
    pub(super) swept: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Period {
    pub(super) key: i64,
    pub(super) high: f64,
    pub(super) low: f64,
    pub(super) hi: usize,
    pub(super) lo: usize,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Session {
    pub(super) active: bool,
    pub(super) period: Option<Period>,
    pub(super) high: Option<Level>,
    pub(super) low: Option<Level>,
    pub(super) boxes: Vec<IctBox>,
}

#[derive(Clone, Debug)]
pub(super) struct Zone {
    pub(super) left: usize,
    pub(super) created: usize,
    pub(super) invert: Option<usize>,
    pub(super) top: f64,
    pub(super) bottom: f64,
    pub(super) dir: i32,
    pub(super) kind: u8,
    pub(super) profile: Vec<f64>,
    pub(super) total: f64,
    pub(super) poc: f64,
    pub(super) prior_color: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SmtPivot {
    pub(super) value: f64,
    pub(super) index: f64,
    pub(super) corr: Option<f64>,
    pub(super) corr_index: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pivots {
    pub(super) main: Option<f64>,
    pub(super) main_index: Option<f64>,
    pub(super) corr: Option<f64>,
    pub(super) corr_index: Option<f64>,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) swing: [Option<Level>; 2],
    pub(super) equal: Vec<IctLine>,
    pub(super) eq_prev: [Option<(f64, usize)>; 2],
    pub(super) periods: [Option<Period>; 3],
    pub(super) htf: Vec<(&'static str, Level)>,
    pub(super) sessions: [Session; 3],
    pub(super) midnight: Vec<IctLine>,
    pub(super) midnight_stamp: i64,
    pub(super) nwog: Vec<(IctLine, i64)>,
    pub(super) nwog_stamp: i64,
    pub(super) zones: Vec<Zone>,
    pub(super) smt: Vec<IctLine>,
    pub(super) smt_prev: [Option<SmtPivot>; 2],
    pub(super) pivots: [Pivots; 2],
    pub(super) emas: [Option<f64>; 4],
    pub(super) ema_points: [Vec<(f64, f64)>; 4],
}

/// The ICT engine: one module's settings run over a chart's candles.
pub struct Engine<'a> {
    pub(super) p: &'a Params,
    pub(super) market: &'a Market,
}

impl<'a> Engine<'a> {
    /// An engine for these settings and this chart.
    pub fn new(p: &'a Params, market: &'a Market) -> Self {
        Self { p, market }
    }

    pub(super) fn n(&self, key: &str) -> f64 {
        self.p.number(key)
    }

    pub(super) fn s(&self, key: &str) -> String {
        self.p.word(key)
    }

    pub(super) fn b(&self, key: &str) -> bool {
        self.p.flag(key)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn line(
        &self,
        id: String,
        index: f64,
        price: f64,
        extend: f64,
        keys: [&str; 7],
    ) -> IctLine {
        let [color, style, width, text, text_color, size, offset] = keys;
        IctLine {
            id,
            style_key: None,
            x1: index,
            x2: index + extend,
            y1: price,
            y2: price,
            color: self.s(color),
            width: self.n(width),
            style: self.s(style),
            text: self.s(text),
            text_color: self.s(text_color),
            text_size: self.s(size),
            offset: self.n(offset),
            text_x: None,
            text_y: None,
            text_back: None,
        }
    }

    pub(super) fn advance(level: &mut Level, bar: &Candle, at: usize, extend: f64) {
        if level.swept {
            return;
        }
        let beyond = if level.high {
            bar.high > level.line.y1
        } else {
            bar.low < level.line.y1
        };
        if beyond {
            level.swept = true;
            level.line.x2 = at as f64;
        } else {
            level.line.x2 = at as f64 + extend;
        }
    }

    /// Everything the engine draws over these closed candles.
    pub fn run(&self, bars: &[Candle]) -> IctScene {
        let mut state = State::default();
        self.seed(&mut state, bars);
        for at in 0..bars.len() {
            self.step(&mut state, bars, at);
        }
        self.scene(&mut state, bars.len().saturating_sub(1))
    }

    /// Minutes before the chart's first candle give the previous day, week and month, and the
    /// midnight open and weekend gaps that are still shown.
    fn seed(&self, state: &mut State, bars: &[Candle]) {
        let (Some(first), Some(last)) = (bars.first(), bars.last()) else {
            return;
        };
        let minutes = &self.market.side.minutes;
        let end = lower_bound(minutes, first.time.value().div_euclid(60) * 60);
        let cutoff = last.time.value() as f64 - self.n("nwogHistoryDays") * DAY as f64;
        let size = if self.market.session_open % 15 == 0 {
            900
        } else {
            60
        };
        let intraday = (60..DAY).contains(&self.market.seconds);
        let mut batch: Option<Candle> = None;
        for j in 0..end {
            let minute = minutes[j];
            let time = minute.time.value();
            let bucket = time.div_euclid(size) * size;
            match &mut batch {
                Some(open) if open.time.value() == bucket => {
                    open.high = open.high.max(minute.high);
                    open.low = open.low.min(minute.low);
                    open.close = minute.close;
                }
                _ => {
                    if let Some(done) = batch {
                        self.periods(state, &done, 0);
                    }
                    let mut fresh = minute;
                    if let Some(start) = zt_core::market::UtcSeconds::new(bucket) {
                        fresh.time = start;
                    }
                    batch = Some(fresh);
                }
            }
            if intraday && self.b("showNWOG") && time as f64 >= cutoff && j > 0 {
                self.weekend_gap(state, &minutes[j - 1], &minute, 0);
            }
            let midnight = time % 3600 == 0
                && [4, 5].contains(&utc_hour(time))
                && clock(time, "America/New_York").1 == 0;
            if intraday && self.b("showMidnightOpen") && midnight {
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
                state.midnight =
                    vec![self.line(format!("mo:{time}"), 0.0, minute.open, extend, keys)];
                state.midnight_stamp = time;
            }
        }
        if let Some(done) = batch {
            self.periods(state, &done, 0);
        }
    }

    fn step(&self, state: &mut State, bars: &[Candle], at: usize) {
        let bar = &bars[at];
        for (side, high) in [(0, true), (1, false)] {
            let name = if high { "bsl" } else { "ssl" };
            let lookback = self.n("liqPivotLookback") as usize;
            let value = confirmed_pivot(bars, at, lookback, high);
            if let Some(value) = value.filter(|_| self.b("showSwingLines")) {
                let keys = [
                    &format!("{name}Color")[..],
                    "swingLineStyleOpt",
                    "swingLineWidth",
                    &format!("{name}Text"),
                    &format!("{name}TextColor"),
                    &format!("{name}TextSizeOpt"),
                    &format!("{name}OffsetTicks"),
                ];
                let line = self.line(name.into(), (at - lookback) as f64, value, 0.0, keys);
                state.swing[side] = Some(Level {
                    line,
                    high,
                    swept: false,
                });
            }
            if let Some(swing) = &mut state.swing[side] {
                Self::advance(swing, bar, at, self.n("liqExtendBars"));
                if swing.swept && self.b("deleteSweptSwing") {
                    state.swing[side] = None;
                }
            }
            if self.b("showEqhl") {
                let lookback = self.n("eqLookback") as usize;
                let key = if high { "eqh" } else { "eql" };
                if let Some(value) = confirmed_pivot(bars, at, lookback, high) {
                    let prev = state.eq_prev[side];
                    let near = self.n("eqThreshold") * self.market.tick;
                    if let Some((before, index)) = prev.filter(|one| (value - one.0).abs() <= near)
                    {
                        let keys = [
                            &format!("{key}Color")[..],
                            "eqLineStyleOpt",
                            "eqLineWidth",
                            &format!("{key}Text"),
                            &format!("{key}TextColor"),
                            "eqTextSizeOpt",
                            &format!("{key}OffsetTicks"),
                        ];
                        let id = format!("{key}:{at}");
                        let mut line =
                            self.line(id, index as f64, (value + before) / 2.0, 0.0, keys);
                        line.x2 = at as f64 + 10.0;
                        state.equal.push(line);
                        if state.equal.len() > 15 {
                            state.equal.remove(0);
                        }
                    }
                    state.eq_prev[side] = Some((value, at - lookback));
                }
            }
        }
        self.periods(state, bar, at);
        self.sessions(state, bars, at);
        self.opens(state, bars, at);
        self.imbalances(state, bars, at);
        self.smt(state, bars, at);
        for k in 0..4 {
            let alpha = 2.0 / (self.n(&format!("lenEMA{}", k + 1)) + 1.0);
            let next = match state.emas[k] {
                None => bar.close,
                Some(before) => alpha * bar.close + (1.0 - alpha) * before,
            };
            state.emas[k] = Some(next);
            if self.b(&format!("showEMA{}", k + 1)) {
                state.ema_points[k].push((at as f64, next));
            }
        }
    }
}

/// The bias of one interval for the multi-timeframe table.
pub fn bias(bars: &[Candle]) -> (&'static str, i32) {
    let Some(last) = bars.last().filter(|_| bars.len() >= 16) else {
        return ("No data", 0);
    };
    let previous = &bars[bars.len() - 16..bars.len() - 1];
    let high = previous.iter().map(|one| one.high).fold(f64::MIN, f64::max);
    let low = previous.iter().map(|one| one.low).fold(f64::MAX, f64::min);
    if last.low < low && last.close >= low {
        return ("SSL Swept", 1);
    }
    if last.high > high && last.close <= high {
        return ("BSL Swept", -1);
    }
    let mut ema = bars[0].close;
    for one in &bars[1..] {
        ema = 2.0 / 21.0 * one.close + 19.0 / 21.0 * ema;
    }
    match last.close.partial_cmp(&ema) {
        Some(std::cmp::Ordering::Greater) => ("Bull Flow", 1),
        Some(std::cmp::Ordering::Less) => ("Bear Flow", -1),
        _ => ("Balanced", 0),
    }
}
