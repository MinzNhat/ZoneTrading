//! Zoni drawing items, viewport wave planning, building, and updating.
use super::*;

/// Zoom/scroll viewport focus request.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusArea {
    /// Left edge, seconds since 1970.
    pub from_time: f64,
    /// Right edge, seconds since 1970.
    pub to_time: f64,
    /// Lowest price to show; `None` keeps the chart's own scale.
    pub low: Option<f64>,
    /// Highest price to show; `None` keeps the chart's own scale.
    pub high: Option<f64>,
}

/// One validated drawing item for `draw`.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawItem {
    /// A rectangle between two times and two prices.
    Zone {
        /// Left edge, seconds since 1970.
        from_time: f64,
        /// Right edge, seconds since 1970; `None` with `extend_right`.
        to_time: Option<f64>,
        /// Runs on to the right instead of ending at `to_time`.
        extend_right: bool,
        /// Top price.
        top: f64,
        /// Bottom price.
        bottom: f64,
        /// Text written on it.
        label: Option<String>,
        /// Colour, `#rrggbb`; `None` is Zoni's own.
        color: Option<String>,
        /// Fill opacity, 0 to 1.
        opacity: Option<f64>,
        /// Bars it reaches past the newest candle; `None` is the usual 15, 0 turns it off.
        extend_bars: Option<u32>,
        /// Font size of its text in pixels; `None` is 7.
        font_size: Option<f64>,
        /// Extra validated style, text, timeframe visibility, and tool-specific settings.
        extras: Map<String, Value>,
    },
    /// A horizontal level such as a previous day high.
    Level {
        /// Price of the level.
        price: f64,
        /// Where it starts, seconds since 1970; `None` is the start of the visible candles.
        from_time: Option<f64>,
        /// Text written on it.
        label: Option<String>,
        /// Colour, `#rrggbb`; `None` is Zoni's own.
        color: Option<String>,
        /// `solid`, `dashed` or `dotted`.
        style: Option<String>,
        /// Bars it reaches past the newest candle; `None` is the usual 15, 0 turns it off.
        extend_bars: Option<u32>,
        /// Font size of its text in pixels; `None` is 7.
        font_size: Option<f64>,
        /// Extra validated style, text, timeframe visibility, and tool-specific settings.
        extras: Map<String, Value>,
    },
    /// A trendline through two points.
    Trendline {
        /// Time of the first point, seconds since 1970.
        t1: f64,
        /// Price of the first point.
        p1: f64,
        /// Time of the second point, seconds since 1970.
        t2: f64,
        /// Price of the second point.
        p2: f64,
        /// Which ends run on: `none`, `left`, `right` or `both`.
        extend: Option<String>,
        /// Text written on it.
        label: Option<String>,
        /// Colour, `#rrggbb`; `None` is Zoni's own.
        color: Option<String>,
        /// Bars it reaches past the newest candle; `None` is the usual 15, 0 turns it off.
        extend_bars: Option<u32>,
        /// Font size of its text in pixels; `None` is 7.
        font_size: Option<f64>,
        /// Extra validated style, text, timeframe visibility, and tool-specific settings.
        extras: Map<String, Value>,
    },
    /// A Fibonacci retracement from one point to another.
    Fib {
        /// Time of the first point, seconds since 1970.
        t1: f64,
        /// Price of the first point.
        p1: f64,
        /// Time of the second point, seconds since 1970.
        t2: f64,
        /// Price of the second point.
        p2: f64,
        /// Ratios to draw, such as 0.5 and 0.618; `None` is the tool's own set.
        levels: Option<Vec<f64>>,
        /// Colour, `#rrggbb`; `None` is Zoni's own.
        color: Option<String>,
        /// Bars it reaches past the newest candle; `None` is the usual 15, 0 turns it off.
        extend_bars: Option<u32>,
        /// Font size of its text in pixels; `None` is 7.
        font_size: Option<f64>,
        /// Extra validated style, text, timeframe visibility, and tool-specific settings.
        extras: Map<String, Value>,
    },
    /// Text at one point.
    Text {
        /// Time of the point, seconds since 1970.
        time: f64,
        /// Price of the point.
        price: f64,
        /// The text.
        text: String,
        /// Colour, `#rrggbb`; `None` is Zoni's own.
        color: Option<String>,
        /// Font size of its text in pixels; `None` is 7.
        font_size: Option<f64>,
        /// Extra validated style, text, timeframe visibility, and tool-specific settings.
        extras: Map<String, Value>,
    },
    /// A long or short position plan: a drawing, never an order.
    Position {
        /// `long` or `short`.
        side: String,
        /// Entry price.
        entry: f64,
        /// Stop price.
        stop: f64,
        /// Target price.
        target: f64,
        /// Where the plan starts, seconds since 1970.
        from_time: f64,
        /// Where it ends, seconds since 1970; `None` is the tool's own length.
        to_time: Option<f64>,
        /// Kept as given but never used: a position keeps its own length.
        extend_bars: Option<u32>,
        /// Font size of its text in pixels; `None` is 7.
        font_size: Option<f64>,
        /// Extra validated style, text, timeframe visibility, and tool-specific settings.
        extras: Map<String, Value>,
    },
    /// An arrow marking one candle.
    Arrow {
        /// Time of the candle, seconds since 1970.
        time: f64,
        /// Price the arrow points at.
        price: f64,
        /// `up` or `down`.
        direction: String,
        /// Text written by the arrow.
        text: Option<String>,
        /// Colour, `#rrggbb`; `None` is Zoni's own.
        color: Option<String>,
        /// Font size of its text in pixels; `None` is 7.
        font_size: Option<f64>,
        /// Extra validated style, text, timeframe visibility, and tool-specific settings.
        extras: Map<String, Value>,
    },
    /// Any tool of the drawing rail, by its id and its points `(time, price)`: the chart
    /// builds it as the tool itself would (see `analysis_tools`).
    Tool {
        /// Id of the tool, as `drawing_tools` lists them.
        tool: String,
        /// Its points as (time in seconds since 1970, price).
        points: Vec<(f64, f64)>,
        /// Text of tools that take some.
        text: Option<String>,
        /// Colour, `#rrggbb`; `None` is Zoni's own.
        color: Option<String>,
        /// Bars it reaches past the newest candle; `None` is the usual 15, 0 turns it off.
        extend_bars: Option<u32>,
        /// Font size of its text in pixels; `None` is 7.
        font_size: Option<f64>,
        /// Extra validated style, text, timeframe visibility, and tool-specific settings.
        extras: Map<String, Value>,
    },
}

impl DrawItem {
    /// Tool ID in the drawing rail corresponding to this item.
    /// Key levels / PDH / PDL default to a horizontal trendline with current-bar extension
    /// unless `extend_bars` is explicitly disabled (`Some(0)`).
    pub fn tool_id(&self) -> &'static str {
        match self {
            Self::Zone { .. } => "rectangle",
            Self::Level {
                from_time,
                extend_bars,
                ..
            } => {
                if *extend_bars != Some(0) {
                    "trendline"
                } else if from_time.is_some() {
                    "horizontal-ray"
                } else {
                    "horizontal"
                }
            }
            Self::Trendline { .. } => "trendline",
            Self::Fib { .. } => "fibonacci",
            Self::Text { .. } => "text",
            Self::Position { side, .. } if side == "short" => "short-position",
            Self::Position { .. } => "long-position",
            Self::Arrow { direction, .. } if direction == "down" || direction == "bearish" => {
                "arrow-down"
            }
            Self::Arrow { .. } => "arrow-up",
            Self::Tool { tool, .. } => zt_core::drawings::Tool::of(tool)
                .map(|one| one.id)
                .unwrap_or("trendline"),
        }
    }

    /// Desired "Extend from current bar" offset, or `None` when disabled or unsupported.
    pub fn wants_extend_bars(&self) -> Option<u32> {
        let raw = match self {
            Self::Zone { extend_bars, .. }
            | Self::Level { extend_bars, .. }
            | Self::Trendline { extend_bars, .. }
            | Self::Fib { extend_bars, .. }
            | Self::Tool { extend_bars, .. } => *extend_bars,
            // A trade plan keeps its own length: it never runs on with the newest bar.
            Self::Position { .. } | Self::Text { .. } | Self::Arrow { .. } => return None,
        };
        match raw {
            Some(0) => None,
            Some(n) => Some(n.min(5_000)),
            // Rays and extended lines already run on: they stop only when asked to.
            None if self.runs_on() => None,
            None => Some(DEFAULT_ZONI_EXTEND_BARS),
        }
    }

    /// A ray, extended line or horizontal ray, or a trendline extended on its right.
    fn runs_on(&self) -> bool {
        match self {
            Self::Tool { tool, .. } => zt_core::drawings::Tool::of(tool)
                .is_some_and(|one| matches!(one.id, "ray" | "extended" | "horizontal-ray")),
            Self::Trendline { extend, .. } => {
                matches!(extend.as_deref(), Some("right" | "both"))
            }
            _ => false,
        }
    }

    /// Font size in px for this item (defaults to `DEFAULT_ZONI_FONT_SIZE` = 7px).
    pub fn font_size_px(&self) -> f64 {
        let raw = match self {
            Self::Zone { font_size, .. }
            | Self::Level { font_size, .. }
            | Self::Trendline { font_size, .. }
            | Self::Fib { font_size, .. }
            | Self::Text { font_size, .. }
            | Self::Position { font_size, .. }
            | Self::Arrow { font_size, .. }
            | Self::Tool { font_size, .. } => *font_size,
        };
        raw.filter(|v| v.is_finite())
            .unwrap_or(DEFAULT_ZONI_FONT_SIZE)
            .clamp(6.0, 72.0)
    }

    /// Primary anchor `(t1, p1)` and secondary anchor `(t2, p2)` for Zoni cursor drag animation.
    pub fn anchors(&self, fallback_t1: f64, fallback_t2: f64) -> ((f64, f64), (f64, f64)) {
        match self {
            Self::Zone {
                from_time,
                to_time,
                top,
                bottom,
                ..
            } => (
                (*from_time, *top),
                (to_time.unwrap_or(fallback_t2), *bottom),
            ),
            Self::Level {
                price,
                from_time,
                extend_bars,
                ..
            } => {
                let t1 = from_time.unwrap_or(fallback_t1);
                if *extend_bars != Some(0) {
                    let t2 = if fallback_t2 > t1 {
                        t1 + ((fallback_t2 - t1) * 0.35).max(1.0)
                    } else {
                        fallback_t2
                    };
                    ((t1, *price), (t2, *price))
                } else {
                    ((t1, *price), (t1, *price))
                }
            }
            Self::Trendline { t1, p1, t2, p2, .. } | Self::Fib { t1, p1, t2, p2, .. } => {
                ((*t1, *p1), (*t2, *p2))
            }
            Self::Text { time, price, .. } | Self::Arrow { time, price, .. } => {
                ((*time, *price), (*time, *price))
            }
            Self::Position {
                entry,
                target,
                from_time,
                to_time,
                ..
            } => (
                (*from_time, *entry),
                (to_time.unwrap_or(fallback_t2), *target),
            ),
            Self::Tool { points, .. } => {
                let first = points.first().copied().unwrap_or((fallback_t1, 0.0));
                (first, points.last().copied().unwrap_or(first))
            }
        }
    }

    /// Price min/max touched by this item (used for viewport wave framing).
    pub fn price_bounds(&self) -> (f64, f64) {
        match self {
            Self::Zone { top, bottom, .. } => (top.min(*bottom), top.max(*bottom)),
            Self::Level { price, .. } | Self::Text { price, .. } | Self::Arrow { price, .. } => {
                (*price, *price)
            }
            Self::Trendline { p1, p2, .. } | Self::Fib { p1, p2, .. } => (p1.min(*p2), p1.max(*p2)),
            Self::Position {
                entry,
                stop,
                target,
                ..
            } => (entry.min(*stop).min(*target), entry.max(*stop).max(*target)),
            Self::Tool { points, .. } => points.iter().fold(
                (f64::INFINITY, f64::NEG_INFINITY),
                |(low, high), (_, price)| (low.min(*price), high.max(*price)),
            ),
        }
    }

    /// Optional custom colour explicitly specified by MCP (differs from tool default).
    pub fn custom_color(&self) -> Option<&str> {
        let col = match self {
            Self::Zone { color, .. }
            | Self::Level { color, .. }
            | Self::Trendline { color, .. }
            | Self::Fib { color, .. }
            | Self::Text { color, .. }
            | Self::Arrow { color, .. }
            | Self::Tool { color, .. } => color.as_deref(),
            Self::Position { .. } => None,
        };
        col.map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("#2962ff"))
    }

    /// Extra validated style, text, timeframe visibility, and tool-specific settings.
    pub fn extras(&self) -> &Map<String, Value> {
        match self {
            Self::Zone { extras, .. }
            | Self::Level { extras, .. }
            | Self::Trendline { extras, .. }
            | Self::Fib { extras, .. }
            | Self::Text { extras, .. }
            | Self::Position { extras, .. }
            | Self::Arrow { extras, .. }
            | Self::Tool { extras, .. } => extras,
        }
    }

    /// Optional text label to animate typing after releasing the drag.
    pub fn label_text(&self) -> Option<&str> {
        match self {
            Self::Zone { label, .. }
            | Self::Level { label, .. }
            | Self::Trendline { label, .. } => label.as_deref().filter(|s| !s.is_empty()),
            Self::Text { text, .. } => (!text.is_empty()).then_some(text.as_str()),
            Self::Arrow { text, .. } | Self::Tool { text, .. } => {
                text.as_deref().filter(|s| !s.is_empty())
            }
            _ => None,
        }
    }
}

/// One synchronized viewport wave of drawing items whose anchors fit inside `focus`.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewportWave {
    /// Where the chart scrolls and zooms to before this wave.
    pub focus: FocusArea,
    /// Indices into the original item slice.
    pub indices: Vec<usize>,
}

/// Partitions `items` into viewport waves so nearby items share ONE smooth pan/zoom
/// and no cursor ever draws outside the visible chart area.
pub fn plan_viewport_waves(
    items: &[&DrawItem],
    candles: &[Candle],
    bar_seconds: i64,
    replay_now: Option<i64>,
    max_span_bars: f64,
) -> Vec<ViewportWave> {
    if items.is_empty() || candles.is_empty() {
        return Vec::new();
    }
    let bar = bar_seconds.max(60) as f64;
    let first_t = candles.first().map_or(0.0, |c| c.time.value() as f64);
    let last_t = candles.last().map_or(0.0, |c| c.time.value() as f64);
    let max_t = super::max_future_time(last_t, bar, replay_now, false);
    let fallback_t1 = candles
        .get(candles.len().saturating_sub(20))
        .map_or(first_t, |c| c.time.value() as f64);
    let fallback_t2 = last_t.min(max_t);
    let max_span_secs = max_span_bars.max(20.0) * bar;

    struct Span {
        idx: usize,
        t_min: f64,
        t_max: f64,
        p_min: f64,
        p_max: f64,
    }

    let mut spans: Vec<Span> = items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let ((a_t, _), (b_t, _)) = match item {
                // Every point of a multi-point tool must be in view, not only its ends.
                DrawItem::Tool { points, .. } if !points.is_empty() => {
                    let (low, high) = points.iter().fold(
                        (f64::INFINITY, f64::NEG_INFINITY),
                        |(low, high), (time, _)| (low.min(*time), high.max(*time)),
                    );
                    ((low, 0.0), (high, 0.0))
                }
                _ => item.anchors(fallback_t1, fallback_t2),
            };
            let t1 = a_t.clamp(first_t, max_t);
            let t2 = b_t.clamp(first_t, max_t);
            let (p_min, p_max) = item.price_bounds();
            Span {
                idx,
                t_min: t1.min(t2),
                t_max: t1.max(t2),
                p_min,
                p_max,
            }
        })
        .collect();
    spans.sort_by(|a, b| a.t_min.total_cmp(&b.t_min));

    let mut waves: Vec<ViewportWave> = Vec::new();
    for s in spans {
        if let Some(last) = waves.last_mut() {
            let new_min = last.focus.from_time.min(s.t_min);
            let new_max = last.focus.to_time.max(s.t_max);
            if new_max - new_min <= max_span_secs {
                last.focus.from_time = new_min;
                last.focus.to_time = new_max;
                last.focus.low = Some(last.focus.low.map_or(s.p_min, |v| v.min(s.p_min)));
                last.focus.high = Some(last.focus.high.map_or(s.p_max, |v| v.max(s.p_max)));
                last.indices.push(s.idx);
                continue;
            }
        }
        waves.push(ViewportWave {
            focus: FocusArea {
                from_time: s.t_min,
                to_time: s.t_max.max(s.t_min + bar * 6.0).min(max_t),
                low: Some(s.p_min),
                high: Some(s.p_max),
            },
            indices: vec![s.idx],
        });
    }
    waves
}

/// Clamps `(time, price)` to a screen coordinate strictly inside `plot` with an inset margin.
/// Returns `None` if `raw` is not finite.
pub fn clamp_point_in_plot(
    raw_x: f64,
    raw_y: f64,
    plot_x: f64,
    plot_y: f64,
    plot_w: f64,
    plot_h: f64,
    margin: f64,
) -> Option<(f64, f64)> {
    if !raw_x.is_finite() || !raw_y.is_finite() || plot_w <= 2.0 || plot_h <= 2.0 {
        return None;
    }
    let m = margin.min(plot_w * 0.25).min(plot_h * 0.25).max(0.0);
    let x = raw_x.clamp(plot_x + m, plot_x + plot_w - m);
    let y = raw_y.clamp(plot_y + m, plot_y + plot_h - m);
    Some((x, y))
}

/// Stamps exact MCP anchor & style fields from `target` onto `created` while keeping `created.id()`.
/// Prevents pixel rounding or magnet snapping from drifting saved coordinates.
pub fn stamp_exact_zoni_drawing(created: &Drawing, target: &Drawing) -> Drawing {
    let mut obj = target.value();
    if let Some(map) = obj.as_object_mut() {
        map.insert("id".into(), Value::String(created.id().to_string()));
    }
    Drawing::read(&obj).unwrap_or_else(|| target.clone())
}

/// Collapses multiple mutations from a single Zoni draw batch into at most one mutation per
/// drawing `id`, preserving the original `before` and latest `after` and dropping no-ops.
pub fn coalesce_mutations(all: Vec<Mutation>) -> Vec<Mutation> {
    let mut order: Vec<String> = Vec::new();
    let mut merged: HashMap<String, Mutation> = HashMap::new();
    for m in all {
        if let Some(existing) = merged.get_mut(&m.id) {
            existing.after = m.after;
        } else {
            order.push(m.id.clone());
            merged.insert(m.id.clone(), m);
        }
    }
    order
        .into_iter()
        .filter_map(|id| merged.remove(&id))
        .filter(|m| m.before != m.after)
        .collect()
}

/// Shared read-only bounds and defaults for building one Zoni drawing from a `DrawItem`.
struct DrawBuildCtx {
    last_t: f64,
    bar: f64,
    max_t: f64,
    band: Option<(f64, f64)>,
    replay_now: Option<i64>,
    default_span: f64,
    font_size: f64,
    wanted_extend: Option<u32>,
    recent_anchor: f64,
    tick_size: f64,
}

impl DrawBuildCtx {
    /// Validates that a price falls within the loaded candle band.
    fn check_price(&self, p: f64, name: &str) -> Result<(), String> {
        crate::analysis_checks::check_price_in_band(name, p, self.band)
    }

    /// Validates that a timestamp is positive and within future/replay bounds.
    /// Historical HTF timestamps before the currently loaded LTF bars are allowed because
    /// drawings are shared by symbol across all timeframes.
    fn check_time(&self, t: f64, name: &str, allow_future: bool) -> Result<(), String> {
        if !t.is_finite() || t <= 0.0 {
            return Err(format!(
                "invalid {name} ({t}): must be a positive UTC timestamp"
            ));
        }
        if let Some(r) = self.replay_now {
            if t > r as f64 {
                return Err(format!("invalid {name}: beyond replay cursor"));
            }
        } else if !allow_future && t > self.max_t {
            return Err(format!(
                "invalid {name} ({t}): too far in the future; the latest allowed time is {}",
                self.max_t
            ));
        }
        Ok(())
    }
}

/// Validates a `DrawItem` against loaded candle bounds and builds a persisted `Drawing` tagged
/// with `extensions["zonetrading.author"] = "zoni"`.
pub fn build_zoni_drawing(
    id: String,
    item: &DrawItem,
    candles: &[Candle],
    bar_seconds: i64,
    tick_size: f64,
    replay_now: Option<i64>,
) -> Result<Drawing, String> {
    if candles.is_empty() {
        return Err("Chart has no candle data.".into());
    }
    let first_t = candles.first().map_or(0.0, |c| c.time.value() as f64);
    let last_t = candles.last().map_or(0.0, |c| c.time.value() as f64);
    let bar = bar_seconds.max(60) as f64;
    let max_t = super::max_future_time(last_t, bar, replay_now, false);
    let band = crate::analysis_checks::price_band(candles);
    let ext = json!({ ZONI_AUTHOR_KEY: ZONI_AUTHOR_VALUE });
    let ctx = DrawBuildCtx {
        last_t,
        bar,
        max_t,
        band,
        replay_now,
        default_span: bar * 15.0,
        font_size: item.font_size_px(),
        wanted_extend: item.wants_extend_bars(),
        recent_anchor: candles
            .get(candles.len().saturating_sub(20))
            .map_or(first_t, |c| c.time.value() as f64),
        tick_size,
    };

    let obj = match item {
        // Built by the chart from its points (`analysis_tools::finish_tool_drawing`).
        DrawItem::Tool { tool, .. } => {
            return Err(format!("tool `{tool}` is built by the chart, not here"));
        }
        DrawItem::Zone { .. } => build_zone_json(id, item, &ctx, ext)?,
        DrawItem::Level { .. } => build_level_json(id, item, &ctx, ext)?,
        DrawItem::Trendline { .. } | DrawItem::Fib { .. } => {
            build_trendline_or_fib_json(id, item, &ctx, ext)?
        }
        DrawItem::Text { .. } | DrawItem::Position { .. } | DrawItem::Arrow { .. } => {
            build_mark_or_position_json(id, item, &ctx, ext)?
        }
    };
    let mut built = Drawing::read(&obj).ok_or_else(|| "failed to build drawing".to_string())?;
    apply_drawing_fields(&mut built, item.extras());
    Ok(built)
}

/// Builds the persisted JSON payload for a `DrawItem::Zone` rectangle drawing.
fn build_zone_json(
    id: String,
    item: &DrawItem,
    ctx: &DrawBuildCtx,
    ext: Value,
) -> Result<Value, String> {
    let DrawItem::Zone {
        from_time,
        to_time,
        extend_right,
        top,
        bottom,
        label,
        color,
        opacity,
        ..
    } = item
    else {
        return Err("expected zone draw item".into());
    };
    ctx.check_price(*top, "top")?;
    ctx.check_price(*bottom, "bottom")?;
    ctx.check_time(*from_time, "from_time", false)?;
    let t2 = to_time
        .unwrap_or((*from_time + ctx.default_span).min(ctx.last_t))
        .min(ctx.max_t);
    ctx.check_time(t2, "to_time", true)?;
    let col = color.as_deref().unwrap_or("#2962ff");
    let op = opacity.unwrap_or(0.18).clamp(0.02, 0.85);
    let ext_on = ctx.wanted_extend.is_some();
    let ext_bars = ctx.wanted_extend.unwrap_or(DEFAULT_ZONI_EXTEND_BARS);
    let mut v = json!({
        "id": id,
        "type": "rectangle",
        "time": *from_time,
        "price": top.max(*bottom),
        "time2": t2,
        "price2": top.min(*bottom),
        "color": col,
        "width": 0.5,
        "lineStyle": "solid",
        "fillColor": col,
        "fillOpacity": op,
        "extendRight": if ext_on { false } else { *extend_right },
        "extendFromCurrent": ext_on,
        "extendBars": ext_bars,
        "fontSize": ctx.font_size,
        "textAlign": "right",
        "rectangleSettings": {
            "textPlacement": "inside",
            "textVertical": "middle",
        },
        "extensions": ext,
    });
    if let Some(txt) = label.as_deref().filter(|s| !s.is_empty()) {
        v["text"] = json!(txt);
        v["showLabel"] = json!(true);
    }
    Ok(v)
}

/// Builds the persisted JSON payload for a `DrawItem::Level` horizontal or extended line drawing.
fn build_level_json(
    id: String,
    item: &DrawItem,
    ctx: &DrawBuildCtx,
    ext: Value,
) -> Result<Value, String> {
    let DrawItem::Level {
        price,
        from_time,
        label,
        color,
        style,
        ..
    } = item
    else {
        return Err("expected level draw item".into());
    };
    ctx.check_price(*price, "price")?;
    let col = color.as_deref().unwrap_or("#f59e0b");
    let ls = match style.as_deref() {
        Some("solid") => "solid",
        Some("dotted") => "dotted",
        _ => "dashed",
    };
    if let Some(ext_bars) = ctx.wanted_extend {
        // PDH/PDL and key levels: horizontal trendline + extendFromCurrent (default 15),
        // right-aligned 7px label instead of an infinite horizontal line.
        let t1 = match from_time {
            Some(t) => {
                ctx.check_time(*t, "from_time", false)?;
                *t
            }
            None => ctx.recent_anchor,
        };
        let t2 = (t1 + ctx.bar * 4.0).min(ctx.max_t).max(t1);
        let mut v = json!({
            "id": id,
            "type": "trendline",
            "time": t1,
            "price": *price,
            "time2": t2,
            "price2": *price,
            "color": col,
            "width": 0.5,
            "lineStyle": ls,
            "extendRight": false,
            "extendFromCurrent": true,
            "extendBars": ext_bars,
            "fontSize": ctx.font_size,
            "textAlign": "right",
            "textPosition": "above",
            "extensions": ext,
        });
        if let Some(txt) = label.as_deref().filter(|s| !s.is_empty()) {
            v["text"] = json!(txt);
            v["showLabel"] = json!(true);
        }
        Ok(v)
    } else {
        let (kind, t) = match from_time {
            Some(t) => {
                ctx.check_time(*t, "from_time", false)?;
                ("horizontal-ray", *t)
            }
            None => ("horizontal", ctx.last_t),
        };
        let mut v = json!({
            "id": id,
            "type": kind,
            "time": t,
            "price": *price,
            "color": col,
            "width": 0.5,
            "lineStyle": ls,
            "fontSize": ctx.font_size,
            "textAlign": "right",
            "extensions": ext,
        });
        if let Some(txt) = label.as_deref().filter(|s| !s.is_empty()) {
            v["text"] = json!(txt);
            v["showLabel"] = json!(true);
        }
        Ok(v)
    }
}

/// Builds the persisted JSON payload for a `DrawItem::Trendline` or `DrawItem::Fib` drawing.
fn build_trendline_or_fib_json(
    id: String,
    item: &DrawItem,
    ctx: &DrawBuildCtx,
    ext: Value,
) -> Result<Value, String> {
    match item {
        DrawItem::Trendline {
            t1,
            p1,
            t2,
            p2,
            extend,
            label,
            color,
            ..
        } => {
            ctx.check_price(*p1, "p1")?;
            ctx.check_price(*p2, "p2")?;
            ctx.check_time(*t1, "t1", false)?;
            let t2_clamped = t2.min(ctx.max_t);
            ctx.check_time(t2_clamped, "t2", true)?;
            let col = color.as_deref().unwrap_or("#2962ff");
            let ext_on = ctx.wanted_extend.is_some();
            let ext_bars = ctx.wanted_extend.unwrap_or(DEFAULT_ZONI_EXTEND_BARS);
            let mut v = json!({
                "id": id,
                "type": "trendline",
                "time": *t1,
                "price": *p1,
                "time2": t2_clamped,
                "price2": *p2,
                "color": col,
                "width": 0.5,
                "lineStyle": "solid",
                "extendRight": if ext_on { false } else { matches!(extend.as_deref(), Some("right" | "both")) },
                "extendLeft": matches!(extend.as_deref(), Some("left" | "both")),
                "extendFromCurrent": ext_on,
                "extendBars": ext_bars,
                "fontSize": ctx.font_size,
                "textAlign": "right",
                "extensions": ext,
            });
            if let Some(txt) = label.as_deref().filter(|s| !s.is_empty()) {
                v["text"] = json!(txt);
                v["showLabel"] = json!(true);
            }
            Ok(v)
        }
        DrawItem::Fib {
            t1,
            p1,
            t2,
            p2,
            levels,
            color,
            ..
        } => {
            ctx.check_price(*p1, "p1")?;
            ctx.check_price(*p2, "p2")?;
            ctx.check_time(*t1, "t1", false)?;
            let t2_clamped = t2.min(ctx.max_t);
            ctx.check_time(t2_clamped, "t2", true)?;
            let col = color.as_deref().unwrap_or("#787b86");
            let ext_on = ctx.wanted_extend.is_some();
            let ext_bars = ctx.wanted_extend.unwrap_or(DEFAULT_ZONI_EXTEND_BARS);
            let mut v = json!({
                "id": id,
                // The app's retracement tool is "fibonacci"; another name is not drawn.
                "type": "fibonacci",
                "time": *t1,
                "price": *p1,
                "time2": t2_clamped,
                "price2": *p2,
                "color": col,
                "width": 0.5,
                "fontSize": ctx.font_size,
                "fibSettings": {
                    "extendFromCurrent": ext_on,
                    "extendBars": ext_bars,
                    "extendRight": false,
                    "fontSize": ctx.font_size,
                },
                "extensions": ext,
            });
            if let Some(lvls) = levels {
                let entries: Vec<Value> = lvls
                    .iter()
                    .filter(|l| l.is_finite())
                    .map(|l| json!({ "value": *l, "enabled": true, "color": col }))
                    .collect();
                if !entries.is_empty() {
                    // Where the fib tool reads its levels from.
                    v["fibSettings"]["levels"] = Value::Array(entries);
                }
            }
            Ok(v)
        }
        _ => Err("expected trendline or fib draw item".into()),
    }
}

/// Builds the persisted JSON payload for a `DrawItem::Text`, `Position`, or `Arrow` drawing.
fn build_mark_or_position_json(
    id: String,
    item: &DrawItem,
    ctx: &DrawBuildCtx,
    ext: Value,
) -> Result<Value, String> {
    match item {
        DrawItem::Text {
            time,
            price,
            text,
            color,
            ..
        } => {
            ctx.check_price(*price, "price")?;
            // A one-point mark is refused past the limit, not quietly moved back to it.
            ctx.check_time(*time, "time", false)?;
            let t_clamped = *time;
            if text.trim().is_empty() {
                return Err("empty text".into());
            }
            Ok(json!({
                "id": id,
                "type": "text",
                "time": t_clamped,
                "price": *price,
                "text": text.trim(),
                "color": color.as_deref().unwrap_or("#d1d4dc"),
                "fontSize": ctx.font_size,
                "textAlign": "right",
                "extensions": ext,
            }))
        }
        DrawItem::Position {
            side,
            entry,
            stop,
            target,
            from_time,
            to_time,
            ..
        } => {
            ctx.check_price(*entry, "entry")?;
            ctx.check_price(*stop, "stop")?;
            ctx.check_price(*target, "target")?;
            ctx.check_time(*from_time, "from_time", false)?;
            let t2 = to_time
                .unwrap_or((*from_time + ctx.default_span).min(ctx.last_t + ctx.default_span))
                .min(ctx.max_t);
            ctx.check_time(t2, "to_time", true)?;
            let side_str = if side == "short" { "short" } else { "long" };
            let ext_on = ctx.wanted_extend.is_some();
            let ext_bars = ctx.wanted_extend.unwrap_or(DEFAULT_ZONI_EXTEND_BARS);
            Ok(json!({
                "id": id,
                "type": "position",
                "side": side_str,
                "time": *from_time,
                "time2": t2,
                "price": *entry,
                "stopPrice": *stop,
                "targetPrice": *target,
                "color": "#787b86",
                "width": 0.5,
                "lineStyle": "dashed",
                "profitColor": "#089981",
                "lossColor": "#f23645",
                "positionFillOpacity": 0.16,
                "tickSize": ctx.tick_size.max(1e-8),
                "riskPct": 1.0,
                "fontSize": ctx.font_size,
                "extendFromCurrent": ext_on,
                "extendBars": ext_bars,
                "extendRight": false,
                "positionSettings": {
                    "fontSize": ctx.font_size,
                    "extendRight": false,
                },
                "showPositionPrices": true,
                "showPositionStats": true,
                "showPositionPriceLine": true,
                "positionPriceLineColor": "#d1d4dc",
                "positionPriceLineStyle": "dashed",
                "extensions": ext,
            }))
        }
        DrawItem::Arrow {
            time,
            price,
            direction,
            text,
            color,
            ..
        } => {
            ctx.check_price(*price, "price")?;
            // A one-point mark is refused past the limit, not quietly moved back to it.
            ctx.check_time(*time, "time", false)?;
            let t_clamped = *time;
            let down = direction == "down" || direction == "bearish";
            let col = color
                .as_deref()
                .unwrap_or(if down { "#f23645" } else { "#089981" });
            let mut v = json!({
                "id": id,
                "type": if down { "arrow-mark-down" } else { "arrow-mark-up" },
                "time": t_clamped,
                "price": *price,
                "color": col,
                "fontSize": ctx.font_size,
                "extensions": ext,
            });
            if let Some(txt) = text.as_deref().filter(|s| !s.is_empty()) {
                v["text"] = json!(txt);
            }
            Ok(v)
        }
        _ => Err("expected text, position, or arrow draw item".into()),
    }
}

/// Merges multiple queued `draw` batches for the same chart into one ordered list of items,
/// preserving every valid item and label without dropping any batch.
pub fn merge_draw_batches<T>(batches: Vec<(String, Vec<T>)>) -> (Vec<String>, Vec<T>) {
    let mut ids = Vec::with_capacity(batches.len());
    let mut items = Vec::new();
    for (id, batch) in batches {
        ids.push(id);
        items.extend(batch);
    }
    (ids, items)
}

fn set_nested(drawing: &mut Drawing, group: &str, key: &str, value: Value) {
    let mut obj = drawing
        .value()
        .get(group)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    obj.insert(key.to_string(), value);
    drawing.set(group, Value::Object(obj));
}

/// Applies validated style, text, timeframe visibility, and tool-specific fields onto `drawing`.
pub fn apply_drawing_fields(drawing: &mut Drawing, fields: &Map<String, Value>) {
    const DIRECT: [&str; 21] = [
        "price",
        "price2",
        "time",
        "time2",
        "stopPrice",
        "targetPrice",
        "text",
        "color",
        "fillColor",
        "fillOpacity",
        "lineStyle",
        "width",
        "extendRight",
        "extendLeft",
        "textColor",
        "fontSize",
        "textAlign",
        "textPosition",
        "showLabel",
        "profitColor",
        "lossColor",
    ];
    const POSITION_TARGET_PALETTE: [&str; 4] = ["#00bcd4", "#22c55e", "#3b82f6", "#a855f7"];
    const FIB_PALETTE: [&str; 12] = [
        "#787b86", "#f23645", "#ff9800", "#4caf50", "#089981", "#00bcd4", "#2962ff", "#9c27b0",
        "#e91e63", "#cddc39", "#009688", "#607d8b",
    ];
    for (k, v) in fields {
        match k.as_str() {
            key if DIRECT.contains(&key) => {
                drawing.set(key, v.clone());
                if key == "textPosition" {
                    if let Some(pos) = v.as_str() {
                        let vert = match pos {
                            "above" => "top",
                            "below" => "bottom",
                            _ => "middle",
                        };
                        if drawing.value().get("rectangleSettings").is_some() {
                            set_nested(drawing, "rectangleSettings", "textVertical", json!(vert));
                        }
                        if drawing.value().get("toolOptions").is_some() {
                            set_nested(drawing, "toolOptions", "textPosition", json!(pos));
                        }
                        if drawing.value().get("positionSettings").is_some()
                            && matches!(pos, "left" | "center" | "right")
                        {
                            set_nested(drawing, "positionSettings", "textPosition", json!(pos));
                        }
                    }
                } else if key == "textAlign" {
                    if let Some(align) = v.as_str() {
                        if drawing.value().get("toolOptions").is_some() {
                            set_nested(drawing, "toolOptions", "textAlign", json!(align));
                        }
                    }
                } else if key == "textColor" {
                    if let Some(col) = v.as_str() {
                        if drawing.value().get("toolOptions").is_some() {
                            set_nested(drawing, "toolOptions", "textColor", json!(col));
                        }
                        if drawing.value().get("positionSettings").is_some() {
                            set_nested(drawing, "positionSettings", "textColor", json!(col));
                        }
                    }
                }
            }
            "profit_color" => {
                if v.is_string() {
                    drawing.set("profitColor", v.clone());
                }
            }
            "loss_color" => {
                if v.is_string() {
                    drawing.set("lossColor", v.clone());
                }
            }
            "entryLabel" | "stopLabel" | "targetLabel" => {
                if v.is_string() && drawing.value().get("positionSettings").is_some() {
                    set_nested(drawing, "positionSettings", k, v.clone());
                }
            }
            "be_target" | "beTarget" => {
                if let Some(norm) = normalize_position_level(v, "BE", "#f59e0b", "solid", false) {
                    set_nested(drawing, "positionSettings", "beTarget", norm);
                }
            }
            "targets" | "partial_tps" => {
                if let Some(arr) = v.as_array() {
                    let entries: Vec<Value> = arr
                        .iter()
                        .take(4)
                        .enumerate()
                        .filter_map(|(i, one)| {
                            let col = POSITION_TARGET_PALETTE[i % POSITION_TARGET_PALETTE.len()];
                            normalize_position_level(
                                one,
                                &format!("TP{}", i + 1),
                                col,
                                "solid",
                                true,
                            )
                        })
                        .collect();
                    set_nested(
                        drawing,
                        "positionSettings",
                        "targets",
                        Value::Array(entries),
                    );
                }
            }
            "extendFromCurrent" => {
                if let Some(on) = v.as_bool() {
                    let bars = fields
                        .get("extendBars")
                        .and_then(Value::as_u64)
                        .map(|n| n.min(5_000) as u32)
                        .unwrap_or_else(|| drawing.current_bar_extension().1);
                    drawing.set_current_bar_extension(on, bars);
                }
            }
            "extendBars" => {
                if !fields.contains_key("extendFromCurrent") {
                    if let Some(n) = v.as_u64() {
                        let bars = n.min(5_000) as u32;
                        drawing.set_current_bar_extension(bars > 0, bars);
                    }
                }
            }
            // A price alert on a horizontal line or trendline: the app tells the person
            // when price crosses it. It never places an order.
            "alert" | "alertEnabled" => {
                if let Some(on) = v.as_bool() {
                    if zt_core::drawings::alerts::can_alert(drawing) {
                        drawing.set("alertEnabled", on);
                    }
                }
            }
            "alertMessage" => {
                if let Some(message) = v.as_str() {
                    let message: String = message.chars().take(super::ALERT_MESSAGE_MOST).collect();
                    drawing.set("alertMessage", message);
                }
            }
            "visibleTimeframes" => {
                if v.is_null() {
                    drawing.set("visibleTimeframes", Value::Null);
                } else if let Some(arr) = v.as_array() {
                    let canonical: Vec<Value> = arr
                        .iter()
                        .filter_map(Value::as_str)
                        .filter_map(Timeframe::parse)
                        .map(|tf| Value::String(tf.as_str().to_string()))
                        .collect();
                    if canonical.is_empty() {
                        drawing.set("visibleTimeframes", Value::Null);
                    } else {
                        drawing.set("visibleTimeframes", Value::Array(canonical));
                    }
                }
            }
            "fibLevels" => {
                if let Some(arr) = v.as_array() {
                    let entries: Vec<Value> = arr
                        .iter()
                        .enumerate()
                        .filter_map(|(i, one)| {
                            if let Some(num) = one.as_f64().filter(|n| n.is_finite()) {
                                Some(json!({
                                    "value": num,
                                    "color": FIB_PALETTE[i % FIB_PALETTE.len()],
                                    "colorMode": "palette",
                                    "visible": true,
                                }))
                            } else if let Some(obj) = one.as_object() {
                                let val = obj.get("value")?.as_f64().filter(|n| n.is_finite())?;
                                let mut out = obj.clone();
                                out.insert("value".into(), json!(val));
                                if let Some(col) = out.get("color").and_then(Value::as_str) {
                                    if !col.is_empty() {
                                        out.entry("colorMode").or_insert_with(|| json!("custom"));
                                    }
                                } else {
                                    out.insert(
                                        "color".into(),
                                        json!(FIB_PALETTE[i % FIB_PALETTE.len()]),
                                    );
                                    out.entry("colorMode").or_insert_with(|| json!("palette"));
                                }
                                out.entry("visible").or_insert_with(|| json!(true));
                                Some(Value::Object(out))
                            } else {
                                None
                            }
                        })
                        .collect();
                    if !entries.is_empty() {
                        set_nested(drawing, "fibSettings", "levels", Value::Array(entries));
                    }
                }
            }
            "fibSettings" | "toolOptions" | "positionSettings" | "rectangleSettings" => {
                if let Some(obj) = v.as_object() {
                    for (sub_k, sub_v) in obj {
                        if k == "fibSettings" && sub_k == "levels" {
                            let mut tmp = Map::new();
                            tmp.insert("fibLevels".into(), sub_v.clone());
                            apply_drawing_fields(drawing, &tmp);
                        } else {
                            set_nested(drawing, k, sub_k, sub_v.clone());
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// Normalizes an MCP `be_target` or `targets[i]` entry (number or object) into the canonical
/// `positionSettings` level object stored on a Position drawing.
fn normalize_position_level(
    raw: &Value,
    default_label: &str,
    default_color: &str,
    default_style: &str,
    is_partial_tp: bool,
) -> Option<Value> {
    if let Some(price) = raw.as_f64().filter(|p| p.is_finite()) {
        let mut out = json!({
            "enabled": true,
            "price": price,
            "label": default_label,
            "color": default_color,
            "width": 0.5,
            "style": default_style,
            "textColor": default_color,
            "fontSize": 7.0,
            "textPosition": "right",
        });
        if is_partial_tp {
            out["percent"] = json!(30.0);
        }
        return Some(out);
    }
    let obj = raw.as_object()?;
    let price = obj.get("price")?.as_f64().filter(|p| p.is_finite())?;
    let enabled = obj.get("enabled").and_then(Value::as_bool).unwrap_or(true);
    let label = obj
        .get("label")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_label);
    let color = obj
        .get("color")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_color);
    let width = obj
        .get("width")
        .and_then(Value::as_f64)
        .unwrap_or(0.5)
        .clamp(0.25, 10.0);
    let style = obj
        .get("style")
        .and_then(Value::as_str)
        .unwrap_or(default_style);
    let text_color = obj
        .get("textColor")
        .or_else(|| obj.get("text_color"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(color);
    let font_size = obj
        .get("fontSize")
        .or_else(|| obj.get("font_size"))
        .and_then(Value::as_f64)
        .unwrap_or(7.0)
        .clamp(6.0, 48.0);
    let text_pos = obj
        .get("textPosition")
        .or_else(|| obj.get("text_position"))
        .and_then(Value::as_str)
        .filter(|s| matches!(*s, "left" | "center" | "right"))
        .unwrap_or("right");
    let mut out = json!({
        "enabled": enabled,
        "price": price,
        "label": label,
        "color": color,
        "width": width,
        "style": style,
        "textColor": text_color,
        "fontSize": font_size,
        "textPosition": text_pos,
    });
    if is_partial_tp {
        let pct = obj
            .get("percent")
            .and_then(Value::as_f64)
            .unwrap_or(30.0)
            .clamp(1.0, 100.0);
        out["percent"] = json!(pct);
    }
    Some(out)
}

/// Applies allowed field updates to a Zoni drawing, rejecting user/locked drawings.
pub fn update_zoni_drawing(
    drawing: &Drawing,
    fields: &Map<String, Value>,
) -> Result<Mutation, String> {
    can_zoni_modify(drawing).map_err(str::to_string)?;
    let mut updated = drawing.clone();
    apply_drawing_fields(&mut updated, fields);
    Ok(Mutation {
        id: drawing.id().to_string(),
        before: Some(drawing.clone()),
        after: Some(updated),
    })
}
