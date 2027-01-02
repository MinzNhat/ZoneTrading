use super::*;

impl App {
    /// Keeps this person's MCP link open and does what its chat asks.
    pub(super) fn follow_mcp(&mut self, cx: &mut Cx, event: &Event) {
        self.zoni.assistant.mcp.app_busy = self.zoni.ai_run.is_some();
        if self
            .zoni
            .assistant
            .mcp_reply_unfold
            .is_event(event)
            .is_some()
        {
            if self.zoni.ai_run.is_none() {
                // Reason (b): a while after send_message with no further steps.
                self.unfold_panel(cx, UnfoldReason::QuietAfterReply);
            } else {
                // Zoni is still tidying up after its steps: look again shortly.
                self.zoni.assistant.mcp_reply_unfold = cx.start_timeout(1.0);
            }
        }
        let link = self.zoni.assistant.mcp_link.clone();
        self.zoni
            .assistant
            .mcp
            .follow(cx, &link, self.auth.bearer());
        let mcp = &self.zoni.assistant.mcp;
        let was = (mcp.live, mcp.listening(), mcp.working, mcp.on);
        let heard = self.zoni.assistant.mcp.poll(cx, event);
        let mcp = &self.zoni.assistant.mcp;
        let now = (mcp.live, mcp.listening(), mcp.working, mcp.on);
        if heard.is_empty() && was == now {
            return;
        }
        for one in heard {
            match one {
                McpEvent::Made(link) => {
                    self.zoni.assistant.mcp.failed = false;
                    self.zoni.assistant.mcp.copied = false;
                    self.zoni.assistant.mcp.prompt_copied = false;
                    self.zoni.assistant.set_mcp_link(cx, &link);
                }
                McpEvent::Failed => self.zoni.assistant.mcp.failed = true,
                McpEvent::Connected => {
                    let said = text(Word::McpConnected, self.ai_vietnamese());
                    self.notify_ok(cx, said);
                }
                McpEvent::Disconnected => {
                    // Reason (a): session ended via end_session or disconnect.
                    self.unfold_panel(cx, UnfoldReason::SessionEnded);
                    let said = text(Word::McpDisconnected, self.ai_vietnamese());
                    self.notify(cx, said);
                }
                McpEvent::Call(call) => self.take_mcp_call(cx, call),
            }
        }
        self.refresh_assistant(cx);
    }

    /// One call of the person's own chat. They agreed once when they made the link, so it
    /// runs at once, with Zoni's pointer showing each change.
    fn take_mcp_call(&mut self, cx: &mut Cx, call: McpCall) {
        let vietnamese = self.ai_vietnamese();
        if call.name == SEND_MESSAGE {
            let said: String = call.arguments["text"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(16_000)
                .collect();
            if said.trim().is_empty() {
                self.zoni
                    .assistant
                    .mcp
                    .answer(cx, call.id, "`text` is empty.", true);
                return;
            }
            self.zoni
                .assistant
                .note(said.trim().to_string(), text(Word::ViaMcp, vietnamese));
            let panel = self.ui.assistant_panel(cx, ids!(assistant));
            if !panel.is_open() {
                panel.open(cx);
            } else if panel.is_folding_small() {
                // Arm reason (b): reopen 8s after send_message if no more steps arrive.
                cx.stop_timer(self.zoni.assistant.mcp_reply_unfold);
                self.zoni.assistant.mcp_reply_unfold = cx.start_timeout(MCP_REPLY_UNFOLD_SECS);
            }
            self.zoni
                .assistant
                .mcp
                .answer(cx, call.id, "Shown in the app's Zoni chat.", false);
            return;
        }
        // Only a change on screen keeps the chat folded: reads (the chat waiting for the
        // person's next message, looking at the state) leave the reopening as it was.
        let parsed = tools::parse(&call.name, &call.arguments);
        if parsed.as_ref().is_ok_and(|command| !command.is_read_only()) {
            cx.stop_timer(self.zoni.assistant.mcp_reply_unfold);
        }
        match parsed {
            Err(why) => {
                let why = format!("Not done: {why}.");
                self.zoni.assistant.mcp.answer(cx, call.id, &why, true);
            }
            Ok(command) if command.is_read_only() => {
                self.zoni.assistant.mcp.mark_started(call.id);
                let id = format!("mcp:{}", call.id);
                self.dispatch_read_call(cx, id, command);
            }
            Ok(command) => {
                self.zoni.assistant.mcp.mark_started(call.id);
                let queued = self.zoni.ai_run.as_ref().map_or(0, |r| r.steps.len());
                if queued >= crate::features::assistant::mcp::MAX_QUEUED_STEPS {
                    crate::features::assistant::mcp::mcp_log(&format!(
                        "reject id={} reason=queue_full queue={queued}",
                        call.id
                    ));
                    self.zoni.assistant.mcp.answer(
                        cx,
                        call.id,
                        "Busy: command queue is full. Wait for earlier steps to finish.",
                        true,
                    );
                    return;
                }
                // A draw whose data cannot be drawn is answered now, not after the queue.
                if let Err(why) = self.precheck_draw(cx, &command) {
                    self.zoni
                        .assistant
                        .mcp
                        .answer(cx, call.id, &format!("Not done: {why}"), true);
                    return;
                }
                let id = format!("mcp:{}", call.id);
                self.start_ai_run(cx, vec![(id, command)]);
                self.run_ai_hidden(cx);
            }
        }
    }

    /// Reads at once, checks, and puts the changes before the person (or runs them).
    pub(super) fn take_ai_calls(&mut self, cx: &mut Cx, calls: Vec<Call>) {
        let vietnamese = self.ai_vietnamese();
        let mut changes = Vec::new();
        for call in calls {
            match call.command {
                Err(why) => {
                    let why = format!("Not done: {why}.");
                    self.zoni
                        .assistant
                        .resolve(cx, &call.id, why, true, vietnamese);
                }
                Ok(command) if command.is_read_only() => {
                    self.dispatch_read_call(cx, call.id, command);
                }
                Ok(command) => changes.push((call.id, command)),
            }
        }
        if changes.is_empty() {
            return;
        }
        if self.zoni.assistant.allow_session {
            self.start_ai_run(cx, changes);
            // At once, without the pointer, when the person skips Zoni's animation.
            self.run_ai_hidden(cx);
        } else {
            self.zoni.assistant.waiting = changes;
        }
    }

    pub(in crate::app) fn handle_assistant_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let panel = self.ui.assistant_panel(cx, ids!(assistant));
        let vietnamese = self.ai_vietnamese();
        if self.zoni.assistant.take_files(actions, vietnamese) {
            self.refresh_assistant(cx);
        }
        let found: Vec<AssistantAction> = actions
            .filter_widget_actions_cast::<AssistantAction>(panel.widget_uid())
            .filter(|one| *one != AssistantAction::None)
            .collect();
        if found.is_empty() {
            return;
        }
        for action in found {
            match action {
                AssistantAction::Send(question) => {
                    self.zoni.assistant.send(cx, &question, vietnamese);
                }
                AssistantAction::Stop => {
                    self.stop_ai(cx);
                }
                AssistantAction::Run => {
                    let changes = std::mem::take(&mut self.zoni.assistant.waiting);
                    self.start_ai_run(cx, changes);
                    self.run_ai_hidden(cx);
                }
                AssistantAction::Skip => {
                    self.zoni.assistant.decline(cx, vietnamese);
                    self.zoni
                        .assistant
                        .note(text(Word::Declined, vietnamese).into(), "");
                }
                AssistantAction::AllowSession(on) => self.zoni.assistant.allow_session = on,
                AssistantAction::Provider(provider) => {
                    self.zoni.assistant.set_provider(cx, provider)
                }
                AssistantAction::Key(key) => self.zoni.assistant.set_key(cx, &key),
                AssistantAction::Remember(on) => self.zoni.assistant.set_remember(cx, on),
                AssistantAction::RemoveKey => self.zoni.assistant.remove_key(cx),
                AssistantAction::Model(model) => self.zoni.assistant.choose_model(cx, &model),
                AssistantAction::NewChat => {
                    self.zoni.assistant.stop(cx);
                    self.zoni.assistant.new_chat();
                }
                AssistantAction::GetKey => {
                    cx.open_url(self.zoni.assistant.provider.key_page(), OpenUrlInPlace::No);
                }
                AssistantAction::Close => panel.close(cx),
                AssistantAction::Attach => self.zoni.assistant.pick_image(cx),
                AssistantAction::Detach => self.zoni.assistant.attached.clear(),
                AssistantAction::McpMake => {
                    if let Some(bearer) = self.auth.bearer() {
                        self.zoni.assistant.mcp.failed = false;
                        self.zoni.assistant.mcp.make(cx, bearer);
                    }
                }
                AssistantAction::McpCopy => {
                    let link = self.zoni.assistant.mcp_link.clone();
                    if let Some(url) = url_of(cx, &link) {
                        cx.copy_to_clipboard(&url);
                        self.zoni.assistant.mcp.copied = true;
                        self.zoni.assistant.mcp.prompt_copied = false;
                    }
                }
                AssistantAction::McpPrompt => {
                    let link = self.zoni.assistant.mcp_link.clone();
                    if let Some(url) = url_of(cx, &link) {
                        let vietnamese = self.ai_vietnamese();
                        let prompt =
                            crate::features::assistant::words::mcp_prompt(&url, vietnamese);
                        cx.copy_to_clipboard(&prompt);
                        self.zoni.assistant.mcp.prompt_copied = true;
                        self.zoni.assistant.mcp.copied = false;
                    }
                }
                AssistantAction::McpQuick(on) => {
                    self.prefs.zoni_quick = on;
                    self.save_device(cx);
                }
                AssistantAction::McpOff => {
                    self.zoni.assistant.mcp.copied = false;
                    self.zoni.assistant.set_mcp_link(cx, "");
                }
                AssistantAction::None => {}
            }
        }
        self.refresh_assistant(cx);
    }
}
