//! Projecting positions, orders, drafts, and history markers onto chart trade levels.

use crate::app::App;
use crate::features::chart::{LevelField, TradeLevel};
use makepad_widgets::*;
use zt_application::format::*;
use zt_core::market::symbols::short_name;
use zt_core::trading::display::trade_ids;
use zt_core::trading::order_planning::Spec;
use zt_core::trading::{Order, Position, Snapshot};

impl App {
    /// Every chart shows the positions and orders of its own symbol.
    pub(in crate::app) fn fill_levels(&mut self, cx: &mut Cx) {
        let look = zt_ui::tokens::Theme::current(cx).palette();
        let order_colour = zt_ui::tokens::rgb(0x3b82f6);
        let mut snapshot = self.trading.snapshot.clone();
        if let Some(snapshot) = snapshot.as_mut() {
            for p in &mut snapshot.positions {
                p.partial_take_profits.sort_by(|a, b| {
                    (a.price - p.entry)
                        .abs()
                        .total_cmp(&(b.price - p.entry).abs())
                });
            }
            for p in &mut snapshot.orders {
                p.partial_take_profits.sort_by(|a, b| {
                    (a.price - p.price)
                        .abs()
                        .total_cmp(&(b.price - p.price).abs())
                });
            }
        }
        let currency = snapshot
            .as_ref()
            .map_or(String::new(), |one| one.account.currency.clone());
        for place in 0..self.charts(cx).len() {
            let symbol = self.market.symbol(place).to_string();
            let spec = self.instrument(&symbol).and_then(Spec::of);
            let mut chart_quote = None;
            self.with_chart(cx, place, |_, chart| chart_quote = chart.quote().0);
            let mapped_mt5 = self.trading.trade_symbol_for(&symbol).map(str::to_string);
            let mine = |other: &str| {
                let a = short_name(other);
                let b = short_name(&symbol);
                other.eq_ignore_ascii_case(&symbol)
                    || a.eq_ignore_ascii_case(b)
                    || mapped_mt5.as_deref().is_some_and(|m| {
                        other.eq_ignore_ascii_case(m) || a.eq_ignore_ascii_case(short_name(m))
                    })
            };
            let mut levels = Vec::new();
            if let Some(snapshot) = snapshot.as_ref() {
                let display_ids = trade_ids(snapshot, &symbol, mapped_mt5.as_deref());
                for one in snapshot.positions.iter().filter(|one| mine(&one.symbol)) {
                    self.push_position_levels(
                        &mut levels,
                        one,
                        spec,
                        chart_quote,
                        &look,
                        order_colour,
                    );
                }
                for one in snapshot.orders.iter().filter(|one| mine(&one.symbol)) {
                    self.push_order_levels(&mut levels, one, spec, &look, order_colour);
                }
                self.push_draft_level(
                    &mut levels,
                    snapshot,
                    &symbol,
                    mapped_mt5.as_deref(),
                    spec,
                    &look,
                );
                for level in &mut levels {
                    if let Some(id) = display_ids.get(&(level.ticket, level.order)) {
                        level.title = format!("#{id} {}", level.title);
                    }
                }
            }
            let markers = self.collect_history_markers(place, &symbol, mapped_mt5.as_deref());
            let pair_currencies =
                crate::features::news::feed::calendar_currencies_for_symbol(&symbol);
            let pair_news: Vec<_> = if pair_currencies.is_empty() {
                Vec::new()
            } else {
                self.trading
                    .news
                    .iter()
                    .filter(|ev| {
                        pair_currencies
                            .iter()
                            .any(|cur| ev.country.eq_ignore_ascii_case(cur))
                    })
                    .cloned()
                    .collect()
            };
            self.with_chart(cx, place, |cx, chart| {
                chart.set_trade_levels(cx, levels.clone(), &currency);
                chart.set_history_markers(cx, markers);
                chart.set_news(cx, &pair_news);
            });
            // Auto-enable trade levels on all timeframes of a symbol as soon as it has an active
            // trade/order, unless the user already configured ShowTradeLevels globally or for
            // this symbol (canonical or legacy connector-prefixed).
            if !levels.is_empty() && !symbol.is_empty() {
                let scope = zt_application::chart_settings::Scope::symbol(&symbol);
                let legacy_scope = zt_application::chart_settings::Scope::Symbol(symbol.clone());
                let key = zt_application::chart_settings::Key::ShowTradeLevels;
                let settings = self.settings.settings();
                let already_set = settings
                    .own(&zt_application::chart_settings::Scope::General, key)
                    .is_some()
                    || settings.own(&scope, key).is_some()
                    || (legacy_scope != scope && settings.own(&legacy_scope, key).is_some());
                if !already_set {
                    self.settings.edit(
                        cx,
                        vec![zt_application::chart_settings::Change {
                            scope,
                            key,
                            value: Some(serde_json::json!(true)),
                        }],
                    );
                    self.refresh_settings(cx);
                }
            }
        }
    }

    /// Pushes entry, SL, TP, BE, and partial TP chart levels for one open position.
    fn push_position_levels(
        &self,
        levels: &mut Vec<TradeLevel>,
        one: &Position,
        spec: Option<Spec>,
        chart_quote: Option<(f64, f64)>,
        look: &zt_ui::tokens::Palette,
        order_colour: [f32; 4],
    ) {
        let per_price = spec.map_or(0.0, |spec| spec.value_per_price * one.quantity);
        let live_pnl = match (chart_quote, per_price > 0.0) {
            (Some((bid, ask)), true) if bid > 0.0 && ask > 0.0 => {
                let px = if one.long { bid } else { ask };
                let sign = if one.long { 1.0 } else { -1.0 };
                (px - one.entry) * sign * per_price
            }
            _ => one.profit,
        };
        let side = if one.long { "BUY" } else { "SELL" };
        let base = TradeLevel {
            ticket: one.ticket,
            order: false,
            field: LevelField::Entry,
            partial_id: None,
            price: one.entry,
            long: one.long,
            entry: one.entry,
            per_price,
            has_sl: one.stop_loss.is_some(),
            has_tp: one.take_profit.is_some(),
            draft: false,
            colour: if one.long { look.up } else { look.down },
            title: format!("{side} {:.2} · {}", one.quantity, money_signed(live_pnl)),
        };
        let at = |price: f64| {
            let sign = if one.long { 1.0 } else { -1.0 };
            money_signed((price - one.entry) * sign * per_price)
        };
        if let Some(stop) = one.stop_loss {
            let title = if per_price > 0.0 {
                format!("SL · {}", at(stop))
            } else {
                "SL".into()
            };
            levels.push(TradeLevel {
                field: LevelField::StopLoss,
                price: stop,
                colour: look.down,
                title,
                ..base.clone()
            });
        }
        let allocated_partial_lots: f64 = one
            .partial_take_profits
            .iter()
            .filter(|t| t.quantity > 0.0)
            .map(|t| t.quantity)
            .sum();
        let remaining_tp_lots = (one.quantity - allocated_partial_lots).max(0.0);
        let tp_per_price = spec.map_or(0.0, |spec| spec.value_per_price * remaining_tp_lots);
        if let Some(target) = one.take_profit {
            let sign = if one.long { 1.0 } else { -1.0 };
            let title = if tp_per_price > 0.0 {
                let money = (target - one.entry) * sign * tp_per_price;
                if allocated_partial_lots > 0.0 {
                    format!("TP ({:.2}) · {}", remaining_tp_lots, money_signed(money))
                } else {
                    format!("TP · {}", money_signed(money))
                }
            } else if allocated_partial_lots > 0.0 {
                format!("TP ({:.2})", remaining_tp_lots)
            } else {
                "TP".into()
            };
            levels.push(TradeLevel {
                field: LevelField::TakeProfit,
                price: target,
                per_price: tp_per_price,
                colour: look.up,
                title,
                ..base.clone()
            });
        }
        if let Some(trigger) = one.break_even_trigger {
            levels.push(TradeLevel {
                field: LevelField::BreakEven,
                price: trigger,
                colour: order_colour,
                title: "BE".into(),
                ..base.clone()
            });
        }
        for (idx, partial) in one
            .partial_take_profits
            .iter()
            .filter(|t| t.quantity > 0.0)
            .enumerate()
        {
            let part_per_price = spec.map_or(0.0, |spec| spec.value_per_price * partial.quantity);
            let label_no = idx + 1;
            let title = if part_per_price > 0.0 {
                let sign = if one.long { 1.0 } else { -1.0 };
                let money = (partial.price - one.entry) * sign * part_per_price;
                format!(
                    "TP{label_no} {} · {}",
                    partial.quantity,
                    money_signed(money)
                )
            } else {
                format!("TP{label_no} {}", partial.quantity)
            };
            levels.push(TradeLevel {
                field: LevelField::PartialTp,
                partial_id: Some(partial.id.clone()),
                price: partial.price,
                per_price: part_per_price,
                colour: look.up,
                title,
                ..base.clone()
            });
        }
        levels.push(base);
    }

    /// Pushes entry, SL, TP, BE, and partial TP chart levels for one pending order.
    fn push_order_levels(
        &self,
        levels: &mut Vec<TradeLevel>,
        one: &Order,
        spec: Option<Spec>,
        look: &zt_ui::tokens::Palette,
        order_colour: [f32; 4],
    ) {
        let per_price = spec.map_or(0.0, |spec| spec.value_per_price * one.quantity);
        let side = if one.buy { "BUY" } else { "SELL" };
        let base = TradeLevel {
            ticket: one.ticket,
            order: true,
            field: LevelField::Price,
            partial_id: None,
            price: one.price,
            long: one.buy,
            entry: one.price,
            per_price,
            has_sl: one.stop_loss.is_some(),
            has_tp: one.take_profit.is_some(),
            draft: false,
            colour: order_colour,
            title: format!("{side} {} {:.2}", one.kind, one.quantity),
        };
        if let Some(stop) = one.stop_loss {
            levels.push(TradeLevel {
                field: LevelField::StopLoss,
                price: stop,
                colour: look.down,
                title: "SL".into(),
                ..base.clone()
            });
        }
        let allocated_partial_lots: f64 = one
            .partial_take_profits
            .iter()
            .filter(|t| t.quantity > 0.0)
            .map(|t| t.quantity)
            .sum();
        let remaining_tp_lots = (one.quantity - allocated_partial_lots).max(0.0);
        if let Some(target) = one.take_profit {
            let tp_title = if allocated_partial_lots > 0.0 {
                format!("TP {:.2}", remaining_tp_lots)
            } else {
                "TP".into()
            };
            let tp_per_price = spec.map_or(0.0, |spec| {
                spec.value_per_price
                    * if allocated_partial_lots > 0.0 {
                        remaining_tp_lots
                    } else {
                        one.quantity
                    }
            });
            levels.push(TradeLevel {
                field: LevelField::TakeProfit,
                price: target,
                per_price: tp_per_price,
                colour: look.up,
                title: tp_title,
                ..base.clone()
            });
        }
        if let Some(trigger) = one.break_even_trigger {
            levels.push(TradeLevel {
                field: LevelField::BreakEven,
                price: trigger,
                colour: order_colour,
                title: "BE".into(),
                ..base.clone()
            });
        }
        for (idx, partial) in one
            .partial_take_profits
            .iter()
            .filter(|t| t.quantity > 0.0)
            .enumerate()
        {
            let part_per_price = spec.map_or(0.0, |spec| spec.value_per_price * partial.quantity);
            levels.push(TradeLevel {
                field: LevelField::PartialTp,
                partial_id: Some(partial.id.clone()),
                price: partial.price,
                per_price: part_per_price,
                colour: look.up,
                title: format!("TP{} {:.2}", idx + 1, partial.quantity),
                ..base.clone()
            });
        }
        levels.push(base);
    }

    /// Pushes the unconfirmed draft reference line for the active bottom quick-edit sheet.
    fn push_draft_level(
        &self,
        levels: &mut Vec<TradeLevel>,
        snapshot: &Snapshot,
        symbol: &str,
        mapped_mt5: Option<&str>,
        spec: Option<Spec>,
        look: &zt_ui::tokens::Palette,
    ) {
        let order_colour = zt_ui::tokens::rgb(0x3b82f6);
        let mine = |other: &str| {
            let a = short_name(other);
            let b = short_name(symbol);
            other.eq_ignore_ascii_case(symbol)
                || a.eq_ignore_ascii_case(b)
                || mapped_mt5.is_some_and(|m| {
                    other.eq_ignore_ascii_case(m) || a.eq_ignore_ascii_case(short_name(m))
                })
        };
        // Unconfirmed draft reference line from the MT5/Exness bottom quick-edit sheet.
        if let Some(sheet) = self.desk.level_sheet {
            if let Some((dfield, dprice, dlots)) = sheet.draft {
                let meta = if sheet.order {
                    snapshot
                        .orders
                        .iter()
                        .find(|o| o.ticket == sheet.ticket && mine(&o.symbol))
                        .map(|o| (o.buy, o.price, o.quantity))
                } else {
                    snapshot
                        .positions
                        .iter()
                        .find(|p| p.ticket == sheet.ticket && mine(&p.symbol))
                        .map(|p| (p.long, p.entry, p.quantity))
                };
                if let Some((long, entry, qty)) = meta {
                    let use_qty = dlots.unwrap_or(qty);
                    let per_price = spec.map_or(0.0, |spec| spec.value_per_price * use_qty);
                    let sign = if long { 1.0 } else { -1.0 };
                    let money = (dprice - entry) * sign * per_price;
                    let (tag, col) = match dfield {
                        LevelField::StopLoss => ("SL?", look.down),
                        LevelField::TakeProfit => ("TP?", look.up),
                        LevelField::PartialTp => ("Partial?", look.up),
                        LevelField::BreakEven => ("BE?", order_colour),
                        LevelField::Price => ("Entry?", order_colour),
                        _ => ("?", order_colour),
                    };
                    let title = if per_price > 0.0
                        && matches!(
                            dfield,
                            LevelField::StopLoss | LevelField::TakeProfit | LevelField::PartialTp
                        ) {
                        format!("{tag} · {}", money_signed(money))
                    } else {
                        tag.to_string()
                    };
                    levels.push(TradeLevel {
                        ticket: sheet.ticket,
                        order: sheet.order,
                        field: dfield,
                        partial_id: self.desk.level_draft_partial.clone(),
                        price: dprice,
                        long,
                        entry,
                        per_price,
                        has_sl: false,
                        has_tp: false,
                        draft: true,
                        colour: col,
                        title,
                    });
                }
            }
        }
    }

    /// Collects history/journal entry-exit arrows to display on one chart pane.
    fn collect_history_markers(
        &self,
        place: usize,
        symbol: &str,
        mapped_mt5: Option<&str>,
    ) -> Vec<crate::features::chart::HistoryMarker> {
        let mine = |other: &str| {
            let a = short_name(other);
            let b = short_name(symbol);
            other.eq_ignore_ascii_case(symbol)
                || a.eq_ignore_ascii_case(b)
                || mapped_mt5.is_some_and(|m| {
                    other.eq_ignore_ascii_case(m) || a.eq_ignore_ascii_case(short_name(m))
                })
        };
        let mut markers = Vec::new();
        if let Some((sym, marker)) = &self.desk.focused_journal_marker {
            if mine(sym) {
                markers.push(*marker);
            }
        } else if self.desk.history_on_chart_panes.contains(&place) {
            for deal in &self.trading.history {
                if mine(&deal.symbol) {
                    let closed_ts = parse_iso_secs(&deal.closed).unwrap_or(0);
                    let opened_ts = parse_iso_secs(&deal.opened).unwrap_or(closed_ts);
                    if opened_ts > 0 && deal.entry > 0.0 {
                        markers.push(crate::features::chart::HistoryMarker {
                            entry_time: opened_ts,
                            entry_price: deal.entry,
                            exit_time: (deal.exit > 0.0 && closed_ts > 0).then_some(closed_ts),
                            exit_price: (deal.exit > 0.0).then_some(deal.exit),
                            long: deal.long,
                            profit: deal.profit,
                        });
                    }
                }
            }
        }
        markers
    }
}
