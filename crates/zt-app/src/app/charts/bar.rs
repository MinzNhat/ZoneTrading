use crate::app::*;

impl App {
    pub(in crate::app) fn refresh(&mut self, cx: &mut Cx) {
        let place = self.place(cx);
        self.theme.set_current(cx);
        self.refresh_replay(cx);
        let quick_bar = match self.quick_trade_mode(cx) {
            QuickTradePlace::Off => 0,
            QuickTradePlace::Top => 1,
            QuickTradePlace::Bottom => 2,
        };
        self.show_notices(cx);
        let (plugin_btn, plugin_items) = self.plugin_nav_items();
        self.ui
            .navbar(cx, ids!(navbar))
            .set_plugin_items(cx, plugin_btn, plugin_items);
        self.ui.navbar(cx, ids!(navbar)).show(
            cx,
            &NavState {
                workspaces: &self.workspaces,
                symbol: self.market.symbol(place),
                account: self.auth.account(),
                page: self.page,
                theme: self.theme,
                locale: self.locale,
                accent: self.prefs.accent,
                scale: self.prefs.scale,
                trade_accounts: self.trade_account_choices(),
                quick_bar,
            },
        );
        let dark = self.theme == Theme::Dark;
        self.ui
            .login_dialog(cx, ids!(login))
            .show(cx, self.locale, dark, self.auth.policy());
        self.sync_login_slots(cx);
        for (id, message) in [
            (ids!(run_checks), Message::RunChecks),
            (ids!(reset), Message::Reset),
            (ids!(input_hint), Message::InputHint),
        ] {
            let text = self.locale.text(message);
            self.ui.widget(cx, id).set_text(cx, text);
        }
        self.refresh_bar(cx);
        let chart = self.page == Page::Chart;
        let gated = self.gated();
        if gated && !self.gate_shown {
            if crate::app::session::leave_for_landing(cx) {
                return;
            }
            // Once each time the gate comes: closing the dialog leaves the gate's own button.
            self.auth.ask_policy(cx);
            self.ui.login_dialog(cx, ids!(login)).open(cx);
            self.sync_login_slots(cx);
        }
        self.gate_shown = gated;
        for (id, message) in [
            (ids!(gate_title), Message::GateTitle),
            (ids!(gate_text), Message::GateText),
            (ids!(gate_sign_in), Message::SignIn),
        ] {
            let text = self.locale.text(message);
            self.ui.widget(cx, id).set_text(cx, text);
        }
        let market_map = self.page == Page::MarketMap;
        let news_page = self.page == Page::News;
        let bearer = self.auth.bearer();
        let kinds = self.market.source_kinds();
        let host = crate::features::market_map::MarketMapHost {
            bearer: bearer.as_deref(),
            allow_vn: kinds.iter().any(|s| s == "vn-stock"),
            allow_us: kinds.iter().any(|s| s == "us-stock"),
        };
        self.ui
            .market_map_page(cx, ids!(market_map_page))
            .show(cx, market_map, self.locale, host);
        self.ui
            .news_page(cx, ids!(news_page))
            .show(cx, news_page, self.locale, &self.trading.news);
        if !chart && !market_map && !news_page {
            self.ui
                .hub_page(cx, ids!(other_page))
                .show(cx, self.page, self.locale);
        }
        for (id, visible) in [
            (ids!(chart_page), chart && !gated),
            (ids!(gate_page), chart && gated),
            (ids!(market_map_page), market_map),
            (ids!(news_page), news_page),
            (ids!(other_page), !chart && !market_map && !news_page),
            (ids!(charts), !self.checks_shown),
            (ids!(checks_page), self.checks_shown),
        ] {
            self.ui.widget(cx, id).set_visible(cx, visible);
        }
        self.refresh_settings(cx);
        self.refresh_search(cx);
        self.refresh_connections(cx);
        self.refresh_library(cx);
        self.refresh_status(cx);
        self.refresh_market_closed(cx);
        let palette = self.theme.palette();
        self.ui
            .label(cx, ids!(report))
            .set_text_color(cx, vec(palette.foreground));
        self.ui.redraw(cx);
    }

    /// The chosen intervals with the open one, then the kind of chart. Several charts have
    /// these in their own bars, and a phone has the intervals in a list.
    pub(in crate::app) fn refresh_bar(&mut self, cx: &mut Cx) {
        let narrow = self.is_narrow(cx);
        self.ui
            .indicator_menu(cx, ids!(indicator_menu))
            .set_compact(cx, narrow);
        let fullscreen = self.ui.zt_button(cx, ids!(fullscreen_open));
        fullscreen.set_visible(cx, cfg!(target_arch = "wasm32"));
        fullscreen.set_tooltip(
            cx,
            match self.locale {
                Locale::Vi => "Toàn màn hình",
                Locale::En => "Fullscreen",
            },
        );
        let open = self.workspaces.tabs().active();
        let (shown, kind) = (open.timeframe, open.kind);
        let alone = narrow || open.shape.count() == 1;
        for (id, timeframe) in INTERVALS.into_iter().zip(Timeframe::all()) {
            let button = self.ui.zt_button(cx, id);
            button.set_text(cx, timeframe.as_str());
            button.set_active(cx, timeframe == shown && !self.checks_shown);
            let chosen = timeframe == shown || self.prefs.bar.has(timeframe);
            button.set_visible(cx, chosen && alone && !narrow);
        }
        for (id, visible) in [
            (ids!(bar_line), alone),
            (ids!(kind_pick), alone),
            (ids!(indicator_menu), alone),
            (ids!(tools_line), alone && !narrow),
            (ids!(interval_pick), narrow),
            (ids!(arrangement), !narrow),
        ] {
            self.ui.widget(cx, id).set_visible(cx, visible);
        }
        let picker = self.ui.menu_picker(cx, ids!(interval_pick));
        picker.show_timeframe(cx, shown, self.prefs.bar, self.locale);
        let picker = self.ui.menu_picker(cx, ids!(kind_pick));
        let place = self.place(cx);
        let footprint = zt_studies::market::footprint::offers_footprint(self.market.symbol(place));
        picker.show_kind(cx, kind, footprint, self.locale);
        self.refresh_tools(cx);
        let open = self.workspaces.tabs().active();
        let single = open.shape.count() == 1;
        let tree_btn = self.ui.zt_button(cx, ids!(tree_open));
        tree_btn.set_visible(cx, single);
        tree_btn.set_tooltip(cx, self.locale.text(Message::ObjectTree));
        if single {
            let mut tree_on = false;
            self.with_pane(cx, 0, |_, pane| tree_on = pane.is_tree_open());
            tree_btn.set_active(cx, tree_on);
        }
        let picker = self.ui.arrangement_picker(cx, ids!(arrangement));
        let link = self.prefs.link_time;
        picker.show(cx, &open.shape, open.preset, link, self.locale);
    }

    pub(in crate::app) fn pick_timeframe(&mut self, cx: &mut Cx, timeframe: Timeframe) {
        self.workspaces
            .edit(cx, |tabs| tabs.set_timeframe(timeframe));
        let symbol = self.workspaces.tabs().active().symbol.clone();
        self.market.remember(cx, &symbol, timeframe);
        self.load_chart(cx);
        self.show_checks(cx, false);
    }

    pub(in crate::app) fn pick_kind(&mut self, cx: &mut Cx, kind: ChartKind) {
        self.workspaces.edit(cx, |tabs| tabs.set_kind(kind));
        self.refresh(cx);
        self.request_footprints(cx);
    }

    /// Keys typed over the chart, as long as no field, menu or dialog wants them.
    pub(in crate::app) fn handle_key(&mut self, cx: &mut Cx, key: &KeyEvent) {
        // The diagnostics page has no product navbar entry. Keep its fixture-only
        // checks reachable on Desktop, Web and an emulator with a hardware keyboard.
        if key.key_code == KeyCode::F12 && key.modifiers.control && key.modifiers.shift {
            self.start_checks(cx);
            return;
        }
        let typing = self.ui.navbar(cx, ids!(navbar)).is_typing(cx);
        let covered = typing
            || cx.key_focus_takes_text()
            || cx.text_input_has_focus()
            || self.checks_shown
            || self.ui.shortcuts_dialog(cx, ids!(shortcuts)).is_open()
            || self.ui.quick_ring_dialog(cx, ids!(quick_ring)).is_open()
            || cx.sweep_lock_area().is_some();
        if covered || self.page != Page::Chart {
            return;
        }
        let place = self.place(cx);
        let keys = self.prefs.keymap.clone();
        let (mut typing, mut done) = (false, false);
        self.with_pane(cx, place, |cx, pane| {
            typing = pane.is_typing(cx);
            if !typing {
                pane.with_chart(cx, |cx, chart| done = chart.handle_key(cx, key, &keys));
            }
        });
        if typing || done {
            return;
        }
        use zt_application::preferences::shortcuts::Scope;
        let chosen = chord_of(key).and_then(|pressed| {
            let replaying = self.replay.until.is_some() && !self.replay.picking;
            let mut scopes = vec![Scope::Chart];
            if replaying {
                scopes.push(Scope::Replay);
            }
            self.prefs.keymap.action_for(&pressed, &scopes)
        });
        let repeatable = matches!(chosen, Some("replay.stepBack" | "replay.stepForward"));
        if key.is_repeat && !repeatable && chosen.is_some() {
            return;
        }
        match chosen {
            Some("chart.typeCandles") => return self.pick_kind(cx, ChartKind::Candles),
            Some("chart.typeLine") => return self.pick_kind(cx, ChartKind::Line),
            Some("chart.toggleFootprint") => return self.pick_kind(cx, ChartKind::Footprint),
            Some("chart.expand") if self.charts(cx).len() > 1 => {
                let place = self.place(cx);
                self.with_grid(cx, |cx, grid| grid.toggle_solo(cx, place));
                return self.refresh_panes(cx);
            }
            Some("replay.playPause") => {
                return self.ui.replay_bar(cx, ids!(replay_bar)).toggle_playing(cx);
            }
            Some("replay.stepBack") => return self.replay_move(cx, false),
            Some("replay.stepForward") => return self.replay_move(cx, true),
            _ => {}
        }
        match chart_controls::chart_key(key) {
            Some(ChartKey::Interval(first)) => {
                let prompt = self.ui.interval_prompt(cx, ids!(interval_prompt));
                prompt.open(cx, first, self.locale);
            }
            Some(ChartKey::Symbol(first)) => self.open_search(cx, &first.to_string()),
            None => {}
        }
    }

    pub(in crate::app) fn handle_bar(&mut self, cx: &mut Cx, actions: &Actions) {
        if self
            .ui
            .zt_button(cx, ids!(quick_trade_cycle))
            .clicked(actions)
        {
            let mode = if self.quick_trade_mode(cx) == QuickTradePlace::Off {
                if self.quick_place(cx).is_none() {
                    self.desk.quick_dock = trading::quick_dock::QuickDock::Top;
                }
                if self.desk.quick_dock == trading::quick_dock::QuickDock::Bottom {
                    2
                } else {
                    1
                }
            } else {
                0
            };
            self.navigate(cx, NavAction::QuickTradeBar(mode));
        }
        for (id, timeframe) in INTERVALS.into_iter().zip(Timeframe::all()) {
            if self.ui.zt_button(cx, id).clicked(actions) {
                self.pick_timeframe(cx, timeframe);
            }
        }
        let picker = self.ui.menu_picker(cx, ids!(interval_pick));
        if let Some(timeframe) = picker.picked_timeframe(cx, actions) {
            self.pick_timeframe(cx, timeframe);
        }
        let picker = self.ui.menu_picker(cx, ids!(kind_pick));
        if let Some(kind) = picker.picked_kind(cx, actions) {
            self.pick_kind(cx, kind);
        }
        let picker = self.ui.arrangement_picker(cx, ids!(arrangement));
        match picker.picked(actions) {
            Some(Picked::Preset(arrangement)) => {
                self.edit_charts(cx, |tabs| tabs.set_arrangement(arrangement));
            }
            Some(Picked::Drawn(blocks)) => {
                self.edit_charts(cx, |tabs| tabs.set_drawn(&blocks));
            }
            None => {}
        }
        if let Some(on) = picker.link_time(actions) {
            self.prefs.link_time = on;
            self.save_device(cx);
            self.link_charts(cx);
        }
        let prompt = self.ui.interval_prompt(cx, ids!(interval_prompt));
        if let Some(timeframe) = prompt.picked(actions) {
            self.pick_timeframe(cx, timeframe);
        }
    }
}
