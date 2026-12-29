//! Pure display helpers for trading positions, orders, and clusters.

use crate::market::symbols::short_name;
use crate::trading::{PartialTarget, Snapshot};
use std::collections::BTreeMap;

/// Current-symbol positions and orders share one ticket-sorted display sequence.
pub fn trade_ids(
    snapshot: &Snapshot,
    symbol: &str,
    mapped: Option<&str>,
) -> BTreeMap<(i64, bool), usize> {
    let mine = |other: &str| {
        let a = short_name(other);
        other.eq_ignore_ascii_case(symbol)
            || a.eq_ignore_ascii_case(short_name(symbol))
            || mapped.is_some_and(|m| {
                other.eq_ignore_ascii_case(m) || a.eq_ignore_ascii_case(short_name(m))
            })
    };
    let mut tickets: Vec<_> = snapshot
        .positions
        .iter()
        .filter(|p| mine(&p.symbol))
        .map(|p| (p.ticket, false))
        .chain(
            snapshot
                .orders
                .iter()
                .filter(|o| mine(&o.symbol))
                .map(|o| (o.ticket, true)),
        )
        .collect();
    tickets.sort_unstable();
    tickets
        .into_iter()
        .enumerate()
        .map(|(i, key)| (key, i + 1))
        .collect()
}

/// The partial targets of a position or pending order.
pub fn partial_targets(snapshot: &Snapshot, ticket: i64, order: bool) -> Vec<PartialTarget> {
    match order {
        true => snapshot
            .orders
            .iter()
            .find(|one| one.ticket == ticket)
            .map(|one| one.partial_take_profits.clone()),
        false => snapshot
            .positions
            .iter()
            .find(|one| one.ticket == ticket)
            .map(|one| one.partial_take_profits.clone()),
    }
    .unwrap_or_default()
}

/// Lot-weighted entry of `legs`, or `None` without volume.
pub fn weighted_entry<'a>(legs: impl Iterator<Item = (&'a f64, &'a f64)>) -> Option<f64> {
    let (mut lots, mut sum) = (0.0, 0.0);
    for (qty, entry) in legs {
        lots += qty;
        sum += qty * entry;
    }
    (lots > 0.0).then_some(sum / lots)
}

/// Break-even as a stop when the basket is in profit, otherwise as a target.
pub fn be_as_target(long: bool, be: f64, quote: Option<(f64, f64)>) -> bool {
    let current = quote.map(|(bid, ask)| if long { bid } else { ask });
    !current.is_some_and(|px| (px - be) * if long { 1.0 } else { -1.0 } > 0.0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::trading::{read_snapshot, Order, Position};

    fn sample_target(id: &str, price: f64, quantity: f64) -> PartialTarget {
        PartialTarget {
            id: id.into(),
            price,
            quantity,
        }
    }

    #[test]
    fn ids_share_ticket_order_across_positions_orders_and_symbol_routes() {
        let body = br#"{"account":{},"positions":[{"id":30,"symbolName":"XAUUSD"},{"id":1,"symbolName":"EURUSD"},{"id":10,"symbolName":"XAUUSD"}],"orders":[{"id":20,"symbolName":"XAUUSD"}]}"#;
        let mut snapshot = read_snapshot(body).unwrap();
        let ids = trade_ids(&snapshot, "mt5:XAUUSD", Some("XAUUSD"));
        assert_eq!(ids.get(&(10, false)), Some(&1));
        assert_eq!(ids.get(&(20, true)), Some(&2));
        assert_eq!(ids.get(&(30, false)), Some(&3));
        snapshot.positions.reverse();
        assert_eq!(ids, trade_ids(&snapshot, "mt5:XAUUSD", Some("XAUUSD")));
    }

    #[test]
    fn partial_targets_missing_ticket_returns_empty() {
        let snapshot = Snapshot::default();
        assert!(partial_targets(&snapshot, 999, false).is_empty());
        assert!(partial_targets(&snapshot, 999, true).is_empty());
    }

    #[test]
    fn partial_targets_separates_positions_and_orders() {
        let pos_tp = sample_target("pos-1", 2100.0, 0.5);
        let ord_tp = sample_target("ord-1", 2200.0, 0.25);
        let snapshot = Snapshot {
            positions: vec![Position {
                ticket: 42,
                symbol: "XAUUSD".into(),
                long: true,
                quantity: 1.0,
                entry: 2000.0,
                current: 2010.0,
                stop_loss: None,
                take_profit: None,
                break_even_trigger: None,
                partial_take_profits: vec![pos_tp.clone()],
                profit: 10.0,
                opened: String::new(),
            }],
            orders: vec![Order {
                ticket: 42,
                symbol: "XAUUSD".into(),
                buy: true,
                kind: "LIMIT".into(),
                quantity: 0.5,
                price: 1990.0,
                stop_loss: None,
                take_profit: None,
                break_even_trigger: None,
                partial_take_profits: vec![ord_tp.clone()],
                created: String::new(),
            }],
            ..Default::default()
        };
        assert_eq!(partial_targets(&snapshot, 42, false), vec![pos_tp]);
        assert_eq!(partial_targets(&snapshot, 42, true), vec![ord_tp]);
    }

    #[test]
    fn weighted_entry_handles_empty_weighted_and_zero_volume() {
        let empty: [(f64, f64); 0] = [];
        assert_eq!(weighted_entry(empty.iter().map(|(q, e)| (q, e))), None);

        let legs = [(1.0, 100.0), (3.0, 200.0)];
        assert_eq!(
            weighted_entry(legs.iter().map(|(q, e)| (q, e))),
            Some(175.0)
        );

        let zero = [(0.0, 100.0), (0.0, 200.0)];
        assert_eq!(weighted_entry(zero.iter().map(|(q, e)| (q, e))), None);
    }

    #[test]
    fn be_as_target_checks_profit_side_and_missing_quote() {
        assert!(!be_as_target(true, 100.0, Some((101.0, 101.5))));
        assert!(be_as_target(true, 100.0, Some((99.0, 99.5))));
        assert!(be_as_target(true, 100.0, None));
        assert!(!be_as_target(false, 100.0, Some((98.5, 99.0))));
    }
}
