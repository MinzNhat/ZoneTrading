//! Synchronized multi-cursor live chart drawing engine for Zoni AI (`Command::Draw` & `FocusArea`).
//!
//! Zoni behaves like a real person using the app:
//! 1. Waits if the user is actively panning/zooming/drawing.
//! 2. Splits items into viewport waves and smoothly pans/zooms via `focus_area_animated`.
//! 3. Picks real tools from `DrawingRail` (opening group / All flyouts when needed).
//! 4. Draws with up to 3 synchronized cursors (`"Zoni"`, `"Zoni 2"`, `"Zoni 3"`) on stationary
//!    viewports, injecting real pointer events into `Board` and rendering live growing previews.
//! 5. Types labels character-by-character into the inline WYSIWYG editor and configures
//!    "Extend from current bar = 15" through `DrawingBar` with one cursor at a time.
//! 6. Stamps exact MCP anchors (never drifted by pixel rounding or magnet) and flushes the
//!    entire batch in ONE single server save via `App::zoni_draw_batch`.
use crate::app::App;
use crate::features::{
    assistant::cursor::CursorLook,
    drawings::{DrawingRailWidgetRefExt, ToolSpot},
};
use makepad_widgets::*;
use std::collections::HashSet;
use zt_assistant::analysis::build_zoni_drawing;
use zt_assistant::analysis::plan_viewport_waves;
use zt_assistant::analysis::stamp_exact_zoni_drawing;
use zt_assistant::analysis::DrawItem;
use zt_assistant::analysis::FocusArea;
use zt_assistant::analysis::ViewportWave;
use zt_core::drawings::Drawing;
use zt_core::drawings::Points;
use zt_core::drawings::Tool;

/// Maximum parallel Zoni cursors during chart drawing.
pub const MAX_PARALLEL_CURSORS: usize = 3;
/// Tunable timing constants (a ~12-item batch completes in ~8-13 seconds).
const PAN_DURATION_SECS: f64 = 0.32;
const FLY_DURATION_SECS: f64 = 0.18;
const TAP_DURATION_SECS: f64 = 0.12;
const DRAG_DURATION_SECS: f64 = 0.26;
const HANDLE_DRAG_SECS: f64 = 0.3;
/// Moving from the let-go target to the stop knob takes this share of a handle drag.
const SL_MOVE_SHARE: f64 = 0.6;
const TYPE_CHAR_SECS: f64 = 0.020;
const TYPE_FAST_CHAR_SECS: f64 = 0.008;
const TYPE_FAST_THRESHOLD: usize = 40;
const EXTEND_DIGIT_SECS: f64 = 0.045;
const VIEWPORT_MARGIN_FRAC: f64 = 0.09;
const PLOT_EDGE_MARGIN_PX: f64 = 10.0;

fn ease_out_cubic(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn ease_in_out_cubic(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

fn lerp_pt(a: DVec2, b: DVec2, t: f64) -> DVec2 {
    a + (b - a) * t
}

fn cursor_name(slot: usize) -> String {
    match slot {
        0 => "Zoni".to_string(),
        n => format!("Zoni {}", n + 1),
    }
}

/// One pre-validated draw item ready for live execution.
#[derive(Clone, Debug)]
pub struct PreparedItem {
    pub item: DrawItem,
    pub tool: Tool,
    pub target: Drawing,
    pub a: (f64, f64),
    pub b: (f64, f64),
    pub label: Option<String>,
    pub extend_bars: Option<u32>,
    /// Explicit MCP custom colour (animated through `DrawingBar`'s colour picker).
    pub custom_color: Option<String>,
    /// For Position items: `(entry_price, target_price, stop_price, from_time, to_time)`.
    pub position_legs: Option<(f64, f64, f64, f64, f64)>,
    /// Extra Position level prices animated after TP/SL (BE target first if enabled, then partial TPs).
    pub position_extra_levels: Vec<f64>,
}

/// Outcome returned when a `DrawMotion` completes or is aborted.
#[derive(Clone, Debug)]
pub struct DrawOutcome {
    pub drawn_ids: Vec<String>,
    pub skipped: Vec<String>,
    pub aborted: Option<String>,
    /// Optional custom MCP result (used by animated `UpdateDrawing` and `DeleteDrawings`).
    pub custom_result: Option<Result<String, String>>,
}

/// One active cursor stroke inside a parallel `DrawChunk`.
struct ActiveStroke {
    item_idx: usize,
    slot: usize,
    from_px: DVec2,
    start_px: DVec2,
    end_px: DVec2,
    /// Position TP & SL handle pixels (only for `DrawItem::Position`).
    tp_px: Option<DVec2>,
    sl_px: Option<DVec2>,
    /// Where a Position's stop knob is once its box is made, and the stop's price there.
    stop_grab_px: Option<DVec2>,
    stop_from: Option<f64>,
    /// The Position the lead cursor made, shown in its place while Zoni pulls its knobs.
    stand_in: Option<Drawing>,
    /// Where the cursor rests once the stroke is done, when not at its end.
    rest_px: Option<DVec2>,
    /// Extra Position level pixels (BE target & partial TP targets) animated in `DragLevels`.
    level_pxs: Vec<DVec2>,
    level_idx: usize,
    /// Where a helper cursor takes its own tool on the rail before drawing.
    tool_px: Option<DVec2>,
    stage: StrokeStage,
    stage_began: f64,
    down_sent: bool,
    created_id: Option<String>,
    /// Every point of a `tool` item on the screen, in drawing order.
    points_px: Vec<DVec2>,
    /// The presses still to give after the first drag, and the next one.
    clicks: Vec<DVec2>,
    click_at: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StrokeStage {
    /// A helper cursor flies to its tool's button on the rail.
    FlyToTool,
    /// And presses it.
    TapTool,
    FlyToStart,
    DragBody,
    DragSl,
    /// Sweeps BE target and partial TP levels into place on Position drawings.
    DragLevels,
    /// Flies to the next point a multi-point tool asks for.
    FlyClick,
    /// And presses it.
    TapClick,
    Done,
}

/// Serial post-draw UI task (typing label, extend, colour, quick-setting menus, settings dialog).
enum PostTask {
    TypeLabel {
        drawing_id: String,
        text: String,
        chars_typed: usize,
        last_char_at: f64,
        opened: bool,
    },
    ConfigureExtend {
        drawing_id: String,
        enabled: bool,
        bars: u32,
        sub: ExtendSub,
        began: f64,
    },
    ConfigureColour {
        drawing_id: String,
        colour: String,
        /// The colour fields the drawing ends with, as the AI asked.
        look: serde_json::Map<String, serde_json::Value>,
        sub: ColourSub,
        began: f64,
    },
    ConfigureQuickMenu {
        drawing_id: String,
        kind: settings_ui::QuickMenuKind,
        patch: serde_json::Map<String, serde_json::Value>,
        sub: settings_ui::MenuSub,
        began: f64,
    },
    ConfigureTextColour {
        drawing_id: String,
        colour: String,
        patch: serde_json::Map<String, serde_json::Value>,
        sub: ColourSub,
        began: f64,
    },
    ConfigureSettingsDialog {
        drawing_id: String,
        patch: serde_json::Map<String, serde_json::Value>,
        sub: settings_ui::DialogSub,
        began: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ColourSub {
    FlyToBtn,
    TapBtn,
    FlyToSwatch,
    TapSwatch,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExtendSub {
    FlyToBtn,
    TapBtn,
    FlyToInput,
    TypeDigits { digits_done: usize },
    Done,
}

enum ToolPickStep {
    FlyToButton(Rect),
    TapButton(Rect, ToolSpot),
    FlyToMenuItem(Tool),
    TapMenuItem(Tool, Rect),
}

enum MotionPhase {
    /// Wait if user is currently panning/zooming/drawing on the target pane.
    WaitUser,
    /// Optional explicit initial `focus` before waves start.
    InitialFocus {
        area: FocusArea,
        started: bool,
        began: f64,
        drag_from: DVec2,
        drag_to: DVec2,
    },
    /// Scroll/zoom smoothly for the current wave if any of its items lie outside the viewport.
    ScrollWave {
        wave_idx: usize,
        started: bool,
        began: f64,
        drag_from: DVec2,
        drag_to: DVec2,
        /// When older candles were first asked for, to reach a point before the loaded ones.
        history_since: Option<f64>,
        /// Pans made for this wave; a second one when the first did not bring it into view.
        pans: u8,
    },
    /// Pick the active tool on `DrawingRail` for the current tool sub-wave.
    PickTool {
        wave_idx: usize,
        sub_idx: usize,
        chunk_offset: usize,
        tool: Tool,
        step: ToolPickStep,
        began: f64,
        from: DVec2,
    },
    /// Draw up to 3 items of the same tool in parallel on the stationary viewport.
    DrawChunk {
        wave_idx: usize,
        sub_idx: usize,
        chunk_offset: usize,
        strokes: Vec<ActiveStroke>,
    },
    /// One cursor at a time handles inline label typing and DrawingBar extend=15 clicks.
    PostUi {
        wave_idx: usize,
        sub_idx: usize,
        chunk_offset: usize,
        queue: Vec<PostTask>,
        cursor_from: DVec2,
    },
    /// Return to Pointer tool on the rail and finish cleanly.
    ReturnPointer {
        target: Option<Rect>,
        began: f64,
        from: DVec2,
        tapped: bool,
    },
    /// Click an existing drawing on the chart before animating its `UpdateDrawing` settings.
    UpdateSelect {
        drawing_id: String,
        target_px: DVec2,
        coords_patch: serde_json::Map<String, serde_json::Value>,
        tasks: Vec<PostTask>,
        sub: ops::SelectSub,
        began: f64,
        from: DVec2,
    },
    /// Ctrl+marquee select target drawings in wave(s) and click the `DrawingBar` delete button.
    DeleteWave {
        waves: Vec<ops::DeleteWavePlan>,
        wave_idx: usize,
        sub: ops::DeleteSub,
        began: f64,
        from: DVec2,
    },
    Finished,
}

/// Complete live-drawing state machine owned by `AiRun` while a `Command::Draw` executes.
pub struct DrawMotion {
    pub place: usize,
    pub step_id: String,
    /// Later queued draw calls whose items joined this batch; answered when it ends.
    pub merged_steps: Vec<String>,
    items: Vec<PreparedItem>,
    waves: Vec<ViewportWave>,
    /// Per wave, indices grouped by `Tool` so parallel cursors share one active rail tool.
    wave_subs: Vec<Vec<(Tool, Vec<usize>)>>,
    skipped: Vec<String>,
    drawn_ids: Vec<String>,
    /// Items already on the chart, by index.
    committed: HashSet<usize>,
    /// Tools whose `extendFromCurrent` was already configured via `DrawingBar` in this batch.
    extended_tools: HashSet<&'static str>,
    /// `(tool_id, lowercase_colour)` pairs already animated through `DrawingBar`'s colour picker.
    coloured_tools: HashSet<(&'static str, String)>,
    active_tool: Option<Tool>,
    /// If Zoni temporarily expanded a hidden rail, restore it on finish/stop.
    restored_rail_hidden: Option<bool>,
    lead_pos: DVec2,
    phase: MotionPhase,
    last_progress_at: f64,
    /// Optional custom outcome payload (for animated `UpdateDrawing` / `DeleteDrawings`).
    custom_outcome: Option<Result<String, String>>,
    /// Fallback mutations applied immediately if `finish_instantly` runs in a hidden tab.
    instant_mutations: Vec<zt_core::drawings::Mutation>,
}

/// Inputs for starting a [`DrawMotion`] live batch.
pub struct DrawInput<'a> {
    pub place: usize,
    pub step_id: String,
    pub focus: Option<FocusArea>,
    pub raw_items: &'a [Result<DrawItem, String>],
    pub candles: &'a [zt_core::market::Candle],
    pub bar_seconds: i64,
    pub tick_size: f64,
    pub replay_now: Option<i64>,
    pub start_pos: DVec2,
    /// Per item, what the chart built for a `tool` item (the tool's own form).
    pub sketches: &'a [Option<Drawing>],
    /// The analysis group every drawing of the batch joins.
    pub group: Option<&'a str>,
}

impl DrawMotion {
    /// Where Zoni's lead cursor is now: its single cursor carries on from here afterwards.
    pub(in crate::app) fn lead_pos(&self) -> DVec2 {
        self.lead_pos
    }

    /// Builds a `DrawMotion` from validated `Command::Draw` items.
    pub fn new(input: DrawInput<'_>) -> Result<Self, String> {
        let DrawInput {
            place,
            step_id,
            focus,
            raw_items,
            candles,
            bar_seconds,
            tick_size,
            replay_now,
            start_pos,
            sketches,
            group,
        } = input;
        if candles.is_empty() {
            return Err("Cannot draw: chart has no candle data.".into());
        }
        let fallback_t1 = candles
            .get(candles.len().saturating_sub(20))
            .map_or(0.0, |c| c.time.value() as f64);
        let fallback_t2 = candles.last().map_or(0.0, |c| c.time.value() as f64);
        let stamp = (Cx::monotonic_now() * 1000.0) as u64;
        let mut items = Vec::new();
        let mut skipped = Vec::new();
        for (i, res) in raw_items.iter().enumerate() {
            match res {
                Ok(item) => {
                    let id = format!("zoni-{stamp}-{i}");
                    let built = match item {
                        DrawItem::Tool { tool, .. } => match sketches.get(i).cloned().flatten() {
                            Some(sketch) => zt_assistant::analysis_tools::finish_tool_drawing(
                                &id,
                                item,
                                sketch,
                                candles,
                                bar_seconds,
                                replay_now,
                            ),
                            None => Err(format!("the chart could not build tool `{tool}`")),
                        },
                        _ => build_zoni_drawing(
                            id,
                            item,
                            candles,
                            bar_seconds,
                            tick_size,
                            replay_now,
                        ),
                    };
                    match built.map(|one| zt_assistant::analysis::with_zoni_group(one, group)) {
                        Ok(target) => {
                            // Only where the drawing can reach on with the newest bar.
                            let extend_bars = item.wants_extend_bars().filter(|_| {
                                !matches!(item, DrawItem::Tool { .. })
                                    || target.supports_current_bar_extension()
                            });
                            let tool = Tool::of(item.tool_id())
                                .or_else(|| Tool::of("trendline"))
                                .expect("builtin trendline tool");
                            let (a, b) = item.anchors(fallback_t1, fallback_t2);
                            let position_legs = match item {
                                DrawItem::Position {
                                    entry,
                                    stop,
                                    target: tp,
                                    from_time,
                                    to_time,
                                    ..
                                } => Some((
                                    *entry,
                                    *tp,
                                    *stop,
                                    *from_time,
                                    to_time.unwrap_or(fallback_t2),
                                )),
                                _ => None,
                            };
                            let mut position_extra_levels = Vec::new();
                            if position_legs.is_some() {
                                if let Some(be) =
                                    zt_core::drawings::position_levels::be_target(&target)
                                        .filter(|b| b.enabled)
                                {
                                    position_extra_levels.push(be.price);
                                }
                                for tp_lvl in zt_core::drawings::position_levels::targets(&target) {
                                    if tp_lvl.enabled {
                                        position_extra_levels.push(tp_lvl.price);
                                    }
                                }
                            }
                            items.push(PreparedItem {
                                item: item.clone(),
                                tool,
                                target,
                                a,
                                b,
                                label: item.label_text().map(str::to_string),
                                // Only where the drawing can reach on with the newest bar.
                                extend_bars,
                                custom_color: item.custom_color().map(str::to_string),
                                position_legs,
                                position_extra_levels,
                            });
                        }
                        Err(e) => skipped.push(format!("item {i}: {e}")),
                    }
                }
                Err(e) => skipped.push(format!("item {i}: {e}")),
            }
        }
        if items.is_empty() {
            return Err(format!("No valid items to draw. Skipped: {:?}", skipped));
        }

        let item_refs: Vec<&DrawItem> = items.iter().map(|p| &p.item).collect();
        let waves = plan_viewport_waves(&item_refs, candles, bar_seconds, replay_now, 140.0);
        // Every wave is one group: its items run up to three at a time, whatever their tools.
        // The lead cursor holds the rail's tool; helpers press their own tool's button first.
        let wave_subs = waves
            .iter()
            .map(|wave| match wave.indices.first() {
                Some(&first) => vec![(items[first].tool, wave.indices.clone())],
                None => Vec::new(),
            })
            .collect();

        let now = Cx::monotonic_now();
        let phase = match focus {
            Some(area) => MotionPhase::InitialFocus {
                area,
                started: false,
                began: now,
                drag_from: start_pos,
                drag_to: start_pos,
            },
            None => MotionPhase::WaitUser,
        };

        Ok(Self {
            place,
            step_id,
            merged_steps: Vec::new(),
            items,
            waves,
            wave_subs,
            skipped,
            drawn_ids: Vec::new(),
            committed: HashSet::new(),
            extended_tools: HashSet::new(),
            coloured_tools: HashSet::new(),
            active_tool: None,
            restored_rail_hidden: None,
            lead_pos: start_pos,
            phase,
            last_progress_at: now,
            custom_outcome: None,
            instant_mutations: Vec::new(),
        })
    }

    pub(super) fn take_outcome(&mut self, aborted: Option<String>) -> DrawOutcome {
        DrawOutcome {
            drawn_ids: std::mem::take(&mut self.drawn_ids),
            skipped: std::mem::take(&mut self.skipped),
            aborted,
            custom_result: self.custom_outcome.take(),
        }
    }

    pub fn last_progress_at(&self) -> f64 {
        self.last_progress_at
    }

    /// Suggested dynamic timeout budget for this batch so MCP never falsely times out.
    pub fn timeout_budget_secs(&self) -> f64 {
        (14.0 + self.items.len() as f64 * 1.8).clamp(16.0, 50.0)
    }

    /// Aborts immediately (e.g. Stop pressed or `TargetStamp` stale), cleaning up UI state
    /// while preserving already-drawn shapes.
    pub fn abort(&mut self, app: &mut App, cx: &mut Cx, reason: String) -> DrawOutcome {
        let place = self.place;
        app.with_pane(cx, place, |cx, pane| {
            pane.commit_inline_words(cx);
            pane.set_synthetic_marquee(cx, None);
            pane.cancel_synthetic_draw(cx);
        });
        let rail = app.ui.drawing_rail(cx, ids!(drawing_rail));
        rail.close(cx);
        rail.pick_pointer(cx);
        if let Some(was_hidden) = self.restored_rail_hidden.take() {
            rail.set_hidden(cx, was_hidden);
        }
        self.phase = MotionPhase::Finished;
        let remaining = self.items.len().saturating_sub(self.drawn_ids.len());
        if remaining > 0 {
            self.skipped
                .push(format!("{remaining} remaining item(s) skipped: {reason}"));
        }
        self.take_outcome(Some(reason))
    }

    /// Puts every item not drawn yet straight on the chart, without the animation: for a
    /// hidden browser tab, where frames and timers are held back.
    pub fn finish_instantly(&mut self, app: &mut App, cx: &mut Cx) -> DrawOutcome {
        let place = self.place;
        app.with_pane(cx, place, |cx, pane| {
            pane.drawing_bar_close_popovers(cx);
            pane.commit_inline_words(cx);
            pane.close_inline_words_silent(cx);
            pane.set_synthetic_marquee(cx, None);
            pane.cancel_synthetic_draw(cx);
            pane.set_zoni_previews(cx, Vec::new());
        });
        let instant = std::mem::take(&mut self.instant_mutations);
        if !instant.is_empty() {
            app.with_pane(cx, place, |cx, pane| {
                pane.with_chart(cx, |cx, chart| {
                    chart.edit_board(cx, |board, _, _| {
                        board.apply_mutations(instant);
                        board.escape();
                    });
                });
                pane.refresh_drawing_bar(cx);
            });
        }
        let rest: Vec<Drawing> = self
            .items
            .iter()
            .enumerate()
            .filter(|(at, _)| !self.committed.contains(at))
            .map(|(_, prep)| prep.target.clone())
            .collect();
        if !rest.is_empty() {
            self.drawn_ids
                .extend(rest.iter().map(|one| one.id().to_string()));
            app.with_pane(cx, place, |cx, pane| {
                pane.with_chart(cx, |cx, chart| {
                    chart.edit_board(cx, |board, _, _| board.add_batch(rest.clone()));
                });
                pane.refresh_drawing_bar(cx);
            });
        }
        self.committed.extend(0..self.items.len());
        let rail = app.ui.drawing_rail(cx, ids!(drawing_rail));
        rail.close(cx);
        rail.pick_pointer(cx);
        if let Some(was_hidden) = self.restored_rail_hidden.take() {
            rail.set_hidden(cx, was_hidden);
        }
        self.phase = MotionPhase::Finished;
        self.take_outcome(None)
    }

    /// Advances the draw animation by one frame. Returns `Some(DrawOutcome)` once complete.
    pub fn tick(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        now: f64,
    ) -> (Vec<CursorLook>, Option<DrawOutcome>) {
        // Ensure drawing rail is visible while drawing new shapes (restored on finish/abort).
        if !self.items.is_empty() && self.restored_rail_hidden.is_none() {
            let rail = app.ui.drawing_rail(cx, ids!(drawing_rail));
            let was_hidden = rail.is_hidden();
            self.restored_rail_hidden = Some(was_hidden);
            if was_hidden {
                rail.set_hidden(cx, false);
            }
        }

        let cursors = Vec::new();
        let place = self.place;

        match &mut self.phase {
            MotionPhase::WaitUser => self.tick_wait_user(app, cx, now, cursors, place),
            MotionPhase::InitialFocus { .. } => {
                self.tick_initial_focus(app, cx, now, cursors, place)
            }
            MotionPhase::ScrollWave { .. } => self.tick_scroll_wave(app, cx, now, cursors, place),
            MotionPhase::PickTool { .. } => self.tick_pick_tool(app, cx, now, cursors),
            MotionPhase::DrawChunk { .. } => self.tick_draw_chunk(app, cx, now, cursors, place),
            MotionPhase::PostUi { .. } => self.tick_post_ui(app, cx, now, cursors, place),
            MotionPhase::ReturnPointer { .. } => {
                self.tick_return_pointer(app, cx, now, cursors, place)
            }
            MotionPhase::UpdateSelect { .. } => {
                self.tick_update_select(app, cx, now, cursors, place)
            }
            MotionPhase::DeleteWave { .. } => self.tick_delete_wave(app, cx, now, cursors, place),
            MotionPhase::Finished => (Vec::new(), Some(self.take_outcome(None))),
        }
    }

    fn enter_sub_wave(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        wave_idx: usize,
        sub_idx: usize,
        now: f64,
    ) {
        if wave_idx >= self.wave_subs.len() {
            let target = app.ui.drawing_rail(cx, ids!(drawing_rail)).pointer_spot();
            self.phase = MotionPhase::ReturnPointer {
                target,
                began: now,
                from: self.lead_pos,
                tapped: false,
            };
            return;
        }
        if sub_idx >= self.wave_subs[wave_idx].len() {
            self.phase = MotionPhase::ScrollWave {
                wave_idx: wave_idx + 1,
                started: false,
                began: now,
                drag_from: self.lead_pos,
                drag_to: self.lead_pos,
                history_since: None,
                pans: 0,
            };
            return;
        }
        self.start_draw_chunk(app, cx, wave_idx, sub_idx, 0, now);
    }

    /// The lead cursor goes to the rail for `tool` before the chunk at `chunk_offset`.
    fn pick_tool_then_draw(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        at: (usize, usize, usize),
        tool: Tool,
        now: f64,
    ) {
        let (wave_idx, sub_idx, chunk_offset) = at;
        let rail = app.ui.drawing_rail(cx, ids!(drawing_rail));
        if let Some(spot) = rail.tool_spot(tool) {
            let button = match spot {
                ToolSpot::Direct(r)
                | ToolSpot::InGroup { button: r, .. }
                | ToolSpot::InAll { button: r } => r,
            };
            self.phase = MotionPhase::PickTool {
                wave_idx,
                sub_idx,
                chunk_offset,
                tool,
                step: ToolPickStep::FlyToButton(button),
                began: now,
                from: self.lead_pos,
            };
        } else {
            // Rail has no button rect (e.g. layout not yet painted): pick directly.
            rail.pick_tool(cx, tool);
            self.active_tool = Some(tool);
            self.start_draw_chunk(app, cx, wave_idx, sub_idx, chunk_offset, now);
        }
    }

    fn start_draw_chunk(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        wave_idx: usize,
        sub_idx: usize,
        chunk_offset: usize,
        now: f64,
    ) {
        let list = &self.wave_subs[wave_idx][sub_idx].1;
        if chunk_offset >= list.len() {
            self.enter_sub_wave(app, cx, wave_idx, sub_idx + 1, now);
            return;
        }
        let end = (chunk_offset + MAX_PARALLEL_CURSORS).min(list.len());
        let lead_tool = self.items[list[chunk_offset]].tool;
        if self.active_tool != Some(lead_tool) {
            self.pick_tool_then_draw(app, cx, (wave_idx, sub_idx, chunk_offset), lead_tool, now);
            return;
        }
        let slice = &self.wave_subs[wave_idx][sub_idx].1[chunk_offset..end];
        let place = self.place;
        let rail = app.ui.drawing_rail(cx, ids!(drawing_rail));
        let mut strokes = Vec::with_capacity(slice.len());
        let mut plot = Rect::default();
        app.with_pane(cx, place, |cx, pane| {
            plot = pane.plot_rect(cx);
        });
        let fallback_px = plot.pos + plot.size * 0.5;

        for (slot, &item_idx) in slice.iter().enumerate() {
            let prep = &self.items[item_idx];
            let mut start_px = fallback_px;
            let mut end_px = fallback_px;
            let mut tp_px = None;
            let mut sl_px = None;
            let mut stop_grab_px = None;
            let mut stop_from = None;
            let mut level_pxs = Vec::new();
            let mut points_px = Vec::new();
            app.with_pane(cx, place, |cx, pane| {
                if let DrawItem::Tool { points, .. } = &prep.item {
                    points_px = points
                        .iter()
                        .map(|(time, price)| {
                            pane.screen_point_in_plot(cx, *time, *price, PLOT_EDGE_MARGIN_PX)
                                .unwrap_or(fallback_px)
                        })
                        .collect();
                }
                if let Some(p) =
                    pane.screen_point_in_plot(cx, prep.a.0, prep.a.1, PLOT_EDGE_MARGIN_PX)
                {
                    start_px = p;
                }
                if let Some(p) =
                    pane.screen_point_in_plot(cx, prep.b.0, prep.b.1, PLOT_EDGE_MARGIN_PX)
                {
                    end_px = p;
                }
                if let Some((_, tp, sl, from_t, to_t)) = prep.position_legs {
                    // The target and stop knobs sit in the middle of the box.
                    let mid_t = (from_t + to_t) * 0.5;
                    tp_px = pane.screen_point_in_plot(cx, mid_t, tp, PLOT_EDGE_MARGIN_PX);
                    sl_px = pane.screen_point_in_plot(cx, mid_t, sl, PLOT_EDGE_MARGIN_PX);
                    // Pulling a box out to the target leaves its stop as far on the other side.
                    let entry = prep.a.1;
                    let mirror = entry - (tp - entry);
                    stop_from = Some(mirror);
                    stop_grab_px =
                        pane.screen_point_in_plot(cx, mid_t, mirror, PLOT_EDGE_MARGIN_PX);
                    for &lvl_price in &prep.position_extra_levels {
                        if let Some(p) =
                            pane.screen_point_in_plot(cx, mid_t, lvl_price, PLOT_EDGE_MARGIN_PX)
                        {
                            level_pxs.push(p);
                        }
                    }
                }
            });
            // A multi-point tool is drawn as a person would: a drag for its first two points
            // when the tool takes one, presses for the rest, a held stroke for freehand.
            if let (Some(first), true) = (points_px.first().copied(), !points_px.is_empty()) {
                start_px = first;
                end_px = match prep.tool.points {
                    Points::Two | Points::Three if prep.tool.id != "channel" => {
                        points_px.get(1).copied().unwrap_or(first)
                    }
                    Points::Freehand => points_px.last().copied().unwrap_or(first),
                    _ => first,
                };
            }
            // Helpers come out of the lead cursor, take their own tool on the rail, then draw.
            let tool_px = (slot > 0)
                .then(|| rail.tool_spot(prep.tool))
                .flatten()
                .map(|spot| match spot {
                    ToolSpot::Direct(r)
                    | ToolSpot::InGroup { button: r, .. }
                    | ToolSpot::InAll { button: r } => r.pos + r.size * 0.5,
                });
            let from_px = if slot == 0 {
                self.lead_pos
            } else {
                self.lead_pos + dvec2(10.0 * slot as f64, 8.0 * slot as f64)
            };
            let stage = if tool_px.is_some() {
                StrokeStage::FlyToTool
            } else {
                StrokeStage::FlyToStart
            };
            strokes.push(ActiveStroke {
                item_idx,
                slot,
                from_px,
                start_px,
                end_px,
                tp_px,
                sl_px,
                stop_grab_px,
                stop_from,
                stand_in: None,
                rest_px: None,
                level_pxs,
                level_idx: 0,
                tool_px,
                stage,
                stage_began: now + 0.05 * slot as f64,
                down_sent: false,
                created_id: None,
                points_px,
                clicks: Vec::new(),
                click_at: 0,
            });
        }
        self.phase = MotionPhase::DrawChunk {
            wave_idx,
            sub_idx,
            chunk_offset,
            strokes,
        };
    }

    fn advance_after_chunk(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        wave_idx: usize,
        sub_idx: usize,
        chunk_offset: usize,
        now: f64,
    ) {
        let next = chunk_offset + MAX_PARALLEL_CURSORS;
        self.start_draw_chunk(app, cx, wave_idx, sub_idx, next, now);
    }
}

/// Whether the lead cursor makes this shape through the chart's own tool. A text is not: the
/// text tool opens its own editor on placement and drops a text left empty, so Zoni places the
/// text itself and types into it.
fn drawn_on_board(prep: &PreparedItem) -> bool {
    match &prep.item {
        DrawItem::Text { .. } => false,
        // The text tool's own placement editor drops a drawing whose words are typed later.
        DrawItem::Tool { .. } => prep.tool.id != "text",
        _ => true,
    }
}

/// Seconds the pointer takes to the next point of a multi-point tool.
const CLICK_FLY_SECS: f64 = 0.16;

/// A point `t` (0..1) of the way along `points`, by length.
fn along(points: &[DVec2], t: f64) -> DVec2 {
    let lengths: Vec<f64> = points
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).length())
        .collect();
    let total: f64 = lengths.iter().sum();
    if total <= f64::EPSILON {
        return points.first().copied().unwrap_or_default();
    }
    let mut left = total * t.clamp(0.0, 1.0);
    for (pair, length) in points.windows(2).zip(&lengths) {
        if left <= *length {
            return lerp_pt(
                pair[0],
                pair[1],
                if *length > 0.0 { left / length } else { 1.0 },
            );
        }
        left -= length;
    }
    points.last().copied().unwrap_or_default()
}

/// Ends the presses of a `tool` item: an open path is finished, then the drawing it made is
/// returned (anything left half placed is dropped, so no stray copy appears later).
fn finish_tool_strokes(
    app: &mut App,
    cx: &mut Cx,
    place: usize,
    prep: &PreparedItem,
) -> Option<String> {
    let mut made = None;
    app.with_pane(cx, place, |cx, pane| {
        pane.with_chart(cx, |cx, chart| {
            if prep.tool.points == Points::Path(None) && chart.synthetic_placed() > 0 {
                chart.synthetic_finish(cx);
            }
            made = chart.synthetic_done(cx);
        });
        pane.refresh_drawing_bar(cx);
    });
    made
}

/// Builds an interpolated preview `Drawing` from anchor A toward anchor B for secondary cursors,
/// already carrying the final Zoni style so the shape never pops style on release.
fn interpolated_preview(prep: &PreparedItem, t: f64) -> Drawing {
    let mut obj = prep.target.value();
    let t = t.clamp(0.02, 1.0);
    if let Some(map) = obj.as_object_mut() {
        let t1 = prep.a.0;
        let p1 = prep.a.1;
        let t2 = t1 + (prep.b.0 - t1) * t;
        let p2 = p1 + (prep.b.1 - p1) * t;
        if map.contains_key("time2") {
            map.insert("time2".into(), serde_json::json!(t2));
        }
        if map.contains_key("price2") {
            map.insert("price2".into(), serde_json::json!(p2));
        }
        // A path or pattern grows point by point.
        if let Some(serde_json::Value::Array(points)) = map.get_mut("pathPoints") {
            let shown = ((points.len() as f64 * t).ceil() as usize).clamp(2, points.len().max(2));
            points.truncate(shown);
        }
        // A Position grows to its target with its stop mirrored, as the tool makes it.
        if let Some((entry, tp, _, _, _)) = prep.position_legs {
            let target = entry + (tp - entry) * t;
            map.insert("targetPrice".into(), serde_json::json!(target));
            map.insert(
                "stopPrice".into(),
                serde_json::json!(entry - (target - entry)),
            );
        }
        // Hide label until the typing phase so text appears when typed.
        if prep.label.is_some() {
            map.insert("text".into(), serde_json::json!(""));
        }
    }
    Drawing::read(&obj).unwrap_or_else(|| prep.target.clone())
}

/// Builds an interpolated Position preview while dragging TP (`tp_t`), SL (`sl_t`), and
/// extra levels (`revealed_levels` already finished, plus `active_level_t` for the current one).
fn interpolated_position_preview(
    prep: &PreparedItem,
    tp_t: f64,
    sl_t: f64,
    revealed_levels: usize,
    active_level_t: Option<f64>,
) -> Drawing {
    let mut obj = prep.target.value();
    if let (Some(map), Some((entry, tp, sl, _, _))) = (obj.as_object_mut(), prep.position_legs) {
        let cur_tp = entry + (tp - entry) * tp_t.clamp(0.05, 1.0);
        let cur_sl = entry + (sl - entry) * sl_t.clamp(0.05, 1.0);
        map.insert("targetPrice".into(), serde_json::json!(cur_tp));
        map.insert("stopPrice".into(), serde_json::json!(cur_sl));

        if let Some(ps) = map
            .get_mut("positionSettings")
            .and_then(serde_json::Value::as_object_mut)
        {
            let mut slot = 0usize;
            if let Some(be) = ps
                .get_mut("beTarget")
                .and_then(serde_json::Value::as_object_mut)
            {
                let was_on = be
                    .get("enabled")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                if was_on {
                    if slot < revealed_levels {
                        // Fully revealed at final price.
                    } else if slot == revealed_levels {
                        if let (Some(t), Some(final_p)) = (
                            active_level_t,
                            be.get("price").and_then(serde_json::Value::as_f64),
                        ) {
                            let cur = entry + (final_p - entry) * t.clamp(0.05, 1.0);
                            be.insert("price".into(), serde_json::json!(cur));
                        } else {
                            be.insert("enabled".into(), serde_json::json!(false));
                        }
                    } else {
                        be.insert("enabled".into(), serde_json::json!(false));
                    }
                    slot += 1;
                }
            }
            if let Some(arr) = ps
                .get_mut("targets")
                .and_then(serde_json::Value::as_array_mut)
            {
                for item in arr.iter_mut() {
                    let Some(t_obj) = item.as_object_mut() else {
                        continue;
                    };
                    let was_on = t_obj
                        .get("enabled")
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(true);
                    if !was_on {
                        continue;
                    }
                    if slot < revealed_levels {
                        // Fully revealed.
                    } else if slot == revealed_levels {
                        if let (Some(t), Some(final_p)) = (
                            active_level_t,
                            t_obj.get("price").and_then(serde_json::Value::as_f64),
                        ) {
                            let cur = entry + (final_p - entry) * t.clamp(0.05, 1.0);
                            t_obj.insert("price".into(), serde_json::json!(cur));
                        } else {
                            t_obj.insert("enabled".into(), serde_json::json!(false));
                        }
                    } else {
                        t_obj.insert("enabled".into(), serde_json::json!(false));
                    }
                    slot += 1;
                }
            }
        }
    }
    Drawing::read(&obj).unwrap_or_else(|| prep.target.clone())
}

/// The colour fields of `drawing`, to put back on the copy the chart holds.
fn colour_look(drawing: &Drawing) -> serde_json::Map<String, serde_json::Value> {
    let value = drawing.value();
    [
        "color",
        "fillColor",
        "textColor",
        "backgroundColor",
        "borderColor",
        "lineColor",
    ]
    .into_iter()
    .filter_map(|key| value.get(key).map(|v| (key.to_string(), v.clone())))
    .collect()
}

/// Gives the drawing `id` these colours, as one change the chart saves (`Board::set_styles`
/// only sets how the next drawing of a tool starts).
fn recolour(
    board: &mut zt_core::drawings::Board,
    id: &str,
    look: &serde_json::Map<String, serde_json::Value>,
) {
    let Some(before) = board.get(id).cloned() else {
        return;
    };
    let mut after = before.clone();
    for (key, value) in look {
        after.set(key, value.clone());
    }
    if after != before {
        board.apply_mutations(vec![zt_core::drawings::Mutation {
            id: id.to_string(),
            before: Some(before),
            after: Some(after),
        }]);
    }
}

pub(in crate::app::zoni) use ops::drawing_time_price_points;

mod draw;
mod finish;
mod focus;
mod ops;
mod pick;
mod post;
mod settings_ui;
