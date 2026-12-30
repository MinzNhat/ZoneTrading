//! Handling chart trade level drags, taps, drafts, and quick-edit actions.

use crate::app::trading::Editing;
use crate::app::{App, LevelSheetState};
use crate::features::{
    chart::{LevelField, LevelMove},
    trading::form::{Form, FormDialogWidgetRefExt, TargetsConfig},
};
use crate::i18n::Message;
use makepad_widgets::*;
use zt_application::format::*;
use zt_core::market::symbols::short_name;
use zt_core::trading::display::partial_targets;
use zt_core::trading::half;
use zt_core::trading::{Position, Snapshot};

impl App {
    /// A level dragged or tapped on a chart: taps open the MT5/Exness bottom quick-edit sheet,
    /// draft drags update the reference line only (never sent until confirmed).
    pub(in crate::app) fn move_level(&mut self, cx: &mut Cx, moved: LevelMove) {
        if moved.field == LevelField::Confirm {
            self.commit_level_draft(cx);
            return;
        }
        let Some(snapshot) = self.trading.snapshot.clone() else {
            return;
        };
        let bearer = self.auth.bearer();
        let ticket = moved.ticket;
        if moved.remove {
            self.remove_level(cx, &snapshot, &moved);
            return;
        }
        // The × on a line: at once with one-click trading, otherwise after a review.
        let ending =
            moved.price.is_none() && matches!(moved.field, LevelField::Entry | LevelField::Price);
        if ending && !self.desk.one_click {
            self.review_ending(cx, &snapshot, ticket, moved.order);
            return;
        }
        if moved.field == LevelField::Edit {
            self.open_level_edit_sheet(cx, &snapshot, &moved);
            return;
        }
        if moved.draft && !self.desk.one_click {
            self.update_level_draft(cx, &snapshot, &moved);
            return;
        }
        if moved.draft && self.desk.one_click {
            if let Some(sheet) = self.desk.level_sheet.as_mut() {
                sheet.draft = None;
            }
        }
        if moved.order {
            if self.move_order_level(cx, &snapshot, &moved, bearer) {
                return;
            }
        } else if self.move_position_level(cx, &snapshot, &moved, bearer) {
            return;
        }
        self.refresh_trading(cx);
    }

    /// Opens the bottom quick-edit sheet focused on the tapped level.
    fn open_level_edit_sheet(&mut self, cx: &mut Cx, snapshot: &Snapshot, moved: &LevelMove) {
        let ticket = moved.ticket;
        let qty = if moved.order {
            snapshot
                .orders
                .iter()
                .find(|o| o.ticket == ticket)
                .map(|o| o.quantity)
        } else {
            snapshot
                .positions
                .iter()
                .find(|p| p.ticket == ticket)
                .map(|p| p.quantity)
        };
        if let Some(qty) = qty {
            let keep_draft = self
                .desk
                .level_sheet
                .filter(|s| s.ticket == ticket && s.order == moved.order)
                .and_then(|s| s.draft);
            self.desk.cluster_sheet = None;
            // A tapped stop, target, trigger or partial opens the sheet on that level.
            let focused = match (moved.focus, moved.price) {
                (
                    Some(
                        field @ (LevelField::StopLoss
                        | LevelField::TakeProfit
                        | LevelField::BreakEven
                        | LevelField::PartialTp),
                    ),
                    Some(price),
                ) => {
                    let lots = (field == LevelField::PartialTp)
                        .then(|| {
                            let id = moved.partial_id.as_deref()?;
                            partial_targets(snapshot, ticket, moved.order)
                                .into_iter()
                                .find(|one| one.id == id)
                                .map(|one| one.quantity)
                        })
                        .flatten();
                    self.desk.level_draft_partial = moved.partial_id.clone();
                    Some((field, price, lots))
                }
                _ => None,
            };
            self.desk.level_sheet = Some(LevelSheetState {
                ticket,
                order: moved.order,
                close_lots: qty,
                draft: focused.or(keep_draft),
            });
            self.refresh_level_sheet(cx);
            self.fill_levels(cx);
        }
    }

    /// Updates the unconfirmed draft reference line while dragging with one-click disabled.
    fn update_level_draft(&mut self, cx: &mut Cx, snapshot: &Snapshot, moved: &LevelMove) {
        let ticket = moved.ticket;
        self.desk.level_draft_partial = moved.partial_id.clone();
        if let Some(price) = moved.price {
            let qty = if moved.order {
                snapshot
                    .orders
                    .iter()
                    .find(|o| o.ticket == ticket)
                    .map(|o| o.quantity)
            } else {
                snapshot
                    .positions
                    .iter()
                    .find(|p| p.ticket == ticket)
                    .map(|p| p.quantity)
            };
            if let Some(qty) = qty {
                let prev_lots = moved
                    .partial_id
                    .as_ref()
                    .and_then(|id| {
                        partial_targets(snapshot, ticket, moved.order)
                            .into_iter()
                            .find(|p| &p.id == id)
                            .map(|p| p.quantity)
                    })
                    .or_else(|| {
                        self.desk
                            .level_sheet
                            .filter(|s| s.ticket == ticket && s.order == moved.order)
                            .and_then(|s| s.draft)
                            .and_then(|(_, _, l)| l)
                    })
                    .or_else(|| {
                        (moved.field == LevelField::PartialTp).then(|| half(qty).unwrap_or(qty))
                    });
                let close_lots = self
                    .desk
                    .level_sheet
                    .filter(|s| s.ticket == ticket && s.order == moved.order)
                    .map_or(qty, |s| s.close_lots);
                self.desk.level_sheet = Some(LevelSheetState {
                    ticket,
                    order: moved.order,
                    close_lots,
                    draft: Some((moved.field, price, prev_lots)),
                });
                self.refresh_level_sheet(cx);
                self.fill_levels(cx);
            }
        }
    }

    /// Applies a chart level drag or click to a pending order; returns `true` if the order was not found.
    fn move_order_level(
        &mut self,
        cx: &mut Cx,
        snapshot: &Snapshot,
        moved: &LevelMove,
        bearer: Option<String>,
    ) -> bool {
        let ticket = moved.ticket;
        let set = |field, now: Option<f64>| {
            if moved.field == field {
                moved.price
            } else {
                now
            }
        };
        let Some(one) = snapshot.orders.iter().find(|one| one.ticket == ticket) else {
            return true;
        };
        match moved.field {
            LevelField::Price if moved.price.is_none() => {
                self.trading.cancel(cx, ticket, bearer);
            }
            LevelField::Edit => {
                let digits = self.quote(cx).1;
                let locale = self.locale;
                let text = |message| locale.text(message);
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
            }
            LevelField::BreakEven => {
                self.trading.set_be_trigger(cx, ticket, moved.price, bearer);
            }
            LevelField::PartialTp => {
                let mut targets = one.partial_take_profits.clone();
                if let Some(id) = moved.partial_id.as_deref() {
                    match moved.price {
                        Some(price) => {
                            if let Some(t) = targets.iter_mut().find(|t| t.id == id) {
                                t.price = price;
                            }
                        }
                        None => targets.retain(|t| t.id != id),
                    }
                    let entry = one.price;
                    targets.sort_by(|a, b| {
                        (a.price - entry).abs().total_cmp(&(b.price - entry).abs())
                    });
                    self.trading
                        .set_partial_targets(cx, ticket, targets, bearer);
                } else {
                    let allocated: f64 = targets.iter().map(|t| t.quantity).sum();
                    let remaining = (one.quantity - allocated).max(0.0);
                    if let Some(lots) = zt_core::trading::half(remaining) {
                        let clicked = moved.price.is_none();
                        let near = self
                            .level_step_px(cx, 44.0, 0.07)
                            .unwrap_or(one.price * 0.002);
                        let target_price = moved.price.unwrap_or_else(|| {
                            let sign = if one.buy { 1.0 } else { -1.0 };
                            let step = one
                                .take_profit
                                .map(|tp| (tp - one.price) * 0.5)
                                .filter(|step| step.abs() <= near * 1.8)
                                .unwrap_or(near * sign);
                            one.price + step
                        });
                        if clicked {
                            self.reveal_level(cx, target_price, one.price);
                        }
                        let next_num = (1..)
                            .find(|i| !targets.iter().any(|t| t.id == format!("tp-{i}")))
                            .unwrap();
                        targets.push(zt_core::trading::PartialTarget {
                            id: format!("tp-{next_num}"),
                            price: target_price,
                            quantity: lots,
                        });
                        let entry = one.price;
                        targets.sort_by(|a, b| {
                            (a.price - entry).abs().total_cmp(&(b.price - entry).abs())
                        });
                        self.trading
                            .set_partial_targets(cx, ticket, targets, bearer);
                    }
                }
            }
            _ => {
                let prices = [
                    set(LevelField::Price, Some(one.price)),
                    set(LevelField::StopLoss, one.stop_loss),
                    set(LevelField::TakeProfit, one.take_profit),
                ];
                self.trading.modify(cx, ticket, true, prices, bearer);
            }
        }
        false
    }

    /// Applies a chart level drag or click to an open position; returns `true` if the position was not found.
    fn move_position_level(
        &mut self,
        cx: &mut Cx,
        snapshot: &Snapshot,
        moved: &LevelMove,
        bearer: Option<String>,
    ) -> bool {
        let ticket = moved.ticket;
        let set = |field, now: Option<f64>| {
            if moved.field == field {
                moved.price
            } else {
                now
            }
        };
        let Some(one) = snapshot.positions.iter().find(|one| one.ticket == ticket) else {
            return true;
        };
        match moved.field {
            LevelField::Entry if moved.price.is_none() => {
                self.trading.close(cx, ticket, None, bearer);
            }
            LevelField::Edit => {
                let digits = self.quote(cx).1;
                let locale = self.locale;
                let text = |message| locale.text(message);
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
                self.ui
                    .form_dialog(cx, ids!(trade_form))
                    .open(cx, form, locale);
            }
            LevelField::BreakEven => self.move_position_be(cx, one, moved, bearer),
            LevelField::PartialTp => {
                self.move_position_partial_tp(cx, snapshot, one, moved, bearer);
            }
            _ => {
                let prices = [
                    None,
                    set(LevelField::StopLoss, one.stop_loss),
                    set(LevelField::TakeProfit, one.take_profit),
                ];
                self.trading.modify(cx, ticket, false, prices, bearer);
            }
        }
        false
    }

    /// Handles dragging or clicking the break-even level on an open position.
    fn move_position_be(
        &mut self,
        cx: &mut Cx,
        one: &Position,
        moved: &LevelMove,
        bearer: Option<String>,
    ) {
        let ticket = moved.ticket;
        if moved.price.is_some() {
            // Dragging BE target sets the break-even trigger price directly.
            self.trading.set_be_trigger(cx, ticket, moved.price, bearer);
        } else if one.break_even_trigger.is_some()
            && moved.partial_id.is_none()
            && (one.current - one.entry) * if one.long { 1.0 } else { -1.0 } <= 0.0
        {
            self.trading.set_be_trigger(cx, ticket, None, bearer);
        } else {
            // Quick BE button on Entry pill: if already in profit move SL to entry,
            // otherwise place a draggable BE trigger halfway toward TP (or +0.2%).
            let in_profit = (one.current - one.entry) * if one.long { 1.0 } else { -1.0 } > 0.0;
            if in_profit {
                let prices = [None, Some(one.entry), one.take_profit];
                self.trading.modify(cx, ticket, false, prices, bearer);
            } else {
                let sign = if one.long { 1.0 } else { -1.0 };
                let near = self
                    .level_step_px(cx, 36.0, 0.05)
                    .unwrap_or(one.entry * 0.0012);
                let step = one
                    .take_profit
                    .map(|tp| (tp - one.entry) * 0.5)
                    .filter(|step| step.abs() <= near * 1.8)
                    .unwrap_or(near * sign);
                let trigger = one.entry + step;
                self.trading
                    .set_be_trigger(cx, ticket, Some(trigger), bearer);
                self.reveal_level(cx, trigger, one.entry);
            }
        }
    }

    /// Handles dragging, removing, or adding a partial take-profit level on an open position.
    fn move_position_partial_tp(
        &mut self,
        cx: &mut Cx,
        snapshot: &Snapshot,
        one: &Position,
        moved: &LevelMove,
        bearer: Option<String>,
    ) {
        let ticket = moved.ticket;
        let mut targets = one.partial_take_profits.clone();
        if let Some(id) = moved.partial_id.as_deref() {
            match moved.price {
                Some(price) => {
                    if let Some(t) = targets.iter_mut().find(|t| t.id == id) {
                        t.price = price;
                    }
                }
                None => targets.retain(|t| t.id != id),
            }
            self.trading.set_partial_targets(
                cx,
                ticket,
                {
                    let entry = snapshot
                        .positions
                        .iter()
                        .find(|p| p.ticket == ticket)
                        .map(|p| p.entry)
                        .or_else(|| {
                            snapshot
                                .orders
                                .iter()
                                .find(|o| o.ticket == ticket)
                                .map(|o| o.price)
                        })
                        .unwrap_or(0.0);
                    targets.sort_by(|a, b| {
                        (a.price - entry).abs().total_cmp(&(b.price - entry).abs())
                    });
                    targets
                },
                bearer,
            );
        } else {
            // Dragged +TP handle from Entry pill: add new TP1/TP2 at dragged price.
            let allocated: f64 = targets.iter().map(|t| t.quantity).sum();
            let remaining = (one.quantity - allocated).max(0.0);
            if let Some(lots) = zt_core::trading::half(remaining) {
                let clicked = moved.price.is_none();
                let near = self
                    .level_step_px(cx, 44.0, 0.07)
                    .unwrap_or(one.entry * 0.002);
                let target_price = moved.price.unwrap_or_else(|| {
                    let sign = if one.long { 1.0 } else { -1.0 };
                    let step = one
                        .take_profit
                        .map(|tp| (tp - one.entry) * 0.5)
                        .filter(|step| step.abs() <= near * 1.8)
                        .unwrap_or(near * sign);
                    one.entry + step
                });
                if clicked {
                    self.reveal_level(cx, target_price, one.entry);
                }
                let next_num = (1..)
                    .find(|i| !targets.iter().any(|t| t.id == format!("tp-{i}")))
                    .unwrap();
                targets.push(zt_core::trading::PartialTarget {
                    id: format!("tp-{next_num}"),
                    price: target_price,
                    quantity: lots,
                });
                self.trading.set_partial_targets(
                    cx,
                    ticket,
                    {
                        let entry = snapshot
                            .positions
                            .iter()
                            .find(|p| p.ticket == ticket)
                            .map(|p| p.entry)
                            .or_else(|| {
                                snapshot
                                    .orders
                                    .iter()
                                    .find(|o| o.ticket == ticket)
                                    .map(|o| o.price)
                            })
                            .unwrap_or(0.0);
                        targets.sort_by(|a, b| {
                            (a.price - entry).abs().total_cmp(&(b.price - entry).abs())
                        });
                        targets
                    },
                    bearer,
                );
            }
        }
    }
}
