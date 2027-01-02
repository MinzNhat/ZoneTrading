//! Top-level application shell: `struct App`, shared state types, and the main event loop.
//! Feature-specific `impl App` blocks live in submodules under `app/charts`, `app/trading`,
//! `app/zoni`, and sibling files in `app/`.

use crate::adapters::{
    connector_program,
    files::{FileEvent, Files},
    local_store::LocalStore,
    logos::LogoLoader,
    random,
};
use crate::features::{
    alerts::{AlertWatch, AppNotices, Crossing},
    auth::{self, AuthController, AuthEvent, LoginAction, LoginDialogWidgetRefExt},
    chart::{self, BenchReport, CandleChart},
    chart_controls::{self, ChartKey, IntervalPromptWidgetRefExt, MenuPickerWidgetRefExt},
    chart_panes::{
        self, ArrangementPickerWidgetRefExt, ChartGrid, ChartPane, GridAction, PaneAction,
        PaneState, Picked,
    },
    chart_settings::{self, ChartSettingsDialogWidgetRefExt, DialogState, SettingsController},
    connections::{ConnectionsAction, ConnectionsController, ConnectionsDialogWidgetRefExt},
    drawings::{
        self, DrawingNoticeWidgetRefExt, DrawingRailWidgetRefExt, DrawingToolsWidgetRefExt,
        DrawingsController, Hand, KeptLooks, LooksController, NoticeAction, TemplateAction,
        ToolsAction,
    },
    hub::HubPageWidgetRefExt,
    indicators::{self, IndicatorAction, IndicatorMenuWidgetRefExt},
    market::{MarketController, MarketEvent, Problem, Status, SIDE_LIMIT},
    market_map::MarketMapPageWidgetRefExt,
    navbar::{self, NavAction, NavState, NavbarWidgetRefExt, Page},
    news::NewsPageWidgetRefExt,
    pine_editor::{PineAction, PineEditorWidgetRefExt},
    quick_ring::QuickRingDialogWidgetRefExt,
    replay::ReplayBarWidgetRefExt,
    self_check::SelfCheck,
    settings_dialog::{self, SettingsChange, SettingsDialogWidgetRefExt, Subject},
    shortcuts::{chord_of, ShortcutsDialogWidgetRefExt},
    symbol_search::{
        self, source_label, FoundWorkspace, SearchAction, SearchState, SymbolSearchWidgetRefExt,
    },
    telegram::TelegramController,
    trading::{TradeTicketWidgetRefExt, TradingController},
    workspaces::{
        self, LibraryAction, LibraryState, Outcome, SaveTemplateDialogWidgetRefExt,
        WorkspaceLibraryWidgetRefExt, WorkspacesController,
    },
};
use crate::i18n::{Locale, Message};
use makepad_widgets::{modal::ModalWidgetRefExt, text_input::TextInputAction, *};
use zt_ui::{
    components::{
        Notice, NoticeTone, ZtButtonWidgetRefExt, ZtInputWidgetRefExt, ZtLoaderWidgetRefExt,
        ZtNoticesWidgetRefExt,
    },
    tokens::{vec, Theme},
};

/// So many candles of another symbol or interval a Pine script reads through `request.*`.
const PINE_SIDE_LIMIT: usize = 5000;
use serde_json::Value;
use zt_application::chart_settings::Change as SettingChange;
use zt_application::chart_settings::Key as SettingKey;
use zt_application::chart_settings::Look;
use zt_application::chart_settings::Scope as SettingScope;
use zt_application::chart_settings::Side as ToolbarSide;
use zt_application::chart_settings::ToolbarLook;
use zt_application::drawings::Place;
use zt_application::sample_market;
use zt_application::workspaces::Chart;
use zt_application::workspaces::Workspaces;
use zt_application::ShellSession;
use zt_core::drawings::read_all;
use zt_core::drawings::settings::Page as DrawingPage;
use zt_core::drawings::templates::Change as LookChange;
use zt_core::drawings::Drawing;
use zt_core::drawings::Mutation;
use zt_core::drawings::Tool;
use zt_core::layout;
use zt_core::layout::arrangement::Shape;
use zt_core::layout::FileProblem;
use zt_core::layout::Ids;
use zt_core::market::symbols::is_terminal;
use zt_core::market::symbols::short_name;
use zt_core::market::symbols::source_of;
use zt_core::market::BarTimeframes;
use zt_core::market::Candle;
use zt_core::market::ChartKind;
use zt_core::market::Timeframe;
use zt_core::time::session::Market;
use zt_core::time::time_zone;
use zt_core::trading::Kind as TicketKind;
use zt_studies as studies;
use zt_studies::Change as IndicatorChange;

/// The browser page shows the loading screen itself, while this program is still on its way.
const OWN_LOADER: bool = !cfg!(target_arch = "wasm32");
/// The loading screen never waits longer than this for the device.
const LOADER_SECONDS: f64 = 3.0;
/// How long a short message stays on screen.
/// The most notifications the bell keeps.
const NOTICE_HISTORY: usize = 100;
/// The id of the update's progress card; ordinary notices count up from 1.
const UPDATE_NOTICE: u64 = u64::MAX - 1;
const PAGE_SIZE: usize = 1_500;
const MAX_PAGES: usize = 20;

// Workspace charts, indicators, drawings, and replay.
mod charts;
// Live market feeds and broker/connector management.
mod connections;
mod market;
// Order entry, positions, levels, and risk desk.
mod trading;
// Zoni AI assistant and live drawing motion.
mod zoni;
// Window chrome, navigation, library, notices, and motion.
mod library;
mod navigate;
mod notices;
mod panel_motion;
mod tour;
// Account, device preferences, and session lifecycle.
mod device;
mod prefs;
mod session;
mod window_place;

#[derive(Clone, Debug, Default)]
pub(super) struct ClusterSheetState {
    /// `(ticket, is_order)` of every position / pending order in the cluster.
    pub tickets: Vec<(i64, bool)>,
    /// The price typed for SL / TP.
    pub price: Option<f64>,
    /// Lots the slider would close, taken from the positions in order.
    pub close_lots: Option<f64>,
}

/// What the panel under the charts shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LevelSheetState {
    pub ticket: i64,
    pub order: bool,
    pub close_lots: f64,
    /// Unconfirmed reference level `(field, price, optional_partial_lots)`.
    /// Price crossing this line does nothing until the user taps Confirm.
    pub draft: Option<(crate::features::chart::LevelField, f64, Option<f64>)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum QuickTradePlace {
    #[default]
    Off,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum BottomTab {
    #[default]
    Positions,
    Orders,
    History,
    Journal,
    News,
    Replay,
    Stats,
}

#[derive(Script, ScriptHook)]
pub struct App {
    #[live]
    pub ui: WidgetRef,
    #[rust]
    session: ShellSession,
    #[rust]
    auth: AuthController,
    #[rust]
    settings: SettingsController,
    #[rust]
    connections: ConnectionsController,
    #[rust]
    market: MarketController,
    #[rust]
    logos: LogoLoader,
    /// Colour mode and language, which belong to this device.
    #[rust(LocalStore::new("device"))]
    device: LocalStore,
    #[rust]
    files: Files,
    #[rust]
    checks: SelfCheck,
    #[rust]
    bench: Option<BenchReport>,
    #[rust]
    locale: Locale,
    #[rust]
    theme: Theme,
    #[rust]
    preview_error: bool,
    #[rust]
    workspaces: WorkspacesController,
    #[rust]
    page: Page,
    #[rust]
    checks_shown: bool,
    /// The sign-in gate covers the chart (a guest with no data source).
    #[rust]
    gate_shown: bool,
    #[rust]
    inbox: notices::NoticeDesk,
    #[rust]
    loader_timer: Timer,
    /// The bar replay: the chart it started on and the charts that follow.
    #[rust]
    replay: charts::replay::ReplayRun,
    #[rust]
    panels: panel_motion::PanelDesk,
    #[rust]
    trading: TradingController,
    #[rust]
    desk: trading::desk::TradeDesk,
    #[rust]
    updates: crate::features::updates::Updates,
    #[rust]
    prefs: prefs::PrefsDesk,
    #[rust]
    console: crate::features::console::ConsoleOpener,
    #[rust]
    tour: tour::TourDesk,
    #[rust]
    chart: charts::desk::ChartDesk,

    #[rust]
    telegram: TelegramController,
    #[rust]
    zoni: zoni::desk::ZoniDesk,
    /// Alerts of symbols no chart shows.
    #[rust]
    alerts: AlertWatch,
    /// Alerts also in the system's notifications (Android).
    #[rust]
    app_notices: AppNotices,

    #[rust]
    maximized: bool,

    #[rust]
    drawings: DrawingsController,
    #[rust]
    looks: LooksController,
    #[rust(crate::plugin::create())]
    host_plugin: Box<dyn crate::plugin::HostPlugin>,
    /// True while the app or browser tab is hidden/paused in the background.
    #[rust]
    app_hidden: bool,
    /// Last applied plugin request-budget policy.
    #[rust]
    request_policy: crate::plugin::RequestPolicy,
}

/// One button for every timeframe there is, in the same order.
const INTERVALS: [&[LiveId]; 24] = [
    ids!(interval_0),
    ids!(interval_1),
    ids!(interval_2),
    ids!(interval_3),
    ids!(interval_4),
    ids!(interval_5),
    ids!(interval_6),
    ids!(interval_7),
    ids!(interval_8),
    ids!(interval_9),
    ids!(interval_10),
    ids!(interval_11),
    ids!(interval_12),
    ids!(interval_13),
    ids!(interval_14),
    ids!(interval_15),
    ids!(interval_16),
    ids!(interval_17),
    ids!(interval_18),
    ids!(interval_19),
    ids!(interval_20),
    ids!(interval_21),
    ids!(interval_22),
    ids!(interval_23),
];

fn problem_of(status: Status) -> Option<Message> {
    let Status::Failed(problem) = status else {
        return None;
    };
    Some(match problem {
        Problem::Offline => Message::ProblemOffline,
        Problem::NotAllowed => Message::ProblemNotAllowed,
        Problem::NotFound => Message::ProblemNotFound,
        Problem::SourceOff => Message::ProblemSourceOff,
        Problem::NoHistory => Message::ProblemNoHistory,
        Problem::Unexpected => Message::ProblemUnexpected,
    })
}

impl MatchEvent for App {
    fn handle_startup(&mut self, cx: &mut Cx) {
        match crate::adapters::platform::resource_policy() {
            Ok(policy) => {
                self.session = ShellSession::new(policy);
                self.preview_error = self.session.open_preview().is_err();
            }
            Err(_) => self.preview_error = true,
        }
        self.market.restore(cx);
        self.workspaces.restore(cx);
        self.drawings.restore(cx);
        self.load_chart(cx);
        self.refresh(cx);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(lang) = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join("lang.txt")))
            .and_then(|path| std::fs::read_to_string(path).ok())
        {
            match lang
                .trim_start_matches('\u{feff}')
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase()
                .as_str()
            {
                "en" => self.locale = Locale::En,
                "vi" => self.locale = Locale::Vi,
                _ => {}
            }
        }
        self.device.load(cx);
        self.prefs.window_store.load(cx);
        self.telegram.load(cx);
        self.zoni.assistant.load(cx);
        self.alerts.load(cx);
        self.app_notices.load(cx);
        self.desk.watch_store.load(cx);
        self.desk.closed_store.load(cx);
        self.desk.one_click_store.load(cx);
        self.desk.lot_store.load(cx);
        self.prefs.paper_store.load(cx);
        self.desk.risk_store.load(cx);
        self.prefs.keys_store.load(cx);
        self.prefs.ring_store.load(cx);
        self.tour.tour_store.load(cx);
        self.settings.restore(cx);
        self.looks.restore(cx);
        self.auth.restore(cx);
        // Whether guests may look at all decides between the charts and signing in.
        self.auth.ask_policy(cx);
        self.updates.start(cx);
        if OWN_LOADER {
            self.ui.zt_loader(cx, ids!(loader)).start(cx);
            self.loader_timer = cx.start_timeout(LOADER_SECONDS);
            self.show_progress(cx);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if std::env::var_os("ZT_SELF_CHECK").is_some() {
            self.start_checks(cx);
        }
    }

    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        self.handle_notice_dialog(cx, actions);
        self.handle_assistant_actions(cx, actions);
        for action in self.ui.navbar(cx, ids!(navbar)).actions(actions) {
            self.navigate(cx, action);
        }
        if let Some(symbol) = self
            .ui
            .market_map_page(cx, ids!(market_map_page))
            .opened_symbol(actions)
        {
            self.pick_symbol(cx, symbol);
        }
        if self.ui.zt_button(cx, ids!(gate_sign_in)).clicked(actions) {
            self.navigate(cx, NavAction::SignIn);
        }
        for action in self.ui.login_dialog(cx, ids!(login)).actions(actions) {
            match action {
                LoginAction::Submit {
                    entry,
                    email,
                    password,
                    terms,
                } => {
                    let Some(mut body) =
                        entry.body_value(&email, &password, terms, self.auth.policy())
                    else {
                        continue;
                    };
                    if entry == zt_application::auth::Entry::Register {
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
                        if let Err(error) = self
                            .host_plugin
                            .decorate_register_body(cx, &self.ui, &mut body, &ctx)
                        {
                            self.ui
                                .login_dialog(cx, ids!(login))
                                .show_raw_error(cx, &error);
                            continue;
                        }
                    }
                    let bytes = serde_json::to_vec(&body).unwrap_or_default();
                    self.auth.enter_body(cx, entry, bytes);
                }
                LoginAction::StateChanged(state) => {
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
                LoginAction::Terms => {
                    // On the Web the host is the page's own origin: its address is relative there.
                    let host = match cx.os_type() {
                        OsType::Web(page) => format!("{}//{}", page.protocol, page.host),
                        _ => self.auth.site_address(),
                    };
                    let url = format!("{}/terms", host.trim_end_matches('/'));
                    cx.open_url(&url, OpenUrlInPlace::No);
                }
                LoginAction::Closed => {
                    self.auth.cancel_entry(cx);
                    self.host_plugin.on_login_closed(cx, &self.ui);
                }
                LoginAction::None => {}
            }
        }
        if let Some(map) = self
            .ui
            .shortcuts_dialog(cx, ids!(shortcuts))
            .changed(actions)
        {
            let owner = self
                .auth
                .account()
                .map(|one| one.email.clone())
                .unwrap_or_default();
            self.prefs
                .keys_saved
                .insert(owner, serde_json::Value::String(map.to_text()));
            self.prefs.keymap = map;
            let search = self.prefs.keymap.chords("app.symbolSearch");
            self.ui.navbar(cx, ids!(navbar)).set_search_keys(search);
            let body = serde_json::to_vec(&self.prefs.keys_saved).unwrap_or_default();
            self.prefs.keys_store.save(cx, &body);
        }
        if let Some(ring) = self
            .ui
            .quick_ring_dialog(cx, ids!(quick_ring))
            .changed(actions)
        {
            let owner = self
                .auth
                .account()
                .map(|one| one.email.clone())
                .unwrap_or_default();
            self.prefs.ring_saved.insert(owner, ring.to_value());
            self.prefs.ring = ring;
            let body = serde_json::to_vec(&self.prefs.ring_saved).unwrap_or_default();
            self.prefs.ring_store.save(cx, &body);
            self.refresh_ring(cx);
        }
        self.handle_tour(cx, actions);
        let dialog = self.ui.connections_dialog(cx, ids!(connections));
        for action in dialog.actions(actions) {
            self.handle_connections(cx, action);
        }
        if self
            .ui
            .zt_button(cx, ids!(market_closed_close))
            .clicked(actions)
        {
            self.dismiss_market_closed(cx);
        }
        self.handle_bar(cx, actions);
        self.handle_replay(cx, actions);
        self.handle_trading(cx, actions);
        self.handle_pine(cx, actions);
        self.handle_charts(cx, actions);
        self.handle_tools(cx, actions);
        self.handle_thing_settings(cx, actions);
        let menu = self.ui.indicator_menu(cx, ids!(indicator_menu));
        for action in menu.actions(actions) {
            let place = self.place(cx);
            self.handle_indicators(cx, place, action);
        }
        let dialog = self.ui.chart_settings_dialog(cx, ids!(chart_settings));
        if let Some(bar) = dialog.bar(actions) {
            self.prefs.bar = bar;
            self.save_device(cx);
            self.refresh_bar(cx);
            self.refresh_panes(cx);
        }
        if let Some(zone) = dialog.zone(actions) {
            self.set_zone(cx, zone);
        }
        let changes = dialog.changes(actions);
        if !changes.is_empty() {
            self.settings.edit(cx, changes);
            self.refresh_settings(cx);
        }
        self.handle_files(cx, actions);
        self.run_plugin_actions(cx, actions);
        self.handle_library(cx, actions);
        let search = self.ui.symbol_search(cx, ids!(symbol_search));
        for action in search.actions(actions) {
            match action {
                SearchAction::Picked(symbol) => self.pick_symbol(cx, symbol),
                SearchAction::Workspace(id) => {
                    self.page = Page::Chart;
                    self.navigate(cx, NavAction::SelectTab(id));
                }
                SearchAction::Interval(timeframe) => self.pick_timeframe(cx, timeframe),
                SearchAction::Retry => {
                    self.market.ask_symbols(cx);
                    self.refresh_search(cx);
                }
                SearchAction::Typed(text) => {
                    // Only the host's owner and admins may hold the console's phrase: others
                    // send nothing.
                    let owner = self.auth.account().is_some_and(|one| one.is_staff());
                    if let Some(bearer) = self.auth.bearer().filter(|_| owner) {
                        self.console.ask(cx, bearer, &text);
                    }
                }
                SearchAction::None => {}
            }
        }
        if self.ui.zt_button(cx, ids!(run_checks)).clicked(actions) {
            self.start_checks(cx);
        }
        let input = self.ui.zt_input(cx, ids!(field.input)).widget_uid();
        for action in actions.filter_widget_actions_cast::<TextInputAction>(input) {
            if let TextInputAction::Changed(text) = action {
                self.chart.typed = text;
                self.refresh_status(cx);
            }
        }
        if self.ui.zt_button(cx, ids!(reset)).clicked(actions) {
            self.session.close_preview();
            crate::adapters::diagnostics::after_close(self.session.budget.snapshot());
            self.preview_error = self.session.open_preview().is_err();
            self.refresh_status(cx);
        }
    }
}

impl AppMain for App {
    fn script_mod(vm: &mut ScriptVm) -> ScriptValue {
        makepad_widgets::script_mod(vm);
        makepad_code_editor::script_mod(vm);
        zt_ui::components::script_mod(vm);
        chart::script_mod(vm);
        navbar::script_mod(vm);
        crate::plugin::register_widgets(vm);
        auth::script_mod(vm);
        chart_controls::script_mod(vm);
        crate::features::replay::script_mod(vm);
        crate::features::pine_editor::script_mod(vm);
        crate::features::trading::script_mod(vm);
        drawings::script_mod(vm);
        indicators::script_mod(vm);
        settings_dialog::script_mod(vm);
        crate::features::shortcuts::script_mod(vm);
        crate::features::assistant::script_mod(vm);
        crate::features::quick_ring::script_mod(vm);
        crate::features::hub::script_mod(vm);
        crate::features::market_map::script_mod(vm);
        crate::features::news::script_mod(vm);
        chart_panes::script_mod(vm);
        chart_settings::script_mod(vm);
        crate::features::connections::script_mod(vm);
        symbol_search::script_mod(vm);
        workspaces::script_mod(vm);
        crate::shell::script_mod(vm)
    }
    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        match event {
            Event::Background | Event::Pause => {
                self.app_hidden = true;
                self.sync_request_policy(cx);
            }
            Event::Foreground | Event::Resume => {
                self.app_hidden = false;
                self.sync_request_policy(cx);
            }
            _ => {}
        }
        self.animate_panels(cx, event);
        if self.checks.handle_event(cx, event) {
            if !self.checks.is_running() {
                self.start_bench(cx);
            }
            self.refresh_status(cx);
        }
        for event in self.auth.handle_event(cx, event) {
            self.handle_auth(cx, event);
        }
        let bearer = self.auth.bearer();
        if self.workspaces.handle_event(cx, event, bearer.clone()) {
            self.load_chart(cx);
            self.refresh(cx);
        }
        self.tell_outcomes(cx);
        if self.settings.handle_event(cx, event, bearer.clone()) {
            self.refresh_settings(cx);
        }
        if let Some(look) = self.prefs.appearance.handle_event(cx, event) {
            self.take_look(cx, &look);
        }
        if self.looks.handle_event(cx, event, bearer.as_deref()) {
            self.refresh_looks(cx);
        }
        if self.drawings.handle_event(cx, event, bearer.clone()) {
            self.refresh_drawings(cx);
        }
        let owner = self
            .auth
            .account()
            .map(|one| one.email.clone())
            .unwrap_or_default();
        self.telegram.set_owner(cx, &owner, bearer.as_deref());
        self.handle_assistant_event(cx, event, &owner);
        self.run_plugin_event(cx, event);
        self.sync_device_paper(cx, event, &owner, bearer.as_deref());
        if let Some(body) = self.desk.risk_store.poll(cx, event) {
            self.desk.risk_saved = serde_json::from_slice(&body).unwrap_or_default();
            self.desk.risk_owner = None;
        }
        if !self.desk.risk_store.is_loading()
            && self.desk.risk_owner.as_deref() != Some(owner.as_str())
        {
            self.load_risk(&owner);
            self.desk.risk_owner = Some(owner.clone());
        }
        if let Some(path) = self.console.handle_event(event) {
            self.open_console(cx, &path);
        }
        let mut keys_fresh = self.prefs.keys_owner.as_deref() != Some(owner.as_str());
        if let Some(body) = self.prefs.keys_store.poll(cx, event) {
            self.prefs.keys_saved = serde_json::from_slice(&body).unwrap_or_default();
            keys_fresh = true;
        }
        if keys_fresh {
            // Each account (or the guest) has its own keys on this device.
            let mine = self
                .prefs
                .keys_saved
                .get(&owner)
                .and_then(|one| one.as_str());
            let keymap = mine.map(zt_application::preferences::shortcuts::Keymap::parse);
            self.prefs.keymap = keymap.unwrap_or_default();
            self.prefs.keys_owner = Some(owner.clone());
            let search = self.prefs.keymap.chords("app.symbolSearch");
            self.ui.navbar(cx, ids!(navbar)).set_search_keys(search);
        }
        let mut ring_fresh = self.prefs.ring_owner.as_deref() != Some(owner.as_str());
        if let Some(body) = self.prefs.ring_store.poll(cx, event) {
            self.prefs.ring_saved = serde_json::from_slice(&body).unwrap_or_default();
            ring_fresh = true;
        }
        if ring_fresh {
            use zt_application::preferences::quick_ring::Ring;
            self.prefs.ring = self
                .prefs
                .ring_saved
                .get(&owner)
                .map(Ring::from_value)
                .unwrap_or_default();
            self.prefs.ring_owner = Some(owner.clone());
            self.refresh_ring(cx);
        }
        if let Some(body) = self.tour.tour_store.poll(cx, event) {
            self.tour.tour_seen = Some(serde_json::from_slice(&body).unwrap_or_default());
        }
        // A device that never kept the list answers with nothing: nobody was greeted here yet.
        if self.tour.tour_seen.is_none() && self.tour.tour_store.is_loaded() {
            self.tour.tour_seen = Some(Vec::new());
        }
        // By account id: an account deleted and made again with the same email is new.
        let account = self.auth.account().map(|one| one.id.clone());
        self.greet_once(cx, account.as_deref().unwrap_or_default());
        if self.tour.tour_timer.is_event(event).is_some() {
            self.open_tour(cx);
        }
        if let Some(body) = self.desk.watch_store.poll(cx, event) {
            self.desk.favourites = serde_json::from_slice(&body).unwrap_or_default();
        }
        if let Some(body) = self.desk.closed_store.poll(cx, event) {
            self.desk.closed_dismissed = serde_json::from_slice(&body).unwrap_or_default();
            self.refresh_market_closed(cx);
        }
        if let Some(body) = self.desk.one_click_store.poll(cx, event) {
            self.desk.one_click = serde_json::from_slice(&body).unwrap_or(false);
            self.ui
                .trade_ticket(cx, ids!(trade_ticket))
                .set_one_click(cx, self.desk.one_click);
        }
        if let Some(body) = self.desk.lot_store.poll(cx, event) {
            if let Some(book) = crate::app::trading::desk::LotBook::read(&body) {
                self.desk.lot_book = book;
                // Read again for the symbol on screen once the book is here.
                let symbol = std::mem::take(&mut self.desk.lots_symbol);
                self.follow_lots_symbol(cx, &symbol);
            }
        }
        let saved = self.telegram.saved();
        if let Some(taken) = self.telegram.handle_event(cx, event) {
            self.tell_telegram(cx, taken);
        }
        if !saved && self.telegram.saved() {
            self.telegram_found(cx);
        }
        self.alerts.set_owner(&owner);
        if self.alerts.is_due(event) {
            let mut charts = Vec::new();
            for place in 0..self.charts(cx).len() {
                let symbol = self.market.symbol(place).to_string();
                let mut drawings = Vec::new();
                self.with_chart(cx, place, |_, chart| {
                    drawings = chart.board().drawings().to_vec()
                });
                charts.push((symbol, drawings));
            }
            self.alerts.show(cx, charts);
            self.alerts.look(cx, bearer.clone());
        }
        for crossing in self.alerts.handle_event(cx, event) {
            self.tell_far_crossed(cx, crossing);
        }
        if self.app_notices.handle_event(cx, event) {
            let shown = self.app_notices.shown();
            self.ui.navbar(cx, ids!(navbar)).show_app_notices(cx, shown);
        }
        if self.updates.handle_event(cx, event) {
            let (available, installing) = (self.updates.available(), self.updates.installing());
            let navbar = self.ui.navbar(cx, ids!(navbar));
            navbar.show_update(cx, available, installing, self.locale);
            self.show_update_progress(cx);
        }
        if self.trading.handle_event(cx, event, bearer.clone()) {
            self.tell_trading(cx);
            self.refresh_trading(cx);
            if self.desk.mapping_connector.is_some() {
                self.refresh_connections(cx);
            }
        }
        // The list scrolled: the rows now on screen get their prices at once, not whenever
        // something else happens to refresh the panel (pushed prices may be quiet).
        if self.panels.trade_open && !matches!(event, Event::Draw(_)) {
            let rows = self
                .ui
                .trade_ticket(cx, ids!(trade_ticket))
                .visible_side_rows(cx);
            if rows != self.desk.watch_rows {
                self.desk.watch_rows = rows;
                self.refresh_trading(cx);
            }
        }
        if self.connections.handle_event(cx, event, bearer.clone()) {
            self.refresh_connections(cx);
        }
        self.market.handle_event(cx, event);
        if self.gated() != self.gate_shown {
            self.refresh(cx);
        }
        self.logos.handle_event(cx, event, bearer.as_deref());
        let renewal = self.settings.wants_renewal()
            || self.connections.wants_renewal()
            || self.trading.wants_renewal();
        let renewal = renewal || self.drawings.wants_renewal() || self.looks.wants_renewal();
        let renewal = renewal
            || self.telegram.wants_renewal()
            || self.host_plugin.wants_renewal()
            || self.prefs.paper_sync.wants_renewal()
            || self.prefs.appearance.wants_renewal()
            || self.console.wants_renewal();
        if renewal || self.market.wants_renewal() || self.workspaces.wants_renewal() {
            self.auth.renew(cx);
        }
        if let Some(stored) = self.prefs.window_store.poll(cx, event) {
            self.restore_window_place(cx, &stored);
        }
        self.keep_window_place(cx, event);
        if let Some(stored) = self.device.poll(cx, event) {
            self.restore_device(&stored);
            self.apply_ui_scale(cx);
            self.refresh(cx);
        }
        // A window moved to a screen of another scale gets the chosen size for that screen.
        if matches!(event, Event::Startup | Event::WindowGeomChange(_)) {
            self.apply_ui_scale(cx);
        }
        if matches!(event, Event::Storage(_)) {
            self.show_progress(cx);
        }
        if self.loader_timer.is_event(event).is_some() {
            self.ui.zt_loader(cx, ids!(loader)).set_progress(1.0);
        }
        if let Event::KeyDown(key) = event {
            self.handle_key(cx, key);
        }
        self.handle_quick_dock(cx, event);
        self.dismiss_level_sheet(cx, event);
        self.handle_bottom_resize(cx, event);
        self.match_event(cx, event);
        // Zoni's panel is above every dialog: it hears the pointer before them.
        {
            use crate::features::assistant::panel::AssistantPanelWidgetRefExt;
            self.ui
                .assistant_panel(cx, ids!(assistant))
                .handle_event_first(cx, event);
        }
        self.ui.handle_event(cx, event, &mut Scope::empty());
        self.layout_quick_dock(cx);
        self.handle_market(cx);
        if matches!(
            event,
            Event::MouseUp(_) | Event::MouseMove(_) | Event::Scroll(_)
        ) {
            self.request_footprints(cx);
        }
        // The SDK has just restored the declared colours (new safe insets after a rotation,
        // for example), so the chosen theme has to be applied again.
        if matches!(event, Event::LiveEdit | Event::ScriptReapply) {
            self.refresh(cx);
        }
        if matches!(
            event,
            Event::Startup | Event::Actions(_) | Event::WindowGeomChange(_)
        ) {
            self.sync_window(cx);
            self.open_guest_watchlist(cx);
        }
        // A trading change shows before Core answers it.
        if self.trading.take_dirty() {
            self.refresh_trading(cx);
            self.fill_levels(cx);
        }
    }
}
