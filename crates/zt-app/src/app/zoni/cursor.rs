use super::*;

impl App {
    /// Where an aim is now, on the window.
    fn aim_spot(&mut self, cx: &mut Cx, aim: Aim, command: &Command) -> Option<DVec2> {
        let usable = |rect: Rect| (rect.size.x > 1.0 && rect.size.y > 1.0).then_some(rect);
        let rect = match aim {
            Aim::Widget(path) => usable(self.ui.widget(cx, path).area().rect(cx)),
            Aim::Row(pop, row) => {
                let menu = self.ui.popover(cx, pop).content().zt_menu(cx, ids!(menu));
                let place = menu.place_of(cx, row).and_then(usable);
                return place
                    .map(|one| dvec2(one.pos.x + one.size.x.min(120.0) * 0.45, one.center().y));
            }
            Aim::Inside(pop, path) => {
                let content = self.ui.popover(cx, pop).content();
                usable(content.widget(cx, path).area().rect(cx))
            }
            Aim::Top(path) => {
                let rect = usable(self.ui.widget(cx, path).area().rect(cx))?;
                return Some(dvec2(rect.pos.x + rect.size.x * 0.3, rect.pos.y + 18.0));
            }
            Aim::Chart => return Some(self.ai_target(cx, command)),
            Aim::Tab(add) => self.tabs_spot(cx, add),
            Aim::Workspace(id, close) => self.ui.workspace_tabs(cx, ids!(tabs)).spot_of(id, close),
            Aim::Cell(x, y) => return self.board(cx).cell_spot(cx, (x, y)),
            Aim::Pane(path) => {
                let (place, mut found) = (self.command_place(cx, command), None);
                self.with_pane(cx, place, |cx, pane| found = pane.spot(cx, path));
                found
            }
            Aim::PaneRow(path, row) => {
                let (place, mut found) = (self.command_place(cx, command), None);
                self.with_pane(cx, place, |cx, pane| found = pane.picker_row(cx, path, row));
                let place = found.and_then(usable)?;
                return Some(dvec2(
                    place.pos.x + place.size.x.min(120.0) * 0.45,
                    place.center().y,
                ));
            }
            Aim::PaneMenu(row) => {
                let (place, mut found) = (self.command_place(cx, command), None);
                self.with_pane(cx, place, |cx, pane| {
                    found = pane.chart_menu_spot(cx, row, false);
                });
                let place = found.and_then(usable)?;
                return Some(dvec2(
                    place.pos.x + place.size.x.min(120.0) * 0.45,
                    place.center().y,
                ));
            }
            Aim::SettingsLevel(level) => self.settings_dialog(cx).level_spot(cx, level),
            Aim::SettingsTab(section) => self.settings_dialog(cx).section_spot(cx, section),
            Aim::SettingsKey(key) => self.settings_dialog(cx).control_spot(cx, key),
            Aim::SettingsPicker => {
                let rect = self.settings_dialog(cx).picker_spot(cx)?;
                // Towards the middle of the colour field, where a person would press.
                return Some(dvec2(
                    rect.pos.x + rect.size.x * 0.55,
                    rect.pos.y + rect.size.y * 0.35,
                ));
            }
            Aim::SettingsZone => {
                let rect = self.settings_dialog(cx).zone_spot(cx)?;
                return Some(dvec2(rect.pos.x + rect.size.x - 80.0, rect.center().y));
            }
            Aim::SettingsBar(timeframe) => self.settings_dialog(cx).bar_spot(cx, timeframe),
            Aim::StudyButton => {
                let place = self.command_place(cx, command);
                self.study_menu_at(cx, place).button_spot(cx)
            }
            Aim::Indicators(list, row) => {
                let place = self.command_place(cx, command);
                let menu = self.study_menu_at(cx, place);
                let rect = menu.spot(cx, list, row).and_then(usable)?;
                if row.is_some() {
                    return Some(dvec2(
                        rect.pos.x + rect.size.x.min(140.0) * 0.5,
                        rect.center().y,
                    ));
                }
                Some(rect)
            }
        };
        rect.map(|one| one.center())
    }

    /// Points the run at its next beat, planning the step's beats when it starts.
    pub(super) fn aim_ai(&mut self, cx: &mut Cx) {
        let step = self
            .zoni
            .ai_run
            .as_ref()
            .and_then(|run| run.steps.front().cloned());
        let command = step.map_or(Command::GetState, |(_, command)| command);
        let planning = self
            .zoni
            .ai_run
            .as_ref()
            .is_some_and(|run| run.beats.is_empty());
        if planning {
            if self
                .zoni
                .ai_run
                .as_ref()
                .is_some_and(|run| run.steps.is_empty())
            {
                return;
            }
            let mut beats = self.plan_beats(cx, &command);
            // A window a step before left open is closed first when this step works elsewhere.
            let in_settings = matches!(
                command,
                Command::ChartSetting { .. }
                    | Command::TimeZone(_)
                    | Command::FavouriteTimeframes { .. }
                    | Command::OpenGuide(Guide::ChartSettings)
            );
            let in_thing = matches!(command, Command::IndicatorInputs { .. });
            if !in_settings && self.settings_dialog(cx).is_open(cx) {
                beats.insert(0, beat(Aim::Widget(SETTINGS_CLOSE), Deed::CloseSettings));
            }
            let thing_open = self
                .ui
                .settings_dialog(cx, ids!(thing_settings))
                .is_open(cx);
            if !in_thing && thing_open {
                beats.insert(0, beat(Aim::Widget(THING_CLOSE), Deed::CloseThing));
            }
            // First the chat folds out of the way, from its own minimize button.
            if self.zoni.ai_run.as_ref().is_some_and(|run| run.fold) {
                beats.insert(
                    0,
                    beat(Aim::Widget(ids!(assistant.minimize)), Deed::FoldPanel),
                );
            }
            // Resolve display label before execution so removed indicators still show their name.
            let step_label = self.describe_command(cx, &command, self.ai_vietnamese());
            let target_place = self.command_place(cx, &command);
            let stamp = matches!(
                command,
                Command::Draw { .. }
                    | Command::UpdateDrawing { .. }
                    | Command::DeleteDrawings { .. }
                    | Command::FocusArea { .. }
            )
            .then(|| self.current_target_stamp(cx, target_place))
            .flatten();
            let busy = format!(
                "{} {}",
                text(Word::ZoniDoing, self.ai_vietnamese()),
                step_label
            );
            self.ui
                .assistant_panel(cx, ids!(assistant))
                .set_busy(cx, Some(busy));
            if let Some(run) = self.zoni.ai_run.as_mut() {
                run.step_label = Some(step_label);
                run.target_stamp = stamp;
                run.step_started = Some(Cx::monotonic_now());
                run.beats = beats.into();
                run.outcome = None;
                if let Some((id, _)) = run.steps.front() {
                    if id.starts_with("mcp:") {
                        crate::features::assistant::mcp::mcp_log(&format!(
                            "start {id} queue={}",
                            run.steps.len()
                        ));
                    }
                }
                if run.fold {
                    (run.fold, run.unfold) = (false, true);
                }
            }
        }
        self.skip_idle_closes(cx);
        let Some(aim) = self
            .zoni
            .ai_run
            .as_ref()
            .and_then(|run| run.beats.front().map(|one| one.aim))
        else {
            return;
        };
        let spot = self.aim_spot(cx, aim, &command);
        if let Some(run) = self.zoni.ai_run.as_mut() {
            run.from = run.to;
            run.to = spot.unwrap_or(run.to);
            run.started = None;
            run.done = false;
        }
    }

    /// What the tap of a beat does.
    fn act_beat(&mut self, cx: &mut Cx, deed: &Deed, command: &Command) {
        let outcome = match deed {
            Deed::Open(path) => {
                let popover = self.ui.popover(cx, path);
                if !popover.is_open() {
                    popover.open(cx);
                }
                None
            }
            Deed::Close(path) => {
                self.ui.popover(cx, path).close(cx);
                None
            }
            Deed::PaneOpen(path) => {
                let place = self.command_place(cx, command);
                self.activate(cx, place);
                self.with_pane(cx, place, |cx, pane| pane.open_picker(cx, path));
                None
            }
            Deed::PaneDoClose(path) => {
                let place = self.command_place(cx, command);
                let outcome = self.ai_execute(cx, command);
                self.with_pane(cx, place, |cx, pane| pane.close_picker(cx, path));
                Some(outcome)
            }
            Deed::Focus => {
                if let Some(chart) = command.chart().filter(|one| *one < self.charts(cx).len()) {
                    self.activate(cx, chart);
                }
                None
            }
            Deed::Search(symbol) => {
                if let Some(chart) = command.chart().filter(|one| *one < self.charts(cx).len()) {
                    self.activate(cx, chart);
                }
                self.ui
                    .symbol_search(cx, ids!(symbol_search))
                    .open_without_keyboard(cx, "");
                let _ = symbol;
                None
            }
            Deed::AddTab(whole) => {
                self.navigate(cx, NavAction::AddTab);
                whole.then(|| Ok("Done.".to_string()))
            }
            Deed::TypeName(_) => {
                self.ui.workspace_tabs(cx, ids!(tabs)).begin_typing(cx);
                None
            }
            Deed::DoName(name) => {
                self.ui.workspace_tabs(cx, ids!(tabs)).end_typing(cx);
                let id = self.workspaces.tabs().active().id;
                self.navigate(cx, NavAction::RenameTab(id, name.clone()));
                Some(Ok("Done.".to_string()))
            }
            Deed::PineOpen => {
                self.chart.pine_place = command.chart().unwrap_or_else(|| self.place(cx));
                let context = self.pine_context(cx, self.chart.pine_place);
                let editor = self.ui.pine_editor(cx, ids!(pine_editor));
                editor.open(cx, "", None, &context, self.locale);
                editor.suppress_keyboard(cx);
                None
            }
            Deed::CodeMenu => {
                let at = self
                    .zoni
                    .ai_run
                    .as_ref()
                    .map(|run| run.to)
                    .unwrap_or_default();
                self.ui
                    .pine_editor(cx, ids!(pine_editor))
                    .open_code_menu(cx, at);
                None
            }
            Deed::CodePick(id, pasted) => {
                self.ui.pine_editor(cx, ids!(pine_editor)).pick_code_menu(
                    cx,
                    *id,
                    pasted.as_deref(),
                );
                None
            }
            Deed::PineCheck(source) => {
                self.ui.pine_editor(cx, ids!(pine_editor)).check(cx);
                Some(Self::pine_outcome(source))
            }
            Deed::BoardPress(x, y) => {
                self.board(cx).press(cx, (*x, *y));
                None
            }
            Deed::BoardRelease(x, y) => {
                self.board(cx).release(cx, (*x, *y));
                None
            }
            Deed::ChartMenu => {
                let at = self
                    .zoni
                    .ai_run
                    .as_ref()
                    .map(|run| run.to)
                    .unwrap_or_default();
                let place = self.command_place(cx, command);
                self.with_pane(cx, place, |cx, pane| pane.open_chart_menu(cx, at));
                None
            }
            Deed::OpenSettings => {
                let place = self.command_place(cx, command);
                self.with_pane(cx, place, |cx, pane| pane.close_chart_menu(cx));
                self.activate(cx, place);
                self.settings_dialog(cx).open(cx);
                None
            }
            Deed::SettingsGo(level, section) => {
                self.settings_dialog(cx).go_to(cx, *level, *section);
                None
            }
            Deed::CloseSettings => {
                self.settings_dialog(cx).close(cx);
                None
            }
            Deed::ToggleBar(timeframe) => {
                let mut bar = self.prefs.bar;
                bar.toggle(*timeframe);
                self.put_bar(cx, bar);
                Some(Ok("Done.".to_string()))
            }
            Deed::IndicatorsOpen => {
                let place = self.command_place(cx, command);
                self.activate(cx, place);
                self.study_menu_at(cx, place).open(cx);
                None
            }
            Deed::IndicatorSearch(_) => None,
            Deed::DoCloseIndicators => {
                let place = self.command_place(cx, command);
                let outcome = self.ai_execute(cx, command);
                let menu = self.study_menu_at(cx, place);
                menu.type_filter(cx, "");
                menu.close(cx);
                Some(outcome)
            }
            Deed::IndicatorSettings(id) => {
                let place = self.command_place(cx, command);
                self.study_menu_at(cx, place).close(cx);
                self.activate(cx, place);
                self.handle_indicators(cx, place, IndicatorAction::Settings(id.clone()));
                None
            }
            Deed::CloseThing => {
                self.ui.settings_dialog(cx, ids!(thing_settings)).close(cx);
                None
            }
            Deed::SettingsLevel(level) => {
                let dialog = self.settings_dialog(cx);
                let (_, section) = dialog.shown();
                dialog.go_to(cx, *level, section);
                None
            }
            Deed::PickStart(key) => {
                let dialog = self.settings_dialog(cx);
                if let Some(at) = dialog.control_spot(cx, *key) {
                    dialog.start_pick(cx, *key, at);
                }
                None
            }
            Deed::PickStop => {
                self.settings_dialog(cx).stop_pick(cx);
                None
            }
            Deed::FoldPanel => {
                self.ui
                    .assistant_panel(cx, ids!(assistant))
                    .fold_to(cx, true);
                None
            }
            Deed::PineApply => {
                let compiled = self
                    .zoni
                    .ai_run
                    .as_ref()
                    .is_some_and(|run| matches!(run.outcome, Some(Ok(_))));
                if compiled {
                    self.ui.pine_editor(cx, ids!(pine_editor)).apply(cx);
                    let chart = self.chart.pine_place + 1;
                    Some(Ok(format!(
                        "It compiles and is added to chart {chart}; the person can change its inputs in its settings."
                    )))
                } else {
                    None
                }
            }
            Deed::PineClose => {
                self.ui.pine_editor(cx, ids!(pine_editor)).close(cx);
                None
            }
            Deed::FocusViewport(area) => {
                let place = self.command_place(cx, command);
                self.with_pane(cx, place, |cx, pane| {
                    pane.focus_area_animated(
                        cx,
                        area.from_time,
                        area.to_time,
                        area.low,
                        area.high,
                        0.42,
                    );
                });
                None
            }
            Deed::Do => Some(self.ai_execute(cx, command)),
            Deed::DoClose(path) => {
                let outcome = self.ai_execute(cx, command);
                self.ui.popover(cx, path).close(cx);
                Some(outcome)
            }
            Deed::DoCloseSearch => {
                self.ui.symbol_search(cx, ids!(symbol_search)).close(cx);
                Some(self.ai_execute(cx, command))
            }
        };
        if let (Some(outcome), Some(run)) = (outcome, self.zoni.ai_run.as_mut()) {
            run.outcome = Some(outcome);
        }
    }

    /// One step is over: the chat and the asking side hear what came of it.
    pub(super) fn finish_ai_step(&mut self, cx: &mut Cx) {
        let vietnamese = self.ai_vietnamese();
        let Some(run) = self.zoni.ai_run.as_mut() else {
            return;
        };
        let Some((id, command)) = run.steps.pop_front() else {
            return;
        };
        let remaining = run.steps.len();
        let label = run.step_label.take();
        run.step_started = None;
        let outcome = run.outcome.take();
        let outcome = match outcome {
            Some(outcome) => outcome,
            // Planned beats that never pressed (a popover that did not open): do it plainly.
            None => self.ai_execute(cx, &command),
        };
        let (content, error) = match outcome {
            Ok(said) => (said, false),
            Err(said) => (said, true),
        };
        let mark = if error { "✕" } else { "✓" };
        let desc = label.unwrap_or_else(|| self.describe_command(cx, &command, vietnamese));
        let line = format!("{mark} {desc}");
        self.zoni
            .assistant
            .note(line, if error { &content } else { "" });
        match id
            .strip_prefix("mcp:")
            .and_then(|one| one.parse::<u64>().ok())
        {
            Some(call) => {
                crate::features::assistant::mcp::mcp_log(&format!(
                    "done mcp:{call} ok={} queue={remaining}",
                    !error
                ));
                self.zoni.assistant.mcp.answer(cx, call, &content, error);
            }
            None => self
                .zoni
                .assistant
                .resolve(cx, &id, content, error, vietnamese),
        }
    }

    fn ai_target(&mut self, cx: &mut Cx, command: &Command) -> DVec2 {
        let shown = self.charts(cx).len();
        let chart = command.chart().filter(|one| *one < shown);
        let ui = self.ui.clone();
        let widget = |path: &[LiveId]| ui.widget(cx, path).area().rect(cx);
        let rect = match command {
            Command::Theme { .. }
            | Command::Accent(_)
            | Command::InterfaceSize(_)
            | Command::Language { .. } => widget(ids!(settings_button)),
            Command::Layout(_) => widget(ids!(arrangement)),
            Command::Timeframe { .. } if chart.is_none() => widget(ids!(interval_pick)),
            Command::ChartType { .. } if chart.is_none() => widget(ids!(kind_pick)),
            Command::Symbol { .. } if chart.is_none() => widget(ids!(search)),
            Command::NewWorkspace(_)
            | Command::RenameWorkspace(_)
            | Command::DuplicateWorkspace
            | Command::SelectWorkspace(_) => widget(ids!(tabs)),
            Command::QuickTradeBar(_) => widget(ids!(quick_trade_cycle)),
            Command::WritePine { .. } => widget(ids!(pine_open)),
            _ => Rect::default(),
        };
        if rect.size.x > 1.0 && rect.size.y > 1.0 {
            return rect.center();
        }
        let place = chart.unwrap_or_else(|| self.place(cx));
        let mut pane_rect = None;
        self.with_pane(cx, place, |cx, pane| {
            pane_rect = pane.spot(cx, ids!(chart));
        });
        if let Some(rect) = pane_rect {
            return dvec2(
                rect.pos.x + rect.size.x * 0.5,
                rect.pos.y + rect.size.y * 0.35,
            );
        }
        // Fallback when the pane has not been laid out yet: compute from the board shape.
        let grid = self
            .with_grid(cx, |_, grid| grid.room())
            .unwrap_or_default();
        let open = self.workspaces.tabs().active();
        let block = open.shape.blocks().get(place).copied();
        match block.filter(|_| shown > 1) {
            Some(block) => {
                use zt_core::layout::arrangement::BOARD;
                let share =
                    |at: usize, length: usize| (at as f64 + length as f64 / 2.0) / BOARD as f64;
                dvec2(
                    grid.pos.x + grid.size.x * share(block.x, block.wide),
                    grid.pos.y + grid.size.y * share(block.y, block.tall),
                )
            }
            None => grid.center(),
        }
    }

    pub(super) fn animate_ai(&mut self, cx: &mut Cx, event: &Event) {
        let Event::NextFrame(frame) = event else {
            return;
        };
        let ai_thinking = self.zoni.assistant.busy() || self.zoni.assistant.mcp.working;
        let cursor = self.ui.zoni_cursor(cx, ids!(zoni_cursor));
        if self.zoni.ai_run.is_none() {
            self.animate_ai_without_run(cx, &cursor, ai_thinking, frame.time);
            return;
        }
        let Some(run) = self.zoni.ai_run.as_mut() else {
            return;
        };
        run.last_frame_at = Cx::monotonic_now();
        let started = *run.started.get_or_insert(frame.time);
        let elapsed = frame.time - started;
        if self.animate_ai_idle(cx, &cursor, ai_thinking, frame.time) {
            return;
        }
        if self.animate_ai_ending(cx, &cursor, elapsed) {
            return;
        }
        if self.animate_ai_draw_motion(cx, &cursor, frame.time) {
            return;
        }
        if self.animate_ai_timeout(cx, frame.time) {
            return;
        }
        let Some(run) = self.zoni.ai_run.as_mut() else {
            return;
        };
        let fast = run.steps.len() > 1;
        let (fly_dur, tap_dur, rest_dur, letter_dur) = if fast {
            (FAST_FLY, FAST_TAP, FAST_REST, FAST_LETTER)
        } else {
            (FLY, TAP, REST, LETTER)
        };
        let fly = ease(elapsed / fly_dur);
        let at = run.from + (run.to - run.from) * fly;
        // While drawing on the layout board, the press follows the pointer.
        let dragging = run
            .beats
            .front()
            .is_some_and(|one| matches!(one.deed, Deed::BoardRelease(..)))
            && !run.done;
        let press = ((elapsed - fly_dur) / tap_dur).clamp(0.0, 1.0);
        // What the pointer does in the Pine editor is named on it.
        use crate::features::pine_editor::code_menu::{PASTE, SELECT_ALL};
        let vietnamese = self.locale == Locale::Vi;
        let label = match run.beats.front().map(|one| &one.deed) {
            Some(Deed::CodeMenu | Deed::ChartMenu) if vietnamese => "Chuột phải",
            Some(Deed::CodeMenu | Deed::ChartMenu) => "Right click",
            Some(Deed::CodePick(id, _)) if *id == SELECT_ALL => "Ctrl + A",
            Some(Deed::CodePick(id, _)) if *id == PASTE => "Ctrl + V",
            _ => "Zoni",
        };
        // A menu row lights up as the pointer reaches it, as under a real pointer.
        let aim = run.beats.front().map(|one| one.aim);
        let near = fly > 0.75 && !run.done;
        let lit = match aim {
            Some(Aim::Row(pop, row)) if near => Some((pop, row)),
            _ => None,
        };
        let lit_pane = match aim {
            Some(Aim::PaneMenu(row)) if near => Some(row),
            _ => None,
        };
        let lit_study = match aim {
            Some(Aim::Indicators(list, Some(row))) if near => Some((list, row)),
            _ => None,
        };
        let look = CursorLook {
            at,
            label: label.into(),
            press,
            shown: 1.0,
            thinking: false,
            phase: 0.0,
        };
        let active_cmd = run
            .steps
            .front()
            .map(|one| one.1.clone())
            .unwrap_or(Command::GetState);
        cursor.show(cx, Some(look));
        cx.new_next_frame();
        if let Some((pop, row)) = lit {
            self.ui
                .popover(cx, pop)
                .content()
                .zt_menu(cx, ids!(menu))
                .point(cx, Some(row));
        }
        let target_place = self.command_place(cx, &active_cmd);
        if let Some(row) = lit_pane {
            self.with_pane(cx, target_place, |cx, pane| {
                pane.chart_menu_spot(cx, row, true);
            });
        }
        if let Some((list, row)) = lit_study {
            self.study_menu_at(cx, target_place)
                .point(cx, list, Some(row));
        }
        if dragging {
            self.board(cx).drag_to(cx, at);
        }
        let Some(run) = self.zoni.ai_run.as_mut() else {
            return;
        };
        if elapsed >= fly_dur && !run.done {
            run.done = true;
            let deed = run.beats.front().map(|one| one.deed.clone());
            let command = run.steps.front().map(|one| one.1.clone());
            if let Some(deed) = deed {
                self.act_beat(cx, &deed, &command.unwrap_or(Command::GetState));
            }
            self.refresh_assistant(cx);
            return;
        }
        // A symbol or a name is typed one letter at a time, at a calm pace.
        let typing = run.beats.front().and_then(|one| match &one.deed {
            Deed::Search(text) => Some((text.clone(), Typed::Search)),
            Deed::TypeName(text) => Some((text.clone(), Typed::Tab)),
            Deed::IndicatorSearch(text) => Some((text.clone(), Typed::Indicator)),
            _ => None,
        });
        let letters = typing.as_ref().map_or(0, |one| one.0.chars().count());
        let typing_time = letters as f64 * letter_dur;
        if let Some((text, target)) = typing.filter(|_| run.done) {
            let shown = (((elapsed - fly_dur - tap_dur) / letter_dur)
                .floor()
                .max(0.0) as usize)
                .min(letters);
            let typed: String = text.chars().take(shown).collect();
            match target {
                Typed::Search => self
                    .ui
                    .symbol_search(cx, ids!(symbol_search))
                    .type_text(cx, &typed),
                Typed::Tab => self.ui.workspace_tabs(cx, ids!(tabs)).type_text(cx, &typed),
                Typed::Indicator => self.study_menu_at(cx, target_place).type_filter(cx, &typed),
            }
        }
        if elapsed >= fly_dur + tap_dur + rest_dur + typing_time {
            self.finish_ai_beat(cx, frame.time);
        }
    }

    /// Shows the thinking cursor badge or hides the cursor when no AI run is active.
    fn animate_ai_without_run(
        &mut self,
        cx: &mut Cx,
        cursor: &crate::features::assistant::cursor::ZoniCursorRef,
        ai_thinking: bool,
        frame_time: f64,
    ) {
        if ai_thinking {
            let at = self
                .ui
                .assistant_panel(cx, ids!(assistant))
                .anchor_spot(cx)
                .unwrap_or(dvec2(200.0, 200.0));
            cursor.show(
                cx,
                Some(CursorLook {
                    at,
                    label: "Zoni".into(),
                    press: 0.0,
                    shown: 1.0,
                    thinking: true,
                    phase: frame_time,
                }),
            );
            cx.new_next_frame();
        } else {
            cursor.show(cx, None);
        }
    }

    /// Handles the idle/linger phase between AI steps; returns `true` when handled.
    fn animate_ai_idle(
        &mut self,
        cx: &mut Cx,
        cursor: &crate::features::assistant::cursor::ZoniCursorRef,
        ai_thinking: bool,
        frame_time: f64,
    ) -> bool {
        let Some(run) = self.zoni.ai_run.as_mut() else {
            return false;
        };
        let Some(idle) = run.idle.filter(|_| !run.ending) else {
            return false;
        };
        if !run.steps.is_empty() {
            run.idle = None;
            run.started = None;
            self.aim_ai(cx);
            cx.new_next_frame();
            return true;
        }
        if ai_thinking {
            // Keep the panel folded and show loading ring badge on Zoni's cursor while AI thinks.
            run.idle = Some(frame_time);
            let look = CursorLook {
                at: run.to,
                label: "Zoni".into(),
                press: 0.0,
                shown: 1.0,
                thinking: true,
                phase: frame_time,
            };
            cursor.show(cx, Some(look));
            cx.new_next_frame();
            return true;
        }
        if frame_time - idle < LINGER {
            let look = CursorLook {
                at: run.to,
                label: "Zoni".into(),
                press: 0.0,
                shown: 1.0,
                thinking: false,
                phase: 0.0,
            };
            cursor.show(cx, Some(look));
            cx.new_next_frame();
            return true;
        }
        run.idle = None;
        self.tidy_ai(cx);
        cx.new_next_frame();
        true
    }

    /// Fades out Zoni's cursor when a run is ending; returns `true` when handled.
    fn animate_ai_ending(
        &mut self,
        cx: &mut Cx,
        cursor: &crate::features::assistant::cursor::ZoniCursorRef,
        elapsed: f64,
    ) -> bool {
        let Some(run) = self.zoni.ai_run.as_mut() else {
            return false;
        };
        if !run.ending {
            return false;
        }
        let shown = 1.0 - elapsed / FADE;
        if shown <= 0.0 {
            self.zoni.ai_run = None;
            cursor.show(cx, None);
            self.refresh_assistant(cx);
            return true;
        }
        let look = CursorLook {
            at: run.to,
            label: String::new(),
            press: 0.0,
            shown,
            thinking: false,
            phase: 0.0,
        };
        cursor.show(cx, Some(look));
        cx.new_next_frame();
        true
    }

    /// Drives an active multi-cursor `DrawMotion` frame; returns `true` when handled.
    fn animate_ai_draw_motion(
        &mut self,
        cx: &mut Cx,
        cursor: &crate::features::assistant::cursor::ZoniCursorRef,
        frame_time: f64,
    ) -> bool {
        // Drive active multi-cursor `DrawMotion` before standard beat/timeout handling.
        let Some(mut motion) = self
            .zoni
            .ai_run
            .as_mut()
            .and_then(|run| run.draw_motion.take())
        else {
            return false;
        };
        let now = Cx::monotonic_now();
        let place = motion.place;
        let stale = self
            .zoni
            .ai_run
            .as_ref()
            .and_then(|r| r.target_stamp.clone())
            .is_some_and(|exp| self.current_target_stamp(cx, place).as_ref() != Some(&exp));
        let stalled = now - motion.last_progress_at() >= motion.timeout_budget_secs();
        let (looks, outcome) = if stale {
            let out = motion.abort(
                self,
                cx,
                "Stale target: workspace, chart, symbol, timeframe or chart type changed.".into(),
            );
            (Vec::new(), Some(out))
        } else if stalled {
            let out = motion.abort(self, cx, "draw animation timed out".into());
            (Vec::new(), Some(out))
        } else {
            motion.tick(self, cx, now)
        };
        cursor.show_pool(cx, looks);
        if let Some(out) = outcome {
            self.conclude_draw(cx, &mut motion, out);
            if let Some(run) = self.zoni.ai_run.as_mut() {
                // The single cursor picks up where the drawing cursor stopped, not where the
                // step began, so it flies on from there instead of jumping.
                run.from = motion.lead_pos();
                run.to = run.from;
                run.started = None;
                if !run.steps.is_empty() {
                    run.tidying = false;
                    self.aim_ai(cx);
                } else {
                    run.idle = Some(frame_time);
                    self.ui
                        .assistant_panel(cx, ids!(assistant))
                        .set_busy(cx, None);
                }
            }
        } else if let Some(run) = self.zoni.ai_run.as_mut() {
            // Keep extending step_started while DrawMotion makes active progress.
            run.step_started = Some(motion.last_progress_at());
            run.draw_motion = Some(motion);
        }
        cx.new_next_frame();
        true
    }

    /// Enforces the hard per-step timeout so stalled beats never wedge MCP; returns `true` if timed out.
    fn animate_ai_timeout(&mut self, cx: &mut Cx, frame_time: f64) -> bool {
        let Some(run) = self.zoni.ai_run.as_mut() else {
            return false;
        };
        // Hard per-step timeout: if a beat/popup ever stalls, execute the command directly,
        // answer MCP, and advance so later queued commands are never wedged.
        let timed_out = run
            .step_started
            .is_some_and(|s| !run.tidying && Cx::monotonic_now() - s >= STEP_TIMEOUT_SECS);
        if !timed_out {
            return false;
        }
        if let Some((id, _)) = run.steps.front() {
            crate::features::assistant::mcp::mcp_log(&format!(
                "timeout {id} queue={}",
                run.steps.len()
            ));
        }
        run.beats.clear();
        self.finish_ai_step(cx);
        self.refresh_assistant(cx);
        if let Some(run) = self.zoni.ai_run.as_mut() {
            if !run.steps.is_empty() {
                self.aim_ai(cx);
            } else {
                run.idle = Some(frame_time);
            }
        }
        cx.new_next_frame();
        true
    }

    /// Pops the finished beat and advances to the next beat, step, tidy, or idle state.
    fn finish_ai_beat(&mut self, cx: &mut Cx, frame_time: f64) {
        let Some(run) = self.zoni.ai_run.as_mut() else {
            return;
        };
        run.beats.pop_front();
        if run.draw_motion.is_some() {
            cx.new_next_frame();
            return;
        }
        if run.beats.is_empty() && !run.tidying {
            self.finish_ai_step(cx);
            self.refresh_assistant(cx);
        }
        let Some(run) = self.zoni.ai_run.as_mut() else {
            return;
        };
        if !run.beats.is_empty() {
            self.aim_ai(cx);
        } else if !run.steps.is_empty() {
            run.tidying = false;
            self.aim_ai(cx);
        } else if run.tidying {
            self.end_ai_run(cx);
        } else {
            // Done for now: a further step may still come before Zoni tidies up.
            run.idle = Some(frame_time);
            self.ui
                .assistant_panel(cx, ids!(assistant))
                .set_busy(cx, None);
        }
    }
}
