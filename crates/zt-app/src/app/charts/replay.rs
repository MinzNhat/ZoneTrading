//! Bar replay across the window, as the old terminal did it. One cursor in time leads every
//! chart that joins through its pane header. A step is the
//! next bar of the leading chart, a tick or a fixed span; spans and ticks show the bar under
//! the cursor forming from one-minute candles. A chosen date or a random start reads candles
//! around it from Core, so the replay is not bound to what the charts had loaded.
use crate::app::{App, BottomTab};
use crate::features::{
    chart::CandleChart,
    replay::{ReplayAction, ReplayBarWidgetRefExt},
};
use crate::i18n::Message;
use makepad_widgets::*;
use zt_core::market::symbols::short_name;
use zt_core::market::Candle;
use zt_core::market::Timeframe;
use zt_core::trading::replay_steps::random_start;
use zt_core::trading::replay_steps::snap;
use zt_core::trading::replay_steps::ReplayStep;
use zt_core::trading::replay_steps::FINE_SECONDS;
use zt_ui::components::{Icon, NoticeTone, ZtButtonWidgetRefExt};

/// Bars read before a chosen start, so there is a past to see.
const BARS_BEFORE: i64 = 1_000;
/// Bars read after it, to replay.
const BARS_AFTER: i64 = 2_000;
/// One-minute candles read at once: a little more than two days.
const FINE_PAGE: i64 = 3_000;
/// More one-minute candles are read when the cursor comes this close to their end.
const FINE_LEAD: i64 = 600 * FINE_SECONDS;
/// One-minute candles kept for a symbol, the newest.
const FINE_KEPT: usize = 30_000;

#[derive(Clone, Debug)]
enum Wait {
    /// Bars of a chart around a moment.
    Bars(usize, i64, String, Timeframe),
    /// One-minute candles of a symbol.
    Fine(String),
}

struct Fine {
    symbol: String,
    candles: Vec<Candle>,
    /// What was asked so far, in seconds.
    asked: (i64, i64),
}

#[derive(Default)]
pub(in crate::app) struct ReplayRun {
    /// The chart the replay started on, which leads its steps.
    pub(in crate::app) lead: Option<usize>,
    /// The charts that follow, the lead among them.
    pub(in crate::app) places: Vec<usize>,
    pub(in crate::app) joined: Vec<usize>,
    pub(in crate::app) picking: bool,
    /// Charts showing candles read for the replay instead of their live ones.
    historic: Vec<usize>,
    fine: Vec<Fine>,
    waiting: Vec<(u32, Wait)>,
    next_tag: u32,
    step: ReplayStep,
    /// The cursor, once there is one.
    pub(in crate::app) until: Option<i64>,
}

impl ReplayRun {
    fn picked(&mut self, place: usize) {
        if self.until.is_some() {
            if let Some(previous) = self.lead {
                if !self.joined.contains(&previous) {
                    self.joined.push(previous);
                }
            }
        }
        self.lead = Some(place);
    }

    fn tag(&mut self, wait: Wait) -> u32 {
        self.next_tag = self.next_tag.wrapping_add(1);
        self.waiting.push((self.next_tag, wait));
        self.next_tag
    }

    fn fine_of(&self, symbol: &str) -> Option<&[Candle]> {
        let fine = self.fine.iter().find(|one| one.symbol == symbol)?;
        Some(fine.candles.as_slice())
    }

    /// Whether charts show their bars forming.
    fn wants_fine(&self) -> bool {
        self.step.is_fine() || self.places.len() > 1
    }
}

/// Candles of two pages, by time, without repeats.
fn merged(mut kept: Vec<Candle>, came: Vec<Candle>) -> Vec<Candle> {
    kept.extend(came);
    kept.sort_by_key(|one| one.time.value());
    kept.dedup_by_key(|one| one.time.value());
    if kept.len() > FINE_KEPT {
        kept.drain(..kept.len() - FINE_KEPT);
    }
    kept
}

impl App {
    /// The charts on screen, with their symbol and timeframe.
    fn replay_charts(&self, cx: &mut Cx) -> Vec<(usize, String, Timeframe)> {
        self.charts(cx)
            .iter()
            .enumerate()
            .map(|(place, chart)| {
                (
                    place,
                    self.market.symbol(place).to_string(),
                    chart.timeframe,
                )
            })
            .collect()
    }

    fn chart_of(&self, cx: &mut Cx, place: usize) -> Option<(String, Timeframe)> {
        let charts = self.replay_charts(cx);
        let found = charts.into_iter().find(|(at, ..)| *at == place)?;
        Some((found.1, found.2))
    }

    pub(in crate::app) fn handle_replay(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.ui.zt_button(cx, ids!(replay_open)).clicked(actions) {
            match self.replay.lead {
                Some(_) => self.end_replay(cx),
                None => {
                    self.panels.bottom_open = true;
                    self.panels.bottom_tab = BottomTab::Replay;
                    self.start_replay(cx);
                }
            }
            self.refresh_replay(cx);
        }
        let bar = self.ui.replay_bar(cx, ids!(replay_bar));
        self.replay.step = bar.step();
        for action in bar.actions(actions) {
            self.replay_action(cx, action);
            self.refresh_replay(cx);
        }
    }

    fn replay_action(&mut self, cx: &mut Cx, action: ReplayAction) {
        let starts = matches!(
            action,
            ReplayAction::Pick | ReplayAction::Random(_) | ReplayAction::Start(_)
        );
        if self.replay.lead.is_none() && starts {
            self.start_replay(cx);
        }
        let Some(lead) = self.replay.lead else {
            return;
        };
        match action {
            ReplayAction::Exit => self.end_replay(cx),
            ReplayAction::Pick => {
                self.replay_picking(cx, true);
            }
            ReplayAction::Random(years) => {
                let now = Cx::time_now() as i64;
                let seed = (Cx::time_now().fract() * 1e9) as u64 ^ now as u64;
                self.replay_from(cx, random_start(now, years, seed));
            }
            ReplayAction::Start(start) => self.replay_from(cx, start),
            ReplayAction::Back => self.replay_move(cx, false),
            ReplayAction::Next => self.replay_move(cx, true),
            ReplayAction::Reset => {
                let mut until = None;
                self.with_chart(cx, lead, |cx, chart| {
                    chart.replay_reset(cx);
                    until = chart.replay_until();
                });
                if let Some(until) = until {
                    self.replay_apply(cx, until);
                }
            }
            ReplayAction::Step(step) => {
                self.replay.step = step;
                if let Some(until) = self.replay.until {
                    self.replay_apply(cx, until);
                }
            }
            ReplayAction::None => {}
        }
    }

    /// The active chart leads; it waits for a bar to be chosen.
    fn start_replay(&mut self, cx: &mut Cx) {
        if !self.trading.start_replay(cx) {
            return;
        }
        let place = self.place(cx);
        self.replay = super::replay::ReplayRun {
            lead: Some(place),
            step: self.replay.step,
            joined: self.replay.joined.clone(),
            next_tag: self.replay.next_tag,
            ..Default::default()
        };
        self.replay_follow(cx);
        self.replay_picking(cx, true);
        self.refresh_panes(cx);
    }

    fn replay_picking(&mut self, cx: &mut Cx, on: bool) {
        self.replay.picking = on;
        for (place, ..) in self.replay_charts(cx) {
            self.with_chart(cx, place, |cx, chart| chart.set_picking(cx, on));
        }
    }

    /// A chart's own replay button: it starts the replay from that chart, joins it or
    /// leaves it. The lead leaving hands the lead to another chart that follows; the last
    /// chart leaving ends the replay.
    pub(in crate::app) fn replay_join(&mut self, cx: &mut Cx, place: usize) {
        let Some(lead) = self.replay.lead else {
            self.activate(cx, place);
            self.panels.bottom_open = true;
            self.panels.bottom_tab = BottomTab::Replay;
            self.start_replay(cx);
            self.refresh_replay(cx);
            return;
        };
        if lead == place {
            let next = self.replay.places.iter().copied().find(|one| *one != place);
            let Some(next) = next else {
                self.end_replay(cx);
                self.refresh_replay(cx);
                return;
            };
            self.replay.lead = Some(next);
            self.replay
                .joined
                .retain(|one| *one != place && *one != next);
            self.with_chart(cx, place, |cx, chart| chart.set_picking(cx, false));
            self.activate(cx, next);
        } else if self.replay.joined.contains(&place) {
            self.replay.joined.retain(|one| *one != place);
            self.with_chart(cx, place, |cx, chart| chart.set_picking(cx, false));
        } else {
            self.replay.joined.push(place);
            if self.replay.picking {
                self.with_chart(cx, place, |cx, chart| chart.set_picking(cx, true));
            }
        }
        self.replay_follow(cx);
        if let Some(until) = self.replay.until {
            self.replay_apply(cx, until);
        }
        self.refresh_panes(cx);
        self.refresh_replay(cx);
    }

    /// The lead and explicitly joined panes follow. Departing panes show live data again.
    fn replay_follow(&mut self, cx: &mut Cx) {
        let Some(lead) = self.replay.lead else {
            return;
        };
        let wanted: Vec<usize> = self
            .replay_charts(cx)
            .into_iter()
            .map(|one| one.0)
            .filter(|place| *place == lead || self.replay.joined.contains(place))
            .collect();
        let left: Vec<usize> = self
            .replay
            .places
            .iter()
            .copied()
            .filter(|one| !wanted.contains(one))
            .collect();
        let mut reload = false;
        for place in left {
            self.replay
                .waiting
                .retain(|(_, wait)| !matches!(wait, Wait::Bars(at, ..) if *at == place));
            self.with_chart(cx, place, |cx, chart| chart.stop_replay(cx));
            reload |= self.replay.historic.contains(&place);
            self.replay.historic.retain(|one| *one != place);
        }
        self.replay.places = wanted;
        if reload {
            self.market.reload(cx);
        }
    }

    fn end_replay(&mut self, cx: &mut Cx) {
        self.replay_picking(cx, false);
        let run = std::mem::take(&mut self.replay);
        self.replay.step = run.step;
        self.replay.next_tag = run.next_tag;
        self.replay.joined = run.joined;
        for place in run.places {
            self.with_chart(cx, place, |cx, chart| {
                chart.set_picking(cx, false);
                chart.stop_replay(cx);
            });
        }
        if !run.historic.is_empty() {
            self.market.reload(cx);
        }
        self.trading.end_replay(cx, self.auth.bearer());
        self.refresh_panes(cx);
        self.ui.replay_bar(cx, ids!(replay_bar)).stop_playing(cx);
    }

    /// The lead chart's bar was chosen.
    pub(in crate::app) fn replay_picked(&mut self, cx: &mut Cx, place: usize, close: i64) {
        if self.replay.lead.is_some() {
            self.replay.picked(place);
            self.replay_picking(cx, false);
            self.replay_follow(cx);
            self.activate(cx, place);
            self.replay_apply(cx, close);
            self.refresh_panes(cx);
        }
        self.refresh_replay(cx);
    }

    /// Reads every following chart around `start`, then replays from there.
    fn replay_from(&mut self, cx: &mut Cx, start: i64) {
        self.replay_picking(cx, false);
        let start = start - start.rem_euclid(FINE_SECONDS);
        self.replay.until = Some(start);
        self.trading.replay_quotes(start, Vec::new());
        self.replay.fine.clear();
        let places = self.replay.places.clone();
        for place in places {
            self.with_chart(cx, place, |cx, chart| chart.set_picking(cx, false));
            self.replay_bars(cx, place, start);
        }
        self.replay_fine(cx, start);
        self.notify(cx, self.locale.text(Message::ReplayLoading));
    }

    fn replay_bars(&mut self, cx: &mut Cx, place: usize, until: i64) {
        let waiting = |wait: &Wait| matches!(wait, Wait::Bars(at, ..) if *at == place);
        self.replay.waiting.retain(|(_, wait)| !waiting(wait));
        let Some((symbol, timeframe)) = self.chart_of(cx, place) else {
            return;
        };
        let span = timeframe.seconds();
        let tag = self
            .replay
            .tag(Wait::Bars(place, until, symbol.clone(), timeframe));
        let range = (until - span * BARS_BEFORE, until + span * BARS_AFTER);
        let limit = (BARS_BEFORE + BARS_AFTER + 10) as usize;
        self.market
            .ask_replay(cx, tag, (&symbol, timeframe), range, limit);
    }

    /// One-minute candles of every following symbol, when bars form from them.
    fn replay_fine(&mut self, cx: &mut Cx, until: i64) {
        if !self.replay.wants_fine() || until > Cx::time_now() as i64 {
            return;
        }
        let symbols: Vec<String> = self
            .replay_charts(cx)
            .into_iter()
            .filter(|one| self.replay.places.contains(&one.0))
            .map(|one| one.1)
            .collect();
        for symbol in symbols {
            let waiting = self
                .replay
                .waiting
                .iter()
                .any(|(_, wait)| matches!(wait, Wait::Fine(one) if *one == symbol));
            let asked = self
                .replay
                .fine
                .iter()
                .find(|one| one.symbol == symbol)
                .map(|one| one.asked);
            let covered = asked.is_some_and(|(from, to)| {
                until >= from && (until + FINE_LEAD <= to || to > Cx::time_now() as i64)
            });
            if waiting || covered {
                continue;
            }
            let from = match asked {
                Some((from, to)) if until >= from && until <= to => to,
                _ => until - 60 * FINE_SECONDS,
            };
            let to = from + FINE_PAGE * FINE_SECONDS;
            match self.replay.fine.iter_mut().find(|one| one.symbol == symbol) {
                Some(fine) if until >= fine.asked.0 && until <= fine.asked.1 => fine.asked.1 = to,
                Some(fine) => {
                    fine.candles.clear();
                    fine.asked = (from, to);
                }
                None => self.replay.fine.push(Fine {
                    symbol: symbol.clone(),
                    candles: Vec::new(),
                    asked: (from, to),
                }),
            }
            let tag = self.replay.tag(Wait::Fine(symbol.clone()));
            let minute = Timeframe::all().find(|one| one.seconds() == FINE_SECONDS);
            if let Some(minute) = minute {
                let limit = (FINE_PAGE + 10) as usize;
                self.market
                    .ask_replay(cx, tag, (&symbol, minute), (from, to), limit);
            }
        }
    }

    /// Every following chart shows the market as it stood at `until`.
    fn replay_apply(&mut self, cx: &mut Cx, until: i64) {
        self.replay.until = Some(until);
        let charts = self.replay_charts(cx);
        let fine_wanted = self.replay.wants_fine();
        for (place, symbol, timeframe) in charts {
            if !self.replay.places.contains(&place) {
                continue;
            }
            let loading = self
                .replay
                .waiting
                .iter()
                .any(|(_, wait)| matches!(wait, Wait::Bars(at, ..) if *at == place));
            if loading {
                continue;
            }
            let fine = self.replay.fine_of(&symbol).filter(|_| fine_wanted);
            let fine = fine.map(<[Candle]>::to_vec);
            let mut first = None;
            self.with_chart(cx, place, |cx, chart| {
                first = chart.candles().first().map(|one| one.time.value());
                chart.replay_to_fine(cx, until, fine.as_deref());
            });
            // A chart that does not reach back so far reads its own past.
            let reaches = first.is_some_and(|first| first + timeframe.seconds() * 50 <= until);
            if !reaches && first.is_some() {
                self.replay_bars(cx, place, until);
            }
        }
        self.replay_fine(cx, until);
        self.replay_quotes(cx, until);
    }

    fn replay_quotes(&mut self, cx: &mut Cx, until: i64) {
        use zt_core::trading::order_planning::Spec;
        use zt_core::trading::replay_trading::Quote;
        let mut quotes = Vec::new();
        for (place, symbol, timeframe) in self.replay_charts(cx) {
            if !self.replay.places.contains(&place) {
                continue;
            }
            let Some(spec) = self.instrument(&symbol).and_then(Spec::of) else {
                continue;
            };
            if self
                .replay
                .waiting
                .iter()
                .any(|(_, wait)| matches!(wait, Wait::Bars(at, ..) if *at == place))
            {
                continue;
            }
            self.with_chart(cx, place, |_, chart| {
                if chart.replay_until() != Some(until) || chart.is_picking() {
                    return;
                }
                let (Some((bid, ask)), _) = chart.quote() else {
                    return;
                };
                let spread = (ask - bid).max(0.0);
                for candle in chart.candles() {
                    let at = candle.time.value() + timeframe.seconds();
                    if at <= until {
                        quotes.push((
                            at,
                            Quote {
                                symbol: symbol.clone(),
                                bid: candle.close,
                                ask: candle.close + spread,
                                spec,
                            },
                        ));
                    }
                }
                quotes.push((
                    until,
                    Quote {
                        symbol: symbol.clone(),
                        bid,
                        ask,
                        spec,
                    },
                ));
            });
        }
        self.trading.replay_quotes(until, quotes);
    }

    /// One step forward or back.
    pub(in crate::app) fn replay_move(&mut self, cx: &mut Cx, forward: bool) {
        let Some(lead) = self.replay.lead else {
            return;
        };
        let step = self.replay.step;
        let Some(span) = step.seconds() else {
            let mut until = None;
            let mut ended = false;
            self.with_chart(cx, lead, |cx, chart| {
                match forward {
                    true => ended = !chart.replay_step(cx),
                    false => chart.replay_back(cx),
                }
                until = chart.replay_until();
            });
            if ended {
                self.ui.replay_bar(cx, ids!(replay_bar)).stop_playing(cx);
            }
            if let Some(until) = until {
                self.replay_apply(cx, until);
            }
            return;
        };
        let Some(until) = self.replay.until else {
            return;
        };
        let next = match forward {
            true => snap(until, step) + span,
            false => snap(until - 1, step).min(until - span),
        };
        let mut left = None;
        self.with_chart(cx, lead, |_, chart| left = chart.replay_next());
        // Nothing is left to show after the lead's last bar, nor after now.
        let beyond = next > Cx::time_now() as i64 || (left.is_none() && next > until);
        if forward && beyond {
            self.ui.replay_bar(cx, ids!(replay_bar)).stop_playing(cx);
            return;
        }
        self.replay_apply(cx, next);
    }

    /// Replay pages that came: bars go to their chart, one-minute candles to the store.
    pub(in crate::app) fn handle_replayed(&mut self, cx: &mut Cx) {
        let came = self.market.take_replayed();
        if came.is_empty() {
            return;
        }
        for (tag, candles) in came {
            let Some(at) = self.replay.waiting.iter().position(|(one, _)| *one == tag) else {
                continue;
            };
            let (_, wait) = self.replay.waiting.swap_remove(at);
            match wait {
                Wait::Fine(symbol) => {
                    let Some(fine) = self.replay.fine.iter_mut().find(|one| one.symbol == symbol)
                    else {
                        continue;
                    };
                    let kept = std::mem::take(&mut fine.candles);
                    fine.candles = merged(kept, candles.unwrap_or_default());
                    if let Some(until) = self.replay.until {
                        self.replay_apply(cx, until);
                    }
                }
                Wait::Bars(place, until, symbol, timeframe) => {
                    if !self.replay.places.contains(&place) {
                        continue;
                    }
                    if self.chart_of(cx, place) != Some((symbol.clone(), timeframe)) {
                        self.replay_bars(cx, place, self.replay.until.unwrap_or(until));
                        continue;
                    }
                    let until = self.replay.until.unwrap_or(until);
                    let Some(candles) = candles else {
                        // The request itself failed: the chart would stay empty without a word.
                        let title = self.locale.text(Message::ReplayLoadFailed);
                        let body = self.locale.text(Message::ReplayLoadFailedHint);
                        self.notify_error(cx, title, body);
                        continue;
                    };
                    // Nothing before the start: the chart would be black.
                    if !candles.iter().any(|one| one.time.value() <= until) {
                        let title = self.locale.text(Message::ReplayNoHistory);
                        let body = self.locale.text(Message::ReplayNoHistoryHint);
                        let body = body.replace("{symbol}", short_name(&symbol));
                        self.notify_as(cx, NoticeTone::Warning, title, &body);
                        continue;
                    }
                    self.with_chart(cx, place, |cx, chart| {
                        chart.replay_history(cx, timeframe, candles, until);
                    });
                    if !self.replay.historic.contains(&place) {
                        self.replay.historic.push(place);
                    }
                    self.replay_apply(cx, until);
                }
            }
        }
        self.refresh_replay(cx);
    }

    /// Live candles of a chart that shows read ones: they wait until the replay ends, and a
    /// chart that changed reads its past again.
    pub(in crate::app) fn replay_keeps(
        &mut self,
        cx: &mut Cx,
        place: usize,
        replaced: bool,
    ) -> bool {
        if !self.replay.historic.contains(&place) {
            return false;
        }
        if replaced {
            if let Some(until) = self.replay.until {
                self.replay_bars(cx, place, until);
            }
        }
        true
    }

    pub(in crate::app) fn refresh_replay(&mut self, cx: &mut Cx) {
        let mut until = None;
        if let Some(lead) = self.replay.lead {
            self.with_chart(cx, lead, |_, chart: &mut CandleChart| {
                until = chart.replay_until();
            });
        }
        let until = self.replay.until.or(until);
        let on = self.replay.lead.is_some();
        let bar = self.ui.replay_bar(cx, ids!(replay_bar));
        let shown = self.panels.bottom_open && self.panels.bottom_tab == BottomTab::Replay;
        bar.show(
            cx,
            shown,
            until.filter(|_| on),
            self.replay.picking,
            self.locale,
        );
        let toggle = self.ui.zt_button(cx, ids!(bottom_toggle));
        let (icon, tip) = match self.panels.bottom_open {
            true => (Icon::ChevronDown, Message::BottomHide),
            false => (Icon::ChevronUp, Message::BottomShow),
        };
        toggle.update(cx, |button| button.icon = icon);
        toggle.set_tooltip(cx, self.locale.text(tip));
        let pine = self.ui.zt_button(cx, ids!(pine_open));
        pine.set_tooltip(cx, self.locale.text(Message::PineEditor));
        let open = self.ui.zt_button(cx, ids!(replay_open));
        open.set_active(cx, on);
        let narrow = self.is_narrow(cx);
        // A line before Replay on wider screens; a phone keeps its four buttons together.
        self.ui
            .widget(cx, ids!(replay_line))
            .set_visible(cx, !narrow);
        open.set_text(
            cx,
            if narrow {
                ""
            } else {
                self.locale.text(Message::Replay)
            },
        );
        open.update(cx, |b| {
            b.padding_x = if narrow { 0.0 } else { 7.0 };
            b.icon_size = 15.0;
            b.icon_stroke = 1.7;
            // Square on a phone: no gap for the missing text.
            b.gap = if narrow { 0.0 } else { 5.0 };
            if narrow {
                b.set_width(28.0);
            } else {
                b.set_fit(true);
            }
        });
        let tip = match on {
            true => Message::ReplayExitTip,
            false => Message::ReplayOpen,
        };
        open.set_tooltip(cx, self.locale.text(tip));
        self.refresh_trading(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::ReplayRun;

    #[test]
    fn first_pick_on_another_pane_does_not_join_the_placeholder_lead() {
        let mut run = ReplayRun {
            lead: Some(0),
            joined: vec![2],
            ..Default::default()
        };
        run.picked(1);
        assert_eq!(run.lead, Some(1));
        assert_eq!(run.joined, vec![2]);
    }

    #[test]
    fn previously_picked_panes_keep_following_a_new_lead() {
        let mut run = ReplayRun {
            lead: Some(0),
            until: Some(1000),
            ..Default::default()
        };
        run.picked(1);
        run.picked(2);
        run.picked(0);
        assert_eq!(run.lead, Some(0));
        assert_eq!(run.joined, vec![0, 1, 2]);
    }
}
