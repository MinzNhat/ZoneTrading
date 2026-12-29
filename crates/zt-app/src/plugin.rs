//! Host extension seam (`HostPlugin`).
//!
//! The open-source app defines only this trait and a default no-op implementation
//! ([`NoopHostPlugin`]). It knows nothing about any external or hosted deployment.
//! A downstream binary crate (for example a private deployment wrapper) can depend on
//! `zt-app` via a Cargo path dependency, implement [`HostPlugin`], and call [`install`]
//! before starting the Makepad app.

use crate::i18n::Locale;
use makepad_widgets::{Actions, Cx, Event, ScriptVm, WidgetRef};
use serde_json::Value;
use std::sync::OnceLock;
use zt_application::auth::{Policy, Session};
use zt_ui::components::{Icon, NoticeTone};

/// Cross-platform HTTP and device-storage adapters re-exported for host plugins.
pub mod net {
    pub use crate::adapters::{
        core::{Answer, CoreClient},
        local_store::LocalStore,
        signed::SignedClient,
        transport::{CallId, HttpFailure},
    };
}

/// Snapshot of the host's `/api/auth/config` response handed to plugins.
#[derive(Clone, Debug, Default)]
pub struct HostCapabilities {
    /// Parsed core sign-in policy.
    pub policy: Policy,
    /// Raw JSON object from `/api/auth/config`, allowing external plugins to read
    /// host-specific extension flags without adding them to the OSS core.
    pub raw_config: Value,
    /// Active application UI locale.
    pub locale: Locale,
}

impl HostCapabilities {
    /// Whether the host explicitly listed `name` in `/api/auth/config`'s `features`.
    pub fn has_feature(&self, name: &str) -> bool {
        self.policy.has_feature(name)
    }

    /// Reads an optional boolean flag from the raw `/api/auth/config` object.
    pub fn flag(&self, key: &str) -> bool {
        self.raw_config
            .get(key)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }
}

/// Request-budget hints returned by a host plugin.
///
/// Self-hosted builds use [`RequestPolicy::DEFAULT`], which never pauses or delays
/// background sync. Shared hosts with tight request quotas can return a scaled policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RequestPolicy {
    /// When true, periodic background sync/refresh polls are skipped (for example while
    /// a browser tab is hidden).
    pub pause_background_polls: bool,
    /// Multiplier applied to periodic refresh intervals (`>= 1.0`; `1.0` leaves intervals unchanged).
    pub poll_interval_scale: f64,
    /// Minimum debounce delay in seconds for coalescing rapid saves (`0.0` leaves defaults unchanged).
    pub save_debounce_min: f64,
}

impl RequestPolicy {
    /// Full-speed self-hosted default: no pausing, no scaling, no extra debounce.
    pub const DEFAULT: Self = Self {
        pause_background_polls: false,
        poll_interval_scale: 1.0,
        save_debounce_min: 0.0,
    };

    /// Scales a periodic interval by [`Self::poll_interval_scale`], clamped to at least `base`.
    pub fn scale_interval(self, base_seconds: f64) -> f64 {
        base_seconds * self.poll_interval_scale.max(1.0)
    }

    /// Applies [`Self::save_debounce_min`] to a save debounce delay.
    pub fn debounce_seconds(self, base_seconds: f64) -> f64 {
        base_seconds.max(self.save_debounce_min.max(0.0))
    }
}

impl Default for RequestPolicy {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Optional top-bar action button supplied by a host plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginNavButton {
    /// Opaque action id handed back to [`HostPlugin::on_action`] when clicked.
    pub id: String,
    /// Icon displayed in the navbar button.
    pub icon: Icon,
    /// Localized tooltip text.
    pub tooltip: String,
}

/// Optional account-menu row supplied by a host plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginMenuItem {
    /// Opaque action id handed back to [`HostPlugin::on_action`] when selected.
    pub id: String,
    /// Leading icon for the menu row.
    pub icon: Icon,
    /// Localized label text.
    pub label: String,
    /// Renders the row with danger styling (e.g. destructive account action).
    pub danger: bool,
    /// When true, the row is only added in the compact/phone menu (where the top-bar button is hidden).
    pub compact_only: bool,
}

/// Read-only snapshot of the app's session state passed into plugin hooks.
pub struct PluginContext<'a> {
    /// Host capabilities from `/api/auth/config` and the active UI locale.
    pub caps: &'a HostCapabilities,
    /// Bearer token (`"Bearer ..."`) when signed in.
    pub bearer: Option<&'a str>,
    /// Signed-in account id, when signed in.
    pub user_id: Option<&'a str>,
    /// Signed-in account email, when signed in.
    pub email: Option<&'a str>,
    /// Optional scheduled deletion timestamp (Unix seconds) on the signed-in account.
    pub delete_at: Option<i64>,
    /// Active chart time zone name for formatting host timestamps.
    pub time_zone: &'a str,
    /// Display address of the configured Core server.
    pub server_address: &'a str,
}

/// State of the login dialog mirrored into plugin login slots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginSlotState {
    /// True when the dialog is in registration mode; false in sign-in mode.
    pub register: bool,
    /// Current trimmed email field contents.
    pub email: String,
    /// Whether the terms switch is checked.
    pub terms_accepted: bool,
    /// Active UI locale.
    pub locale: Locale,
}

/// Actions a host plugin may request the core app shell to execute.
#[derive(Clone, Debug)]
pub enum PluginEffect {
    /// Sign out the active account session.
    SignOut,
    /// Clear the scheduled deletion marker on the active session.
    ForgetDeletion,
    /// Accept an externally authenticated session (for example from an OAuth plugin).
    AcceptSession(Session),
    /// Show a notification card in the app's notice host.
    Notify {
        /// Visual tone of the notice card.
        tone: NoticeTone,
        /// Card title.
        title: String,
        /// Optional card body.
        body: String,
    },
    /// Display a localized error message inside the login dialog.
    LoginError(String),
    /// Open the login dialog if it is not already visible.
    OpenLogin,
    /// Close the login dialog.
    CloseLogin,
    /// Re-query plugin navbar button and account menu items.
    RefreshNav,
}

/// Extension points invoked by the core app shell.
///
/// Every method has a no-op default so a plugin only overrides the hooks it needs.
/// Implementations must never expose order-placement or trading actions to AI assistants.
pub trait HostPlugin {
    /// Registers any Makepad widgets/DSL definitions owned by this plugin.
    fn register_widgets(&self, _vm: &mut ScriptVm<'_>) {}

    /// Called whenever `/api/auth/config` is loaded or refreshed.
    fn on_config(
        &mut self,
        _cx: &mut Cx,
        _ui: &WidgetRef,
        _ctx: &PluginContext<'_>,
    ) -> Vec<PluginEffect> {
        Vec::new()
    }

    /// Called after a user signs in.
    fn on_signed_in(
        &mut self,
        _cx: &mut Cx,
        _ui: &WidgetRef,
        _ctx: &PluginContext<'_>,
    ) -> Vec<PluginEffect> {
        Vec::new()
    }

    /// Called when the current account signs out or its session ends.
    fn on_signed_out(&mut self, _cx: &mut Cx, _ui: &WidgetRef) {}

    /// Called when the user switches the application UI language.
    fn on_locale_changed(&mut self, _cx: &mut Cx, _ui: &WidgetRef, _locale: Locale) {}

    /// Whether a plugin-owned authenticated request received 401 and awaits token renewal.
    fn wants_renewal(&self) -> bool {
        false
    }

    /// Called when the session access token has been renewed.
    fn on_renewed(&mut self, _cx: &mut Cx, _bearer: &str) {}

    /// Called when the user clicks a plugin navbar button or account menu item.
    fn on_action(
        &mut self,
        _cx: &mut Cx,
        _ui: &WidgetRef,
        _action_id: &str,
        _ctx: &PluginContext<'_>,
    ) -> Vec<PluginEffect> {
        Vec::new()
    }

    /// Called when the login dialog opens or its mode/inputs/locale update.
    fn on_login_state(
        &mut self,
        _cx: &mut Cx,
        _ui: &WidgetRef,
        _state: &LoginSlotState,
        _ctx: &PluginContext<'_>,
    ) {
    }

    /// Called when the login dialog closes or cancels an in-flight attempt.
    fn on_login_closed(&mut self, _cx: &mut Cx, _ui: &WidgetRef) {}

    /// Allows a plugin to validate and attach extra fields to the `/api/auth/register` JSON body.
    fn decorate_register_body(
        &self,
        _cx: &Cx,
        _ui: &WidgetRef,
        _body: &mut Value,
        _ctx: &PluginContext<'_>,
    ) -> Result<(), String> {
        Ok(())
    }

    /// Allows a plugin to translate host-specific `/api/auth/*` error codes.
    fn translate_auth_error(&self, _code: &str, _locale: Locale) -> Option<String> {
        None
    }

    /// Optional button displayed in the top navbar beside the account controls.
    fn nav_button(&self, _ctx: &PluginContext<'_>) -> Option<PluginNavButton> {
        None
    }

    /// Optional rows added to the account menu.
    fn account_menu_items(&self, _ctx: &PluginContext<'_>) -> Vec<PluginMenuItem> {
        Vec::new()
    }

    /// Request-budget policy for background polling and save coalescing.
    fn request_policy(&self, _hidden: bool, _caps: &HostCapabilities) -> RequestPolicy {
        RequestPolicy::DEFAULT
    }

    /// Called from the main event loop so the plugin can handle its own UI/network/timer events.
    fn handle_event(
        &mut self,
        _cx: &mut Cx,
        _ui: &WidgetRef,
        _event: &Event,
        _ctx: &PluginContext<'_>,
    ) -> Vec<PluginEffect> {
        Vec::new()
    }

    /// Called from `MatchEvent::handle_actions` so the plugin can react to widget actions.
    fn handle_actions(
        &mut self,
        _cx: &mut Cx,
        _ui: &WidgetRef,
        _actions: &Actions,
        _ctx: &PluginContext<'_>,
    ) -> Vec<PluginEffect> {
        Vec::new()
    }
}

/// Default plugin used by the open-source self-hosted build: does nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopHostPlugin;

impl HostPlugin for NoopHostPlugin {}

/// Constructor registered by a downstream binary before starting the app.
pub type HostPluginFactory = fn() -> Box<dyn HostPlugin>;

static FACTORY: OnceLock<HostPluginFactory> = OnceLock::new();

/// Registers the [`HostPluginFactory`] for this process.
///
/// Must be called once before the Makepad app starts. Subsequent calls are ignored.
pub fn install(factory: HostPluginFactory) {
    let _ = FACTORY.set(factory);
}

/// Instantiates the installed [`HostPlugin`], or [`NoopHostPlugin`] when none was installed.
pub fn create() -> Box<dyn HostPlugin> {
    FACTORY.get().map_or_else(
        || Box::new(NoopHostPlugin) as Box<dyn HostPlugin>,
        |factory| factory(),
    )
}

#[rustfmt::skip]
mod default_slots {
    use makepad_widgets::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.HostPluginOverlay = View {
            width: 0
            height: 0
        }

        mod.widgets.HostLoginFieldsSlot = View {
            width: 0
            height: 0
        }

        mod.widgets.HostLoginExtraSlot = View {
            width: 0
            height: 0
        }
    }
}

/// Registers the default empty plugin slots (`HostPluginOverlay`, `HostLoginFieldsSlot`,
/// `HostLoginExtraSlot`), then invokes [`HostPlugin::register_widgets`] on the installed
/// plugin so it may override any slot.
pub fn register_widgets(vm: &mut ScriptVm<'_>) {
    default_slots::script_mod(vm);
    create().register_widgets(vm);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_context<'a>(caps: &'a HostCapabilities) -> PluginContext<'a> {
        PluginContext {
            caps,
            bearer: None,
            user_id: None,
            email: None,
            delete_at: None,
            time_zone: "UTC",
            server_address: "http://127.0.0.1:3000",
        }
    }

    #[test]
    fn without_an_installed_plugin_the_app_gets_the_noop_one() {
        let plugin = create();
        let caps = HostCapabilities::default();
        let ctx = sample_context(&caps);
        assert!(!plugin.wants_renewal());
        assert!(plugin.nav_button(&ctx).is_none());
        assert!(plugin.account_menu_items(&ctx).is_empty());
        assert_eq!(plugin.request_policy(false, &caps), RequestPolicy::DEFAULT);
        assert_eq!(plugin.request_policy(true, &caps), RequestPolicy::DEFAULT);
        assert!(plugin
            .translate_auth_error("anything", Locale::En)
            .is_none());
    }

    #[test]
    fn capabilities_expose_features_locale_and_extension_flags() {
        let raw = json!({
            "features": ["password", "customTool"],
            "saveRequests": true,
        });
        let policy = Policy::decode(raw.to_string().as_bytes()).expect("valid policy");
        let caps = HostCapabilities {
            policy,
            raw_config: raw,
            locale: Locale::En,
        };
        assert_eq!(caps.locale, Locale::En);
        assert!(caps.has_feature("customTool"));
        assert!(!caps.has_feature("missing"));
        assert!(caps.flag("saveRequests"));
        assert!(!caps.flag("otherFlag"));
    }

    #[test]
    fn request_policy_helpers_never_shorten_base_intervals() {
        assert_eq!(RequestPolicy::DEFAULT.scale_interval(15.0), 15.0);
        assert_eq!(RequestPolicy::DEFAULT.debounce_seconds(1.5), 1.5);
        let scaled = RequestPolicy {
            pause_background_polls: true,
            poll_interval_scale: 3.0,
            save_debounce_min: 4.0,
        };
        assert_eq!(scaled.scale_interval(15.0), 45.0);
        assert_eq!(scaled.debounce_seconds(1.5), 4.0);
        assert_eq!(scaled.debounce_seconds(6.0), 6.0);
        let invalid = RequestPolicy {
            pause_background_polls: false,
            poll_interval_scale: 0.25,
            save_debounce_min: -2.0,
        };
        assert_eq!(invalid.scale_interval(10.0), 10.0);
        assert_eq!(invalid.debounce_seconds(1.0), 1.0);
    }
}
