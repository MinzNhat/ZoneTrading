//! Price alerts of symbols that no chart shows. The lines with an alert of every symbol a chart
//! showed are kept on this device, for their account (or the guest); while the app runs, the
//! newest price of those that are not on screen is asked now and then, the same small answer
//! the watchlist uses, and a line crossed tells like one on a chart. Core keeps nothing new.
mod system;

pub use system::AppNotices;

use crate::adapters::{core::CoreClient, local_store::LocalStore, transport::CallId};
use makepad_widgets::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use zt_application::panels::read_tick;
use zt_core::drawings::alerts::can_alert;
use zt_core::drawings::alerts::Watch;
use zt_core::drawings::Drawing;

/// How often the prices are asked.
const ASK_EVERY: f64 = 3.0;
/// Symbols asked at once; more take turns.
const AT_ONCE: usize = 3;

/// A line of a symbol off screen that the price crossed.
pub struct Crossing {
    pub symbol: String,
    pub drawing: Drawing,
    pub price: f64,
}

pub struct AlertWatch {
    store: LocalStore,
    /// Every owner's lines: owner, then symbol, then the drawings as stored.
    all: Value,
    owner: String,
    /// The current owner's lines, by symbol.
    lines: HashMap<String, Vec<Drawing>>,
    /// The symbols charts show: their own charts tell.
    shown: Vec<String>,
    watches: HashMap<String, Watch>,
    core: CoreClient,
    asking: Vec<(CallId, String)>,
    turn: usize,
    timer: Timer,
    request_policy: crate::plugin::RequestPolicy,
}

impl Default for AlertWatch {
    fn default() -> Self {
        Self {
            store: LocalStore::new("alert_lines"),
            all: json!({}),
            owner: String::new(),
            lines: HashMap::new(),
            shown: Vec::new(),
            watches: HashMap::new(),
            core: CoreClient::default(),
            asking: Vec::new(),
            turn: 0,
            timer: Timer::empty(),
            request_policy: crate::plugin::RequestPolicy::DEFAULT,
        }
    }
}

fn with_alert(drawings: &[Drawing]) -> Vec<Drawing> {
    let alert = |one: &&Drawing| can_alert(one) && one.flag("alertEnabled", false);
    drawings.iter().filter(alert).cloned().collect()
}

impl AlertWatch {
    pub fn load(&mut self, cx: &mut Cx) {
        self.store.load(cx);
        self.timer = cx.start_interval(ASK_EVERY);
    }

    pub fn set_request_policy(&mut self, policy: crate::plugin::RequestPolicy) {
        self.request_policy = policy;
    }

    /// Each account (or the guest) watches its own lines.
    pub fn set_owner(&mut self, owner: &str) {
        if self.owner != owner {
            self.owner = owner.to_string();
            self.read();
        }
    }

    fn read(&mut self) {
        self.lines.clear();
        self.watches.clear();
        if let Some(symbols) = self.all[&self.owner].as_object() {
            for (symbol, list) in symbols {
                let list = list.as_array().into_iter().flatten();
                let drawings: Vec<Drawing> = list.filter_map(Drawing::read).collect();
                self.lines.insert(symbol.clone(), with_alert(&drawings));
            }
        }
    }

    /// The charts on screen and what they show; called before each look.
    pub fn show(&mut self, cx: &mut Cx, charts: Vec<(String, Vec<Drawing>)>) {
        self.shown.clear();
        let mut changed = false;
        for (symbol, drawings) in charts {
            let mine = with_alert(&drawings);
            let before = self
                .lines
                .get(&symbol)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let same = before.len() == mine.len()
                && before
                    .iter()
                    .zip(&mine)
                    .all(|(a, b)| a.value() == b.value());
            if !same {
                changed = true;
                match mine.is_empty() {
                    true => self.lines.remove(&symbol),
                    false => self.lines.insert(symbol.clone(), mine),
                };
            }
            // Watched again from its own newest price when it leaves the screen.
            self.watches.remove(&symbol);
            self.shown.push(symbol);
        }
        if changed {
            let mine: serde_json::Map<String, Value> = self
                .lines
                .iter()
                .map(|(symbol, list)| (symbol.clone(), list.iter().map(Drawing::value).collect()))
                .collect();
            self.all[&self.owner] = Value::Object(mine);
            if !self.store.is_loading() {
                self.store.save(cx, self.all.to_string().as_bytes());
            }
        }
    }

    /// Whether it is time to look; the app then calls `show` and `look`.
    pub fn is_due(&self, event: &Event) -> bool {
        !self.request_policy.pause_background_polls && self.timer.is_event(event).is_some()
    }

    pub fn look(&mut self, cx: &mut Cx, bearer: Option<String>) {
        let mut off: Vec<&String> = self
            .lines
            .keys()
            .filter(|symbol| !self.shown.contains(symbol))
            .collect();
        off.sort();
        if off.is_empty() || !self.asking.is_empty() {
            return;
        }
        let count = off.len();
        let picked: Vec<String> = (0..AT_ONCE.min(count))
            .map(|step| off[(self.turn + step) % count].clone())
            .collect();
        self.turn = (self.turn + AT_ONCE) % count.max(1);
        for symbol in picked {
            let call = self
                .core
                .get(cx, &format!("/api/market/tick/{symbol}"), bearer.clone());
            self.asking.push((call, symbol));
        }
    }

    /// The lines crossed since the price before.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event) -> Vec<Crossing> {
        if let Some(stored) = self.store.poll(cx, event) {
            self.all = serde_json::from_slice(&stored).unwrap_or_else(|_| json!({}));
            if !self.all.is_object() {
                self.all = json!({});
            }
            self.read();
        }
        let mut crossings = Vec::new();
        for (call, answer) in self.core.poll(event) {
            let Some(at) = self.asking.iter().position(|one| one.0 == call) else {
                continue;
            };
            let (_, symbol) = self.asking.remove(at);
            let tick = answer.ok().filter(|one| one.status == 200);
            let Some(tick) = tick.and_then(|one| read_tick(&one.body)) else {
                continue;
            };
            let (Some(lines), false) = (self.lines.get(&symbol), self.shown.contains(&symbol))
            else {
                continue;
            };
            let price = if tick.bid > 0.0 { tick.bid } else { tick.ask };
            let watch = self.watches.entry(symbol.clone()).or_default();
            for id in watch.see(lines, price, Cx::time_now()) {
                if let Some(drawing) = lines.iter().find(|one| one.id() == id) {
                    crossings.push(Crossing {
                        symbol: symbol.clone(),
                        drawing: drawing.clone(),
                        price,
                    });
                }
            }
        }
        crossings
    }
}
