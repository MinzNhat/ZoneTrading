use crate::app::*;

impl App {
    /// Edits the charts of the open workspace and shows what came of it.
    pub(in crate::app) fn edit_charts(
        &mut self,
        cx: &mut Cx,
        edit: impl FnOnce(&mut Workspaces) -> bool,
    ) {
        let mut changed = false;
        self.workspaces.edit(cx, |tabs| changed = edit(tabs));
        if changed {
            self.load_chart(cx);
            self.refresh(cx);
        }
    }

    /// On a phone only the active chart is on screen.
    pub(in crate::app) fn is_narrow(&self, cx: &mut Cx) -> bool {
        self.with_grid(cx, |_, grid| grid.is_narrow()) == Some(true)
    }

    /// The charts on screen.
    pub(in crate::app) fn charts(&self, cx: &mut Cx) -> Vec<Chart> {
        let open = self.workspaces.tabs().active();
        if self.is_narrow(cx) {
            return open.charts.get(open.place).cloned().into_iter().collect();
        }
        open.charts.clone()
    }

    /// The place of the active chart on screen.
    pub(in crate::app) fn place(&self, cx: &mut Cx) -> usize {
        if self.is_narrow(cx) {
            return 0;
        }
        self.workspaces.tabs().active().place
    }

    pub(in crate::app) fn activate(&mut self, cx: &mut Cx, place: usize) {
        if place != self.place(cx) {
            self.workspaces.edit(cx, |tabs| {
                tabs.activate(place);
            });
            self.refresh(cx);
        }
    }

    pub(in crate::app) fn with_grid<R>(
        &self,
        cx: &mut Cx,
        run: impl FnOnce(&mut Cx, &mut ChartGrid) -> R,
    ) -> Option<R> {
        let widget = self.ui.widget(cx, ids!(charts));
        let mut grid = widget.borrow_mut::<ChartGrid>()?;
        Some(run(cx, &mut grid))
    }

    pub(in crate::app) fn with_pane(
        &self,
        cx: &mut Cx,
        place: usize,
        run: impl FnOnce(&mut Cx, &mut ChartPane),
    ) {
        self.with_grid(cx, |cx, grid| grid.with_pane(cx, place, run));
    }

    pub(in crate::app) fn with_chart(
        &self,
        cx: &mut Cx,
        place: usize,
        run: impl FnOnce(&mut Cx, &mut CandleChart),
    ) {
        self.with_pane(cx, place, |cx, pane| pane.with_chart(cx, run));
    }

    pub(in crate::app) fn handle_charts(&mut self, cx: &mut Cx, actions: &Actions) {
        let grid = self.ui.widget(cx, ids!(charts)).widget_uid();
        for action in actions.filter_widget_actions_cast::<GridAction>(grid) {
            match action {
                GridAction::Activate(place) => self.activate(cx, place),
                GridAction::Swapped(from, to) => {
                    self.edit_charts(cx, |tabs| tabs.swap_charts(from, to));
                }
                GridAction::Tracks(tracks) => {
                    self.edit_charts(cx, |tabs| tabs.set_tracks(&tracks));
                }
                GridAction::Resized => {
                    self.load_chart(cx);
                    self.refresh(cx);
                    self.refresh_rail(cx);
                }
                GridAction::LeaveSolo(place) => {
                    self.with_grid(cx, |cx, grid| grid.toggle_solo(cx, place));
                    self.refresh_panes(cx);
                }
                GridAction::None => {}
            }
        }
        let panes = self.with_grid(cx, |_, grid| grid.pane_actions(actions));
        for (place, action) in panes.unwrap_or_default() {
            self.handle_pane(cx, place, action);
        }
    }

    fn handle_pane(&mut self, cx: &mut Cx, place: usize, action: PaneAction) {
        match action {
            PaneAction::NeedHistory => {
                let mut oldest = None;
                self.with_chart(cx, place, |_, chart| {
                    oldest = chart.oldest_time();
                });
                self.market.load_older_before(cx, place, oldest);
            }
            PaneAction::BenchDone(report) => self.finish_bench(cx, report),
            PaneAction::Retry => {
                self.connections.refresh(cx, self.auth.bearer());
                self.market.reload(cx);
            }
            PaneAction::Zone(zone) => self.set_zone(cx, zone),
            PaneAction::CopyPrice(price) => {
                cx.copy_to_clipboard(&price);
                self.notify_ok(cx, self.locale.text(Message::PriceCopied));
            }
            PaneAction::Search => {
                self.activate(cx, place);
                self.open_search(cx, "");
            }
            PaneAction::Timeframe(timeframe) => {
                self.activate(cx, place);
                self.pick_timeframe(cx, timeframe);
            }
            PaneAction::Kind(kind) => {
                self.activate(cx, place);
                self.pick_kind(cx, kind);
            }
            PaneAction::Settings => {
                self.activate(cx, place);
                let dialog = self.ui.chart_settings_dialog(cx, ids!(chart_settings));
                dialog.open(cx);
            }
            PaneAction::Drawn(changes) => {
                self.learn_looks(cx, place);
                self.keep_drawings(cx, place, changes);
                self.refresh_tools(cx);
            }
            PaneAction::Tool(tool) => {
                self.chart.hand.tool = tool;
                self.refresh_tools(cx);
            }
            PaneAction::AlertSet(price) => {
                let symbol = short_name(self.market.symbol(place));
                let text = self.locale.text(Message::AlertSet);
                let text = text.replace("{symbol}", symbol).replace("{price}", &price);
                self.notify_ok(cx, &text);
            }
            PaneAction::Crossed(id, price) => self.tell_crossed(cx, place, &id, &price),
            PaneAction::Look(change) => self.keep_look(cx, change),
            PaneAction::ReplayPicked(close) => self.replay_picked(cx, place, close),
            PaneAction::ReplayJoin => self.replay_join(cx, place),
            PaneAction::TimeView(right, seconds) => {
                if self.prefs.link_time {
                    for other in (0..self.charts(cx).len()).filter(|one| *one != place) {
                        self.with_chart(cx, other, |cx, chart| {
                            chart.set_time_view(cx, right, seconds);
                        });
                    }
                }
            }
            PaneAction::Expand => {
                self.with_grid(cx, |cx, grid| grid.toggle_solo(cx, place));
                self.activate(cx, place);
                self.refresh_panes(cx);
            }
            PaneAction::TradeLevel(moved) => self.move_level(cx, moved),
            PaneAction::Ring(at) => self.pick_ring(cx, place, at),
            PaneAction::ClusterSheet(levels) => self.open_cluster_sheet(cx, levels),
            PaneAction::QuickOrder(buy, stop, price) => {
                // The chart only hands the order to the ticket, which the user sends.
                self.activate(cx, place);
                let kind = if stop {
                    TicketKind::Stop
                } else {
                    TicketKind::Limit
                };
                let ticket = self.ui.trade_ticket(cx, ids!(trade_ticket));
                ticket.prefill(cx, buy, kind, &price);
                self.panels.trade_open = true;
                self.refresh_replay(cx);
            }
            PaneAction::PositionLimit(buy, entry, stop, target, partial_tps, _be_price) => {
                self.activate(cx, place);
                let quote = self.quote(cx).0;
                let kind = match (entry.parse::<f64>().ok(), quote) {
                    (Some(price), Some((bid, ask))) => {
                        let ref_px = if buy {
                            if ask > 0.0 {
                                ask
                            } else {
                                bid
                            }
                        } else {
                            bid
                        };
                        if (buy && price > ref_px) || (!buy && price < ref_px) {
                            TicketKind::Stop
                        } else {
                            TicketKind::Limit
                        }
                    }
                    _ => TicketKind::Limit,
                };
                let ticket = self.ui.trade_ticket(cx, ids!(trade_ticket));
                ticket.prefill_bracket(cx, buy, kind, &entry, &stop, &target, &partial_tps);
                self.panels.trade_open = true;
                self.refresh_trading(cx);
                self.refresh_replay(cx);
            }
            PaneAction::PineWants => self.refresh_sides(cx),
            PaneAction::Notice(title, body) => {
                self.notify_as(cx, NoticeTone::Info, &title, &body);
                self.app_notices.post(cx, &title, &body);
            }
            PaneAction::Problem(title, body) => self.notify_error(cx, &title, &body),
            PaneAction::Warning(title, warning) => {
                let said =
                    crate::features::pine_editor::warning_text(self.locale, &warning.message);
                let body = match warning.line {
                    0 => said,
                    line => format!("{} {line}: {said}", self.locale.text(Message::PineLine)),
                };
                self.notify_as(cx, NoticeTone::Warning, &title, &body);
            }
            PaneAction::DrawingSettings(id, page) => self.open_drawing(cx, place, id, page),
            PaneAction::Indicators(action) => self.handle_indicators(cx, place, action),
            PaneAction::None => {}
        }
    }
}
