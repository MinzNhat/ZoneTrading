//! External display updates and ref methods for TradeTicket.
use super::*;

impl TradeTicket {
    /// Populates the execution target selector and symbol-matching status row.
    fn show_route_box(
        &self,
        cx: &mut Cx,
        symbol: &str,
        quote: (Option<(f64, f64)>, usize),
        trading: &TradingController,
        snapshot: Option<&zt_core::trading::Snapshot>,
    ) {
        let locale = self.locale;
        let text = |message| locale.text(message);
        let view = &self.view;
        // Execution target selector & symbol matching row (when user has connected MT5 targets).
        let accounts = trading.all_trade_accounts();
        let show_route = !trading.is_replay() && !accounts.is_empty();
        view.widget(cx, ids!(route_box)).set_visible(cx, show_route);
        if show_route {
            let mut entries = Vec::with_capacity(accounts.len() + 1);
            let default_label = if snapshot.is_some_and(|s| s.mode == "live") {
                text(Message::TradeLiveMt5).to_string()
            } else {
                text(Message::TradePaper).to_string()
            };
            entries.push(MenuEntry::Row(MenuItem {
                active: trading.target_instance.is_none(),
                ..MenuItem::new(LiveId(TARGET_IDS), Icon::None, &default_label)
                    .trailing(Trailing::Check)
            }));
            let mut chosen_label = default_label;
            for (idx, acc) in accounts.iter().enumerate() {
                let active = trading.target_instance.as_deref() == Some(acc.instance_id.as_str());
                let state_dot = if acc.connected { "●" } else { "○" };
                let lbl = if acc.server.is_empty() {
                    format!("{state_dot} {}", acc.name)
                } else {
                    format!("{state_dot} {} ({})", acc.name, acc.server)
                };
                if active {
                    chosen_label = lbl.clone();
                }
                entries.push(MenuEntry::Row(MenuItem {
                    active,
                    ..MenuItem::new(LiveId(TARGET_IDS + idx as u64 + 1), Icon::None, &lbl)
                        .trailing(Trailing::Check)
                }));
            }
            view.zt_menu(cx, ids!(route_target.menu))
                .set_entries(cx, entries);
            view.zt_button(cx, ids!(route_target.trigger_button))
                .set_text(cx, &chosen_label);
            let has_target = trading.target_instance.is_some();
            view.widget(cx, ids!(route_match_row))
                .set_visible(cx, has_target);
            if has_target {
                let data_short = short_name(symbol);
                let (route_txt, route_tone) = match trading.symbol_route.as_ref().filter(|r| {
                    trading.target_instance.as_deref() == Some(r.instance_id.as_str())
                        && r.data_symbol == symbol
                }) {
                    Some(r) if !r.trade_symbol.is_empty() => {
                        (format!("{data_short} → {}", r.trade_symbol), Tone::Positive)
                    }
                    Some(r) if r.error.is_some() => (format!("{data_short} → ?"), Tone::Warning),
                    _ => (format!("{data_short} → …"), Tone::Muted),
                };
                // How far the chart is from the account's own price, when it is known.
                let mid = quote.0.map(|(bid, ask)| (bid + ask) / 2.0);
                let gap = mid.and_then(|mid| Some((mid, trading.price_gap(symbol, mid)?)));
                let (route_txt, route_tone) = match gap {
                    Some((mid, gap)) => {
                        let far = too_far(mid, mid - gap);
                        let shown = format!("{gap:+.*}", quote.1);
                        let words = text(Message::TradePriceGapShort).replace("{}", &shown);
                        let tone = if far { Tone::Error } else { route_tone };
                        (format!("{route_txt} · {words}"), tone)
                    }
                    None => (route_txt, route_tone),
                };
                let lbl = view.zt_label(cx, ids!(route_match_label));
                lbl.set_text(cx, &route_txt);
                lbl.set_tone(cx, route_tone);
                let match_lbl = match locale {
                    Locale::Vi => "Khớp mã",
                    Locale::En => "Match",
                };
                view.zt_button(cx, ids!(route_match_btn))
                    .set_text(cx, match_lbl);
            }
        }
    }

    /// Populates the Buy/Sell position cluster cards for the current symbol.
    fn show_clusters(
        &mut self,
        cx: &mut Cx,
        symbol: &str,
        quote: Option<(f64, f64)>,
        snapshot: Option<&zt_core::trading::Snapshot>,
    ) {
        let locale = self.locale;
        let view = &self.view;
        // Cluster actions for open positions on the current symbol (Buy / Sell baskets).
        let short_sym = short_name(symbol);
        let mut buy_legs = Vec::new();
        let mut sell_legs = Vec::new();
        if let Some(snap) = snapshot {
            for pos in &snap.positions {
                if pos.symbol == symbol || pos.symbol == short_sym {
                    if pos.long {
                        buy_legs.push(pos);
                    } else {
                        sell_legs.push(pos);
                    }
                }
            }
        }
        let has_clusters = !buy_legs.is_empty() || !sell_legs.is_empty();
        view.widget(cx, ids!(cluster_box))
            .set_visible(cx, has_clusters);
        if has_clusters {
            let heading = match locale {
                Locale::Vi => "Cụm lệnh (Clusters)",
                Locale::En => "Clusters",
            };
            view.zt_label(cx, ids!(cluster_heading))
                .set_text(cx, heading);
        }
        let mut cluster_partial_next = self.cluster_partial;
        let buy_be_state = self.show_cluster_card(
            cx,
            ids!(cluster_buy),
            &buy_legs,
            true,
            quote,
            &mut cluster_partial_next,
        );
        let sell_be_state = self.show_cluster_card(
            cx,
            ids!(cluster_sell),
            &sell_legs,
            false,
            quote,
            &mut cluster_partial_next,
        );
        self.cluster_be = [buy_be_state, sell_be_state];
        self.cluster_partial = cluster_partial_next;
    }

    /// Updates one side's cluster card (Buy or Sell) and returns its basket break-even state.
    fn show_cluster_card(
        &self,
        cx: &mut Cx,
        card_id: &[LiveId],
        legs: &[&zt_core::trading::Position],
        long: bool,
        quote: Option<(f64, f64)>,
        cluster_partial_next: &mut [Option<f64>; 2],
    ) -> Option<(f64, bool)> {
        let locale = self.locale;
        let text = |message| locale.text(message);
        let card = self.view.widget(cx, card_id);
        card.set_visible(cx, !legs.is_empty());
        if legs.is_empty() {
            return None;
        }
        let total_lots: f64 = legs.iter().map(|p| p.quantity).sum();
        let weighted_entry: f64 = if total_lots > 0.0 {
            legs.iter().map(|p| p.entry * p.quantity).sum::<f64>() / total_lots
        } else {
            0.0
        };
        let total_pnl: f64 = legs.iter().map(|p| p.profit).sum();
        let current_px = quote.map(|(bid, ask)| if long { bid } else { ask });
        let in_profit = current_px
            .is_some_and(|px| (px - weighted_entry) * if long { 1.0 } else { -1.0 } > 0.0);
        let as_tp = !in_profit;
        let be_state = (weighted_entry > 0.0).then_some((weighted_entry, as_tp));
        let side_word = if long {
            text(Message::TradeBuy)
        } else {
            text(Message::TradeSell)
        };
        card.zt_label(cx, ids!(c_title)).set_text(
            cx,
            &format!(
                "{side_word} ×{} · {:.2} {}",
                legs.len(),
                total_lots,
                text(Message::TradeLots).to_lowercase()
            ),
        );
        let pnl_lbl = card.zt_label(cx, ids!(c_pnl));
        pnl_lbl.set_text(cx, &format!("{total_pnl:+.2} {}", self.currency));
        pnl_lbl.set_tone(
            cx,
            if total_pnl < 0.0 {
                Tone::Error
            } else {
                Tone::Positive
            },
        );
        let be_lbl_text = match locale {
            Locale::Vi => "Giá hoà vốn cụm",
            Locale::En => "Basket BE",
        };
        card.zt_label(cx, ids!(c_be_lbl)).set_text(cx, be_lbl_text);
        card.zt_label(cx, ids!(c_be_val))
            .set_text(cx, &format!("{weighted_entry:.*}", self.digits));

        let armed = self.cluster_armed;
        let confirm_prefix = match locale {
            Locale::Vi => "Xác nhận · ",
            Locale::En => "Confirm · ",
        };
        let be_base = match (locale, as_tp) {
            (Locale::Vi, true) => "TP về Basket BE",
            (Locale::En, true) => "TP at basket BE",
            (_, false) => "Basket BE",
        };
        let labelled = |kind: u8, base: &str| {
            if armed == Some((long, kind)) {
                format!("{confirm_prefix}{base}")
            } else {
                base.to_string()
            }
        };
        card.zt_button(cx, ids!(c_be_each)).set_text(
            cx,
            &labelled(
                3,
                match locale {
                    Locale::Vi => "BE từng lệnh",
                    Locale::En => "BE each",
                },
            ),
        );
        card.zt_button(cx, ids!(c_sl)).set_text(
            cx,
            &labelled(
                4,
                match locale {
                    Locale::Vi => "Đặt SL",
                    Locale::En => "Set SL",
                },
            ),
        );
        card.zt_button(cx, ids!(c_tp)).set_text(
            cx,
            &labelled(
                5,
                match locale {
                    Locale::Vi => "Đặt TP",
                    Locale::En => "Set TP",
                },
            ),
        );
        let be_btn = card.zt_button(cx, ids!(c_be));
        be_btn.set_text(
            cx,
            &if armed == Some((long, 0)) {
                format!("{confirm_prefix}{be_base}")
            } else {
                be_base.to_string()
            },
        );
        let step = self.spec.map_or(0.01, |s| s.lot_step).max(0.01);
        let slot = usize::from(!long);
        let default_half = ((total_lots * 0.5 / step).round() * step).clamp(step, total_lots);
        let chosen = cluster_partial_next[slot]
            .filter(|v| *v >= step - 1e-9 && *v <= total_lots + 1e-9)
            .unwrap_or(default_half);
        cluster_partial_next[slot] = Some(chosen);
        let c_notches = vec![
            (
                ((total_lots * 0.25 / step).round() * step).clamp(step, total_lots),
                "25%".into(),
            ),
            (default_half, "50%".into()),
            (
                ((total_lots * 0.75 / step).round() * step).clamp(step, total_lots),
                "75%".into(),
            ),
            (total_lots, "100%".into()),
        ];
        card.lot_slider(cx, ids!(c_slider))
            .set_config(cx, c_notches, step, chosen);
        let half_base = match locale {
            Locale::Vi => format!("Đóng {chosen:.2}"),
            Locale::En => format!("Close {chosen:.2}"),
        };
        let half_btn = card.zt_button(cx, ids!(c_half));
        half_btn.set_text(
            cx,
            &if armed == Some((long, 1)) {
                format!("{confirm_prefix}{half_base}")
            } else {
                half_base
            },
        );
        let close_base = match (locale, long) {
            (Locale::Vi, true) => "Đóng toàn bộ Buy",
            (Locale::Vi, false) => "Đóng toàn bộ Sell",
            (Locale::En, true) => "Close all buy",
            (Locale::En, false) => "Close all sell",
        };
        let close_btn = card.zt_button(cx, ids!(c_close));
        close_btn.set_text(
            cx,
            &if armed == Some((long, 2)) {
                format!("{confirm_prefix}{close_base}")
            } else {
                close_base.to_string()
            },
        );
        be_state
    }
}

impl TradeTicketRef {
    pub fn actions(&self, actions: &Actions) -> Vec<TicketAction> {
        actions
            .filter_widget_actions_cast::<TicketAction>(self.widget_uid())
            .filter(|one| *one != TicketAction::None)
            .collect()
    }

    /// The symbol, its quote and contract, the account and what the last order came to.
    pub fn show(
        &self,
        cx: &mut Cx,
        on: bool,
        symbol: (&str, Option<&str>, Option<Spec>),
        quote: (Option<(f64, f64)>, usize),
        trading: &TradingController,
        locale: Locale,
    ) {
        let (snapshot, note) = (trading.snapshot.as_ref(), trading.note.as_ref());
        let Some(mut ticket) = self.borrow_mut() else {
            return;
        };
        ticket.view.set_visible(cx, on);
        if !on {
            return;
        }
        let text = |message| locale.text(message);
        let (symbol, source, spec) = symbol;
        if !ticket.started {
            // The remembered volume, not 0.01, so opening the panel does not reset it.
            let lots = match ticket.told_lots {
                lots if lots > 0.0 => format!("{lots:.2}"),
                _ => "0.01".to_string(),
            };
            ticket.set_field(cx, ids!(lots.input), &lots);
            for (id, value) in [
                (ids!(grid_count.input), "3"),
                (ids!(grid_factor.input), "1"),
            ] {
                ticket.set_field(cx, id, value);
            }
        }
        if ticket.symbol != symbol {
            ticket.risk_note = None;
        }
        ticket.symbol = symbol.to_string();
        ticket.started = true;
        ticket.locale = locale;
        ticket.spec = spec;
        ticket.quote = quote.0.filter(|(bid, ask)| *bid > 0.0 && *ask > 0.0);
        ticket.digits = quote.1;
        ticket.currency = snapshot.map_or(String::new(), |one| one.account.currency.clone());
        let view = &ticket.view;
        for (id, message) in [
            (ids!(stop_loss.input), Message::TradeOptional),
            (ids!(take_profit.input), Message::TradeOptional),
            (ids!(price.input), Message::Price),
            (ids!(grid_start.input), Message::Price),
            (ids!(grid_step.input), Message::Price),
            (ids!(grid_stop.input), Message::TradeOptional),
            (ids!(grid_target.input), Message::TradeOptional),
            (ids!(risk_money.input), Message::TradeRiskMoney),
            (ids!(side_search.input), Message::WatchSearch),
        ] {
            view.zt_input(cx, id).set_placeholder(cx, text(message));
        }
        view.zt_label(cx, ids!(symbol))
            .set_text(cx, short_name(symbol));
        view.zt_label(cx, ids!(source))
            .set_text(cx, source.unwrap_or(""));
        let mode = match snapshot {
            Some(_) if trading.is_replay() => text(Message::Replay).to_string(),
            Some(one) if one.mode == "live" && one.account.trade_mode == "REAL" => {
                text(Message::TradeLiveMt5).to_string()
            }
            Some(one) if one.mode == "live" => text(Message::TradeDemoMt5).to_string(),
            Some(_) => text(Message::TradePaper).to_string(),
            None => text(Message::TradeUnavailable).to_string(),
        };
        view.zt_label(cx, ids!(mode)).set_text(cx, &mode);
        ticket.show_route_box(cx, symbol, quote, trading, snapshot);
        let view = &ticket.view;
        let route_ok = trading.is_replay() || trading.route_ready(symbol);
        view.zt_button(cx, ids!(send)).update(cx, |one| {
            // Orders already on their way do not hold the next press back.
            one.enabled =
                snapshot.is_some() && route_ok && (!trading.is_replay() || quote.0.is_some())
        });
        let (words, tone) = match note {
            Some(Note::Sending) => (text(Message::TradeSending).to_string(), Tone::Muted),
            Some(Note::Sent) => (text(Message::TradeSent).to_string(), Tone::Positive),
            Some(Note::Refused(why)) => (why.clone(), Tone::Error),
            Some(Note::Wrong(why)) => (text(refusal_message(*why)).to_string(), Tone::Error),
            None if !route_ok => (
                match locale {
                    Locale::Vi => "Cần khớp mã giao dịch trước khi vào lệnh".into(),
                    Locale::En => "Match trade symbol before placing orders".into(),
                },
                Tone::Warning,
            ),
            None if ticket.quote.is_none() => {
                (text(Message::TradeNeedQuote).to_string(), Tone::Muted)
            }
            None => (String::new(), Tone::Muted),
        };
        let label = view.zt_label(cx, ids!(note));
        label.set_visible(cx, !words.is_empty());
        label.set_text(cx, &words);
        label.set_tone(cx, tone);
        ticket.show_clusters(cx, symbol, quote.0, snapshot);
        ticket.refresh(cx);
    }

    pub fn side(&self) -> Side {
        self.borrow().map_or(Side::Order, |one| one.side)
    }

    /// What the watchlist tells about the chart's symbol, or nothing on the other tabs.
    /// Scrolls the side list so `line` (from its top) sits in the middle, once per `key`;
    /// `None` forgets, so the next one is centred again.
    pub fn centre_side(&self, cx: &mut Cx, key: Option<&str>, line: f64) {
        let Some(mut ticket) = self.borrow_mut() else {
            return;
        };
        let Some(key) = key else {
            ticket.centred = None;
            return;
        };
        if ticket.centred.as_deref() == Some(key) {
            return;
        }
        let list = ticket.view.view(cx, ids!(side_scroll));
        let high = list.area().rect(cx).size.y;
        // Not laid out yet: the next fill tries again.
        if high < 1.0 {
            return;
        }
        list.set_scroll_pos(cx, dvec2(0.0, (line - high / 2.0).max(0.0)));
        ticket.centred = Some(key.to_string());
    }

    pub fn show_card(
        &self,
        cx: &mut Cx,
        card: Option<crate::features::trading::symbol_card::Card>,
    ) {
        use crate::features::trading::symbol_card::SymbolCardWidgetExt;
        let Some(ticket) = self.borrow() else {
            return;
        };
        let found = ticket.view.symbol_card(cx, ids!(watch_card));
        found.set_visible(cx, card.is_some());
        if let Some(card) = card {
            found.set(cx, card);
        }
    }

    /// Shows this tab, as a press on it would.
    pub fn set_side(&self, cx: &mut Cx, side: Side) {
        if let Some(mut ticket) = self.borrow_mut() {
            ticket.side = side;
            ticket.redraw(cx);
        }
    }

    pub fn visible_side_rows(&self, cx: &Cx) -> (usize, usize) {
        let Some(ticket) = self.borrow() else {
            return (0, 0);
        };
        // Measured against the scrolling view: while it draws, the table cannot tell which of
        // its rows the view shows, and takes every one for shown.
        let shown = ticket.view.widget(cx, ids!(side_scroll)).area().rect(cx);
        ticket
            .view
            .widget(cx, ids!(side_table))
            .as_trade_table()
            .rows_within(cx, shown)
    }

    pub fn set_analysis_meter(&self, cx: &mut Cx, sell: usize, neutral: usize, buy: usize) {
        let total = sell + neutral + buy;
        let view = self.view(cx, ids!(side_page));
        view.widget(cx, ids!(side_meter)).set_visible(cx, total > 0);
        if total == 0 {
            return;
        }
        let max_w = 240.0;
        let sw = (sell as f64 / total as f64 * max_w).round();
        let nw = (neutral as f64 / total as f64 * max_w).round();
        let bw = (buy as f64 / total as f64 * max_w).round();
        for (id, w) in [
            (ids!(meter_sell), sw),
            (ids!(meter_neut), nw),
            (ids!(meter_buy), bw),
        ] {
            if let Some(mut bar) = view.widget(cx, id).borrow_mut::<View>() {
                bar.walk.width = Size::Fixed(w);
            }
        }
        view.widget(cx, ids!(side_meter)).redraw(cx);
    }

    /// Fills a tab other than the order ticket.
    pub fn show_side(
        &self,
        cx: &mut Cx,
        title: (&str, &str),
        detail: &str,
        search: Option<(&[String], usize)>,
        table: (Vec<table::Column>, Vec<table::Row>, &str),
    ) {
        self.show_side_rich(cx, title, Tone::Muted, detail, search, None, table);
    }

    /// Fills a side tab with optional verdict badge tone and optional DOM Bid/Ask footer.
    #[allow(clippy::too_many_arguments)]
    pub fn show_side_rich(
        &self,
        cx: &mut Cx,
        title: (&str, &str),
        count_tone: Tone,
        detail: &str,
        search: Option<(&[String], usize)>,
        dom_footer: Option<(&str, &str, &str, &str)>,
        table: (Vec<table::Column>, Vec<table::Row>, &str),
    ) {
        let Some(ticket) = self.borrow() else {
            return;
        };
        let view = &ticket.view;
        view.zt_label(cx, ids!(side_title)).set_text(cx, title.0);
        let count = view.zt_label(cx, ids!(side_count));
        count.set_text(cx, title.1);
        count.set_tone(cx, count_tone);
        view.zt_label(cx, ids!(side_text)).set_text(cx, detail);
        view.widget(cx, ids!(side_text))
            .set_visible(cx, !detail.is_empty());
        view.widget(cx, ids!(side_meter)).set_visible(cx, false);
        let placeholder = self
            .borrow()
            .map_or(Locale::En, |o| o.locale)
            .text(Message::WatchSearch);
        view.zt_input(cx, ids!(side_search.input))
            .set_placeholder(cx, placeholder);
        view.widget(cx, ids!(side_search))
            .set_visible(cx, search.is_some());
        if let Some((markets, chosen)) = search {
            let entries = markets
                .iter()
                .enumerate()
                .map(|(at, label)| {
                    let id = LiveId(MARKET_IDS + at as u64);
                    MenuEntry::Row(MenuItem {
                        active: at == chosen,
                        ..MenuItem::new(id, Icon::None, label).trailing(Trailing::Check)
                    })
                })
                .collect();
            view.zt_menu(cx, ids!(side_market.menu))
                .set_entries(cx, entries);
            // The filter says which market it keeps, and is lit when it keeps only one.
            let shown = markets.get(chosen).map_or("", String::as_str);
            let filter = view.zt_button(cx, ids!(side_market.trigger_button));
            filter.set_tooltip(cx, shown);
            filter.set_active(cx, chosen > 0);
        }
        view.widget(cx, ids!(side_footer))
            .set_visible(cx, dom_footer.is_some());
        if let Some((bid_lbl, bid_val, ask_lbl, ask_val)) = dom_footer {
            view.zt_label(cx, ids!(dom_bid_label)).set_text(cx, bid_lbl);
            view.zt_label(cx, ids!(dom_bid_val)).set_text(cx, bid_val);
            view.zt_label(cx, ids!(dom_ask_label)).set_text(cx, ask_lbl);
            view.zt_label(cx, ids!(dom_ask_val)).set_text(cx, ask_val);
        }
        let (columns, rows, empty) = table;
        let found = view.widget(cx, ids!(side_table)).as_trade_table();
        found.set_rows(cx, columns, rows, empty);
    }

    /// An order from the chart's price menu: shown on the ticket, never sent from here.
    pub fn prefill(&self, cx: &mut Cx, buy: bool, kind: Kind, price: &str) {
        let Some(mut ticket) = self.borrow_mut() else {
            return;
        };
        ticket.side = Side::Order;
        ticket.buy = buy;
        ticket.kind = kind;
        ticket.set_field(cx, ids!(price.input), price);
        ticket.refresh(cx);
    }

    /// A bracket limit order from a Long/Short Position tool: fills entry, SL, and TP on the
    /// ticket so the user reviews/sends it through the normal ticket flow.
    pub fn set_one_click(&self, cx: &mut Cx, on: bool) {
        if let Some(mut ticket) = self.borrow_mut() {
            if ticket.one_click != on {
                ticket.one_click = on;
                ticket.refresh(cx);
            }
        }
    }

    pub fn set_lots(&self, cx: &mut Cx, lots: f64) {
        if lots.is_finite() && lots > 0.0 {
            if let Some(mut ticket) = self.borrow_mut() {
                ticket.told_lots = lots;
                let text = format!("{lots:.2}");
                if ticket.started && ticket.view.zt_input(cx, ids!(lots.input)).text() != text {
                    ticket.set_field(cx, ids!(lots.input), &text);
                    ticket
                        .view
                        .lot_slider(cx, ids!(lot_slider))
                        .set_value(cx, lots);
                    ticket.refresh(cx);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prefill_bracket(
        &self,
        cx: &mut Cx,
        buy: bool,
        kind: Kind,
        price: &str,
        stop_loss: &str,
        take_profit: &str,
        partial_tps: &[(String, f64)],
    ) {
        let Some(mut ticket) = self.borrow_mut() else {
            return;
        };
        ticket.side = Side::Order;
        ticket.buy = buy;
        ticket.kind = kind;
        ticket.set_field(cx, ids!(price.input), price);
        ticket.set_field(cx, ids!(stop_loss.input), stop_loss);
        ticket.set_field(cx, ids!(take_profit.input), take_profit);
        let total_lots = ticket.lots(cx).max(0.01);
        let mut remaining = total_lots;
        let mut filled = 0usize;
        for (tp_price, pct) in partial_tps.iter().take(TARGETS.len()) {
            let share = ((total_lots * (pct.clamp(1.0, 99.0) / 100.0)) * 100.0).round() / 100.0;
            let lots = share.max(0.01).min((remaining - 0.01).max(0.0));
            if lots <= 0.0 {
                break;
            }
            remaining = (remaining - lots).max(0.0);
            let row = ticket.view.widget(cx, TARGETS[filled]);
            row.zt_input(cx, ids!(tp_price.input))
                .set_text(cx, tp_price);
            row.zt_input(cx, ids!(tp_lots.input))
                .set_text(cx, &format!("{lots:.2}"));
            filled += 1;
        }
        ticket.targets = filled;
        ticket.refresh(cx);
    }
}
