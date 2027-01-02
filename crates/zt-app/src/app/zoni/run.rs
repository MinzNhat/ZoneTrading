use super::*;

impl App {
    /// Popups that have nothing to do with the steps close first, so Zoni works in sight.
    fn close_unrelated(&mut self, cx: &mut Cx, steps: &[(String, Command)]) {
        let settings = steps.iter().any(|(_, one)| {
            matches!(
                one,
                Command::ChartSetting { .. }
                    | Command::TimeZone(_)
                    | Command::FavouriteTimeframes { .. }
                    | Command::OpenGuide(Guide::ChartSettings)
            )
        });
        if !settings {
            self.settings_dialog(cx).close(cx);
        }
        self.ui.settings_dialog(cx, ids!(thing_settings)).close(cx);
        self.ui.symbol_search(cx, ids!(symbol_search)).close(cx);
        self.ui.indicator_menu(cx, ids!(indicator_menu)).close(cx);
        for pop in [
            LAYOUT_POP,
            INTERVAL_POP,
            KIND_POP,
            THEME_POP,
            LANGUAGE_POP,
            ACCENT_POP,
            NAV_SETTINGS,
        ] {
            self.ui.popover(cx, pop).close(cx);
        }
        let pine = steps.iter().any(|(_, one)| {
            matches!(
                one,
                Command::WritePine { .. } | Command::OpenGuide(Guide::PineEditor)
            )
        });
        // Nothing about Pine: the editor closes too, so the steps happen in sight.
        let editor = self.ui.pine_editor(cx, ids!(pine_editor));
        if !pine && editor.open_source(cx).is_some() {
            editor.close(cx);
        }
    }

    /// Stops any in-flight AI work, cancels queued steps, fades out Zoni's cursor,
    /// and notifies MCP with `"stopped by user"`.
    pub(super) fn stop_ai(&mut self, cx: &mut Cx) {
        let panel = self.ui.assistant_panel(cx, ids!(assistant));
        panel.set_busy(cx, None);
        self.zoni.assistant.stop(cx);
        self.zoni.assistant.waiting.clear();
        let mut answered_mcp = false;
        let aborted_draw = self
            .zoni
            .ai_run
            .as_mut()
            .and_then(|run| run.draw_motion.take());
        if let Some(mut motion) = aborted_draw {
            let step_id = motion.step_id.clone();
            let outcome = motion.abort(self, cx, "stopped by user".into());
            self.flush_zoni_draw_batch(cx);
            for id in std::mem::take(&mut motion.merged_steps) {
                self.answer_read_call(cx, &id, "stopped by user".into(), true);
            }
            let msg = serde_json::json!({
                "added": outcome.drawn_ids,
                "skipped": outcome.skipped,
                "aborted": outcome.aborted,
            })
            .to_string();
            if let Some(call) = step_id
                .strip_prefix("mcp:")
                .and_then(|one| one.parse::<u64>().ok())
            {
                self.zoni.assistant.mcp.answer(cx, call, &msg, true);
                answered_mcp = true;
            }
        }
        if let Some(run) = self.zoni.ai_run.as_mut() {
            let pending = std::mem::take(&mut run.steps);
            for (id, _) in pending {
                if let Some(call) = id
                    .strip_prefix("mcp:")
                    .and_then(|one| one.parse::<u64>().ok())
                {
                    self.zoni
                        .assistant
                        .mcp
                        .answer(cx, call, "stopped by user", true);
                    answered_mcp = true;
                }
            }
            run.beats.clear();
            run.step_label = None;
            run.outcome = None;
            run.idle = None;
            run.tidying = false;
            run.ending = true;
            run.started = None;
            run.unfold = false;
            self.unfold_panel(cx, UnfoldReason::StoppedByUser);
            cx.new_next_frame();
        } else if self.zoni.assistant.mcp.working || self.zoni.assistant.busy() {
            // Smoothly fade out the thinking cursor even when no step was running yet.
            let at = panel.anchor_spot(cx).unwrap_or(dvec2(200.0, 200.0));
            self.zoni.ai_run = Some(AiRun {
                steps: VecDeque::new(),
                step_label: None,
                target_stamp: None,
                draw_motion: None,
                step_started: None,
                beats: VecDeque::new(),
                outcome: None,
                from: at,
                to: at,
                started: None,
                done: false,
                ending: true,
                idle: None,
                tidying: false,
                fold: false,
                unfold: false,
                last_frame_at: Cx::monotonic_now(),
                bg_kick: Timer::empty(),
            });
            self.unfold_panel(cx, UnfoldReason::StoppedByUser);
            cx.new_next_frame();
        }
        if answered_mcp {
            self.zoni.assistant.mcp.working = false;
        } else {
            self.zoni.assistant.mcp.stop_by_user(cx);
        }
    }

    pub(super) fn command_place(&self, cx: &mut Cx, command: &Command) -> usize {
        let count = self.charts(cx).len();
        command
            .chart()
            .filter(|one| *one < count)
            .unwrap_or_else(|| self.place(cx))
    }

    /// Checks a draw against the chart it will land on, when nothing queued before it can
    /// change that chart (only other draws are): the same checks the draw itself runs.
    pub(super) fn precheck_draw(&mut self, cx: &mut Cx, command: &Command) -> Result<(), String> {
        let Command::Draw { focus, items, .. } = command else {
            return Ok(());
        };
        let only_draws = self.zoni.ai_run.as_ref().is_none_or(|run| {
            run.steps
                .iter()
                .all(|(_, step)| matches!(step, Command::Draw { .. }))
        });
        if !only_draws {
            return Ok(());
        }
        let place = self.command_place(cx, command);
        let Some(entry) = self.workspaces.tabs().active().charts.get(place).cloned() else {
            return Ok(());
        };
        let mut candles = Vec::new();
        let mut replay_now = None;
        self.with_pane(cx, place, |cx, pane| {
            candles = pane.visible_candles(cx);
            replay_now = pane.replay_cursor(cx);
        });
        if candles.is_empty() {
            // Still loading: the draw waits for its candles in the queue.
            return Ok(());
        }
        let tick = self
            .market
            .details_of(&entry.symbol)
            .and_then(|d| d.tick_size)
            .filter(|t| *t > 0.0)
            .unwrap_or(0.01);
        let sketches = self.draw_sketches(cx, place, items);
        super::draw_motion::DrawMotion::new(super::draw_motion::DrawInput {
            place,
            step_id: String::new(),
            focus: *focus,
            raw_items: items,
            candles: &candles,
            bar_seconds: entry.timeframe.seconds(),
            tick_size: tick,
            replay_now,
            start_pos: dvec2(0.0, 0.0),
            sketches: &sketches,
            group: None,
        })
        .map(|_| ())
    }

    /// The drawings the chart's own tools would make for the `tool` items.
    pub(super) fn draw_sketches(
        &mut self,
        cx: &mut Cx,
        place: usize,
        items: &[Result<zt_assistant::analysis::DrawItem, String>],
    ) -> Vec<Option<zt_core::drawings::Drawing>> {
        let mut sketches = Vec::with_capacity(items.len());
        for item in items {
            let mut sketch = None;
            if let Ok(zt_assistant::analysis::DrawItem::Tool { tool, points, .. }) = item {
                if let Ok(tool) = zt_assistant::analysis_tools::usable(tool) {
                    self.with_pane(cx, place, |cx, pane| {
                        pane.with_chart(cx, |cx, chart| {
                            sketch = chart.sketch_tool(cx, tool, "zoni-sketch", points);
                        });
                    });
                }
            }
            sketches.push(sketch);
        }
        sketches
    }

    pub(super) fn start_ai_run(&mut self, cx: &mut Cx, changes: Vec<(String, Command)>) {
        if changes.is_empty() {
            return;
        }
        // Release any active text input focus / OS virtual keyboard before Zoni animates.
        cx.set_key_focus(Area::Empty);
        cx.hide_text_ime();
        cx.stop_timer(self.zoni.assistant.mcp_reply_unfold);
        let panel = self.ui.assistant_panel(cx, ids!(assistant));
        // Zoni always shows where it is: a closed chat comes back as the round Zoni.
        if !panel.is_open() {
            panel.open_small(cx);
        }
        // Already moving (or lingering/tidying/ending): keep the panel folded and append steps.
        if let Some(run) = self.zoni.ai_run.as_mut() {
            run.steps.extend(changes);
            run.idle = None;
            if run.tidying {
                run.tidying = false;
                run.beats.clear();
            }
            if run.ending {
                run.ending = false;
                run.started = None;
                if panel.is_open() && !panel.is_folding_small() {
                    panel.fold_to(cx, true);
                    run.unfold = true;
                }
            }
            if run.beats.is_empty() && run.draw_motion.is_none() {
                self.aim_ai(cx);
            }
            if let Some(run) = self.zoni.ai_run.as_mut() {
                cx.stop_timer(run.bg_kick);
                run.bg_kick = cx.start_timeout(1.5);
            }
            cx.new_next_frame();
            self.refresh_assistant(cx);
            return;
        }
        let fold = panel.is_open() && !panel.is_folding_small();
        self.close_unrelated(cx, &changes);
        let start = panel
            .anchor_spot(cx)
            .or_else(|| panel.send_area(cx).map(|one| one.center()))
            .unwrap_or(dvec2(200.0, 200.0));
        let bg_kick = cx.start_timeout(1.5);
        self.zoni.ai_run = Some(AiRun {
            steps: changes.into(),
            step_label: None,
            target_stamp: None,
            draw_motion: None,
            step_started: None,
            beats: VecDeque::new(),
            outcome: None,
            from: start,
            to: start,
            started: None,
            done: false,
            ending: false,
            idle: None,
            tidying: false,
            fold,
            unfold: false,
            last_frame_at: Cx::monotonic_now(),
            bg_kick,
        });
        self.aim_ai(cx);
        cx.new_next_frame();
        self.refresh_assistant(cx);
    }

    /// Saves a finished draw, answers it (and the calls merged into it) and ends its step.
    pub(super) fn conclude_draw(
        &mut self,
        cx: &mut Cx,
        motion: &mut super::draw_motion::DrawMotion,
        out: super::draw_motion::DrawOutcome,
    ) {
        self.flush_zoni_draw_batch(cx);
        let res = if let Some(custom) = out.custom_result {
            if let Some(reason) = out.aborted {
                Err(reason)
            } else {
                custom
            }
        } else {
            let payload = serde_json::json!({
                "added": out.drawn_ids,
                "skipped": out.skipped,
                "aborted": out.aborted,
            })
            .to_string();
            let failed = out.aborted.is_some() && out.drawn_ids.is_empty();
            for id in std::mem::take(&mut motion.merged_steps) {
                let together = format!("Drawn together with the draw call before it: {payload}");
                self.answer_read_call(cx, &id, together, failed);
            }
            if failed {
                Err(payload)
            } else {
                Ok(payload)
            }
        };
        if let Some(run) = self.zoni.ai_run.as_mut() {
            run.outcome = Some(res);
            run.beats.clear();
        }
        self.finish_ai_step(cx);
        self.refresh_assistant(cx);
    }

    /// With the browser tab hidden, frames stop and timers run about once a minute: every
    /// queued step then runs at once, without Zoni's pointer, so no call waits for an answer.
    pub(in crate::app) fn run_ai_hidden(&mut self, cx: &mut Cx) {
        // Also when the person turned Zoni's animation off beside the chat input.
        if !self.zoni.assistant.hidden && !self.prefs.zoni_quick {
            return;
        }
        for _ in 0..64 {
            let Some(run) = self.zoni.ai_run.as_mut() else {
                return;
            };
            if run.ending || run.tidying {
                return;
            }
            if let Some(mut motion) = run.draw_motion.take() {
                let out = motion.finish_instantly(self, cx);
                self.conclude_draw(cx, &mut motion, out);
                continue;
            }
            let Some((_, command)) = run.steps.front().cloned() else {
                break;
            };
            run.beats.clear();
            if matches!(command, Command::Draw { .. }) && run.outcome.is_none() {
                match self.ai_execute(cx, &command) {
                    Ok(_)
                        if self
                            .zoni
                            .ai_run
                            .as_ref()
                            .is_some_and(|r| r.draw_motion.is_some()) => {}
                    other => {
                        if let Some(run) = self.zoni.ai_run.as_mut() {
                            run.outcome = Some(other);
                        }
                        self.finish_ai_step(cx);
                    }
                }
                continue;
            }
            self.finish_ai_step(cx);
        }
        self.refresh_assistant(cx);
        cx.new_next_frame();
    }

    /// Fallback when a hidden/unfocused browser tab pauses `requestAnimationFrame`:
    /// executes pending non-draw MCP steps immediately so calls never stall 35-40s.
    pub(super) fn kick_throttled_ai(&mut self, cx: &mut Cx) {
        let now = Cx::monotonic_now();
        let should_kick = self.zoni.ai_run.as_ref().is_some_and(|r| {
            !r.ending
                && !r.tidying
                && r.draw_motion.is_none()
                && !r.steps.is_empty()
                && now - r.last_frame_at >= 1.2
        });
        if !should_kick {
            if let Some(run) = self.zoni.ai_run.as_mut() {
                if !run.steps.is_empty() && !run.ending {
                    run.bg_kick = cx.start_timeout(1.5);
                }
            }
            return;
        }
        if let Some((id, _)) = self.zoni.ai_run.as_ref().and_then(|r| r.steps.front()) {
            crate::features::assistant::mcp::mcp_log(&format!(
                "bg-kick {id} (animation frame throttled)"
            ));
        }
        if let Some(run) = self.zoni.ai_run.as_mut() {
            run.beats.clear();
        }
        self.finish_ai_step(cx);
        self.refresh_assistant(cx);
        if let Some(run) = self.zoni.ai_run.as_mut() {
            if !run.steps.is_empty() {
                self.aim_ai(cx);
                if let Some(run) = self.zoni.ai_run.as_mut() {
                    run.bg_kick = cx.start_timeout(1.5);
                }
            }
        }
        cx.new_next_frame();
    }
}
