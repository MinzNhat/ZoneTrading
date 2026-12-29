//! Zoni's walk through the main screen: shown once to every account on this device, and again
//! from the ? button (or the settings menu on a phone).
use super::App;
use crate::adapters::local_store::LocalStore;
use crate::features::auth::LoginDialogWidgetRefExt;
use crate::i18n::Message;
use makepad_widgets::*;
use zt_ui::components::{GuideAction, GuideStep, GuideWords, Mood, ZtGuideWidgetRefExt};

pub(in crate::app) struct TourDesk {
    /// The accounts that already met Zoni on this device.
    pub(in crate::app) tour_store: LocalStore,
    pub(in crate::app) tour_seen: Option<Vec<String>>,
    pub(in crate::app) tour_targets: Vec<Option<&'static [LiveId]>>,
    pub(in crate::app) tour_timer: Timer,
}

impl Default for TourDesk {
    fn default() -> Self {
        Self {
            tour_store: LocalStore::new("tour"),
            tour_seen: Default::default(),
            tour_targets: Default::default(),
            tour_timer: Default::default(),
        }
    }
}

/// Every step: its words and the control it points at (`None` puts the card in the middle).
const STEPS: [(&str, Option<&[LiveId]>, Mood); 14] = [
    ("hello", None, Mood::Wave),
    ("search", Some(ids!(navbar.search)), Mood::Point),
    ("workspaces", Some(ids!(navbar.workspaces)), Mood::Point),
    ("intervals", Some(ids!(intervals)), Mood::Point),
    ("kind", Some(ids!(kind_pick)), Mood::Point),
    ("indicators", Some(ids!(indicator_menu)), Mood::Point),
    ("drawing", Some(ids!(drawing_rail)), Mood::Point),
    ("replay", Some(ids!(replay_open)), Mood::Point),
    ("layout", Some(ids!(arrangement)), Mood::Point),
    ("chart", Some(ids!(charts)), Mood::Point),
    ("trade", Some(ids!(trade_open)), Mood::Point),
    ("accounts", Some(ids!(navbar.accounts)), Mood::Point),
    ("settings", Some(ids!(navbar.settings_button)), Mood::Point),
    ("again", Some(ids!(navbar.tour)), Mood::Wave),
];

impl App {
    /// The control a step points at, when it is on screen.
    fn tour_place(&self, cx: &mut Cx, path: &[LiveId]) -> Option<Rect> {
        let widget = self.ui.widget(cx, path);
        if !widget.visible() {
            return None;
        }
        let area = widget.area();
        let rect = area.rect(cx);
        (area.is_valid(cx) && rect.size.x > 0.0 && rect.size.y > 0.0).then_some(rect)
    }

    pub(super) fn open_tour(&mut self, cx: &mut Cx) {
        if self.ui.login_dialog(cx, ids!(login)).is_open(cx) {
            // Signed in while the dialog closes: try again in a moment.
            self.tour.tour_timer = cx.start_timeout(1.0);
            return;
        }
        let locale = self.locale;
        let mut steps = Vec::new();
        let mut targets = Vec::new();
        for (id, path, mood) in STEPS {
            let mut path = path;
            // A phone keeps the guide in the settings menu.
            if id == "again" && path.is_some_and(|path| self.tour_place(cx, path).is_none()) {
                path = Some(ids!(navbar.settings_button));
            }
            if let Some(path) = path {
                if self.tour_place(cx, path).is_none() && id != "again" {
                    continue;
                }
            }
            let (title, text) = locale.tour_step(id);
            steps.push(GuideStep {
                title: title.into(),
                text: text.into(),
                mood,
                action: false,
            });
            targets.push(path);
        }
        self.tour.tour_targets = targets;
        let say = |message| locale.text(message).to_string();
        let words = GuideWords {
            count: say(Message::GuideCount),
            skip: say(Message::GuideSkip),
            back: say(Message::GuideBack),
            next: say(Message::GuideNext),
            done: say(Message::GuideDone),
            act: say(Message::GuideAct),
        };
        self.ui.zt_guide(cx, ids!(main_tour)).open(cx, steps, words);
    }

    pub(super) fn handle_tour(&mut self, cx: &mut Cx, actions: &Actions) {
        for action in self.ui.zt_guide(cx, ids!(main_tour)).actions(actions) {
            if let GuideAction::Look(step) = action {
                let path = self.tour.tour_targets.get(step).copied().flatten();
                let place = path.and_then(|path| self.tour_place(cx, path));
                self.ui.zt_guide(cx, ids!(main_tour)).point(cx, place);
            }
        }
    }

    /// The first time an account is signed in on this device, Zoni greets it.
    pub(super) fn greet_once(&mut self, cx: &mut Cx, owner: &str) {
        let Some(seen) = self.tour.tour_seen.as_mut() else {
            return;
        };
        if owner.is_empty() || seen.iter().any(|one| one == owner) {
            return;
        }
        // Not under the sign-in dialog (new accounts agree to the terms there first).
        if self.ui.zt_guide(cx, ids!(main_tour)).is_open()
            || self.ui.login_dialog(cx, ids!(login)).is_open(cx)
        {
            return;
        }
        seen.push(owner.to_string());
        let body = serde_json::to_vec(&seen).unwrap_or_default();
        self.tour.tour_store.save(cx, &body);
        // Once the screen has settled after signing in.
        self.tour.tour_timer = cx.start_timeout(1.5);
    }
}
