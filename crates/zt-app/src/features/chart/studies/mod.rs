//! The indicators of a chart: lines over the candles, and panes of their own below the times.
use super::{
    paint::{color, Pixels, Style},
    CandleChart, AXIS_TEXT, PRICE_AXIS, TIME_AXIS,
};
use makepad_widgets::*;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, Receiver, Sender};
use zt_application::chart_settings::LineLook;
use zt_core::layout::viewport::PriceScale;
use zt_core::market::Candle;
use zt_pine as pine;
use zt_studies::bounds;
use zt_studies::market::ict::engine::Market as IctMarket;
use zt_studies::market::Scene;
use zt_studies::market::Spot;
use zt_studies::market::Table;
use zt_studies::pine::view as pine_view;
use zt_studies::Indicator;
use zt_studies::Kind;
use zt_studies::Place;
use zt_studies::Plot;
use zt_ui::{
    components::{rect, Icon, Weight},
    tokens::{alpha, rgb, WHITE},
};

/// A pane as tall as in the old app; together they never take more than this part of the chart.
const PANE_HEIGHT: f64 = 140.0;
const MOST: f64 = 0.4;
/// Least room from one value to the next.
const VALUE_GAP: f64 = 22.0;
/// Minimum seconds between live-candle Pine runs. A run then reruns only the forming bar,
/// so this only spares mobile/web CPUs a burst of ticks.
#[cfg(not(target_arch = "wasm32"))]
const PINE_LIVE_THROTTLE_SECS: f64 = 1.0;
#[cfg(target_arch = "wasm32")]
const PINE_LIVE_THROTTLE_SECS: f64 = 1.5;
/// The most bars a Pine script runs over: the newest ones (tighter on single-threaded Web).
#[cfg(not(target_arch = "wasm32"))]
const PINE_MOST_BARS: usize = 20_000;
#[cfg(target_arch = "wasm32")]
const PINE_MOST_BARS: usize = 4_000;
/// Main-thread frame budget for synchronous Pine runs on Web so the UI loop stays responsive.
#[cfg(target_arch = "wasm32")]
const WASM_PINE_BUDGET_SECS: f64 = 0.012;
/// The × of an indicator pane: its side, and its gap to the pane's left and top edges.
const PANE_CLOSE: f64 = 18.0;
const PANE_CLOSE_INSET: f64 = 5.0;

/// A chart narrower than this keeps its candles clear of the indicator legend.
const STUDY_LEGEND_WIDTH: f64 = 560.0;
/// Indicators named under the legend, at most.
const STUDY_LEGEND_LINES: usize = 8;
const STUDY_LEGEND_LINE: f64 = 16.0;

#[derive(Clone)]
struct Study {
    /// The id of the indicator it shows, for the × of its pane.
    id: String,
    place: Place,
    label: String,
    plots: Vec<Plot>,
    scene: Option<Scene>,
    /// Why a Pine script stopped while it ran, to tell once.
    problem: Option<String>,
    /// What a Pine script warned about while it kept running.
    warnings: Vec<pine::Problem>,
    /// Candles of other symbols and intervals a Pine script asked for.
    wants: Vec<(String, i64)>,
    /// What a study in a pane of its own draws over the candles: a strategy's order marks.
    over_candles: Option<Scene>,
}

/// What the closed candles were when a scene was made: how many, the first and the last.
type Closed = (usize, Option<Candle>, Option<Candle>);
/// Key identifying the exact candle series a Pine script was evaluated against.
type PineKey = (usize, Option<i64>, Option<i64>, Option<u64>);
#[cfg(not(target_arch = "wasm32"))]
type PineResult = (u64, Vec<(Indicator, PineKey, Study)>);

/// What the Pine worker is asked to run: these scripts over these bars.
#[cfg(not(target_arch = "wasm32"))]
struct PineJob {
    gen: u64,
    scripts: Vec<Indicator>,
    bars: Vec<Candle>,
    /// Where `bars` start among the chart's candles.
    start: usize,
    market: IctMarket,
    key: PineKey,
}

/// The running scripts, each kept for one indicator on one symbol and interval.
#[derive(Default)]
struct PineSessions {
    all: Vec<(Indicator, String, i64, pine::Session)>,
}

/// The most sessions kept: scripts taken off the chart are dropped oldest first.
const PINE_MOST_SESSIONS: usize = 24;

impl PineSessions {
    /// What one script draws over these bars, run on its session.
    fn study(&mut self, one: &Indicator, bars: &[Candle], market: &IctMarket) -> Study {
        let found = self.all.iter().position(|(same, symbol, seconds, _)| {
            same == one && *symbol == market.symbol && *seconds == market.seconds
        });
        let at = match found {
            Some(at) => at,
            None => match one.pine_session(market) {
                Ok(session) => {
                    if self.all.len() >= PINE_MOST_SESSIONS {
                        self.all.remove(0);
                    }
                    let entry = (one.clone(), market.symbol.clone(), market.seconds, session);
                    self.all.push(entry);
                    self.all.len() - 1
                }
                Err(problem) => return pine_study(one, Err(problem), bars),
            },
        };
        let session = &mut self.all[at].3;
        if market.replay {
            // Replay sees only the other candles that had closed by its cursor.
            let closed: Vec<(String, i64, Vec<Candle>)> = market
                .side
                .pine
                .iter()
                .map(|(ticker, seconds, candles)| {
                    let ended = |c: &&Candle| c.time.value() + seconds <= market.now;
                    (
                        ticker.clone(),
                        *seconds,
                        candles.iter().filter(ended).copied().collect(),
                    )
                })
                .collect();
            session.set_feeds(&closed);
        } else {
            session.set_feeds(&market.side.pine);
        }
        let output = session.update(bars);
        if output.is_err() {
            // A stopped script starts over when it runs again.
            self.all.remove(at);
        }
        pine_study(one, output, bars)
    }
}

/// Runs scripts on its own thread, keeping their sessions between jobs; only the newest
/// waiting job runs.
#[cfg(not(target_arch = "wasm32"))]
fn pine_worker(jobs: Receiver<PineJob>, done: Sender<PineResult>) {
    let mut sessions = PineSessions::default();
    while let Ok(mut job) = jobs.recv() {
        while let Ok(newer) = jobs.try_recv() {
            job = newer;
        }
        let results = job
            .scripts
            .into_iter()
            .map(|one| {
                // A script that trips a bug in the engine stops alone, with a problem to show,
                // instead of taking this thread and every other script's updates with it.
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    sessions.study(&one, &job.bars, &job.market)
                }));
                let mut study = ran.unwrap_or_else(|_| {
                    sessions.all.retain(|(same, ..)| same != &one);
                    let problem = pine::Problem {
                        line: 0,
                        message: "The script stopped on an internal error.".into(),
                    };
                    pine_study(&one, Err(problem), &job.bars)
                });
                shift_study(&mut study, job.start);
                (one, job.key, study)
            })
            .collect();
        if done.send((job.gen, results)).is_err() {
            return;
        }
        SignalToUI::set_ui_signal();
    }
}

fn pine_key(candles: &[Candle]) -> PineKey {
    let first = candles.first().map(|c| c.time.value());
    let last = candles.last().map(|c| c.time.value());
    let close_bits = candles.last().map(|c| c.close.to_bits());
    (candles.len(), first, last, close_bits)
}

fn shift_scene(scene: &mut Scene, delta: f64) {
    for line in &mut scene.lines {
        line.from.bar += delta;
        line.to.bar += delta;
    }
    for word in &mut scene.words {
        word.at.bar += delta;
    }
    for field in &mut scene.fields {
        for spot in &mut field.corners {
            spot.bar += delta;
        }
    }
}

fn shift_study(study: &mut Study, shift: usize) {
    if shift == 0 {
        return;
    }
    if let Some(scene) = &mut study.scene {
        shift_scene(scene, shift as f64);
    }
    if let Some(scene) = &mut study.over_candles {
        shift_scene(scene, shift as f64);
    }
    for plot in &mut study.plots {
        let mut padded = vec![f64::NAN; shift];
        padded.append(&mut plot.values);
        plot.values = padded;
    }
}

#[derive(Default)]
pub struct Studies {
    chosen: Vec<Indicator>,
    /// What they draw for the candles of now; empty until it is counted.
    made: Option<Vec<Study>>,
    /// Scenes are made again only when a candle closes or the settings change.
    scenes: Vec<(Indicator, Closed, Scene)>,
    /// Cached Pine results so panning/zooming/ticks never block the UI thread.
    pine_cache: Vec<(Indicator, PineKey, Study)>,
    /// Candles of other symbols and intervals the scripts asked for, and whether that
    /// changed since the chart last asked.
    pine_wants: Vec<(String, i64)>,
    pine_wants_changed: bool,
    /// Monotonic generation of the latest background Pine job.
    #[cfg(not(target_arch = "wasm32"))]
    pine_gen: u64,
    /// Generation currently running in background, if any.
    #[cfg(not(target_arch = "wasm32"))]
    pine_in_flight: Option<(u64, PineKey)>,
    /// The Pine worker's jobs and answers, once it runs.
    #[cfg(not(target_arch = "wasm32"))]
    pine_worker: Option<(Sender<PineJob>, Receiver<PineResult>)>,
    /// Scripts run here on the web, which has no threads.
    #[cfg(target_arch = "wasm32")]
    pine_sessions: PineSessions,
    /// Where the bars Pine runs on start among the candles: it moves only when the
    /// window grows far past its size, so the sessions keep running.
    pine_start: usize,
    /// Last monotonic timestamp when a live-bar Pine refresh was launched.
    pine_last_live: f64,
    /// Web: where the next frame's scripts start when the last frame ran out of time, so
    /// every script gets its turn even while ticks keep coming.
    #[cfg(target_arch = "wasm32")]
    pine_turn: usize,
    /// User-dragged floating table offsets relative to `self.plot.pos`, keyed by table index.
    pub(super) table_positions: HashMap<usize, Vec2d>,
    /// User-resized floating table `(width, height)`, keyed by table index.
    table_sizes: HashMap<usize, Vec2d>,
    /// Last drawn floating table hit regions: `(idx, header_rect, bell_rect, resize_rect, card_rect)`.
    pub(super) table_hits: Vec<(usize, Rect, Option<Rect>, Rect, Rect)>,
    /// Where each floating table lives: its indicator pane, or the candles.
    pub(super) table_areas: HashMap<usize, Rect>,
    /// Tables folded down to their header, and the fold button of each table as drawn.
    table_folded: std::collections::HashSet<usize>,
    table_folds: Vec<(usize, Rect)>,
    /// Pine table cells with a tooltip, as last drawn.
    pub(super) grid_tips: Vec<(Rect, String)>,
    /// Active table move drag: `(idx, start_mouse, start_offset)`.
    table_drag: Option<(usize, Vec2d, Vec2d)>,
    /// Active table resize drag: `(idx, start_mouse, start_size)`.
    table_resize: Option<(usize, Vec2d, Vec2d)>,
    /// Last header click time & index for double-click corner reset.
    table_last_click: Option<(usize, f64)>,
    /// Volume Watch bell toggle (default off, silent seeding when turned on).
    watch_notify: bool,
    /// Last seen Volume Watch row signature per timeframe (prevents duplicate/stale alerts).
    watch_seen: HashMap<String, String>,
    /// Pending toast notifications emitted by Volume Watch.
    /// Volume Watch's new rows: a title and what it saw.
    pending_notices: Vec<(String, String)>,
    /// Pine scripts that stopped, by indicator id: told once until the reason changes.
    pine_problems: HashMap<String, String>,
    pending_problems: Vec<(String, String)>,
    /// Warnings already told, by indicator id and message: each is told once while the
    /// app runs, however often the script runs again.
    pine_warned: HashSet<(String, String)>,
    pending_warnings: Vec<(String, pine::Problem)>,
    /// The part of the chart's height the panes take, once their top edge was dragged.
    pane_room: Option<f64>,
    /// How tall each pane is against the others, once an edge between two was dragged.
    pane_shares: Vec<f64>,
    /// The values a pane shows, top and bottom, once its axis was dragged; by its place.
    pane_values: HashMap<usize, (f64, f64)>,
    /// The × of each indicator pane as last drawn, and the indicator it removes.
    pub(super) pane_closes: Vec<(Rect, String)>,
    /// The height of the whole chart when it was last laid out.
    pub(super) whole: f64,
}

/// No pane gets smaller than this by dragging.
pub(super) const LEAST_PANE: f64 = 36.0;

impl Studies {
    pub fn take_notices(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.pending_notices)
    }

    /// What the scripts asked for, when it changed since the last call.
    pub fn take_pine_wants(&mut self) -> Option<Vec<(String, i64)>> {
        std::mem::take(&mut self.pine_wants_changed).then(|| self.pine_wants.clone())
    }

    /// What the scripts ask for now.
    pub fn pine_wants(&self) -> &[(String, i64)] {
        &self.pine_wants
    }

    /// Read-only temporary drawings produced by Pine extensions (e.g. `zt.position`).
    pub(super) fn pine_drawings(&self) -> Vec<zt_core::drawings::Drawing> {
        self.made
            .iter()
            .flatten()
            .flat_map(|study| {
                let over = (study.place == Place::Chart)
                    .then_some(study.scene.as_ref())
                    .flatten();
                over.into_iter()
                    .chain(study.over_candles.as_ref())
                    .flat_map(|scene| scene.drawings.iter().cloned())
            })
            .collect()
    }

    /// Compact summary of enabled studies and the last 3 finite values of each plot for AI context.
    pub(super) fn tails_json(&self) -> Vec<serde_json::Value> {
        self.made
            .iter()
            .flatten()
            .map(|study| {
                let plots: Vec<serde_json::Value> = study
                    .plots
                    .iter()
                    .map(|p| {
                        let tail: Vec<f64> = p
                            .values
                            .iter()
                            .rev()
                            .copied()
                            .filter(|v| v.is_finite())
                            .take(3)
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .collect();
                        serde_json::json!({ "name": p.name, "last": tail })
                    })
                    .collect();
                serde_json::json!({
                    "id": study.id,
                    "name": study.label,
                    "plots": plots,
                })
            })
            .collect()
    }

    fn gather_wants(&mut self) {
        let mut wants: Vec<(String, i64)> = Vec::new();
        let asked = self
            .pine_cache
            .iter()
            .filter(|(one, _, _)| self.chosen.contains(one));
        for want in asked.flat_map(|(_, _, study)| &study.wants) {
            if !wants.contains(want) {
                wants.push(want.clone());
            }
        }
        if wants != self.pine_wants {
            self.pine_wants = wants;
            self.pine_wants_changed = true;
        }
    }

    /// Other candles came: the scripts run again with them.
    pub fn renew_pine(&mut self) {
        for slot in &mut self.pine_cache {
            slot.1 = (usize::MAX, None, None, None);
        }
        // A run still going has the old candles: its answer is dropped.
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.pine_gen = self.pine_gen.wrapping_add(1);
            self.pine_in_flight = None;
        }
        self.made = None;
    }

    pub fn take_problems(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.pending_problems)
    }

    /// Warnings not told yet: the study's name and the warning.
    pub fn take_warnings(&mut self) -> Vec<(String, pine::Problem)> {
        std::mem::take(&mut self.pending_warnings)
    }

    /// A script that stopped is told once; a script that runs again may be told again later.
    fn note_problem(&mut self, one: &Indicator, study: &Study) {
        let id = one.id().to_string();
        for warning in &study.warnings {
            if self
                .pine_warned
                .insert((id.clone(), warning.message.clone()))
            {
                self.pending_warnings
                    .push((study.label.clone(), warning.clone()));
            }
        }
        match &study.problem {
            Some(problem) if self.pine_problems.get(&id) != Some(problem) => {
                self.pine_problems.insert(id, problem.clone());
                self.pending_problems
                    .push((study.label.clone(), problem.clone()));
            }
            Some(_) => {}
            None => {
                self.pine_problems.remove(&id);
            }
        }
    }
    pub fn set(&mut self, chosen: Vec<Indicator>) -> bool {
        let other = self.chosen != chosen;
        if other {
            self.chosen = chosen;
            self.pine_cache
                .retain(|(ind, _, _)| self.chosen.contains(ind));
            #[cfg(not(target_arch = "wasm32"))]
            {
                self.pine_gen = self.pine_gen.wrapping_add(1);
                self.pine_in_flight = None;
            }
            self.forget();
        }
        other
    }

    /// Side candles updated (for ICT/MTF studies); keep Pine results cached so Pine never flickers.
    pub fn renew_scenes(&mut self) {
        self.scenes.clear();
        self.made = None;
    }

    /// Shifts cached Pine drawings right when older candles are prepended so drawings stay
    /// anchored to the exact same bars while background re-evaluation catches up.
    pub fn shift(&mut self, added: usize) {
        if added == 0 {
            return;
        }
        for (_, _, study) in &mut self.pine_cache {
            shift_study(study, added);
        }
        // A script that read every bar takes the older ones in too (they were loaded for it);
        // one already cut to the newest bars keeps the same bars, which sit further along now.
        if self.pine_start > 0 {
            self.pine_start += added;
        }
        // A run still going was over the shorter history: its answer would land unshifted.
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.pine_gen = self.pine_gen.wrapping_add(1);
            self.pine_in_flight = None;
        }
        if let Some(made) = &mut self.made {
            for study in made {
                shift_study(study, added);
            }
        }
        self.made = None;
    }

    /// The candles are others than before.
    pub fn forget(&mut self) {
        self.made = None;
    }

    /// Polls any completed background Pine evaluation; returns `true` if a redraw is needed.
    pub fn poll(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some((_, rx)) = &self.pine_worker else {
                return false;
            };
            let mut latest = None;
            let gone = loop {
                match rx.try_recv() {
                    Ok(msg) => latest = Some(msg),
                    Err(mpsc::TryRecvError::Empty) => break false,
                    Err(mpsc::TryRecvError::Disconnected) => break true,
                }
            };
            if gone && latest.is_none() {
                // The worker is gone without an answer: forget it so the next count starts
                // another, instead of waiting for it forever.
                self.pine_worker = None;
                self.pine_in_flight = None;
                self.made = None;
                return true;
            }
            let Some((gen, results)) = latest else {
                return false;
            };
            if gen != self.pine_gen {
                return false;
            }
            self.pine_in_flight = None;
            for (ind, key, mut study) in results {
                self.note_problem(&ind, &study);
                if let Some(slot) = self.pine_cache.iter_mut().find(|(same, _, _)| same == &ind) {
                    keep_wants(&mut study, &slot.2);
                    slot.1 = key;
                    slot.2 = study;
                } else {
                    self.pine_cache.push((ind, key, study));
                }
            }
            self.gather_wants();
            self.made = None;
            true
        }
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
    }

    /// `open` tells whether the newest candle is still open; a study never counts it.
    pub fn count(&mut self, candles: &[Candle], open: bool, market: &IctMarket) {
        if self.made.is_some() {
            return;
        }
        let closed = &candles[..candles.len() - usize::from(open && !candles.is_empty())];
        let key: Closed = (
            closed.len(),
            closed.first().copied(),
            closed.last().copied(),
        );
        let pkey = pine_key(candles);
        let now = Cx::monotonic_now();
        let mut pine_jobs: Vec<Indicator> = Vec::new();
        let mut kept = std::mem::take(&mut self.scenes);
        let mut made = Vec::new();
        for one in &self.chosen {
            let Some(definition) = one.definition() else {
                continue;
            };
            if definition.kind == Kind::Pine {
                let cached = self.pine_cache.iter().find(|(same, _, _)| same == one);
                let exact = cached.is_some_and(|(_, k, _)| *k == pkey);
                let same_bars =
                    cached.is_some_and(|(_, k, _)| k.0 == pkey.0 && k.1 == pkey.1 && k.2 == pkey.2);
                let throttled = same_bars && now - self.pine_last_live < PINE_LIVE_THROTTLE_SECS;
                if let Some((_, _, study)) = cached {
                    made.push(study.clone());
                } else {
                    made.push(Study {
                        id: one.id().to_string(),
                        place: definition.place,
                        label: one.label(""),
                        plots: Vec::new(),
                        scene: None,
                        problem: None,
                        warnings: Vec::new(),
                        wants: Vec::new(),
                        over_candles: None,
                    });
                }
                if !exact && !throttled {
                    pine_jobs.push(one.clone());
                }
                continue;
            }
            let found = kept
                .iter()
                .position(|(same, at, _)| same == one && *at == key);
            let scene = match found {
                Some(place) => Some(kept.swap_remove(place).2),
                None => one.scene(closed, market),
            };
            if let Some(scene) = &scene {
                self.scenes.push((one.clone(), key, scene.clone()));
            }
            made.push(Study {
                id: one.id().to_string(),
                place: definition.place,
                label: one.label(definition.name),
                plots: one.plots(candles),
                scene,
                problem: None,
                warnings: Vec::new(),
                wants: Vec::new(),
                over_candles: None,
            });
        }
        if !pine_jobs.is_empty() {
            // Scripts read the newest bars only, like TradingView's history limit.
            let len = candles.len();
            if self.pine_start > len || len - self.pine_start > PINE_MOST_BARS + PINE_MOST_BARS / 20
            {
                self.pine_start = len.saturating_sub(PINE_MOST_BARS);
            }
            let start = self.pine_start;
            #[cfg(not(target_arch = "wasm32"))]
            {
                // Never pile up background Pine threads while one is already running (prevents CPU spikes).
                if self.pine_in_flight.is_none() {
                    self.pine_gen = self.pine_gen.wrapping_add(1);
                    let gen = self.pine_gen;
                    self.pine_in_flight = Some((gen, pkey));
                    self.pine_last_live = now;
                    let (jobs, _) = self.pine_worker.get_or_insert_with(|| {
                        let (jobs, inbox) = mpsc::channel();
                        let (done, answers) = mpsc::channel();
                        std::thread::spawn(move || pine_worker(inbox, done));
                        (jobs, answers)
                    });
                    let job = PineJob {
                        gen,
                        scripts: pine_jobs,
                        bars: candles[start..].to_vec(),
                        start,
                        market: market.clone(),
                        key: pkey,
                    };
                    if jobs.send(job).is_err() {
                        // The worker is gone: the next count starts another.
                        self.pine_worker = None;
                        self.pine_in_flight = None;
                    }
                }
            }
            #[cfg(target_arch = "wasm32")]
            {
                let budget_start = Cx::monotonic_now();
                let mut ran = 0usize;
                let count = pine_jobs.len();
                let first = self.pine_turn % count;
                for ind in pine_jobs[first..].iter().chain(&pine_jobs[..first]) {
                    if ran > 0 && Cx::monotonic_now() - budget_start >= WASM_PINE_BUDGET_SECS {
                        // Yield back to the browser event loop; remaining scripts run next frame.
                        SignalToUI::set_ui_signal();
                        break;
                    }
                    let mut study = self.pine_sessions.study(ind, &candles[start..], market);
                    shift_study(&mut study, start);
                    self.note_problem(ind, &study);
                    if let Some(slot) = self.pine_cache.iter_mut().find(|(s, _, _)| s == ind) {
                        keep_wants(&mut study, &slot.2);
                        slot.1 = pkey;
                        slot.2 = study.clone();
                    } else {
                        self.pine_cache.push((ind.clone(), pkey, study.clone()));
                    }
                    if let Some(pos) = self.chosen.iter().position(|c| c == ind) {
                        if let Some(slot) = made.get_mut(pos) {
                            *slot = study;
                        }
                    }
                    ran += 1;
                }
                self.pine_turn = (first + ran) % count;
                if ran == count {
                    self.pine_last_live = now;
                }
            }
            #[cfg(target_arch = "wasm32")]
            self.gather_wants();
        }
        self.made = Some(made);
    }

    fn at(&self, place: Place) -> impl Iterator<Item = &Study> {
        let made = self.made.iter().flatten();
        made.filter(move |one| one.place == place)
    }

    /// The lowest and the highest value over these candles.
    pub fn over(&self, visible: Range<usize>) -> Option<(f64, f64)> {
        let plots = self.at(Place::Chart).flat_map(|one| &one.plots);
        bounds(plots, visible.start, visible.end)
    }

    fn pane_count(&self) -> usize {
        let below = |one: &&Indicator| one.definition().is_some() && one.place() == Place::Pane;
        self.chosen.iter().filter(below).count()
    }

    /// How much of the chart the panes below take.
    pub fn room(&self, height: f64) -> f64 {
        let panes = self.pane_count();
        if panes == 0 {
            return 0.0;
        }
        match self.pane_room {
            Some(part) => {
                let least = (LEAST_PANE * panes as f64).min(height * 0.8);
                (part * height).clamp(least, height * 0.8).round()
            }
            None => (panes as f64 * PANE_HEIGHT).min(height * MOST).round(),
        }
    }

    /// How tall each of `count` panes is against the others.
    pub(super) fn shares(&self, count: usize) -> Vec<f64> {
        (0..count)
            .map(|at| self.pane_shares.get(at).copied().unwrap_or(1.0).max(0.05))
            .collect()
    }

    pub(super) fn set_room(&mut self, part: f64) {
        self.pane_room = Some(part.clamp(0.05, 0.8));
    }

    pub(super) fn set_shares(&mut self, shares: Vec<f64>) {
        self.pane_shares = shares;
    }

    /// Back to panes of the usual size, sharing the room evenly.
    pub(super) fn reset_room(&mut self) {
        self.pane_room = None;
        self.pane_shares.clear();
    }

    pub(super) fn pane_values(&self, place: usize) -> Option<(f64, f64)> {
        self.pane_values.get(&place).copied()
    }

    pub(super) fn set_pane_values(&mut self, place: usize, values: Option<(f64, f64)>) {
        match values {
            Some(values) => self.pane_values.insert(place, values),
            None => self.pane_values.remove(&place),
        };
    }
}

/// A script that stops says nothing of the candles it reads: it keeps asking for the ones
/// it read before, or their feed would be dropped, the script would run again without
/// them and succeed, ask for them again and fail again, over and over.
fn keep_wants(new: &mut Study, old: &Study) {
    if new.problem.is_some() && new.wants.is_empty() {
        new.wants = old.wants.clone();
    }
}

/// A script that fails draws nothing; its editor tells why.
fn pine_study(
    one: &Indicator,
    output: Result<pine::Output, pine::Problem>,
    candles: &[Candle],
) -> Study {
    let label = one.label("");
    match output {
        Ok(output) => {
            let place = match output.declaration.overlay {
                true => Place::Chart,
                false => Place::Pane,
            };
            // `force_overlay`: some of a pane script's drawings go over the candles.
            let forced = pine_view::forced_scene(&output, candles);
            let output = match forced.is_some() {
                true => output.part(false),
                false => output,
            };
            let scene = Some(pine_view::scene(&output, candles));
            let marks = !output.declaration.overlay && !output.orders.is_empty();
            let mut over_candles = marks.then(|| pine_view::order_scene(&output, candles));
            if let Some(forced) = forced {
                let into = over_candles.get_or_insert_with(Default::default);
                into.lines.extend(forced.lines);
                into.words.extend(forced.words);
                into.fields.extend(forced.fields);
                into.drawings.extend(forced.drawings);
                if into.table.is_none() {
                    into.table = forced.table;
                }
            }
            Study {
                id: one.id().to_string(),
                place,
                label,
                plots: pine_view::plots(&output),
                scene,
                problem: None,
                warnings: output.warnings,
                wants: output.wants,
                over_candles,
            }
        }
        Err(problem) => Study {
            id: one.id().to_string(),
            place: one.place(),
            label,
            plots: Vec::new(),
            scene: None,
            problem: Some(format!("{} (line {})", problem.message, problem.line)),
            warnings: Vec::new(),
            wants: Vec::new(),
            over_candles: None,
        },
    }
}

impl CandleChart {
    /// The indicators that are shown on this interval.
    pub fn set_indicators(&mut self, cx: &mut Cx, all: Vec<Indicator>) {
        if self.studies.set(all) {
            self.redraw(cx);
        }
    }

    /// The lines of some plots inside a part of the chart.
    fn paint_plots(&mut self, cx: &mut Cx2d, plots: &[&Plot], at: Rect, scale: &PriceScale) {
        let visible = self.view.visible(self.candles.len());
        // One more at each side, so the lines reach the edges.
        let shown = visible.start.saturating_sub(1)..visible.end + 1;
        cx.push_clip_rect(at);
        self.draw_line.new_draw_call(cx);
        for plot in plots {
            let range = shown.start..shown.end.min(plot.values.len());
            let mut last: Option<Vec2d> = None;
            for index in range {
                let value = plot.values[index];
                let point = value
                    .is_finite()
                    .then(|| at.pos + dvec2(self.view.x_of(index as f64), scale.y_of(value)));
                if let (Some(from), Some(to)) = (last, point) {
                    self.draw_line.line(cx, from, to, plot.width, plot.colour);
                }
                last = point;
            }
        }
        cx.pop_clip_rect();
    }

    pub(super) fn paint_studies(&mut self, cx: &mut Cx2d, scale: &PriceScale) {
        let made = std::mem::take(&mut self.studies.made);
        let over = made
            .iter()
            .flatten()
            .filter(|one| one.place == Place::Chart);
        let over: Vec<&Study> = over.collect();
        let plots: Vec<&Plot> = over.iter().flat_map(|one| &one.plots).collect();
        if !plots.is_empty() {
            self.paint_plots(cx, &plots, self.plot, scale);
            self.draw_mark.new_draw_call(cx);
        }
        let mut scenes: Vec<&Scene> = over.iter().filter_map(|one| one.scene.as_ref()).collect();
        // Strategies in panes of their own mark their orders on the candles too.
        let marks = made
            .iter()
            .flatten()
            .filter_map(|one| one.over_candles.as_ref());
        scenes.extend(marks);
        if !scenes.is_empty() {
            self.paint_scenes(cx, &scenes, scale, self.plot);
        }
        self.studies.made = made;
    }

    fn paint_scenes(&mut self, cx: &mut Cx2d, scenes: &[&Scene], scale: &PriceScale, plot: Rect) {
        let plot_left = plot.pos.x;
        let plot_right = plot.pos.x + plot.size.x;
        let plot_top = plot.pos.y;
        let plot_bottom = plot.pos.y + plot.size.y;
        let place =
            |spot: &Spot| plot.pos + dvec2(self.view.x_of(spot.bar), scale.y_of(spot.price));
        cx.push_clip_rect(plot);
        self.draw_face.new_draw_call(cx);
        let mut corners = Vec::with_capacity(8);
        for field in scenes.iter().flat_map(|one| &one.fields) {
            if field.corners.len() < 3 {
                continue;
            }
            corners.clear();
            let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
            for spot in &field.corners {
                let p = place(spot);
                min_x = min_x.min(p.x);
                max_x = max_x.max(p.x);
                min_y = min_y.min(p.y);
                max_y = max_y.max(p.y);
                corners.push(p);
            }
            if max_x < plot_left || min_x > plot_right || max_y < plot_top || min_y > plot_bottom {
                continue;
            }
            for at in 1..corners.len().saturating_sub(1) {
                let three = [corners[0], corners[at], corners[at + 1]];
                self.draw_face.triangle(cx, three, field.colour);
            }
        }
        self.draw_line.new_draw_call(cx);
        for line in scenes.iter().flat_map(|one| &one.lines) {
            let (from, to) = (place(&line.from), place(&line.to));
            if from.x.max(to.x) < plot_left
                || from.x.min(to.x) > plot_right
                || from.y.max(to.y) < plot_top
                || from.y.min(to.y) > plot_bottom
            {
                continue;
            }
            self.draw_line.set_dash(line.dash.pattern(), 0.0);
            self.draw_line.line(cx, from, to, line.width, line.colour);
        }
        self.draw_line.set_dash([0.0; 4], 0.0);
        self.paint.layer(cx);
        for words in scenes.iter().flat_map(|one| &one.words) {
            let at = place(&words.at) + dvec2(words.shift.0, words.shift.1);
            if at.x < plot_left - 260.0
                || at.x > plot_right + 260.0
                || at.y < plot_top - 80.0
                || at.y > plot_bottom + 80.0
            {
                continue;
            }
            let weight = if words.bold {
                Weight::Semibold
            } else {
                Weight::Regular
            };
            let lines: Vec<&str> = words.text.split('\n').collect();
            let line_h = words.size * 1.35;
            let max_w = lines
                .iter()
                .map(|line| self.paint.measure(cx, line, words.size, weight).x)
                .fold(0.0_f64, f64::max);
            let pad_x = 6.0;
            let pad_y = 3.0;
            let box_w = max_w + pad_x * 2.0;
            let box_h = line_h * lines.len().max(1) as f64 + pad_y * 2.0;
            let box_x = at.x - box_w * words.align;
            let box_y = at.y - box_h * 0.5;
            if let Some(back) = words.back {
                self.paint
                    .face(cx, rect(box_x, box_y, box_w, box_h), back, 3.0);
            }
            for (i, line) in lines.iter().enumerate() {
                if line.is_empty() {
                    continue;
                }
                let room = rect(
                    box_x + pad_x,
                    box_y + pad_y + i as f64 * line_h,
                    max_w.max(1.0),
                    line_h,
                );
                self.paint.text(
                    cx,
                    line,
                    room,
                    words.align,
                    (words.size, weight, words.colour),
                );
            }
        }
        cx.pop_clip_rect();
        self.draw_mark.new_draw_call(cx);
    }

    /// Handles dragging/resizing floating study tables (Volume Watch, Pine tables, ICT tables) and
    /// clicking Volume Watch's notification bell. Returns `true` if the event was consumed.
    pub(super) fn handle_table_drag(&mut self, cx: &mut Cx, event: &Event) -> bool {
        if self.studies.table_hits.is_empty()
            && self.studies.table_drag.is_none()
            && self.studies.table_resize.is_none()
        {
            return false;
        }
        if let Some(at) = Self::press_at(event) {
            let fold = self
                .studies
                .table_folds
                .iter()
                .rev()
                .find(|(_, r)| r.contains(at));
            if let Some(&(idx, _)) = fold {
                if !self.studies.table_folded.remove(&idx) {
                    self.studies.table_folded.insert(idx);
                }
                self.redraw(cx);
                return true;
            }
        }
        match event {
            Event::MouseDown(press) if press.button == MouseButton::PRIMARY => {
                let hit = self
                    .studies
                    .table_hits
                    .iter()
                    .rev()
                    .find(|(_, _, _, resize, card)| {
                        resize.contains(press.abs) || card.contains(press.abs)
                    })
                    .copied();
                let Some((idx, header, bell, resize_rect, card)) = hit else {
                    return false;
                };
                if let Some(bell_rect) = bell {
                    if bell_rect.contains(press.abs) {
                        self.studies.watch_notify = !self.studies.watch_notify;
                        if self.studies.watch_notify {
                            self.studies.watch_seen.clear();
                        }
                        self.redraw(cx);
                        return true;
                    }
                }
                if resize_rect.contains(press.abs) {
                    self.studies.table_resize = Some((idx, press.abs, card.size));
                    cx.set_cursor(MouseCursor::NwseResize);
                    return true;
                }
                if header.contains(press.abs) {
                    let now = Cx::monotonic_now();
                    if let Some((last_idx, last_at)) = self.studies.table_last_click {
                        if last_idx == idx && now - last_at < 0.35 {
                            self.studies.table_positions.remove(&idx);
                            self.studies.table_sizes.remove(&idx);
                            self.studies.table_last_click = None;
                            self.redraw(cx);
                            return true;
                        }
                    }
                    self.studies.table_last_click = Some((idx, now));
                    let start_offset = card.pos - self.table_area(idx).pos;
                    self.studies.table_drag = Some((idx, press.abs, start_offset));
                    cx.set_cursor(MouseCursor::Grabbing);
                    return true;
                }
                false
            }
            Event::MouseMove(mm) => {
                if let Some((idx, start_mouse, start_size)) = self.studies.table_resize {
                    self.crosshair = Some(mm.abs);
                    let delta = mm.abs - start_mouse;
                    let area = self.table_area(idx);
                    let max_w = (area.size.x - 16.0).max(160.0);
                    let max_h = (area.size.y - 16.0).max(90.0);
                    let next = dvec2(
                        (start_size.x + delta.x).clamp(150.0, max_w),
                        (start_size.y + delta.y).clamp(80.0, max_h),
                    );
                    self.studies.table_sizes.insert(idx, next);
                    cx.set_cursor(MouseCursor::NwseResize);
                    self.redraw(cx);
                    return true;
                }
                if let Some((idx, start_mouse, start_offset)) = self.studies.table_drag {
                    self.crosshair = Some(mm.abs);
                    let next = start_offset + (mm.abs - start_mouse);
                    self.studies.table_positions.insert(idx, next);
                    cx.set_cursor(MouseCursor::Grabbing);
                    self.redraw(cx);
                    return true;
                }
                for (_, header, bell, resize_rect, _) in self.studies.table_hits.iter().rev() {
                    if bell.is_some_and(|r| r.contains(mm.abs)) {
                        cx.set_cursor(MouseCursor::Hand);
                        return false;
                    }
                    if resize_rect.contains(mm.abs) {
                        cx.set_cursor(MouseCursor::NwseResize);
                        return false;
                    }
                    if header.contains(mm.abs) {
                        cx.set_cursor(MouseCursor::Grab);
                        return false;
                    }
                }
                false
            }
            Event::MouseUp(_)
                if self.studies.table_drag.is_some() || self.studies.table_resize.is_some() =>
            {
                self.studies.table_drag = None;
                self.studies.table_resize = None;
                cx.set_cursor(MouseCursor::Default);
                self.redraw(cx);
                true
            }
            _ => false,
        }
    }

    /// The floating tables of studies (Volume Watch, Pine `table`, ICT MTF), above everything
    /// else on the chart. Draggable by their header; double-click header resets to corner.
    pub(super) fn paint_tables(&mut self, cx: &mut Cx2d) {
        self.studies.table_hits.clear();
        self.studies.table_folds.clear();
        self.studies.grid_tips.clear();
        self.studies.table_areas.clear();
        let made = std::mem::take(&mut self.studies.made);
        let mut panes = self.pane_rects(self.studies.whole).into_iter();
        let mut tables: Vec<(&Table, Rect)> = Vec::new();
        for one in made.iter().flatten() {
            let area = if one.place == Place::Pane {
                panes.next().unwrap_or(self.plot)
            } else {
                self.plot
            };
            if let Some(scene) = &one.scene {
                tables.extend(scene.table.iter().map(|table| (table, area)));
                tables.extend(scene.more_tables.iter().map(|table| (table, area)));
            }
            // A pane script's `force_overlay` tables sit on the candles.
            if let Some(scene) = &one.over_candles {
                tables.extend(scene.table.iter().map(|table| (table, self.plot)));
                tables.extend(scene.more_tables.iter().map(|table| (table, self.plot)));
            }
        }
        if !tables.is_empty() {
            self.paint.layer(cx);
            for (idx, (table, area)) in tables.into_iter().enumerate() {
                self.studies.table_areas.insert(idx, area);
                cx.push_clip_rect(area);
                self.paint_table(cx, idx, table);
                cx.pop_clip_rect();
            }
            self.paint_pine_tip(cx);
        }
        self.studies.made = made;
    }

    /// Where a primary press or a touch began, for the buttons drawn on the chart.
    fn press_at(event: &Event) -> Option<Vec2d> {
        match event {
            Event::MouseDown(press) if press.button == MouseButton::PRIMARY => Some(press.abs),
            Event::TouchUpdate(touch) => touch
                .touches
                .iter()
                .find(|one| one.state == makepad_widgets::event::TouchState::Start)
                .map(|one| one.abs),
            _ => None,
        }
    }

    /// The part of the chart a floating table lives in.
    fn table_area(&self, idx: usize) -> Rect {
        self.studies
            .table_areas
            .get(&idx)
            .copied()
            .unwrap_or(self.plot)
    }

    /// Where each pane is, top to bottom, in a chart of this height.
    pub(super) fn pane_rects(&self, height: f64) -> Vec<Rect> {
        let count = match &self.studies.made {
            Some(made) => made.iter().filter(|one| one.place == Place::Pane).count(),
            None => self.studies.pane_count(),
        };
        // Right under the candles; the axis of the times comes after the panes.
        let top = self.plot.size.y;
        let whole = height - top - TIME_AXIS;
        let shares = self.studies.shares(count);
        let total: f64 = shares.iter().sum::<f64>().max(1e-9);
        let mut used = 0.0;
        (0..count)
            .map(|at| {
                let from = (whole * used / total).round();
                used += shares[at];
                let to = (whole * used / total).round();
                let (x, y) = (self.plot.pos.x, self.plot.pos.y + top + from);
                rect(x, y, self.plot.size.x, to - from)
            })
            .collect()
    }

    /// The candle the values are read at: the one under the crosshair, else the newest.
    pub(super) fn value_index(&self) -> Option<usize> {
        let count = self.shown().len();
        let last = count.checked_sub(1)?;
        let pointed = self.crosshair.and_then(|at| {
            let x = at.x - self.plot.pos.x;
            (0.0..=self.plot.size.x)
                .contains(&x)
                .then(|| self.view.index_at(x).round())
        });
        match pointed {
            Some(index) if index >= 0.0 => Some((index as usize).min(last)),
            Some(_) => None,
            None => Some(last),
        }
    }

    /// Each plot's value at that candle, in its own colour; a plot without one there is left out.
    fn plot_values(&self, study: &Study, write: impl Fn(f64) -> String) -> Vec<(String, [f32; 4])> {
        let Some(index) = self.value_index() else {
            return Vec::new();
        };
        let values = study.plots.iter().filter_map(|plot| {
            let value = plot
                .values
                .get(index)
                .copied()
                .filter(|one| one.is_finite())?;
            Some((write(value), plot.colour))
        });
        values.collect()
    }

    /// Under the legend: each indicator over the candles, with its values, as on TradingView.
    /// Only on a chart wide enough that it does not crowd the candles, as a phone's is not.
    pub(super) fn paint_study_legend(
        &mut self,
        cx: &mut Cx2d,
        look: &zt_application::chart_settings::Look,
        top: f64,
    ) {
        if self.plot.size.x < STUDY_LEGEND_WIDTH {
            return;
        }
        let made = std::mem::take(&mut self.studies.made);
        let over = made
            .iter()
            .flatten()
            .filter(|one| one.place == Place::Chart);
        let over: Vec<&Study> = over.filter(|one| !one.plots.is_empty()).collect();
        let (x0, mut y) = (self.plot.pos.x + 12.0, top);
        let bottom = self.plot.pos.y + self.plot.size.y * 0.5;
        let quiet = alpha(self.palette.foreground, 0.72);
        for study in over.into_iter().take(STUDY_LEGEND_LINES) {
            if y + STUDY_LEGEND_LINE > bottom {
                break;
            }
            let values = self.plot_values(study, |value| self.price_text(look, value));
            let wide = self
                .paint
                .measure(cx, &study.label, 11.0, Weight::Regular)
                .x
                .ceil();
            let at = rect(x0, y, wide + 1.0, STUDY_LEGEND_LINE);
            self.paint
                .text(cx, &study.label, at, 0.0, (11.0, Weight::Regular, quiet));
            let mut x = x0 + wide + 8.0;
            for (text, ink) in values {
                let wide = self.paint.measure(cx, &text, 11.0, Weight::Medium).x.ceil();
                let at = rect(x, y, wide + 1.0, STUDY_LEGEND_LINE);
                self.paint
                    .text(cx, &text, at, 0.0, (11.0, Weight::Medium, ink));
                x += wide + 6.0;
            }
            y += STUDY_LEGEND_LINE;
        }
        self.studies.made = made;
    }

    pub(super) fn paint_panes(&mut self, cx: &mut Cx2d, style: &Style, height: f64) {
        self.studies.whole = height;
        self.studies.pane_closes.clear();
        let rects = self.pane_rects(height);
        let made = std::mem::take(&mut self.studies.made);
        let below = made.iter().flatten().filter(|one| one.place == Place::Pane);
        let panes: Vec<&Study> = below.collect();
        for (at, (study, place)) in panes.into_iter().zip(rects).enumerate() {
            self.paint_pane(cx, style, study, place, at);
        }
        self.studies.made = made;
    }

    /// The × in the upper left corner of an indicator pane, before its name, which takes the
    /// indicator off. Its gap to the left and to the top is the same.
    fn paint_pane_close(&mut self, cx: &mut Cx2d, study: &Study, at: Rect) {
        const SIDE: f64 = PANE_CLOSE;
        let place = rect(
            at.pos.x + PANE_CLOSE_INSET,
            at.pos.y + PANE_CLOSE_INSET,
            SIDE,
            SIDE,
        );
        let palette = self.palette;
        let lit = self.crosshair.is_some_and(|one| place.contains(one));
        if lit {
            self.paint.face(cx, place, palette.secondary_hover, 4.0);
        }
        let ink = if lit {
            palette.foreground
        } else {
            palette.muted
        };
        // Drawn, not typed: a × glyph sits below the middle of the name beside it.
        let cross = rect(place.pos.x + 4.0, place.pos.y + 4.0, SIDE - 8.0, SIDE - 8.0);
        self.paint.icon(cx, Icon::Close, cross, 1.6, ink);
        self.studies.pane_closes.push((place, study.id.clone()));
    }

    /// The indicator whose pane × is here.
    pub(super) fn pane_close_at(&self, at: Vec2d) -> Option<String> {
        let found = self
            .studies
            .pane_closes
            .iter()
            .find(|(place, _)| place.contains(at));
        found.map(|(_, id)| id.clone())
    }

    /// The values a pane shows now: as its axis was dragged, or what fits its lines.
    pub(super) fn pane_scale(&self, place: usize, at: Rect) -> Option<PriceScale> {
        if let Some((top, bottom)) = self.studies.pane_values(place) {
            return Some(PriceScale {
                top,
                bottom,
                height: at.size.y,
            });
        }
        let made = self.studies.made.as_ref()?;
        let study = made
            .iter()
            .filter(|one| one.place == Place::Pane)
            .nth(place)?;
        let visible = self.view.visible(self.candles.len());
        let range = bounds(study.plots.iter(), visible.start, visible.end)?;
        Some(PriceScale::around(range, at.size.y))
    }

    fn paint_pane(&mut self, cx: &mut Cx2d, style: &Style, study: &Study, at: Rect, place: usize) {
        let pixels = Pixels::new(cx);
        let palette = self.palette;
        let border = rect(
            at.pos.x,
            pixels.snap(at.pos.y),
            at.size.x + PRICE_AXIS,
            pixels.size,
        );
        self.paint.layer(cx);
        let edge = if self.edge_lit == Some(place) {
            palette.accent
        } else {
            palette.border
        };
        self.paint.face(cx, border, edge, 0.0);
        let quiet = style.look.scale_text.map_or(palette.muted, rgb);
        // After the × in the corner, on its middle line.
        let name = rect(
            at.pos.x + PANE_CLOSE_INSET + PANE_CLOSE + 4.0,
            at.pos.y + PANE_CLOSE_INSET + (PANE_CLOSE - 14.0) / 2.0,
            at.size.x,
            14.0,
        );
        let ink = (11.0, Weight::Regular, palette.muted);
        let visible = self.view.visible(self.candles.len());
        let plots: Vec<&Plot> = study.plots.iter().collect();
        let Some(range) = bounds(plots.iter().copied(), visible.start, visible.end) else {
            self.paint_pane_close(cx, study, at);
            return self.paint.text(cx, &study.label, name, 0.0, ink);
        };
        let scale = match self.studies.pane_values(place) {
            Some((top, bottom)) => PriceScale {
                top,
                bottom,
                height: at.size.y,
            },
            None => PriceScale::around(range, at.size.y),
        };
        self.paint_plots(cx, &plots, at, &scale);
        if let Some(scene) = &study.scene {
            self.draw_mark.new_draw_call(cx);
            self.paint_scenes(cx, &[scene], &scale, at);
        }
        self.paint.layer(cx);
        self.paint.text(cx, &study.label, name, 0.0, ink);
        self.paint_pane_close(cx, study, at);
        // Two decimals, and more for values that differ by less.
        let finest = self.digits.unwrap_or(2).max(2);
        let step = scale.step(VALUE_GAP, finest);
        let decimals = (2..finest).find(|count| {
            let shown = step * 10f64.powi(*count as i32);
            (shown - shown.round()).abs() < 1e-6
        });
        let decimals = decimals.unwrap_or(finest);
        // Beside the name: the values at the candle under the crosshair, else the newest.
        let mut x = name.pos.x
            + self
                .paint
                .measure(cx, &study.label, 11.0, Weight::Regular)
                .x;
        let right = at.pos.x + at.size.x - 8.0;
        for (text, colour) in self.plot_values(study, |value| format!("{value:.decimals$}")) {
            x += 8.0;
            let wide = self.paint.measure(cx, &text, 11.0, Weight::Medium).x.ceil();
            if x + wide > right {
                break;
            }
            let spot = rect(x, name.pos.y, wide + 1.0, name.size.y);
            self.paint
                .text(cx, &text, spot, 0.0, (11.0, Weight::Medium, colour));
            x += wide - 2.0;
        }
        let axis = at.pos.x + at.size.x;
        let pointed = self.crosshair.filter(|one| at.contains(*one));
        let look = &style.look;
        // The same text as the prices beside the candles.
        self.draw_text.color = color(quiet);
        let mut line = (scale.bottom / step).ceil();
        while line * step < scale.top {
            let y = scale.y_of(line * step);
            let free = pointed.is_none_or(|one| (one.y - at.pos.y - y).abs() > 14.0);
            if free && y > 7.0 && y < at.size.y - 7.0 {
                let place = dvec2(axis + AXIS_TEXT, at.pos.y + y - 6.5);
                let text = format!("{:.decimals$}", line * step);
                self.draw_text.draw_abs(cx, place, &text);
            }
            line += 1.0;
        }
        // The upright line of the crosshair runs through every pane, wherever the pointer is.
        let quiet_line = palette.crosshair;
        let [vertical, horizontal] = &look.crosshair;
        let ink_of = |line: &LineLook| line.colour.map_or(quiet_line, rgb);
        let across = self
            .crosshair
            .filter(|one| (at.pos.x..=at.pos.x + at.size.x).contains(&one.x))
            .filter(|_| self.pointed().is_some() || self.pane_pointer().is_some());
        if let (Some(one), true) = (across, vertical.shown) {
            let bar = self.view.index_at(one.x - at.pos.x).round();
            let x = at.pos.x + self.view.x_of(bar);
            let ink = ink_of(vertical);
            self.rule_in(cx, vertical, true, x, ink, (at.pos.y, at.size.y));
        }
        let Some(one) = pointed else {
            return;
        };
        if horizontal.shown {
            let ink = ink_of(horizontal);
            self.rule_in(cx, horizontal, false, one.y, ink, (at.pos.x, at.size.x));
        }
        let ground = ink_of(horizontal);
        self.paint.layer(cx);
        let size = look.price_tag_size;
        let tall = size + 7.0;
        let top = (one.y - tall * 0.5).clamp(at.pos.y, at.pos.y + at.size.y - tall);
        let text = format!("{:.decimals$}", scale.price_at(one.y - at.pos.y));
        // Starts where the values start and reaches the edge of the axis, so the value sits in
        // the same column as the ones above and below it.
        let label = &look.price_label;
        let pad_left = label.padding[0];
        let column = axis + AXIS_TEXT;
        let left = column - pad_left;
        let right = axis + PRICE_AXIS - label.margin;
        let tag = rect(left, top, (right - left).max(0.0), tall);
        self.paint.face(cx, tag, ground, 2.0);
        let words = rect(column, top, right - column, tall);
        self.paint
            .text(cx, &text, words, 0.0, (size, Weight::Regular, WHITE));
    }
}

mod table;
