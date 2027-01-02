use super::*;

impl App {
    /// Does one change the way the person's own click would.
    pub(super) fn ai_execute(&mut self, cx: &mut Cx, command: &Command) -> Result<String, String> {
        let count = self.workspaces.tabs().active().charts.len();
        if let Some(chart) = command.chart() {
            if chart >= count {
                return Err(format!(
                    "There is no chart {}: the layout has {count}.",
                    chart + 1
                ));
            }
            // Drawing on or looking at a chart does not make it the selected one.
            let on_chart_only = matches!(
                command,
                Command::Draw { .. }
                    | Command::FocusArea { .. }
                    | Command::UpdateDrawing { .. }
                    | Command::DeleteDrawings { .. }
            );
            if !on_chart_only {
                self.activate(cx, chart);
            }
        }
        match command {
            Command::GetState | Command::PineReference { .. } | Command::DrawingTools => {}
            Command::Theme { light } => {
                let theme = if *light { Theme::Light } else { Theme::Dark };
                self.navigate(cx, NavAction::Theme(theme));
            }
            Command::Accent(colour) => self.navigate(cx, NavAction::Accent(*colour)),
            Command::InterfaceSize(percent) => {
                let scale = percent.map_or(
                    zt_application::preferences::ui_scale::UiScale::Auto,
                    zt_application::preferences::ui_scale::UiScale::Percent,
                );
                self.navigate(cx, NavAction::UiScale(scale));
            }
            Command::Language { vietnamese } => {
                let locale = if *vietnamese { Locale::Vi } else { Locale::En };
                self.navigate(cx, NavAction::Locale(locale));
            }
            Command::Layout(AiLayout::Preset(arrangement)) => {
                let arrangement = *arrangement;
                self.edit_charts(cx, |tabs| tabs.set_arrangement(arrangement));
            }
            Command::Layout(layout @ (AiLayout::Grid { .. } | AiLayout::Blocks(_))) => {
                // Existing charts keep their places in order; new places get new charts.
                let blocks: Vec<_> = layout_blocks(layout)
                    .into_iter()
                    .enumerate()
                    .map(|(index, block)| (block, (index < count).then_some(index)))
                    .collect();
                self.edit_charts(cx, |tabs| tabs.set_drawn(&blocks));
            }
            Command::FocusChart(_) => {}
            Command::ZoomChart { on, .. } => {
                if count < 2 {
                    return Err("There is only one chart: nothing to enlarge.".into());
                }
                let place = self.place(cx);
                let solo = self.with_grid(cx, |_, grid| grid.solo()).flatten();
                let toggle = match (on, solo) {
                    (true, Some(shown)) if shown == place => None,
                    (true, _) => Some(place),
                    (false, Some(shown)) => Some(shown),
                    (false, None) => None,
                };
                if let Some(place) = toggle {
                    self.with_grid(cx, |cx, grid| grid.toggle_solo(cx, place));
                    self.refresh_panes(cx);
                }
            }
            Command::Timeframe { timeframe, .. } => self.pick_timeframe(cx, *timeframe),
            Command::ChartType { kind, .. } => return self.exec_chart_type(cx, kind),
            Command::Symbol { symbol, source, .. } => return self.exec_symbol(cx, symbol, source),
            Command::NewWorkspace(name) => {
                self.navigate(cx, NavAction::AddTab);
                if let Some(name) = name {
                    let id = self.workspaces.tabs().active().id;
                    self.navigate(cx, NavAction::RenameTab(id, name.clone()));
                }
            }
            Command::RenameWorkspace(name) => {
                let id = self.workspaces.tabs().active().id;
                self.navigate(cx, NavAction::RenameTab(id, name.clone()));
            }
            Command::DuplicateWorkspace => self.navigate(cx, NavAction::CopyTab),
            Command::SelectWorkspace(name) => return self.exec_select_workspace(cx, name),
            Command::QuickTradeBar(mode) => self.navigate(cx, NavAction::QuickTradeBar(*mode)),
            Command::DeleteWorkspace(name) => return self.exec_delete_workspace(cx, name),
            Command::CloseGuide => return self.exec_close_guide(cx),
            Command::GetChartSettings { .. } => {
                return Ok(self.ai_chart_settings(cx).to_string());
            }
            Command::ChartSetting {
                layer, key, value, ..
            } => return self.exec_chart_setting(cx, layer, key, value),
            Command::TimeZone(zone) => self.set_zone(cx, zone.clone()),
            Command::FavouriteTimeframes { add, remove, only } => {
                let bar = tools::favourites_after(self.prefs.bar, add, remove, only.as_deref());
                self.put_bar(cx, bar);
            }
            Command::AddIndicator {
                definition, inputs, ..
            } => return self.exec_add_indicator(cx, definition, inputs),
            Command::IndicatorInputs {
                indicator, inputs, ..
            } => return self.exec_indicator_inputs(cx, indicator, inputs),
            Command::RemoveIndicator { indicator, .. } => {
                let Some(found) = self.find_indicator(cx, None, indicator) else {
                    return Err(format!("There is no indicator {indicator} on this chart."));
                };
                let place = self.place(cx);
                let id = found.id().to_string();
                self.change_indicators(cx, place, IndicatorChange::Remove(id));
            }
            Command::OpenGuide(Guide::App) => self.open_tour(cx),
            Command::OpenGuide(Guide::ChartSettings) => {
                let dialog = self.settings_dialog(cx);
                if !dialog.is_open(cx) {
                    dialog.open(cx);
                }
                dialog.open_guide(cx);
            }
            Command::OpenGuide(Guide::PineEditor) => {
                let editor = self.ui.pine_editor(cx, ids!(pine_editor));
                if editor.open_source(cx).is_none() {
                    self.chart.pine_place = self.place(cx);
                    let context = self.pine_context(cx, self.chart.pine_place);
                    let editor = self.ui.pine_editor(cx, ids!(pine_editor));
                    editor.open(cx, "", None, &context, self.locale);
                    editor.suppress_keyboard(cx);
                }
                self.ui.pine_editor(cx, ids!(pine_editor)).open_tour(cx);
            }
            Command::WritePine { source, .. } => {
                self.chart.pine_place = self.place(cx);
                let context = self.pine_context(cx, self.chart.pine_place);
                let editor = self.ui.pine_editor(cx, ids!(pine_editor));
                editor.open(cx, source, None, &context, self.locale);
                editor.suppress_keyboard(cx);
                return Self::pine_outcome(source);
            }
            Command::GetCandles { .. }
            | Command::GetChartContext { .. }
            | Command::GetMarketStructure { .. }
            | Command::GetCalendar { .. }
            | Command::GetOrderFlow { .. }
            | Command::ScreenshotChart { .. } => {}
            Command::FocusArea { area, .. } => return self.exec_focus_area(cx, command, area),
            Command::Draw { focus, items, .. } => {
                return self.exec_draw(cx, command, focus, items);
            }
            Command::UpdateDrawing { id, fields, .. } => {
                return self.exec_update_drawing(cx, command, id, fields);
            }
            Command::DeleteDrawings { target, .. } => {
                return self.exec_delete_drawings(cx, command, target);
            }
        }
        Ok("Done.".into())
    }

    /// Switches the active chart's type, rejecting Footprint/Heatmap when the symbol has no order flow.
    fn exec_chart_type(&mut self, cx: &mut Cx, kind: &ChartKind) -> Result<String, String> {
        if matches!(kind, ChartKind::Footprint | ChartKind::Heatmap) {
            let place = self.place(cx);
            let symbol = self
                .workspaces
                .tabs()
                .active()
                .charts
                .get(place)
                .map(|one| one.symbol.clone())
                .unwrap_or_default();
            if !zt_studies::market::footprint::offers_footprint(&symbol) {
                let feature = if *kind == ChartKind::Heatmap {
                    "Liquidity Heatmap"
                } else {
                    "Footprint"
                };
                return Err(format!(
                    "{feature} is not available for {symbol}: only MT5 and Binance sources provide order flow / depth (VN & US stocks are bar-only)."
                ));
            }
        }
        self.pick_kind(cx, *kind);
        Ok("Done.".into())
    }

    /// Resolves a requested symbol/source and loads it on the active chart.
    fn exec_symbol(
        &mut self,
        cx: &mut Cx,
        symbol: &str,
        source: &Option<String>,
    ) -> Result<String, String> {
        let place = self.place(cx);
        let like = self.market.symbol(place).to_string();
        let Some(found) = self.market.resolve(symbol, &like, source.as_deref()) else {
            let sources = self.market.source_kinds().join(", ");
            return Err(match source {
                Some(source) => format!(
                    "{source} does not offer {symbol}. Sources here: {sources}. Use the bare ticker."
                ),
                None => format!(
                    "No data source here offers {symbol}. Sources here: {sources}. Use the bare ticker, without a vendor prefix."
                ),
            });
        };
        self.pick_symbol(cx, found.clone());
        Ok(format!("Done: {found}."))
    }

    /// Switches to the workspace matching `name`.
    fn exec_select_workspace(&mut self, cx: &mut Cx, name: &str) -> Result<String, String> {
        let wanted = name.to_lowercase();
        let found = self
            .workspaces
            .tabs()
            .all()
            .iter()
            .find(|one| one.name.to_lowercase() == wanted)
            .map(|one| one.id);
        let Some(id) = found else {
            return Err(format!("There is no workspace named {name}."));
        };
        self.navigate(cx, NavAction::SelectTab(id));
        Ok("Done.".into())
    }

    /// Deletes the workspace matching `name` unless it is the last one.
    fn exec_delete_workspace(&mut self, cx: &mut Cx, name: &str) -> Result<String, String> {
        let wanted = name.to_lowercase();
        let tabs = self.workspaces.tabs().all();
        if tabs.len() < 2 {
            return Err("The last workspace cannot be deleted.".into());
        }
        let Some(id) = tabs
            .iter()
            .find(|one| one.name.to_lowercase() == wanted)
            .map(|one| one.id)
        else {
            return Err(format!("There is no workspace named {name}."));
        };
        let bearer = self.auth.bearer();
        let signed_in = bearer.is_some();
        self.workspaces.delete(cx, id, bearer);
        self.load_chart(cx);
        self.refresh(cx);
        Ok(if signed_in {
            format!(
                "Asked the server to delete {name}. It is gone once the server agrees, usually \
                 within a second: check with get_state before saying it is deleted."
            )
        } else {
            "Deleted.".into()
        })
    }

    /// Closes any open Zoni guide overlay.
    fn exec_close_guide(&mut self, cx: &mut Cx) -> Result<String, String> {
        let mut closed = false;
        use zt_ui::components::ZtGuideWidgetRefExt;
        let main = self.ui.zt_guide(cx, ids!(main_tour));
        if main.is_open() {
            main.close(cx);
            closed = true;
        }
        for path in [
            ids!(chart_settings.journal),
            ids!(pine_editor.journal),
            ids!(assistant.journal),
        ] {
            let guide = self.ui.zt_guide(cx, path);
            if guide.is_open() {
                guide.close(cx);
                closed = true;
            }
        }
        if !closed {
            return Ok("No guide was open.".into());
        }
        Ok("Done.".into())
    }

    /// Updates a chart setting on the requested scope layer.
    fn exec_chart_setting(
        &mut self,
        cx: &mut Cx,
        layer: &SettingLayer,
        key: &SettingKey,
        value: &Option<serde_json::Value>,
    ) -> Result<String, String> {
        let place = self.place(cx);
        let symbol = self.market.symbol(place).to_string();
        if matches!(key, SettingKey::FootprintShow | SettingKey::HeatmapShow)
            && value.as_ref().and_then(|v| v.as_bool()) == Some(true)
            && *layer != SettingLayer::All
            && !zt_studies::market::footprint::offers_footprint(&symbol)
        {
            let feature = if *key == SettingKey::HeatmapShow {
                "Liquidity Heatmap"
            } else {
                "Footprint"
            };
            return Err(format!(
                "{feature} is not available for {symbol}: VN & US stocks are bar-only."
            ));
        }
        let open = self.workspaces.tabs().active();
        let timeframe = open
            .charts
            .get(place)
            .map_or(open.timeframe, |one| one.timeframe);
        let scope = match layer {
            SettingLayer::All => SettingScope::General,
            SettingLayer::Symbol => SettingScope::symbol(&symbol),
            SettingLayer::Timeframe => SettingScope::pair(&symbol, timeframe.as_str()),
        };
        let change = SettingChange {
            scope,
            key: *key,
            value: value.clone(),
        };
        self.settings.edit(cx, vec![change]);
        self.refresh_settings(cx);
        let shown = value
            .as_ref()
            .map_or("its default".into(), |one| one.to_string());
        Ok(format!("Done: {} is {shown}.", key.as_str()))
    }

    /// Adds a built-in indicator and applies any initial input overrides.
    fn exec_add_indicator(
        &mut self,
        cx: &mut Cx,
        definition: &str,
        inputs: &[(String, serde_json::Value)],
    ) -> Result<String, String> {
        let place = self.place(cx);
        let Some(found) = studies::definition(definition) else {
            return Err(format!("No built-in indicator {definition}."));
        };
        let (_, list) = self.indicators_at(cx, place);
        let before = studies::read_all(&list);
        if !studies::can_add(&before, found) {
            return Err(format!(
                "{} cannot be added: the chart has the most indicators it takes, or \
                 this one already and it comes once only.",
                found.name
            ));
        }
        self.change_indicators(cx, place, IndicatorChange::Add(found));
        let (_, list) = self.indicators_at(cx, place);
        let known: Vec<&str> = before.iter().map(|one| one.id()).collect();
        let added = studies::read_all(&list)
            .into_iter()
            .find(|one| !known.contains(&one.id()));
        let Some(mut added) = added else {
            return Err(format!("{} was not added.", found.name));
        };
        if !inputs.is_empty() {
            for (key, value) in inputs {
                added.put("inputs", key, value.clone());
            }
            self.change_indicators(cx, place, IndicatorChange::Put(added.clone()));
        }
        Ok(format!(
            "Done: {} added with id {}.",
            found.name,
            added.id()
        ))
    }

    /// Updates inputs of an existing built-in or Pine indicator on the active chart.
    fn exec_indicator_inputs(
        &mut self,
        cx: &mut Cx,
        indicator: &str,
        inputs: &[(String, serde_json::Value)],
    ) -> Result<String, String> {
        let Some(mut found) = self.find_indicator(cx, None, indicator) else {
            return Err(format!(
                "There is no indicator {indicator} on this chart; get_state lists them."
            ));
        };
        let place = self.place(cx);
        let pine = found.definition_id() == studies::PINE.id;
        if pine {
            let specs = found.pine_inputs();
            for (key, value) in inputs {
                let wanted = key.to_lowercase();
                let spec = specs.iter().find(|one| {
                    let field = |name: &str| {
                        one.get(name)
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_lowercase)
                    };
                    field("id").as_deref() == Some(wanted.as_str())
                        || field("title").as_deref() == Some(wanted.as_str())
                });
                let Some(spec) = spec else {
                    let names: Vec<&str> = specs
                        .iter()
                        .filter_map(|one| one.get("title")?.as_str())
                        .collect();
                    return Err(format!(
                        "The script has no input {key}; it has {}.",
                        names.join(", ")
                    ));
                };
                let id = spec["id"].as_str().unwrap_or_default().to_string();
                found.set_pine_value(&id, value.clone());
            }
        } else {
            let Some(definition) = found.definition() else {
                return Err("This indicator is not known to this app.".into());
            };
            let given = serde_json::Value::Object(inputs.iter().cloned().collect());
            for (key, value) in tools::study_inputs(definition, &given)? {
                found.put("inputs", &key, value);
            }
        }
        self.change_indicators(cx, place, IndicatorChange::Put(found.clone()));
        // The open settings window shows the new values.
        let dialog = self.ui.settings_dialog(cx, ids!(thing_settings));
        dialog.renew(cx, Subject::Indicator(found));
        Ok("Done.".into())
    }

    /// Smoothly focuses a chart pane on the requested time/price window.
    fn exec_focus_area(
        &mut self,
        cx: &mut Cx,
        command: &Command,
        area: &FocusArea,
    ) -> Result<String, String> {
        let place = self.command_place(cx, command);
        let mut already = false;
        self.with_pane(cx, place, |cx, pane| {
            already = pane.is_viewport_animating(cx);
            if !already {
                pane.focus_area_animated(
                    cx,
                    area.from_time,
                    area.to_time,
                    area.low,
                    area.high,
                    0.42,
                );
            }
        });
        Ok("Done.".into())
    }

    /// Starts a live multi-cursor drawing batch on the target chart.
    fn exec_draw(
        &mut self,
        cx: &mut Cx,
        command: &Command,
        focus: &Option<FocusArea>,
        items: &[Result<zt_assistant::analysis::DrawItem, String>],
    ) -> Result<String, String> {
        let place = self.command_place(cx, command);
        if let Some(expected) = self
            .zoni
            .ai_run
            .as_ref()
            .and_then(|r| r.target_stamp.clone())
        {
            if self.current_target_stamp(cx, place).as_ref() != Some(&expected) {
                return Err(
                    "Stale target: workspace, chart, symbol, timeframe or chart type changed."
                        .into(),
                );
            }
        }
        let Some(entry) = self.workspaces.tabs().active().charts.get(place).cloned() else {
            return Err("No active chart.".into());
        };
        let mut candles = Vec::new();
        let mut replay_now = None;
        self.with_pane(cx, place, |cx, pane| {
            candles = pane.visible_candles(cx);
            replay_now = pane.replay_cursor(cx);
        });
        if candles.is_empty() {
            return Err("Cannot draw: chart has no candle data.".into());
        }
        self.ensure_analysis_disclaimer();
        let tick = self
            .market
            .details_of(&entry.symbol)
            .and_then(|d| d.tick_size)
            .filter(|t| *t > 0.0)
            .unwrap_or(0.01);
        let bar_secs = entry.timeframe.seconds();
        let (step_id, start_pos) = self
            .zoni
            .ai_run
            .as_ref()
            .map(|r| {
                let id = r
                    .steps
                    .front()
                    .map(|(id, _)| id.clone())
                    .unwrap_or_default();
                (id, r.to)
            })
            .unwrap_or_else(|| (String::new(), dvec2(200.0, 200.0)));
        // Draw calls queued right behind this one for the same chart run together:
        // more cursors at once and one save, instead of one batch after another.
        let mut all_items = items.to_vec();
        let mut merged = Vec::new();
        let count = self.charts(cx).len();
        let current = self.place(cx);
        if let Some(run) = self.zoni.ai_run.as_mut() {
            while let Some((
                _,
                Command::Draw {
                    chart, items: more, ..
                },
            )) = run.steps.get(1)
            {
                let same = chart.filter(|one| *one < count).unwrap_or(current) == place;
                if !same || all_items.len() + more.len() > 40 {
                    break;
                }
                all_items.extend(more.iter().cloned());
                if let Some((id, _)) = run.steps.remove(1) {
                    merged.push(id);
                }
            }
        }
        // A `tool` item is built by the chart, as its tool would build it.
        let sketches = self.draw_sketches(cx, place, &all_items);
        let mut motion = super::draw_motion::DrawMotion::new(super::draw_motion::DrawInput {
            place,
            step_id,
            focus: *focus,
            raw_items: &all_items,
            candles: &candles,
            bar_seconds: bar_secs,
            tick_size: tick,
            replay_now,
            start_pos,
            sketches: &sketches,
            group: match command {
                Command::Draw { group, .. } => group.as_deref(),
                _ => None,
            },
        })?;
        motion.merged_steps = merged;
        self.begin_zoni_draw_batch(cx, place);
        if let Some(run) = self.zoni.ai_run.as_mut() {
            run.draw_motion = Some(motion);
        }
        Ok(String::new())
    }

    /// Updates fields of an existing unlocked Zoni drawing on the target chart.
    fn exec_update_drawing(
        &mut self,
        cx: &mut Cx,
        command: &Command,
        id: &str,
        fields: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<String, String> {
        let place = self.command_place(cx, command);
        if let Some(expected) = self
            .zoni
            .ai_run
            .as_ref()
            .and_then(|r| r.target_stamp.clone())
        {
            if self.current_target_stamp(cx, place).as_ref() != Some(&expected) {
                return Err(
                    "Stale target: workspace, chart, symbol, timeframe or chart type changed."
                        .into(),
                );
            }
        }
        let mut drawings = Vec::new();
        self.with_pane(cx, place, |cx, pane| drawings = pane.board_drawings(cx));
        let Some(found) = drawings.iter().find(|d| d.id() == id) else {
            return Err(format!("Drawing `{id}` not found on this chart."));
        };
        let mut candles = Vec::new();
        let mut replay_now = None;
        self.with_pane(cx, place, |cx, pane| {
            candles = pane.visible_candles(cx);
            replay_now = pane.replay_cursor(cx);
        });
        let bar = self
            .workspaces
            .tabs()
            .active()
            .charts
            .get(place)
            .map_or(60, |one| one.timeframe.seconds())
            .max(60) as f64;
        let times = candles.first().zip(candles.last()).map(|(first, last)| {
            let first = first.time.value() as f64 - bar * 100.0;
            let last = replay_now.map_or(
                last.time.value() as f64 + bar * zt_assistant::analysis::MAX_FUTURE_BARS as f64,
                |now| now as f64,
            );
            (first, last)
        });
        let band = zt_assistant::analysis_checks::price_band(&candles);
        zt_assistant::analysis_checks::check_update(found, fields, band, times)?;
        let mutation = update_zoni_drawing(found, fields)?;
        if let Some((step_id, start_pos)) = self.zoni.ai_run.as_ref().map(|r| {
            let sid = r.steps.front().map(|(s, _)| s.clone()).unwrap_or_default();
            (sid, r.to)
        }) {
            let mut plot = Rect::default();
            let mut screen_pts = Vec::new();
            let raw_pts = super::draw_motion::drawing_time_price_points(found);
            self.with_pane(cx, place, |cx, pane| {
                plot = pane.plot_rect(cx);
                for (t, p) in &raw_pts {
                    if let Some(px) = pane.screen_point_in_plot(cx, *t, *p, 10.0) {
                        screen_pts.push(px);
                    }
                }
            });
            let target_px = if screen_pts.is_empty() {
                plot.pos + plot.size * 0.5
            } else {
                let sum = screen_pts.iter().fold(dvec2(0.0, 0.0), |acc, p| acc + *p);
                sum / (screen_pts.len() as f64)
            };
            let motion = super::draw_motion::DrawMotion::new_update(
                place,
                step_id,
                id.to_string(),
                target_px,
                fields,
                mutation,
                start_pos,
            );
            self.begin_zoni_draw_batch(cx, place);
            if let Some(run) = self.zoni.ai_run.as_mut() {
                run.draw_motion = Some(motion);
            }
            return Ok(String::new());
        }
        self.with_pane(cx, place, |cx, pane| {
            pane.with_chart(cx, |cx, chart| {
                chart.edit_board(cx, |board, _, _| board.apply_mutations(vec![mutation]));
            });
        });
        Ok(format!("Updated Zoni drawing `{id}`."))
    }

    /// Deletes unlocked Zoni drawings matching `target` on the target chart.
    fn exec_delete_drawings(
        &mut self,
        cx: &mut Cx,
        command: &Command,
        target: &DeleteTarget,
    ) -> Result<String, String> {
        let place = self.command_place(cx, command);
        let mut drawings = Vec::new();
        self.with_pane(cx, place, |cx, pane| drawings = pane.board_drawings(cx));
        let mut to_remove = Vec::new();
        let mut refused = Vec::new();
        match target {
            DeleteTarget::ZoniAll => {
                for d in &drawings {
                    if is_zoni_drawing(d) {
                        if d.is_locked() {
                            refused.push(format!("{}: locked", d.id()));
                        } else {
                            to_remove.push(d.id().to_string());
                        }
                    }
                }
            }
            DeleteTarget::Group(group) => {
                for d in &drawings {
                    if is_zoni_drawing(d)
                        && zt_assistant::analysis::zoni_group(d).as_deref() == Some(group.as_str())
                    {
                        if d.is_locked() {
                            refused.push(format!("{}: locked", d.id()));
                        } else {
                            to_remove.push(d.id().to_string());
                        }
                    }
                }
                if to_remove.is_empty() && refused.is_empty() {
                    return Err(format!("No Zoni drawing in group `{group}`."));
                }
            }
            DeleteTarget::Ids(ids) => {
                for id in ids {
                    match drawings.iter().find(|d| d.id() == id) {
                        Some(d) => match can_zoni_modify(d) {
                            Ok(()) => to_remove.push(id.clone()),
                            Err(why) => refused.push(format!("{id}: {why}")),
                        },
                        None => refused.push(format!("{id}: not found")),
                    }
                }
            }
        }
        if to_remove.is_empty() && !refused.is_empty() {
            return Err(format!("Refused: {}", refused.join("; ")));
        }
        if !to_remove.is_empty() {
            if let Some((step_id, start_pos)) = self.zoni.ai_run.as_ref().map(|r| {
                let sid = r.steps.front().map(|(s, _)| s.clone()).unwrap_or_default();
                (sid, r.to)
            }) {
                let mut plot = Rect::default();
                let mut boxes = Vec::new();
                let mut fallback_mutations = Vec::new();
                self.with_pane(cx, place, |cx, pane| {
                    plot = pane.plot_rect(cx);
                    let fallback_center = plot.pos + plot.size * 0.5;
                    for id in &to_remove {
                        if let Some(d) = drawings.iter().find(|one| one.id() == id) {
                            fallback_mutations.push(zt_core::drawings::Mutation {
                                id: id.clone(),
                                before: Some(d.clone()),
                                after: None,
                            });
                            let raw_pts = super::draw_motion::drawing_time_price_points(d);
                            let mut min_x = f64::INFINITY;
                            let mut min_y = f64::INFINITY;
                            let mut max_x = f64::NEG_INFINITY;
                            let mut max_y = f64::NEG_INFINITY;
                            for (t, p) in &raw_pts {
                                if let Some(px) = pane.screen_point_in_plot(cx, *t, *p, 10.0) {
                                    min_x = min_x.min(px.x);
                                    min_y = min_y.min(px.y);
                                    max_x = max_x.max(px.x);
                                    max_y = max_y.max(px.y);
                                }
                            }
                            let (min_pt, max_pt) = if min_x.is_finite() {
                                (dvec2(min_x, min_y), dvec2(max_x, max_y))
                            } else {
                                (fallback_center, fallback_center)
                            };
                            boxes.push((id.clone(), min_pt, max_pt));
                        }
                    }
                });
                let motion = super::draw_motion::DrawMotion::new_delete(
                    place,
                    step_id,
                    boxes,
                    plot,
                    refused,
                    fallback_mutations,
                    start_pos,
                );
                self.begin_zoni_draw_batch(cx, place);
                if let Some(run) = self.zoni.ai_run.as_mut() {
                    run.draw_motion = Some(motion);
                }
                return Ok(String::new());
            }
            let remove_list = to_remove.clone();
            self.with_pane(cx, place, |cx, pane| {
                pane.with_chart(cx, |cx, chart| {
                    chart.edit_board(cx, |board, _, _| {
                        board.remove_ids(&remove_list);
                    });
                });
            });
        }
        Ok(serde_json::json!({
            "deleted": to_remove,
            "refused": refused,
        })
        .to_string())
    }
}
