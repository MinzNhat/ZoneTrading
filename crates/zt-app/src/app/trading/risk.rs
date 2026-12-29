//! Per-owner saved risk form preferences.
use crate::app::App;
use crate::features::trading::risk::RISK_VERSION;

use super::*;

impl App {
    /// The owner's MT5 accounts whose disclosure (this version) was accepted on this device.
    pub(in crate::app) fn load_risk(&mut self, owner: &str) {
        let mine = self
            .desk
            .risk_saved
            .get(owner)
            .and_then(|one| one.as_object());
        let keys = mine
            .into_iter()
            .flatten()
            .filter(|(_, value)| value["version"].as_str() == Some(RISK_VERSION))
            .map(|(key, _)| key.clone());
        self.trading.set_risk_accepted(keys.collect::<Vec<_>>());
    }

    /// Writes down an acceptance: account, date and the version of the text.
    pub(super) fn remember_risk(&mut self, cx: &mut Cx, key: &str) {
        let owner = self.desk.risk_owner.clone().unwrap_or_default();
        let entry = self
            .desk
            .risk_saved
            .entry(owner)
            .or_insert_with(|| serde_json::json!({}));
        if let Some(all) = entry.as_object_mut() {
            let at = Cx::time_now() as u64;
            all.insert(
                key.to_string(),
                serde_json::json!({ "version": RISK_VERSION, "acceptedAt": at }),
            );
        }
        let body = serde_json::to_vec(&self.desk.risk_saved).unwrap_or_default();
        self.desk.risk_store.save(cx, &body);
    }
}
