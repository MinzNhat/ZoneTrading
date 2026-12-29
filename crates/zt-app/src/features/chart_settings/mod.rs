//! Chart settings in layers (see `docs/settings.md`). The controller keeps them: a guest's on
//! this device, an account's in Core, one change at a time. The dialog only edits.
mod dialog;
mod rows;

pub use dialog::{
    script_mod, ChartSettingsDialogRef, ChartSettingsDialogWidgetRefExt, DialogState,
};
pub use rows::{Level, Section};

use crate::adapters::{local_store::LocalStore, signed::SignedClient};
use makepad_widgets::*;
use zt_application::chart_settings::{Change, ChartSettings, Pending};

const PATH: &str = "/api/profile/chart-settings";
/// Dragging in the colour picker makes many changes; they are sent together.
const SEND_AFTER: f64 = 0.4;
const RETRY_AFTER: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Load,
    Save,
}

/// What the dialog says about the last change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SaveState {
    /// A guest's settings stay on this device.
    #[default]
    OnDevice,
    Saved,
    Saving,
    /// Core could not be reached; it is tried again.
    Waiting,
    /// This Core has no chart settings yet.
    Unsupported,
}

pub struct SettingsController {
    settings: ChartSettings,
    /// A guest's settings while someone is signed in.
    guest: Option<ChartSettings>,
    store: LocalStore,
    client: SignedClient<Step>,
    waiting: Pending,
    /// Under way to Core.
    sent: Option<Pending>,
    timer: Timer,
    request_policy: crate::plugin::RequestPolicy,
    state: SaveState,
    /// One change at a time, after Core refused several together.
    singles: Vec<Pending>,
    /// What an older Core does not know, such as where the drawing toolbar is: kept on this
    /// device and laid over what Core says.
    refused: Pending,
    kept: LocalStore,
    /// Set on signing in: the account's first answer takes the guest's choices where it has none.
    adopt_guest: bool,
}

impl Default for SettingsController {
    fn default() -> Self {
        Self {
            settings: ChartSettings::default(),
            guest: None,
            adopt_guest: false,
            store: LocalStore::new("chart-settings"),
            client: SignedClient::default(),
            waiting: Pending::default(),
            sent: None,
            timer: Timer::empty(),
            request_policy: crate::plugin::RequestPolicy::DEFAULT,
            state: SaveState::OnDevice,
            singles: Vec::new(),
            refused: Pending::default(),
            kept: LocalStore::new("chart-settings-kept"),
        }
    }
}

impl SettingsController {
    pub fn settings(&self) -> &ChartSettings {
        &self.settings
    }

    pub fn state(&self) -> SaveState {
        self.state
    }

    pub fn restore(&mut self, cx: &mut Cx) {
        self.store.load(cx);
        self.kept.load(cx);
    }

    /// The account's own settings replace the guest's, which come back after it leaves.
    pub fn enter(&mut self, cx: &mut Cx, bearer: String) {
        let guest = std::mem::take(&mut self.settings);
        self.guest.get_or_insert(guest);
        self.forget_unsent(cx);
        self.adopt_guest = true;
        self.state = SaveState::Saving;
        self.load(cx, bearer);
    }

    pub fn leave(&mut self, cx: &mut Cx) {
        self.forget_unsent(cx);
        if let Some(guest) = self.guest.take() {
            self.settings = guest;
        }
        self.state = SaveState::OnDevice;
    }

    fn forget_unsent(&mut self, cx: &mut Cx) {
        self.client.stop(cx);
        self.waiting = Pending::default();
        self.sent = None;
        self.singles.clear();
        cx.stop_timer(self.timer);
    }

    fn load(&mut self, cx: &mut Cx, bearer: String) {
        self.client
            .send(cx, bearer, Step::Load, HttpMethod::GET, PATH, Vec::new());
    }

    /// Applies edits of the dialog at once and saves them in the background.
    pub fn edit(&mut self, cx: &mut Cx, changes: Vec<Change>) {
        for change in &changes {
            self.settings.apply(change);
        }
        if self.guest.is_none() {
            self.store.save(cx, &self.settings.encode());
        } else if self.state != SaveState::Unsupported {
            changes
                .into_iter()
                .for_each(|change| self.waiting.add(change));
            self.state = SaveState::Saving;
            self.send_later(cx, SEND_AFTER);
        }
    }

    pub fn set_request_policy(&mut self, policy: crate::plugin::RequestPolicy) {
        self.request_policy = policy;
    }

    fn send_later(&mut self, cx: &mut Cx, seconds: f64) {
        cx.stop_timer(self.timer);
        self.timer = cx.start_timeout(self.request_policy.debounce_seconds(seconds));
    }

    /// One save at a time keeps them in order.
    fn send(&mut self, cx: &mut Cx, bearer: String) {
        if self.sent.is_some() || self.waiting.is_empty() && self.singles.is_empty() {
            return;
        }
        let changes = match self.singles.is_empty() {
            true => std::mem::take(&mut self.waiting),
            false => self.singles.remove(0),
        };
        let body = changes.body();
        self.sent = Some(changes);
        self.client
            .send(cx, bearer, Step::Save, HttpMethod::PATCH, PATH, body);
    }

    pub fn wants_renewal(&self) -> bool {
        self.client.wants_renewal()
    }

    pub fn renewed(&mut self, cx: &mut Cx, bearer: &str) {
        self.client.renewed(cx, bearer);
    }

    /// Returns whether the settings or their state changed.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event, bearer: Option<String>) -> bool {
        let mut changed = false;
        if let Some(kept) = self.kept.poll(cx, event) {
            self.refused = Pending::decode_general(&kept);
            if self.guest.is_some() {
                self.refused.apply_to(&mut self.settings);
            }
            changed = true;
        }
        if let Some(stored) = self.store.poll(cx, event) {
            if let Some(stored) = ChartSettings::decode(&stored) {
                *self.guest.as_mut().unwrap_or(&mut self.settings) = stored;
                changed = true;
            }
        }
        if self.timer.is_event(event).is_some() {
            if let Some(bearer) = bearer.clone() {
                if self.waiting.is_empty() && self.singles.is_empty() {
                    self.load(cx, bearer);
                } else {
                    self.send(cx, bearer);
                }
            }
        }
        for (step, answer) in self.client.poll(event) {
            changed = true;
            let sent = match step {
                Step::Save => self.sent.take(),
                Step::Load => None,
            };
            match answer {
                Ok(answer) if answer.status == 200 => {
                    if let Some(mut settings) = ChartSettings::decode_answer(&answer.body) {
                        // Newer edits that Core has not seen stay on top.
                        if let Some(sent) = &self.sent {
                            sent.apply_to(&mut settings);
                        }
                        self.waiting.apply_to(&mut settings);
                        self.refused.apply_to(&mut settings);
                        if std::mem::take(&mut self.adopt_guest) {
                            // What the guest chose on this device joins the account, never over
                            // what the account chose itself.
                            if let Some(guest) = &self.guest {
                                for change in settings.fill_from(guest) {
                                    self.waiting.add(change);
                                }
                            }
                        }
                        self.settings = settings;
                    }
                    let more = !self.singles.is_empty();
                    self.state = if self.waiting.is_empty() && self.sent.is_none() && !more {
                        SaveState::Saved
                    } else {
                        self.send_later(cx, SEND_AFTER);
                        SaveState::Saving
                    };
                }
                Ok(answer) if answer.status == 404 => self.state = SaveState::Unsupported,
                // Core refused the content: what it holds is the truth.
                Ok(answer) if answer.status == 422 && step == Step::Save => match sent {
                    // Which one? Each goes alone, and only what is refused alone stays here.
                    Some(sent) if sent.len() > 1 => {
                        self.singles.extend(sent.split());
                        self.send_later(cx, SEND_AFTER);
                    }
                    Some(mut sent) => {
                        sent.put_back(std::mem::take(&mut self.refused));
                        self.refused = sent;
                        self.kept.save(cx, &self.refused.encode_general());
                        if !self.singles.is_empty() || !self.waiting.is_empty() {
                            self.send_later(cx, SEND_AFTER);
                        } else {
                            self.state = SaveState::Saved;
                        }
                    }
                    None => {}
                },
                _ => {
                    if let Some(sent) = sent {
                        self.waiting.put_back(sent);
                    }
                    self.state = SaveState::Waiting;
                    self.send_later(cx, RETRY_AFTER);
                }
            }
        }
        changed
    }
}
