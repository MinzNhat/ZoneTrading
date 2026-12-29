//! `label.*`, `line.*`, `box.*` and `linefill.*`: what a script draws on the chart.
mod args;
mod position;

pub(super) use position::zt_position;

use crate::{
    library::builtins::{text, word},
    run::eval::{Args, Done, Run, Value},
    BoxOut, LabelOut, LineOut, LinefillOut,
};
use zt_core::market::Candle;

/// Drawings kept at most, oldest removed first; generous cap so Volume Profile scripts keep
/// historical boxes when scrolling back through thousands of bars.
pub(super) const MOST_DRAWINGS: usize = 2_500;

pub(super) fn kept<T>(list: &mut Vec<Option<T>>, item: T) -> usize {
    list.push(Some(item));
    if list.len() > MOST_DRAWINGS {
        let evict = list.len() - MOST_DRAWINGS - 1;
        list[evict] = None;
    }
    list.len() - 1
}

pub(super) fn handle(args: &Args, kind: &str) -> Option<usize> {
    match args.get(0, "id") {
        Some(Value::Handle(found, at)) if found == kind => Some(at),
        _ => None,
    }
}

/// Whether the x of a drawing is a bar time, from its `xloc` argument at `at`.
fn by_time(args: &Args, at: usize) -> bool {
    word(args, at, "xloc", "bar_index").ends_with("bar_time")
}

/// A bar place from an x the script gives as a bar index or a bar time in milliseconds.
fn x_at(candles: &[Candle], value: f64, by_time: bool) -> f64 {
    if !by_time || value.is_nan() {
        return value;
    }
    let seconds = (value / 1000.0) as i64;
    candles.partition_point(|one| one.time.value() < seconds) as f64
}

/// A bar place back in the drawing's own x: its bar time in milliseconds when it counts in
/// times. Places past the last bar keep their distance from it.
fn x_out(candles: &[Candle], bar: f64, by_time: bool) -> f64 {
    if !by_time || bar.is_nan() || candles.is_empty() {
        return bar;
    }
    let last = candles.len() - 1;
    let at = (bar.max(0.0) as usize).min(last);
    let step = match last {
        0 => 0,
        _ => candles[last].time.value() - candles[last - 1].time.value(),
    };
    let beyond = (bar - last as f64).max(0.0) as i64;
    ((candles[at].time.value() + beyond * step) * 1000) as f64
}

/// The index, price and time of a `chart.point`.
fn point(value: &Value) -> Option<(f64, f64, f64)> {
    let Value::Object(object) = value else {
        return None;
    };
    let object = object.borrow();
    if object.type_name != "chart.point" {
        return None;
    }
    let field = |name: &str| object.fields.get(name).map_or(f64::NAN, Value::num);
    Some((field("index"), field("price"), field("time")))
}

/// The bar place of a point: by its time when the drawing counts in times.
fn point_x(candles: &[Candle], found: (f64, f64, f64), by_time: bool) -> f64 {
    let (index, _, time) = found;
    if by_time || index.is_nan() {
        x_at(candles, time, true)
    } else {
        index
    }
}

/// `label.new(point, …)`, `line.new(first_point, second_point, …)` and
/// `box.new(top_left, bottom_right, …)` written as the forms with x and y. `xloc` is the
/// place of `xloc` in that form, which decides whether a point gives its index or its time.
fn with_points(mut args: Args, names: &[&str], xloc: usize) -> Args {
    let positional = args
        .list
        .iter()
        .take(names.len())
        .take_while(|one| point(one).is_some())
        .count();
    let named = args
        .named
        .iter()
        .any(|(key, _)| names.contains(&key.as_str()));
    if positional == 0 && !named {
        return args;
    }
    let mut points = Vec::new();
    for (at, name) in names.iter().enumerate() {
        let value = if at < positional {
            Some(args.list[at].clone())
        } else {
            args.named
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        };
        points.push(value.as_ref().and_then(point));
    }
    args.named.retain(|(key, _)| !names.contains(&key.as_str()));
    let rest = args.list.split_off(positional);
    let mut list = Vec::new();
    for found in &points {
        let (index, price, _) = found.unwrap_or((f64::NAN, f64::NAN, f64::NAN));
        list.push(Value::Num(index));
        list.push(Value::Num(price));
    }
    list.extend(rest);
    args.list = list;
    if by_time(&args, xloc) {
        for (at, found) in points.iter().enumerate() {
            let time = found.map_or(f64::NAN, |one| one.2);
            args.list[at * 2] = Value::Num(time);
        }
    }
    args
}

pub(super) fn drawings(run: &mut Run, name: &str, args: Args) -> Option<Done<Value>> {
    let colour = |args: &Args, at, key, usual| match args.get(at, key) {
        Some(Value::Colour(c)) => c,
        Some(Value::Na) => 0x0000_0000,
        _ => usual,
    };
    let found = match name {
        "label.new" => {
            let args = with_points(args, &["point"], 3);
            let by_time = by_time(&args, 3);
            let x = x_at(&run.candles, args.num(0, "x"), by_time);
            let label = LabelOut {
                by_time,
                bar: x,
                price: args.num(1, "y"),
                text: args.text(2, "text").unwrap_or_default(),
                colour: colour(&args, 5, "color", 0x2962ffff),
                style: word(&args, 6, "style", "style_label_down"),
                text_colour: colour(&args, 7, "textcolor", 0xffffffff),
                size: word(&args, 8, "size", "normal"),
                yloc: word(&args, 4, "yloc", "price"),
                forced: args.flag(usize::MAX, "force_overlay", false),
            };
            Value::Handle("label", kept(&mut run.out.labels, label))
        }
        "line.new" => {
            let args = with_points(args, &["first_point", "second_point"], 4);
            let by_time = by_time(&args, 4);
            let x = |value| x_at(&run.candles, value, by_time);
            let line = LineOut {
                by_time,
                from: (x(args.num(0, "x1")), args.num(1, "y1")),
                to: (x(args.num(2, "x2")), args.num(3, "y2")),
                extend: word(&args, 5, "extend", "none"),
                colour: colour(&args, 6, "color", 0x2962ffff),
                style: word(&args, 7, "style", "style_solid"),
                width: args.num_or(8, "width", 0.5),
                forced: args.flag(usize::MAX, "force_overlay", false),
            };
            Value::Handle("line", kept(&mut run.out.lines, line))
        }
        "box.new" => {
            let args = with_points(args, &["top_left", "bottom_right"], 8);
            let by_time = by_time(&args, 8);
            let x = |value| x_at(&run.candles, value, by_time);
            let item = BoxOut {
                by_time,
                left: x(args.num(0, "left")),
                top: args.num(1, "top"),
                right: x(args.num(2, "right")),
                bottom: args.num(3, "bottom"),
                border: colour(&args, 4, "border_color", 0x2962ffff),
                width: args.num_or(5, "border_width", 0.5),
                style: word(&args, 6, "border_style", "style_solid"),
                fill: colour(&args, 9, "bgcolor", 0x2962ff33),
                text: args.text(10, "text").unwrap_or_default(),
                text_colour: colour(&args, usize::MAX, "text_color", 0xffffffff),
                extend: word(&args, 7, "extend", "none"),
                text_size: word(&args, usize::MAX, "text_size", "auto"),
                text_halign: word(&args, usize::MAX, "text_halign", "align_center"),
                text_valign: word(&args, usize::MAX, "text_valign", "align_center"),
                forced: args.flag(usize::MAX, "force_overlay", false),
            };
            Value::Handle("box", kept(&mut run.out.boxes, item))
        }
        "linefill.new" => {
            let line = |value: Option<Value>| match value {
                Some(Value::Handle("line", id))
                    if run.out.lines.get(id).is_some_and(Option::is_some) =>
                {
                    Some(id)
                }
                _ => None,
            };
            match (line(args.get(0, "line1")), line(args.get(1, "line2"))) {
                (Some(line1), Some(line2)) => {
                    let colour = colour(&args, 2, "color", 0x2962ff22);
                    let item = LinefillOut {
                        line1,
                        line2,
                        colour,
                    };
                    Value::Handle("linefill", kept(&mut run.out.linefills, item))
                }
                _ => Value::Na,
            }
        }
        "linefill.delete" => {
            if let Some(Value::Handle("linefill", id)) = args.get(0, "id") {
                if let Some(slot) = run.out.linefills.get_mut(id) {
                    *slot = None;
                }
            }
            Value::Na
        }
        "linefill.set_color" => {
            if let Some(Value::Handle("linefill", id)) = args.get(0, "id") {
                if let Some(Some(fill)) = run.out.linefills.get_mut(id) {
                    fill.colour = colour(&args, 1, "color", fill.colour);
                }
            }
            Value::Na
        }
        "linefill.get_line1" | "linefill.get_line2" => match args.get(0, "id") {
            Some(Value::Handle("linefill", id)) => match run.out.linefills.get(id) {
                Some(Some(fill)) if name.ends_with('1') => Value::Handle("line", fill.line1),
                Some(Some(fill)) => Value::Handle("line", fill.line2),
                _ => Value::Na,
            },
            _ => Value::Na,
        },
        "label.set_tooltip" => Value::Na,
        _ => {
            let (kind, action) = name.split_once('.')?;
            let at = handle(&args, kind);
            let candles = &*run.candles.clone();
            let v = |i| args.get(i, "").unwrap_or_default();
            let num = |i| v(i).num();
            let xloc_time = |i| by_time(&args, i);
            if action == "copy" {
                let copied = match kind {
                    "label" => at
                        .and_then(|at| run.out.labels.get(at).cloned().flatten())
                        .map(|item| kept(&mut run.out.labels, item)),
                    "line" => at
                        .and_then(|at| run.out.lines.get(at).cloned().flatten())
                        .map(|item| kept(&mut run.out.lines, item)),
                    "box" => at
                        .and_then(|at| run.out.boxes.get(at).cloned().flatten())
                        .map(|item| kept(&mut run.out.boxes, item)),
                    _ => return None,
                };
                let handle = match (kind, copied) {
                    ("label", Some(at)) => Value::Handle("label", at),
                    ("line", Some(at)) => Value::Handle("line", at),
                    ("box", Some(at)) => Value::Handle("box", at),
                    _ => Value::Na,
                };
                return Some(Ok(handle));
            }
            let mut known = true;
            match kind {
                "label" => {
                    let item = at.and_then(|at| run.out.labels.get_mut(at)?.as_mut());
                    let Some(item) = item else {
                        return Some(Ok(Value::Na));
                    };
                    match action {
                        "delete" => {
                            run.out.labels[at.unwrap_or(0)] = None;
                        }
                        "set_xy" => {
                            item.bar = x_at(candles, num(1), item.by_time);
                            item.price = num(2);
                        }
                        "set_x" => item.bar = x_at(candles, num(1), item.by_time),
                        "set_point" => {
                            if let Some(found) = point(&v(1)) {
                                item.bar = point_x(candles, found, item.by_time);
                                item.price = found.1;
                            }
                        }
                        "set_xloc" => {
                            item.by_time = xloc_time(2);
                            item.bar = x_at(candles, num(1), item.by_time);
                        }
                        "set_y" => item.price = num(1),
                        "set_text" => item.text = v(1).text(),
                        "set_color" => item.colour = v(1).colour().unwrap_or(0),
                        "set_textcolor" => item.text_colour = v(1).colour().unwrap_or(0),
                        "set_style" => item.style = word(&args, 1, "", "style_label_down"),
                        "set_size" => item.size = word(&args, 1, "", "normal"),
                        "get_x" => {
                            return Some(Ok(Value::Num(x_out(candles, item.bar, item.by_time))))
                        }
                        "get_y" => return Some(Ok(Value::Num(item.price))),
                        "get_text" => return Some(Ok(text(&item.text))),
                        _ => known = false,
                    }
                }
                "line" => {
                    let item = at.and_then(|at| run.out.lines.get_mut(at)?.as_mut());
                    let Some(item) = item else {
                        return Some(Ok(Value::Na));
                    };
                    match action {
                        "delete" => run.out.lines[at.unwrap_or(0)] = None,
                        "set_xy1" => item.from = (x_at(candles, num(1), item.by_time), num(2)),
                        "set_xy2" => item.to = (x_at(candles, num(1), item.by_time), num(2)),
                        "set_x1" => item.from.0 = x_at(candles, num(1), item.by_time),
                        "set_x2" => item.to.0 = x_at(candles, num(1), item.by_time),
                        "set_first_point" | "set_second_point" => {
                            if let Some(found) = point(&v(1)) {
                                let end = (point_x(candles, found, item.by_time), found.1);
                                if action == "set_first_point" {
                                    item.from = end;
                                } else {
                                    item.to = end;
                                }
                            }
                        }
                        "set_xloc" => {
                            item.by_time = xloc_time(3);
                            item.from.0 = x_at(candles, num(1), item.by_time);
                            item.to.0 = x_at(candles, num(2), item.by_time);
                        }
                        "set_y1" => item.from.1 = num(1),
                        "set_y2" => item.to.1 = num(1),
                        "set_color" => item.colour = v(1).colour().unwrap_or(0),
                        "set_width" => item.width = num(1),
                        "set_style" => item.style = word(&args, 1, "", "style_solid"),
                        "set_extend" => item.extend = word(&args, 1, "", "none"),
                        "get_x1" => {
                            return Some(Ok(Value::Num(x_out(candles, item.from.0, item.by_time))))
                        }
                        "get_x2" => {
                            return Some(Ok(Value::Num(x_out(candles, item.to.0, item.by_time))))
                        }
                        "get_y1" => return Some(Ok(Value::Num(item.from.1))),
                        "get_y2" => return Some(Ok(Value::Num(item.to.1))),
                        "get_price" => {
                            let x = num(1);
                            let (a, b) = (item.from, item.to);
                            let slope = (b.1 - a.1) / (b.0 - a.0);
                            return Some(Ok(Value::Num(a.1 + slope * (x - a.0))));
                        }
                        _ => known = false,
                    }
                }
                "box" => {
                    let item = at.and_then(|at| run.out.boxes.get_mut(at)?.as_mut());
                    let Some(item) = item else {
                        return Some(Ok(Value::Na));
                    };
                    match action {
                        "delete" => run.out.boxes[at.unwrap_or(0)] = None,
                        "set_lefttop" => {
                            item.left = x_at(candles, num(1), item.by_time);
                            item.top = num(2);
                        }
                        "set_rightbottom" => {
                            item.right = x_at(candles, num(1), item.by_time);
                            item.bottom = num(2);
                        }
                        "set_left" => item.left = x_at(candles, num(1), item.by_time),
                        "set_right" => item.right = x_at(candles, num(1), item.by_time),
                        "set_top_left_point" => {
                            if let Some(found) = point(&v(1)) {
                                item.left = point_x(candles, found, item.by_time);
                                item.top = found.1;
                            }
                        }
                        "set_bottom_right_point" => {
                            if let Some(found) = point(&v(1)) {
                                item.right = point_x(candles, found, item.by_time);
                                item.bottom = found.1;
                            }
                        }
                        "set_xloc" => {
                            item.by_time = xloc_time(3);
                            item.left = x_at(candles, num(1), item.by_time);
                            item.right = x_at(candles, num(2), item.by_time);
                        }
                        "set_top" => item.top = num(1),
                        "set_bottom" => item.bottom = num(1),
                        "set_bgcolor" => item.fill = v(1).colour().unwrap_or(0),
                        "set_border_color" => item.border = v(1).colour().unwrap_or(0),
                        "set_border_width" => item.width = num(1),
                        "set_border_style" => item.style = word(&args, 1, "", "style_solid"),
                        "set_extend" => item.extend = word(&args, 1, "", "none"),
                        "set_text" => item.text = v(1).text(),
                        "set_text_color" => item.text_colour = v(1).colour().unwrap_or(0),
                        "set_text_size" => item.text_size = word(&args, 1, "", "auto"),
                        "set_text_halign" => item.text_halign = word(&args, 1, "", "align_center"),
                        "set_text_valign" => item.text_valign = word(&args, 1, "", "align_center"),
                        "get_left" => {
                            return Some(Ok(Value::Num(x_out(candles, item.left, item.by_time))))
                        }
                        "get_right" => {
                            return Some(Ok(Value::Num(x_out(candles, item.right, item.by_time))))
                        }
                        "get_top" => return Some(Ok(Value::Num(item.top))),
                        "get_bottom" => return Some(Ok(Value::Num(item.bottom))),
                        _ => known = false,
                    }
                }
                _ => return None,
            }
            if !known {
                run.unsupported(kind, action);
            }
            Value::Na
        }
    };
    Some(Ok(found))
}

fn kept_capped<T>(list: &mut Vec<Option<T>>, item: T, cap: usize) -> usize {
    let cap = cap.clamp(1, 500);
    list.push(Some(item));
    let active = list.iter().filter(|one| one.is_some()).count();
    if active > cap {
        let mut drop_count = active - cap;
        for slot in list.iter_mut() {
            if drop_count == 0 {
                break;
            }
            if slot.is_some() {
                *slot = None;
                drop_count -= 1;
            }
        }
    }
    list.len() - 1
}
