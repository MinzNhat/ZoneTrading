//! `zt.position.*` built-in dispatcher, split by action (create, read, setters).

mod create;
mod read;
mod setters;

use super::args::pos_handle;
use crate::run::eval::{Args, Done, Run, Value};

/// ZoneTrading extension: `zt.position.*` read-only Position drawing API.
pub(in crate::library) fn zt_position(run: &mut Run, action: &str, args: Args) -> Done<Value> {
    if action == "new" {
        return create::new(run, args);
    }

    let known = matches!(
        action,
        "copy"
            | "delete"
            | "set_entry"
            | "set_stop"
            | "set_target"
            | "set_x1"
            | "set_x2"
            | "set_xloc"
            | "set_side"
            | "set_colors"
            | "set_profit_color"
            | "set_loss_color"
            | "set_opacity"
            | "set_extend_from_current"
            | "set_reward_risk"
            | "set_labels"
            | "set_stats_visibility"
            | "set_stats_format"
            | "set_axis_labels"
            | "set_font_size"
            | "set_account_size"
            | "set_risk"
            | "get_entry"
            | "get_stop"
            | "get_target"
            | "get_reward_risk"
            | "get_x1"
            | "get_x2"
            | "get_side"
    );
    if !known {
        return run.fail(format!("Unknown function 'zt.position.{action}'"));
    }

    let Some(at) = pos_handle(run, &args, action)? else {
        return Ok(Value::Na);
    };
    if let Some(value) = read::read(run, action, at) {
        return Ok(value);
    }
    setters::set(run, action, args, at)
}
