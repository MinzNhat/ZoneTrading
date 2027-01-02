use super::*;

impl App {
    /// The beats of one change: opening what the person would open, pressing what they
    /// would press and closing it again.
    pub(super) fn plan_beats(&mut self, cx: &mut Cx, command: &Command) -> Vec<Beat> {
        let several = self.charts(cx).len() > 1;
        let target_place = self.command_place(cx, command);
        // No click on a chart that is already the selected one (nor through a dialog
        // already open for it).
        let already = target_place == self.place(cx);
        let focus = command
            .chart()
            .filter(|_| several && !already)
            .map(|_| beat(Aim::Chart, Deed::Focus));
        let editor_open = self
            .ui
            .pine_editor(cx, ids!(pine_editor))
            .open_source(cx)
            .is_some();
        let study_seen = self
            .study_menu_at(cx, target_place)
            .button_spot(cx)
            .is_some();
        let thing_open = self
            .ui
            .settings_dialog(cx, ids!(thing_settings))
            .is_open(cx);
        let add_seen = self.tabs_spot(cx, true).is_some();
        let tab_seen = self.tabs_spot(cx, false).is_some();
        let seen = |app: &mut App, path: &[LiveId]| {
            let rect = app.ui.widget(cx, path).area().rect(cx);
            rect.size.x > 1.0 && rect.size.y > 1.0
        };
        let in_settings = |button: &'static [LiveId], pop: &'static [LiveId], last: Beat| {
            vec![
                beat(Aim::Widget(NAV_SETTINGS_BUTTON), Deed::Open(NAV_SETTINGS)),
                beat(Aim::Widget(button), Deed::Open(pop)),
                last,
                beat(Aim::Widget(NAV_SETTINGS_BUTTON), Deed::Close(NAV_SETTINGS)),
            ]
        };
        let navbar_seen = seen(self, NAV_SETTINGS_BUTTON);
        let mut beats: Vec<Beat> = match command {
            Command::Theme { light } if navbar_seen => {
                let row = if *light {
                    live_id!(light)
                } else {
                    live_id!(dark)
                };
                let last = beat(Aim::Row(THEME_POP, row), Deed::DoClose(THEME_POP));
                in_settings(THEME_BUTTON, THEME_POP, last)
            }
            Command::Language { vietnamese } if navbar_seen => {
                let row = if *vietnamese {
                    live_id!(vi)
                } else {
                    live_id!(en)
                };
                let last = beat(Aim::Row(LANGUAGE_POP, row), Deed::DoClose(LANGUAGE_POP));
                in_settings(LANGUAGE_BUTTON, LANGUAGE_POP, last)
            }
            Command::Accent(_) if navbar_seen => {
                let last = beat(
                    Aim::Inside(ACCENT_POP, ids!(accent_scroll)),
                    Deed::DoClose(ACCENT_POP),
                );
                in_settings(ACCENT_BUTTON, ACCENT_POP, last)
            }
            Command::InterfaceSize(percent) if navbar_seen => {
                let button: &'static [LiveId] = match percent {
                    None => ids!(scale_auto),
                    Some(100) => ids!(scale_100),
                    Some(110) => ids!(scale_110),
                    Some(125) => ids!(scale_125),
                    Some(_) => ids!(scale_150),
                };
                let last = beat(Aim::Inside(ACCENT_POP, button), Deed::DoClose(ACCENT_POP));
                in_settings(ACCENT_BUTTON, ACCENT_POP, last)
            }
            Command::Layout(layout) if seen(self, ids!(arrangement)) => self.beats_layout(layout),
            Command::Timeframe { timeframe, .. } if seen(self, ids!(interval_pick)) => {
                let row = LiveId::from_str(timeframe.as_str());
                vec![
                    beat(Aim::Widget(ids!(interval_pick)), Deed::Open(INTERVAL_POP)),
                    beat(Aim::Row(INTERVAL_POP, row), Deed::DoClose(INTERVAL_POP)),
                ]
            }
            Command::Timeframe { timeframe, .. } => {
                self.beats_timeframe(cx, target_place, *timeframe)
            }
            Command::ZoomChart { on, .. } => self.beats_zoom(cx, target_place, *on),
            Command::ChartType { kind, .. }
                if seen(self, ids!(kind_pick))
                    && (!matches!(kind, ChartKind::Footprint | ChartKind::Heatmap)
                        || zt_studies::market::footprint::offers_footprint(
                            &self
                                .workspaces
                                .tabs()
                                .active()
                                .charts
                                .get(target_place)
                                .map(|one| one.symbol.clone())
                                .unwrap_or_default(),
                        )) =>
            {
                let row = LiveId::from_str(kind.as_str());
                vec![
                    beat(Aim::Widget(ids!(kind_pick)), Deed::Open(KIND_POP)),
                    beat(Aim::Row(KIND_POP, row), Deed::DoClose(KIND_POP)),
                ]
            }
            Command::SelectWorkspace(name) | Command::DeleteWorkspace(name) => {
                self.beats_workspace(command, name)
            }
            Command::NewWorkspace(name) if add_seen => {
                let add = beat(Aim::Tab(true), Deed::AddTab(name.is_none()));
                match name {
                    Some(name) => vec![
                        add,
                        beat(Aim::Tab(false), Deed::TypeName(name.clone())),
                        beat(Aim::Tab(false), Deed::DoName(name.clone())),
                    ],
                    None => vec![add],
                }
            }
            Command::RenameWorkspace(name) if tab_seen => vec![
                beat(Aim::Tab(false), Deed::TypeName(name.clone())),
                beat(Aim::Tab(false), Deed::DoName(name.clone())),
            ],
            Command::WritePine { source, .. } if editor_open || seen(self, ids!(pine_open)) => {
                self.beats_write_pine(source, editor_open)
            }
            Command::Symbol { symbol, .. } if seen(self, ids!(search)) => vec![
                beat(Aim::Widget(ids!(search)), Deed::Search(symbol.clone())),
                beat(Aim::Top(ids!(symbol_search.found)), Deed::DoCloseSearch),
            ],
            Command::ChartSetting { layer, key, .. } => {
                self.beats_chart_setting(cx, target_place, layer, *key)
            }
            Command::TimeZone(_) => {
                let mut beats =
                    self.settings_beats(cx, target_place, Level::General, Section::Zone);
                beats.push(beat(Aim::SettingsZone, Deed::Do));
                beats.extend(self.settings_end(cx));
                beats
            }
            Command::FavouriteTimeframes { add, remove, only } => {
                self.beats_favourite_timeframes(cx, target_place, add, remove, only)
            }
            Command::GetChartSettings { .. } => vec![beat(Aim::Chart, Deed::Do)],
            Command::AddIndicator { definition, .. } if study_seen => {
                self.beats_add_indicator(definition)
            }
            Command::IndicatorInputs {
                chart, indicator, ..
            } if study_seen => self.beats_indicator_inputs(cx, *chart, indicator, thing_open),
            Command::RemoveIndicator { chart, indicator } if study_seen => {
                match self.find_indicator(cx, *chart, indicator) {
                    Some(found) => vec![
                        beat(Aim::StudyButton, Deed::IndicatorsOpen),
                        beat(
                            Aim::Indicators(live_id!(mine), Some(LiveId::from_str(found.id()))),
                            Deed::DoCloseIndicators,
                        ),
                    ],
                    None => vec![beat(Aim::Chart, Deed::Do)],
                }
            }
            Command::OpenGuide(Guide::App) if seen(self, ids!(tour)) => {
                vec![beat(Aim::Widget(ids!(tour)), Deed::Do)]
            }
            Command::OpenGuide(Guide::ChartSettings) => {
                let mut beats = self.settings_open_beats(cx, target_place);
                beats.push(beat(Aim::Widget(ids!(chart_settings.guide_btn)), Deed::Do));
                beats
            }
            Command::OpenGuide(Guide::PineEditor) if editor_open || seen(self, ids!(pine_open)) => {
                let mut beats = Vec::new();
                if !editor_open {
                    beats.push(beat(Aim::Widget(ids!(pine_open)), Deed::PineOpen));
                }
                beats.push(beat(Aim::Widget(ids!(pine_editor.guide_btn)), Deed::Do));
                beats
            }
            Command::FocusArea { area, .. } => vec![
                beat(Aim::Chart, Deed::FocusViewport(*area)),
                beat(Aim::Chart, Deed::Do),
            ],
            Command::Draw { .. } => {
                // Live multi-cursor wave animation is driven by `DrawMotion` once `Deed::Do` starts.
                vec![beat(Aim::Chart, Deed::Do)]
            }
            Command::UpdateDrawing { .. } | Command::DeleteDrawings { .. } => {
                vec![beat(Aim::Chart, Deed::Do)]
            }
            _ => vec![beat(Aim::Chart, Deed::Do)],
        };
        if let Some(focus) = focus {
            if !matches!(beats.first().map(|one| &one.aim), Some(Aim::Chart)) {
                beats.insert(0, focus);
            }
        }
        // If the Pine editor modal is open and this step is NOT a Pine command,
        // move Zoni's cursor to the editor's close button and close it first.
        let is_pine_step = matches!(
            command,
            Command::WritePine { .. } | Command::OpenGuide(Guide::PineEditor)
        );
        if editor_open && !is_pine_step {
            beats.insert(
                0,
                beat(Aim::Widget(ids!(pine_editor.close)), Deed::PineClose),
            );
        }
        beats
    }

    /// Plans pointer beats for choosing a preset or drawn chart layout.
    /// A timeframe through the chart's own picker when there are several charts, else
    /// through its button on the toolbar.
    fn beats_timeframe(&mut self, cx: &mut Cx, place: usize, timeframe: Timeframe) -> Vec<Beat> {
        let picker = ids!(timeframe);
        let mut pane_seen = false;
        if self.charts(cx).len() > 1 {
            self.with_pane(cx, place, |cx, pane| {
                pane_seen = pane.spot(cx, picker).is_some()
            });
        }
        if pane_seen {
            let row = LiveId::from_str(timeframe.as_str());
            return vec![
                beat(Aim::Pane(picker), Deed::PaneOpen(picker)),
                beat(Aim::PaneRow(picker, row), Deed::PaneDoClose(picker)),
            ];
        }
        let button = INTERVALS
            .into_iter()
            .zip(Timeframe::all())
            .find(|(_, one)| *one == timeframe)
            .map(|(id, _)| id)
            .filter(|id| {
                let widget = self.ui.widget(cx, id);
                let rect = widget.area().rect(cx);
                widget.visible() && rect.size.x > 1.0 && rect.size.y > 1.0
            });
        match button {
            Some(button) => vec![beat(Aim::Widget(button), Deed::Do)],
            None => vec![beat(Aim::Chart, Deed::Do)],
        }
    }

    /// Enlarging or shrinking a chart presses its button in the chart's corner, when that
    /// changes anything.
    fn beats_zoom(&mut self, cx: &mut Cx, place: usize, on: bool) -> Vec<Beat> {
        let solo = self.with_grid(cx, |_, grid| grid.solo()).flatten();
        let pressed = match (on, solo) {
            (true, Some(shown)) => shown != place,
            (true, None) => true,
            (false, shown) => shown.is_some(),
        };
        let place = if on { place } else { solo.unwrap_or(place) };
        let button = ids!(expand_button);
        let mut seen = false;
        if pressed && self.charts(cx).len() > 1 {
            self.with_pane(cx, place, |cx, pane| seen = pane.spot(cx, button).is_some());
        }
        if seen {
            vec![beat(Aim::Pane(button), Deed::Do)]
        } else {
            vec![beat(Aim::Chart, Deed::Do)]
        }
    }

    fn beats_layout(&self, layout: &AiLayout) -> Vec<Beat> {
        let open = beat(Aim::Widget(ids!(arrangement)), Deed::Open(LAYOUT_POP));
        match layout {
            AiLayout::Preset(arrangement) => {
                let at = Arrangement::ALL
                    .iter()
                    .position(|one| one == arrangement)
                    .unwrap_or(0);
                let choice = LAYOUT_CHOICES[at.min(LAYOUT_CHOICES.len() - 1)];
                vec![
                    open,
                    beat(Aim::Inside(LAYOUT_POP, choice), Deed::DoClose(LAYOUT_POP)),
                ]
            }
            AiLayout::Grid { .. } | AiLayout::Blocks(_) => {
                // Each chart is drawn on the board, press to release.
                let mut beats = vec![open];
                for block in layout_blocks(layout) {
                    let (x, y) = (block.x, block.y);
                    let (to_x, to_y) = (x + block.wide - 1, y + block.tall - 1);
                    beats.push(beat(Aim::Cell(x, y), Deed::BoardPress(x, y)));
                    beats.push(beat(Aim::Cell(to_x, to_y), Deed::BoardRelease(to_x, to_y)));
                }
                beats.push(beat(
                    Aim::Inside(LAYOUT_POP, ids!(draw_apply)),
                    Deed::DoClose(LAYOUT_POP),
                ));
                beats
            }
        }
    }

    /// Plans pointer beats for selecting or deleting a workspace tab.
    fn beats_workspace(&self, command: &Command, name: &str) -> Vec<Beat> {
        let wanted = name.to_lowercase();
        let found = self
            .workspaces
            .tabs()
            .open()
            .iter()
            .find(|one| one.name.to_lowercase() == wanted)
            .map(|one| one.id);
        let close = matches!(command, Command::DeleteWorkspace(_));
        match found {
            // Its own tab (and for a delete, the x on it), not the middle of the row.
            Some(id) if close => vec![
                beat(Aim::Workspace(id, false), Deed::Focus),
                beat(Aim::Workspace(id, true), Deed::Do),
            ],
            Some(id) => vec![beat(Aim::Workspace(id, false), Deed::Do)],
            None => vec![beat(Aim::Widget(ids!(tabs)), Deed::Do)],
        }
    }

    /// Plans pointer beats for pasting, checking, and applying a Pine script.
    fn beats_write_pine(&self, source: &str, editor_open: bool) -> Vec<Beat> {
        use crate::features::pine_editor::code_menu::{PASTE, SELECT_ALL};
        // As a person would: right click, Select all, right click, Paste, Check.
        let code = Aim::Widget(ids!(pine_editor.code));
        let mut beats = Vec::new();
        if !editor_open {
            beats.push(beat(Aim::Widget(ids!(pine_open)), Deed::PineOpen));
        }
        beats.extend([
            beat(code, Deed::CodeMenu),
            beat(
                Aim::Row(CODE_MENU, SELECT_ALL),
                Deed::CodePick(SELECT_ALL, None),
            ),
            beat(code, Deed::CodeMenu),
            beat(
                Aim::Row(CODE_MENU, PASTE),
                Deed::CodePick(PASTE, Some(source.to_string())),
            ),
            beat(
                Aim::Widget(ids!(pine_editor.check)),
                Deed::PineCheck(source.to_string()),
            ),
            beat(Aim::Widget(ids!(pine_editor.apply)), Deed::PineApply),
        ]);
        beats
    }

    /// Plans pointer beats for changing one chart setting key.
    fn beats_chart_setting(
        &mut self,
        cx: &mut Cx,
        target_place: usize,
        layer: &SettingLayer,
        key: SettingKey,
    ) -> Vec<Beat> {
        let level = match layer {
            SettingLayer::All => Level::General,
            SettingLayer::Symbol => Level::Symbol,
            SettingLayer::Timeframe => Level::Timeframe,
        };
        match level.find(key) {
            Some((section, _)) => {
                let mut beats = self.settings_beats(cx, target_place, level, section);
                let colour = matches!(key.kind(), zt_application::chart_settings::Kind::Colour);
                if colour {
                    // As a person would: open its picker, choose, close it again.
                    beats.extend([
                        beat(Aim::SettingsKey(key), Deed::PickStart(key)),
                        beat(Aim::SettingsPicker, Deed::Do),
                        beat(Aim::SettingsKey(key), Deed::PickStop),
                    ]);
                } else {
                    beats.push(beat(Aim::SettingsKey(key), Deed::Do));
                }
                beats.extend(self.settings_end(cx));
                beats
            }
            None => vec![beat(Aim::Chart, Deed::Do)],
        }
    }

    /// Plans pointer beats for toggling favourite timeframes in Chart settings.
    fn beats_favourite_timeframes(
        &mut self,
        cx: &mut Cx,
        target_place: usize,
        add: &[Timeframe],
        remove: &[Timeframe],
        only: &Option<Vec<Timeframe>>,
    ) -> Vec<Beat> {
        let mut beats = self.settings_beats(cx, target_place, Level::General, Section::Bar);
        let wanted = tools::favourites_after(self.prefs.bar, add, remove, only.as_deref());
        // Those to switch on first, so the toolbar is never left empty on the way.
        let mut changed: Vec<Timeframe> = Timeframe::all()
            .filter(|one| self.prefs.bar.has(*one) != wanted.has(*one))
            .collect();
        changed.sort_by_key(|one| !wanted.has(*one));
        if changed.is_empty() {
            beats.push(beat(Aim::SettingsTab(Section::Bar), Deed::Do));
        }
        for timeframe in changed {
            beats.push(beat(
                Aim::SettingsBar(timeframe),
                Deed::ToggleBar(timeframe),
            ));
        }
        beats.extend(self.settings_end(cx));
        beats
    }

    /// Plans pointer beats for searching and adding a built-in indicator.
    fn beats_add_indicator(&self, definition: &str) -> Vec<Beat> {
        let name = zt_studies::definition(definition).map_or(String::new(), |one| {
            self.locale.indicator(one.id).to_string()
        });
        vec![
            beat(Aim::StudyButton, Deed::IndicatorsOpen),
            beat(
                Aim::Indicators(live_id!(find), None),
                Deed::IndicatorSearch(name),
            ),
            beat(
                Aim::Indicators(live_id!(all), Some(LiveId::from_str(definition))),
                Deed::DoCloseIndicators,
            ),
        ]
    }

    /// Plans pointer beats for opening an indicator's settings and updating its inputs.
    fn beats_indicator_inputs(
        &mut self,
        cx: &mut Cx,
        chart: Option<usize>,
        indicator: &str,
        thing_open: bool,
    ) -> Vec<Beat> {
        match self.find_indicator(cx, chart, indicator) {
            // Its settings window may still be open from the step before.
            Some(found) if thing_open && self.chart.open_thing == found.id() => {
                vec![beat(Aim::Widget(THING_CARD), Deed::Do)]
            }
            Some(found) => {
                let row = LiveId::from_str(found.id());
                let mut beats = Vec::new();
                if thing_open {
                    beats.push(beat(Aim::Widget(THING_CLOSE), Deed::CloseThing));
                }
                beats.extend([
                    beat(Aim::StudyButton, Deed::IndicatorsOpen),
                    beat(
                        Aim::Indicators(live_id!(mine), Some(row)),
                        Deed::IndicatorSettings(found.id().to_string()),
                    ),
                    beat(Aim::Widget(THING_CARD), Deed::Do),
                ]);
                beats
            }
            None => vec![beat(Aim::Chart, Deed::Do)],
        }
    }

    /// Opening Chart settings for the step's chart, as a person would: the pane's button
    /// when several charts show it, otherwise a right click on the chart and its menu.
    fn settings_open_beats(&mut self, cx: &mut Cx, place: usize) -> Vec<Beat> {
        let dialog = self.ui.chart_settings_dialog(cx, ids!(chart_settings));
        if dialog.is_open(cx) {
            return Vec::new();
        }
        let mut button = None;
        self.with_pane(cx, place, |cx, pane| {
            button = pane.spot(cx, ids!(settings_button));
        });
        if button.is_some() && self.charts(cx).len() > 1 {
            return vec![beat(Aim::Pane(ids!(settings_button)), Deed::OpenSettings)];
        }
        vec![
            beat(Aim::Chart, Deed::ChartMenu),
            beat(Aim::PaneMenu(live_id!(settings)), Deed::OpenSettings),
        ]
    }

    /// Chart settings open on a layer and a section.
    /// Only what is not shown already is pressed: the layer, then the section.
    fn settings_beats(
        &mut self,
        cx: &mut Cx,
        place: usize,
        level: Level,
        section: Section,
    ) -> Vec<Beat> {
        let mut beats = self.settings_open_beats(cx, place);
        let (shown_level, shown_section) = self.settings_dialog(cx).shown();
        if shown_level != level {
            beats.push(beat(Aim::SettingsLevel(level), Deed::SettingsLevel(level)));
        }
        if shown_level != level || shown_section != section {
            beats.push(beat(
                Aim::SettingsTab(section),
                Deed::SettingsGo(level, section),
            ));
        }
        beats
    }

    /// Chart settings stay open after a step: the next one may work in it too, and what is
    /// left open is closed when the run tidies up.
    fn settings_end(&self, _cx: &mut Cx) -> Vec<Beat> {
        Vec::new()
    }

    /// The Indicators menu of `place`: the pane's own when it shows one.
    pub(super) fn study_menu_at(
        &self,
        cx: &mut Cx,
        place: usize,
    ) -> crate::features::indicators::IndicatorMenuRef {
        let mut found = None;
        self.with_pane(cx, place, |cx, pane| {
            let menu = pane.indicator_menu(cx);
            if menu.button_spot(cx).is_some() {
                found = Some(menu);
            }
        });
        found.unwrap_or_else(|| self.ui.indicator_menu(cx, ids!(indicator_menu)))
    }

    /// A close the pointer would press with nothing open to close is left out.
    pub(super) fn skip_idle_closes(&mut self, cx: &mut Cx) {
        loop {
            let Some(deed) = self
                .zoni
                .ai_run
                .as_ref()
                .and_then(|run| run.beats.front().map(|one| one.deed.clone()))
            else {
                return;
            };
            let idle = match deed {
                Deed::Close(path) => !self.ui.popover(cx, path).is_open(),
                Deed::CloseSettings => !self.settings_dialog(cx).is_open(cx),
                Deed::CloseThing => !self
                    .ui
                    .settings_dialog(cx, ids!(thing_settings))
                    .is_open(cx),
                _ => false,
            };
            if !idle {
                return;
            }
            if let Some(run) = self.zoni.ai_run.as_mut() {
                run.beats.pop_front();
            }
        }
    }

    /// What the steps left open is closed, the way a person would, before the pointer goes.
    pub(super) fn tidy_ai(&mut self, cx: &mut Cx) {
        let mut beats = Vec::new();
        if self
            .ui
            .settings_dialog(cx, ids!(thing_settings))
            .is_open(cx)
        {
            beats.push(beat(Aim::Widget(THING_CLOSE), Deed::CloseThing));
        }
        if self.settings_dialog(cx).is_open(cx) {
            beats.push(beat(Aim::Widget(SETTINGS_CLOSE), Deed::CloseSettings));
        }
        if beats.is_empty() {
            return self.end_ai_run(cx);
        }
        if let Some(run) = self.zoni.ai_run.as_mut() {
            run.beats = beats.into();
            run.tidying = true;
            run.started = None;
        }
        self.aim_ai(cx);
    }

    /// The pointer fades; the chat opens again only when allowed (never mid-MCP session).
    pub(super) fn end_ai_run(&mut self, cx: &mut Cx) {
        let panel = self.ui.assistant_panel(cx, ids!(assistant));
        panel.set_busy(cx, None);
        // Ensure no leftover drawing popover or tool lock remains after Zoni finishes.
        self.ui.drawing_rail(cx, ids!(drawing_rail)).close(cx);
        for place in 0..self.charts(cx).len() {
            self.with_pane(cx, place, |cx, pane| {
                pane.drawing_bar_close_popovers(cx);
                pane.close_inline_words_silent(cx);
            });
        }
        self.chart.hand.tool = None;
        self.refresh_tools(cx);
        // Between an MCP chat's calls the run only pauses: what the person opened stays open.
        if !self.zoni.assistant.mcp.on {
            panel.release_kept_open();
        }
        let unfold_direct = {
            let Some(run) = self.zoni.ai_run.as_mut() else {
                return;
            };
            run.ending = true;
            run.started = None;
            run.tidying = false;
            if self.zoni.assistant.mcp.on {
                // Keep the panel folded while MCP is connected; only reopen on
                // (a) session end, (b) 8s quiet after send_message, or (c) user click.
                run.unfold = false;
                false
            } else {
                std::mem::take(&mut run.unfold)
            }
        };
        if unfold_direct {
            self.unfold_panel(cx, UnfoldReason::DirectRunFinished);
        }
    }

    /// An indicator on the step's chart by its id or its name, as get_state gives them.
    pub(super) fn find_indicator(
        &mut self,
        cx: &mut Cx,
        chart: Option<usize>,
        wanted: &str,
    ) -> Option<zt_studies::Indicator> {
        let place = chart.unwrap_or_else(|| self.place(cx));
        let (_, list) = self.indicators_at(cx, place);
        let all = studies::read_all(&list);
        let wanted = wanted.trim().to_lowercase();
        let named = |one: &zt_studies::Indicator| {
            let name = one.label(self.locale.indicator(one.definition_id()));
            [
                one.id().to_lowercase(),
                name.to_lowercase(),
                one.definition_id().to_lowercase(),
            ]
        };
        let found = all
            .iter()
            .find(|one| one.id().to_lowercase() == wanted)
            .or_else(|| all.iter().find(|one| named(one).contains(&wanted)))
            .or_else(|| {
                all.iter()
                    .find(|one| named(one).iter().any(|name| name.contains(&wanted)))
            });
        found.cloned()
    }

    pub(super) fn settings_dialog(
        &self,
        cx: &mut Cx,
    ) -> crate::features::chart_settings::ChartSettingsDialogRef {
        self.ui.chart_settings_dialog(cx, ids!(chart_settings))
    }

    /// The layout board in the layout popover.
    pub(super) fn board(&self, cx: &mut Cx) -> crate::features::chart_panes::board::ChartBoardRef {
        self.ui
            .popover(cx, LAYOUT_POP)
            .content()
            .chart_board(cx, ids!(board))
    }

    /// Where the workspace "+" or the open tab is, while the tabs are shown.
    pub(super) fn tabs_spot(&self, cx: &mut Cx, add: bool) -> Option<Rect> {
        self.ui.workspace_tabs(cx, ids!(tabs)).spot(add)
    }
}
