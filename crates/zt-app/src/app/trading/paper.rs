//! Paper books kept on the device (hosts without paper accounts): one for each account and
//! one for the guest, saved after every change, and fed with prices and symbol sizes. A
//! signed-in account's book is kept on the host too (`PaperSync`), so its devices share it.
use crate::app::App;
use crate::{features::paper_sync::PaperSyncEvent, i18n::Message};
use makepad_widgets::*;
use serde_json::Value;
use zt_core::trading::order_planning::Spec;

impl App {
    /// Loads the book of whoever uses the app now, and saves the one that changed.
    pub(in crate::app) fn sync_device_paper(
        &mut self,
        cx: &mut Cx,
        event: &Event,
        owner: &str,
        bearer: Option<&str>,
    ) {
        if let Some(body) = self.prefs.paper_store.poll(cx, event) {
            self.prefs.paper_saved = serde_json::from_slice(&body).unwrap_or_default();
            self.prefs.paper_owner = None;
        }
        if self.prefs.paper_store.is_loading() {
            return;
        }
        for done in self.prefs.paper_sync.handle_event(cx, event) {
            self.took_host_paper(cx, done);
        }
        if let Some(text) = self.trading.take_device_save() {
            let whose = self
                .prefs
                .paper_owner
                .as_ref()
                .map_or(owner, |(one, _)| one.as_str())
                .to_string();
            self.prefs
                .paper_saved
                .insert(whose.clone(), Value::String(text.clone()));
            self.prefs
                .paper_saved
                .insert(format!("#dirty:{whose}"), Value::Bool(true));
            self.save_paper(cx);
            self.prefs.paper_sync.changed(cx, text);
        }
        let host_paper = self.auth.policy().paper_on_device;
        // Guests always get a local device paper account so they can place demo orders even on
        // self-hosted servers where signed-in users trade through Core.
        let on = host_paper || owner.is_empty();
        self.adopt_guest_paper(cx, owner, host_paper);
        let saved = self.prefs.paper_saved.get(owner).and_then(Value::as_str);
        let revision = self.prefs.paper_saved.get(&format!("#rev:{owner}"));
        let dirty = self.prefs.paper_saved.get(&format!("#dirty:{owner}"));
        self.prefs.paper_sync.set_owner(
            cx,
            if host_paper { owner } else { "" },
            bearer,
            saved,
            revision.and_then(Value::as_u64).unwrap_or(0),
            dirty.and_then(Value::as_bool).unwrap_or(false),
        );
        let wanted = (owner.to_string(), on);
        if self.prefs.paper_owner.as_ref() == Some(&wanted) {
            return;
        }
        self.trading.use_device_paper(wanted.1, saved);
        self.prefs.paper_owner = Some(wanted);
        self.refresh_trading(cx);
    }

    /// An account that has no book on this device yet takes the guest's: it moves in and goes
    /// to the host, whose own book wins if it already holds one (as with another device).
    fn adopt_guest_paper(&mut self, cx: &mut Cx, owner: &str, on: bool) {
        let fresh = !self.prefs.paper_saved.contains_key(owner)
            && !self
                .prefs
                .paper_saved
                .contains_key(&format!("#rev:{owner}"));
        if !on || owner.is_empty() || !fresh {
            return;
        }
        let Some(Value::String(book)) = self.prefs.paper_saved.remove("") else {
            return;
        };
        self.prefs.paper_saved.remove("#dirty:");
        self.prefs.paper_saved.remove("#rev:");
        if book.trim().is_empty() {
            return;
        }
        self.prefs
            .paper_saved
            .insert(owner.to_string(), Value::String(book));
        self.prefs
            .paper_saved
            .insert(format!("#dirty:{owner}"), Value::Bool(true));
        self.save_paper(cx);
    }

    fn save_paper(&mut self, cx: &mut Cx) {
        let body = serde_json::to_vec(&self.prefs.paper_saved).unwrap_or_default();
        self.prefs.paper_store.save(cx, &body);
    }

    /// What the host said about the account's book.
    fn took_host_paper(&mut self, cx: &mut Cx, done: PaperSyncEvent) {
        let Some((owner, _)) = self.prefs.paper_owner.clone() else {
            return;
        };
        match done {
            PaperSyncEvent::Synced { revision } => {
                self.prefs
                    .paper_saved
                    .insert(format!("#rev:{owner}"), Value::from(revision));
                let unsent = self.prefs.paper_sync.unsent();
                self.prefs
                    .paper_saved
                    .insert(format!("#dirty:{owner}"), Value::Bool(unsent));
            }
            PaperSyncEvent::Adopt {
                book,
                revision,
                conflict,
            } => {
                self.trading.use_device_paper(true, Some(&book));
                self.prefs
                    .paper_saved
                    .insert(owner.clone(), Value::String(book));
                self.prefs
                    .paper_saved
                    .insert(format!("#rev:{owner}"), Value::from(revision));
                self.prefs
                    .paper_saved
                    .insert(format!("#dirty:{owner}"), Value::Bool(false));
                self.refresh_trading(cx);
                if conflict {
                    let text = self.locale.text(Message::PaperFromOtherDevice);
                    self.notify(cx, text);
                }
            }
        }
        self.save_paper(cx);
    }

    /// Prices and sizes for the device book: the chart's own quote, and ticks for every symbol
    /// it holds. Whether it holds anything, so the controller keeps watching prices.
    pub(in crate::app) fn feed_device_paper(
        &mut self,
        cx: &mut Cx,
        symbol: &str,
        ticks: &mut Vec<String>,
    ) -> bool {
        if !self.trading.is_device_paper() {
            return false;
        }
        let held = self.trading.device_symbols();
        for one in held.iter().map(String::as_str).chain([symbol]) {
            if let Some(spec) = self.instrument(one).and_then(Spec::of) {
                self.trading.know_device_spec(one, spec);
            }
        }
        if let (Some((bid, ask)), _) = self.quote(cx) {
            self.trading.device_quote(symbol, bid, ask);
        }
        for one in &held {
            if !ticks.contains(one) {
                ticks.push(one.clone());
            }
        }
        !held.is_empty()
    }
}
