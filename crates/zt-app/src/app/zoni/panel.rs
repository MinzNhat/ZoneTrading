use super::*;

impl App {
    pub(super) fn ai_vietnamese(&self) -> bool {
        self.locale == Locale::Vi
    }

    pub(in crate::app) fn open_assistant(&mut self, cx: &mut Cx) {
        let panel = self.ui.assistant_panel(cx, ids!(assistant));
        if panel.is_open() {
            panel.close(cx);
            return;
        }
        panel.open(cx);
        self.zoni.assistant.list_models(cx);
        self.refresh_assistant(cx);
    }

    /// Reopens the folded AI panel only for an explicit reason:
    /// (a) `SessionEnded`, (b) `QuietAfterReply`, `DirectRunFinished`, or `StoppedByUser`.
    /// Reason (c) (user clicking the folded orb) is handled directly in `AssistantPanel::handle_drag`.
    pub(super) fn unfold_panel(&mut self, cx: &mut Cx, reason: UnfoldReason) {
        cx.stop_timer(self.zoni.assistant.mcp_reply_unfold);
        let _unfold_reason = reason;
        let panel = self.ui.assistant_panel(cx, ids!(assistant));
        panel.release_kept_open();
        if panel.is_folding_small() {
            panel.fold_to(cx, false);
        }
    }

    /// Formats a step label using the real indicator name (or Pine script title) instead of raw UUIDs.
    pub(super) fn describe_command(
        &mut self,
        cx: &mut Cx,
        command: &Command,
        vietnamese: bool,
    ) -> String {
        match command {
            Command::RemoveIndicator { chart, indicator } => {
                let name = self
                    .find_indicator(cx, *chart, indicator)
                    .map(|one| one.label(self.locale.indicator(one.definition_id())))
                    .unwrap_or_else(|| indicator.clone());
                Command::RemoveIndicator {
                    chart: *chart,
                    indicator: name,
                }
                .describe(vietnamese)
            }
            Command::IndicatorInputs {
                chart,
                indicator,
                inputs,
            } => {
                let name = self
                    .find_indicator(cx, *chart, indicator)
                    .map(|one| one.label(self.locale.indicator(one.definition_id())))
                    .unwrap_or_else(|| indicator.clone());
                Command::IndicatorInputs {
                    chart: *chart,
                    indicator: name,
                    inputs: inputs.clone(),
                }
                .describe(vietnamese)
            }
            _ => command.describe(vietnamese),
        }
    }

    pub(in crate::app) fn refresh_assistant(&mut self, cx: &mut Cx) {
        let vietnamese = self.ai_vietnamese();
        let waiting: Vec<Command> = self
            .zoni
            .assistant
            .waiting
            .iter()
            .map(|(_, command)| command.clone())
            .collect();
        let plan = waiting
            .iter()
            .map(|command| self.describe_command(cx, command, vietnamese))
            .collect();
        let panel = self.ui.assistant_panel(cx, ids!(assistant));
        let model = self.zoni.assistant.model().to_string();
        let models = self.zoni.assistant.models().to_vec();
        let failure = self.zoni.assistant.failure.clone();
        let link = &self.zoni.assistant.mcp_link;
        let mcp_url = (!link.is_empty()).then(|| url_of(cx, link)).flatten();
        let ai_thinking = self.zoni.assistant.busy() || self.zoni.assistant.mcp.working;
        panel.show(
            cx,
            PanelState {
                vietnamese,
                bubbles: self.zoni.assistant.bubbles(),
                bubbles_len: self.zoni.assistant.shown.len(),
                thinking: self.zoni.assistant.busy(),
                running: self.zoni.ai_run.is_some(),
                plan,
                allow_session: self.zoni.assistant.allow_session,
                failure: failure.as_deref(),
                provider: self.zoni.assistant.provider,
                has_key: self.zoni.assistant.has_key(),
                remember: self.zoni.assistant.remember,
                models: &models,
                model: &model,
                listing: self.zoni.assistant.listing(),
                attached: self.zoni.assistant.attached.len(),
                signed_in: self.auth.bearer().is_some(),
                mcp_url,
                mcp_live: self.zoni.assistant.mcp.live,
                mcp_listening: self.zoni.assistant.mcp.listening(),
                mcp_making: self.zoni.assistant.mcp.making(),
                mcp_failed: self.zoni.assistant.mcp.failed,
                mcp_copied: self.zoni.assistant.mcp.copied,
                mcp_prompt_copied: self.zoni.assistant.mcp.prompt_copied,
                mcp_working: self.zoni.assistant.mcp.working,
                mcp_on: self.zoni.assistant.mcp.on,
                mcp_link: !self.zoni.assistant.mcp_link.is_empty(),
                mcp_quick: self.prefs.zoni_quick,
            },
        );
        if ai_thinking {
            cx.new_next_frame();
        } else if self.zoni.ai_run.is_none() {
            self.ui.zoni_cursor(cx, ids!(zoni_cursor)).show(cx, None);
        }
    }

    pub(in crate::app) fn handle_assistant_event(
        &mut self,
        cx: &mut Cx,
        event: &Event,
        owner: &str,
    ) {
        self.zoni.assistant.set_owner(cx, owner);
        let vietnamese = self.ai_vietnamese();
        if self.zoni.assistant.handle_event(cx, event, vietnamese) {
            let calls = self.zoni.assistant.take_calls();
            self.take_ai_calls(cx, calls);
            self.refresh_assistant(cx);
        }
        if let Some(kick) = self.zoni.ai_run.as_ref().map(|r| r.bg_kick) {
            if kick.is_event(event).is_some() {
                self.kick_throttled_ai(cx);
            }
        }
        match event {
            Event::Background | Event::Pause => {
                self.zoni.assistant.hidden = true;
                self.run_ai_hidden(cx);
            }
            Event::Foreground | Event::Resume => self.zoni.assistant.hidden = false,
            _ => {}
        }
        self.animate_ai(cx, event);
        self.follow_mcp(cx, event);
        self.poll_pending_reads(cx);
    }
}
