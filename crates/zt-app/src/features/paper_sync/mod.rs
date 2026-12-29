//! The device paper book of a signed-in account, kept on the host too, so every device of the
//! account sees the same book. The device stays the first copy: each change is saved here at
//! once and reaches the host a few seconds after the last one, in one request. The host's
//! revision guards the book: a write that finds the book changed elsewhere never replaces it;
//! the host's book is taken instead and the app says so.
use crate::adapters::signed::SignedClient;
use makepad_widgets::*;
use zt_protocol::profile::{PaperBookDocument, PaperBookResponse, PaperBookWrite};

const PATH: &str = "/api/profile/paper";
/// Changes this close together go to the host in one request.
const QUIET: f64 = 4.0;
/// Coming back to the app asks the host again, at most this often.
const RECHECK: f64 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    Load,
    Save,
}

/// What the app does after an answer.
#[derive(Debug, PartialEq)]
pub enum PaperSyncEvent {
    /// The host's book replaces the device's. `conflict`: both had changed.
    Adopt {
        book: String,
        revision: u64,
        conflict: bool,
    },
    /// The host has the device's book at this revision.
    Synced { revision: u64 },
}

#[derive(Default)]
pub struct PaperSync {
    client: SignedClient<Ask>,
    owner: String,
    bearer: Option<String>,
    /// The host revision this device's book agrees with.
    revision: u64,
    /// The newest book the host does not have yet.
    pending: Option<String>,
    /// The book of the write on its way.
    sending: Option<String>,
    busy: bool,
    /// The host answered, or does not keep books (an older host).
    ready: bool,
    off: bool,
    timer: Timer,
    request_policy: crate::plugin::RequestPolicy,
    checked: f64,
}

impl PaperSync {
    /// Who trades now. Only a signed-in account on a host with device books is synced:
    /// `local` is the book this device kept for it, `revision` the host's when they last
    /// agreed and `dirty` whether it changed since.
    #[allow(clippy::too_many_arguments)]
    pub fn set_owner(
        &mut self,
        cx: &mut Cx,
        owner: &str,
        bearer: Option<&str>,
        local: Option<&str>,
        revision: u64,
        dirty: bool,
    ) {
        let bearer = bearer.filter(|_| !owner.is_empty());
        if self.owner == owner && self.bearer.is_some() == bearer.is_some() {
            self.bearer = bearer.map(str::to_string);
            return;
        }
        self.client.stop(cx);
        cx.stop_timer(self.timer);
        *self = Self {
            owner: owner.to_string(),
            bearer: bearer.map(str::to_string),
            revision,
            pending: dirty.then(|| local.map(str::to_string)).flatten(),
            ..Self::default()
        };
        // A book this device has and the host may not: offered when the host has none.
        if !dirty {
            self.sending = local.map(str::to_string);
        }
        self.load(cx);
    }

    /// A change the host does not have yet.
    pub fn unsent(&self) -> bool {
        self.pending.is_some() || (self.sending.is_some() && self.busy)
    }

    pub fn wants_renewal(&self) -> bool {
        self.client.wants_renewal()
    }

    pub fn renewed(&mut self, cx: &mut Cx, bearer: &str) {
        self.bearer = Some(bearer.to_string());
        self.client.renewed(cx, bearer);
    }

    pub fn set_request_policy(&mut self, policy: crate::plugin::RequestPolicy) {
        self.request_policy = policy;
    }

    /// The device book changed: it goes to the host once changes pause.
    pub fn changed(&mut self, cx: &mut Cx, book: String) {
        if self.bearer.is_none() || self.off {
            return;
        }
        self.pending = Some(book);
        cx.stop_timer(self.timer);
        self.timer = cx.start_timeout(self.request_policy.debounce_seconds(QUIET));
    }

    /// Back in the app: another device may have traded meanwhile.
    pub fn recheck(&mut self, cx: &mut Cx) {
        let now = Cx::time_now();
        if !self.ready || self.busy || now - self.checked <= RECHECK {
            return;
        }
        match self.pending.is_some() {
            // A write that failed (offline) is sent again.
            true => {
                self.checked = now;
                self.save(cx);
            }
            false => self.load(cx),
        }
    }

    fn load(&mut self, cx: &mut Cx) {
        let Some(bearer) = self.bearer.clone() else {
            return;
        };
        self.busy = true;
        self.checked = Cx::time_now();
        self.client
            .send(cx, bearer, Ask::Load, HttpMethod::GET, PATH, Vec::new());
    }

    fn save(&mut self, cx: &mut Cx) {
        let (Some(bearer), Some(book)) = (self.bearer.clone(), self.pending.take()) else {
            return;
        };
        let body = PaperBookWrite {
            revision: self.revision,
            document: PaperBookDocument {
                book: Some(book.clone()),
            },
        };
        self.busy = true;
        self.sending = Some(book);
        self.client.send(
            cx,
            bearer,
            Ask::Save,
            HttpMethod::PUT,
            PATH,
            serde_json::to_vec(&body).unwrap_or_default(),
        );
    }

    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event) -> Vec<PaperSyncEvent> {
        let mut out = Vec::new();
        if self.timer.is_event(event).is_some() && !self.busy && self.ready {
            self.save(cx);
        }
        if matches!(
            event,
            Event::Foreground | Event::Resume | Event::WindowGotFocus(_)
        ) {
            self.recheck(cx);
        }
        for (ask, answer) in self.client.poll(event) {
            self.busy = false;
            let answer = match answer {
                Ok(answer) if answer.status == 200 || answer.status == 409 => answer,
                Ok(answer) if answer.status == 404 || answer.status == 405 => {
                    // A host that keeps no books: the device's copy is the only one.
                    (self.off, self.ready, self.pending) = (true, true, None);
                    continue;
                }
                // Offline or refused: the book waits on the device for the next change.
                _ => {
                    if ask == Ask::Save {
                        self.pending = self.pending.take().or(self.sending.take());
                    }
                    self.ready = true;
                    continue;
                }
            };
            let found: PaperBookResponse = serde_json::from_slice(&answer.body).unwrap_or_default();
            let revision = found.revision;
            match (ask, answer.status) {
                (Ask::Save, 200) => {
                    self.revision = revision;
                    self.sending = None;
                    out.push(PaperSyncEvent::Synced { revision });
                }
                (Ask::Save, _) => {
                    // Changed elsewhere: read it, then decide.
                    self.pending = self.pending.take().or(self.sending.take());
                    self.load(cx);
                }
                (Ask::Load, _) => {
                    self.ready = true;
                    let host = found.document.book;
                    let offered = self.sending.take();
                    match host {
                        None => {
                            // The host has no book yet: this device's goes up.
                            self.pending = self.pending.take().or(offered);
                        }
                        Some(book) if revision != self.revision => {
                            let conflict = self.pending.take().is_some();
                            self.revision = revision;
                            out.push(PaperSyncEvent::Adopt {
                                book,
                                revision,
                                conflict,
                            });
                        }
                        Some(_) => {}
                    }
                }
            }
            if !self.busy && self.pending.is_some() {
                self.save(cx);
            }
        }
        out
    }
}
