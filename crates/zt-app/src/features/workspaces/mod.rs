//! Keeps the workspaces and templates: a guest's on this device, an account's in Core with a
//! draft here. One request at a time reads or writes workspaces; a conflict stops saving until
//! the person decides.
mod library;
mod list;
mod save_template;

pub use library::{LibraryAction, LibraryState, WorkspaceLibraryWidgetRefExt};
pub use save_template::SaveTemplateDialogWidgetRefExt;

use crate::{
    adapters::{
        core::Answer, local_store::LocalStore, random::seed, signed::SignedClient,
        transport::HttpFailure,
    },
    i18n::Message,
};
use makepad_widgets::*;
use serde_json::{json, Value};
use zt_application::workspaces::Record;
use zt_application::workspaces::Save;
use zt_application::workspaces::WorkspaceId;
use zt_application::workspaces::Workspaces;
use zt_core::layout;
use zt_core::layout::Ids;
use zt_core::market::Timeframe;

const DEFAULT_TIMEFRAME: &str = "15m";
const SAVE_AFTER: f64 = 0.8;
/// How often another device's changes are asked for.
const REFRESH_EVERY: f64 = 10.0;
const WORKSPACES: &str = "/api/workspaces";
const TEMPLATES: &str = "/api/layout-templates";

pub fn script_mod(vm: &mut ScriptVm) {
    list::script_mod(vm);
    library::script_mod(vm);
    save_template::script_mod(vm);
}

fn new_tabs() -> Workspaces {
    Workspaces::new(Timeframe::parse(DEFAULT_TIMEFRAME).unwrap(), seed())
}

fn stored_tabs(stored: &Value) -> Option<Workspaces> {
    let timeframe = Timeframe::parse(DEFAULT_TIMEFRAME).unwrap();
    Workspaces::decode(stored, timeframe, seed())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SyncState {
    /// A guest's workspaces stay on this device.
    #[default]
    OnDevice,
    Loading,
    Saving,
    Saved,
    Offline,
    Conflict,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TemplatesState {
    #[default]
    Loading,
    Ready,
    Failed,
}

enum Ask {
    List,
    Save(Save),
    /// Keeps own edits as copies.
    Resolve,
    Delete(WorkspaceId),
    Templates,
    SaveTemplate,
    DeleteTemplate(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    TemplateSaved,
    TemplateNotSaved,
    /// Something to tell in the library.
    Problem(Message),
    /// This many of the guest's workspaces joined the account that signed in, with the
    /// drawings they held by symbol (an account keeps drawings by symbol, not in workspaces).
    GuestMoved(usize, Vec<(String, Vec<Value>)>),
}

pub struct WorkspacesController {
    tabs: Workspaces,
    /// A guest's while someone is signed in.
    guest: Option<Workspaces>,
    /// Set on signing in: once the account's list has come, the guest's workspaces join it.
    adopt_guest: bool,
    owner: Option<String>,
    /// Everything this device keeps: `guest`, `templates` and one entry per account.
    kept: Value,
    store: LocalStore,
    client: SignedClient<Ask>,
    state: SyncState,
    /// A workspace request is under way.
    busy: bool,
    /// Core answered once for this account.
    loaded: bool,
    /// The last list, to skip one that says nothing new.
    heard: Vec<u8>,
    save_timer: Timer,
    refresh_timer: Timer,
    request_policy: crate::plugin::RequestPolicy,
    ids: Ids,
    templates: Vec<Record>,
    templates_state: TemplatesState,
    outcomes: Vec<Outcome>,
    /// Workspaces to delete, in turn, once no other workspace request is under way, and
    /// whether the first has already been tried once against a newer revision.
    deleting: Vec<WorkspaceId>,
    delete_retried: bool,
}

impl Default for WorkspacesController {
    fn default() -> Self {
        Self {
            tabs: new_tabs(),
            guest: None,
            adopt_guest: false,
            owner: None,
            kept: json!({}),
            store: LocalStore::new("workspaces"),
            client: SignedClient::default(),
            state: SyncState::OnDevice,
            busy: false,
            loaded: false,
            heard: Vec::new(),
            save_timer: Timer::empty(),
            refresh_timer: Timer::empty(),
            request_policy: crate::plugin::RequestPolicy::DEFAULT,
            ids: Ids::new(seed()),
            templates: Vec::new(),
            templates_state: TemplatesState::Loading,
            outcomes: Vec::new(),
            deleting: Vec::new(),
            delete_retried: false,
        }
    }
}

impl WorkspacesController {
    pub fn tabs(&self) -> &Workspaces {
        &self.tabs
    }

    pub fn state(&self) -> SyncState {
        self.state
    }

    pub fn templates(&self) -> &[Record] {
        &self.templates
    }

    pub fn templates_state(&self) -> TemplatesState {
        self.templates_state
    }

    pub fn is_guest(&self) -> bool {
        self.owner.is_none()
    }

    pub fn is_loading(&self) -> bool {
        self.store.is_loading()
    }

    pub fn restore(&mut self, cx: &mut Cx) {
        self.store.load(cx);
    }

    pub fn take_outcomes(&mut self) -> Vec<Outcome> {
        std::mem::take(&mut self.outcomes)
    }

    /// Every change of the person goes through here: kept on this device at once, sent soon.
    pub fn edit<T>(&mut self, cx: &mut Cx, change: impl FnOnce(&mut Workspaces) -> T) -> T {
        let result = change(&mut self.tabs);
        self.keep(cx);
        self.save_soon(cx);
        result
    }

    fn keep(&mut self, cx: &mut Cx) {
        // The disk's answer would otherwise be lost under a first, empty one.
        if self.store.is_loading() {
            return;
        }
        match &self.owner {
            Some(owner) => self.kept["accounts"][owner] = self.tabs.encode(),
            None => self.kept["guest"] = self.tabs.encode(),
        }
        self.store.save(cx, self.kept.to_string().as_bytes());
    }

    fn save_soon(&mut self, cx: &mut Cx) {
        cx.stop_timer(self.save_timer);
        let stopped = matches!(self.state, SyncState::Conflict | SyncState::Offline);
        if self.owner.is_none() || !self.loaded || stopped {
            return;
        }
        if self.tabs.has_unsaved() {
            self.state = SyncState::Saving;
            let delay = self.request_policy.debounce_seconds(SAVE_AFTER);
            self.save_timer = cx.start_timeout(delay);
        } else if !self.busy {
            self.state = SyncState::Saved;
        }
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
            cx.stop_timer(self.refresh_timer);
            self.refresh_timer = cx.start_interval(policy.scale_interval(REFRESH_EVERY));
        }
    }

    pub fn enter(&mut self, cx: &mut Cx, owner: String, bearer: String) {
        self.stop(cx);
        let guest = std::mem::replace(&mut self.tabs, new_tabs());
        self.guest.get_or_insert(guest);
        if let Some(tabs) = stored_tabs(&self.kept["accounts"][&owner]) {
            self.tabs = tabs;
        }
        self.owner = Some(owner);
        self.adopt_guest = true;
        self.state = SyncState::Loading;
        self.refresh_timer = cx.start_interval(self.request_policy.scale_interval(REFRESH_EVERY));
        self.ask_list(cx, bearer);
    }

    /// What Core already has does not stay behind on this device.
    pub fn leave(&mut self, cx: &mut Cx) {
        self.stop(cx);
        if let Some(owner) = self.owner.take() {
            let accounts = self.kept["accounts"].as_object_mut();
            if let Some(accounts) = accounts.filter(|_| !self.tabs.has_unsaved()) {
                accounts.remove(&owner);
            }
        }
        self.tabs = self.guest.take().unwrap_or_else(new_tabs);
        self.state = SyncState::OnDevice;
        self.keep(cx);
    }

    fn stop(&mut self, cx: &mut Cx) {
        self.client.stop(cx);
        cx.stop_timer(self.save_timer);
        cx.stop_timer(self.refresh_timer);
        (self.busy, self.loaded) = (false, false);
        self.heard.clear();
        self.deleting.clear();
        self.delete_retried = false;
        self.templates.clear();
        self.templates_state = TemplatesState::Loading;
    }

    fn ask(&mut self, cx: &mut Cx, bearer: String, ask: Ask, path: &str) {
        self.client
            .send(cx, bearer, ask, HttpMethod::GET, path, Vec::new());
    }

    fn ask_list(&mut self, cx: &mut Cx, bearer: String) {
        if !self.busy && self.state != SyncState::Conflict {
            self.busy = true;
            self.ask(cx, bearer, Ask::List, WORKSPACES);
        }
    }

    fn save_next(&mut self, cx: &mut Cx, bearer: String) {
        if self.busy || !self.loaded {
            return;
        }
        let Some(save) = self.tabs.next_save() else {
            return self.delete_next(cx, &bearer);
        };
        self.busy = true;
        let path = format!("{WORKSPACES}/{}", save.record.key);
        let body = save.record.body();
        self.client
            .send(cx, bearer, Ask::Save(save), HttpMethod::PUT, &path, body);
    }

    /// The button beside a sync problem.
    pub fn fix(&mut self, cx: &mut Cx, bearer: Option<String>) {
        let Some(bearer) = bearer else {
            return;
        };
        // Never let a stuck in-flight request swallow the user's explicit fix action.
        if self.busy {
            self.client.stop(cx);
            self.busy = false;
        }
        self.heard.clear();
        cx.stop_timer(self.save_timer);
        if self.state == SyncState::Conflict {
            self.state = SyncState::Loading;
            self.busy = true;
            self.ask(cx, bearer, Ask::Resolve, WORKSPACES);
        } else {
            self.state = SyncState::Loading;
            self.ask_list(cx, bearer);
        }
    }

    /// Whether the library may delete it: only what is stored completely.
    /// Any workspace can go, also one with edits still on their way: those are dropped.
    pub fn can_delete(&self, id: WorkspaceId) -> bool {
        self.tabs.all().iter().any(|one| one.id == id)
    }

    pub fn delete(&mut self, cx: &mut Cx, id: WorkspaceId, bearer: Option<String>) {
        if !self.can_delete(id) {
            return;
        }
        let Some(bearer) = bearer else {
            return self.edit(cx, |tabs| tabs.remove(id));
        };
        self.tabs.drop_edits(id);
        if !self.deleting.contains(&id) {
            self.deleting.push(id);
        }
        self.delete_next(cx, &bearer);
    }

    /// Sends the next delete when no other workspace request is under way, so a save answered
    /// meanwhile can never make it collide with a revision it did not know.
    fn delete_next(&mut self, cx: &mut Cx, bearer: &str) {
        while !self.busy {
            let Some(&id) = self.deleting.first() else {
                return;
            };
            let Some(one) = self.tabs.all().iter().find(|one| one.id == id) else {
                self.deleting.remove(0);
                self.delete_retried = false;
                continue;
            };
            if one.revision == 0 {
                // Core never had it.
                self.deleting.remove(0);
                self.delete_retried = false;
                self.edit(cx, |tabs| tabs.remove(id));
                continue;
            }
            let path = format!("{WORKSPACES}/{}", one.key);
            let revision = one.revision;
            self.busy = true;
            self.client
                .delete(cx, bearer.to_string(), Ask::Delete(id), &path, revision);
            return;
        }
    }

    pub fn open_templates(&mut self, cx: &mut Cx, bearer: Option<String>) {
        match bearer {
            Some(bearer) => {
                if self.templates_state == TemplatesState::Failed {
                    self.templates_state = TemplatesState::Loading;
                }
                self.ask(cx, bearer, Ask::Templates, TEMPLATES);
            }
            None => {
                let stored = self.kept["templates"].to_string();
                self.templates = Record::decode_templates(stored.as_bytes()).unwrap_or_default();
                self.templates_state = TemplatesState::Ready;
            }
        }
    }

    pub fn save_template(&mut self, cx: &mut Cx, name: &str, bearer: Option<String>) {
        let record = Record {
            key: self.ids.create(),
            revision: 0,
            document: layout::template(name, self.tabs.active().layout()),
        };
        match bearer {
            Some(bearer) => {
                let path = format!("{TEMPLATES}/{}", record.key);
                let body = record.body();
                self.client
                    .send(cx, bearer, Ask::SaveTemplate, HttpMethod::PUT, &path, body);
            }
            None => {
                self.open_templates(cx, None);
                self.templates.push(record);
                self.keep_templates(cx);
                self.outcomes.push(Outcome::TemplateSaved);
            }
        }
    }

    fn keep_templates(&mut self, cx: &mut Cx) {
        self.kept["templates"] = self.templates.iter().map(Record::encode).collect();
        self.keep(cx);
    }

    pub fn delete_template(&mut self, cx: &mut Cx, key: &str, bearer: Option<String>) {
        let Some(record) = self.templates.iter().find(|one| one.key == key) else {
            return;
        };
        match bearer {
            Some(bearer) => {
                let (path, revision) = (format!("{TEMPLATES}/{key}"), record.revision);
                let ask = Ask::DeleteTemplate(key.to_string());
                self.client.delete(cx, bearer, ask, &path, revision);
            }
            None => {
                self.templates.retain(|one| one.key != key);
                self.keep_templates(cx);
            }
        }
    }

    pub fn wants_renewal(&self) -> bool {
        self.client.wants_renewal()
    }

    pub fn renewed(&mut self, cx: &mut Cx, bearer: &str) {
        self.client.renewed(cx, bearer);
    }

    /// Returns whether anything changed.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event, bearer: Option<String>) -> bool {
        let mut changed = false;
        let waited = self.store.is_loading();
        if let Some(stored) = self.store.poll(cx, event) {
            if let Ok(kept @ Value::Object(_)) = serde_json::from_slice(&stored) {
                self.take_kept(kept);
            }
        }
        changed |= waited && !self.store.is_loading();
        let bearer_for_take = bearer.clone();
        if let Some(bearer) = bearer {
            if self.save_timer.is_event(event).is_some() {
                self.save_next(cx, bearer.clone());
            }
            let back = matches!(event, Event::WindowGotFocus(_) | Event::Foreground);
            let ticked = !self.request_policy.pause_background_polls
                && self.refresh_timer.is_event(event).is_some();
            if back || ticked {
                self.ask_list(cx, bearer);
            }
        }
        for (ask, answer) in self.client.poll(event) {
            changed |= self.take(cx, ask, answer, bearer_for_take.as_deref());
        }
        changed
    }

    fn take_kept(&mut self, kept: Value) {
        self.kept = kept;
        let guest = stored_tabs(&self.kept["guest"]);
        let Some(owner) = &self.owner else {
            self.tabs = guest.unwrap_or_else(new_tabs);
            return;
        };
        self.guest = guest;
        if let Some(tabs) = stored_tabs(&self.kept["accounts"][owner]) {
            if !self.loaded && !self.tabs.has_unsaved() {
                self.tabs = tabs;
            }
        }
    }

    fn take(
        &mut self,
        cx: &mut Cx,
        ask: Ask,
        answer: Result<Answer, HttpFailure>,
        bearer: Option<&str>,
    ) -> bool {
        let (status, body) = match answer {
            Ok(answer) => (answer.status, answer.body),
            Err(_) => (0, Vec::new()),
        };
        let good = (200..300).contains(&status);
        match ask {
            Ask::List | Ask::Resolve => {
                self.busy = false;
                let calm = self.state == SyncState::Saved && !self.tabs.has_unsaved();
                if good && calm && body == self.heard {
                    return false;
                }
                let records = Record::decode_workspaces(&body).filter(|_| good);
                let Some(records) = records else {
                    return self.fail(SyncState::Offline);
                };
                self.heard = body;
                self.loaded = true;
                let conflict = if matches!(ask, Ask::Resolve) {
                    self.tabs.keep_copies(records);
                    false
                } else {
                    self.tabs.merge(records)
                };
                if std::mem::take(&mut self.adopt_guest) {
                    // The guest's work moves into the account once; the guest starts afresh.
                    if let Some(guest) = self.guest.replace(new_tabs()) {
                        let drawings = guest
                            .changed()
                            .flat_map(|one| layout::all_drawings(one.layout()))
                            .collect();
                        let moved = self.tabs.adopt(&guest);
                        if moved > 0 {
                            self.kept["guest"] = Value::Null;
                            self.outcomes.push(Outcome::GuestMoved(moved, drawings));
                        }
                    }
                }
                self.state = if conflict {
                    SyncState::Conflict
                } else {
                    SyncState::Saved
                };
                self.keep(cx);
                self.save_soon(cx);
                if let Some(bearer) = bearer {
                    self.delete_next(cx, bearer);
                }
            }
            Ask::Save(save) => {
                self.busy = false;
                self.heard.clear();
                let record = Record::decode_workspace(&body).filter(|_| good);
                let Some(record) = record else {
                    if status == 409 {
                        // Recheck the server list first: if the server already holds the same
                        // document (e.g. a previous save's response was lost), merge() adopts
                        // the newer revision cleanly without a false conflict.
                        if let Some(bearer) = bearer {
                            self.busy = true;
                            self.ask(cx, bearer.to_string(), Ask::List, WORKSPACES);
                            return true;
                        }
                        return self.fail(SyncState::Conflict);
                    }
                    return self.fail(SyncState::Offline);
                };
                self.tabs.saved(&save, record);
                self.keep(cx);
                self.save_soon(cx);
                if let Some(bearer) = bearer {
                    self.delete_next(cx, bearer);
                }
            }
            Ask::Delete(id) if good => {
                self.busy = false;
                self.heard.clear();
                self.deleting.retain(|one| *one != id);
                self.delete_retried = false;
                self.edit(cx, |tabs| tabs.remove(id));
            }
            Ask::Delete(id) => {
                self.busy = false;
                let again = (status == 409 || status == 0) && !self.delete_retried;
                match bearer.filter(|_| again) {
                    // Core holds a newer revision (or the answer was lost): learn it, then try
                    // once more.
                    Some(bearer) => {
                        self.delete_retried = true;
                        self.heard.clear();
                        self.busy = true;
                        self.ask(cx, bearer.to_string(), Ask::List, WORKSPACES);
                    }
                    None => {
                        self.deleting.retain(|one| *one != id);
                        self.delete_retried = false;
                        let problem = Outcome::Problem(Message::WorkspaceNotDeleted);
                        self.outcomes.push(problem);
                    }
                }
            }
            Ask::Templates => match Record::decode_templates(&body).filter(|_| good) {
                Some(templates) => {
                    self.templates = templates;
                    self.templates_state = TemplatesState::Ready;
                }
                None => self.templates_state = TemplatesState::Failed,
            },
            Ask::SaveTemplate => self.outcomes.push(if good {
                Outcome::TemplateSaved
            } else {
                Outcome::TemplateNotSaved
            }),
            Ask::DeleteTemplate(key) if good => self.templates.retain(|one| one.key != key),
            Ask::DeleteTemplate(_) => {
                let conflict = status == 409;
                if conflict {
                    self.templates_state = TemplatesState::Failed;
                }
                self.outcomes.push(Outcome::Problem(if conflict {
                    Message::TemplateChanged
                } else {
                    Message::TemplateNotDeleted
                }));
            }
        }
        true
    }

    fn fail(&mut self, state: SyncState) -> bool {
        let changed = self.state != state;
        self.state = state;
        changed
    }
}
