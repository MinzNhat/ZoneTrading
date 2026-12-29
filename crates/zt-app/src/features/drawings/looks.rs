//! Keeps the looks of new drawings and the named templates: a guest's on this device, an
//! account's among its preferences in Core, where the old app has them too.
use crate::adapters::{local_store::LocalStore, signed::SignedClient};
use makepad_widgets::*;
use serde_json::{Map, Value};
use zt_core::drawings::templates::{Change, Looks};

const PATH: &str = "/api/profile/preferences";
/// Dragging in the colour picker makes many changes; they are sent together.
const SEND_AFTER: f64 = 0.8;
const RETRY_AFTER: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Load,
    Save,
}

pub struct LooksController {
    looks: Looks,
    /// A guest's while someone is signed in.
    guest: Option<Looks>,
    store: LocalStore,
    client: SignedClient<Step>,
    /// What Core does not have yet, oldest first.
    waiting: Vec<Change>,
    /// How many of those are under way.
    sent: usize,
    busy: bool,
    timer: Timer,
}

impl Default for LooksController {
    fn default() -> Self {
        Self {
            looks: Looks::default(),
            guest: None,
            store: LocalStore::new("drawing-looks"),
            client: SignedClient::default(),
            waiting: Vec::new(),
            sent: 0,
            busy: false,
            timer: Timer::empty(),
        }
    }
}

impl LooksController {
    pub fn looks(&self) -> &Looks {
        &self.looks
    }

    pub fn restore(&mut self, cx: &mut Cx) {
        self.store.load(cx);
    }

    pub fn enter(&mut self, cx: &mut Cx, bearer: &str) {
        let guest = std::mem::take(&mut self.looks);
        self.guest.get_or_insert(guest);
        self.forget_unsent(cx);
        self.load(cx, bearer);
    }

    pub fn leave(&mut self, cx: &mut Cx) {
        self.forget_unsent(cx);
        if let Some(guest) = self.guest.take() {
            self.looks = guest;
        }
    }

    fn forget_unsent(&mut self, cx: &mut Cx) {
        self.client.stop(cx);
        self.waiting.clear();
        (self.sent, self.busy) = (0, false);
        cx.stop_timer(self.timer);
    }

    fn load(&mut self, cx: &mut Cx, bearer: &str) {
        self.busy = true;
        let get = HttpMethod::GET;
        self.client
            .send(cx, bearer.to_string(), Step::Load, get, PATH, Vec::new());
    }

    pub fn change(&mut self, cx: &mut Cx, change: Change) {
        self.looks.apply(&change);
        if self.guest.is_none() {
            self.store.save(cx, &self.looks.encode());
            return;
        }
        // Only the newest look of a tool matters.
        if let (Change::Default(tool, _), Some(Change::Default(before, _))) =
            (&change, self.waiting[self.sent..].last())
        {
            if tool == before {
                self.waiting.pop();
            }
        }
        self.waiting.push(change);
        self.send_later(cx, SEND_AFTER);
    }

    /// The looks a chart has by now, which may hold new ones.
    pub fn learn(&mut self, cx: &mut Cx, all: &Map<String, Value>) -> bool {
        let known = &self.looks.defaults;
        let newer = all
            .iter()
            .filter(|(tool, look)| known.get(*tool) != Some(look));
        let newer: Vec<_> = newer
            .map(|(tool, look)| (tool.clone(), look.clone()))
            .collect();
        let any = !newer.is_empty();
        for (tool, look) in newer {
            self.change(cx, Change::Default(tool, look));
        }
        any
    }

    fn send_later(&mut self, cx: &mut Cx, seconds: f64) {
        cx.stop_timer(self.timer);
        self.timer = cx.start_timeout(seconds);
    }

    pub fn wants_renewal(&self) -> bool {
        self.client.wants_renewal()
    }

    pub fn renewed(&mut self, cx: &mut Cx, bearer: &str) {
        self.client.renewed(cx, bearer);
    }

    /// Returns whether the looks changed.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event, bearer: Option<&str>) -> bool {
        let mut changed = false;
        if let Some(stored) = self.store.poll(cx, event) {
            if let Some(stored) = Looks::decode(&stored) {
                *self.guest.as_mut().unwrap_or(&mut self.looks) = stored;
                changed = true;
            }
        }
        if self.timer.is_event(event).is_some() && !self.busy {
            if let Some(bearer) = bearer {
                self.load(cx, bearer);
            }
        }
        for (step, answer) in self.client.poll(event) {
            self.busy = false;
            match (step, answer) {
                (Step::Load, Ok(answer)) if answer.status == 200 => {
                    let Ok(found) = serde_json::from_slice::<Value>(&answer.body) else {
                        continue;
                    };
                    self.looks = Looks::read(&found);
                    for change in &self.waiting {
                        self.looks.apply(change);
                    }
                    changed = true;
                    if let Some(bearer) = bearer.filter(|_| !self.waiting.is_empty()) {
                        (self.sent, self.busy) = (self.waiting.len(), true);
                        let body = self.looks.request(&found).to_string().into_bytes();
                        let (tag, put) = (Step::Save, HttpMethod::PUT);
                        self.client
                            .send(cx, bearer.to_string(), tag, put, PATH, body);
                    }
                }
                (Step::Save, Ok(answer)) if answer.status == 200 => {
                    self.waiting.drain(..self.sent);
                    self.sent = 0;
                    if !self.waiting.is_empty() {
                        self.send_later(cx, SEND_AFTER);
                    }
                }
                // Another device was first: what it holds now is the base.
                (Step::Save, Ok(answer)) if answer.status == 409 => {
                    self.sent = 0;
                    self.send_later(cx, SEND_AFTER);
                }
                // Core refuses this content, or has no such place.
                (_, Ok(answer)) if [404, 413, 422].contains(&answer.status) => {
                    self.waiting.clear();
                    self.sent = 0;
                }
                _ => {
                    self.sent = 0;
                    self.send_later(cx, RETRY_AFTER);
                }
            }
        }
        changed
    }
}
