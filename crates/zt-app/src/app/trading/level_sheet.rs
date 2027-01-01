//! Interactive bottom trade-level modify sheet.
use crate::app::App;
use crate::features::{
    chart::{LevelField, LevelMove},
    trading::slider::LotSliderWidgetRefExt,
};
use crate::i18n::Locale;
use zt_core::market::symbols::short_name;
use zt_core::trading::half;
use zt_core::trading::order_planning::Spec;
use zt_ui::components::{ZtButtonWidgetRefExt, ZtInputWidgetRefExt, ZtLabelWidgetRefExt};

use super::*;
use zt_application::format::*;
use zt_core::trading::display::{partial_targets, trade_ids};

impl App {
    pub(super) fn handle_level_sheet(&mut self, cx: &mut Cx, actions: &Actions) -> bool {
        let Some(mut sheet) = self.desk.level_sheet else {
            return false;
        };
        let Some(snapshot) = self.trading.snapshot.clone() else {
            self.desk.level_sheet = None;
            return true;
        };
        let bearer = self.auth.bearer();
        let ui = self.ui.widget(cx, ids!(level_sheet));
        if ui.zt_button(cx, ids!(ls_close)).clicked(actions) {
            self.desk.level_sheet = None;
            self.fill_levels(cx);
            return true;
        }
        let pos = (!sheet.order)
            .then(|| snapshot.positions.iter().find(|p| p.ticket == sheet.ticket))
            .flatten();
        let ord = sheet
            .order
            .then(|| snapshot.orders.iter().find(|o| o.ticket == sheet.ticket))
            .flatten();
        let (entry, long, qty, cur_sl, cur_tp, cur_be) = if let Some(p) = pos {
            (
                p.entry,
                p.long,
                p.quantity,
                p.stop_loss,
                p.take_profit,
                p.break_even_trigger,
            )
        } else if let Some(o) = ord {
            (
                o.price,
                o.buy,
                o.quantity,
                o.stop_loss,
                o.take_profit,
                o.break_even_trigger,
            )
        } else {
            self.desk.level_sheet = None;
            return true;
        };
        let sign = if long { 1.0 } else { -1.0 };
        // A position that has moved since it opened: new levels start from where the price is
        // when that is past the entry, so a new target is not already reached (and filled at
        // once) and a new stop is not already crossed. An order starts from its own price.
        let market = pos.map(|p| p.current).filter(|price| *price > 0.0);
        let win_base = match market {
            Some(price) if (price - entry) * sign > 0.0 => price,
            _ => entry,
        };
        let loss_base = match market {
            Some(price) if (price - entry) * sign < 0.0 => price,
            _ => entry,
        };
        let digits = self.quote(cx).1 as i32;
        let round_px = |px: f64| {
            let unit = 10f64.powi(digits);
            (px * unit).round() / unit
        };
        // New levels start a short, reachable pixel step from entry so the user can grab
        // and drag them immediately without scrolling off-screen.
        let place = self.place(cx);
        let mut span = None;
        let mut per_px = None;
        self.with_chart(cx, place, |_, chart| {
            span = chart.price_span();
            per_px = chart.price_per_pixel();
        });
        let near_px = |px: f64, max_share: f64, fallback: f64| match (per_px, span) {
            (Some(pp), Some(s)) => (pp * px).min(s * max_share).max(10f64.powi(-digits)),
            (None, Some(s)) => (s * max_share).max(10f64.powi(-digits)),
            _ => (entry * fallback).max(10f64.powi(-digits)),
        };
        let mut changed = false;
        let added_level = [ids!(ls_sl), ids!(ls_tp), ids!(ls_be), ids!(ls_tp1)]
            .iter()
            .any(|id| ui.zt_button(cx, *id).clicked(actions));
        if added_level {
            self.desk.level_draft_partial = None;
        }
        if ui.zt_button(cx, ids!(ls_sl)).clicked(actions) {
            let init =
                cur_sl.unwrap_or_else(|| round_px(loss_base - sign * near_px(44.0, 0.07, 0.002)));
            sheet.draft = Some((LevelField::StopLoss, init, None));
            changed = true;
        } else if ui.zt_button(cx, ids!(ls_tp)).clicked(actions) {
            let init =
                cur_tp.unwrap_or_else(|| round_px(win_base + sign * near_px(56.0, 0.09, 0.003)));
            sheet.draft = Some((LevelField::TakeProfit, init, None));
            changed = true;
        } else if ui.zt_button(cx, ids!(ls_be)).clicked(actions) {
            let init =
                cur_be.unwrap_or_else(|| round_px(win_base + sign * near_px(36.0, 0.05, 0.0012)));
            sheet.draft = Some((LevelField::BreakEven, init, None));
            changed = true;
        } else if ui.zt_button(cx, ids!(ls_tp1)).clicked(actions) {
            let near = near_px(44.0, 0.07, 0.002);
            let step = match cur_tp {
                Some(tp) if (tp - win_base) * sign > 0.0 => {
                    let tp_dist = (tp - win_base).abs();
                    if tp_dist <= near * 1.8 {
                        tp_dist * 0.5
                    } else {
                        near.min(tp_dist * 0.5)
                    }
                }
                _ => near,
            };
            let init = round_px(win_base + sign * step);
            let allocated: f64 = partial_targets(&snapshot, sheet.ticket, sheet.order)
                .iter()
                .map(|t| t.quantity)
                .sum();
            let remaining = (qty - allocated).max(0.0);
            let default_lots = if remaining > 0.0 {
                half(remaining).unwrap_or(remaining)
            } else {
                half(qty).unwrap_or(qty)
            };
            sheet.draft = Some((LevelField::PartialTp, init, Some(default_lots)));
            changed = true;
        } else if !sheet.order && ui.zt_button(cx, ids!(ls_be_now)).clicked(actions) {
            let prices = [None, Some(entry), cur_tp];
            self.trading
                .modify(cx, sheet.ticket, false, prices, bearer.clone());
            sheet.draft = None;
            changed = true;
        } else if sheet.order && ui.zt_button(cx, ids!(ls_cancel_order)).clicked(actions) {
            self.trading.cancel(cx, sheet.ticket, bearer.clone());
            self.desk.level_sheet = None;
            self.fill_levels(cx);
            return true;
        }
        // Draft price / lots inputs & confirm/cancel/remove.
        if let Some((dfield, ref mut dprice, ref mut dlots)) = sheet.draft {
            let p_uid = ui.zt_input(cx, ids!(ls_draft_price.input)).widget_uid();
            for action in actions
                .filter_widget_actions_cast::<makepad_widgets::text_input::TextInputAction>(p_uid)
            {
                if let makepad_widgets::text_input::TextInputAction::Changed(text)
                | makepad_widgets::text_input::TextInputAction::Returned(text, ..) = action
                {
                    if let Ok(v) = text.trim().replace(',', ".").parse::<f64>() {
                        if v.is_finite() && v > 0.0 {
                            *dprice = v;
                            changed = true;
                        }
                    }
                }
            }
            if dfield == LevelField::PartialTp {
                let l_uid = ui.zt_input(cx, ids!(ls_draft_lots.input)).widget_uid();
                for action in actions
                    .filter_widget_actions_cast::<makepad_widgets::text_input::TextInputAction>(
                        l_uid,
                    )
                {
                    if let makepad_widgets::text_input::TextInputAction::Changed(text)
                    | makepad_widgets::text_input::TextInputAction::Returned(text, ..) = action
                    {
                        if let Ok(v) = text.trim().replace(',', ".").parse::<f64>() {
                            if v.is_finite() && v > 0.0 {
                                *dlots = Some(v.min(qty));
                                changed = true;
                            }
                        }
                    }
                }
            }
            if ui.zt_button(cx, ids!(ls_cancel)).clicked(actions) {
                sheet.draft = None;
                changed = true;
            } else if ui.zt_button(cx, ids!(ls_remove)).clicked(actions) {
                match dfield {
                    LevelField::StopLoss => {
                        let prices = [sheet.order.then_some(entry), None, cur_tp];
                        self.trading
                            .modify(cx, sheet.ticket, sheet.order, prices, bearer.clone());
                    }
                    LevelField::TakeProfit => {
                        let prices = [sheet.order.then_some(entry), cur_sl, None];
                        self.trading
                            .modify(cx, sheet.ticket, sheet.order, prices, bearer.clone());
                    }
                    LevelField::BreakEven => {
                        self.trading
                            .set_be_trigger(cx, sheet.ticket, None, bearer.clone());
                    }
                    LevelField::PartialTp => {
                        if let (Some(id), Some(snapshot)) = (
                            self.desk.level_draft_partial.take(),
                            self.trading.snapshot.as_ref(),
                        ) {
                            let mut targets = partial_targets(snapshot, sheet.ticket, sheet.order);
                            targets.retain(|one| one.id != id);
                            self.trading.set_partial_targets(
                                cx,
                                sheet.ticket,
                                targets,
                                bearer.clone(),
                            );
                        }
                    }
                    _ => {}
                }
                sheet.draft = None;
                changed = true;
            } else if ui.zt_button(cx, ids!(ls_confirm)).clicked(actions) {
                self.desk.level_sheet = Some(sheet);
                self.commit_level_draft(cx);
                sheet.draft = None;
                changed = true;
            }
        }
        // MT4-mobile / Exness fast partial/full close bar (slider + input + close).
        if !sheet.order {
            if let Some(v) = ui.lot_slider(cx, ids!(ls_slider)).changed(actions) {
                sheet.close_lots = ((v * 100.0).round() / 100.0).clamp(0.01, qty);
                changed = true;
            }
            let cut_uid = ui.zt_input(cx, ids!(ls_cut_lots.input)).widget_uid();
            for action in actions
                .filter_widget_actions_cast::<makepad_widgets::text_input::TextInputAction>(cut_uid)
            {
                if let makepad_widgets::text_input::TextInputAction::Changed(text)
                | makepad_widgets::text_input::TextInputAction::Returned(text, ..) = action
                {
                    if let Ok(v) = text.trim().replace(',', ".").parse::<f64>() {
                        if v.is_finite() && v > 0.0 {
                            sheet.close_lots = v.min(qty);
                            changed = true;
                        }
                    }
                }
            }
            if ui.zt_button(cx, ids!(ls_cut)).clicked(actions) {
                let lots = sheet.close_lots.min(qty);
                let close_qty = if (lots - qty).abs() < 1e-4 {
                    None
                } else {
                    Some(lots)
                };
                self.trading.close(cx, sheet.ticket, close_qty, bearer);
                if close_qty.is_none() {
                    self.desk.level_sheet = None;
                    self.fill_levels(cx);
                    return true;
                }
                changed = true;
            }
        }
        self.desk.level_sheet = Some(sheet);
        if changed {
            self.refresh_level_sheet(cx);
            self.fill_levels(cx);
            if added_level {
                if let Some((_, price, _)) = sheet.draft {
                    let place = self.place(cx);
                    let occluded = self
                        .ui
                        .widget(cx, ids!(level_sheet))
                        .area()
                        .rect(cx)
                        .size
                        .y
                        .max(245.0);
                    self.with_chart(cx, place, |cx, chart| {
                        chart.reveal_trade_price(cx, price, entry, occluded)
                    });
                }
            }
        }
        changed
    }

    /// A pixel-calibrated price step near entry, bounded by a share of the visible span.
    pub(super) fn level_step_px(&mut self, cx: &mut Cx, px: f64, max_share: f64) -> Option<f64> {
        let place = self.place(cx);
        let mut span = None;
        let mut per_px = None;
        self.with_chart(cx, place, |_, chart| {
            span = chart.price_span();
            per_px = chart.price_per_pixel();
        });
        match (per_px, span) {
            (Some(pp), Some(s)) => Some((pp * px).min(s * max_share)),
            (None, Some(s)) => Some(s * max_share),
            _ => None,
        }
    }

    /// Slides the chart so a new level and its entry are both in sight.
    pub(super) fn reveal_level(&mut self, cx: &mut Cx, price: f64, entry: f64) {
        let place = self.place(cx);
        self.with_chart(cx, place, |cx, chart| {
            chart.reveal_trade_price(cx, price, entry, 0.0)
        });
    }

    /// A press outside the modify sheet (and off every trade line) closes it,
    /// except while an active draft level is being placed so panning/scrolling the chart
    /// never discards the user's draft.
    pub(in crate::app) fn dismiss_level_sheet(&mut self, cx: &mut Cx, event: &Event) {
        if self.desk.level_sheet.is_none() && self.desk.cluster_sheet.is_none() {
            return;
        }
        if self
            .desk
            .level_sheet
            .is_some_and(|sheet| sheet.draft.is_some())
        {
            return;
        }
        let at = match event {
            Event::MouseDown(e) if e.button.is_primary() => e.abs,
            Event::TouchUpdate(e) => match e.touches.first() {
                Some(one)
                    if one.state == makepad_widgets::makepad_draw::event::TouchState::Start =>
                {
                    one.abs
                }
                _ => return,
            },
            _ => return,
        };
        let sheet = self.ui.widget(cx, ids!(level_sheet_row)).area().rect(cx);
        if sheet.contains(at) {
            return;
        }
        let mut on_line = false;
        for place in 0..self.charts(cx).len() {
            self.with_chart(cx, place, |_, chart| on_line |= chart.hits_level(at));
        }
        if on_line {
            return;
        }
        self.desk.level_sheet = None;
        self.desk.cluster_sheet = None;
        self.desk.level_draft_partial = None;
        self.refresh_level_sheet(cx);
        self.fill_levels(cx);
    }

    /// Takes one stop loss, take profit, break-even trigger or partial target away.
    pub(super) fn remove_level(
        &mut self,
        cx: &mut Cx,
        snapshot: &zt_core::trading::Snapshot,
        moved: &LevelMove,
    ) {
        let bearer = self.auth.bearer();
        let ticket = moved.ticket;
        let (entry, stop, target) = if moved.order {
            let Some(one) = snapshot.orders.iter().find(|one| one.ticket == ticket) else {
                return;
            };
            (Some(one.price), one.stop_loss, one.take_profit)
        } else {
            let Some(one) = snapshot.positions.iter().find(|one| one.ticket == ticket) else {
                return;
            };
            (None, one.stop_loss, one.take_profit)
        };
        match moved.field {
            LevelField::StopLoss => {
                self.trading
                    .modify(cx, ticket, moved.order, [entry, None, target], bearer);
            }
            LevelField::TakeProfit => {
                self.trading
                    .modify(cx, ticket, moved.order, [entry, stop, None], bearer);
            }
            LevelField::BreakEven => self.trading.set_be_trigger(cx, ticket, None, bearer),
            LevelField::PartialTp => {
                let Some(id) = moved.partial_id.as_deref() else {
                    return;
                };
                let mut targets = partial_targets(snapshot, ticket, moved.order);
                targets.retain(|one| one.id != id);
                self.trading
                    .set_partial_targets(cx, ticket, targets, bearer);
            }
            _ => return,
        }
        // A sheet open on the level just taken away forgets it.
        if let Some(sheet) = self.desk.level_sheet.as_mut() {
            let same = sheet.ticket == ticket
                && sheet.order == moved.order
                && sheet.draft.is_some_and(|(field, ..)| field == moved.field);
            if same {
                sheet.draft = None;
                self.desk.level_draft_partial = None;
            }
        }
        self.refresh_level_sheet(cx);
        self.fill_levels(cx);
    }

    pub(super) fn commit_level_draft(&mut self, cx: &mut Cx) {
        let Some(sheet) = self.desk.level_sheet else {
            return;
        };
        let Some((field, price, lots)) = sheet.draft else {
            return;
        };
        if field == LevelField::PartialTp {
            let snapshot = self.trading.snapshot.clone();
            let Some((mut targets, entry, qty)) = snapshot.as_ref().and_then(|s| {
                if sheet.order {
                    s.orders
                        .iter()
                        .find(|o| o.ticket == sheet.ticket)
                        .map(|o| (o.partial_take_profits.clone(), o.price, o.quantity))
                } else {
                    s.positions
                        .iter()
                        .find(|p| p.ticket == sheet.ticket)
                        .map(|p| (p.partial_take_profits.clone(), p.entry, p.quantity))
                }
            }) else {
                return;
            };
            let id = self.desk.level_draft_partial.clone().unwrap_or_else(|| {
                (1..)
                    .map(|i| format!("tp-{i}"))
                    .find(|id| !targets.iter().any(|p| &p.id == id))
                    .unwrap()
            });
            targets.retain(|t| t.id != id);
            targets.push(zt_core::trading::PartialTarget {
                id,
                price,
                quantity: lots.unwrap_or_else(|| half(qty).unwrap_or(qty)),
            });
            targets.sort_by(|a, b| (a.price - entry).abs().total_cmp(&(b.price - entry).abs()));
            self.trading
                .set_partial_targets(cx, sheet.ticket, targets, self.auth.bearer());
        } else {
            self.move_level(
                cx,
                LevelMove {
                    ticket: sheet.ticket,
                    order: sheet.order,
                    field,
                    partial_id: None,
                    price: Some(price),
                    draft: false,
                    focus: None,
                    remove: false,
                },
            );
        }
        if let Some(sheet) = self.desk.level_sheet.as_mut() {
            sheet.draft = None;
        }
        self.refresh_level_sheet(cx);
        self.fill_levels(cx);
    }

    pub(super) fn refresh_level_sheet(&mut self, cx: &mut Cx) {
        if self.desk.cluster_sheet.is_some() {
            self.refresh_cluster_sheet(cx);
            return;
        }
        self.refresh_cluster_sheet(cx);
        self.show_sliding_panel(cx, 0, self.desk.level_sheet.is_some());
        let ui = self.ui.widget(cx, ids!(level_sheet));
        let right_open = false;
        self.ui
            .widget(cx, ids!(ls_right_spacer))
            .set_visible(cx, right_open);
        let Some(sheet) = self.desk.level_sheet else {
            self.show_sliding_panel(cx, 0, false);
            return;
        };
        let digits = self.quote(cx).1;
        let place = self.place(cx);
        let active_sym = self.market.symbol(place).to_string();
        let spec = self.instrument(&active_sym).and_then(Spec::of);
        let Some(snapshot) = self.trading.snapshot.as_ref() else {
            self.show_sliding_panel(cx, 0, false);
            return;
        };
        let pos = (!sheet.order)
            .then(|| snapshot.positions.iter().find(|p| p.ticket == sheet.ticket))
            .flatten();
        let ord = sheet
            .order
            .then(|| snapshot.orders.iter().find(|o| o.ticket == sheet.ticket))
            .flatten();
        if pos.is_none() && ord.is_none() {
            self.desk.level_sheet = None;
            self.show_sliding_panel(cx, 0, false);
            return;
        }
        let currency = snapshot.account.currency.clone();
        let vi = self.locale == Locale::Vi;
        let look = zt_ui::tokens::Theme::current(cx).palette();
        let (title, cur_sl, cur_tp, cur_be, qty, entry, long) = if let Some(p) = pos {
            let side = if p.long { "BUY" } else { "SELL" };
            (
                format!(
                    "{side} {:.2} {} · {}",
                    p.quantity,
                    short_name(&p.symbol),
                    money_signed(p.profit)
                ),
                p.stop_loss,
                p.take_profit,
                p.break_even_trigger,
                p.quantity,
                p.entry,
                p.long,
            )
        } else {
            let o = ord.unwrap();
            let side = if o.buy { "BUY" } else { "SELL" };
            (
                format!(
                    "{side} {} {:.2} {} @ {}",
                    o.kind,
                    o.quantity,
                    short_name(&o.symbol),
                    price(o.price, digits)
                ),
                o.stop_loss,
                o.take_profit,
                o.break_even_trigger,
                o.quantity,
                o.price,
                o.buy,
            )
        };
        let display_ids = trade_ids(
            snapshot,
            &active_sym,
            self.trading.trade_symbol_for(&active_sym),
        );
        let display_id = display_ids
            .get(&(sheet.ticket, sheet.order))
            .copied()
            .unwrap_or(1);
        ui.zt_label(cx, ids!(ls_title))
            .set_text(cx, &format!("#{display_id} {title}"));
        // On a phone the buttons take two rows, so none of their labels is cut.
        let narrow = self.is_narrow(cx);
        if let Some(mut row) = ui.view(cx, ids!(ls_buttons)).borrow_mut() {
            row.layout.flow = if narrow { Flow::Down } else { Flow::right() };
        }
        ui.zt_button(cx, ids!(ls_sl))
            .set_text(cx, if cur_sl.is_some() { "SL ✓" } else { "+ SL" });
        ui.zt_button(cx, ids!(ls_tp))
            .set_text(cx, if cur_tp.is_some() { "TP ✓" } else { "+ TP" });
        ui.zt_button(cx, ids!(ls_be))
            .set_text(cx, if cur_be.is_some() { "BE ✓" } else { "+ BE" });
        ui.widget(cx, ids!(ls_tp1)).set_visible(cx, true);
        ui.zt_button(cx, ids!(ls_tp1))
            .set_text(cx, if vi { "+ Chốt phần" } else { "+ Partial" });
        ui.widget(cx, ids!(ls_be_now)).set_visible(cx, !sheet.order);
        ui.zt_button(cx, ids!(ls_be_now))
            .set_text(cx, if vi { "Dời BE ngay" } else { "BE now" });
        ui.widget(cx, ids!(ls_cancel_order))
            .set_visible(cx, sheet.order);
        ui.zt_button(cx, ids!(ls_cancel_order)).set_text(
            cx,
            if vi {
                "Hủy lệnh chờ"
            } else {
                "Cancel order"
            },
        );

        let has_draft = sheet.draft.is_some();
        ui.widget(cx, ids!(ls_draft_row)).set_visible(cx, has_draft);
        if let Some((dfield, dprice, dlots)) = sheet.draft {
            let name = match dfield {
                LevelField::StopLoss => "SL",
                LevelField::TakeProfit => "TP",
                LevelField::BreakEven => "BE",
                LevelField::PartialTp => "Partial TP",
                _ => "",
            };
            let existing = match dfield {
                LevelField::StopLoss => cur_sl.is_some(),
                LevelField::TakeProfit => cur_tp.is_some(),
                LevelField::BreakEven => cur_be.is_some(),
                LevelField::PartialTp => {
                    self.desk.level_draft_partial.as_deref().is_some_and(|id| {
                        partial_targets(snapshot, sheet.ticket, sheet.order)
                            .iter()
                            .any(|one| one.id == id)
                    })
                }
                _ => false,
            };
            let per_price = spec.map_or(0.0, |s| s.value_per_price * dlots.unwrap_or(qty));
            let sign = if long { 1.0 } else { -1.0 };
            let money_str = if per_price > 0.0
                && matches!(
                    dfield,
                    LevelField::StopLoss | LevelField::TakeProfit | LevelField::PartialTp
                ) {
                let money = (dprice - entry) * sign * per_price;
                format!(" ({} {currency})", money_signed(money))
            } else {
                String::new()
            };
            let lbl = format!("{name} {}{money_str}", price(dprice, digits));
            ui.zt_label(cx, ids!(ls_draft_label)).set_text(cx, &lbl);
            let p_in = ui.zt_input(cx, ids!(ls_draft_price.input));
            if !p_in.focused(cx) {
                p_in.set_text(cx, &price(dprice, digits));
            }
            let is_partial = dfield == LevelField::PartialTp;
            ui.widget(cx, ids!(ls_draft_lots))
                .set_visible(cx, is_partial);
            if is_partial {
                let l_in = ui.zt_input(cx, ids!(ls_draft_lots.input));
                if !l_in.focused(cx) {
                    l_in.set_text(cx, &format!("{:.2}", dlots.unwrap_or(qty * 0.5)));
                }
            }
            ui.widget(cx, ids!(ls_remove)).set_visible(cx, existing);
            ui.zt_button(cx, ids!(ls_remove))
                .set_text(cx, if vi { "Xóa" } else { "Remove" });
            ui.zt_button(cx, ids!(ls_cancel))
                .set_text(cx, if vi { "Hủy" } else { "Cancel" });
            ui.zt_button(cx, ids!(ls_confirm)).set_text(
                cx,
                &format!("{} {name}", if vi { "Xác nhận" } else { "Confirm" }),
            );
            let _ = (entry, long);
        }

        ui.widget(cx, ids!(ls_cut_row))
            .set_visible(cx, !sheet.order);
        if !sheet.order {
            let slider = ui.lot_slider(cx, ids!(ls_slider));
            let max_q = qty.max(0.01);
            let notches = vec![
                (0.01, "0.01".to_string()),
                (
                    ((max_q * 0.25 * 100.0).round() / 100.0).max(0.01),
                    "25%".to_string(),
                ),
                (
                    ((max_q * 0.50 * 100.0).round() / 100.0).max(0.01),
                    "50%".to_string(),
                ),
                (
                    ((max_q * 0.75 * 100.0).round() / 100.0).max(0.01),
                    "75%".to_string(),
                ),
                (max_q, format!("{max_q:.2}")),
            ];
            // A part closed elsewhere (a target, the chart) leaves less to close: the amount
            // follows the position down instead of offering more than it holds.
            let lots = sheet.close_lots.clamp(0.01, max_q);
            if (lots - sheet.close_lots).abs() > 1e-9 {
                if let Some(open) = self.desk.level_sheet.as_mut() {
                    open.close_lots = lots;
                }
            }
            slider.set_config(cx, notches, 0.01, lots);
            let c_in = ui.zt_input(cx, ids!(ls_cut_lots.input));
            if !c_in.focused(cx) {
                c_in.set_text(cx, &format!("{lots:.2}"));
            }
            let cut_btn = ui.zt_button(cx, ids!(ls_cut));
            let cut_lbl = if (lots - qty).abs() < 1e-4 {
                if vi {
                    "Đóng hết"
                } else {
                    "Close all"
                }
            } else if vi {
                "Cắt lệnh"
            } else {
                "Close part"
            };
            cut_btn.set_text(cx, cut_lbl);
            cut_btn.update(cx, |b| b.tint = Some(look.down));
        }
    }
}
