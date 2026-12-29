//! Accounts and MT5: the sources this host shares, and the user's own MT5. That MT5 is connected
//! from the Web or the Windows app, and belongs to the account: the phone uses the same one.
mod dialog;
mod journal;
mod links;

pub use dialog::{
    script_mod, ConnectionsAction, ConnectionsDialogWidgetRefExt, DialogState, MapState,
};

use crate::adapters::{
    connector_program, core::CoreClient, signed::SignedClient, transport::CallId,
};
use makepad_widgets::*;
use zt_core::market::connections::{decode, Apps, Connections, PairingCode, Source};

const PATH: &str = "/api/connector";
const PROGRAM: &str = "/api/apps/connector";
const APPS: &str = "/api/apps";
/// How often the open dialog looks again.
const REFRESH_EVERY: f64 = 5.0;
/// While the dialog is closed: a connector started later still shows up in the charts.
const CLOSED_REFRESH_EVERY: f64 = 90.0;

/// MT5 has no version for phones that other programs can reach.
pub const CAN_ADD: bool = !cfg!(target_os = "android");
/// The Web version offers the apps of this host.
pub const OFFERS_APPS: bool = cfg!(target_arch = "wasm32");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    List,
    Pair,
    Remove,
}

#[derive(Default)]
pub struct ConnectionsController {
    sources: Option<Vec<Source>>,
    own: Option<Connections>,
    code: Option<PairingCode>,
    /// The code is for the MT5 on this computer, whose program speaks this language.
    for_here: Option<&'static str>,
    apps: Apps,
    asking_apps: Option<CallId>,
    /// How many connections there were when the code was made.
    before_code: usize,
    failed: bool,
    /// The host has no connector service (it answers its list with 404): nothing to link.
    unsupported: bool,
    open: bool,
    timer: Timer,
    expiry: Timer,
    shared: CoreClient,
    asking: Option<CallId>,
    client: SignedClient<Step>,
    listing: bool,
}

impl ConnectionsController {
    pub fn sources(&self) -> Option<&[Source]> {
        self.sources.as_deref()
    }

    pub fn own(&self) -> Option<&Connections> {
        self.own.as_ref()
    }

    pub fn code(&self) -> Option<&str> {
        self.code.as_ref().map(|code| code.code.as_str())
    }

    pub fn apps(&self) -> Apps {
        self.apps
    }

    /// The last request did not work.
    pub fn failed(&self) -> bool {
        self.failed
    }

    /// The host does not link connectors at all.
    pub fn unsupported(&self) -> bool {
        self.unsupported
    }

    pub fn open(&mut self, cx: &mut Cx, bearer: Option<String>) {
        self.open = true;
        self.failed = false;
        if OFFERS_APPS && self.asking_apps.is_none() {
            self.asking_apps = Some(self.shared.get(cx, APPS, None));
        }
        self.look(cx, bearer);
    }

    pub fn close(&mut self, cx: &mut Cx) {
        self.open = false;
        cx.stop_timer(self.timer);
    }

    /// Re-queries `/api/market/sources` and online personal connectors immediately (e.g. on Retry).
    pub fn refresh(&mut self, cx: &mut Cx, bearer: Option<String>) {
        self.look(cx, bearer);
    }

    /// Another account, or none: nothing of the last one stays.
    pub fn change_account(&mut self, cx: &mut Cx, bearer: Option<String>) {
        self.client.stop(cx);
        self.listing = false;
        self.own = None;
        self.forget_code(cx);
        if self.open || bearer.is_some() {
            self.look(cx, bearer);
        }
    }

    fn forget_code(&mut self, cx: &mut Cx) {
        self.code = None;
        cx.stop_timer(self.expiry);
    }

    fn look(&mut self, cx: &mut Cx, bearer: Option<String>) {
        cx.stop_timer(self.timer);
        let every = if self.open {
            REFRESH_EVERY
        } else {
            CLOSED_REFRESH_EVERY
        };
        self.timer = cx.start_timeout(every);
        if self.asking.is_none() {
            let call = self.shared.get(cx, "/api/market/sources", bearer.clone());
            self.asking = Some(call);
        }
        if let Some(bearer) = bearer.filter(|_| !self.listing) {
            self.listing = true;
            self.send(cx, bearer, Step::List, HttpMethod::GET, PATH);
        }
    }

    fn send(&mut self, cx: &mut Cx, bearer: String, step: Step, method: HttpMethod, path: &str) {
        self.client.send(cx, bearer, step, method, path, Vec::new());
    }

    /// With `for_here`, a language, the connector program on this computer opens with the code.
    pub fn ask_code(&mut self, cx: &mut Cx, bearer: String, for_here: Option<&'static str>) {
        self.for_here = for_here;
        self.before_code = self.own.as_ref().map_or(0, |own| own.connectors.len());
        let path = format!("{PATH}/pairing");
        self.send(cx, bearer, Step::Pair, HttpMethod::POST, &path);
    }

    pub fn remove(&mut self, cx: &mut Cx, bearer: String, id: &str) {
        let path = format!("{PATH}/{id}");
        self.send(cx, bearer, Step::Remove, HttpMethod::DELETE, &path);
    }

    pub fn download(&self, cx: &mut Cx) {
        let url = format!("{}{PROGRAM}", self.shared.base());
        cx.open_url(&url, OpenUrlInPlace::Yes);
    }

    pub fn download_app(&self, cx: &mut Cx, platform: &str) {
        cx.open_url(&format!("{APPS}/{platform}"), OpenUrlInPlace::Yes);
    }

    pub fn wants_renewal(&self) -> bool {
        self.client.wants_renewal()
    }

    pub fn renewed(&mut self, cx: &mut Cx, bearer: &str) {
        self.client.renewed(cx, bearer);
    }

    /// Returns whether there is something new to show.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event, bearer: Option<String>) -> bool {
        let mut changed = false;
        if self.timer.is_event(event).is_some() && (self.open || bearer.is_some()) {
            self.look(cx, bearer.clone());
        }
        if self.expiry.is_event(event).is_some() {
            self.forget_code(cx);
            changed = true;
        }
        for (call, answer) in self.shared.poll(event) {
            if Some(call) == self.asking_apps {
                self.asking_apps = None;
                let answer = answer.ok().filter(|answer| answer.status == 200);
                self.apps = answer
                    .and_then(|answer| decode(&answer.body))
                    .unwrap_or_default();
                changed = true;
            } else if Some(call) == self.asking {
                self.asking = None;
                let sources = answer
                    .ok()
                    .filter(|answer| answer.status == 200)
                    .and_then(|answer| decode(&answer.body));
                self.failed = sources.is_none();
                self.sources = sources.or(self.sources.take());
                changed = true;
            }
        }
        for (step, answer) in self.client.poll(event) {
            changed = true;
            let answer = answer.ok();
            if step == Step::List {
                // A host without the service is not a failure: it is said once, calmly.
                self.unsupported = answer.as_ref().is_some_and(|answer| answer.status == 404);
                if self.unsupported {
                    self.listing = false;
                    continue;
                }
            }
            let answer = answer.filter(|answer| answer.status < 300);
            self.failed = answer.is_none();
            let body = answer.map(|answer| answer.body).unwrap_or_default();
            match step {
                Step::List => {
                    self.listing = false;
                    if let Some(own) = decode::<Connections>(&body) {
                        // The code has done its work once its computer shows up.
                        if self.code.is_some() && own.connectors.len() > self.before_code {
                            self.forget_code(cx);
                        }
                        self.own = Some(own);
                    }
                }
                Step::Pair => {
                    self.code = decode::<PairingCode>(&body);
                    cx.stop_timer(self.expiry);
                    if let Some(code) = &self.code {
                        self.expiry = cx.start_timeout(f64::from(code.expires_in));
                    }
                    // Not opened: the code stays on screen to be pasted by hand.
                    let opened = self
                        .for_here
                        .zip(self.code())
                        .is_some_and(|(language, code)| {
                            connector_program::open(Some(code), language)
                        });
                    if opened {
                        self.forget_code(cx);
                    }
                }
                Step::Remove => {
                    if let Some(bearer) = bearer.clone() {
                        self.listing = false;
                        self.look(cx, Some(bearer));
                    }
                }
            }
        }
        changed
    }
}
