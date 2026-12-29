//! Pine v5/v6 runtime libraries: `map.*`, `chart.point.*` and `polyline.*`.
use crate::{
    run::eval::{same, Args, Done, ObjectData, Run, Value},
    PolylineOut,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

fn word(args: &Args, at: usize, name: &str, usual: &str) -> String {
    match args.get(at, name) {
        Some(Value::Text(found)) => {
            let found = found.to_string();
            found
                .split_once('.')
                .map_or(found.clone(), |(_, rest)| rest.to_string())
        }
        _ => usual.into(),
    }
}

fn kept<T>(list: &mut Vec<Option<T>>, item: T) -> usize {
    list.push(Some(item));
    list.len() - 1
}

// ---------------------------------------------------------------------------
// map.*
// ---------------------------------------------------------------------------

pub fn map(run: &mut Run, name: &str, args: Args) -> Done<Value> {
    if name == "new" || name.starts_with("new_") {
        return Ok(Value::Map(Rc::new(RefCell::new(Vec::new()))));
    }
    let Some(Value::Map(m)) = args.get(0, "id") else {
        return Ok(Value::Na);
    };
    let out = match name {
        "size" => Value::Num(m.borrow().len() as f64),
        "clear" => {
            m.borrow_mut().clear();
            Value::Na
        }
        "copy" => Value::Map(Rc::new(RefCell::new(m.borrow().clone()))),
        "keys" => {
            let keys: Vec<Value> = m.borrow().iter().map(|(k, _)| k.clone()).collect();
            Value::List(Rc::new(RefCell::new(keys)))
        }
        "values" => {
            let vals: Vec<Value> = m.borrow().iter().map(|(_, v)| v.clone()).collect();
            Value::List(Rc::new(RefCell::new(vals)))
        }
        "contains" => {
            let key = args.get(1, "key").unwrap_or_default();
            Value::Bool(m.borrow().iter().any(|(k, _)| same(k, &key)))
        }
        "get" => {
            let key = args.get(1, "key").unwrap_or_default();
            m.borrow()
                .iter()
                .find(|(k, _)| same(k, &key))
                .map(|(_, v)| v.clone())
                .unwrap_or(Value::Na)
        }
        "put" => {
            let key = args.get(1, "key").unwrap_or_default();
            let val = args.get(2, "value").unwrap_or_default();
            let mut guard = m.borrow_mut();
            if let Some(pos) = guard.iter().position(|(k, _)| same(k, &key)) {
                std::mem::replace(&mut guard[pos].1, val)
            } else {
                guard.push((key, val));
                Value::Na
            }
        }
        "remove" => {
            let key = args.get(1, "key").unwrap_or_default();
            let mut guard = m.borrow_mut();
            if let Some(pos) = guard.iter().position(|(k, _)| same(k, &key)) {
                guard.remove(pos).1
            } else {
                Value::Na
            }
        }
        "put_all" => {
            if let Some(Value::Map(other)) = args.get(1, "id2") {
                let entries = other.borrow().clone();
                let mut guard = m.borrow_mut();
                for (k, v) in entries {
                    if let Some(pos) = guard.iter().position(|(ek, _)| same(ek, &k)) {
                        guard[pos].1 = v;
                    } else {
                        guard.push((k, v));
                    }
                }
            }
            Value::Na
        }
        _ => {
            run.unsupported("map", name);
            Value::Na
        }
    };
    Ok(out)
}

// ---------------------------------------------------------------------------
// chart.point.* & polyline.*
// ---------------------------------------------------------------------------

pub fn chart_point(run: &mut Run, name: &str, args: Args) -> Done<Value> {
    let make = |index: f64, price: f64, time: f64| {
        let mut fields = HashMap::new();
        fields.insert("index".into(), Value::Num(index));
        fields.insert("price".into(), Value::Num(price));
        fields.insert("time".into(), Value::Num(time));
        Value::Object(Rc::new(RefCell::new(ObjectData {
            type_name: "chart.point".into(),
            fields,
        })))
    };
    let bar_time = run
        .candles
        .get(run.bar)
        .map_or(0.0, |c| c.time.value() as f64 * 1000.0);
    let out = match name {
        "from_index" => make(
            args.num_or(0, "index", run.bar as f64),
            args.num_or(1, "price", f64::NAN),
            bar_time,
        ),
        "from_time" => {
            let t = args.num_or(0, "time", bar_time);
            let secs = (t / 1000.0) as i64;
            let idx = run
                .candles
                .partition_point(|c| c.time.value() < secs)
                .min(run.candles.len().saturating_sub(1)) as f64;
            make(idx, args.num_or(1, "price", f64::NAN), t)
        }
        "new" => make(
            args.num_or(1, "index", run.bar as f64),
            args.num_or(2, "price", f64::NAN),
            args.num_or(0, "time", bar_time),
        ),
        "now" => make(run.bar as f64, args.num_or(0, "price", f64::NAN), bar_time),
        "copy" => match args.get(0, "id") {
            Some(Value::Object(obj)) => Value::Object(Rc::new(RefCell::new(obj.borrow().clone()))),
            _ => Value::Na,
        },
        _ => {
            run.unsupported("chart.point", name);
            Value::Na
        }
    };
    Ok(out)
}

pub fn polyline(run: &mut Run, name: &str, args: Args) -> Done<Value> {
    match name {
        "new" => {
            let mut points = Vec::new();
            if let Some(Value::List(arr)) = args.get(0, "points") {
                for item in arr.borrow().iter() {
                    if let Value::Object(obj) = item {
                        let f = &obj.borrow().fields;
                        let idx = f.get("index").map_or(f64::NAN, Value::num);
                        let price = f.get("price").map_or(f64::NAN, Value::num);
                        if idx.is_finite() && price.is_finite() {
                            points.push((idx, price));
                        }
                    }
                }
            }
            let closed = args.flag(2, "closed", false);
            let colour = args.colour(4, "line_color").unwrap_or(0x2962ffff);
            let fill = args.colour(5, "fill_color");
            let style = word(&args, 6, "line_style", "style_solid");
            let width = args.num_or(7, "line_width", 1.0);
            let poly = PolylineOut {
                points,
                closed,
                colour,
                fill,
                width,
                style,
                forced: args.flag(usize::MAX, "force_overlay", false),
            };
            Ok(Value::Handle(
                "polyline",
                kept(&mut run.out.polylines, poly),
            ))
        }
        "delete" => {
            if let Some(Value::Handle("polyline", id)) = args.get(0, "id") {
                if let Some(slot) = run.out.polylines.get_mut(id) {
                    *slot = None;
                }
            }
            Ok(Value::Na)
        }
        _ => {
            run.unsupported("polyline", name);
            Ok(Value::Na)
        }
    }
}
