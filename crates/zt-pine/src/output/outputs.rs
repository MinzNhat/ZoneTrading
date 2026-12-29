//! `input.*`, `plot`, `plotshape` and friends: what a script shows besides drawings.
use crate::{
    library::builtins::{text, word},
    library::colours::{colour_text, read_colour_text},
    run::eval::{Args, Done, Run, Value},
    CandlePlotOut, InputSpec, PlotOut, PlotStyle, ShapeOut,
};
use serde_json::Value as Json;

pub(crate) fn input(run: &mut Run, kind: &str, args: Args) -> Done<Value> {
    let usual = args.get(0, "defval").unwrap_or_default();
    let title = args.text(1, "title").unwrap_or_default();
    let seen = run.inputs_seen.len();
    let ordinal = *run.inputs_seen.entry(args.key).or_insert(seen);
    let id = format!(
        "{kind}:{}:{ordinal}",
        if title.is_empty() { "input" } else { &title }
    );
    let source = (kind == "source").then(|| args.source.clone().unwrap_or("close".into()));
    if !run.out.inputs.iter().any(|one| one.id == id) {
        let mut options: Vec<Json> = match args.get(usize::MAX, "options") {
            Some(Value::Tuple(all)) => all.iter().map(to_json).collect(),
            Some(Value::List(all)) => all.borrow().iter().map(to_json).collect(),
            _ => Vec::new(),
        };
        // An enum input offers every member of its enum unless it lists some.
        if kind == "enum" && options.is_empty() {
            let usual_text = to_json(&usual);
            let found = run.enum_titles.iter().find(|titles| {
                titles
                    .iter()
                    .any(|one| Json::String(one.clone()) == usual_text)
            });
            if let Some(titles) = found {
                options = titles.iter().cloned().map(Json::String).collect();
            }
        }
        let number = |name| {
            args.get(usize::MAX, name)
                .map(|one| one.num())
                .filter(|n| !n.is_nan())
        };
        run.out.inputs.push(InputSpec {
            id: id.clone(),
            kind: kind.to_string(),
            title,
            usual: if kind == "source" {
                Json::Null
            } else {
                to_json(&usual)
            },
            source: source.clone(),
            group: args.text(usize::MAX, "group"),
            tooltip: args.text(usize::MAX, "tooltip"),
            min: number("minval"),
            max: number("maxval"),
            step: number("step"),
            options,
        });
    }
    let saved = run.saved.get(&id).cloned();
    Ok(match kind {
        "source" => {
            let name = match &saved {
                Some(Json::String(name)) => name.clone(),
                _ => source.unwrap_or("close".into()),
            };
            run.series(&name, 0).unwrap_or(usual)
        }
        _ => match saved {
            Some(Json::Number(n)) => {
                let n = n.as_f64().unwrap_or(f64::NAN);
                Value::Num(if kind == "int" { n.trunc() } else { n })
            }
            Some(Json::Bool(on)) => Value::Bool(on),
            Some(Json::String(found)) if kind == "color" => {
                read_colour_text(&found).map_or(usual, Value::Colour)
            }
            Some(Json::String(found)) => text(&found),
            _ => usual,
        },
    })
}

pub(crate) fn plot_index(run: &mut Run, key: u64, title: String, style: PlotStyle) -> usize {
    let count = run.out.plots.len();
    let bars = run.candles.len();
    let at = *run.plots_seen.entry(key).or_insert(count);
    if at == count {
        run.out.plots.push(PlotOut {
            title,
            values: vec![f64::NAN; bars],
            colours: vec![None; bars],
            width: 0.5,
            style,
            offset: 0,
            shown: true,
            histbase: 0.0,
            forced: false,
        });
    }
    at
}

pub(crate) fn plot(run: &mut Run, args: Args) -> Done<Value> {
    let value = args.num(0, "series");
    let title = args
        .text(1, "title")
        .unwrap_or_else(|| format!("Plot {}", run.out.plots.len() + 1));
    let style = match word(&args, usize::MAX, "style", "style_line").as_str() {
        "style_stepline" | "style_stepline_diamond" => PlotStyle::Step,
        "style_histogram" => PlotStyle::Histogram,
        "style_columns" => PlotStyle::Columns,
        "style_circles" => PlotStyle::Circles,
        "style_cross" => PlotStyle::Cross,
        "style_area" | "style_areabr" => PlotStyle::Area,
        _ => PlotStyle::Line,
    };
    let at = plot_index(run, args.key, title, style);
    let bar = run.bar;
    let colour = match args.get(2, "color") {
        Some(Value::Colour(c)) => Some(c),
        Some(Value::Na) => None,
        _ => Some(0x2962ffff),
    };
    let shown = !matches!(word(&args, usize::MAX, "display", "all").as_str(), "none");
    let one = &mut run.out.plots[at];
    one.values[bar] = value;
    one.colours[bar] = colour;
    one.width = args.num_or(3, "linewidth", 0.5);
    one.offset = args.num_or(usize::MAX, "offset", 0.0) as i64;
    one.shown = shown;
    one.histbase = args.num_or(usize::MAX, "histbase", 0.0);
    one.forced = args.flag(usize::MAX, "force_overlay", false);
    Ok(Value::Handle("plot", at))
}

pub(crate) fn shape(run: &mut Run, kind: &str, args: Args) -> Done<Value> {
    let series = args.get(0, "series").unwrap_or_default();
    let place = word(&args, usize::MAX, "location", "abovebar");
    let hit = match &series {
        Value::Bool(on) => *on,
        Value::Num(n) => !n.is_nan() && (*n != 0.0 || place == "absolute"),
        _ => false,
    };
    if !hit {
        return Ok(Value::Na);
    }
    let shape = match kind {
        "char" => args.text(2, "char").unwrap_or("★".into()),
        "arrow" => {
            if series.num() >= 0.0 {
                "arrowup".into()
            } else {
                "arrowdown".into()
            }
        }
        _ => word(&args, 2, "style", "xcross"),
    };
    let colour = args.colour(usize::MAX, "color").unwrap_or(0x2962ffff);
    let offset = args.num_or(usize::MAX, "offset", 0.0) as i64;
    let bar = (run.bar as i64 + offset).max(0) as usize;
    run.out.shapes.push(ShapeOut {
        bar,
        place,
        price: series.num(),
        shape,
        text: args.text(usize::MAX, "text").unwrap_or_default(),
        colour,
        text_colour: args.colour(usize::MAX, "textcolor").unwrap_or(colour),
        size: word(&args, usize::MAX, "size", "auto"),
        forced: args.flag(usize::MAX, "force_overlay", false),
    });
    Ok(Value::Na)
}

pub(crate) fn to_json(value: &Value) -> Json {
    match value {
        Value::Num(n) if n.is_nan() => Json::Null,
        Value::Num(n) if n.fract() == 0.0 && n.abs() < 9e15 => Json::from(*n as i64),
        Value::Num(n) => Json::from(*n),
        Value::Bool(on) => Json::from(*on),
        Value::Text(t) => Json::from(t.to_string()),
        Value::Colour(c) => Json::from(colour_text(*c)),
        _ => Json::Null,
    }
}

/// `plotcandle(open, high, low, close, title, color, wickcolor, editable, show_last,
/// bordercolor)` and `plotbar(open, high, low, close, title, color)`.
pub(crate) fn candle_plot(run: &mut Run, as_bars: bool, args: Args) -> Done<Value> {
    let bars = run.candles.len();
    let count = run.out.candle_plots.len();
    let at = *run
        .plots_seen
        .entry(crate::run::eval::mix(args.key, 0xca))
        .or_insert(count);
    if at == count {
        run.out.candle_plots.push(CandlePlotOut {
            title: args.text(4, "title").unwrap_or_default(),
            bars: vec![None; bars],
            colours: vec![None; bars],
            wicks: vec![None; bars],
            borders: vec![None; bars],
            as_bars,
            forced: args.flag(usize::MAX, "force_overlay", false),
        });
    }
    let values = [
        args.num(0, "open"),
        args.num(1, "high"),
        args.num(2, "low"),
        args.num(3, "close"),
    ];
    let bar = run.bar;
    let colour = args.colour(5, "color").unwrap_or(0x2962ffff);
    let one = &mut run.out.candle_plots[at];
    if values.iter().all(|v| v.is_finite()) && bar < bars {
        one.bars[bar] = Some(values);
        one.colours[bar] = Some(colour);
        one.wicks[bar] = Some(args.colour(6, "wickcolor").unwrap_or(colour));
        one.borders[bar] = Some(args.colour(9, "bordercolor").unwrap_or(colour));
    }
    Ok(Value::Na)
}
