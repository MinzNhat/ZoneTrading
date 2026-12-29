//! The app's own notifications on Android: alerts also show in the system's notifications,
//! in front or in the background. The person turns them on in the account menu; the
//! system asks once whether the app may notify.
use crate::adapters::local_store::LocalStore;
use makepad_widgets::*;

/// What the Android side writes each time the app comes to the front: "1" when allowed.
const ALLOWED_FILE: &str = "makepad-notify.allowed";

pub struct AppNotices {
    store: LocalStore,
    on: bool,
    allowed: bool,
    /// What the menu was last told.
    told: Option<Option<bool>>,
}

impl Default for AppNotices {
    fn default() -> Self {
        Self {
            store: LocalStore::new("app_notices"),
            on: false,
            allowed: false,
            told: None,
        }
    }
}

impl AppNotices {
    pub fn load(&mut self, cx: &mut Cx) {
        if cfg!(target_os = "android") {
            self.store.load(cx);
            self.read_allowed(cx);
        }
    }

    /// The switch of the account menu: on, off, or not there at all.
    pub fn shown(&self) -> Option<bool> {
        cfg!(target_os = "android").then_some(self.on && self.allowed)
    }

    fn read_allowed(&mut self, cx: &Cx) {
        let file = cx
            .os_type()
            .get_cache_dir()
            .map(|dir| std::path::Path::new(&dir).join(ALLOWED_FILE));
        let text = file.and_then(|one| std::fs::read_to_string(one).ok());
        self.allowed = text.is_some_and(|one| one.trim() == "1");
    }

    pub fn toggle(&mut self, cx: &mut Cx) {
        if !cfg!(target_os = "android") {
            return;
        }
        self.read_allowed(cx);
        self.on = !(self.on && self.allowed);
        self.store.save(cx, if self.on { b"1" } else { b"0" });
        if self.on && !self.allowed {
            cx.open_url("makepad-notify-allow:", OpenUrlInPlace::No);
        }
    }

    /// Whether the menu's switch must change: the system's answer is read when the app is back
    /// in front.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event) -> bool {
        if let Some(stored) = self.store.poll(cx, event) {
            self.on = stored == b"1";
        }
        if matches!(event, Event::Foreground | Event::Resume) {
            self.read_allowed(cx);
        }
        let now = Some(self.shown());
        let changed = self.told != now;
        self.told = now;
        changed
    }

    /// Shows an alert in the system's notifications, while the switch is on.
    pub fn post(&self, cx: &mut Cx, title: &str, body: &str) {
        if cfg!(target_os = "android") && self.on && self.allowed {
            let text = format!("makepad-notify:{}\n{body}", title.replace('\n', " "));
            cx.open_url(&text, OpenUrlInPlace::No);
        }
    }
}
