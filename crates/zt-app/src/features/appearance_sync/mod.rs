//! An account's look of the app (theme, accent, language, time zone, toolbar timeframes) among
//! its preferences on the host, so every device it signs in on looks the same. A guest's stays
//! on this device only. The device keeps its own copy too; the host's wins when signing in,
//! and a device that finds none there gives its own.
use crate::adapters::signed::SignedClient;
use makepad_widgets::*;
use serde_json::{json, Value};

const PATH: &str = "/api/profile/preferences";
/// Where in the preferences document the look is kept, beside the other namespaces.
const PLACE: [&str; 3] = ["document", "namespaces", "appearance"];
/// Changes this close together (a dragged colour) go to the host in one request.
const QUIET: f64 = 0.8;
const RETRY: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Load,
    Save,
}

#[derive(Default)]
pub struct AppearanceSync {
    client: SignedClient<Step>,
    bearer: Option<String>,
    /// What the host has, as last read or written.
    known: Option<Value>,
    /// What this device wants the host to have, not sent yet.
    wanted: Option<Value>,
    /// What is on its way to the host.
    sending: Option<Value>,
    /// The first read after signing in: what it finds is taken.
    first: bool,
    busy: bool,
    timer: Timer,
    request_policy: crate::plugin::RequestPolicy,
}

/// The look an account has on the host; `None` when it never saved one.
fn read(answer: &Value) -> Option<Value> {
    let found = PLACE.iter().try_fold(answer, |at, step| at.get(*step))?;
    found.is_object().then(|| found.clone())
}

impl AppearanceSync {
    pub fn enter(&mut self, cx: &mut Cx, bearer: String) {
        self.leave(cx);
        self.bearer = Some(bearer);
        self.first = true;
        self.load(cx);
    }

    pub fn leave(&mut self, cx: &mut Cx) {
        self.client.stop(cx);
        cx.stop_timer(self.timer);
        *self = Self::default();
    }

    pub fn renewed(&mut self, cx: &mut Cx, bearer: &str) {
        self.bearer = Some(bearer.to_string());
        self.client.renewed(cx, bearer);
    }

    pub fn wants_renewal(&self) -> bool {
        self.client.wants_renewal()
    }

    pub fn set_request_policy(&mut self, policy: crate::plugin::RequestPolicy) {
        self.request_policy = policy;
    }

    /// The device's look now; sent unless the host has it already.
    pub fn put(&mut self, cx: &mut Cx, look: Value) {
        if self.bearer.is_none() || self.known.as_ref() == Some(&look) {
            self.wanted = None;
            return;
        }
        self.wanted = Some(look);
        if !self.first {
            cx.stop_timer(self.timer);
            self.timer = cx.start_timeout(self.request_policy.debounce_seconds(QUIET));
        }
    }

    fn load(&mut self, cx: &mut Cx) {
        let Some(bearer) = self.bearer.clone() else {
            return;
        };
        self.busy = true;
        self.client
            .send(cx, bearer, Step::Load, HttpMethod::GET, PATH, Vec::new());
    }

    /// Writes what is wanted among everything else the host's document holds.
    fn save(&mut self, cx: &mut Cx, answer: &Value, look: &Value) {
        let Some(bearer) = self.bearer.clone() else {
            return;
        };
        let mut document = answer.clone();
        let mut place = &mut document;
        for step in PLACE {
            if !place[step].is_object() {
                place[step] = json!({});
            }
            place = &mut place[step];
        }
        *place = look.clone();
        self.sending = Some(look.clone());
        let body = json!({ "revision": document["revision"], "document": document["document"] });
        self.busy = true;
        let body = body.to_string().into_bytes();
        self.client
            .send(cx, bearer, Step::Save, HttpMethod::PUT, PATH, body);
    }

    /// The look to take from the host, when signing in found one.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event) -> Option<Value> {
        let mut taken = None;
        if self.timer.is_event(event).is_some()
            && !self.busy
            && (self.wanted.is_some() || self.first)
        {
            self.load(cx);
        }
        for (step, answer) in self.client.poll(event) {
            self.busy = false;
            match (step, answer) {
                (Step::Load, Ok(answer)) if answer.status == 200 => {
                    let Ok(found) = serde_json::from_slice::<Value>(&answer.body) else {
                        continue;
                    };
                    let held = read(&found);
                    if std::mem::take(&mut self.first) {
                        if let Some(held) = held.clone() {
                            // The account's look wins over this device's when signing in.
                            self.wanted = None;
                            taken = Some(held);
                        }
                    }
                    self.known = held;
                    match self.wanted.take() {
                        Some(look) if self.known.as_ref() != Some(&look) => {
                            self.save(cx, &found, &look);
                        }
                        _ => {}
                    }
                }
                (Step::Save, Ok(answer)) if answer.status == 200 => {
                    self.known = self.sending.take();
                    if self.wanted.is_some() {
                        cx.stop_timer(self.timer);
                        self.timer = cx.start_timeout(QUIET);
                    }
                }
                // Another device was first: read again and write over what it holds now.
                (Step::Save, Ok(answer)) if answer.status == 409 => {
                    if self.wanted.is_none() {
                        self.wanted = self.sending.take();
                    }
                    self.load(cx);
                }
                (_, Ok(answer)) if [404, 413, 422].contains(&answer.status) => {
                    self.wanted = None;
                    self.sending = None;
                }
                _ => {
                    if self.wanted.is_none() {
                        self.wanted = self.sending.take();
                    }
                    cx.stop_timer(self.timer);
                    self.timer = cx.start_timeout(RETRY);
                }
            }
        }
        taken
    }
}
