//! Public AssistantPanelRef methods and panel display updates.
use super::*;

impl AssistantPanelRef {
    /// The panel floats above the charts and any open dialog, so it hears every event
    /// before them: a press on the panel is the panel's and never reaches what lies under
    /// it. An open dialog (the Pine editor, say) holds the pointer for itself; that hold is
    /// lifted while the panel hears the event, so the dialog does not take a press on the
    /// panel for a press outside of it.
    pub fn handle_event_first(&self, cx: &mut Cx, event: &Event) {
        let Some(mut panel) = self.borrow_mut() else {
            return;
        };
        panel.hold_wheel(cx, event);
        if !panel.view.visible {
            return;
        }
        let mut held = Vec::new();
        while let Some(area) = cx.sweep_lock_area() {
            cx.sweep_unlock(area);
            held.push(area);
        }
        panel.handle_event(cx, event, &mut Scope::empty());
        panel.handled_first = Some(cx.event_id());
        for area in held.into_iter().rev() {
            cx.sweep_lock(area);
        }
    }

    /// Folds to the round Zoni (`true`) or opens the chat from it.
    pub fn fold_to(&self, cx: &mut Cx, small: bool) {
        if let Some(mut panel) = self.borrow_mut() {
            if small && panel.kept_open {
                return;
            }
            if panel.view.visible && !panel.leaving {
                panel.fold(cx, small);
            }
        }
    }

    /// A run is over: the next one may fold the chat again.
    pub fn release_kept_open(&self) {
        if let Some(mut panel) = self.borrow_mut() {
            panel.kept_open = false;
        }
    }

    pub fn is_folding_small(&self) -> bool {
        self.borrow()
            .is_some_and(|panel| panel.small || panel.folding == Some(true))
    }

    /// A good spot beside the open panel or folded orb for Zoni's thinking cursor.
    pub fn anchor_spot(&self, cx: &Cx) -> Option<DVec2> {
        let panel = self.borrow()?;
        if !panel.view.visible {
            return None;
        }
        let rect = if panel.small {
            panel.view.widget(cx, ids!(pill)).area().rect(cx)
        } else {
            panel.view.widget(cx, ids!(card)).area().rect(cx)
        };
        if rect.size.x <= 1.0 || rect.size.y <= 1.0 {
            return None;
        }
        let x = (rect.pos.x - 24.0).max(20.0);
        let y = if panel.small {
            rect.pos.y + rect.size.y * 0.5
        } else {
            rect.pos.y + 28.0
        };
        Some(dvec2(x, y))
    }

    /// What Zoni is doing, said beside the round Zoni while folded; `None` when done.
    pub fn set_busy(&self, cx: &mut Cx, busy: Option<String>) {
        if let Some(mut panel) = self.borrow_mut() {
            panel.busy = busy;
            panel.tell_busy(cx);
        }
    }

    pub fn is_open(&self) -> bool {
        self.borrow()
            .is_some_and(|panel| panel.view.visible && !panel.leaving)
    }

    pub fn open(&self, cx: &mut Cx) {
        if let Some(mut panel) = self.borrow_mut() {
            if panel.view.visible && !panel.leaving {
                return;
            }
            panel.view.visible = true;
            panel.leaving = false;
            panel.folding = None;
            panel.small = false;
            panel.show_page(cx);
            panel.motion.start(cx, true, MOTION_MS);
        }
    }

    /// Shows the round Zoni straight away, without opening the chat first.
    pub fn open_small(&self, cx: &mut Cx) {
        if let Some(mut panel) = self.borrow_mut() {
            if panel.view.visible && !panel.leaving {
                return;
            }
            panel.view.visible = true;
            panel.leaving = false;
            panel.folding = None;
            panel.small = true;
            panel.from_pill = false;
            panel.show_page(cx);
            panel.motion.start(cx, true, MOTION_MS);
        }
    }

    pub fn close(&self, cx: &mut Cx) {
        if let Some(mut panel) = self.borrow_mut() {
            if !panel.view.visible || panel.leaving {
                return;
            }
            panel.leaving = true;
            panel.folding = None;
            panel.motion.start(cx, false, MOTION_MS);
            panel.view.redraw(cx);
        }
    }

    pub fn show(&self, cx: &mut Cx, state: PanelState) {
        let Some(mut panel) = self.borrow_mut() else {
            return;
        };
        let vi = state.vietnamese;
        panel.vietnamese = vi;
        let say = |word| text(word, vi);
        panel.warning = say(Word::Warning).to_string();
        let busy = state.thinking || state.running || state.mcp_working;
        panel.busy_now = busy;
        if !busy || !panel.small {
            panel.pill_hovered = false;
        }
        let show_pill_stop = panel.small && busy && panel.pill_hovered && panel.folding.is_none();
        panel.show_header(cx, &state, busy, show_pill_stop);
        let fresh = state.bubbles.is_empty();
        panel.show_chat_body(
            cx,
            state.bubbles,
            &state.plan,
            state.running,
            state.allow_session,
            state.failure,
        );
        let api_ctx = ApiSettingsCtx {
            provider: state.provider,
            remember: state.remember,
            has_key: state.has_key,
            model: state.model,
            attached: state.attached,
            models: state.models,
            listing: state.listing,
        };
        panel.show_settings_api(cx, &api_ctx);
        let mcp_ctx = McpSettingsCtx {
            mcp_url: state.mcp_url.as_deref(),
            signed_in: state.signed_in,
            mcp_failed: state.mcp_failed,
            mcp_making: state.mcp_making,
            mcp_working: state.mcp_working,
            mcp_on: state.mcp_on,
            mcp_listening: state.mcp_listening,
            mcp_live: state.mcp_live,
            mcp_copied: state.mcp_copied,
            mcp_prompt_copied: state.mcp_prompt_copied,
            mcp_quick: state.mcp_quick,
        };
        panel.show_settings_mcp(cx, &mcp_ctx);
        panel.mcp_quick = state.mcp_quick;
        panel.models = state.models.to_vec();
        let seen = (
            state.bubbles_len,
            !state.plan.is_empty(),
            state.thinking || state.running,
            state.failure.is_some(),
        );
        if panel.seen != seen {
            panel.seen = seen;
            if panel.follow_bottom {
                panel.to_bottom_frames = 2;
            }
            panel.view.redraw(cx);
        }
        if panel.attached != state.attached {
            panel.attached = state.attached;
            panel.view.redraw(cx);
        }
        // No key yet: the settings come first.
        if !state.has_key
            && state.mcp_url.is_none()
            && !panel.on_settings
            && panel.view.visible
            && fresh
        {
            panel.on_settings = true;
        }
        panel.show_page(cx);
    }

    /// Where a step of the plan points when the panel stands for it.
    pub fn send_area(&self, cx: &Cx) -> Option<Rect> {
        let panel = self.borrow()?;
        Some(panel.view.widget(cx, ids!(send)).area().rect(cx))
    }
}

/// Read-only API-key settings slice of `PanelState` for `AssistantPanel::show_settings_api`.
struct ApiSettingsCtx<'a> {
    provider: Provider,
    remember: bool,
    has_key: bool,
    model: &'a str,
    attached: usize,
    models: &'a [String],
    listing: bool,
}

/// Read-only MCP-link settings slice of `PanelState` for `AssistantPanel::show_settings_mcp`.
struct McpSettingsCtx<'a> {
    mcp_url: Option<&'a str>,
    signed_in: bool,
    mcp_failed: bool,
    mcp_making: bool,
    mcp_working: bool,
    mcp_on: bool,
    mcp_listening: bool,
    mcp_live: bool,
    mcp_copied: bool,
    mcp_prompt_copied: bool,
    mcp_quick: bool,
}

impl AssistantPanel {
    /// Updates the panel header title, MCP/provider badge, action tooltips, send/stop button, and avatar mood.
    fn show_header(&self, cx: &mut Cx, state: &PanelState<'_>, busy: bool, show_pill_stop: bool) {
        let say = |word| text(word, self.vietnamese);
        let view = &self.view;
        let label =
            |cx: &mut Cx, path: &[LiveId], words: &str| view.widget(cx, path).set_text(cx, words);
        label(cx, ids!(title), "Zoni");
        // Without a key the link's chat answers: the badge says MCP, green while it is on.
        let through_mcp = !state.has_key && state.mcp_link;
        let badge = if through_mcp {
            "MCP"
        } else {
            state.provider.name()
        };
        label(cx, ids!(badge_text), badge);
        let tone = if through_mcp && state.mcp_on {
            Tone::Positive
        } else {
            Tone::Muted
        };
        view.zt_label(cx, ids!(badge_text)).set_tone(cx, tone);
        view.widget(cx, ids!(badge_dot))
            .set_visible(cx, through_mcp);
        view.zt_label(cx, ids!(badge_dot)).set_tone(cx, tone);
        for (path, word) in [
            (ids!(new_chat), Word::NewChat),
            (ids!(guide), Word::Guide),
            (ids!(settings), Word::Settings),
            (ids!(minimize), Word::Minimize),
            (ids!(close), Word::Close),
        ] {
            view.zt_button(cx, path).set_tooltip(cx, say(word));
        }
        let send_btn = view.zt_button(cx, ids!(send));
        send_btn.update(cx, |button| {
            button.icon = if busy { Icon::Square } else { Icon::ArrowUp };
        });
        send_btn.set_tooltip(cx, if busy { say(Word::Stop) } else { "" });
        view.widget(cx, ids!(pill_stop))
            .set_visible(cx, show_pill_stop);
        view.zt_button(cx, ids!(pill_stop))
            .set_tooltip(cx, say(Word::Stop));
        let mood = match (state.running, state.thinking || state.mcp_working) {
            (true, _) => Mood::Focused,
            (_, true) => Mood::Thinking,
            _ if !state.plan.is_empty() => Mood::Curious,
            _ => Mood::Wave,
        };
        view.zt_zoni(cx, ids!(avatar)).show(mood, 0.0);
        view.zt_zoni(cx, ids!(pill_avatar)).show(mood, 0.0);
    }

    /// Updates the greeting suggestions, chat bubbles, pending plan confirmation card, error banner, and input placeholder.
    fn show_chat_body(
        &self,
        cx: &mut Cx,
        bubbles: Vec<ChatBubble>,
        plan: &[String],
        running: bool,
        allow_session: bool,
        failure: Option<&str>,
    ) {
        let say = |word| text(word, self.vietnamese);
        let view = &self.view;
        let label =
            |cx: &mut Cx, path: &[LiveId], words: &str| view.widget(cx, path).set_text(cx, words);
        // The greeting and its ideas stand until the first question.
        let fresh = bubbles.is_empty();
        view.widget(cx, ids!(hello)).set_visible(cx, fresh);
        label(cx, ids!(hello_text), say(Word::Hello));
        for (path, word) in [
            (ids!(suggest_3), Word::Suggest3),
            (ids!(suggest_4), Word::Suggest4),
        ] {
            label(cx, path, say(word));
        }
        view.zt_chat(cx, ids!(chat)).show(cx, bubbles, "");
        view.widget(cx, ids!(chat)).set_visible(cx, !fresh);
        // Thinking state is shown on Zoni's cursor tag instead of a card inside the panel.
        view.widget(cx, ids!(thinking)).set_visible(cx, false);
        let planned = !plan.is_empty() && !running;
        view.widget(cx, ids!(plan)).set_visible(cx, planned);
        label(cx, ids!(plan_title), &format!("{}:", say(Word::PlanTitle)));
        let steps: Vec<String> = plan
            .iter()
            .enumerate()
            .map(|(index, step)| format!("{}. {step}", index + 1))
            .collect();
        // Every step is listed: the person confirms all of them at once.
        label(cx, ids!(steps_text), &steps.join("\n"));
        view.zt_switch(cx, ids!(allow))
            .show(cx, allow_session, say(Word::AllowSession));
        label(cx, ids!(allow_text), say(Word::AllowSession));
        label(cx, ids!(run), say(Word::Run));
        label(cx, ids!(skip), say(Word::Skip));
        view.widget(cx, ids!(failure))
            .set_visible(cx, failure.is_some());
        label(cx, ids!(failure), failure.unwrap_or_default());
        let message = view.widget(cx, ids!(message)).zt_input(cx, ids!(input));
        message.set_placeholder(cx, say(Word::Placeholder));
    }

    /// Updates the settings tabs, provider strip, API key controls, model pickers, and attachment strip.
    fn show_settings_api(&self, cx: &mut Cx, ctx: &ApiSettingsCtx<'_>) {
        let say = |word| text(word, self.vietnamese);
        let view = &self.view;
        let label =
            |cx: &mut Cx, path: &[LiveId], words: &str| view.widget(cx, path).set_text(cx, words);
        // Settings.
        view.zt_button(cx, ids!(back))
            .set_tooltip(cx, say(Word::Back));
        let tab_choices = vec![
            ZtChoice {
                label: say(Word::TabApiKey).to_string(),
                ..ZtChoice::default()
            },
            ZtChoice {
                label: say(Word::TabMcp).to_string(),
                ..ZtChoice::default()
            },
        ];
        view.zt_strip(cx, ids!(settings_tabs))
            .show(cx, tab_choices, self.settings_tab);
        label(cx, ids!(provider_caption), say(Word::Provider));
        let choices: Vec<ZtChoice> = Provider::ALL
            .iter()
            .map(|one| ZtChoice {
                label: one.name().to_string(),
                ..ZtChoice::default()
            })
            .collect();
        let chosen = Provider::ALL
            .iter()
            .position(|one| *one == ctx.provider)
            .unwrap_or(0);
        view.zt_strip(cx, ids!(providers)).show(cx, choices, chosen);
        label(cx, ids!(key_caption), say(Word::Key));
        let key = view.widget(cx, ids!(key)).zt_input(cx, ids!(input));
        key.set_secret(cx, true);
        key.set_placeholder(cx, say(Word::KeyHint));
        label(cx, ids!(get_key), say(Word::GetKey));
        view.zt_switch(cx, ids!(remember))
            .show(cx, ctx.remember, say(Word::Remember));
        label(cx, ids!(remember_text), say(Word::Remember));
        label(cx, ids!(remember_sub), say(Word::RememberSub));
        label(cx, ids!(warning_text), say(Word::WarningBullets));
        view.zt_button(cx, ids!(remove_key))
            .set_tooltip(cx, say(Word::RemoveKey));
        view.widget(cx, ids!(remove_key))
            .set_visible(cx, ctx.has_key);
        label(cx, ids!(model_caption), say(Word::Model));
        let shown_model = match ctx.model {
            "" => "—",
            model => model,
        };
        label(cx, ids!(model.trigger_button), shown_model);
        label(cx, ids!(quick_model.trigger_button), shown_model);
        view.widget(cx, ids!(quick_model))
            .set_visible(cx, ctx.has_key);
        view.widget(cx, ids!(attachments))
            .set_visible(cx, ctx.attached > 0);
        let attached = format!("{} {}", ctx.attached, say(Word::Pictures));
        label(cx, ids!(attached_text), &attached);
        label(cx, ids!(detach), say(Word::Remove));
        let entries: Vec<MenuEntry> = ctx
            .models
            .iter()
            .enumerate()
            .map(|(index, model)| {
                MenuEntry::Row(MenuItem {
                    active: model == ctx.model,
                    ..MenuItem::new(LiveId(index as u64 + 1), Icon::None, model.as_str())
                        .trailing(Trailing::Check)
                })
            })
            .collect();
        view.zt_menu(cx, ids!(model.menu))
            .set_entries(cx, entries.clone());
        view.zt_menu(cx, ids!(quick_model.menu))
            .set_entries(cx, entries);
        let note = if ctx.listing {
            say(Word::LoadingModels)
        } else {
            ""
        };
        view.widget(cx, ids!(model_note))
            .set_visible(cx, !note.is_empty());
        label(cx, ids!(model_note), note);
    }

    /// Updates the MCP link instructions, URL row, connection status indicator, and action buttons.
    fn show_settings_mcp(&self, cx: &mut Cx, ctx: &McpSettingsCtx<'_>) {
        let say = |word| text(word, self.vietnamese);
        let view = &self.view;
        let label =
            |cx: &mut Cx, path: &[LiveId], words: &str| view.widget(cx, path).set_text(cx, words);
        label(cx, ids!(mcp_note), say(Word::McpSteps));
        label(cx, ids!(mcp_warning), say(Word::McpWarning));
        let skip = view.zt_button(cx, ids!(skip_motion));
        skip.set_text(cx, say(Word::McpQuick));
        skip.set_active(cx, ctx.mcp_quick);
        skip.set_tooltip(cx, say(Word::McpQuickSub));
        let on = ctx.mcp_url.is_some();
        view.widget(cx, ids!(mcp_url)).set_visible(cx, on);
        label(cx, ids!(mcp_url_text), ctx.mcp_url.unwrap_or_default());
        let status = if !ctx.signed_in {
            say(Word::McpSignIn)
        } else if ctx.mcp_failed {
            say(Word::McpFailed)
        } else if ctx.mcp_making {
            "…"
        } else if !on {
            ""
        } else if ctx.mcp_working {
            say(Word::McpWorking)
        } else if ctx.mcp_on && !ctx.mcp_listening {
            say(Word::McpConnected)
        } else if ctx.mcp_listening {
            say(Word::McpListening)
        } else if ctx.mcp_live {
            say(Word::McpLive)
        } else {
            say(Word::McpConnecting)
        };
        let status_tone = if ctx.mcp_working {
            Tone::Warning
        } else if ctx.mcp_on {
            Tone::Positive
        } else {
            Tone::Muted
        };
        view.widget(cx, ids!(mcp_status_row))
            .set_visible(cx, !status.is_empty());
        view.zt_label(cx, ids!(mcp_status_dot))
            .set_tone(cx, status_tone);
        label(cx, ids!(mcp_status), status);
        view.widget(cx, ids!(mcp_row))
            .set_visible(cx, ctx.signed_in);
        let make = if on { Word::McpRenew } else { Word::McpMake };
        label(cx, ids!(mcp_make), say(make));
        view.widget(cx, ids!(mcp_copy)).set_visible(cx, on);
        let copy = if ctx.mcp_copied {
            Word::McpCopied
        } else {
            Word::McpCopy
        };
        view.zt_button(cx, ids!(mcp_copy))
            .set_tooltip(cx, say(copy));
        view.widget(cx, ids!(mcp_prompt)).set_visible(cx, on);
        let prompt = if ctx.mcp_prompt_copied {
            Word::McpPromptCopied
        } else {
            Word::McpPrompt
        };
        label(cx, ids!(mcp_prompt), say(prompt));
        view.widget(cx, ids!(mcp_off)).set_visible(cx, on);
        label(cx, ids!(mcp_off), say(Word::McpOff));
    }
}
