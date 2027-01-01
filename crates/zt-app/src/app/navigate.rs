use super::*;

impl App {
    pub(in crate::app) fn navigate(&mut self, cx: &mut Cx, action: NavAction) {
        let shown = self.workspaces.tabs().active().clone();
        let window = self.ui.window(cx, ids!(main_window));
        match action {
            NavAction::Page(page) => self.page = page,
            NavAction::SelectTab(id) => {
                self.workspaces.edit(cx, |tabs| tabs.select(id));
            }
            NavAction::CloseTab(id) => self.workspaces.edit(cx, |tabs| tabs.close(id)),
            NavAction::RenameTab(id, name) => {
                self.workspaces.edit(cx, |tabs| tabs.rename(id, &name));
            }
            NavAction::StepTab(offset) => self.workspaces.edit(cx, |tabs| tabs.step(offset)),
            NavAction::AddTab => {
                self.workspaces.edit(cx, |tabs| tabs.create());
            }
            NavAction::CopyTab => {
                self.workspaces.edit(cx, |tabs| tabs.duplicate());
            }
            NavAction::OpenLayouts => {
                self.ui.workspace_library(cx, ids!(library)).open(cx, false);
            }
            NavAction::OpenTemplates => {
                self.workspaces.open_templates(cx, self.auth.bearer());
                self.ui.workspace_library(cx, ids!(library)).open(cx, true);
            }
            NavAction::SaveTemplate => {
                let dialog = self.ui.save_template_dialog(cx, ids!(save_template));
                return dialog.open(cx, &shown.name, self.locale);
            }
            NavAction::ImportTemplate => return self.files.pick(cx),
            NavAction::ExportTemplate => {
                let file = layout::template(&shown.name, shown.layout());
                let text = serde_json::to_vec_pretty(&file).unwrap_or_default();
                let name = layout::file_name(&shown.name);
                return self.files.save(cx, name, text);
            }
            NavAction::FixSync => self.workspaces.fix(cx, self.auth.bearer()),
            NavAction::Theme(theme) => {
                self.theme = theme;
                self.save_device(cx);
            }
            NavAction::UiScale(scale) => {
                self.prefs.scale = scale;
                self.save_device(cx);
                self.apply_ui_scale(cx);
            }
            NavAction::Locale(locale) => {
                self.locale = locale;
                self.save_device(cx);
                self.host_plugin.on_locale_changed(cx, &self.ui, locale);
            }
            NavAction::Reload => self.market.reload(cx),
            NavAction::Update => {
                self.updates.install(cx);
                let (available, installing) = (self.updates.available(), self.updates.installing());
                let navbar = self.ui.navbar(cx, ids!(navbar));
                navbar.show_update(cx, available, installing, self.locale);
                self.show_update_progress(cx);
            }
            NavAction::Search => return self.open_search(cx, ""),
            NavAction::Minimize => return window.minimize(cx),
            NavAction::ToggleMaximize if window.is_maximized(cx) => return window.restore(cx),
            NavAction::ToggleMaximize => return window.maximize(cx),
            NavAction::Close => return window.close(cx),
            NavAction::SignIn => {
                self.auth.ask_policy(cx);
                self.ui.login_dialog(cx, ids!(login)).open(cx);
                self.sync_login_slots(cx);
                return;
            }
            NavAction::SignOut => {
                self.auth.sign_out(cx);
                return self.leave_account(cx);
            }
            NavAction::Connections => {
                self.connections.open(cx, self.auth.bearer());
                self.refresh_connections(cx);
                return self.ui.connections_dialog(cx, ids!(connections)).open(cx);
            }
            NavAction::Accent(colour) => {
                self.prefs.accent = colour;
                zt_ui::tokens::set_accent_colour(cx, colour);
                self.save_device(cx);
            }
            NavAction::TradeAccount(id) => return self.choose_trade_account(cx, id),
            NavAction::ResetPaper => return self.switch_trading(cx, true),
            NavAction::Telegram => return self.open_telegram(cx),
            NavAction::Assistant => return self.open_assistant(cx),
            NavAction::PluginAction(id) => return self.run_plugin_action(cx, &id),
            NavAction::AppNotices => {
                self.app_notices.toggle(cx);
                let shown = self.app_notices.shown();
                self.ui.navbar(cx, ids!(navbar)).show_app_notices(cx, shown);
            }
            NavAction::Tour => return self.open_tour(cx),
            NavAction::NoticesSeen => {
                self.inbox.notices_unread = 0;
                return self.show_notices(cx);
            }
            NavAction::OpenNotices => {
                self.inbox.notices_unread = 0;
                self.show_notices(cx);
                return self.ui.modal(cx, ids!(notice_dialog)).open(cx);
            }
            NavAction::NoticeRemoved(id) => {
                self.inbox.notices.retain(|one| one.id != id);
                return self.show_notices(cx);
            }
            NavAction::NoticesCleared => {
                self.inbox.notices.clear();
                self.inbox.notices_unread = 0;
                return self.show_notices(cx);
            }
            NavAction::QuickRing => return self.open_ring_settings(cx),
            NavAction::Shortcuts => {
                let dialog = self.ui.shortcuts_dialog(cx, ids!(shortcuts));
                return dialog.open(cx, &self.prefs.keymap, self.locale);
            }
            NavAction::QuickTradeBar(mode) => {
                let next = match mode {
                    1 => QuickTradePlace::Top,
                    2 => QuickTradePlace::Bottom,
                    _ => QuickTradePlace::Off,
                };
                self.desk.quick_trade_place = Some(next);
                let msg = match (self.locale, next) {
                    (Locale::Vi, QuickTradePlace::Top) => "Thanh Buy/Sell nhanh: Trên",
                    (Locale::Vi, QuickTradePlace::Bottom) => "Thanh Buy/Sell nhanh: Dưới",
                    (Locale::Vi, QuickTradePlace::Off) => "Thanh Buy/Sell nhanh: Tắt",
                    (Locale::En, QuickTradePlace::Top) => "Quick Buy/Sell bar: Top",
                    (Locale::En, QuickTradePlace::Bottom) => "Quick Buy/Sell bar: Bottom",
                    (Locale::En, QuickTradePlace::Off) => "Quick Buy/Sell bar: Off",
                };
                self.notify(cx, msg);
                self.refresh(cx);
                self.refresh_trading(cx);
                return;
            }
            NavAction::None => return,
        }
        self.load_chart(cx);
        self.refresh(cx);
    }

    /// A template, or a file, as a workspace of its own.
    pub(in crate::app) fn open_template(&mut self, cx: &mut Cx, template: &serde_json::Value) {
        let name = template["name"].as_str().unwrap_or_default();
        self.workspaces
            .edit(cx, |tabs| tabs.create_with(name, &template["layout"]));
        self.page = Page::Chart;
        self.load_chart(cx);
        self.refresh(cx);
    }
}
