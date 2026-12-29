//! Keeps an account's drawings: each symbol's in Core, shared by every chart and device, with a
//! copy and everything unsaved on this device. A guest's are part of the workspace instead.
use crate::adapters::{local_store::LocalStore, random::seed, signed::SignedClient};
use makepad_widgets::*;
use serde_json::{json, Value};
use zt_application::drawings::Place;
use zt_application::drawings::Shelf;
use zt_application::drawings::Step;
use zt_application::drawings::Sync;
use zt_core::drawings::Drawing;
use zt_core::drawings::Mutation;
use zt_core::layout::Ids;

/// How often it looks for changes of other devices.
const REFRESH_EVERY: f64 = 3.0;
/// Core did not answer: only every so many looks.
const PATIENCE: u32 = 4;

struct Ask {
    key: String,
    saves: bool,
}

pub struct DrawingsController {
    owner: Option<String>,
    shelves: Vec<Shelf>,
    /// The places on screen.
    shown: Vec<String>,
    /// Everything this device keeps: one entry per account, with one per place.
    kept: Value,
    store: LocalStore,
    client: SignedClient<Ask>,
    timer: Timer,
    request_policy: crate::plugin::RequestPolicy,
    looks: u32,
    ids: Ids,
}

impl Default for DrawingsController {
    fn default() -> Self {
        Self {
            owner: None,
            shelves: Vec::new(),
            shown: Vec::new(),
            kept: json!({}),
            store: LocalStore::new("drawings"),
            client: SignedClient::default(),
            timer: Timer::empty(),
            request_policy: crate::plugin::RequestPolicy::DEFAULT,
            looks: 0,
            ids: Ids::new(seed()),
        }
    }
}

impl DrawingsController {
    pub fn restore(&mut self, cx: &mut Cx) {
        self.store.load(cx);
    }

    pub fn set_request_policy(&mut self, cx: &mut Cx, policy: crate::plugin::RequestPolicy) {
        if self.request_policy == policy {
            return;
        }
        let scale_changed = (self.request_policy.poll_interval_scale - policy.poll_interval_scale)
            .abs()
            > f64::EPSILON;
        self.request_policy = policy;
        if scale_changed && self.owner.is_some() {
            cx.stop_timer(self.timer);
            self.timer = cx.start_interval(policy.scale_interval(REFRESH_EVERY));
        }
    }

    pub fn enter(&mut self, cx: &mut Cx, owner: String) {
        self.stop(cx);
        self.owner = Some(owner);
        self.timer = cx.start_interval(self.request_policy.scale_interval(REFRESH_EVERY));
    }

    /// What Core already has does not stay behind on this device.
    pub fn leave(&mut self, cx: &mut Cx) {
        if let Some(owner) = self.owner.take() {
            if let Some(places) = self.kept[&owner].as_object_mut() {
                places.retain(|_, shelf| {
                    let waiting = shelf["waiting"].as_array();
                    waiting.is_some_and(|waiting| !waiting.is_empty())
                });
            }
            self.write(cx);
        }
        self.stop(cx);
    }

    fn stop(&mut self, cx: &mut Cx) {
        self.client.stop(cx);
        cx.stop_timer(self.timer);
        self.shelves.clear();
        self.shown.clear();
    }

    fn write(&mut self, cx: &mut Cx) {
        // The disk's answer would otherwise be lost under a first, empty one.
        if !self.store.is_loading() {
            self.store.save(cx, self.kept.to_string().as_bytes());
        }
    }

    fn keep(&mut self, cx: &mut Cx, key: &str) {
        let shelf = self.shelves.iter().find(|one| one.place().key() == key);
        if let (Some(owner), Some(shelf)) = (&self.owner, shelf) {
            self.kept[owner][key] = shelf.encode();
            self.write(cx);
        }
    }

    fn shelf(&mut self, key: &str) -> Option<&mut Shelf> {
        self.shelves.iter_mut().find(|one| one.place().key() == key)
    }

    /// The places of the charts on screen.
    pub fn show(&mut self, cx: &mut Cx, places: Vec<Place>, bearer: &str) {
        let Some(owner) = self.owner.clone() else {
            return;
        };
        self.shown.clear();
        for place in places {
            let key = place.key();
            if self.shelf(&key).is_none() {
                let stored = &self.kept[&owner][&key];
                self.shelves.push(Shelf::decode(place, stored));
            }
            self.shown.push(key);
        }
        self.ask(cx, bearer, false);
    }

    /// The drawings of a place.
    pub fn drawings(&self, key: &str) -> Vec<Drawing> {
        let found = self.shelves.iter().find(|one| one.place().key() == key);
        found.map(Shelf::drawings).unwrap_or_default()
    }

    /// What the person did. It is kept on this device first.
    pub fn edit(&mut self, cx: &mut Cx, key: &str, changes: Vec<Mutation>, bearer: &str) {
        if let Some(shelf) = self.shelf(key) {
            shelf.edit(changes);
            self.keep(cx, key);
            self.ask(cx, bearer, false);
        }
    }

    /// How many drawings on screen changed here and elsewhere.
    pub fn conflicts(&self) -> usize {
        let shown = self.shelves.iter().filter(|one| {
            let key = one.place().key();
            one.state() == Sync::Conflict && self.shown.contains(&key)
        });
        shown.map(Shelf::conflicts).sum()
    }

    /// Keeps Core's version of them, with the own ones as copies if wanted.
    pub fn resolve(&mut self, cx: &mut Cx, copies: bool, bearer: &str) {
        let mut decided = Vec::new();
        for shelf in &mut self.shelves {
            if shelf.state() == Sync::Conflict {
                shelf.resolve(copies, &mut self.ids);
                decided.push(shelf.place().key());
            }
        }
        for key in decided {
            self.keep(cx, &key);
        }
        self.ask(cx, bearer, false);
    }

    fn ask(&mut self, cx: &mut Cx, bearer: &str, refresh: bool) {
        for shelf in &mut self.shelves {
            let key = shelf.place().key();
            let shown = self.shown.contains(&key);
            if !shown && !shelf.has_unsaved() {
                continue;
            }
            let (method, path, body) = match shelf.next(refresh && shown) {
                Some(Step::Load) => (HttpMethod::GET, shelf.place().read_path(), Vec::new()),
                Some(Step::Save(body)) => (HttpMethod::PUT, shelf.place().write_path(), body),
                None => continue,
            };
            let saves = method == HttpMethod::PUT;
            let ask = Ask { key, saves };
            self.client
                .send(cx, bearer.to_string(), ask, method, &path, body);
        }
    }

    pub fn wants_renewal(&self) -> bool {
        self.client.wants_renewal()
    }

    pub fn renewed(&mut self, cx: &mut Cx, bearer: &str) {
        self.client.renewed(cx, bearer);
    }

    /// Whether the drawings may be other ones now.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event, bearer: Option<String>) -> bool {
        let mut changed = false;
        if let Some(stored) = self.store.poll(cx, event) {
            if let Ok(stored @ Value::Object(_)) = serde_json::from_slice(&stored) {
                self.kept = stored;
            }
            if let Some(owner) = self.owner.clone() {
                for shelf in &mut self.shelves {
                    let stored = &self.kept[&owner][shelf.place().key()];
                    if shelf.state() == Sync::Loading && !shelf.has_unsaved() {
                        shelf.fill(stored);
                        changed = true;
                    }
                }
            }
        }
        let ticked =
            !self.request_policy.pause_background_polls && self.timer.is_event(event).is_some();
        let answers = self.client.poll(event);
        for (ask, answer) in answers {
            let Some(shelf) = self.shelf(&ask.key) else {
                continue;
            };
            let news = match answer {
                Ok(answer) if answer.status == 200 => shelf.answer(&answer.body, ask.saves),
                Ok(answer) if answer.status == 409 => {
                    shelf.outdated();
                    false
                }
                _ => {
                    shelf.failed();
                    false
                }
            };
            changed = true;
            if news {
                self.keep(cx, &ask.key);
            }
        }
        if let Some(bearer) = bearer.filter(|_| self.owner.is_some()) {
            if ticked {
                self.looks += 1;
                let offline = self.shelves.iter().any(|one| one.state() == Sync::Offline);
                if !offline || self.looks.is_multiple_of(PATIENCE) {
                    self.ask(cx, &bearer, true);
                }
            } else if changed {
                let failed = self.shelves.iter().any(|one| one.state() == Sync::Offline);
                if !failed {
                    self.ask(cx, &bearer, false);
                }
            }
        }
        changed
    }
}
