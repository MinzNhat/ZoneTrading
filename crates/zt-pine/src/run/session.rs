//! A script kept running across ticks, as TradingView runs one: the closed bars run once,
//! and each new price runs only the forming bar again, on a copy that is then dropped.
use super::eval::Run;
use super::frame::{self, Frame};
use crate::{Context, Feed, Output, Problem, Script};
use serde_json::{Map, Value as Json};
use std::rc::Rc;
use zt_core::market::Candle;

/// A compiled script kept with its last run, so a new price reruns only the forming bar.
pub struct Session {
    script: Script,
    saved: Rc<Map<String, Json>>,
    symbol: Rc<str>,
    period: Rc<str>,
    tick: f64,
    /// Candles of other symbols and intervals the script reads.
    feeds: Rc<[Feed]>,
    /// The script after every bar but the last of `candles`, and those candles.
    base: Option<(Run, Rc<[Candle]>)>,
    /// `indicator(timeframe = …)` higher than the chart's: the session that runs on it.
    higher: Option<(Frame, Box<Session>)>,
}

/// How new candles relate to the ones the session ran on.
enum Change {
    /// Only the last bar moved.
    Tick,
    /// The last bar closed and one more opened.
    NewBar,
    /// Anything else: older bars changed, came or went.
    Other,
}

impl Session {
    /// A session for this script, its saved inputs and the chart it runs on; nothing has run yet.
    pub fn new(script: Script, saved: Map<String, Json>, context: Context<'_>) -> Self {
        Self {
            script,
            saved: Rc::new(saved),
            symbol: Rc::from(context.symbol),
            period: Rc::from(context.period),
            tick: context.tick,
            feeds: Rc::from(Vec::new()),
            base: None,
            higher: None,
        }
    }

    /// Hands over the candles of other symbols and intervals: the ticker as the script names
    /// it (see [`Output::wants`]), the seconds of one candle, and the candles. A feed that
    /// came or went runs the script again from the start; newer candles of the same feeds
    /// only reach the bars run from now on, as in TradingView's real time.
    pub fn set_feeds(&mut self, feeds: &[(String, i64, Vec<Candle>)]) {
        if let Some((_, higher)) = self.higher.as_mut() {
            higher.set_feeds(feeds);
        }
        let same_keys = feeds.len() == self.feeds.len()
            && feeds
                .iter()
                .zip(self.feeds.iter())
                .all(|(new, old)| new.0 == old.ticker && new.1 == old.seconds);
        let same_candles = same_keys
            && feeds
                .iter()
                .zip(self.feeds.iter())
                .all(|(new, old)| new.2.as_slice() == &*old.candles);
        if same_candles {
            return;
        }
        let made: Vec<Feed> = feeds
            .iter()
            .map(|(ticker, seconds, candles)| Feed {
                ticker: ticker.clone(),
                seconds: *seconds,
                candles: Rc::from(candles.as_slice()),
            })
            .collect();
        self.feeds = Rc::from(made);
        match (same_keys, self.base.as_mut()) {
            (true, Some((run, _))) => {
                run.feeds = self.feeds.clone();
                run.security_cache.clear();
            }
            _ => self.base = None,
        }
    }

    /// The script's outputs over these candles, running as few bars as it can.
    pub fn update(&mut self, candles: &[Candle]) -> Result<Output, Problem> {
        if let Some((frame, higher)) = self.higher.as_mut() {
            let history = self
                .feeds
                .iter()
                .find(|one| one.ticker.is_empty() && one.seconds == frame.seconds)
                .map(|one| one.candles.clone());
            let mapping = frame::map(candles, frame, &self.period, history.as_deref());
            let mut out = mapping.remap(higher.update(&mapping.candles)?);
            if !out.wants.contains(&(String::new(), frame.seconds)) {
                out.wants.push((String::new(), frame.seconds));
            }
            out.notes = self.script.notes.clone();
            return Ok(out);
        }
        let out = self.update_here(candles)?;
        match frame::frame_of(&out.declaration, &self.period) {
            Some(frame) => {
                let context = Context {
                    symbol: &self.symbol,
                    period: &frame.period,
                    tick: self.tick,
                };
                let mut higher = Session::new(self.script.clone(), (*self.saved).clone(), context);
                higher.feeds = self.feeds.clone();
                self.higher = Some((frame, Box::new(higher)));
                self.base = None;
                self.update(candles)
            }
            None => Ok(Output {
                notes: self.script.notes.clone(),
                ..out
            }),
        }
    }

    fn update_here(&mut self, candles: &[Candle]) -> Result<Output, Problem> {
        let fresh: Rc<[Candle]> = Rc::from(candles);
        let program = self.script.program.as_slice();
        let change = match &self.base {
            Some((_, old)) => change(old, candles),
            None => Change::Other,
        };
        match change {
            Change::Tick => {}
            Change::NewBar => {
                let (run, old) = self.base.as_mut().expect("a base");
                // The bar that was forming is closed now: it runs for good.
                let closed = old.len() - 1;
                run.set_candles(fresh.clone());
                if let Err(problem) = run.step(program, closed) {
                    self.base = None;
                    return Err(problem);
                }
            }
            Change::Other => {
                let mut run = Run::new(
                    fresh.clone(),
                    self.saved.clone(),
                    self.symbol.clone(),
                    self.period.clone(),
                    self.tick,
                );
                run.feeds = self.feeds.clone();
                run.define(program);
                for bar in 0..candles.len().saturating_sub(1) {
                    if let Err(problem) = run.step(program, bar) {
                        self.base = None;
                        return Err(problem);
                    }
                }
                self.base = Some((run, fresh.clone()));
            }
        }
        let (run, old) = self.base.as_mut().expect("a base");
        *old = fresh.clone();
        let mut forming = run.fork();
        forming.set_candles(fresh);
        if let Some(last) = candles.len().checked_sub(1) {
            forming.step(program, last)?;
        }
        Ok(forming.finish())
    }
}

fn change(old: &[Candle], new: &[Candle]) -> Change {
    let Some(closed) = old.len().checked_sub(1) else {
        return Change::Other;
    };
    if new.len() < old.len() || new[..closed] != old[..closed] {
        return Change::Other;
    }
    match new.len() - old.len() {
        0 => Change::Tick,
        // The forming bar may have moved before it closed: only its time must hold.
        1 if new[closed].time == old[closed].time => Change::NewBar,
        _ => Change::Other,
    }
}
