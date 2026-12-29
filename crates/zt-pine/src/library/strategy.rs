//! The `strategy.*` functions and figures over the simulated [`Broker`].
use crate::{
    library::broker::{Broker, ExitSpec, Order, OrderKind},
    run::eval::{Args, Done, Run, Value},
    OrderMark,
};
use std::rc::Rc;

fn text(s: &str) -> Value {
    Value::Text(Rc::from(s))
}

/// A word Pine keeps as a name, without its namespace: `strategy.short` → `short`.
fn bare(value: &Value) -> String {
    let found = value.text();
    found.rsplit('.').next().unwrap_or(&found).to_string()
}

/// The words of an argument, empty when none was given.
fn words(args: &Args, at: usize, name: &str) -> String {
    args.text(at, name).unwrap_or_default()
}

/// 1 buys, -1 sells: `strategy.short` and `false` (Pine v4's `long = false`) sell.
fn direction(value: Option<Value>) -> f64 {
    match value {
        Some(Value::Bool(false)) => -1.0,
        Some(value) if bare(&value).eq_ignore_ascii_case("short") => -1.0,
        _ => 1.0,
    }
}

/// `when = false` skips the call, as Pine v4 and v5 did.
fn skipped(args: &Args, at: usize) -> bool {
    matches!(args.get(at, "when"), Some(value) if !value.truth())
}

/// Reads what `strategy()` declares into the broker's options.
pub(crate) fn declare(run: &mut Run, args: &Args) {
    let options = &mut run.strategy.options;
    let number = |name: &str| {
        args.get(usize::MAX, name)
            .map(|v| v.num())
            .filter(|v| v.is_finite())
    };
    if let Some(found) = number("initial_capital").filter(|v| *v > 0.0) {
        options.initial_capital = found;
    }
    if let Some(found) = args.get(usize::MAX, "default_qty_type") {
        options.qty_type = bare(&found);
    }
    if let Some(found) = number("default_qty_value") {
        options.qty_value = found;
    }
    if let Some(found) = number("pyramiding") {
        options.pyramiding = found.max(0.0) as usize;
    }
    if let Some(found) = args.get(usize::MAX, "commission_type") {
        options.commission_type = bare(&found);
    }
    if let Some(found) = number("commission_value") {
        options.commission_value = found;
    }
    if let Some(found) = number("slippage") {
        options.slippage = found;
    }
    options.process_on_close = args.flag(usize::MAX, "process_orders_on_close", false);
    if let Some(found) = args.text(usize::MAX, "close_entries_rule") {
        options.close_entries_rule = found.to_ascii_uppercase();
    }
    options.mintick = run.tick;
}

pub fn strategy(run: &mut Run, name: &str, args: Args) -> Done<Value> {
    if let Some(field) = name.strip_prefix("closedtrades.") {
        return Ok(closed_field(&run.strategy, field, &args));
    }
    if let Some(field) = name.strip_prefix("opentrades.") {
        return Ok(open_field(&run.strategy, field, &args));
    }
    let mut known = true;
    let broker = &mut run.strategy;
    match name {
        "entry" | "order" => {
            if skipped(&args, 10) {
                return Ok(Value::Na);
            }
            let kind = match name {
                "entry" => OrderKind::Entry,
                _ => OrderKind::Order,
            };
            let id = words(&args, 0, "id");
            let mut order = Order::new(id, kind, direction(args.get(1, "direction")));
            let qty = args.num(2, "qty");
            order.qty = Some(if qty.is_nan() {
                broker.default_qty()
            } else {
                qty.abs()
            });
            order.limit = args.num(3, "limit");
            order.stop = args.num(4, "stop");
            order.comment = words(&args, 7, "comment");
            broker.place(order);
        }
        "close" | "close_all" => {
            let all = name == "close_all";
            if skipped(&args, if all { 4 } else { 7 }) {
                return Ok(Value::Na);
            }
            let id = (!all).then(|| words(&args, 0, "id"));
            let comment = match all {
                true => words(&args, 0, "comment"),
                false => words(&args, 1, "comment"),
            };
            let qty = match all {
                true => f64::NAN,
                false => args.num(2, "qty"),
            };
            let percent = match all {
                true => f64::NAN,
                false => args.num(3, "qty_percent"),
            };
            let qty = (!qty.is_nan()).then_some(qty);
            if args.flag(if all { 2 } else { 5 }, "immediately", false) {
                broker.close_now(id.as_deref(), qty, percent, &comment);
                return Ok(Value::Na);
            }
            let size = broker.position_size();
            if size == 0.0 {
                return Ok(Value::Na);
            }
            let dir = if size > 0.0 { -1.0 } else { 1.0 };
            let mut order = Order::new(id.unwrap_or_default(), OrderKind::Close, dir);
            order.qty = qty;
            order.qty_percent = percent;
            order.comment = comment;
            broker.place(order);
        }
        "exit" => {
            if skipped(&args, 21) {
                return Ok(Value::Na);
            }
            broker.exit(ExitSpec {
                id: words(&args, 0, "id"),
                from: words(&args, 1, "from_entry"),
                qty: args.num(2, "qty"),
                qty_percent: args.num(3, "qty_percent"),
                profit: args.num(4, "profit"),
                limit: args.num(5, "limit"),
                loss: args.num(6, "loss"),
                stop: args.num(7, "stop"),
                trail_price: args.num(8, "trail_price"),
                trail_points: args.num(9, "trail_points"),
                trail_offset: args.num(10, "trail_offset"),
                comment: words(&args, 12, "comment"),
                comment_profit: words(&args, 13, "comment_profit"),
                comment_loss: words(&args, 14, "comment_loss"),
                comment_trailing: words(&args, 15, "comment_trailing"),
            });
        }
        "cancel" => {
            if !skipped(&args, 1) {
                broker.cancel(Some(&words(&args, 0, "id")));
            }
        }
        "cancel_all" => {
            if !skipped(&args, 0) {
                broker.cancel(None);
            }
        }
        "risk.allow_entry_in" => {
            let side = args
                .get(0, "value")
                .map(|one| bare(&one))
                .unwrap_or_default();
            broker.allow_entry_in(&side);
        }
        "risk.max_position_size" => broker.risk_max_position_size(args.num(0, "contracts")),
        "risk.max_intraday_filled_orders" => {
            broker.risk_max_intraday_filled_orders(args.num(0, "count"));
        }
        "risk.max_cons_loss_days" => broker.risk_max_cons_loss_days(args.num(0, "count")),
        "risk.max_intraday_loss" | "risk.max_drawdown" => {
            let value = args.num(0, "value");
            let percent = args
                .get(1, "type")
                .is_some_and(|one| bare(&one) == "percent_of_equity");
            match name {
                "risk.max_intraday_loss" => broker.risk_max_intraday_loss(value, percent),
                _ => broker.risk_max_drawdown(value, percent),
            }
        }
        "default_entry_qty" => return Ok(Value::Num(broker.default_qty())),
        // The account is kept in the chart's own currency, so a conversion changes nothing.
        "convert_to_account" | "convert_to_symbol" => return Ok(Value::Num(args.num(0, "value"))),
        _ => known = false,
    }
    if !known {
        run.unsupported("strategy", name);
    }
    Ok(Value::Na)
}

fn percent_of(value: f64, base: f64) -> f64 {
    match base == 0.0 || base.is_nan() {
        true => f64::NAN,
        false => value / base * 100.0,
    }
}

fn trade_number(args: &Args) -> Option<usize> {
    let at = args.num(0, "trade_num");
    (at.is_finite() && at >= 0.0 && at.fract() == 0.0).then_some(at as usize)
}

fn closed_field(broker: &Broker, field: &str, args: &Args) -> Value {
    let Some(trade) = trade_number(args).and_then(|at| broker.closed.get(at)) else {
        return Value::Na;
    };
    let base = trade.entry_price * trade.qty;
    Value::Num(match field {
        "entry_price" => trade.entry_price,
        "exit_price" => trade.exit_price,
        "entry_bar_index" => trade.entry_bar as f64,
        "exit_bar_index" => trade.exit_bar as f64,
        "entry_time" => trade.entry_time,
        "exit_time" => trade.exit_time,
        "entry_id" => return text(&trade.entry_id),
        "exit_id" => return text(&trade.exit_id),
        "entry_comment" => return text(&trade.comment),
        "exit_comment" => return text(&trade.exit_comment),
        "size" => trade.dir * trade.qty,
        "profit" => trade.profit,
        "profit_percent" => percent_of(trade.profit, base),
        "commission" => trade.commission,
        "max_runup" => trade.max_runup,
        "max_runup_percent" => percent_of(trade.max_runup, base),
        "max_drawdown" => trade.max_drawdown,
        "max_drawdown_percent" => percent_of(trade.max_drawdown, base),
        _ => return Value::Na,
    })
}

fn open_field(broker: &Broker, field: &str, args: &Args) -> Value {
    let Some(trade) = trade_number(args).and_then(|at| broker.open.get(at)) else {
        return Value::Na;
    };
    let base = trade.price * trade.qty;
    let profit = broker.trade_profit(trade, broker.mark_price()) - trade.commission;
    Value::Num(match field {
        "entry_price" => trade.price,
        "entry_bar_index" => trade.bar as f64,
        "entry_time" => trade.time,
        "entry_id" => return text(&trade.entry_id),
        "entry_comment" => return text(&trade.comment),
        "size" => trade.dir * trade.qty,
        "profit" => profit,
        "profit_percent" => percent_of(profit, base),
        "commission" => trade.commission,
        "max_runup" => trade.max_runup,
        "max_runup_percent" => percent_of(trade.max_runup, base),
        "max_drawdown" => trade.max_drawdown,
        "max_drawdown_percent" => percent_of(trade.max_drawdown, base),
        _ => return Value::Na,
    })
}

/// The `strategy.*` names a script reads as values.
pub fn strategy_constant(run: &Run, name: &str) -> Option<Value> {
    let name = name.strip_prefix("strategy.")?;
    let b = &run.strategy;
    let capital = b.options.initial_capital;
    let closed = &b.closed;
    let wins = closed.iter().filter(|one| one.profit > 0.0);
    let losses = closed.iter().filter(|one| one.profit < 0.0);
    let (win_count, loss_count) = (wins.clone().count(), losses.clone().count());
    let per = |total: f64, count: usize| match count {
        0 => f64::NAN,
        count => total / count as f64,
    };
    let avg_trade = per(b.net_profit, closed.len());
    let avg_win = per(wins.map(|one| one.profit).sum(), win_count);
    let avg_loss = per(-losses.map(|one| one.profit).sum::<f64>(), loss_count);
    Some(Value::Num(match name {
        "long" | "direction.long" => return Some(text("strategy.long")),
        "short" | "direction.short" => return Some(text("strategy.short")),
        "position_size" => b.position_size(),
        "position_avg_price" => b.position_avg_price(),
        "position_entry_name" => return Some(text(&b.position_entry_name())),
        "opentrades" => b.open.len() as f64,
        "closedtrades" => closed.len() as f64,
        "closedtrades.first_index" => 0.0,
        "wintrades" => win_count as f64,
        "losstrades" => loss_count as f64,
        "eventrades" => (closed.len() - win_count - loss_count) as f64,
        "netprofit" => b.net_profit,
        "netprofit_percent" => percent_of(b.net_profit, capital),
        "grossprofit" => b.gross_profit,
        "grossprofit_percent" => percent_of(b.gross_profit, capital),
        "grossloss" => b.gross_loss,
        "grossloss_percent" => percent_of(b.gross_loss, capital),
        "openprofit" => b.open_profit(),
        "openprofit_percent" => percent_of(b.open_profit(), capital),
        "equity" => b.equity(),
        "initial_capital" => capital,
        "max_drawdown" => b.max_drawdown,
        "max_drawdown_percent" => percent_of(b.max_drawdown, capital),
        "max_runup" => b.max_runup,
        "max_runup_percent" => percent_of(b.max_runup, capital),
        "max_contracts_held_all" => b.max_held_all,
        "max_contracts_held_long" => b.max_held_long,
        "max_contracts_held_short" => b.max_held_short,
        "avg_trade" => avg_trade,
        "avg_trade_percent" => percent_of(avg_trade, capital),
        "avg_winning_trade" => avg_win,
        "avg_winning_trade_percent" => percent_of(avg_win, capital),
        "avg_losing_trade" => avg_loss,
        "avg_losing_trade_percent" => percent_of(avg_loss, capital),
        "default_entry_qty" => b.default_qty(),
        "margin_liquidation_price" => f64::NAN,
        "account_currency" => return Some(text("USD")),
        "direction.all" => return Some(text("strategy.direction.all")),
        "cash"
        | "fixed"
        | "percent_of_equity"
        | "oca.none"
        | "oca.cancel"
        | "oca.reduce"
        | "commission.percent"
        | "commission.cash_per_contract"
        | "commission.cash_per_order" => return Some(text(&format!("strategy.{name}"))),
        _ => return None,
    }))
}

/// One mark for each filled order, as TradingView draws them: entries blue (long) or red
/// (short), exits magenta, with the order's signal and its signed size. The pieces of one
/// order closing several trades add up. At most the newest 500 closed trades.
pub(crate) fn order_marks(broker: &Broker) -> Vec<OrderMark> {
    let mut marks: Vec<(u64, OrderMark)> = Vec::new();
    let mut put =
        |number: u64, bar: usize, buy: bool, entry: bool, signal: &str, qty: f64| match marks
            .iter_mut()
            .find(|(at, _)| *at == number)
        {
            Some((_, mark)) => {
                mark.qty += qty;
                if entry {
                    (mark.entry, mark.buy, mark.signal) = (true, buy, signal.to_string());
                } else if mark.signal.is_empty() {
                    mark.signal = signal.to_string();
                }
            }
            None => marks.push((
                number,
                OrderMark {
                    bar,
                    buy,
                    entry,
                    signal: signal.to_string(),
                    qty,
                },
            )),
        };
    let newest = broker.closed.len().saturating_sub(500);
    for trade in &broker.closed[newest..] {
        let long = trade.dir > 0.0;
        let opened = first(&trade.comment, &trade.entry_id);
        put(
            trade.entry_order,
            trade.entry_bar,
            long,
            true,
            opened,
            trade.qty,
        );
        let shut = first(&trade.exit_comment, &trade.exit_id);
        put(
            trade.exit_order,
            trade.exit_bar,
            !long,
            false,
            shut,
            trade.qty,
        );
    }
    for trade in &broker.open {
        let opened = first(&trade.comment, &trade.entry_id);
        put(
            trade.order,
            trade.bar,
            trade.dir > 0.0,
            true,
            opened,
            trade.qty,
        );
    }
    let mut marks: Vec<OrderMark> = marks.into_iter().map(|(_, mark)| mark).collect();
    marks.sort_by_key(|mark| mark.bar);
    marks
}

fn first<'a>(one: &'a str, other: &'a str) -> &'a str {
    if one.is_empty() {
        other
    } else {
        one
    }
}
