//! Per-account and per-device preferences grouped out of `App`.

use crate::adapters::local_store::LocalStore;
use zt_core::market::BarTimeframes;

pub(in crate::app) struct PrefsDesk {
    /// Keyboard shortcuts chosen on this device, for each account (an email, or "" for a guest).
    pub(in crate::app) keys_store: LocalStore,
    pub(in crate::app) keys_saved: serde_json::Map<String, serde_json::Value>,
    pub(in crate::app) keymap: zt_application::preferences::shortcuts::Keymap,
    pub(in crate::app) keys_owner: Option<String>,
    /// The quick ring chosen on this device, for each account (an email, or "" for a guest).
    pub(in crate::app) ring_store: LocalStore,
    pub(in crate::app) ring_saved: serde_json::Map<String, serde_json::Value>,
    pub(in crate::app) ring: zt_application::preferences::quick_ring::Ring,
    pub(in crate::app) ring_owner: Option<String>,
    /// Paper books kept on this device, for each account (an email, or "" for a guest).
    pub(in crate::app) paper_store: LocalStore,
    pub(in crate::app) paper_saved: serde_json::Map<String, serde_json::Value>,
    /// Whose book the trading controller holds, and whether the host wants it on the device.
    pub(in crate::app) paper_owner: Option<(String, bool)>,
    pub(in crate::app) paper_sync: crate::features::paper_sync::PaperSync,
    /// The account's look of the app on the host.
    pub(in crate::app) appearance: crate::features::appearance_sync::AppearanceSync,
    /// The guest's look while an account is signed in, given back when it leaves.
    pub(in crate::app) guest_look: Option<serde_json::Value>,
    /// Custom accent colour for this device, or `None` for the theme default.
    pub(in crate::app) accent: Option<u32>,
    /// The chart's time zone, kept on this device.
    pub(in crate::app) zone: String,
    /// The intervals the person wants on the bar, kept on this device.
    pub(in crate::app) bar: BarTimeframes,
    /// How large the interface is drawn on this device.
    pub(in crate::app) scale: zt_application::preferences::ui_scale::UiScale,
    /// Several charts share one time axis, kept on this device.
    pub(in crate::app) link_time: bool,
    /// Zoni's changes (API key or MCP agent) happen at once, without the pointer; only the
    /// person sets it.
    pub(in crate::app) zoni_quick: bool,
    /// Where the desktop window was left, kept on this device.
    pub(in crate::app) window_store: LocalStore,
    pub(in crate::app) window_place: Option<super::window_place::Placement>,
    /// Whether a guest's first look at the charts opened the watchlist yet.
    pub(in crate::app) guest_watch_done: bool,
}

impl Default for PrefsDesk {
    fn default() -> Self {
        Self {
            keys_store: LocalStore::new("shortcuts"),
            keys_saved: Default::default(),
            keymap: Default::default(),
            keys_owner: Default::default(),
            ring_store: LocalStore::new("quick-ring"),
            ring_saved: Default::default(),
            ring: Default::default(),
            ring_owner: Default::default(),
            paper_store: LocalStore::new("paper"),
            paper_saved: Default::default(),
            paper_owner: Default::default(),
            paper_sync: Default::default(),
            appearance: Default::default(),
            guest_look: Default::default(),
            accent: Default::default(),
            zone: String::from("UTC"),
            bar: Default::default(),
            scale: Default::default(),
            link_time: false,
            zoni_quick: false,
            guest_watch_done: false,
            window_store: LocalStore::new("window"),
            window_place: None,
        }
    }
}
