//! Argument parsing and validation helpers for `zt.position.*` built-ins.

use crate::run::eval::{Args, Done, Run, Value};

pub(super) fn req_num(run: &mut Run, args: &Args, pos: usize, key: &str) -> Done<Option<f64>> {
    match args.get(pos, key) {
        None => run.fail(format!(
            "zt.position.new: missing required argument '{key}'"
        )),
        Some(Value::Na) => Ok(None),
        Some(Value::Num(n)) if n.is_nan() => Ok(None),
        Some(Value::Num(n)) => Ok(Some(n)),
        Some(_) => run.fail(format!("zt.position.new: '{key}' must be a number")),
    }
}

pub(super) fn opt_num(
    run: &mut Run,
    args: &Args,
    pos: usize,
    key: &str,
    default: f64,
) -> Done<f64> {
    match args.get(pos, key) {
        None | Some(Value::Na) => Ok(default),
        Some(Value::Num(n)) if n.is_nan() => Ok(default),
        Some(Value::Num(n)) => Ok(n),
        Some(_) => run.fail(format!("zt.position.new: '{key}' must be a number")),
    }
}

pub(super) fn opt_num_opt(run: &mut Run, args: &Args, pos: usize, key: &str) -> Done<Option<f64>> {
    match args.get(pos, key) {
        None | Some(Value::Na) => Ok(None),
        Some(Value::Num(n)) if n.is_nan() => Ok(None),
        Some(Value::Num(n)) => Ok(Some(n)),
        Some(_) => run.fail(format!("zt.position.new: '{key}' must be a number")),
    }
}

pub(super) fn opt_bool(
    run: &mut Run,
    args: &Args,
    pos: usize,
    key: &str,
    default: bool,
) -> Done<bool> {
    match args.get(pos, key) {
        None | Some(Value::Na) => Ok(default),
        Some(Value::Bool(on)) => Ok(on),
        Some(_) => run.fail(format!("zt.position.new: '{key}' must be a bool")),
    }
}

pub(super) fn opt_colour(
    run: &mut Run,
    args: &Args,
    pos: usize,
    key: &str,
    default: u32,
) -> Done<u32> {
    match args.get(pos, key) {
        None | Some(Value::Na) => Ok(default),
        Some(Value::Colour(c)) => Ok(c),
        Some(_) => run.fail(format!("zt.position.new: '{key}' must be a color")),
    }
}

pub(super) fn opt_colour_opt(
    run: &mut Run,
    args: &Args,
    pos: usize,
    key: &str,
) -> Done<Option<u32>> {
    match args.get(pos, key) {
        None | Some(Value::Na) => Ok(None),
        Some(Value::Colour(c)) => Ok(Some(c)),
        Some(_) => run.fail(format!("zt.position.new: '{key}' must be a color")),
    }
}

pub(super) fn opt_text(run: &mut Run, args: &Args, pos: usize, key: &str) -> Done<Option<String>> {
    match args.get(pos, key) {
        None | Some(Value::Na) => Ok(None),
        Some(Value::Text(t)) => Ok(Some(t.to_string())),
        Some(_) => run.fail(format!("zt.position.new: '{key}' must be a string")),
    }
}

pub(super) fn line_style_str(raw: &str) -> String {
    let bare = raw
        .rsplit('.')
        .next()
        .unwrap_or(raw)
        .trim_start_matches("style_");
    match bare {
        "dotted" => "dotted".into(),
        "dashed" => "dashed".into(),
        _ => "solid".into(),
    }
}

pub(super) fn opt_line_style(run: &mut Run, args: &Args, key: &str, default: &str) -> Done<String> {
    match args.get(usize::MAX, key) {
        None | Some(Value::Na) => Ok(default.into()),
        Some(Value::Text(t)) => Ok(line_style_str(&t)),
        Some(_) => run.fail(format!(
            "zt.position.new: '{key}' must be a line style (line.style_solid/dotted/dashed)"
        )),
    }
}

pub(super) fn pos_handle(run: &mut Run, args: &Args, action: &str) -> Done<Option<usize>> {
    match args.get(0, "id") {
        None | Some(Value::Na) => Ok(None),
        Some(Value::Handle("zt.position", idx)) => Ok(Some(idx)),
        Some(_) => run.fail(format!("zt.position.{action}: expected a zt.position id")),
    }
}

pub(super) fn setter_num(
    run: &mut Run,
    args: &Args,
    pos: usize,
    key: &str,
    action: &str,
) -> Done<Option<f64>> {
    match args.get(pos, key) {
        None | Some(Value::Na) => Ok(None),
        Some(Value::Num(n)) if n.is_nan() => Ok(None),
        Some(Value::Num(n)) => Ok(Some(n)),
        Some(_) => run.fail(format!("zt.position.{action}: '{key}' must be a number")),
    }
}

pub(super) fn setter_colour(
    run: &mut Run,
    args: &Args,
    pos: usize,
    key: &str,
    action: &str,
) -> Done<Option<u32>> {
    match args.get(pos, key) {
        None | Some(Value::Na) => Ok(None),
        Some(Value::Colour(c)) => Ok(Some(c)),
        Some(_) => run.fail(format!("zt.position.{action}: '{key}' must be a color")),
    }
}
