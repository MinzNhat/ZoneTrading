use super::*;

impl App {
    pub(in crate::app) fn sync_request_policy(&mut self, cx: &mut Cx) {
        let caps = self.host_capabilities();
        let policy = self.host_plugin.request_policy(self.app_hidden, &caps);
        if policy == self.request_policy {
            return;
        }
        self.request_policy = policy;
        self.workspaces.set_request_policy(cx, policy);
        self.drawings.set_request_policy(cx, policy);
        self.settings.set_request_policy(policy);
        self.prefs.appearance.set_request_policy(policy);
        self.prefs.paper_sync.set_request_policy(policy);
        self.alerts.set_request_policy(policy);
    }

    pub(in crate::app) fn host_capabilities(&self) -> crate::plugin::HostCapabilities {
        crate::plugin::HostCapabilities {
            policy: self.auth.policy().clone(),
            raw_config: self.auth.raw_config().clone(),
            locale: self.locale,
        }
    }

    pub(in crate::app) fn sync_login_slots(&mut self, cx: &mut Cx) {
        let state = self.ui.login_dialog(cx, ids!(login)).slot_state(cx);
        let caps = self.host_capabilities();
        let bearer = self.auth.bearer();
        let account = self.auth.account().cloned();
        let server = self.auth.server_address();
        let ctx = crate::plugin::PluginContext {
            caps: &caps,
            bearer: bearer.as_deref(),
            user_id: account.as_ref().map(|a| a.id.as_str()),
            email: account.as_ref().map(|a| a.email.as_str()),
            delete_at: account.as_ref().and_then(|a| a.delete_at),
            time_zone: &self.prefs.zone,
            server_address: &server,
        };
        self.host_plugin.on_login_state(cx, &self.ui, &state, &ctx);
    }

    pub(in crate::app) fn apply_plugin_effects(
        &mut self,
        cx: &mut Cx,
        effects: Vec<crate::plugin::PluginEffect>,
    ) {
        use crate::plugin::PluginEffect;
        for effect in effects {
            match effect {
                PluginEffect::SignOut => {
                    self.auth.sign_out(cx);
                    self.leave_account(cx);
                }
                PluginEffect::ForgetDeletion => {
                    self.auth.forget_deletion();
                }
                PluginEffect::AcceptSession(session) => {
                    self.auth.accept_session(cx, session);
                    self.handle_auth(cx, AuthEvent::SignedIn);
                }
                PluginEffect::Notify { tone, title, body } => {
                    self.notify_as(cx, tone, &title, &body);
                }
                PluginEffect::LoginError(text) => {
                    self.ui
                        .login_dialog(cx, ids!(login))
                        .show_raw_error(cx, &text);
                }
                PluginEffect::OpenLogin => {
                    self.ui.login_dialog(cx, ids!(login)).ensure_open(cx);
                    self.sync_login_slots(cx);
                }
                PluginEffect::CloseLogin => {
                    self.ui.login_dialog(cx, ids!(login)).finish(cx);
                }
                PluginEffect::RefreshNav => {
                    self.refresh(cx);
                }
            }
        }
    }

    pub(in crate::app) fn run_plugin_event(&mut self, cx: &mut Cx, event: &Event) {
        let caps = self.host_capabilities();
        let bearer = self.auth.bearer();
        let account = self.auth.account().cloned();
        let server = self.auth.server_address();
        let ctx = crate::plugin::PluginContext {
            caps: &caps,
            bearer: bearer.as_deref(),
            user_id: account.as_ref().map(|a| a.id.as_str()),
            email: account.as_ref().map(|a| a.email.as_str()),
            delete_at: account.as_ref().and_then(|a| a.delete_at),
            time_zone: &self.prefs.zone,
            server_address: &server,
        };
        let effects = self.host_plugin.handle_event(cx, &self.ui, event, &ctx);
        self.apply_plugin_effects(cx, effects);
    }

    pub(in crate::app) fn run_plugin_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let caps = self.host_capabilities();
        let bearer = self.auth.bearer();
        let account = self.auth.account().cloned();
        let server = self.auth.server_address();
        let ctx = crate::plugin::PluginContext {
            caps: &caps,
            bearer: bearer.as_deref(),
            user_id: account.as_ref().map(|a| a.id.as_str()),
            email: account.as_ref().map(|a| a.email.as_str()),
            delete_at: account.as_ref().and_then(|a| a.delete_at),
            time_zone: &self.prefs.zone,
            server_address: &server,
        };
        let effects = self.host_plugin.handle_actions(cx, &self.ui, actions, &ctx);
        self.apply_plugin_effects(cx, effects);
    }

    pub(in crate::app) fn plugin_nav_items(
        &self,
    ) -> (
        Option<crate::plugin::PluginNavButton>,
        Vec<crate::plugin::PluginMenuItem>,
    ) {
        let caps = self.host_capabilities();
        let bearer = self.auth.bearer();
        let account = self.auth.account().cloned();
        let server = self.auth.server_address();
        let ctx = crate::plugin::PluginContext {
            caps: &caps,
            bearer: bearer.as_deref(),
            user_id: account.as_ref().map(|a| a.id.as_str()),
            email: account.as_ref().map(|a| a.email.as_str()),
            delete_at: account.as_ref().and_then(|a| a.delete_at),
            time_zone: &self.prefs.zone,
            server_address: &server,
        };
        (
            self.host_plugin.nav_button(&ctx),
            self.host_plugin.account_menu_items(&ctx),
        )
    }

    pub(in crate::app) fn run_plugin_action(&mut self, cx: &mut Cx, action_id: &str) {
        let caps = self.host_capabilities();
        let bearer = self.auth.bearer();
        let account = self.auth.account().cloned();
        let server = self.auth.server_address();
        let ctx = crate::plugin::PluginContext {
            caps: &caps,
            bearer: bearer.as_deref(),
            user_id: account.as_ref().map(|a| a.id.as_str()),
            email: account.as_ref().map(|a| a.email.as_str()),
            delete_at: account.as_ref().and_then(|a| a.delete_at),
            time_zone: &self.prefs.zone,
            server_address: &server,
        };
        let effects = self.host_plugin.on_action(cx, &self.ui, action_id, &ctx);
        self.apply_plugin_effects(cx, effects);
    }

    /// The next person on this device sees nothing of the account that left.
    pub(in crate::app) fn leave_account(&mut self, cx: &mut Cx) {
        // Another owner does not see the last one's notifications, as in the old app.
        self.inbox.notices.clear();
        self.host_plugin.on_signed_out(cx, &self.ui);
        self.inbox.notices_unread = 0;
        self.ui.zt_notices(cx, ids!(notices)).clear(cx);
        self.show_notices(cx);
        self.ui.login_dialog(cx, ids!(login)).finish(cx);
        self.settings.leave(cx);
        self.looks.leave(cx);
        self.prefs.appearance.leave(cx);
        if let Some(guest) = self.prefs.guest_look.take() {
            self.take_look(cx, &guest);
        }
        self.refresh_looks(cx);
        self.connections.change_account(cx, None);
        self.market.change_account(cx, None);
        self.trading.change_account(cx, None);
        self.workspaces.leave(cx);
        self.drawings.leave(cx);
        self.ui.workspace_library(cx, ids!(library)).close(cx);
        self.load_chart(cx);
        self.refresh(cx);
    }

    pub(in crate::app) fn handle_auth(&mut self, cx: &mut Cx, event: AuthEvent) {
        let dialog = self.ui.login_dialog(cx, ids!(login));
        match event {
            AuthEvent::Policy => {
                let caps = self.host_capabilities();
                let bearer = self.auth.bearer();
                let account = self.auth.account().cloned();
                let server = self.auth.server_address();
                let ctx = crate::plugin::PluginContext {
                    caps: &caps,
                    bearer: bearer.as_deref(),
                    user_id: account.as_ref().map(|a| a.id.as_str()),
                    email: account.as_ref().map(|a| a.email.as_str()),
                    delete_at: account.as_ref().and_then(|a| a.delete_at),
                    time_zone: &self.prefs.zone,
                    server_address: &server,
                };
                let effects = self.host_plugin.on_config(cx, &self.ui, &ctx);
                self.apply_plugin_effects(cx, effects);
                self.sync_request_policy(cx);
                self.refresh(cx);
                self.sync_login_slots(cx);
            }
            AuthEvent::SignedIn => {
                dialog.finish(cx);
                let (signed_id, signed_email) = self
                    .auth
                    .account()
                    .map(|account| (account.id.clone(), account.email.clone()))
                    .unwrap_or_default();
                if let Some(bearer) = self.auth.bearer() {
                    let owner = signed_id.clone();
                    self.drawings.enter(cx, owner.clone());
                    self.workspaces.enter(cx, owner, bearer.clone());
                    self.settings.enter(cx, bearer.clone());
                    self.looks.enter(cx, &bearer);
                    if self.prefs.guest_look.is_none() {
                        self.prefs.guest_look = Some(self.look());
                    }
                    self.prefs.appearance.enter(cx, bearer.clone());
                    let look = self.look();
                    self.prefs.appearance.put(cx, look);
                    self.connections.change_account(cx, Some(bearer.clone()));
                    self.market.change_account(cx, Some(bearer.clone()));
                    self.trading.change_account(cx, Some(bearer));
                }
                self.load_chart(cx);
                self.refresh(cx);
                let caps = self.host_capabilities();
                let bearer = self.auth.bearer();
                let account = self.auth.account().cloned();
                let server = self.auth.server_address();
                let ctx = crate::plugin::PluginContext {
                    caps: &caps,
                    bearer: bearer.as_deref(),
                    user_id: Some(&signed_id),
                    email: Some(&signed_email),
                    delete_at: account.as_ref().and_then(|a| a.delete_at),
                    time_zone: &self.prefs.zone,
                    server_address: &server,
                };
                let effects = self.host_plugin.on_signed_in(cx, &self.ui, &ctx);
                self.apply_plugin_effects(cx, effects);
                self.sync_request_policy(cx);
            }
            AuthEvent::Renewed => {
                if let Some(bearer) = self.auth.bearer() {
                    self.workspaces.renewed(cx, &bearer);
                    self.settings.renewed(cx, &bearer);
                    self.looks.renewed(cx, &bearer);
                    self.drawings.renewed(cx, &bearer);
                    self.connections.renewed(cx, &bearer);
                    self.telegram.renewed(cx, &bearer);
                    self.host_plugin.on_renewed(cx, &bearer);
                    self.prefs.paper_sync.renewed(cx, &bearer);
                    self.prefs.appearance.renewed(cx, &bearer);
                    self.console.renewed(cx, &bearer);
                    self.market.renewed(cx, bearer.clone());
                    self.trading.renewed(cx, Some(bearer));
                }
            }
            AuthEvent::Ended => {
                self.leave_account(cx);
                let title = self.locale.text(Message::SessionEnded);
                let body = self.locale.text(Message::SessionEndedHint);
                self.notify_as(cx, NoticeTone::Warning, title, body);
            }
            AuthEvent::Failed(reason) => dialog.show_error(cx, reason, self.auth.server_address()),
            AuthEvent::FailedCode(code) => {
                if let Some(text) = self.host_plugin.translate_auth_error(&code, self.locale) {
                    dialog.show_raw_error(cx, &text);
                } else {
                    dialog.show_error(cx, Message::AuthUnexpected, self.auth.server_address());
                }
            }
        }
    }

    /// What is ready: the window itself, then the look and the session kept on this device.
    pub(in crate::app) fn show_progress(&mut self, cx: &mut Cx) {
        let ready = [self.device.is_loading(), self.auth.is_restoring()]
            .into_iter()
            .filter(|loading| !loading)
            .count();
        let progress = 0.4 + 0.3 * ready as f64;
        self.ui.zt_loader(cx, ids!(loader)).set_progress(progress);
    }

    /// On Windows the top bar is the title bar: its free space drags the window.
    pub(in crate::app) fn sync_window(&mut self, cx: &mut Cx) {
        if cfg!(target_os = "windows") {
            let window = self.ui.window(cx, ids!(main_window));
            let navbar = self.ui.navbar(cx, ids!(navbar));
            let region = navbar.drag_region(cx);
            window.set_drag_region(cx, region);
            let maximized = window.is_maximized(cx);
            if maximized != self.maximized {
                self.maximized = maximized;
                navbar.show_maximized(cx, maximized);
            }
        }
    }

    pub(in crate::app) fn refresh_status(&mut self, cx: &mut Cx) {
        let problem = if self.preview_error {
            self.locale.text(Message::ResourceError)
        } else {
            ""
        };
        let mut report = format!(
            "{problem}{} ({}): {}\n\n{}",
            self.locale.text(Message::Received),
            self.chart.typed.chars().count(),
            self.chart.typed,
            self.checks.report(self.locale)
        );
        if let Some(bench) = &self.bench {
            report.push_str(&format!(
                "\n{}: {} / {}, {:.1} ms ({:.1}), CPU {:.1} ms ({:.1})",
                self.locale.text(Message::Bench),
                bench.visible,
                bench.bars,
                bench.average_frame_ms,
                bench.worst_frame_ms,
                bench.average_draw_ms,
                bench.worst_draw_ms
            ));
        }
        self.ui.label(cx, ids!(report)).set_text(cx, &report);
    }

    pub(in crate::app) fn refresh_library(&mut self, cx: &mut Cx) {
        let place = self.place(cx);
        let state = LibraryState {
            workspaces: &self.workspaces,
            symbol: self.market.symbol(place),
            locale: self.locale,
        };
        self.ui.workspace_library(cx, ids!(library)).show(cx, state);
    }

    pub(in crate::app) fn show_checks(&mut self, cx: &mut Cx, visible: bool) {
        self.checks_shown = visible;
        self.refresh(cx);
    }

    pub(in crate::app) fn load_chart(&mut self, cx: &mut Cx) {
        // What was open last comes from this device first.
        if self.workspaces.is_loading() {
            return;
        }
        self.arrange_charts(cx);
        let charts = self.charts(cx).into_iter();
        let wanted = charts.map(|chart| (chart.symbol, chart.timeframe));
        self.market.show(cx, wanted.collect());
        self.handle_market(cx);
    }

    pub(in crate::app) fn start_checks(&mut self, cx: &mut Cx) {
        self.bench = None;
        self.checks.start(cx);
        self.refresh_status(cx);
    }

    /// The drawing test needs the chart on screen, so it follows the transport checks.
    pub(in crate::app) fn start_bench(&mut self, cx: &mut Cx) {
        let timeframe = self.workspaces.tabs().active().timeframe;
        let first = sample_market::page(timeframe, 0, PAGE_SIZE);
        self.show_checks(cx, false);
        let place = self.place(cx);
        self.with_chart(cx, place, |cx, chart| {
            chart.set_candles(cx, timeframe, first);
            for page in 1..MAX_PAGES {
                chart.prepend(cx, &sample_market::page(timeframe, page, PAGE_SIZE));
            }
            chart.start_bench(cx);
        });
    }

    pub(in crate::app) fn finish_bench(&mut self, cx: &mut Cx, report: BenchReport) {
        log!(
            "zt-check {{\"passed\":{},\"total\":{},\"bars\":{},\"visible\":{},\"frameMs\":{:.2},\"worstFrameMs\":{:.2},\"drawMs\":{:.2},\"worstDrawMs\":{:.2}}}",
            self.checks.passed(),
            self.checks.total(),
            report.bars,
            report.visible,
            report.average_frame_ms,
            report.worst_frame_ms,
            report.average_draw_ms,
            report.worst_draw_ms
        );
        self.bench = Some(report);
        self.show_checks(cx, true);
        self.refresh_status(cx);
    }

    /// The console the host opened for its owner, in the browser.
    pub(in crate::app) fn open_console(&mut self, cx: &mut Cx, path: &str) {
        let host = match cx.os_type() {
            OsType::Web(page) => format!("{}//{}", page.protocol, page.host),
            _ => self.auth.site_address(),
        };
        let url = format!("{}{path}", host.trim_end_matches('/'));
        cx.open_url(&url, OpenUrlInPlace::No);
        self.ui.symbol_search(cx, ids!(symbol_search)).close(cx);
    }
}

/// A guest with nothing to look at on the Web goes to the host's landing page, unless they
/// came from its sign-in button (`?signin`) or the app itself is hosted at `/` (self-hosted
/// OSS with no separate landing page, where redirecting to `/` would loop forever).
pub(in crate::app) fn leave_for_landing(cx: &mut Cx) -> bool {
    let OsType::Web(page) = cx.os_type() else {
        return false;
    };
    if page.pathname.trim_end_matches('/').is_empty() || page.search.contains("signin") {
        return false;
    }
    let landing = format!("{}//{}/", page.protocol, page.host);
    cx.open_url(&landing, OpenUrlInPlace::Yes);
    true
}
