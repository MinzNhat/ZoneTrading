//! `zt.position.new(...)` creation logic.

use super::super::{
    args::{
        opt_bool, opt_colour, opt_colour_opt, opt_line_style, opt_num, opt_num_opt, opt_text,
        req_num,
    },
    kept_capped, x_at,
};
use crate::{
    run::eval::{Args, Done, Run, Value},
    PositionOut,
};

pub(super) fn new(run: &mut Run, args: Args) -> Done<Value> {
    let Some(entry) = req_num(run, &args, 0, "entry")? else {
        return Ok(Value::Na);
    };
    let Some(stop) = req_num(run, &args, 1, "stop")? else {
        return Ok(Value::Na);
    };
    let xloc_raw =
        opt_text(run, &args, usize::MAX, "xloc")?.unwrap_or_else(|| "xloc.bar_index".into());
    let by_time = xloc_raw.ends_with("bar_time");
    let default_x1 = if by_time {
        run.candles
            .get(run.bar)
            .map_or(0.0, |c| (c.time.value() * 1000) as f64)
    } else {
        run.bar as f64
    };
    let x1_in = opt_num(run, &args, usize::MAX, "x1", default_x1)?;
    let x1 = x_at(&run.candles, x1_in, by_time);
    let x2 = match opt_num_opt(run, &args, usize::MAX, "x2")? {
        Some(v) => x_at(&run.candles, v, by_time),
        None => x1 + 20.0,
    };
    let extend_from_current = opt_bool(run, &args, usize::MAX, "extend_from_current", false)?;
    let side = match opt_text(run, &args, usize::MAX, "side")? {
        Some(s) => match s.trim().to_ascii_lowercase().as_str() {
            "long" => "long".into(),
            "short" => "short".into(),
            _ => {
                return run.fail("zt.position.new: 'side' must be \"long\" or \"short\"");
            }
        },
        None => {
            if stop < entry {
                "long".into()
            } else {
                "short".into()
            }
        }
    };
    let sign = if side == "short" { -1.0 } else { 1.0 };
    let risk = (entry - stop).abs();
    let rr_in = opt_num_opt(run, &args, usize::MAX, "reward_risk")?;
    let target_in = opt_num_opt(run, &args, 2, "target")?;
    let (target, reward_risk) = match (target_in, rr_in) {
        (Some(t), Some(rr)) => (t, rr.max(0.01)),
        (Some(t), None) => {
            let rr = if risk > 0.0 {
                ((t - entry).abs() / risk).max(0.01)
            } else {
                2.0
            };
            (t, rr)
        }
        (None, Some(rr)) => {
            let rr = rr.max(0.01);
            (entry + sign * rr * risk, rr)
        }
        (None, None) => (entry + sign * 2.0 * risk, 2.0),
    };
    let lock_reward_risk = opt_bool(run, &args, usize::MAX, "lock_reward_risk", false)?;
    let fill_style = match opt_text(run, &args, usize::MAX, "fill_style")? {
        Some(s) => match s.trim().to_ascii_lowercase().as_str() {
            "solid" => "solid".into(),
            "gradient" => "gradient".into(),
            _ => {
                return run.fail("zt.position.new: 'fill_style' must be \"gradient\" or \"solid\"");
            }
        },
        None => "gradient".into(),
    };
    let stats_visibility = match opt_text(run, &args, usize::MAX, "stats_visibility")? {
        Some(s) => match s.trim().to_ascii_lowercase().as_str() {
            "always" => "always".into(),
            "off" => "off".into(),
            _ => {
                return run
                    .fail("zt.position.new: 'stats_visibility' must be \"always\" or \"off\"");
            }
        },
        None => "always".into(),
    };
    let stats_format = match opt_text(run, &args, usize::MAX, "stats_format")? {
        Some(s) => match s.trim().to_ascii_lowercase().as_str() {
            "full" => "full".into(),
            "compact" => "compact".into(),
            _ => {
                return run.fail("zt.position.new: 'stats_format' must be \"full\" or \"compact\"");
            }
        },
        None => "full".into(),
    };
    let axis_labels = match opt_text(run, &args, usize::MAX, "axis_labels")? {
        Some(s) => match s.trim().to_ascii_lowercase().as_str() {
            "all" | "always" => "all".into(),
            "off" | "none" => "off".into(),
            _ => {
                return run.fail(
                        "zt.position.new: 'axis_labels' must be \"all\", \"always\", \"off\" or \"none\"",
                    );
            }
        },
        None => "off".into(),
    };
    let risk_mode = match opt_text(run, &args, usize::MAX, "risk_mode")? {
        Some(s) => match s.trim().to_ascii_lowercase().as_str() {
            "percent" => "percent".into(),
            "cash" => "cash".into(),
            "quantity" => "quantity".into(),
            _ => {
                return run.fail(
                    "zt.position.new: 'risk_mode' must be \"percent\", \"cash\" or \"quantity\"",
                );
            }
        },
        None => "percent".into(),
    };
    let item = PositionOut {
        x1,
        x2,
        by_time,
        extend_from_current,
        entry,
        stop,
        target,
        reward_risk,
        lock_reward_risk,
        side,
        profit_color: opt_colour(run, &args, usize::MAX, "profit_color", 0x089981ff)?,
        loss_color: opt_colour(run, &args, usize::MAX, "loss_color", 0xf23645ff)?,
        profit_opacity: opt_num(run, &args, usize::MAX, "profit_opacity", 0.16)?.clamp(0.0, 1.0),
        loss_opacity: opt_num(run, &args, usize::MAX, "loss_opacity", 0.16)?.clamp(0.0, 1.0),
        fill_style,
        show_fills: opt_bool(run, &args, usize::MAX, "show_fills", true)?,
        show_borders: opt_bool(run, &args, usize::MAX, "show_borders", true)?,
        border_opacity: opt_num(run, &args, usize::MAX, "border_opacity", 0.38)?.clamp(0.0, 1.0),
        entry_line_color: opt_colour(run, &args, usize::MAX, "entry_line_color", 0x787b86ff)?,
        entry_line_width: opt_num(run, &args, usize::MAX, "entry_line_width", 0.5)?
            .clamp(0.1, 10.0),
        entry_line_style: opt_line_style(run, &args, "entry_line_style", "dashed")?,
        stop_line_color: opt_colour_opt(run, &args, usize::MAX, "stop_line_color")?,
        stop_line_width: opt_num(run, &args, usize::MAX, "stop_line_width", 0.5)?.clamp(0.1, 10.0),
        stop_line_style: opt_line_style(run, &args, "stop_line_style", "solid")?,
        stop_line_visible: opt_bool(run, &args, usize::MAX, "stop_line_visible", true)?,
        target_line_color: opt_colour_opt(run, &args, usize::MAX, "target_line_color")?,
        target_line_width: opt_num(run, &args, usize::MAX, "target_line_width", 0.5)?
            .clamp(0.1, 10.0),
        target_line_style: opt_line_style(run, &args, "target_line_style", "solid")?,
        target_line_visible: opt_bool(run, &args, usize::MAX, "target_line_visible", true)?,
        show_progress_fill: opt_bool(run, &args, usize::MAX, "show_progress_fill", true)?,
        progress_opacity: opt_num(run, &args, usize::MAX, "progress_opacity", 0.8)?.clamp(0.0, 1.0),
        progress_width: opt_num(run, &args, usize::MAX, "progress_width", 1.0)?.clamp(0.1, 10.0),
        entry_label: opt_text(run, &args, usize::MAX, "entry_label")?,
        stop_label: opt_text(run, &args, usize::MAX, "stop_label")?,
        target_label: opt_text(run, &args, usize::MAX, "target_label")?,
        show_prices: opt_bool(run, &args, usize::MAX, "show_prices", true)?,
        show_risk_reward: opt_bool(run, &args, usize::MAX, "show_risk_reward", true)?,
        show_ticks: opt_bool(run, &args, usize::MAX, "show_ticks", false)?,
        show_percent: opt_bool(run, &args, usize::MAX, "show_percent", true)?,
        show_cash: opt_bool(run, &args, usize::MAX, "show_cash", true)?,
        show_quantity: opt_bool(run, &args, usize::MAX, "show_quantity", true)?,
        show_pnl: opt_bool(run, &args, usize::MAX, "show_pnl", true)?,
        show_status: opt_bool(run, &args, usize::MAX, "show_status", true)?,
        stats_visibility,
        stats_format,
        axis_labels,
        font_size: opt_num(run, &args, usize::MAX, "font_size", 11.0)?.clamp(6.0, 48.0),
        account_size: opt_num(run, &args, usize::MAX, "account_size", 0.0)?.max(0.0),
        risk_mode,
        risk_pct: opt_num(run, &args, usize::MAX, "risk_pct", 1.0)?.max(0.0),
        risk_amount: opt_num(run, &args, usize::MAX, "risk_amount", 100.0)?.max(0.0),
        quantity: opt_num(run, &args, usize::MAX, "quantity", 1.0)?.max(0.0),
        lot_size: opt_num(run, &args, usize::MAX, "lot_size", 1.0)?.max(0.0),
        point_value: opt_num(run, &args, usize::MAX, "point_value", 1.0)?.max(0.0),
        tick_size: opt_num(run, &args, usize::MAX, "tick_size", run.tick.max(1e-9))?.max(1e-9),
        leverage: opt_num(run, &args, usize::MAX, "leverage", 1.0)?.max(1.0),
        commission_per_lot: opt_num(run, &args, usize::MAX, "commission_per_lot", 0.0)?.max(0.0),
        slippage_ticks: opt_num(run, &args, usize::MAX, "slippage_ticks", 0.0)?.max(0.0),
        quantity_step: opt_num(run, &args, usize::MAX, "quantity_step", 0.01)?.max(1e-8),
        quantity_precision: opt_num(run, &args, usize::MAX, "quantity_precision", 2.0)?
            .clamp(0.0, 8.0)
            .round() as u32,
        forced: opt_bool(run, &args, usize::MAX, "force_overlay", false)?,
    };
    let cap = run.out.declaration.max_positions_count;
    Ok(Value::Handle(
        "zt.position",
        kept_capped(&mut run.out.positions, item, cap),
    ))
}
