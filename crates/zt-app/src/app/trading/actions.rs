//! Trading UI action handlers, bottom panel resize, row presses, and order form dispatch.
use crate::app::{App, BottomTab, QuickTradePlace};
use crate::features::trading::{
    form::{Form, FormAction, FormDialogWidgetRefExt, TargetsConfig},
    review::ReviewDialogWidgetRefExt,
    risk::RiskDialogWidgetRefExt,
    slider::LotSliderWidgetRefExt,
    table::TradeTableWidgetRefExt,
    Side, Sweep, TicketAction, TradeTicketWidgetRefExt,
};
use crate::i18n::{Locale, Message};
use makepad_widgets::popover::PopoverWidgetRefExt;
use zt_core::market::symbols::short_name;
use zt_core::trading::half;
use zt_core::trading::order_planning::Spec;
use zt_core::trading::Kind;
use zt_core::trading::Ticket;
use zt_ui::components::{ZtButtonWidgetRefExt, ZtInputWidgetRefExt, ZtMenuWidgetRefExt};

use super::{sweep::sweep_id, *};
use zt_application::format::*;

impl App {
    pub(in crate::app) fn quick_trade_mode(&self, cx: &mut Cx) -> QuickTradePlace {
        self.desk.quick_trade_place.unwrap_or_else(|| {
            // Default OFF on tablets & desktops; Top only on narrow phone screens.
            if self.is_narrow(cx) {
                QuickTradePlace::Top
            } else {
                QuickTradePlace::Off
            }
        })
    }

    pub(in crate::app) fn save_lots(&mut self, cx: &mut Cx, lots: f64) {
        if self.remember_lots(cx, lots) {
            self.ui
                .trade_ticket(cx, ids!(trade_ticket))
                .set_lots(cx, self.desk.quick_trade_lots);
        }
    }

    /// Keeps a volume for the symbol on screen and the quick bar, without writing it
    /// back into the ticket it may have come from while being typed.
    pub(in crate::app) fn remember_lots(&mut self, cx: &mut Cx, lots: f64) -> bool {
        if !lots.is_finite() || lots <= 0.0 {
            return false;
        }
        let rounded = (lots * 100.0).round() / 100.0;
        self.desk.quick_trade_lots = rounded;
        let symbol = self.desk.lots_symbol.clone();
        if self.desk.lot_book.lots(&symbol) != rounded || self.desk.lot_book.last != rounded {
            self.desk.lot_book.remember(&symbol, rounded);
            let bytes = self.desk.lot_book.write();
            self.desk.lot_store.save(cx, &bytes);
        }
        true
    }

    /// Another symbol on screen brings back the volume it was last used with.
    pub(in crate::app) fn follow_lots_symbol(&mut self, cx: &mut Cx, symbol: &str) {
        if self.desk.lots_symbol == symbol {
            return;
        }
        self.desk.lots_symbol = symbol.to_string();
        self.desk.quick_trade_lots = self.desk.lot_book.lots(symbol);
        self.ui
            .trade_ticket(cx, ids!(trade_ticket))
            .set_lots(cx, self.desk.quick_trade_lots);
    }

    pub(in crate::app) fn handle_bottom_resize(&mut self, cx: &mut Cx, event: &Event) {
        // Close mobile overlay right-panel when tapping its backdrop.
        if self.panels.trade_open && self.is_narrow(cx) {
            let area = self.ui.widget(cx, ids!(trade_backdrop)).area();
            if let Hit::FingerUp(press) = event.hits(cx, area) {
                if press.is_over && press.was_tap() {
                    self.panels.trade_open = false;
                    self.refresh_trading(cx);
                    return;
                }
            }
        }
        if !self.panels.bottom_open || self.panels.bottom_tab == BottomTab::Replay {
            self.panels.bottom_drag = None;
            return;
        }
        let splitter = self.ui.widget(cx, ids!(bottom_splitter));
        let area = splitter.area();
        // The hairline turns accent while it is under the pointer or dragged, like the lines
        // between charts; it keeps its 1px.
        let lit = |cx: &mut Cx, on: bool| {
            if let Some(mut panel) = splitter.borrow_mut::<zt_ui::components::ZtPanel>() {
                if panel.active != on {
                    panel.active = on;
                    panel.redraw(cx);
                }
            }
        };
        match event.hits(cx, area) {
            Hit::FingerHoverIn(_) | Hit::FingerHoverOver(_) => {
                cx.set_cursor(MouseCursor::RowResize);
                lit(cx, true);
            }
            Hit::FingerHoverOut(_) if self.panels.bottom_drag.is_none() => lit(cx, false),
            Hit::FingerDown(press) if press.is_primary_hit() => {
                lit(cx, true);
                self.panels.bottom_drag = Some((press.abs.y, self.panels.bottom_height));
                cx.claim_finger_drag(press.digit_id);
                cx.set_cursor(MouseCursor::RowResize);
            }
            Hit::FingerMove(press) => {
                if let Some((start_y, start_h)) = self.panels.bottom_drag {
                    let next = (start_h + (start_y - press.abs.y)).clamp(90.0, 560.0);
                    if (next - self.panels.bottom_height).abs() >= 0.5 {
                        self.panels.bottom_height = next;
                        let body = self.ui.widget(cx, ids!(bottom_body));
                        if let Some(mut panel) = body.borrow_mut::<zt_ui::components::ZtPanel>() {
                            panel.set_height(next);
                        }
                        self.ui.redraw(cx);
                    }
                    cx.set_cursor(MouseCursor::RowResize);
                }
            }
            Hit::FingerUp(up) => {
                self.panels.bottom_drag = None;
                lit(cx, up.is_over);
            }
            _ => {}
        }
    }

    pub(in crate::app) fn handle_trading(&mut self, cx: &mut Cx, actions: &Actions) {
        let mut changed = false;
        if self.ui.zt_button(cx, ids!(trade_open)).clicked(actions) {
            self.panels.trade_open = !self.panels.trade_open;
            changed = true;
        }
        if self.handle_cluster_sheet(cx, actions) || self.handle_level_sheet(cx, actions) {
            changed = true;
        }
        changed |= self.handle_quick_lot_bar(cx, actions);
        let qt_sell = self
            .ui
            .zt_button(cx, ids!(quick_trade_top.qt_sell))
            .clicked(actions)
            || self
                .ui
                .zt_button(cx, ids!(quick_trade_bottom.qt_sell))
                .clicked(actions);
        let qt_buy = self
            .ui
            .zt_button(cx, ids!(quick_trade_top.qt_buy))
            .clicked(actions)
            || self
                .ui
                .zt_button(cx, ids!(quick_trade_bottom.qt_buy))
                .clicked(actions);
        let pane_bar = self.ui.widget(cx, ids!(quick_trade_pane));
        let qt_sell = qt_sell || pane_bar.zt_button(cx, ids!(qt_sell)).clicked(actions);
        let qt_buy = qt_buy || pane_bar.zt_button(cx, ids!(qt_buy)).clicked(actions);
        if qt_sell || qt_buy {
            let Some(place) = self.quick_place(cx) else {
                return;
            };
            self.activate(cx, place);
            let sym = self.market.symbol(place).to_string();
            let order = Ticket {
                symbol: sym,
                buy: qt_buy,
                kind: Kind::Market,
                lots: self.desk.quick_trade_lots,
                price: None,
                stop_loss: None,
                take_profit: None,
                targets: Vec::new(),
                group: None,
            };
            let quote = self.quote(cx).0;
            self.trading.place(cx, &order, quote, self.auth.bearer());
            changed = true;
        }
        if self.ui.zt_button(cx, ids!(bottom_toggle)).clicked(actions) {
            self.panels.bottom_open = !self.panels.bottom_open;
            changed = true;
        }
        for (id, tab) in BOTTOM_TABS {
            if self.ui.zt_button(cx, id).clicked(actions) {
                let again = self.panels.bottom_open && self.panels.bottom_tab == tab;
                self.panels.bottom_open = !again;
                self.panels.bottom_tab = tab;
                changed = true;
            }
        }
        let bearer = self.auth.bearer();
        changed |= self.handle_ticket_actions(cx, actions, &bearer);
        changed |= self.handle_trade_table(cx, actions);
        changed |= self.handle_bottom_controls(cx, actions, &bearer);
        changed |= self.handle_trade_dialogs(cx, actions, &bearer);
        changed |= self.handle_trade_form(cx, actions);
        if changed {
            self.refresh_replay(cx);
        }
    }

    /// Handles lot input, float toggle, lot slider, and preset menu on quick trade bars.
    fn handle_quick_lot_bar(&mut self, cx: &mut Cx, actions: &Actions) -> bool {
        let mut changed = false;
        // MT5-mobile full-width quick Buy/Sell + Lot bar (top or bottom).
        const QUICK_LOT_PRESETS: [f64; 9] = [0.01, 0.02, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0];
        for bar_id in [
            ids!(quick_trade_top),
            ids!(quick_trade_bottom),
            ids!(quick_trade_pane),
        ] {
            let bar = self.ui.widget(cx, bar_id);
            let input_uid = bar.zt_input(cx, ids!(qt_lots)).widget_uid();
            for action in actions
                .filter_widget_actions_cast::<makepad_widgets::text_input::TextInputAction>(
                    input_uid,
                )
            {
                if let makepad_widgets::text_input::TextInputAction::Changed(text)
                | makepad_widgets::text_input::TextInputAction::Returned(text, ..) = action
                {
                    if let Ok(v) = text.trim().replace(',', ".").parse::<f64>() {
                        if v.is_finite() && v > 0.0 {
                            self.save_lots(cx, v);
                            changed = true;
                        }
                    }
                }
            }
            if bar.zt_button(cx, ids!(qt_float)).clicked(actions) {
                self.toggle_quick_float(cx);
                changed = true;
            }
            let pop = bar.popover(cx, ids!(qt_lot_pop));
            if bar.zt_button(cx, ids!(qt_lot_btn)).clicked(actions) {
                pop.toggle(cx);
            }
            let pop_content = pop.content();
            if let Some(v) = pop_content
                .lot_slider(cx, ids!(qt_lot_slider))
                .changed(actions)
            {
                self.save_lots(cx, v);
                changed = true;
            }
            if let Some(picked) = pop_content.zt_menu(cx, ids!(qt_lot_menu)).selected(actions) {
                pop.close(cx);
                for &preset in &QUICK_LOT_PRESETS {
                    let key = format!("qt_lot_{preset}");
                    if LiveId::from_str(&key) == picked {
                        self.save_lots(cx, preset);
                        changed = true;
                        break;
                    }
                }
            }
        }
        changed
    }

    /// Handles actions emitted by the right-side trade ticket and watchlist/news tabs.
    fn handle_ticket_actions(
        &mut self,
        cx: &mut Cx,
        actions: &Actions,
        bearer: &Option<String>,
    ) -> bool {
        let mut changed = false;
        let ticket = self.ui.trade_ticket(cx, ids!(trade_ticket));
        for action in ticket.actions(actions) {
            match action {
                TicketAction::Send(order, true) => {
                    self.save_lots(cx, order.lots);
                    let quote = self.quote(cx).0;
                    self.trading.place(cx, &order, quote, bearer.clone());
                }
                TicketAction::Send(order, false) => {
                    self.save_lots(cx, order.lots);
                    self.review(cx, vec![order]);
                }
                TicketAction::Grid(orders) => self.review(cx, orders),
                TicketAction::Lots(lots) => {
                    self.remember_lots(cx, lots);
                }
                TicketAction::Search(text) => self.desk.watch_search = text,
                TicketAction::Market(at) => self.desk.watch_market = at,
                TicketAction::Star(row) => {
                    if let Some(symbol) = self.watched(cx).get(row).cloned() {
                        self.toggle_favourite(cx, &symbol);
                    }
                }
                TicketAction::Row(Side::Watch, row) => {
                    if let Some(symbol) = self.watched(cx).get(row).cloned() {
                        self.pick_symbol(cx, symbol);
                    }
                }
                TicketAction::Target(at) => {
                    let chosen = if at == 0 {
                        None
                    } else {
                        self.trading
                            .all_trade_accounts()
                            .get(at - 1)
                            .map(|a| a.instance_id.clone())
                    };
                    self.trading
                        .select_target_instance(cx, chosen, bearer.clone());
                }
                TicketAction::OneClick(on) => {
                    self.desk.one_click = on;
                    if let Ok(bytes) = serde_json::to_vec(&on) {
                        self.desk.one_click_store.save(cx, &bytes);
                    }
                }
                TicketAction::MatchSymbol => {
                    self.open_symbol_match(cx, bearer.clone());
                }
                TicketAction::ClusterBe(long, be_price, as_tp) => {
                    let place = self.place(cx);
                    let sym = self.market.symbol(place).to_string();
                    self.trading
                        .cluster_be(cx, &sym, long, be_price, as_tp, bearer.clone());
                }
                TicketAction::ClusterBeEach(long) | TicketAction::ClusterLevel(long, _, _) => {
                    let place = self.place(cx);
                    let sym = self.market.symbol(place).to_string();
                    let short = short_name(&sym).to_string();
                    let level = match action {
                        TicketAction::ClusterLevel(_, stop, price) => Some((stop, price)),
                        _ => None,
                    };
                    let quote = self.quote(cx).0;
                    let legs = self
                        .trading
                        .snapshot
                        .as_ref()
                        .map(|s| s.positions.clone())
                        .unwrap_or_default();
                    let changes = legs
                        .iter()
                        .filter(|p| p.long == long && (p.symbol == sym || p.symbol == short))
                        .filter_map(|p| match level {
                            Some((true, price)) => {
                                Some((p.ticket, false, [None, Some(price), p.take_profit]))
                            }
                            Some((false, price)) => {
                                Some((p.ticket, false, [None, p.stop_loss, Some(price)]))
                            }
                            // Its own entry, only for a position already past it.
                            None => {
                                let now = quote.map(|(bid, ask)| if long { bid } else { ask })?;
                                let ahead = (now - p.entry) * if long { 1.0 } else { -1.0 } > 0.0;
                                ahead.then_some((
                                    p.ticket,
                                    false,
                                    [None, Some(p.entry), p.take_profit],
                                ))
                            }
                        })
                        .collect();
                    self.trading.modify_many(cx, changes, bearer.clone());
                }
                TicketAction::ClusterClose(long, target_lots) => {
                    let place = self.place(cx);
                    let sym = self.market.symbol(place).to_string();
                    self.trading
                        .cluster_close(cx, &sym, long, target_lots, bearer.clone());
                }
                _ => {}
            }
            changed = true;
        }
        changed
    }

    /// Handles row button clicks and row selection in the bottom trade table.
    fn handle_trade_table(&mut self, cx: &mut Cx, actions: &Actions) -> bool {
        let mut changed = false;
        let table = self.ui.trade_table(cx, ids!(trade_table));
        if let Some((row, at)) = table.pressed(actions) {
            self.press_row(cx, row, at);
            changed = true;
        }
        if let Some(row) = table.row_pressed(actions) {
            if self.panels.bottom_tab == BottomTab::Journal {
                if let Some(note) = self.trading.journal.get(row).cloned() {
                    let matched = self.trading.history.iter().find(|d| {
                        (!note.position_id.is_empty() && d.ticket.to_string() == note.position_id)
                            || (short_name(&d.symbol)
                                .eq_ignore_ascii_case(short_name(&note.symbol))
                                && (d.entry - note.entry).abs() < 1e-6
                                && (d.exit - note.exit).abs() < 1e-6)
                    });
                    let closed_ts = parse_iso_secs(&note.closed)
                        .or_else(|| matched.and_then(|d| parse_iso_secs(&d.closed)))
                        .or_else(|| parse_iso_secs(&note.created))
                        .unwrap_or(0);
                    let opened_ts = parse_iso_secs(&note.opened)
                        .or_else(|| matched.and_then(|d| parse_iso_secs(&d.opened)))
                        .unwrap_or(closed_ts);
                    let marker = crate::features::chart::HistoryMarker {
                        entry_time: opened_ts,
                        entry_price: note.entry,
                        exit_time: (note.exit > 0.0 && closed_ts > 0).then_some(closed_ts),
                        exit_price: (note.exit > 0.0).then_some(note.exit),
                        long: note.side == "BUY",
                        profit: note.profit,
                    };
                    self.desk.focused_journal_marker = Some((note.symbol.clone(), marker));
                    self.pick_symbol(cx, note.symbol);
                    let place = self.place(cx);
                    let jump_ts = if opened_ts > 0 { opened_ts } else { closed_ts };
                    if jump_ts > 0 {
                        self.with_chart(cx, place, |cx, chart| {
                            chart.jump_to_time(cx, jump_ts);
                        });
                    }
                    self.fill_levels(cx);
                    changed = true;
                }
            } else if self.panels.bottom_tab == BottomTab::History {
                if let Some(deal) = self.shown_history().get(row).map(|one| (*one).clone()) {
                    let closed_ts = parse_iso_secs(&deal.closed).unwrap_or(0);
                    let opened_ts = parse_iso_secs(&deal.opened).unwrap_or(closed_ts);
                    let marker = crate::features::chart::HistoryMarker {
                        entry_time: opened_ts,
                        entry_price: deal.entry,
                        exit_time: (deal.exit > 0.0 && closed_ts > 0).then_some(closed_ts),
                        exit_price: (deal.exit > 0.0).then_some(deal.exit),
                        long: deal.long,
                        profit: deal.profit,
                    };
                    self.desk.focused_journal_marker = Some((deal.symbol.clone(), marker));
                    self.pick_symbol(cx, deal.symbol);
                    let place = self.place(cx);
                    let jump_ts = if opened_ts > 0 { opened_ts } else { closed_ts };
                    if jump_ts > 0 {
                        self.with_chart(cx, place, |cx, chart| {
                            chart.jump_to_time(cx, jump_ts);
                        });
                    }
                    self.fill_levels(cx);
                    changed = true;
                }
            } else if let Some(snapshot) = self.trading.snapshot.as_ref() {
                let sym = match self.panels.bottom_tab {
                    BottomTab::Positions => snapshot.positions.get(row).map(|p| p.symbol.clone()),
                    BottomTab::Orders => snapshot.orders.get(row).map(|o| o.symbol.clone()),
                    _ => None,
                };
                if let Some(sym) = sym {
                    self.pick_symbol(cx, sym);
                    changed = true;
                }
            }
        }
        changed
    }

    /// Handles bottom trading toolbar controls (account selector, refresh, history, sweeps).
    fn handle_bottom_controls(
        &mut self,
        cx: &mut Cx,
        actions: &Actions,
        bearer: &Option<String>,
    ) -> bool {
        let mut changed = false;
        if let Some(id) = self
            .ui
            .zt_menu(cx, ids!(bottom_mode.menu))
            .selected(actions)
        {
            self.ui.popover(cx, ids!(bottom_mode)).close(cx);
            self.choose_trade_account(cx, id);
            changed = true;
        }
        if self.ui.zt_button(cx, ids!(acc_refresh)).clicked(actions) {
            self.trading.refresh(cx, bearer.clone());
        }
        if self.handle_history_filter(cx, actions) {
            changed = true;
        }
        if self
            .ui
            .zt_button(cx, ids!(bottom_show_history))
            .clicked(actions)
        {
            let place = self.place(cx);
            if let Some(pos) = self
                .desk
                .history_on_chart_panes
                .iter()
                .position(|&p| p == place)
            {
                self.desk.history_on_chart_panes.remove(pos);
            } else {
                self.desk.history_on_chart_panes.push(place);
                self.desk.focused_journal_marker = None;
            }
            self.fill_levels(cx);
            changed = true;
        }
        if let Some(id) = self
            .ui
            .zt_menu(cx, ids!(bottom_sweep.menu))
            .selected(actions)
        {
            self.ui.popover(cx, ids!(bottom_sweep)).close(cx);
            let sweep = Sweep::EVERY.into_iter().find(|one| sweep_id(*one) == id);
            if let Some(sweep) = sweep.filter(|one| !self.trading.sweep_tickets(*one).is_empty()) {
                if self.desk.one_click {
                    self.trading.sweep(cx, sweep, bearer.clone());
                    self.desk.sweeping = None;
                } else {
                    self.desk.sweeping = Some(sweep);
                }
            }
            changed = true;
        }
        if self.ui.zt_button(cx, ids!(bottom_fast)).clicked(actions) {
            self.press_fast_note(cx, bearer.clone());
            changed = true;
        }
        if self
            .ui
            .zt_button(cx, ids!(bottom_close_all))
            .clicked(actions)
        {
            if let Some(sweep) = self.desk.sweeping.take() {
                self.trading.sweep(cx, sweep, bearer.clone());
            }
            changed = true;
        }
        changed
    }

    /// Handles risk disclosure and order review confirmation dialogs.
    fn handle_trade_dialogs(
        &mut self,
        cx: &mut Cx,
        actions: &Actions,
        bearer: &Option<String>,
    ) -> bool {
        let mut changed = false;
        if let Some(accepted) = self.ui.risk_dialog(cx, ids!(trade_risk)).answered(actions) {
            if let Some(key) = self.trading.answer_risk(cx, accepted, bearer.clone()) {
                self.remember_risk(cx, &key);
            }
            if !accepted {
                let text = self.locale.text(Message::RiskDeclined);
                self.notify(cx, text);
            }
            changed = true;
        }
        if self
            .ui
            .review_dialog(cx, ids!(trade_review))
            .confirmed(actions)
        {
            if let Some((ticket, order)) = self.desk.ending.take() {
                match order {
                    true => self.trading.cancel(cx, ticket, bearer.clone()),
                    false => self.trading.close(cx, ticket, None, bearer.clone()),
                }
                changed = true;
            } else if let Some(orders) = self.desk.reviewing.take() {
                let quote = self.quote(cx).0;
                match orders.as_slice() {
                    [one] => self.trading.place(cx, one, quote, bearer.clone()),
                    all => self.trading.place_all(cx, all, quote, bearer.clone()),
                }
                changed = true;
            }
        }
        changed
    }

    /// Handles actions emitted by the trade form modal.
    fn handle_trade_form(&mut self, cx: &mut Cx, actions: &Actions) -> bool {
        let mut changed = false;
        let form = self.ui.form_dialog(cx, ids!(trade_form));
        for action in form.actions(actions) {
            self.handle_form(cx, action);
            changed = true;
        }
        changed
    }

    /// A button of a row of the bottom panel's table.
    fn press_row(&mut self, cx: &mut Cx, row: usize, at: usize) {
        let bearer = self.auth.bearer();
        let snapshot = self.trading.snapshot.clone().unwrap_or_default();
        let digits = self.quote(cx).1;
        let locale = self.locale;
        let text = |message| locale.text(message);
        match self.panels.bottom_tab {
            BottomTab::Positions => {
                let Some(one) = snapshot.positions.get(row) else {
                    return;
                };
                match at {
                    0 => {
                        self.desk.editing = Some(Editing::Position(one.ticket));
                        let form = Form {
                            title: text(Message::TradeModify),
                            hint: &format!("{} · {:.2}", short_name(&one.symbol), one.quantity),
                            fields: vec![
                                (text(Message::TradeStopLoss), value(one.stop_loss, digits)),
                                (
                                    text(Message::TradeTakeProfit),
                                    value(one.take_profit, digits),
                                ),
                            ],
                            extra: None,
                            secret: false,
                            slider: None,
                            targets: Some(TargetsConfig {
                                existing: one
                                    .partial_take_profits
                                    .iter()
                                    .map(|t| (t.price, t.quantity))
                                    .collect(),
                                total_lots: one.quantity,
                                digits,
                            }),
                        };
                        let dialog = self.ui.form_dialog(cx, ids!(trade_form));
                        dialog.open(cx, form, locale);
                    }
                    1 => {
                        let prices = [None, Some(one.entry), one.take_profit];
                        self.trading.modify(cx, one.ticket, false, prices, bearer);
                    }
                    2 => {
                        self.open_partial_close(cx, one.ticket, &one.symbol, one.quantity);
                    }
                    _ => self.trading.close(cx, one.ticket, None, bearer),
                }
            }
            BottomTab::Orders => {
                let Some(one) = snapshot.orders.get(row) else {
                    return;
                };
                if at == 0 {
                    self.desk.editing = Some(Editing::Order(one.ticket));
                    let form = Form {
                        title: text(Message::TradeModify),
                        hint: &format!(
                            "{} · {} · {:.2}",
                            short_name(&one.symbol),
                            one.kind,
                            one.quantity
                        ),
                        fields: vec![
                            (text(Message::TradePrice), value(Some(one.price), digits)),
                            (text(Message::TradeStopLoss), value(one.stop_loss, digits)),
                            (
                                text(Message::TradeTakeProfit),
                                value(one.take_profit, digits),
                            ),
                        ],
                        extra: None,
                        secret: false,
                        slider: None,
                        targets: Some(TargetsConfig {
                            existing: one
                                .partial_take_profits
                                .iter()
                                .map(|t| (t.price, t.quantity))
                                .collect(),
                            total_lots: one.quantity,
                            digits,
                        }),
                    };
                    self.ui
                        .form_dialog(cx, ids!(trade_form))
                        .open(cx, form, locale);
                } else {
                    self.trading.cancel(cx, one.ticket, bearer);
                }
            }
            BottomTab::History => {
                if let Some(deal) = self.shown_history().get(row).map(|one| (*one).clone()) {
                    self.trading.add_journal(cx, &deal, bearer);
                    self.notify_ok(cx, text(Message::JournalAdded));
                }
            }
            BottomTab::Journal => {
                if let Some(note) = self.trading.journal.get(row).cloned() {
                    if at == 0 {
                        let digits = self
                            .instrument(&note.symbol)
                            .and_then(|i| i.digits)
                            .map_or(2, usize::from);
                        let hint = format!(
                            "{} · {} · {} → {} · {}",
                            short_name(&note.symbol),
                            note.side,
                            price(note.entry, digits),
                            price(note.exit, digits),
                            money_signed(note.profit),
                        );
                        let title = match locale {
                            Locale::Vi => "Ghi chép nhật ký lệnh",
                            Locale::En => "Edit journal note",
                        };
                        let f_notes = text(Message::Notes);
                        let f_emotion = match locale {
                            Locale::Vi => "Cảm xúc (Calm / Confident / FOMO…)",
                            Locale::En => "Emotion (Calm / Confident / FOMO…)",
                        };
                        let f_tags = match locale {
                            Locale::Vi => "Thẻ (cách nhau bởi dấu phẩy)",
                            Locale::En => "Tags (comma-separated)",
                        };
                        self.desk.editing = Some(Editing::JournalEdit(note.id.clone()));
                        let form = Form {
                            title,
                            hint: &hint,
                            fields: vec![
                                (f_notes, note.notes.clone()),
                                (f_emotion, note.emotion.clone()),
                                (f_tags, note.tags.join(", ")),
                            ],
                            extra: None,
                            secret: false,
                            slider: None,
                            targets: None,
                        };
                        self.ui
                            .form_dialog(cx, ids!(trade_form))
                            .open(cx, form, locale);
                    } else {
                        self.trading.delete_journal(cx, &note.id, bearer);
                    }
                }
            }
            _ => {}
        }
    }

    pub(in crate::app) fn open_symbol_match(&mut self, cx: &mut Cx, bearer: Option<String>) {
        // If a personal Connector MT5 is selected, open the 2-column Symbol Matching view
        // right inside Accounts & MT5 (matching the old app's TradeRouteMap).
        if let Some(cid) = self
            .trading
            .target_instance
            .as_deref()
            .and_then(|id| id.strip_prefix("conn:"))
            .map(str::to_string)
        {
            self.desk.mapping_connector = Some(cid);
            let sym = self.market.symbol(self.place(cx)).to_string();
            self.trading
                .suggest_symbol_mapping(cx, &sym, bearer.clone());
            self.connections.open(cx, bearer);
            self.refresh_connections(cx);
            use crate::features::connections::ConnectionsDialogWidgetRefExt;
            self.ui.connections_dialog(cx, ids!(connections)).open(cx);
            return;
        }
        let place = self.place(cx);
        let data_sym = self.market.symbol(place).to_string();
        self.trading.suggest_symbol_mapping(cx, &data_sym, bearer);
        let locale = self.locale;
        let route = self.trading.symbol_route.clone();
        let current = route
            .as_ref()
            .filter(|r| !r.trade_symbol.is_empty())
            .map(|r| r.trade_symbol.clone())
            .unwrap_or_else(|| short_name(&data_sym).to_string());
        let cands = route
            .as_ref()
            .filter(|r| !r.candidates.is_empty())
            .map(|r| format!(" · {}", r.candidates.join(", ")))
            .unwrap_or_default();
        let title = match locale {
            Locale::Vi => "Khớp mã giao dịch",
            Locale::En => "Match trade symbol",
        };
        let field_lbl = match locale {
            Locale::Vi => "Mã trên MT5",
            Locale::En => "MT5 trade symbol",
        };
        let hint = format!("{} →{cands}", short_name(&data_sym));
        self.desk.editing = Some(Editing::SymbolMatch);
        let form = Form {
            title,
            hint: &hint,
            fields: vec![(field_lbl, current)],
            extra: None,
            secret: false,
            slider: None,
            targets: None,
        };
        self.ui
            .form_dialog(cx, ids!(trade_form))
            .open(cx, form, locale);
    }

    pub(super) fn open_partial_close(
        &mut self,
        cx: &mut Cx,
        ticket: i64,
        symbol: &str,
        quantity: f64,
    ) {
        let locale = self.locale;
        let text = |message| locale.text(message);
        let step = self
            .instrument(symbol)
            .and_then(Spec::of)
            .map_or(0.01, |s| s.lot_step)
            .max(0.01);
        let max_part = (quantity - step).max(step);
        let default_lots = half(quantity)
            .unwrap_or((quantity * 0.5 / step).round() * step)
            .clamp(step, max_part);
        let q25 = ((quantity * 0.25 / step).round() * step).clamp(step, max_part);
        let q50 = ((quantity * 0.50 / step).round() * step).clamp(step, max_part);
        let q75 = ((quantity * 0.75 / step).round() * step).clamp(step, max_part);
        let notches = vec![
            (step, format!("{step:.2}")),
            (q25, "25%".into()),
            (q50, "50%".into()),
            (q75, "75%".into()),
            (max_part, format!("{max_part:.2}")),
        ];
        self.desk.editing = Some(Editing::PartialClose(ticket));
        let hint = format!(
            "{} · {:.2} {}",
            short_name(symbol),
            quantity,
            text(Message::TradeLots).to_lowercase()
        );
        let form = Form {
            title: text(Message::TradeCloseHalf),
            hint: &hint,
            fields: vec![(text(Message::TradeLots), format!("{default_lots:.2}"))],
            extra: None,
            secret: false,
            slider: Some((notches, step, default_lots)),
            targets: None,
        };
        self.ui
            .form_dialog(cx, ids!(trade_form))
            .open(cx, form, locale);
    }

    fn handle_form(&mut self, cx: &mut Cx, action: FormAction) {
        let bearer = self.auth.bearer();
        match (self.desk.editing.clone(), action) {
            (Some(Editing::Position(ticket)), FormAction::Save([stop, target, _], targets)) => {
                let prices = [None, number(&stop), number(&target)];
                self.trading
                    .modify(cx, ticket, false, prices, bearer.clone());
                if let Some(rows) = targets {
                    let existing = self
                        .trading
                        .snapshot
                        .as_ref()
                        .and_then(|s| s.positions.iter().find(|p| p.ticket == ticket))
                        .map(|p| p.partial_take_profits.clone())
                        .unwrap_or_default();
                    let next: Vec<zt_core::trading::PartialTarget> = rows
                        .into_iter()
                        .enumerate()
                        .map(|(i, (price, quantity))| zt_core::trading::PartialTarget {
                            id: format!("tp-{}", i + 1),
                            price,
                            quantity,
                        })
                        .collect();
                    let same = existing.len() == next.len()
                        && existing.iter().zip(&next).all(|(a, b)| {
                            (a.price - b.price).abs() < 1e-9
                                && (a.quantity - b.quantity).abs() < 1e-9
                        });
                    if !same {
                        self.trading.set_partial_targets(cx, ticket, next, bearer);
                    }
                }
            }
            (Some(Editing::Order(ticket)), FormAction::Save([entry, stop, target], targets)) => {
                let prices = [number(&entry), number(&stop), number(&target)];
                self.trading
                    .modify(cx, ticket, true, prices, bearer.clone());
                if let Some(rows) = targets {
                    let existing = self
                        .trading
                        .snapshot
                        .as_ref()
                        .and_then(|s| s.orders.iter().find(|o| o.ticket == ticket))
                        .map(|o| o.partial_take_profits.clone())
                        .unwrap_or_default();
                    let next: Vec<zt_core::trading::PartialTarget> = rows
                        .into_iter()
                        .enumerate()
                        .map(|(i, (price, quantity))| zt_core::trading::PartialTarget {
                            id: format!("tp-{}", i + 1),
                            price,
                            quantity,
                        })
                        .collect();
                    let same = existing.len() == next.len()
                        && existing.iter().zip(&next).all(|(a, b)| {
                            (a.price - b.price).abs() < 1e-9
                                && (a.quantity - b.quantity).abs() < 1e-9
                        });
                    if !same {
                        self.trading.set_partial_targets(cx, ticket, next, bearer);
                    }
                }
            }
            (Some(Editing::PartialClose(ticket)), FormAction::Save([lots, _, _], _)) => {
                if let Some(part) = number(&lots) {
                    self.trading.close(cx, ticket, Some(part), bearer);
                }
            }
            (Some(Editing::JournalEdit(id)), FormAction::Save([notes, emotion, tags_raw], _)) => {
                let tags: Vec<String> = tags_raw
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                self.trading
                    .update_journal(cx, &id, &notes, &emotion, None, &tags, bearer);
            }
            (Some(Editing::SymbolMatch), FormAction::Save([trade_symbol, _, _], _)) => {
                let trade_symbol = trade_symbol.trim().to_string();
                if !trade_symbol.is_empty() {
                    let place = self.place(cx);
                    let data_symbol = self.market.symbol(place).to_string();
                    self.trading
                        .confirm_symbol_mapping(cx, &data_symbol, &trade_symbol, bearer);
                }
            }
            (Some(Editing::Telegram), action) => self.handle_telegram_form(cx, action),
            _ => {}
        }
    }
}
