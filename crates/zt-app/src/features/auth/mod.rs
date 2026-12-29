//! Who is signed in. The controller talks to Core and owns the session; the dialog only
//! collects what the user types.
mod dialog;

pub use dialog::{script_mod, LoginAction, LoginDialogWidgetRefExt};

use crate::adapters::{
    core::{Answer, CoreClient},
    local_store::LocalStore,
    transport::{CallId, HttpFailure},
};
use crate::i18n::Message;
use makepad_widgets::*;
use zt_application::auth::{Account, Entry, Policy, Refusal, Session};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Policy,
    Enter(Entry),
    /// Asks whether a restored session is still good.
    Check,
    Refresh,
    SignOut,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthEvent {
    /// Core said whether new accounts can be made here.
    Policy,
    /// Someone is signed in now, by hand or from the last run.
    SignedIn,
    /// The session has a new proof; requests refused with the old one can be sent again.
    Renewed,
    /// The session is over without the user asking for it.
    Ended,
    /// Signing in did not work.
    Failed(Message),
    /// Signing in failed with a host-specific structured error code.
    FailedCode(String),
}

pub struct AuthController {
    core: CoreClient,
    store: LocalStore,
    session: Option<Session>,
    policy: Policy,
    raw_config: serde_json::Value,
    running: Vec<(CallId, Step)>,
    last_failure: Option<&'static str>,
}

impl Default for AuthController {
    fn default() -> Self {
        Self {
            core: CoreClient::default(),
            store: LocalStore::secret("session"),
            session: None,
            policy: Policy::default(),
            raw_config: serde_json::Value::Null,
            running: Vec::new(),
            last_failure: None,
        }
    }
}

impl AuthController {
    pub fn server_address(&self) -> String {
        let base = self.core.display_address();
        match self.last_failure {
            Some(code) => format!("[{code}] {base}"),
            None => base,
        }
    }

    /// The host's own address, for a page of its site such as the terms of use.
    pub fn site_address(&self) -> String {
        self.core.display_address()
    }

    /// Proof of who is asking, for a request of another feature.
    pub fn bearer(&self) -> Option<String> {
        self.session.as_ref().map(Session::bearer)
    }

    /// Gets a fresh session after Core refused a request. Any number of features may ask; one
    /// request runs, and [`AuthEvent::Renewed`] or [`AuthEvent::Ended`] follows.
    pub fn renew(&mut self, cx: &mut Cx) {
        if !self.running.iter().any(|(_, step)| *step == Step::Refresh) {
            self.refresh(cx);
        }
    }

    pub fn account(&self) -> Option<&Account> {
        self.session.as_ref().map(Session::account)
    }

    /// Clears any scheduled deletion marker on the active session.
    pub fn forget_deletion(&mut self) {
        if let Some(session) = self.session.as_mut() {
            session.forget_deletion();
        }
    }

    pub fn policy(&self) -> &Policy {
        &self.policy
    }

    pub fn raw_config(&self) -> &serde_json::Value {
        &self.raw_config
    }

    pub fn restore(&mut self, cx: &mut Cx) {
        self.store.load(cx);
    }

    /// The session of the last run has not been read yet.
    pub fn is_restoring(&self) -> bool {
        self.store.is_loading()
    }

    pub fn ask_policy(&mut self, cx: &mut Cx) {
        if !self.running.iter().any(|(_, step)| *step == Step::Policy) {
            let call = self.core.get(cx, "/api/auth/config", None);
            self.running.push((call, Step::Policy));
        }
    }

    /// Sends a pre-built JSON body for [`Entry::SignIn`] or [`Entry::Register`].
    pub fn enter_body(&mut self, cx: &mut Cx, entry: Entry, body: Vec<u8>) {
        self.cancel_entry(cx);
        let call = self.core.post(cx, entry.path(), body);
        self.running.push((call, Step::Enter(entry)));
    }

    pub fn cancel_entry(&mut self, cx: &mut Cx) {
        self.cancel(cx, |step| matches!(step, Step::Enter(_)));
    }

    pub fn sign_out(&mut self, cx: &mut Cx) {
        if let Some(session) = self.drop_session(cx) {
            let body = session.refresh_body();
            let call = self.core.post(cx, "/api/auth/logout", body);
            self.running.push((call, Step::SignOut));
        }
    }

    fn cancel(&mut self, cx: &mut Cx, which: impl Fn(Step) -> bool) {
        let core = &mut self.core;
        self.running.retain(|(call, step)| {
            let stops = which(*step);
            if stops {
                core.cancel(cx, *call);
            }
            !stops
        });
    }

    /// Forgets the session here and on the device. Answers meant for it no longer arrive.
    fn drop_session(&mut self, cx: &mut Cx) -> Option<Session> {
        self.cancel(cx, |step| matches!(step, Step::Check | Step::Refresh));
        self.store.clear(cx);
        self.session.take()
    }

    fn keep(&mut self, cx: &mut Cx, session: Session) {
        self.store.save(cx, &session.to_stored(self.core.base()));
        self.session = Some(session);
    }

    /// Accepts an externally authenticated session (for example from a host plugin)
    /// and stores it on this device.
    pub fn accept_session(&mut self, cx: &mut Cx, session: Session) {
        self.cancel_entry(cx);
        self.keep(cx, session);
    }

    fn check(&mut self, cx: &mut Cx) {
        if let Some(session) = &self.session {
            let call = self.core.get(cx, "/api/auth/me", Some(session.bearer()));
            self.running.push((call, Step::Check));
        }
    }

    fn refresh(&mut self, cx: &mut Cx) {
        if let Some(session) = &self.session {
            let body = session.refresh_body();
            let call = self.core.post(cx, "/api/auth/refresh", body);
            self.running.push((call, Step::Refresh));
        }
    }

    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event) -> Vec<AuthEvent> {
        let mut events = Vec::new();
        if let Some(stored) = self.store.poll(cx, event) {
            // Someone may have signed in by hand before the disk answered.
            if self.session.is_none() {
                self.session = Session::from_stored(&stored, self.core.base());
                if self.session.is_some() {
                    self.check(cx);
                    events.push(AuthEvent::SignedIn);
                }
            }
        }
        for (call, answer) in self.core.poll(event) {
            let Some(at) = self.running.iter().position(|(id, _)| *id == call) else {
                continue;
            };
            let (_, step) = self.running.swap_remove(at);
            events.extend(self.finish(cx, step, answer));
        }
        events
    }

    fn finish(
        &mut self,
        cx: &mut Cx,
        step: Step,
        answer: Result<Answer, HttpFailure>,
    ) -> Option<AuthEvent> {
        match step {
            Step::Policy => {
                let answer = answer.ok().filter(|answer| answer.status == 200)?;
                self.policy = Policy::decode(&answer.body)?;
                self.raw_config =
                    serde_json::from_slice(&answer.body).unwrap_or(serde_json::Value::Null);
                Some(AuthEvent::Policy)
            }
            Step::Enter(entry) => Some(match answer {
                Ok(answer) if answer.status == 200 => match Session::decode(&answer.body) {
                    Some(session) => {
                        self.last_failure = None;
                        self.keep(cx, session);
                        AuthEvent::SignedIn
                    }
                    None => {
                        self.last_failure = None;
                        AuthEvent::Failed(Message::AuthUnexpected)
                    }
                },
                Ok(answer) => {
                    self.last_failure = None;
                    match Refusal::read(answer.status, &answer.body) {
                        Refusal::Coded(code) => AuthEvent::FailedCode(code),
                        refusal => AuthEvent::Failed(explain(refusal, entry)),
                    }
                }
                Err(failure) => {
                    self.last_failure = Some(failure.code());
                    AuthEvent::Failed(Message::AuthUnreachable)
                }
            }),
            // Without an answer the session stays: the server may only be out of reach.
            Step::Check => {
                let answer = answer.ok()?;
                match Refusal::read(answer.status, &answer.body) {
                    _ if answer.status != 401 => None,
                    Refusal::Locked => self.end(cx),
                    _ => {
                        self.renew(cx);
                        None
                    }
                }
            }
            Step::Refresh => {
                let answer = answer.ok()?;
                if answer.status == 401 || answer.status == 403 {
                    return self.end(cx);
                }
                let renewed = Session::decode(&answer.body).filter(|_| answer.status == 200)?;
                if Some(&renewed.account().id) != self.account().map(|account| &account.id) {
                    return self.end(cx);
                }
                self.keep(cx, renewed);
                Some(AuthEvent::Renewed)
            }
            Step::SignOut => None,
        }
    }

    fn end(&mut self, cx: &mut Cx) -> Option<AuthEvent> {
        self.drop_session(cx);
        Some(AuthEvent::Ended)
    }
}

fn explain(refusal: Refusal, entry: Entry) -> Message {
    match refusal {
        Refusal::WrongCredentials => Message::AuthWrong,
        Refusal::EmailTaken => Message::AuthTaken,
        Refusal::BadForm if entry == Entry::Register => Message::AuthBadRegister,
        Refusal::BadForm => Message::AuthWrong,
        Refusal::Locked => Message::AuthLocked,
        Refusal::RegistrationClosed => Message::AuthClosed,
        Refusal::TooMany => Message::AuthTooMany,
        Refusal::TermsRequired => Message::AuthTermsRequired,
        // Core is away or starting again; a tunnel or proxy answered in its place.
        Refusal::Unexpected(500..) => Message::AuthUnreachable,
        Refusal::SessionEnded | Refusal::Coded(_) | Refusal::Unexpected(_) => {
            Message::AuthUnexpected
        }
    }
}
