//! `zt.position.set_*` mutators.

use super::super::{
    args::{setter_colour, setter_num},
    by_time, x_at,
};
use crate::run::eval::{Args, Done, Run, Value};

pub(super) fn set(run: &mut Run, action: &str, args: Args, at: usize) -> Done<Value> {
    let candles = run.candles.clone();
    match action {
        "set_entry" => {
            if let Some(price) = setter_num(run, &args, 1, "price", action)? {
                if let Some(Some(item)) = run.out.positions.get_mut(at) {
                    item.entry = price;
                    if item.lock_reward_risk {
                        let sign = if item.side == "short" { -1.0 } else { 1.0 };
                        item.target =
                            item.entry + sign * (item.entry - item.stop).abs() * item.reward_risk;
                    }
                }
            }
        }
        "set_stop" => {
            if let Some(price) = setter_num(run, &args, 1, "price", action)? {
                if let Some(Some(item)) = run.out.positions.get_mut(at) {
                    item.stop = price;
                    if item.lock_reward_risk {
                        let sign = if item.side == "short" { -1.0 } else { 1.0 };
                        item.target =
                            item.entry + sign * (item.entry - item.stop).abs() * item.reward_risk;
                    }
                }
            }
        }
        "set_target" => {
            if let Some(price) = setter_num(run, &args, 1, "price", action)? {
                if let Some(Some(item)) = run.out.positions.get_mut(at) {
                    item.target = price;
                    let risk = (item.entry - item.stop).abs();
                    if risk > 0.0 {
                        item.reward_risk = ((item.target - item.entry).abs() / risk).max(0.01);
                    }
                }
            }
        }
        "set_x1" => {
            if let Some(x) = setter_num(run, &args, 1, "x", action)? {
                if let Some(Some(item)) = run.out.positions.get_mut(at) {
                    item.x1 = x_at(&candles, x, item.by_time);
                }
            }
        }
        "set_x2" => {
            if let Some(x) = setter_num(run, &args, 1, "x", action)? {
                if let Some(Some(item)) = run.out.positions.get_mut(at) {
                    item.x2 = x_at(&candles, x, item.by_time);
                }
            }
        }
        "set_xloc" => {
            let x1_in = setter_num(run, &args, 1, "x1", action)?;
            let x2_in = setter_num(run, &args, 2, "x2", action)?;
            let is_time = by_time(&args, 3);
            if let Some(Some(item)) = run.out.positions.get_mut(at) {
                item.by_time = is_time;
                if let Some(x1) = x1_in {
                    item.x1 = x_at(&candles, x1, is_time);
                }
                if let Some(x2) = x2_in {
                    item.x2 = x_at(&candles, x2, is_time);
                }
            }
        }
        "set_side" => {
            let Some(Value::Text(s)) = args.get(1, "side") else {
                return run.fail("zt.position.set_side: 'side' must be \"long\" or \"short\"");
            };
            let side = match s.trim().to_ascii_lowercase().as_str() {
                "long" => "long",
                "short" => "short",
                _ => {
                    return run.fail("zt.position.set_side: 'side' must be \"long\" or \"short\"");
                }
            };
            if let Some(Some(item)) = run.out.positions.get_mut(at) {
                item.side = side.into();
            }
        }
        "set_colors" => {
            let profit = setter_colour(run, &args, 1, "profit_color", action)?;
            let loss = setter_colour(run, &args, 2, "loss_color", action)?;
            if let Some(Some(item)) = run.out.positions.get_mut(at) {
                if let Some(c) = profit {
                    item.profit_color = c;
                }
                if let Some(c) = loss {
                    item.loss_color = c;
                }
            }
        }
        "set_profit_color" => {
            if let Some(c) = setter_colour(run, &args, 1, "color", action)? {
                if let Some(Some(item)) = run.out.positions.get_mut(at) {
                    item.profit_color = c;
                }
            }
        }
        "set_loss_color" => {
            if let Some(c) = setter_colour(run, &args, 1, "color", action)? {
                if let Some(Some(item)) = run.out.positions.get_mut(at) {
                    item.loss_color = c;
                }
            }
        }
        "set_opacity" => {
            let p = setter_num(run, &args, 1, "profit_opacity", action)?;
            let l = setter_num(run, &args, 2, "loss_opacity", action)?;
            if let Some(Some(item)) = run.out.positions.get_mut(at) {
                if let Some(v) = p {
                    item.profit_opacity = v.clamp(0.0, 1.0);
                }
                if let Some(v) = l {
                    item.loss_opacity = v.clamp(0.0, 1.0);
                }
            }
        }
        "set_extend_from_current" => match args.get(1, "extend") {
            Some(Value::Bool(on)) => {
                if let Some(Some(item)) = run.out.positions.get_mut(at) {
                    item.extend_from_current = on;
                }
            }
            None | Some(Value::Na) => {}
            Some(_) => {
                return run.fail("zt.position.set_extend_from_current: 'extend' must be a bool");
            }
        },
        "set_reward_risk" => {
            if let Some(ratio) = setter_num(run, &args, 1, "ratio", action)? {
                if let Some(Some(item)) = run.out.positions.get_mut(at) {
                    let rr = ratio.max(0.01);
                    item.reward_risk = rr;
                    let sign = if item.side == "short" { -1.0 } else { 1.0 };
                    item.target = item.entry + sign * (item.entry - item.stop).abs() * rr;
                }
            }
        }
        "set_labels" => {
            let e = match args.get(1, "entry_label") {
                None | Some(Value::Na) => None,
                Some(Value::Text(t)) => Some(t.to_string()),
                Some(_) => {
                    return run.fail("zt.position.set_labels: 'entry_label' must be a string");
                }
            };
            let s = match args.get(2, "stop_label") {
                None | Some(Value::Na) => None,
                Some(Value::Text(t)) => Some(t.to_string()),
                Some(_) => {
                    return run.fail("zt.position.set_labels: 'stop_label' must be a string");
                }
            };
            let t = match args.get(3, "target_label") {
                None | Some(Value::Na) => None,
                Some(Value::Text(t)) => Some(t.to_string()),
                Some(_) => {
                    return run.fail("zt.position.set_labels: 'target_label' must be a string");
                }
            };
            if let Some(Some(item)) = run.out.positions.get_mut(at) {
                if e.is_some() {
                    item.entry_label = e;
                }
                if s.is_some() {
                    item.stop_label = s;
                }
                if t.is_some() {
                    item.target_label = t;
                }
            }
        }
        "set_stats_visibility" => {
            let Some(Value::Text(s)) = args.get(1, "visibility") else {
                return run.fail(
                    "zt.position.set_stats_visibility: 'visibility' must be \"always\" or \"off\"",
                );
            };
            let v = match s.trim().to_ascii_lowercase().as_str() {
                "always" => "always",
                "off" => "off",
                _ => {
                    return run.fail(
                        "zt.position.set_stats_visibility: 'visibility' must be \"always\" or \"off\"",
                    );
                }
            };
            if let Some(Some(item)) = run.out.positions.get_mut(at) {
                item.stats_visibility = v.into();
            }
        }
        "set_stats_format" => {
            let Some(Value::Text(s)) = args.get(1, "format") else {
                return run.fail(
                    "zt.position.set_stats_format: 'format' must be \"full\" or \"compact\"",
                );
            };
            let v = match s.trim().to_ascii_lowercase().as_str() {
                "full" => "full",
                "compact" => "compact",
                _ => {
                    return run.fail(
                        "zt.position.set_stats_format: 'format' must be \"full\" or \"compact\"",
                    );
                }
            };
            if let Some(Some(item)) = run.out.positions.get_mut(at) {
                item.stats_format = v.into();
            }
        }
        "set_axis_labels" => {
            let Some(Value::Text(s)) = args.get(1, "mode") else {
                return run.fail(
                    "zt.position.set_axis_labels: 'mode' must be \"all\", \"always\", \"off\" or \"none\"",
                );
            };
            let v = match s.trim().to_ascii_lowercase().as_str() {
                "all" | "always" => "all",
                "off" | "none" => "off",
                _ => {
                    return run.fail(
                        "zt.position.set_axis_labels: 'mode' must be \"all\", \"always\", \"off\" or \"none\"",
                    );
                }
            };
            if let Some(Some(item)) = run.out.positions.get_mut(at) {
                item.axis_labels = v.into();
            }
        }
        "set_font_size" => {
            if let Some(size) = setter_num(run, &args, 1, "size", action)? {
                if let Some(Some(item)) = run.out.positions.get_mut(at) {
                    item.font_size = size.clamp(6.0, 48.0);
                }
            }
        }
        "set_account_size" => {
            if let Some(size) = setter_num(run, &args, 1, "size", action)? {
                if let Some(Some(item)) = run.out.positions.get_mut(at) {
                    item.account_size = size.max(0.0);
                }
            }
        }
        "set_risk" => {
            let mode = match args.get(1, "risk_mode") {
                Some(Value::Text(s)) => match s.trim().to_ascii_lowercase().as_str() {
                    "percent" => "percent",
                    "cash" => "cash",
                    "quantity" => "quantity",
                    _ => {
                        return run.fail(
                            "zt.position.set_risk: 'risk_mode' must be \"percent\", \"cash\" or \"quantity\"",
                        );
                    }
                },
                _ => {
                    return run.fail(
                        "zt.position.set_risk: 'risk_mode' must be \"percent\", \"cash\" or \"quantity\"",
                    );
                }
            };
            let val = setter_num(run, &args, 2, "value", action)?;
            if let Some(Some(item)) = run.out.positions.get_mut(at) {
                item.risk_mode = mode.into();
                if let Some(v) = val {
                    let v = v.max(0.0);
                    match mode {
                        "cash" => item.risk_amount = v,
                        "quantity" => item.quantity = v,
                        _ => item.risk_pct = v,
                    }
                }
            }
        }
        _ => {}
    }
    Ok(Value::Na)
}
