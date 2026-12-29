//! Built-in names and functions besides `ta.*`.
use crate::{
    library::colours::{colour_call, named_colour},
    library::drawings::drawings,
    library::ta,
    library::text::string,
    output::outputs::{input, plot, shape},
    run::eval::{mix, Args, Done, Run, Value},
    Edge, FillOut, HlineOut,
};
use std::rc::Rc;

pub fn arithmetic(op: &str, a: &Value, b: &Value) -> Value {
    match op {
        "+" if matches!(a, Value::Text(_)) || matches!(b, Value::Text(_)) => {
            Value::Text(Rc::from(format!("{}{}", a.text(), b.text()).as_str()))
        }
        "==" => Value::Bool(crate::run::eval::same(a, b)),
        "!=" => Value::Bool(!crate::run::eval::same(a, b)),
        "and" => Value::Bool(a.truth() && b.truth()),
        "or" => Value::Bool(a.truth() || b.truth()),
        _ => {
            let (x, y) = (a.num(), b.num());
            match op {
                "+" => Value::Num(x + y),
                "-" => Value::Num(x - y),
                "*" => Value::Num(x * y),
                "/" => Value::Num(if y == 0.0 { f64::NAN } else { x / y }),
                "%" => Value::Num(x % y),
                "<" => Value::Bool(x < y),
                ">" => Value::Bool(x > y),
                "<=" => Value::Bool(x <= y),
                ">=" => Value::Bool(x >= y),
                _ => Value::Na,
            }
        }
    }
}

pub(crate) fn text(value: &str) -> Value {
    Value::Text(Rc::from(value))
}

pub fn constant(run: &mut Run, name: &str) -> Option<Value> {
    if let Some(found) = name.strip_prefix("ta.") {
        return ta::variable(run, found);
    }
    if let Some(colour) = name.strip_prefix("color.").and_then(named_colour) {
        return Some(Value::Colour(colour));
    }
    crate::run::environment::constant(run, name)
}

pub(crate) fn word(args: &Args, at: usize, name: &str, usual: &str) -> String {
    match args.get(at, name) {
        Some(Value::Text(found)) => {
            let found = found.to_string();
            found
                .split_once('.')
                .map_or(found.clone(), |(_, rest)| rest.to_string())
        }
        _ => usual.to_string(),
    }
}

fn math(name: &str, args: &Args) -> Option<Value> {
    let x = args.num(0, "number");
    let all = || args.list.iter().map(Value::num);
    Some(Value::Num(match name {
        "abs" => x.abs(),
        "ceil" => x.ceil(),
        "floor" => x.floor(),
        "round" => {
            let places = args.num_or(1, "precision", 0.0);
            let scale = 10f64.powi(places as i32);
            (x * scale).round() / scale
        }
        "sqrt" => x.sqrt(),
        "pow" => x.powf(args.num(1, "exponent")),
        "log" => x.ln(),
        "log10" => x.log10(),
        "exp" => x.exp(),
        "sign" => {
            if x > 0.0 {
                1.0
            } else if x < 0.0 {
                -1.0
            } else {
                0.0
            }
        }
        // Like Pine, one `na` among the numbers makes the answer `na`.
        "max" => all()
            .reduce(|a, b| {
                if a.is_nan() || b.is_nan() {
                    f64::NAN
                } else {
                    a.max(b)
                }
            })
            .unwrap_or(f64::NAN),
        "min" => all()
            .reduce(|a, b| {
                if a.is_nan() || b.is_nan() {
                    f64::NAN
                } else {
                    a.min(b)
                }
            })
            .unwrap_or(f64::NAN),
        "avg" => all().sum::<f64>() / args.list.len() as f64,
        "sin" => x.sin(),
        "cos" => x.cos(),
        "tan" => x.tan(),
        "asin" => x.asin(),
        "acos" => x.acos(),
        "atan" => x.atan(),
        "todegrees" => x.to_degrees(),
        "toradians" => x.to_radians(),
        "round_to_mintick" => x,
        _ => return None,
    }))
}

/// `math.random(min, max, seed)`: the same number for the same call on the same bar, so a
/// script draws the same picture every time it runs.
fn random(run: &Run, args: &Args) -> f64 {
    let low = args.num_or(0, "min", 0.0);
    let high = args.num_or(1, "max", 1.0);
    let seed = args.num_or(2, "seed", 0.0);
    let mut x = mix(mix(args.key, run.bar as u64), seed.to_bits());
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    let share = (x >> 11) as f64 / (1u64 << 53) as f64;
    low + share * (high - low)
}

pub fn call(run: &mut Run, name: &str, args: Args) -> Done<Value> {
    if let Some(found) = name.strip_prefix("ta.") {
        if let Some(value) = ta::call(run, found, args) {
            return value;
        }
        return run.fail(format!("ta.{found} is not supported"));
    }
    if let Some(found) = name.strip_prefix("math.") {
        if found == "random" {
            return Ok(Value::Num(random(run, &args)));
        }
        if found == "sum" {
            let length = args.num(1, "length").max(1.0) as usize;
            let value = ta::sum(run, args.key, args.num(0, "source"), length);
            return Ok(Value::Num(value));
        }
        return match math(found, &args) {
            Some(value) => Ok(value),
            None => run.fail(format!("math.{found} is not supported")),
        };
    }
    if let Some(found) = name.strip_prefix("str.") {
        return match string(run, found, &args) {
            Some(value) => Ok(value),
            None => run.fail(format!("str.{found} is not supported")),
        };
    }
    if let Some(found) = name.strip_prefix("color.") {
        return match colour_call(found, &args) {
            Some(value) => Ok(value),
            None => run.fail(format!("color.{found} is not supported")),
        };
    }
    if let Some(found) = name.strip_prefix("array.") {
        return super::arrays::call(run, found, args);
    }
    if let Some(found) = name.strip_prefix("matrix.") {
        return super::matrix::matrix(run, found, args);
    }
    if let Some(found) = name.strip_prefix("map.") {
        return super::extra::map(run, found, args);
    }
    if let Some(found) = name.strip_prefix("table.") {
        return super::tables::table(run, found, args);
    }
    if let Some(found) = name.strip_prefix("chart.point.") {
        return super::extra::chart_point(run, found, args);
    }
    if let Some(found) = name.strip_prefix("polyline.") {
        return super::extra::polyline(run, found, args);
    }
    if let Some(found) = name.strip_prefix("zt.position.") {
        return super::drawings::zt_position(run, found, args);
    }
    if let Some(found) = name.strip_prefix("strategy.") {
        return super::strategy::strategy(run, found, args);
    }
    if let Some(found) = name.strip_prefix("input.") {
        // Older names for the same inputs.
        let kind = match found {
            "resolution" => "timeframe",
            "integer" => "int",
            other => other,
        };
        return input(run, kind, args);
    }
    if let Some(found) = drawings(run, name, args_clone(&args)) {
        return found;
    }
    if let Some(found) = crate::run::environment::call(run, name, &args) {
        return found;
    }
    if name.starts_with("alert") || name.starts_with("log.") || name.starts_with("runtime.") {
        return Ok(Value::Na);
    }
    match name {
        "indicator" | "study" | "strategy" | "library" => {
            let declaration = &mut run.out.declaration;
            declaration.kind = if name == "study" {
                "indicator".into()
            } else {
                name.into()
            };
            declaration.title = args.text(0, "title").unwrap_or("Pine Script".into());
            declaration.short = args.text(1, "shorttitle").unwrap_or_default();
            declaration.overlay = args.flag(2, "overlay", false);
            declaration.timeframe = args.text(7, "timeframe").unwrap_or_default();
            declaration.timeframe_gaps = args.flag(8, "timeframe_gaps", true);
            if let Some(val) = args.get(usize::MAX, "max_positions_count") {
                match val {
                    Value::Num(n) if n.is_finite() => {
                        declaration.max_positions_count = (n.round() as i64).clamp(1, 500) as usize;
                    }
                    Value::Na => {}
                    _ => {
                        return run.fail("max_positions_count must be an integer (1..500)");
                    }
                }
            }
            if name == "strategy" {
                super::strategy::declare(run, &args);
            }
            Ok(Value::Na)
        }
        "input" => {
            let kind = match (args.get(0, "defval"), &args.source) {
                (_, Some(source)) if run.series(source, 0).is_some() => "source",
                (Some(Value::Bool(_)), _) => "bool",
                (Some(Value::Num(n)), _) if n.fract() == 0.0 => "int",
                (Some(Value::Num(_)), _) => "float",
                (Some(Value::Colour(_)), _) => "color",
                _ => "string",
            };
            input(run, kind, args)
        }
        "plot" => plot(run, args),
        "plotshape" => shape(run, "shape", args),
        "plotchar" => shape(run, "char", args),
        "plotarrow" => shape(run, "arrow", args),
        "plotcandle" => crate::output::outputs::candle_plot(run, false, args),
        "plotbar" => crate::output::outputs::candle_plot(run, true, args),
        "hline" => {
            let count = run.out.hlines.len();
            let index = *run.plots_seen.entry(mix(args.key, 0x41)).or_insert(count);
            if index == count {
                run.out.hlines.push(HlineOut {
                    price: args.num(0, "price"),
                    title: args.text(1, "title").unwrap_or_default(),
                    colour: args.colour(2, "color").unwrap_or(0x787b86ff),
                    style: word(&args, 3, "linestyle", "style_dashed"),
                    width: args.num_or(4, "linewidth", 0.5),
                });
            }
            Ok(Value::Handle("hline", index))
        }
        "bgcolor" | "barcolor" => {
            let colour = args.colour(0, "color");
            let offset = args.num_or(1, "offset", 0.0) as i64;
            let bar = run.bar as i64 + offset;
            let forced = args.flag(usize::MAX, "force_overlay", false);
            let list = if name == "bgcolor" && forced {
                &mut run.out.forced_backgrounds
            } else if name == "bgcolor" {
                &mut run.out.backgrounds
            } else {
                &mut run.out.bar_colours
            };
            if let Some(slot) = usize::try_from(bar).ok().and_then(|at| list.get_mut(at)) {
                *slot = colour;
            }
            Ok(Value::Na)
        }
        "fill" => {
            let edge = |value: Option<Value>| match value {
                Some(Value::Handle("plot", at)) => Some(Edge::Plot(at)),
                Some(Value::Handle("hline", at)) => Some(Edge::Hline(at)),
                _ => None,
            };
            let (Some(a), Some(b)) = (edge(args.get(0, "plot1")), edge(args.get(1, "plot2")))
            else {
                return Ok(Value::Na);
            };
            let colour = args.colour(2, "color");
            let bars = run.candles.len();
            let at = match run
                .out
                .fills
                .iter()
                .position(|one| one.a == a && one.b == b)
            {
                Some(at) => at,
                None => {
                    run.out.fills.push(FillOut {
                        a,
                        b,
                        colours: vec![None; bars],
                    });
                    run.out.fills.len() - 1
                }
            };
            run.out.fills[at].colours[run.bar] = colour;
            Ok(Value::Na)
        }
        "na" => Ok(Value::Bool(args.get(0, "x").is_none_or(|one| one.is_na()))),
        "nz" => {
            let value = args.get(0, "source").unwrap_or_default();
            if value.is_na() {
                Ok(args.get(1, "replacement").unwrap_or(Value::Num(0.0)))
            } else {
                Ok(value)
            }
        }
        "fixnan" => {
            let value = args.num(0, "source");
            let state = run.states.entry(args.key).or_default();
            if !value.is_nan() {
                state.now = value;
                return Ok(Value::Num(value));
            }
            Ok(if state.last.is_none() && state.now == 0.0 {
                Value::Na
            } else {
                Value::Num(state.now)
            })
        }
        "int" => Ok(Value::Num(args.num(0, "x").trunc())),
        "float" => Ok(Value::Num(args.num(0, "x"))),
        "bool" => Ok(Value::Bool(args.get(0, "x").is_some_and(|one| one.truth()))),
        "string" => Ok(text(
            &args.get(0, "x").map(|one| one.text()).unwrap_or_default(),
        )),
        "color" => Ok(args.get(0, "x").unwrap_or_default()),
        "runtime.error" => run.fail(args.text(0, "message").unwrap_or("Runtime error".into())),
        "max_bars_back" | "log.info" | "log.warning" | "log.error" => Ok(Value::Na),
        _ => run.fail(format!("Unknown function '{name}'")),
    }
}

fn args_clone(args: &Args) -> Args {
    Args {
        list: args.list.clone(),
        named: args.named.clone(),
        source: args.source.clone(),
        key: args.key,
    }
}
