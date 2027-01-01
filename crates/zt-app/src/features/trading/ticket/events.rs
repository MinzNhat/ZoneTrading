//! Event handling and view refresh for TradeTicket.
use super::*;

impl Widget for TradeTicket {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        let uid = self.widget_uid();
        let sell = self.view.side_quote(cx, ids!(sell)).pressed(actions);
        let buy = self.view.side_quote(cx, ids!(buy)).pressed(actions);
        let kinds = [
            self.pressed(cx, actions, ids!(market)),
            self.pressed(cx, actions, ids!(limit)),
            self.pressed(cx, actions, ids!(stop)),
        ];
        let (less, more) = (
            self.pressed(cx, actions, ids!(less)),
            self.pressed(cx, actions, ids!(more)),
        );
        self.handle_side_controls(cx, actions, uid);
        self.handle_cluster_cards(cx, actions, uid);
        if self.pressed(cx, actions, ids!(one_click)) {
            self.one_click = !self.one_click;
            cx.widget_action(uid, TicketAction::OneClick(self.one_click));
        }
        if sell || buy {
            self.buy = buy;
        }
        if let Some(at) = kinds.iter().position(|one| *one) {
            self.kind = Kind::ALL[at];
        }
        if less || more {
            let step = self.spec.map_or(0.01, |one| one.lot_step);
            let lots = self.lots(cx) + if more { step } else { -step };
            let lots = match self.spec {
                Some(spec) => snap_lots(lots, &spec, false).unwrap_or(spec.min_lot),
                None => ((lots / step).round() * step).max(step),
            };
            // As many decimals as the step has: a 0.001 step must show 0.011, not 0.01.
            let decimals = (-step.log10()).ceil().clamp(2.0, 6.0) as usize;
            self.set_field(cx, ids!(lots.input), &format!("{lots:.decimals$}"));
        }
        if self.pressed(cx, actions, ids!(risk_toggle)) {
            self.risk_on = !self.risk_on;
            self.risk_note = None;
        }
        let sizing = match (
            self.pressed(cx, actions, ids!(risk_lots)),
            self.pressed(cx, actions, ids!(risk_stop)),
        ) {
            (true, _) => Some(true),
            (_, true) => Some(false),
            _ => None,
        };
        self.handle_target_rows(cx, actions);
        if self.pressed(cx, actions, ids!(grid_toggle)) {
            self.grid_open = !self.grid_open;
            if self.grid_open && self.field(cx, ids!(grid_start.input)).is_empty() {
                if let Some(entry) = self.entry(cx).or(self.quote.map(|one| one.0)) {
                    let start = self.shown(entry);
                    self.set_field(cx, ids!(grid_start.input), &start);
                }
            }
        }
        if self.pressed(cx, actions, ids!(grid_send)) {
            if let Some(Ok(plan)) = self.grid(cx) {
                let tickets = self.grid_tickets(cx, &plan);
                cx.widget_action(uid, TicketAction::Grid(tickets));
            }
        }
        if self.pressed(cx, actions, ids!(send)) {
            cx.widget_action(uid, TicketAction::Send(self.ticket(cx), self.one_click));
        }
        if let Some(lots) = sizing {
            self.size_from_risk(cx, lots);
        }
        // Whatever moved the volume (typing, the steps, the slider, risk sizing), the
        // app hears it once so the quick Buy/Sell bar and the symbol's memory follow.
        let lots = self.lots(cx);
        if self.started && lots.is_finite() && lots > 0.0 && (lots - self.told_lots).abs() > 1e-9 {
            self.told_lots = lots;
            cx.widget_action(uid, TicketAction::Lots(lots));
        }
        // Figures that follow the fields: what SL and TP come to, the grid's preview.
        self.refresh(cx);
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

fn money(value: f64, currency: &str) -> String {
    format!("{value:.2} {currency}").trim().to_string()
}

impl TradeTicket {
    /// Returns whether a button inside the ticket view was clicked in `actions`.
    fn pressed(&self, cx: &mut Cx, actions: &Actions, id: &[LiveId]) -> bool {
        self.view.zt_button(cx, id).clicked(actions)
    }

    /// Handles side-panel tab switches, watchlist/news/route controls, lot slider, and search.
    fn handle_side_controls(&mut self, cx: &mut Cx, actions: &Actions, uid: WidgetUid) {
        let pressed = |cx: &mut Cx, id: &[LiveId]| self.view.zt_button(cx, id).clicked(actions);
        let tabs = [
            pressed(cx, ids!(tab_order)),
            pressed(cx, ids!(tab_watch)),
            pressed(cx, ids!(tab_dom)),
            pressed(cx, ids!(tab_analysis)),
        ];
        if let Some(at) = tabs.iter().position(|one| *one) {
            self.side = Side::ALL[at];
            cx.widget_action(uid, TicketAction::Tab(self.side));
        }
        let table = self.view.widget(cx, ids!(side_table)).as_trade_table();
        if let Some(row) = table.row_pressed(actions) {
            cx.widget_action(uid, TicketAction::Row(self.side, row));
        }
        if let Some(row) = table.star_pressed(actions) {
            cx.widget_action(uid, TicketAction::Star(row));
        }
        if let Some(id) = self
            .view
            .zt_menu(cx, ids!(side_market.menu))
            .selected(actions)
        {
            self.view.popover(cx, ids!(side_market)).close(cx);
            let at = id.0.wrapping_sub(MARKET_IDS) as usize;
            cx.widget_action(uid, TicketAction::Market(at));
        }
        if let Some(id) = self
            .view
            .zt_menu(cx, ids!(route_target.menu))
            .selected(actions)
        {
            self.view.popover(cx, ids!(route_target)).close(cx);
            let at = id.0.wrapping_sub(TARGET_IDS) as usize;
            cx.widget_action(uid, TicketAction::Target(at));
        }
        if pressed(cx, ids!(route_match_btn)) {
            cx.widget_action(uid, TicketAction::MatchSymbol);
        }
        if let Some(next_lots) = self.view.lot_slider(cx, ids!(lot_slider)).changed(actions) {
            self.set_field(cx, ids!(lots.input), &format!("{next_lots}"));
        }
        let search = self.view.zt_input(cx, ids!(side_search.input)).widget_uid();
        for action in actions.filter_widget_actions_cast::<TextInputAction>(search) {
            if let TextInputAction::Changed(text) = action {
                cx.widget_action(uid, TicketAction::Search(text));
            }
        }
    }

    /// Handles slider, price input, and action buttons on the Buy/Sell cluster cards.
    fn handle_cluster_cards(&mut self, cx: &mut Cx, actions: &Actions, uid: WidgetUid) {
        for (card_id, long) in [(ids!(cluster_buy), true), (ids!(cluster_sell), false)] {
            let card = self.view.widget(cx, card_id);
            let slot = usize::from(!long);
            if let Some(val) = card.lot_slider(cx, ids!(c_slider)).changed(actions) {
                self.cluster_partial[slot] = Some(val);
                if self.cluster_armed == Some((long, 1)) {
                    self.cluster_armed = None;
                }
                let half_base = match self.locale {
                    Locale::Vi => format!("Đóng {val:.2}"),
                    Locale::En => format!("Close {val:.2}"),
                };
                card.zt_button(cx, ids!(c_half)).set_text(cx, &half_base);
                card.redraw(cx);
            }
            let price_uid = card.zt_input(cx, ids!(c_price.input)).widget_uid();
            for action in actions.filter_widget_actions_cast::<TextInputAction>(price_uid) {
                if let TextInputAction::Changed(text) | TextInputAction::Returned(text, ..) = action
                {
                    self.cluster_price[slot] = text
                        .trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite() && *v > 0.0);
                }
            }
            let mut hit = None;
            if card.zt_button(cx, ids!(c_be_each)).clicked(actions) {
                hit = Some(3u8);
            } else if card.zt_button(cx, ids!(c_sl)).clicked(actions) {
                hit = Some(4u8);
            } else if card.zt_button(cx, ids!(c_tp)).clicked(actions) {
                hit = Some(5u8);
            } else if card.zt_button(cx, ids!(c_be)).clicked(actions) {
                hit = Some(0u8);
            } else if card.zt_button(cx, ids!(c_half)).clicked(actions) {
                hit = Some(1u8);
            } else if card.zt_button(cx, ids!(c_close)).clicked(actions) {
                hit = Some(2u8);
            }
            // SL / TP need a price first; without one the button does nothing.
            if matches!(hit, Some(4 | 5)) && self.cluster_price[slot].is_none() {
                hit = None;
            }
            if let Some(kind) = hit {
                if self.one_click || self.cluster_armed == Some((long, kind)) {
                    self.cluster_armed = None;
                    match kind {
                        0 => {
                            let info = self.cluster_be[slot];
                            if let Some((be_price, as_tp)) = info {
                                cx.widget_action(
                                    uid,
                                    TicketAction::ClusterBe(long, be_price, as_tp),
                                );
                            }
                        }
                        1 => cx.widget_action(
                            uid,
                            TicketAction::ClusterClose(long, self.cluster_partial[slot]),
                        ),
                        3 => cx.widget_action(uid, TicketAction::ClusterBeEach(long)),
                        4 | 5 => {
                            if let Some(price) = self.cluster_price[slot] {
                                cx.widget_action(
                                    uid,
                                    TicketAction::ClusterLevel(long, kind == 4, price),
                                );
                            }
                        }
                        _ => cx.widget_action(uid, TicketAction::ClusterClose(long, None)),
                    }
                } else {
                    self.cluster_armed = Some((long, kind));
                }
            }
        }
    }

    /// Handles adding and removing partial take-profit target rows.
    fn handle_target_rows(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.view.zt_button(cx, ids!(add_target)).clicked(actions)
            && self.targets < TARGETS.len()
        {
            // Each new level takes an even share of the volume, like the old ticket.
            let share = self.lots(cx) / (self.targets + 2) as f64;
            let share = self
                .spec
                .and_then(|spec| snap_lots(share, &spec, false))
                .unwrap_or(0.01);
            let row = self.view.widget(cx, TARGETS[self.targets]);
            row.zt_input(cx, ids!(tp_price.input)).set_text(cx, "");
            row.zt_input(cx, ids!(tp_lots.input))
                .set_text(cx, &format!("{share:.2}"));
            self.targets += 1;
        }
        for (at, id) in TARGETS.iter().enumerate().take(self.targets) {
            let row = self.view.widget(cx, id);
            if row.zt_button(cx, ids!(tp_remove)).clicked(actions) {
                // The rows below move up.
                for next in at..self.targets - 1 {
                    let below = self.view.widget(cx, TARGETS[next + 1]);
                    let here = self.view.widget(cx, TARGETS[next]);
                    for id in [ids!(tp_price.input), ids!(tp_lots.input)] {
                        here.zt_input(cx, id)
                            .set_text(cx, &below.zt_input(cx, id).text());
                    }
                }
                self.targets -= 1;
                break;
            }
        }
    }

    /// Everything that depends only on the ticket's own state and fields.
    pub(super) fn refresh(&mut self, cx: &mut Cx) {
        let look = Theme::current(cx).palette();
        self.refresh_tabs_and_quotes(cx, &look);
        self.refresh_risk_and_targets(cx, &look);
        self.refresh_summary_and_grid(cx, &look);
        self.view.redraw(cx);
    }

    /// Refreshes the side tabs, one-click toggle, bid/ask quotes, order-kind tabs, and field labels.
    fn refresh_tabs_and_quotes(&self, cx: &mut Cx, look: &zt_ui::tokens::Palette) {
        let locale = self.locale;
        let text = |message| locale.text(message);
        let view = &self.view;
        let tab = self.side;
        for (id, one) in [
            (ids!(tab_order), Side::Order),
            (ids!(tab_watch), Side::Watch),
            (ids!(tab_dom), Side::Dom),
            (ids!(tab_analysis), Side::Analysis),
        ] {
            let button = view.zt_button(cx, id);
            let chosen = one == tab;
            button.set_active(cx, chosen);
            button.set_text(cx, if chosen { text(one.tab_message()) } else { "" });
            // Icons keep one width; the chosen tab takes what is left for its name.
            button.update(cx, |one| match chosen {
                true => one.set_fit(false),
                false => one.set_width(TAB_ICON_WIDTH),
            });
            button.set_tooltip(cx, if chosen { "" } else { text(one.message()) });
        }
        view.widget(cx, ids!(order_page))
            .set_visible(cx, tab == Side::Order);
        view.widget(cx, ids!(side_page))
            .set_visible(cx, tab != Side::Order);
        let one_click = view.zt_button(cx, ids!(one_click));
        let state = if self.one_click {
            Message::On
        } else {
            Message::Off
        };
        one_click.set_text(cx, &format!("1-click  |  {}", text(state)));
        one_click.update(cx, |one| one.tint = self.one_click.then_some(look.up));
        one_click.set_tooltip(cx, text(Message::TradeOneClickTip));
        let shown = |price: Option<f64>| match price {
            Some(price) if price > 0.0 => format!("{price:.*}", self.digits),
            _ => "—".into(),
        };
        let quote = self.quote;
        view.side_quote(cx, ids!(sell)).set(
            cx,
            false,
            !self.buy,
            text(Message::TradeSellBid),
            &shown(quote.map(|one| one.0)),
        );
        view.side_quote(cx, ids!(buy)).set(
            cx,
            true,
            self.buy,
            text(Message::TradeBuyAsk),
            &shown(quote.map(|one| one.1)),
        );
        view.zt_label(cx, ids!(spread_caption))
            .set_text(cx, text(Message::TradeSpread));
        let spread = quote.map(|(bid, ask)| ask - bid);
        view.zt_label(cx, ids!(spread))
            .set_text(cx, &shown(spread.map(|one| one.max(1e-12))));
        for (at, id) in [ids!(market), ids!(limit), ids!(stop)]
            .into_iter()
            .enumerate()
        {
            let kind = Kind::ALL[at];
            let button = view.zt_button(cx, id);
            button.set_text(cx, text(kind_message(kind)));
            let chosen = kind == self.kind;
            button.update(cx, |one| {
                one.variant = if chosen {
                    zt_ui::components::ButtonVariant::Secondary
                } else {
                    zt_ui::components::ButtonVariant::Ghost
                };
                one.tone = if chosen {
                    Tone::Foreground
                } else {
                    Tone::Muted
                };
            });
        }
        let pending = self.kind != Kind::Market;
        view.widget(cx, ids!(price_box)).set_visible(cx, pending);
        for (id, name, unit) in [
            (
                ids!(volume_caption),
                Message::TradeVolumeTitle,
                text(Message::TradeLots),
            ),
            (ids!(price_caption), Message::TradePrice, ""),
            (ids!(stop_caption), Message::TradeStopLoss, ""),
            (ids!(target_caption), Message::TradeTakeProfit, ""),
            (
                ids!(risk_money_caption),
                Message::TradeRiskMoney,
                self.currency.as_str(),
            ),
            (ids!(grid_start_caption), Message::TradeGridStart, ""),
            (ids!(grid_count_caption), Message::TradeGridCount, ""),
            (ids!(grid_step_caption), Message::TradeGridStep, ""),
            (ids!(grid_factor_caption), Message::TradeGridFactor, ""),
            (ids!(grid_stop_caption), Message::TradeGridStop, ""),
            (ids!(grid_target_caption), Message::TradeGridTarget, ""),
        ] {
            let row = view.widget(cx, id);
            row.zt_label(cx, ids!(name)).set_text(cx, text(name));
            row.zt_label(cx, ids!(unit)).set_text(cx, unit);
        }
    }

    /// Refreshes the risk-sizing controls and partial take-profit target rows.
    fn refresh_risk_and_targets(&self, cx: &mut Cx, look: &zt_ui::tokens::Palette) {
        let locale = self.locale;
        let text = |message| locale.text(message);
        let view = &self.view;
        // Risk sizing.
        view.zt_label(cx, ids!(risk_caption))
            .set_text(cx, text(Message::TradeRiskSizing));
        let toggle = view.zt_button(cx, ids!(risk_toggle));
        let word = if self.risk_on {
            Message::TradeRiskOn
        } else {
            Message::TradeRiskOff
        };
        toggle.set_text(cx, text(word));
        toggle.update(cx, |one| one.tint = self.risk_on.then_some(look.up));
        view.widget(cx, ids!(risk_box))
            .set_visible(cx, self.risk_on);
        view.zt_button(cx, ids!(risk_lots))
            .set_text(cx, text(Message::TradeRiskLots));
        view.zt_button(cx, ids!(risk_stop))
            .set_text(cx, text(Message::TradeRiskStop));
        let (note, tone) = match &self.risk_note {
            Some(Ok(done)) => (done.clone(), Tone::Positive),
            Some(Err(why)) => (text(*why).to_string(), Tone::Error),
            None => (String::new(), Tone::Muted),
        };
        let label = view.zt_label(cx, ids!(risk_note));
        label.set_text(cx, &note);
        label.set_tone(cx, tone);
        // Partial take profits.
        view.zt_label(cx, ids!(targets_caption))
            .set_text(cx, text(Message::TradePartials));
        view.zt_button(cx, ids!(add_target))
            .set_text(cx, text(Message::TradeAddTarget));
        for (at, id) in TARGETS.into_iter().enumerate() {
            let row = view.widget(cx, id);
            row.set_visible(cx, at < self.targets);
            let price = row.zt_input(cx, ids!(tp_price.input));
            price.set_placeholder(cx, &format!("TP{} · {}", at + 1, text(Message::Price)));
        }
    }

    /// Refreshes the lot slider, stop/target PnL summary, send button, and grid preview.
    fn refresh_summary_and_grid(&self, cx: &mut Cx, look: &zt_ui::tokens::Palette) {
        let locale = self.locale;
        let text = |message| locale.text(message);
        let view = &self.view;
        // What the stop and the target come to.
        let lots = self.lots(cx);
        view.lot_slider(cx, ids!(lot_slider)).set_value(cx, lots);
        let entry = self.entry(cx);
        let at = |id: &[LiveId], loss: bool| -> Option<String> {
            let spec = self.spec?;
            let level = number(&view.zt_input(cx, id).text())?;
            let value = profit_at(self.buy, entry?, level, lots, &spec);
            let _ = loss;
            Some(money(value, &self.currency))
        };
        let stop = at(ids!(stop_loss.input), true);
        let target = at(ids!(take_profit.input), false);
        view.widget(cx, ids!(summary))
            .set_visible(cx, stop.is_some() || target.is_some());
        for (id, name, value, tone) in [
            (ids!(at_stop), Message::TradeAtStop, stop, Tone::Error),
            (
                ids!(at_target),
                Message::TradeAtTarget,
                target,
                Tone::Positive,
            ),
        ] {
            let row = view.widget(cx, id);
            row.set_visible(cx, value.is_some());
            row.zt_label(cx, ids!(name)).set_text(cx, text(name));
            let shown = row.zt_label(cx, ids!(value));
            shown.set_text(cx, value.as_deref().unwrap_or(""));
            shown.set_tone(cx, tone);
        }
        let side = if self.buy {
            Message::TradeBuy
        } else {
            Message::TradeSell
        };
        let send = view.zt_button(cx, ids!(send));
        let words = format!(
            "{} {} · {lots} {}",
            text(side),
            text(kind_message(self.kind)).to_lowercase(),
            text(Message::TradeLots).to_lowercase()
        );
        send.set_text(cx, &words);
        let colour = if self.buy { look.up } else { look.down };
        send.update(cx, |one| {
            one.variant = zt_ui::components::ButtonVariant::Primary;
            one.tint = Some(colour);
        });
        // The grid.
        let toggle = view.zt_button(cx, ids!(grid_toggle));
        toggle.set_text(cx, text(Message::TradeGrid));
        toggle.update(cx, |one| {
            one.icon = if self.grid_open {
                zt_ui::components::Icon::ChevronDown
            } else {
                zt_ui::components::Icon::ChevronRight
            }
        });
        view.widget(cx, ids!(grid_box))
            .set_visible(cx, self.grid_open);
        if self.grid_open {
            let (preview, ready) = match self.grid(cx) {
                None => (text(Message::TradeNoSpec).to_string(), false),
                Some(Err(why)) => (text(plan_message(why)).to_string(), false),
                Some(Ok(plan)) => {
                    let mut words = format!(
                        "{} {} {} · {} {}",
                        text(Message::TradeGridTotal),
                        plan.total_lots,
                        text(Message::TradeLots).to_lowercase(),
                        text(Message::TradeAverage),
                        self.shown(plan.average)
                    );
                    if let Some(risk) = plan.risk {
                        words += &format!(
                            " · {} {}",
                            text(Message::TradeRiskWord),
                            money(risk, &self.currency)
                        );
                    }
                    (words, true)
                }
            };
            view.zt_label(cx, ids!(grid_preview)).set_text(cx, &preview);
            let place = view.zt_button(cx, ids!(grid_send));
            place.set_text(cx, text(Message::TradeGridPlace));
            place.update(cx, |one| {
                one.enabled = ready;
                one.tint = Some(colour);
            });
        }
    }
}
