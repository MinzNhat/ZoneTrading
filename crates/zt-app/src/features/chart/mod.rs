//! Read-only candle pane. It owns its candles and viewport, asks for older history through
//! [`ChartAction::NeedHistory`] and never places orders.
mod backdrop;
mod bench;
mod drawing;
mod footprint;
mod gestures;
mod heatmap_tex;
mod labels;
mod paint;
mod pine_grid;
mod replay;
mod ring;
pub(crate) mod stroke;
pub use stroke::{Blade, DrawSector};
mod studies;
mod trade_levels;

pub use trade_levels::{HistoryMarker, LevelField, LevelMove, TradeLevel};

pub use bench::BenchReport;

use crate::adapters::random;
use makepad_widgets::*;
use zt_application::chart_settings::Key;
use zt_application::chart_settings::Look;
use zt_core::drawings::Board;
use zt_core::drawings::Cursor;
use zt_core::drawings::Mutation;
use zt_core::drawings::Tool;
use zt_core::layout::viewport::Viewport;
use zt_core::layout::Ids;
use zt_core::market::Candle;
use zt_core::market::ChartKind;
use zt_core::market::Timeframe;
use zt_core::series::index_shift;
use zt_core::series::merge_history;
use zt_core::series::smooth;
use zt_core::time::session::Market;
use zt_studies::market::ict::engine::SideCandles;
use zt_ui::{
    components::Painter,
    tokens::{rgb, Palette, Rgba, Theme, WHITE},
};

pub const PRICE_AXIS: f64 = 64.0;
/// Where the axis writes its prices, from its left edge.
pub const AXIS_TEXT: f64 = 8.0;
pub const TIME_AXIS: f64 = 26.0;
/// Room at the right end of the times for the button with the time zone.
pub const ZONE_WIDTH: f64 = 58.0;
/// How long a failed page of older candles waits before it is asked once more.
const HISTORY_RETRY_SECONDS: f64 = 3.0;
/// The shortest gap between two draws made only for live ticks (20 a second at most).
const TICK_DRAW_GAP: f64 = 0.05;

pub fn script_mod(vm: &mut ScriptVm) {
    stroke::script_mod(vm);
    heatmap_tex::script_mod(vm);
    chart_script_mod(vm);
}

mod dsl {
    use super::*;
    script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.CandleChartBase = #(CandleChart::register_widget(vm))
    mod.widgets.CandleChart = set_type_default() do mod.widgets.CandleChartBase{
        width: Fill
        height: Fill
        draw_text +: { text_style: theme.font_regular{ font_size: 8.25 } }
    }
    }
}
use dsl::script_mod as chart_script_mod;

/// What a colour setting looks like while nobody chose a colour. Candles are hollow: their
/// body has the colour of the chart's ground.
/// The black of the light theme's default candles.
const CANDLE_INK: Rgba = [0.07, 0.07, 0.08, 1.0];

/// Whether the chart's ground is light: the theme's, or the one the user chose.
pub(super) fn is_light(palette: &Palette, ground: Option<Rgba>) -> bool {
    let ground = ground.unwrap_or(palette.background);
    ground[0] * 0.299 + ground[1] * 0.587 + ground[2] * 0.114 > 0.5
}

pub fn theme_colour(key: Key, palette: &Palette, ground: Option<Rgba>) -> Rgba {
    match key {
        // On a light chart the candles are classic black and white: hollow white up candles
        // and solid black down candles, both drawn in black.
        Key::DownBody if is_light(palette, ground) => CANDLE_INK,
        Key::UpBorder | Key::UpWick | Key::DownBorder | Key::DownWick
            if is_light(palette, ground) =>
        {
            CANDLE_INK
        }
        Key::UpBody | Key::DownBody => ground.unwrap_or(palette.background),
        Key::Background => palette.background,
        Key::DownBorder | Key::DownWick | Key::AskLine | Key::AskGround => palette.down,
        Key::Grid => palette.grid,
        // Past trades: deep blue and red on a white chart, the brighter pair on a dark one.
        Key::HistoryBuy if is_light(palette, ground) => rgb(0x1e4fd6),
        Key::HistorySell if is_light(palette, ground) => rgb(0xd0263a),
        Key::HistoryBuy => rgb(0x2962ff),
        Key::HistorySell => rgb(0xf23645),
        Key::ScaleText => palette.muted,
        Key::PriceLabelText
        | Key::CountdownText
        | Key::BidText
        | Key::AskText
        | Key::TimeLabelText => WHITE,
        Key::CrosshairLine | Key::CrosshairVerticalLine | Key::CrosshairHorizontalLine => {
            palette.crosshair
        }
        Key::Pointer => palette.foreground,
        Key::TimeLabelGround => rgb(0x363a45),
        Key::BreakLine if palette.background[0] > 0.5 => rgb(0xb2b5be),
        Key::BreakLine => rgb(0x6b7280),
        _ => palette.up,
    }
}

/// Pages of older candles Go to date loads at most to reach its moment.
const GO_TO_PAGES: u32 = 60;

#[derive(Clone, Debug, Default)]
pub enum ChartAction {
    #[default]
    None,
    /// The user is close to the oldest loaded bar.
    NeedHistory,
    /// Its time axis moved: the time at the right edge, and seconds per pixel.
    TimeView(f64, f64),
    BenchDone(BenchReport),
    /// A candle was chosen for the replay to start after: when it closed.
    Picked(i64),
    /// A notification message from a study (e.g. Volume Watch new bubble alert).
    /// A study's alert: a title and what it saw.
    Notice(String, String),
    /// A study that stopped: its name and why.
    Problem(String, String),
    /// A Pine script that runs on but warned once: its name and the warning.
    Warning(String, zt_pine::Problem),
    /// The right mouse button: where, and the price there.
    Menu(Vec2d, Option<String>),
    /// The "+" beside the crosshair's price: alert and orders at that price only.
    PriceMenu(Vec2d, String),
    /// A place of the quick ring was picked: 0 is the top, then clockwise.
    Ring(usize),
    /// A position's or order's line was dragged to a price, or its × pressed.
    TradeLevel(LevelMove),
    LevelCluster(Vec2d, Vec<TradeLevel>),
    /// The right mouse button on a drawing, which is chosen now.
    DrawingMenu(Vec2d),
    /// The Pine scripts ask for other candles than before: see [`CandleChart::pine_wants`].
    PineWants,
    /// The × of an indicator pane: take the indicator with this id off the chart.
    RemoveIndicator(String),
    /// Drawings were added, changed or removed.
    Drawn(Vec<Mutation>),
    /// Another tool, or none, by a key or because a drawing is finished.
    Tool(Option<Tool>),
    /// Other drawings are chosen.
    Chosen,
    /// This text wants its words typed.
    Words(String),
    /// Pressed twice: the settings of this drawing.
    DrawingSettings(String),
    /// The price crossed this line, and is this now.
    Crossed(String, String),
}

/// The price scale sliding: from, to (top, bottom), when it began, and the frame it waits on.
type Glide = ((f64, f64), (f64, f64), f64, NextFrame);

/// Smooth multi-frame viewport pan/zoom tween driven through `Viewport::pan` and `Viewport::zoom`.
struct ViewportTween {
    from_right: f64,
    from_spacing: f64,
    to_right: f64,
    to_spacing: f64,
    from_prices: Option<(f64, f64)>,
    to_prices: Option<(f64, f64)>,
    began: f64,
    duration: f64,
    next: NextFrame,
}

#[derive(Script, ScriptHook, Widget)]
pub struct CandleChart {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    /// Where the pointer reaches the chart.
    #[redraw]
    #[rust]
    area: Area,
    /// Only drawn in a colour other than the page's.
    #[live]
    draw_bg: DrawColor,
    #[live]
    draw_mark: DrawColor,
    #[live]
    draw_line: stroke::DrawStroke,
    #[live]
    draw_tint: stroke::DrawTint,
    #[live]
    draw_face: stroke::DrawFace,
    #[live]
    draw_band: stroke::DrawBand,
    #[live]
    draw_sector: stroke::DrawSector,
    #[live]
    draw_heatmap: heatmap_tex::DrawHeatmap,
    #[rust]
    heatmap_tex: Option<Texture>,
    #[live]
    draw_text: DrawText,
    #[live]
    paint: Painter,
    #[rust(Theme::default().palette())]
    palette: Palette,
    /// The settings of this symbol and timeframe.
    #[rust]
    look: Option<Look>,
    /// `UTC`, `UTC+7` or a city of `domain::time_zone`.
    #[rust(String::from("UTC"))]
    zone: String,
    #[rust]
    kind: ChartKind,
    #[rust]
    candles: Vec<Candle>,
    /// The candles as Heikin Ashi, while those are shown.
    #[rust]
    smoothed: Vec<Candle>,
    #[rust]
    digits: Option<usize>,
    #[rust]
    timeframe: Option<Timeframe>,
    #[rust]
    view: Viewport,
    /// It tells where its time axis is whenever that moves, for charts shown beside it.
    #[rust]
    time_link: bool,
    /// The bar place at the right edge and the bar width last told or taken.
    #[rust]
    linked_at: Option<(f64, f64)>,
    /// A moment asked for with Go to date, with the pages of older candles still allowed to
    /// reach it.
    #[rust]
    going_to: Option<(i64, u32)>,
    /// Highest and lowest price on screen once the person dragged them; else they fit the candles.
    #[rust]
    prices: Option<(f64, f64)>,
    /// Bid and ask.
    #[rust]
    quote: Option<(f64, f64)>,
    /// The symbol as the corner and the watermark write it.
    #[rust]
    name: String,
    /// Full provider-qualified symbol ID (used to check order-flow availability).
    #[rust]
    symbol_id: String,
    #[rust]
    footprints: footprint::FootprintCache,
    /// In-memory rolling Liquidity Heatmap recorded live from Binance order-book snapshots.
    #[rust]
    heatmap: zt_studies::market::heatmap::LiquidityHeatmap,
    #[rust]
    last_heatmap_ask: f64,
    /// User-resized width of the right-edge Heatmap DOM depth column (0 = default).
    #[rust]
    heatmap_dom_width: f64,
    /// Active drag state `(start_mouse_x, start_dom_width)` while resizing the DOM column.
    #[rust]
    heatmap_dom_drag: Option<(f64, f64)>,
    /// True while the pointer hovers over the DOM column's left resize divider.
    #[rust]
    heatmap_dom_hover: bool,
    /// Whether the corner names symbol and timeframe.
    #[rust]
    named: bool,
    #[rust]
    market: Market,
    #[rust]
    news: Vec<zt_application::panels::News>,
    /// Where each news pill was drawn, and which news it shows.
    #[rust]
    news_hits: Vec<(Rect, usize)>,
    /// The pill whose news card is open: its place on the time axis.
    #[rust]
    news_open: Option<f64>,
    /// A right press that may become the quick ring.
    #[rust]
    ring: Option<ring::RingDrag>,
    /// The ring after it was let go, fading out: how it looked, when, and the place picked.
    #[rust]
    ring_fade: Option<(ring::RingDrag, f64, Option<usize>)>,
    /// Ticks while the ring opens or fades.
    #[rust]
    ring_frame: Option<NextFrame>,
    /// How far the pointer moves, in pixels, once the ring lets it go: from where it was
    /// pinned to where the dot was.
    #[rust]
    ring_warp: Option<DVec2>,
    /// The window's pixels per point when last drawn.
    #[rust]
    dpi: f64,
    /// What each place of the quick ring shows, from the top clockwise.
    #[rust]
    ring_labels: [String; zt_application::preferences::quick_ring::PLACES],
    /// The pill under the pointer: its place on the time axis.
    #[rust]
    news_lit: Option<f64>,
    /// While true, `edit_board` collects mutations synchronously for a Zoni batch
    /// instead of emitting deferred `ChartAction::Drawn` widget actions.
    #[rust]
    zoni_batch: bool,
    /// Mutations collected synchronously while `zoni_batch` is active.
    #[rust]
    zoni_changes: Vec<Mutation>,
    #[rust]
    side: std::sync::Arc<SideCandles>,
    #[rust]
    locale: crate::i18n::Locale,
    #[rust]
    replay: Option<replay::Replay>,
    #[rust]
    picking: bool,
    /// The "+" beside the crosshair's price, where the price menu opens.
    #[rust]
    plus: Option<Rect>,
    /// The pointer is on the "+": it shows a hand and no cross of its own.
    #[rust]
    on_plus: bool,
    /// The account's positions and orders on this symbol.
    #[rust]
    levels: Vec<TradeLevel>,
    /// MT5-style entry/exit deal arrows shown when History "Show on chart" is on or a Journal row is focused.
    #[rust]
    history_markers: Vec<HistoryMarker>,
    #[rust]
    levels_currency: String,
    /// Labels of the levels as painted, their buttons, and which level.
    #[rust]
    level_spots: Vec<trade_levels::LevelSpot>,
    #[rust]
    level_drag: Option<trade_levels::LevelDrag>,
    /// Counts the seconds until the candle closes.
    #[rust]
    clock: Timer,
    /// A draw for live ticks that came too soon after the last draw.
    #[rust]
    tick_draw: Timer,
    /// A finger held on the plot: the timer that turns it into the crosshair, and where it
    /// went down. A browser reports no long press, so the chart times it itself.
    #[rust]
    hold: Option<(Timer, DVec2)>,
    /// When the chart was last drawn (monotonic seconds).
    #[rust]
    drawn_at: f64,
    /// A new symbol or timeframe shows the default view once the width is known.
    #[rust]
    needs_reset: bool,
    #[rust]
    history_requested: bool,
    /// One more try at a page of older candles that failed, while the chart still shows its start.
    #[rust]
    history_retry: Timer,
    /// That try is used up until a page comes or the candles are replaced.
    #[rust]
    history_retried: bool,
    #[rust]
    gesture: gestures::Gesture,
    #[rust]
    board: Board,
    /// Live growing previews for secondary Zoni cursors during synchronized multi-cursor drawing.
    #[rust]
    zoni_previews: Vec<zt_core::drawings::Drawing>,
    /// The drawings that were there when Zoni pressed, to tell which one its drag made.
    #[rust]
    zoni_before: Option<std::collections::HashSet<String>>,
    /// Multi-frame eased pan/zoom tween for Zoni `focus_area_animated`.
    #[rust]
    view_tween: Option<ViewportTween>,
    /// Latest non-freehand tablet drawing sample; applied once at the next paint.
    #[rust]
    pending_draw_motion: Option<(Vec2d, bool, bool)>,
    #[rust(Ids::new(random::seed()))]
    ids: Ids,
    /// What the pointer is over.
    #[rust(Cursor::Free)]
    hand: Cursor,
    #[rust]
    crosshair: Option<Vec2d>,
    /// How much of the left and of the right corner above the chart is covered.
    #[rust]
    corners: [f64; 2],
    /// How wide the two are.
    #[rust]
    corner_widths: [f64; 2],
    #[rust]
    plot: Rect,
    /// How tall the indicator panes are, between the candles and the axis of the times.
    panes_tall: f64,
    /// The edge of a pane under the pointer or being dragged, lit like the other splitters.
    #[rust]
    edge_lit: Option<usize>,
    #[rust]
    studies: studies::Studies,
    #[rust]
    bench: Option<bench::Bench>,
    /// The price scale sliding to new bounds: from, to, when it began, and the frame it waits on.
    #[rust]
    glide: Option<Glide>,
    /// A finger's last moves across, by the time of each event, for the glide after it.
    #[rust]
    pan_pace: Vec<(f64, f64, f64)>,
    /// The chart still gliding after a flick: its speed across and down (points a second; down
    /// moves prices the user set), the last step, the frame.
    #[rust]
    coast: Option<(f64, f64, f64, NextFrame)>,
    /// The price axis still stretching after it was let go while moving: its speed (points a
    /// second), the height it stretches from, the last step, the frame.
    #[rust]
    axis_coast: Option<(f64, f64, f64, NextFrame)>,
    /// Where the finger last was while it stretches the price axis.
    #[rust]
    axis_last_y: f64,
    /// The time axis still stretching after it was let go while moving: its speed (points a
    /// second), the distance from the plot's right edge it stretches from, the last step, the frame.
    #[rust]
    time_coast: Option<(f64, f64, f64, NextFrame)>,
    /// How far from the plot's right edge the finger last was while it stretches the time axis.
    #[rust]
    axis_last_x: f64,
    /// How fast the glide slows: a mouse's is shorter than a finger's.
    #[rust]
    coast_friction: f64,
    /// Wheel zoom still to apply (as a log of the factor), where, and the frame it waits on.
    #[rust]
    wheel_zoom: Option<(f64, f64, f64, NextFrame)>,
    /// The fitted price range as drawn while a wheel zoom eases it: top, bottom, when it last
    /// moved. Outside a wheel zoom the fitted range is drawn as it is.
    #[rust]
    eased_scale: Option<(f64, f64, f64)>,
    /// A wheel zoom started the eased range and it has not caught up yet.
    #[rust]
    scale_easing: bool,
    #[rust]
    scale_frame: NextFrame,
    /// A trade line held near the top or bottom edge: where the pointer is, the time of the last
    /// step and the frame it waits on. The chart keeps moving that way under it.
    #[rust]
    edge_scroll: Option<(f64, f64, NextFrame)>,
}

impl CandleChart {
    /// The top of the axis of the times: under the candles and the indicator panes, like on
    /// other charts.
    pub(super) fn time_axis_top(&self) -> f64 {
        self.plot.pos.y + self.plot.size.y + self.panes_tall
    }
}

impl CandleChart {
    pub fn set_news(&mut self, cx: &mut Cx, news: &[zt_application::panels::News]) {
        if self.news.as_slice() != news {
            self.news = news.to_vec();
            self.redraw(cx);
        }
    }

    pub fn set_palette(&mut self, cx: &mut Cx, palette: Palette) {
        self.palette = palette;
        self.redraw(cx);
    }

    pub fn set_look(&mut self, cx: &mut Cx, look: Look) {
        if self.look.as_ref() != Some(&look) {
            let was_footprint = self.footprint_active();
            let was_heatmap = self.heatmap_active();
            self.look = Some(look);
            if !was_footprint && self.footprint_active() {
                self.footprints.clear();
            }
            if !was_heatmap && self.heatmap_active() {
                self.last_heatmap_ask = 0.0;
            }
            self.redraw(cx);
        }
    }

    pub fn set_locale(&mut self, cx: &mut Cx, locale: crate::i18n::Locale) {
        if self.locale != locale {
            self.locale = locale;
            self.redraw(cx);
        }
    }

    /// Candles its studies read besides its own; the studies are made again with them.
    /// Candles of other symbols and intervals the Pine scripts asked for: the ticker as a
    /// script names it (empty for this chart's symbol) and the seconds of one candle.
    pub fn pine_wants(&self) -> Vec<(String, i64)> {
        self.studies.pine_wants().to_vec()
    }

    pub fn set_side(&mut self, cx: &mut Cx, side: SideCandles) {
        if *self.side != side {
            let pine = self.side.pine != side.pine;
            self.side = std::sync::Arc::new(side);
            self.studies.renew_scenes();
            if pine {
                self.studies.renew_pine();
            }
            self.redraw(cx);
        }
    }

    /// Smoothly pans and zooms the chart over `duration` seconds using `Viewport::pan` and
    /// `Viewport::zoom` so the user watches the chart glide to `[from_time, to_time]`.
    pub fn focus_area_animated(
        &mut self,
        cx: &mut Cx,
        from_time: f64,
        to_time: f64,
        low: Option<f64>,
        high: Option<f64>,
        duration: f64,
    ) {
        let (i0, i1, total) = {
            let candles = self.shown();
            if candles.is_empty() || self.view.width <= 1.0 {
                return;
            }
            let (t0, t1) = (from_time.min(to_time), from_time.max(to_time));
            let i0 = candles.partition_point(|c| (c.time.value() as f64) < t0) as f64;
            let i1 = candles.partition_point(|c| (c.time.value() as f64) <= t1) as f64;
            (i0, i1, candles.len())
        };
        let span = (i1 - i0).max(10.0);
        let target_bars = span * 1.35;
        let to_spacing = (self.view.width / target_bars).clamp(2.0, 48.0);
        let mut probe = self.view;
        probe.spacing = to_spacing;
        probe.right = i1 + span * 0.22;
        probe.pan(0.0, total);
        let to_right = probe.right;
        let from_prices = self.scale().map(|s| (s.top, s.bottom));
        let to_prices = match (low, high) {
            (Some(lo), Some(hi)) if lo.is_finite() && hi.is_finite() && hi > lo => {
                let pad = (hi - lo) * 0.18;
                Some((hi + pad, lo - pad))
            }
            _ => None,
        };
        self.needs_reset = false;
        self.view_tween = Some(ViewportTween {
            from_right: self.view.right,
            from_spacing: self.view.spacing,
            to_right,
            to_spacing: probe.spacing,
            from_prices,
            to_prices,
            began: Cx::time_now(),
            duration: duration.clamp(0.18, 1.2),
            next: cx.new_next_frame(),
        });
        self.redraw(cx);
    }

    pub fn is_viewport_animating(&self) -> bool {
        self.view_tween.is_some()
    }

    /// True while the user is actively dragging/zooming the chart or drawing on the board.
    pub fn is_user_interacting(&self) -> bool {
        self.gesture != gestures::Gesture::None || self.level_drag.is_some() || self.board.is_busy()
    }

    /// Device pixels per layout point, as of the last paint.
    pub fn dpi(&self) -> f64 {
        self.dpi.max(1.0)
    }

    /// The visible candle plot rect in window coordinates.
    pub fn plot_rect(&self) -> Rect {
        self.plot
    }

    /// True if all `(time, price)` points fall comfortably inside the plot with `margin_frac` inset.
    pub fn points_in_view(&self, points: &[(f64, f64)], margin_frac: f64) -> bool {
        if points.is_empty() || self.plot.size.x <= 4.0 || self.plot.size.y <= 4.0 {
            return false;
        }
        let mx = (self.plot.size.x * margin_frac).clamp(12.0, self.plot.size.x * 0.25);
        let my = (self.plot.size.y * margin_frac).clamp(12.0, self.plot.size.y * 0.25);
        let left = self.plot.pos.x + mx;
        let right = self.plot.pos.x + self.plot.size.x - mx;
        let top = self.plot.pos.y + my;
        let bottom = self.plot.pos.y + self.plot.size.y - my;
        points.iter().all(|&(t, p)| {
            self.screen_point(t, p)
                .is_some_and(|pt| pt.x >= left && pt.x <= right && pt.y >= top && pt.y <= bottom)
        })
    }

    /// Window pixel coordinates of `(time, price)`, strictly clamped inside this chart's plot.
    pub fn screen_point_in_plot(&self, time: f64, price: f64, margin: f64) -> Option<DVec2> {
        let raw = self.screen_point(time, price)?;
        let (x, y) = zt_assistant::analysis::clamp_point_in_plot(
            raw.x,
            raw.y,
            self.plot.pos.x,
            self.plot.pos.y,
            self.plot.size.x,
            self.plot.size.y,
            margin,
        )?;
        Some(dvec2(x, y))
    }

    /// Sets live growing previews for secondary Zoni cursors.
    pub fn set_zoni_previews(&mut self, cx: &mut Cx, previews: Vec<zt_core::drawings::Drawing>) {
        if self.zoni_previews != previews {
            self.zoni_previews = previews;
            self.redraw(cx);
        }
    }

    /// Window pixel coordinates of `(time, price)` on this chart's plot.
    pub fn screen_point(&self, time: f64, price: f64) -> Option<DVec2> {
        let (scale, timeframe) = (self.scale()?, self.timeframe?);
        let plane = self.ground(scale);
        let plane = plane.plane(self.shown(), timeframe.as_str());
        let x = plane.x_of(time)?;
        let y = plane.y_of(price);
        Some(self.plot.pos + dvec2(x, y))
    }

    /// Currently visible `(from_time, to_time, price_low, price_high)`.
    pub fn visible_bounds(&self) -> Option<(i64, i64, f64, f64)> {
        let candles = self.shown();
        if candles.is_empty() {
            return None;
        }
        let scale = self.scale()?;
        let vis = self.view.visible(candles.len());
        let from_t = candles
            .get(vis.start)
            .or_else(|| candles.first())?
            .time
            .value();
        let to_t = candles
            .get(vis.end.saturating_sub(1))
            .or_else(|| candles.last())?
            .time
            .value();
        Some((from_t, to_t, scale.bottom, scale.top))
    }

    /// Active indicator tail plot values for AI context.
    pub fn indicator_tails(&self) -> Vec<serde_json::Value> {
        self.studies.tails_json()
    }

    /// Buy/sell volume per bar from the footprints already loaded, newest last.
    pub fn footprint_summary(&self, most: usize) -> Vec<(i64, f64, f64, Option<f64>)> {
        self.footprints.summary(most)
    }

    /// Candles currently displayed on this chart (respects replay slicing).
    pub fn visible_candles(&self) -> Vec<Candle> {
        self.shown().to_vec()
    }

    pub fn set_symbol(&mut self, cx: &mut Cx, name: &str, market: Market, named: bool) {
        if self.name != name || self.market != market || self.named != named {
            if self.name != name {
                self.quote = None;
            }
            self.name = name.to_string();
            (self.market, self.named) = (market, named);
            self.redraw(cx);
        }
    }

    /// Set while the pane around the chart is drawn, so there is nothing to redraw.
    pub fn set_corners(&mut self, heights: [f64; 2], widths: [f64; 2]) {
        (self.corners, self.corner_widths) = (heights, widths);
    }

    /// The candles shown, the replay's cut included.
    pub fn candles(&self) -> &[Candle] {
        &self.candles
    }

    /// The newest bid and ask, and how many decimals prices show.
    pub fn quote(&self) -> (Option<(f64, f64)>, usize) {
        (self.quote, self.decimals_shown().0)
    }

    pub fn set_quote(&mut self, cx: &mut Cx, bid: f64, ask: f64) {
        if self.replay.is_some() {
            return;
        }
        if self.quote != Some((bid, ask)) {
            self.quote = Some((bid, ask));
            let digits = self.decimals_shown();
            for id in self.board.watch(bid, Cx::time_now()) {
                let price = format!("{:.*}", digits.0, bid + digits.1);
                cx.widget_action(self.uid, ChartAction::Crossed(id, price));
            }
            self.redraw_for_tick(cx);
        }
    }

    /// Live ticks can arrive a hundred times a second: the data changes at once, but the chart
    /// is drawn for them at most every `TICK_DRAW_GAP`. Anything else still draws at once.
    fn redraw_for_tick(&mut self, cx: &mut Cx) {
        if !self.tick_draw.is_empty() {
            return;
        }
        let since = Cx::monotonic_now() - self.drawn_at;
        if since >= TICK_DRAW_GAP {
            self.redraw(cx);
        } else {
            self.tick_draw = cx.start_timeout(TICK_DRAW_GAP - since);
        }
    }

    pub fn set_zone(&mut self, cx: &mut Cx, zone: &str) {
        if self.zone != zone {
            self.zone = zone.to_string();
            self.redraw(cx);
        }
    }

    pub fn set_symbol_id(&mut self, symbol_id: &str) {
        if self.symbol_id != symbol_id {
            self.symbol_id = symbol_id.to_string();
            self.footprints.clear();
            self.heatmap.clear();
            self.last_heatmap_ask = 0.0;
        }
    }

    pub fn set_kind(&mut self, cx: &mut Cx, kind: ChartKind) {
        if self.kind != kind {
            self.kind = kind;
            if kind == ChartKind::Footprint {
                if self.view.spacing < 26.0 {
                    // The newest candle keeps its place on screen (within the plot), so the
                    // wider bars grow to the left instead of pushing the chart to one edge.
                    let bars = self.candles.len();
                    let width = self.view.width;
                    let last = self.view.x_of(bars.saturating_sub(1) as f64);
                    let at = last.clamp(width * 0.5, (width - 60.0).max(width * 0.5));
                    let factor = 76.0 / self.view.spacing.max(0.1);
                    if bars > 0 && width > 0.0 {
                        let index = bars as f64 - 1.0;
                        self.view.spacing = 76.0;
                        self.view.right = index + (width - at) / 76.0;
                        self.view.stretch(76.0, bars);
                    } else {
                        self.view.zoom(factor, width, bars);
                    }
                }
                self.footprints.clear();
            } else if kind == ChartKind::Heatmap {
                self.last_heatmap_ask = 0.0;
            }
            self.redraw(cx);
        }
    }

    /// The newest candles at the default size again.
    pub fn reset_view(&mut self, cx: &mut Cx) {
        self.needs_reset = true;
        self.redraw(cx);
    }

    /// Tells where its time axis is whenever that moves, or stops telling. Only the `lead`
    /// tells where it is at once; the others wait until they are moved.
    pub fn set_time_link(&mut self, on: bool, lead: bool) {
        if self.time_link == on {
            return;
        }
        self.time_link = on;
        self.linked_at = (!lead).then_some((self.view.right, self.view.spacing));
    }

    /// The time at a bar place, also between bars and beyond the first and the last.
    fn time_at_place(&self, place: f64) -> Option<f64> {
        let bar = self.bar_seconds().max(1) as f64;
        let (first, last) = (self.candles.first()?, self.candles.last()?);
        let newest = (self.candles.len() - 1) as f64;
        if place <= 0.0 {
            return Some(first.time.value() as f64 + place * bar);
        }
        if place >= newest {
            return Some(last.time.value() as f64 + (place - newest) * bar);
        }
        let index = place.floor() as usize;
        let time = self.candles[index].time.value() as f64;
        Some(time + (place - index as f64) * bar)
    }

    /// The bar place of a time; a time in a gap (a weekend) lies at the end of the bar before.
    fn place_at_time(&self, time: f64) -> Option<f64> {
        let bar = self.bar_seconds().max(1) as f64;
        let first = self.candles.first()?.time.value() as f64;
        if time <= first {
            return Some((time - first) / bar);
        }
        let after = self
            .candles
            .partition_point(|one| (one.time.value() as f64) <= time);
        let index = after - 1;
        let start = self.candles[index].time.value() as f64;
        let within = (time - start) / bar;
        let within = if after == self.candles.len() {
            within
        } else {
            within.min(1.0)
        };
        Some(index as f64 + within)
    }

    /// Where its time axis is: the time at the right edge, and seconds per pixel.
    fn time_view(&self) -> Option<(f64, f64)> {
        let right = self.time_at_place(self.view.right)?;
        let bar = self.bar_seconds().max(1) as f64;
        Some((right, bar / self.view.spacing.max(0.01)))
    }

    /// Shows the same moments as another chart: the same time at the right edge, as many
    /// seconds across each pixel as the bar widths allow.
    pub fn set_time_view(&mut self, cx: &mut Cx, right: f64, seconds_per_pixel: f64) {
        if self.candles.is_empty() || !right.is_finite() || seconds_per_pixel <= 0.0 {
            return;
        }
        let bar = self.bar_seconds().max(1) as f64;
        let Some(place) = self.place_at_time(right) else {
            return;
        };
        self.view
            .stretch(bar / seconds_per_pixel, self.candles.len());
        self.view.right = place;
        self.view.resize(self.plot.size.x, self.candles.len());
        self.linked_at = Some((self.view.right, self.view.spacing));
        self.redraw(cx);
    }

    fn tell_time_view(&mut self, cx: &mut Cx) {
        if !self.time_link || self.plot.size.x <= 0.0 || self.candles.is_empty() {
            return;
        }
        let now = (self.view.right, self.view.spacing);
        let moved = self.linked_at.is_none_or(|(right, spacing)| {
            (right - now.0).abs() > 1e-4 || (spacing - now.1).abs() > 1e-4
        });
        if !moved {
            return;
        }
        self.linked_at = Some(now);
        if let Some((right, seconds)) = self.time_view() {
            cx.widget_action(self.uid, ChartAction::TimeView(right, seconds));
        }
    }

    /// The person set the prices on screen; else they fit the candles.
    pub fn prices_set(&self) -> bool {
        self.prices.is_some()
    }

    /// The prices fit the candles on screen again.
    pub fn fit_prices(&mut self, cx: &mut Cx) {
        self.prices = None;
        self.redraw(cx);
    }

    /// Shows the bar of this moment in the middle, loading older candles until it is there.
    pub fn go_to(&mut self, cx: &mut Cx, time_secs: i64) {
        self.going_to = Some((time_secs, GO_TO_PAGES));
        self.step_go_to(cx);
    }

    fn step_go_to(&mut self, cx: &mut Cx) {
        let Some((target, pages)) = self.going_to else {
            return;
        };
        let Some(oldest) = self.oldest_time() else {
            return;
        };
        if target >= oldest || pages == 0 {
            self.going_to = None;
            self.prices = None;
            self.jump_to_time(cx, target.max(oldest));
            return;
        }
        // Older than what is here: show the start, which asks for the page before it.
        self.going_to = Some((target, pages - 1));
        let shown = (self.plot.size.x / self.view.spacing.max(2.0)).max(10.0);
        self.view.right = shown * 0.5;
        self.redraw(cx);
        self.request_history(cx);
    }

    /// Replaces the data and returns to the default view.
    pub fn set_candles(&mut self, cx: &mut Cx, timeframe: Timeframe, candles: Vec<Candle>) {
        self.going_to = None;
        self.timeframe = Some(timeframe);
        self.candles = candles;
        if let Some(until) = self.replay_until() {
            self.replay = None;
            self.replay_to(cx, until);
        }
        self.studies.forget();
        self.footprints.clear();
        self.needs_reset = true;
        self.forget_history_ask(cx);
        self.crosshair = None;
        self.redraw(cx);
    }

    /// Adds older candles without moving the visible ones. An empty page ends the history.
    pub fn prepend(&mut self, cx: &mut Cx, older: &[Candle]) {
        if older.is_empty() {
            // The history ends before the moment asked for: its start is as near as it gets.
            if let Some((target, _)) = self.going_to {
                self.going_to = Some((target, 0));
                self.step_go_to(cx);
            }
            return;
        }
        let merged = merge_history(&self.candles, older);
        let last = self.candles.len().saturating_sub(1);
        let shift = index_shift(&self.candles, &merged, last);
        self.view.shift(shift);
        self.candles = merged;
        if shift > 0 {
            self.studies.shift(shift as usize);
        } else if shift != 0 {
            self.studies.forget();
        }
        self.history_requested = false;
        self.history_retried = false;
        self.redraw(cx);
        self.step_go_to(cx);
    }

    /// The last page of older candles did not come: asked once more a little later if the
    /// start is still in view, else on the next move. An empty page (the broker has no more,
    /// or Replay's window begins there) never comes here, so this cannot ask forever.
    pub fn older_failed(&mut self, cx: &mut Cx) {
        self.history_requested = false;
        if !self.history_retried {
            self.history_retried = true;
            cx.stop_timer(self.history_retry);
            self.history_retry = cx.start_timeout(HISTORY_RETRY_SECONDS);
        }
    }

    /// New candles: no page of older ones is awaited or retried for the old ones.
    fn forget_history_ask(&mut self, cx: &mut Cx) {
        self.history_requested = false;
        self.history_retried = false;
        cx.stop_timer(self.history_retry);
    }

    /// The newest part again, fresher than what is here. The visible candles stay in place.
    pub fn refresh_candles(&mut self, cx: &mut Cx, newer: &[Candle]) {
        if self.replay.is_some() {
            return;
        }
        let (Some(first), Some(last)) = (newer.first(), self.candles.last()) else {
            return;
        };
        if first.time > last.time {
            self.candles = newer.to_vec();
            self.studies.forget();
            self.needs_reset = true;
            self.forget_history_ask(cx);
            return self.redraw(cx);
        }
        // Replace the tail from `first.time` onward so any server timestamp shift self-heals
        // instead of interleaving duplicate bars beside older copies.
        let merged: Vec<Candle> = self
            .candles
            .iter()
            .take_while(|one| one.time < first.time)
            .copied()
            .chain(newer.iter().copied())
            .collect();
        self.replace(cx, merged);
    }

    /// The newest candle with its last price, or the first price of a new one.
    pub fn set_newest(&mut self, cx: &mut Cx, candle: Candle) {
        if self.replay.is_some() {
            return;
        }
        match self.candles.last_mut() {
            Some(last) if last.time == candle.time => *last = candle,
            Some(last) if last.time < candle.time => {
                let mut candles = std::mem::take(&mut self.candles);
                candles.push(candle);
                let follows = self.view.right >= candles.len() as f64 - 1.0;
                self.candles = candles;
                if follows {
                    self.view.shift(1);
                }
            }
            _ => return,
        }
        self.studies.forget();
        self.redraw_for_tick(cx);
    }

    /// New candles at the right are followed while the newest one is on screen.
    fn replace(&mut self, cx: &mut Cx, candles: Vec<Candle>) {
        let last = self.candles.len().saturating_sub(1);
        let mut moved = index_shift(&self.candles, &candles, last);
        if self.view.right >= self.candles.len() as f64 {
            moved = candles.len() as i64 - self.candles.len() as i64;
        }
        self.view.shift(moved);
        self.candles = candles;
        self.studies.forget();
        self.redraw(cx);
    }

    /// Decimals of the symbol, for prices without a setting of their own.
    pub fn set_digits(&mut self, cx: &mut Cx, digits: Option<usize>) {
        if self.digits != digits {
            self.digits = digits;
            self.redraw(cx);
        }
    }

    pub fn start_bench(&mut self, cx: &mut Cx) {
        self.bench = Some(bench::Bench::new(cx.new_next_frame()));
        self.redraw(cx);
    }

    pub fn oldest_time(&self) -> Option<i64> {
        self.candles.first().map(|one| one.time.value())
    }

    fn request_history(&mut self, cx: &mut Cx) {
        let near_start = self.view.index_at(0.0) < self.view.width / self.view.spacing;
        if near_start && !self.history_requested && !self.candles.is_empty() {
            self.history_requested = true;
            cx.widget_action(self.uid, ChartAction::NeedHistory);
        }
    }
}

impl Widget for CandleChart {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        self.handle_bench(cx, event);
        if let Some((y, last, next)) = self.edge_scroll {
            if next.is_event(event).is_some() {
                let now = Cx::time_now();
                self.edge_scroll = None;
                if self.level_drag.is_some() && self.scroll_at_edge(y, (now - last).min(0.05)) {
                    self.drag_level(y);
                    self.edge_scroll = Some((y, now, cx.new_next_frame()));
                    self.redraw(cx);
                }
            }
        }
        if let Some(next) = self.ring_frame {
            if next.is_event(event).is_some() {
                self.ring_frame = None;
                // The pointer is back where it was pinned by now: on to the dot.
                if let Some(by) = self.ring_warp.take() {
                    ring::nudge_pointer(by * self.dpi.max(1.0));
                }
                if self.ring_animating() {
                    self.ring_frame = Some(cx.new_next_frame());
                }
                self.redraw(cx);
            }
        }
        if let Some((from, to, began, next)) = self.glide {
            if next.is_event(event).is_some() {
                // An eased slide of about a quarter of a second.
                let t = ((Cx::time_now() - began) / 0.28).clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - t).powi(3);
                let mix = |a: f64, b: f64| a + (b - a) * ease;
                self.prices = Some((mix(from.0, to.0), mix(from.1, to.1)));
                self.glide = (t < 1.0).then(|| (from, to, began, cx.new_next_frame()));
                self.redraw(cx);
            }
        }
        self.handle_coast(cx, event);
        if let Some(tween) = self.view_tween.take() {
            if tween.next.is_event(event).is_some() {
                let t = ((Cx::time_now() - tween.began) / tween.duration).clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - t).powi(3);
                let total = self.shown().len();
                let target_spacing =
                    tween.from_spacing + (tween.to_spacing - tween.from_spacing) * ease;
                let target_right = tween.from_right + (tween.to_right - tween.from_right) * ease;
                // Drive the exact same Viewport::zoom and Viewport::pan paths as user interaction.
                if self.view.spacing > 0.0 {
                    let factor = target_spacing / self.view.spacing;
                    if (factor - 1.0).abs() > 1e-4 {
                        self.view.zoom(factor, self.view.width * 0.5, total);
                    }
                }
                let dx = (self.view.right - target_right) * self.view.spacing;
                if dx.abs() > 0.05 {
                    self.view.pan(dx, total);
                }
                match (tween.from_prices, tween.to_prices) {
                    (Some(a), Some(b)) => {
                        self.prices = Some((a.0 + (b.0 - a.0) * ease, a.1 + (b.1 - a.1) * ease));
                    }
                    (_, None) if t >= 1.0 => self.prices = None,
                    _ => {}
                }
                if t < 1.0 {
                    self.view_tween = Some(ViewportTween {
                        next: cx.new_next_frame(),
                        ..tween
                    });
                }
                self.redraw(cx);
            } else {
                self.view_tween = Some(tween);
            }
        }
        if matches!(event, Event::Signal) && self.studies.poll() {
            self.redraw(cx);
        }
        if self.studies.take_pine_wants().is_some() {
            cx.widget_action(self.uid, ChartAction::PineWants);
        }
        for (title, body) in self.studies.take_notices() {
            cx.widget_action(self.uid, ChartAction::Notice(title, body));
        }
        for (title, body) in self.studies.take_problems() {
            cx.widget_action(self.uid, ChartAction::Problem(title, body));
        }
        for (title, warning) in self.studies.take_warnings() {
            cx.widget_action(self.uid, ChartAction::Warning(title, warning));
        }
        if let Some((timer, at)) = self.hold {
            if timer.is_event(event).is_some() {
                self.hold = None;
                self.begin_touch_crosshair(cx, at);
            }
        }
        if self.tick_draw.is_event(event).is_some() {
            self.tick_draw = Timer::empty();
            self.redraw(cx);
        }
        if self.scale_frame.is_event(event).is_some() {
            self.redraw(cx);
        }
        if self.history_retry.is_event(event).is_some() {
            self.request_history(cx);
        }
        if self.clock.is_event(event).is_some() {
            let counts = self.look.as_ref().map(|look| look.price_label.countdown);
            if counts == Some(true) && !self.candles.is_empty() {
                self.redraw(cx);
            }
        }
        if self.handle_table_drag(cx, event) {
            return;
        }
        if self.handle_heatmap_dom_resize(cx, event) {
            return;
        }
        if self.handle_gestures(cx, event) {
            self.request_history(cx);
            self.redraw(cx);
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        self.dpi = cx.current_dpi_factor();
        let started = Cx::monotonic_now();
        self.drawn_at = started;
        self.flush_draw_motion(cx);
        self.settle_scale(cx);
        if self.clock.is_empty() {
            self.clock = cx.start_interval(1.0);
        }
        let rect = cx.walk_turtle_with_area(&mut self.area, walk);
        self.panes_tall = self.studies.room(rect.size.y);
        self.plot = Rect {
            pos: rect.pos,
            size: dvec2(
                (rect.size.x - PRICE_AXIS).max(0.0),
                (rect.size.y - TIME_AXIS - self.panes_tall).max(0.0),
            ),
        };
        let newest = self.candles.last().map(|one| one.time.value());
        let open = newest.is_some_and(|time| time + self.bar_seconds() > Cx::time_now() as i64);
        let digits = self.digits.unwrap_or(2) as i32;
        let (session_zone, session_open) = match self.market {
            Market::Always => ("UTC", 0),
            Market::Forex => ("America/New_York", 1020),
            Market::Stocks => ("America/New_York", 570),
        };
        let market = zt_studies::market::ict::engine::Market {
            seconds: self.bar_seconds(),
            tick: 10f64.powi(-digits),
            session_zone: session_zone.into(),
            session_open,
            side: self.side.clone(),
            symbol: self.name.clone(),
            now: self.replay_until().unwrap_or(Cx::time_now() as i64),
            replay: self.replay_until().is_some(),
            ..Default::default()
        };
        self.studies.count(&self.candles, open, &market);
        self.view.resize(self.plot.size.x, self.candles.len());
        if self.needs_reset && self.plot.size.x > 0.0 {
            self.view.reset(self.candles.len());
            if self.heatmap_active() && self.look.as_ref().is_some_and(|l| l.heatmap.show_dom) {
                let extra_bars =
                    (self.heatmap_dom_width_px() / self.view.spacing.max(1.0)).ceil() + 2.0;
                self.view.right += extra_bars;
            }
            self.prices = None;
            self.needs_reset = false;
        }
        self.tell_time_view(cx);
        self.smoothed = match self.kind {
            ChartKind::HeikinAshi => smooth(&self.candles),
            _ => Vec::new(),
        };
        self.paint(cx, rect);
        if let Some(bench) = &mut self.bench {
            bench.record_draw(Cx::monotonic_now() - started);
        }
        DrawStep::done()
    }
}
