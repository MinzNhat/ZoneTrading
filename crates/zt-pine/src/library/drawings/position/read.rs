//! `zt.position.{copy,delete,get_*}` read and lifecycle actions.

use super::super::{kept_capped, x_out};
use crate::{
    library::builtins::text,
    run::eval::{Run, Value},
};

pub(super) fn read(run: &mut Run, action: &str, at: usize) -> Option<Value> {
    if action == "copy" {
        let cap = run.out.declaration.max_positions_count;
        let copied = run
            .out
            .positions
            .get(at)
            .cloned()
            .flatten()
            .map(|item| kept_capped(&mut run.out.positions, item, cap));
        return Some(match copied {
            Some(id) => Value::Handle("zt.position", id),
            None => Value::Na,
        });
    }
    if action == "delete" {
        if let Some(slot) = run.out.positions.get_mut(at) {
            *slot = None;
        }
        return Some(Value::Na);
    }
    if !action.starts_with("get_") {
        return None;
    }
    // Only the getters read the bars; the setters copy them themselves.
    let candles = run.candles.clone();
    match action {
        "get_entry" => Some(
            run.out
                .positions
                .get(at)
                .and_then(|s| s.as_ref())
                .map_or(Value::Na, |p| Value::Num(p.entry)),
        ),
        "get_stop" => Some(
            run.out
                .positions
                .get(at)
                .and_then(|s| s.as_ref())
                .map_or(Value::Na, |p| Value::Num(p.stop)),
        ),
        "get_target" => Some(
            run.out
                .positions
                .get(at)
                .and_then(|s| s.as_ref())
                .map_or(Value::Na, |p| Value::Num(p.target)),
        ),
        "get_reward_risk" => Some(run.out.positions.get(at).and_then(|s| s.as_ref()).map_or(
            Value::Na,
            |p| {
                let risk = (p.entry - p.stop).abs();
                let rr = if risk > 0.0 {
                    (p.target - p.entry).abs() / risk
                } else {
                    p.reward_risk
                };
                Value::Num(rr)
            },
        )),
        "get_x1" => Some(
            run.out
                .positions
                .get(at)
                .and_then(|s| s.as_ref())
                .map_or(Value::Na, |p| Value::Num(x_out(&candles, p.x1, p.by_time))),
        ),
        "get_x2" => Some(
            run.out
                .positions
                .get(at)
                .and_then(|s| s.as_ref())
                .map_or(Value::Na, |p| Value::Num(x_out(&candles, p.x2, p.by_time))),
        ),
        "get_side" => Some(
            run.out
                .positions
                .get(at)
                .and_then(|s| s.as_ref())
                .map_or(Value::Na, |p| text(&p.side)),
        ),
        _ => None,
    }
}
