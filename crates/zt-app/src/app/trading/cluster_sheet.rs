//! The bottom sheet that manages every order of one chart cluster together:
//! break-even for the cluster or the whole side (basket), and SL / TP at a typed price.
use crate::app::{App, ClusterSheetState};
use crate::features::chart::TradeLevel;
use crate::features::trading::slider::LotSliderWidgetRefExt;
use crate::i18n::Locale;
use makepad_widgets::*;
use zt_application::format::{money_signed, price};
use zt_core::trading::display::{be_as_target, weighted_entry};
use zt_ui::components::{Tone, ZtButtonWidgetRefExt, ZtInputWidgetRefExt, ZtLabelWidgetRefExt};

/// One position or pending order of the cluster, as the account shows it now.
#[derive(Clone, Debug)]
struct Leg {
    ticket: i64,
    order: bool,
    long: bool,
    symbol: String,
    quantity: f64,
    entry: f64,
    stop: Option<f64>,
    target: Option<f64>,
    profit: f64,
}

impl App {
    pub(in crate::app) fn open_cluster_sheet(&mut self, cx: &mut Cx, levels: Vec<TradeLevel>) {
        let mut tickets: Vec<(i64, bool)> = levels
            .iter()
            .filter(|l| !l.draft)
            .map(|l| (l.ticket, l.order))
            .collect();
        tickets.sort_unstable();
        tickets.dedup();
        if tickets.is_empty() {
            return;
        }
        self.desk.level_sheet = None;
        self.desk.cluster_armed = None;
        self.desk.cluster_sheet = Some(ClusterSheetState {
            tickets,
            price: None,
            close_lots: None,
        });
        self.ui
            .zt_input(cx, ids!(level_sheet.cs_price.input))
            .set_text(cx, "");
        self.refresh_cluster_sheet(cx);
    }

    fn cluster_legs(&self, sheet: &ClusterSheetState) -> Vec<Leg> {
        let Some(snapshot) = self.trading.snapshot.as_ref() else {
            return Vec::new();
        };
        let mut legs = Vec::new();
        for (ticket, order) in &sheet.tickets {
            if *order {
                if let Some(o) = snapshot.orders.iter().find(|o| o.ticket == *ticket) {
                    legs.push(Leg {
                        ticket: o.ticket,
                        order: true,
                        long: o.buy,
                        symbol: o.symbol.clone(),
                        quantity: o.quantity,
                        entry: o.price,
                        stop: o.stop_loss,
                        target: o.take_profit,
                        profit: 0.0,
                    });
                }
            } else if let Some(p) = snapshot.positions.iter().find(|p| p.ticket == *ticket) {
                legs.push(Leg {
                    ticket: p.ticket,
                    order: false,
                    long: p.long,
                    symbol: p.symbol.clone(),
                    quantity: p.quantity,
                    entry: p.entry,
                    stop: p.stop_loss,
                    target: p.take_profit,
                    profit: p.profit,
                });
            }
        }
        legs
    }

    /// Fills the sheet; closes it once none of its orders is left.
    pub(in crate::app) fn refresh_cluster_sheet(&mut self, cx: &mut Cx) {
        let Some(sheet) = self.desk.cluster_sheet.clone() else {
            self.ui
                .widget(cx, ids!(level_sheet.ls_cluster_row))
                .set_visible(cx, false);
            self.ui
                .widget(cx, ids!(level_sheet.ls_buttons))
                .set_visible(cx, true);
            return;
        };
        let legs = self.cluster_legs(&sheet);
        if legs.is_empty() {
            self.desk.cluster_sheet = None;
            self.show_sliding_panel(cx, 0, false);
            return;
        }
        self.show_sliding_panel(cx, 0, true);
        let vi = self.locale == Locale::Vi;
        let digits = self.quote(cx).1;
        let quote = self.quote(cx).0;
        let ui = self.ui.widget(cx, ids!(level_sheet));
        for (id, shown) in [
            (ids!(ls_buttons), false),
            (ids!(ls_draft_row), false),
            (ids!(ls_cut_row), false),
            (ids!(ls_cluster_row), true),
        ] {
            ui.widget(cx, id).set_visible(cx, shown);
        }
        let lots: f64 = legs.iter().map(|l| l.quantity).sum();
        let profit: f64 = legs.iter().filter(|l| !l.order).map(|l| l.profit).sum();
        let currency = self
            .trading
            .snapshot
            .as_ref()
            .map(|s| s.account.currency.clone())
            .unwrap_or_default();
        let sides: Vec<bool> = [true, false]
            .into_iter()
            .filter(|long| legs.iter().any(|l| l.long == *long))
            .collect();
        let side_word = match sides.as_slice() {
            [true] => "Buy ",
            [false] => "Sell ",
            _ => "",
        };
        let title = if vi {
            format!("{side_word}cụm ×{} · {lots:.2} lot", legs.len())
        } else {
            format!("{side_word}cluster ×{} · {lots:.2} lots", legs.len())
        };
        ui.zt_label(cx, ids!(ls_title)).set_text(cx, &title);
        let pnl = ui.zt_label(cx, ids!(cs_pnl));
        pnl.set_text(cx, &format!("{} {currency}", money_signed(profit)));
        pnl.set_tone(
            cx,
            if profit < 0.0 {
                Tone::Error
            } else {
                Tone::Positive
            },
        );
        let mut info = Vec::new();
        for long in [true, false] {
            let side = legs.iter().filter(|l| !l.order && l.long == long);
            if let Some(be) = weighted_entry(side.map(|l| (&l.quantity, &l.entry))) {
                let word = if long { "Buy" } else { "Sell" };
                let what = if vi {
                    "giá hoà vốn cụm"
                } else {
                    "cluster BE"
                };
                info.push(format!("{word} {what} {}", price(be, digits)));
            }
        }
        ui.zt_label(cx, ids!(cs_be_info))
            .set_text(cx, &info.join("  ·  "));
        let has_positions = legs.iter().any(|l| !l.order);
        let armed = self.desk.cluster_armed;
        let named = |kind: u8, base: &str| {
            if armed == Some(kind) {
                format!("{} · {base}", if vi { "Xác nhận" } else { "Confirm" })
            } else {
                base.to_string()
            }
        };
        // Like the cards of the right panel: BE each, cluster BE, basket BE.
        let be_tp = sides
            .first()
            .and_then(|long| {
                let side = legs.iter().filter(|l| !l.order && l.long == *long);
                weighted_entry(side.map(|l| (&l.quantity, &l.entry)))
                    .map(|be| be_as_target(*long, be, quote))
            })
            .unwrap_or(false);
        for (id, kind, base) in [
            (
                ids!(cs_be_each),
                3,
                if vi { "BE từng lệnh" } else { "BE each" },
            ),
            (
                ids!(cs_be),
                0,
                match (vi, be_tp) {
                    (true, true) => "TP về BE cụm",
                    (true, false) => "BE cụm",
                    (false, true) => "TP at cluster BE",
                    (false, false) => "Cluster BE",
                },
            ),
            (ids!(cs_basket), 1, "Basket BE"),
        ] {
            let button = ui.zt_button(cx, id);
            button.set_text(cx, &named(kind, base));
            button.update(cx, |b| b.enabled = has_positions);
        }
        ui.zt_button(cx, ids!(cs_sl))
            .set_text(cx, &named(4, if vi { "Đặt SL" } else { "Set SL" }));
        ui.zt_button(cx, ids!(cs_tp))
            .set_text(cx, &named(5, if vi { "Đặt TP" } else { "Set TP" }));
        // Partial close across the cluster's positions, as the right panel's card does.
        let open_lots: f64 = legs.iter().filter(|l| !l.order).map(|l| l.quantity).sum();
        let max_q = open_lots.max(0.01);
        let step = |share: f64| ((max_q * share * 100.0).round() / 100.0).max(0.01);
        let chosen = sheet
            .close_lots
            .filter(|v| *v <= max_q + 1e-9)
            .unwrap_or_else(|| step(0.5));
        let notches = vec![
            (step(0.25), "25%".to_string()),
            (step(0.5), "50%".to_string()),
            (step(0.75), "75%".to_string()),
            (max_q, "100%".to_string()),
        ];
        ui.lot_slider(cx, ids!(cs_slider))
            .set_config(cx, notches, 0.01, chosen);
        let part = ui.zt_button(cx, ids!(cs_close_part));
        part.set_text(
            cx,
            &named(
                6,
                &if vi {
                    format!("Đóng {chosen:.2}")
                } else {
                    format!("Close {chosen:.2}")
                },
            ),
        );
        part.update(cx, |b| b.enabled = has_positions);
        let all = ui.zt_button(cx, ids!(cs_close_all));
        all.set_text(
            cx,
            &named(
                7,
                if vi {
                    "Đóng cả cụm"
                } else {
                    "Close cluster"
                },
            ),
        );
        all.update(cx, |b| b.enabled = has_positions);
        let hint = if self.desk.one_click {
            String::new()
        } else if vi {
            "1-click đang tắt: mỗi nút cần bấm hai lần".into()
        } else {
            "One-click is off: each button needs a second press".into()
        };
        let note = ui.zt_label(cx, ids!(cs_note));
        note.set_text(cx, &hint);
        note.set_tone(cx, Tone::Muted);
        self.fill_levels(cx);
    }

    /// Buttons of the cluster sheet; `true` when it handled something.
    pub(in crate::app) fn handle_cluster_sheet(&mut self, cx: &mut Cx, actions: &Actions) -> bool {
        let Some(mut sheet) = self.desk.cluster_sheet.clone() else {
            return false;
        };
        let ui = self.ui.widget(cx, ids!(level_sheet));
        if ui.zt_button(cx, ids!(ls_close)).clicked(actions) {
            self.desk.cluster_sheet = None;
            self.refresh_cluster_sheet(cx);
            self.show_sliding_panel(cx, 0, false);
            self.fill_levels(cx);
            return true;
        }
        let input = ui.zt_input(cx, ids!(cs_price.input));
        let uid = input.widget_uid();
        for action in actions.filter_widget_actions_cast::<text_input::TextInputAction>(uid) {
            if let text_input::TextInputAction::Changed(text)
            | text_input::TextInputAction::Returned(text, ..) = action
            {
                sheet.price = text
                    .trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite() && *v > 0.0);
            }
        }
        self.desk.cluster_sheet = Some(sheet.clone());
        let legs = self.cluster_legs(&sheet);
        let bearer = self.auth.bearer();
        let quote = self.quote(cx).0;
        if let Some(v) = ui.lot_slider(cx, ids!(cs_slider)).changed(actions) {
            sheet.close_lots = Some((v * 100.0).round() / 100.0);
            self.desk.cluster_sheet = Some(sheet);
            if matches!(self.desk.cluster_armed, Some(6)) {
                self.desk.cluster_armed = None;
            }
            self.refresh_cluster_sheet(cx);
            return true;
        }
        let pressed = [
            (0u8, ids!(cs_be)),
            (1, ids!(cs_basket)),
            (3, ids!(cs_be_each)),
            (4, ids!(cs_sl)),
            (5, ids!(cs_tp)),
            (6, ids!(cs_close_part)),
            (7, ids!(cs_close_all)),
        ]
        .into_iter()
        .find(|(_, id)| ui.zt_button(cx, *id).clicked(actions))
        .map(|(kind, _)| kind);
        let Some(kind) = pressed else {
            return false;
        };
        if matches!(kind, 4 | 5) && sheet.price.is_none() {
            let note = ui.zt_label(cx, ids!(cs_note));
            let words = if self.locale == Locale::Vi {
                "Nhập giá trước"
            } else {
                "Type a price first"
            };
            note.set_text(cx, words);
            note.set_tone(cx, Tone::Error);
            return true;
        }
        // Without one-click, a second press confirms, as on the right panel's cards.
        if !self.desk.one_click && self.desk.cluster_armed != Some(kind) {
            self.desk.cluster_armed = Some(kind);
            self.refresh_cluster_sheet(cx);
            return true;
        }
        self.desk.cluster_armed = None;
        let positions: Vec<&Leg> = legs.iter().filter(|l| !l.order).collect();
        let mut changes = Vec::new();
        match kind {
            0 => {
                for long in [true, false] {
                    let side: Vec<&&Leg> = positions.iter().filter(|l| l.long == long).collect();
                    let Some(be) = weighted_entry(side.iter().map(|l| (&l.quantity, &l.entry)))
                    else {
                        continue;
                    };
                    let as_tp = be_as_target(long, be, quote);
                    for leg in side {
                        let prices = if as_tp {
                            [None, leg.stop, Some(be)]
                        } else {
                            [None, Some(be), leg.target]
                        };
                        changes.push((leg.ticket, false, prices));
                    }
                }
            }
            1 => {
                let all = self
                    .trading
                    .snapshot
                    .as_ref()
                    .map(|s| s.positions.clone())
                    .unwrap_or_default();
                let mut done: Vec<(String, bool)> = Vec::new();
                for leg in &positions {
                    let key = (leg.symbol.clone(), leg.long);
                    if done.contains(&key) {
                        continue;
                    }
                    done.push(key);
                    let side = all
                        .iter()
                        .filter(|p| p.symbol == leg.symbol && p.long == leg.long);
                    if let Some(be) = weighted_entry(side.map(|p| (&p.quantity, &p.entry))) {
                        let as_tp = be_as_target(leg.long, be, quote);
                        let symbol = leg.symbol.clone();
                        self.trading
                            .cluster_be(cx, &symbol, leg.long, be, as_tp, bearer.clone());
                    }
                }
            }
            // Each position past its entry gets its stop there.
            3 => {
                for leg in &positions {
                    let now = quote.map(|(bid, ask)| if leg.long { bid } else { ask });
                    let ahead = now.is_some_and(|px| {
                        (px - leg.entry) * if leg.long { 1.0 } else { -1.0 } > 0.0
                    });
                    if ahead {
                        changes.push((leg.ticket, false, [None, Some(leg.entry), leg.target]));
                    }
                }
            }
            4 | 5 => {
                let level = sheet.price.unwrap_or_default();
                for leg in &legs {
                    let entry = leg.order.then_some(leg.entry);
                    let prices = if kind == 4 {
                        [entry, Some(level), leg.target]
                    } else {
                        [entry, leg.stop, Some(level)]
                    };
                    changes.push((leg.ticket, leg.order, prices));
                }
            }
            6 | 7 => {
                let mut left = (kind == 6).then_some(sheet.close_lots.unwrap_or(0.0));
                let mut closes = Vec::new();
                for leg in &positions {
                    match left {
                        None => closes.push((leg.ticket, None)),
                        Some(rest) if rest <= 1e-9 => break,
                        Some(rest) if rest + 1e-9 >= leg.quantity => {
                            closes.push((leg.ticket, None));
                            left = Some(rest - leg.quantity);
                        }
                        Some(rest) => {
                            closes.push((leg.ticket, Some((rest * 100.0).round() / 100.0)));
                            left = Some(0.0);
                        }
                    }
                }
                self.trading.close_many(cx, closes, bearer.clone());
            }
            _ => {}
        }
        if !changes.is_empty() {
            self.trading.modify_many(cx, changes, bearer);
        }
        self.refresh_cluster_sheet(cx);
        true
    }
}
