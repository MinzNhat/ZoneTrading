//! The drawings on a chart: what the pointer and the keys do with them, and painting them.
//! The rules are in `domain::drawings`; this only connects them to the window.
use super::{gestures::Gesture, paint::decimals_of, theme_colour, CandleChart, ChartAction};
use makepad_widgets::*;
use zt_application::chart_settings::Key;
use zt_core::drawings::Board;
use zt_core::drawings::Cursor;
use zt_core::drawings::Drawing;
use zt_core::drawings::Mark;
use zt_core::drawings::Plane;
use zt_core::drawings::Pointer;
use zt_core::drawings::Pt;
use zt_core::drawings::Tag;
use zt_core::drawings::Tool;
use zt_core::layout::viewport::PriceScale;
use zt_core::layout::viewport::Viewport;
use zt_core::layout::Ids;
use zt_core::market::Candle;
use zt_core::market::ChartKind;
use zt_ui::{
    components::{rect, Weight},
    tokens::{Rgba, WHITE},
};

/// A knob: its half size, a smaller one for edges, and its border.
const KNOB: f64 = 5.0;
const SQUARE_KNOB: f64 = 4.0;
const KNOB_LINE: f64 = 1.5;

fn weight(bold: bool) -> Weight {
    if bold {
        Weight::Semibold
    } else {
        Weight::Regular
    }
}

/// Everything about the plot but its candles.
pub(super) struct Ground {
    bar: i64,
    view: Viewport,
    scale: PriceScale,
    decimals: usize,
    offset: f64,
    up: Rgba,
}

impl Ground {
    pub(super) fn plane<'a>(&self, candles: &'a [Candle], timeframe: &'a str) -> Plane<'a> {
        Plane {
            candles,
            bar: self.bar,
            timeframe,
            view: self.view,
            scale: self.scale,
            decimals: self.decimals,
            offset: self.offset,
            up: self.up,
        }
    }
}

impl CandleChart {
    pub fn board(&self) -> &Board {
        &self.board
    }

    /// Changes the board from outside, and tells what came of it.
    pub fn edit_board(&mut self, cx: &mut Cx, edit: impl FnOnce(&mut Board, &mut Ids, &Plane)) {
        self.with_board(cx, edit);
        self.redraw(cx);
    }

    /// Starts synchronous mutation collection for a Zoni draw batch so `flush_zoni_draw_batch`
    /// never races with Makepad's deferred `ChartAction::Drawn` action queue.
    pub fn begin_zoni_batch(&mut self) {
        self.zoni_batch = true;
        self.zoni_changes.clear();
    }

    /// Ends synchronous Zoni mutation collection and returns all mutations recorded during the batch.
    pub fn end_zoni_batch(&mut self) -> Vec<zt_core::drawings::Mutation> {
        self.zoni_batch = false;
        std::mem::take(&mut self.zoni_changes)
    }

    /// A setting of the hand that draws. It needs no candles.
    pub fn set_board(&mut self, cx: &mut Cx, set: impl FnOnce(&mut Board)) {
        set(&mut self.board);
        self.redraw(cx);
    }

    /// The drawings of this symbol, for a chart that showed another one.
    pub fn open_drawings(&mut self, cx: &mut Cx, drawings: Vec<Drawing>) {
        self.board.open(drawings);
        self.redraw(cx);
    }

    /// The same drawings as they are by now.
    pub fn replace_drawings(&mut self, cx: &mut Cx, drawings: Vec<Drawing>) {
        self.board.replace(drawings);
        self.redraw(cx);
    }

    /// Runs with the board and the place of everything on the plot. `None` without candles.
    fn with_board<R>(
        &mut self,
        cx: &mut Cx,
        run: impl FnOnce(&mut Board, &mut Ids, &Plane) -> R,
    ) -> Option<R> {
        let (scale, timeframe) = (self.scale()?, self.timeframe?);
        let mut board = std::mem::take(&mut self.board);
        let mut ids = self.ids.clone();
        let names = |board: &Board| -> Vec<String> {
            let chosen = board.chosen().into_iter();
            chosen.map(|one| one.id().to_string()).collect()
        };
        let before = (board.tool(), names(&board));
        let plane = self.ground(scale);
        let plane = plane.plane(self.shown(), timeframe.as_str());
        let result = run(&mut board, &mut ids, &plane);
        // First the tool: hearing of a change, the app gives every chart the tool it knows.
        if before.0 != board.tool() {
            cx.widget_action(self.uid, ChartAction::Tool(board.tool()));
        }
        let changes = board.take_changes();
        if !changes.is_empty() {
            if self.zoni_batch {
                self.zoni_changes.extend(changes);
                cx.widget_action(self.uid, ChartAction::Chosen);
            } else {
                cx.widget_action(self.uid, ChartAction::Drawn(changes));
            }
        }
        if let Some(id) = board.take_editing() {
            cx.widget_action(self.uid, ChartAction::Words(id));
        }
        if before.1 != names(&board) {
            cx.widget_action(self.uid, ChartAction::Chosen);
        }
        self.board = board;
        self.ids = ids;
        Some(result)
    }

    /// How prices are written: their decimals, and what is added to them.
    pub fn decimals_shown(&self) -> (usize, f64) {
        let look = self.look.as_ref();
        let newest = self.candles.last().map_or(1.0, |candle| candle.close);
        let decimals = look.and_then(|look| look.decimals).or(self.digits);
        let offset = look.map_or(0.0, |look| look.price_offset);
        (decimals.unwrap_or_else(|| decimals_of(newest)), offset)
    }

    pub(super) fn ground(&self, scale: PriceScale) -> Ground {
        let (decimals, offset) = self.decimals_shown();
        Ground {
            bar: self.bar_seconds(),
            view: self.view,
            scale,
            decimals,
            offset,
            up: theme_colour(Key::UpBorder, &self.palette, None),
        }
    }

    fn pointer(&self, at: Vec2d, shift: bool, finger: bool) -> Pointer {
        let at = at - self.plot.pos;
        Pointer {
            at: Pt { x: at.x, y: at.y },
            shift,
            finger,
        }
    }

    /// Whether the press belongs to the drawings. If not, the chart moves.
    pub(super) fn press_board(&mut self, cx: &mut Cx, finger: &FingerDownEvent) -> bool {
        let touch = finger.device.is_touch();
        let pointer = self.pointer(finger.abs, finger.modifiers.shift, touch);
        let twice = finger.tap_count == 2;
        self.board.ctrl = finger.modifiers.is_primary();
        let mut wants = None;
        let taken = self.with_board(cx, |board, ids, plane| {
            let taken = board.press(plane, pointer, ids);
            if twice && board.finish(plane) {
                return true;
            }
            if twice && taken && board.tool().is_none() {
                let chosen = board.chosen();
                let chosen = chosen
                    .first()
                    .map(|one| (one.has_words(), one.id().to_string()));
                if let Some((has_words, id)) = chosen {
                    board.cancel();
                    if has_words {
                        board.edit_text(&id);
                    } else {
                        wants = Some(id);
                    }
                }
            }
            taken
        });
        if let Some(id) = wants {
            cx.widget_action(self.uid, ChartAction::DrawingSettings(id));
        }
        taken == Some(true)
    }

    /// The pointer goes over the board, or drags something on it.
    pub(super) fn glide_board(
        &mut self,
        cx: &mut Cx,
        at: Vec2d,
        shift: bool,
        finger: bool,
        down: bool,
    ) -> Cursor {
        let pointer = self.pointer(at, shift, finger);
        let cursor = self.with_board(cx, |board, _, plane| board.glide(plane, pointer, down));
        cursor.unwrap_or(Cursor::Free)
    }

    /// Drawing geometry only needs the newest constrained point for a displayed frame.
    /// Freehand paths bypass this queue so every supplied stroke sample is retained.
    pub(super) fn flush_draw_motion(&mut self, cx: &mut Cx) {
        let Some((at, shift, touch)) = self.pending_draw_motion.take() else {
            return;
        };
        // The Ctrl box is pulled through this queue too on a tablet: without it the box only
        // showed once the finger was lifted.
        let pulling = self.board.is_busy() || self.board.marquee().is_some();
        if self.gesture != Gesture::Draw || !pulling {
            return;
        }
        self.hand = self.glide_board(cx, at, shift, touch, true);
        self.crosshair = Some(at);
    }

    pub(super) fn release_board(&mut self, cx: &mut Cx, at: Vec2d, shift: bool, touch: bool) {
        self.pending_draw_motion = None;
        // Commit the exact final pointer and modifier state even if no frame painted it yet.
        self.hand = self.glide_board(cx, at, shift, touch, true);
        let pointer = self.pointer(at, shift, touch);
        self.with_board(cx, |board, _, plane| board.release(plane, pointer));
    }

    /// Injects a synthetic pointer-down into `Board` for Zoni live drawing (with magnet
    /// temporarily off so magnet never pulls Zoni off its exact target).
    /// A drawing of the rail tool `tool` through `points` (time, price), built as the tool
    /// itself would on this chart, without putting it on the board.
    pub fn sketch_tool(
        &mut self,
        cx: &mut Cx,
        tool: zt_core::drawings::Tool,
        id: &str,
        points: &[(f64, f64)],
    ) -> Option<Drawing> {
        self.with_board(cx, |board, _, plane| board.sketch(tool, id, points, plane))
    }

    pub fn synthetic_draw_down(&mut self, cx: &mut Cx, abs: Vec2d) -> bool {
        self.zoni_before = Some(
            self.board
                .drawings()
                .iter()
                .map(|one| one.id().to_string())
                .collect(),
        );
        let saved_magnet = self.board.magnet;
        self.board.magnet = zt_core::drawings::Magnet::Off;
        let pointer = self.pointer(abs, false, false);
        let taken = self.with_board(cx, |board, ids, plane| board.press(plane, pointer, ids));
        self.board.magnet = saved_magnet;
        self.crosshair = Some(abs);
        self.redraw(cx);
        taken == Some(true)
    }

    /// Injects a synthetic pointer-move while dragging so the live `Board` preview grows
    /// frame-by-frame under Zoni's cursor.
    pub fn synthetic_draw_move(&mut self, cx: &mut Cx, abs: Vec2d) {
        let saved_magnet = self.board.magnet;
        self.board.magnet = zt_core::drawings::Magnet::Off;
        let pointer = self.pointer(abs, false, false);
        let _ = self.with_board(cx, |board, _, plane| board.glide(plane, pointer, true));
        self.board.magnet = saved_magnet;
        self.crosshair = Some(abs);
        self.redraw(cx);
    }

    /// Injects a synthetic pointer-up into `Board` and returns the newly selected/created
    /// drawing id (if any).
    pub fn synthetic_draw_up(&mut self, cx: &mut Cx, abs: Vec2d) -> Option<String> {
        let saved_magnet = self.board.magnet;
        self.board.magnet = zt_core::drawings::Magnet::Off;
        let pointer = self.pointer(abs, false, false);
        let _ = self.with_board(cx, |board, _, plane| board.glide(plane, pointer, true));
        let _ = self.with_board(cx, |board, _, plane| board.release(plane, pointer));
        self.board.magnet = saved_magnet;
        self.crosshair = None;
        // Only a drawing the drag made counts: never one that was already there.
        let before = self.zoni_before.take().unwrap_or_default();
        let made = self
            .board
            .drawings()
            .iter()
            .map(|one| one.id().to_string())
            .find(|id| !before.contains(id));
        if made.is_none() {
            // A two-click tool still waits for its second point: drop it, or the next press
            // would finish it into a copy beside Zoni's own drawing.
            self.board.cancel();
        }
        self.redraw(cx);
        made
    }

    /// Lets go after a synthetic drag without deciding yet: a tool with more points waits for
    /// its next presses (see `synthetic_click` and `synthetic_done`).
    pub fn synthetic_release(&mut self, cx: &mut Cx, abs: Vec2d) {
        let saved_magnet = self.board.magnet;
        self.board.magnet = zt_core::drawings::Magnet::Off;
        let pointer = self.pointer(abs, false, false);
        let _ = self.with_board(cx, |board, _, plane| board.glide(plane, pointer, true));
        let _ = self.with_board(cx, |board, _, plane| board.release(plane, pointer));
        self.board.magnet = saved_magnet;
        self.redraw(cx);
    }

    /// One press and release at `abs`, as a click that puts the tool's next point.
    pub fn synthetic_click(&mut self, cx: &mut Cx, abs: Vec2d) {
        let saved_magnet = self.board.magnet;
        self.board.magnet = zt_core::drawings::Magnet::Off;
        let pointer = self.pointer(abs, false, false);
        let _ = self.with_board(cx, |board, _, plane| board.glide(plane, pointer, false));
        let _ = self.with_board(cx, |board, ids, plane| board.press(plane, pointer, ids));
        let _ = self.with_board(cx, |board, _, plane| board.release(plane, pointer));
        self.board.magnet = saved_magnet;
        self.crosshair = Some(abs);
        self.redraw(cx);
    }

    /// The pointer moves to `abs` while held, as along a freehand stroke.
    pub fn synthetic_hover(&mut self, cx: &mut Cx, abs: Vec2d) {
        let pointer = self.pointer(abs, false, false);
        let _ = self.with_board(cx, |board, _, plane| board.glide(plane, pointer, false));
        self.crosshair = Some(abs);
        self.redraw(cx);
    }

    /// Points the drawing being placed has so far.
    pub fn synthetic_placed(&self) -> usize {
        self.board.placed_points()
    }

    /// Ends an open path (path, polyline).
    pub fn synthetic_finish(&mut self, cx: &mut Cx) {
        let _ = self.with_board(cx, |board, _, plane| board.finish(plane));
        self.redraw(cx);
    }

    /// Sets or clears the Ctrl-marquee selection box from window-absolute coordinates.
    pub fn synthetic_marquee(&mut self, cx: &mut Cx, rect: Option<(Vec2d, Vec2d)>) {
        let local = rect.map(|(from, to)| {
            (
                Pt {
                    x: from.x - self.plot.pos.x,
                    y: from.y - self.plot.pos.y,
                },
                Pt {
                    x: to.x - self.plot.pos.x,
                    y: to.y - self.plot.pos.y,
                },
            )
        });
        self.board.set_marquee(local);
        self.crosshair = rect.map(|(_, to)| to);
        self.redraw(cx);
    }

    /// The drawing the synthetic presses made, if any; anything left half placed is dropped.
    pub fn synthetic_done(&mut self, cx: &mut Cx) -> Option<String> {
        let before = self.zoni_before.take().unwrap_or_default();
        let made = self
            .board
            .drawings()
            .iter()
            .map(|one| one.id().to_string())
            .find(|id| !before.contains(id));
        if made.is_none() {
            self.board.cancel();
        }
        // A note's own editor would open over Zoni's work: Zoni types the words itself.
        let _ = self.board.take_editing();
        self.crosshair = None;
        self.redraw(cx);
        made
    }

    /// Cancels any in-progress board drag/placement and clears synthetic previews.
    pub fn cancel_synthetic_draw(&mut self, cx: &mut Cx) {
        self.zoni_before = None;
        self.board.cancel();
        self.zoni_previews.clear();
        self.crosshair = None;
        self.redraw(cx);
    }

    /// The right mouse button ends an open path, or chooses the drawing under it.
    pub(super) fn point_out(&mut self, cx: &mut Cx, at: Vec2d) -> Option<bool> {
        let pointer = self.pointer(at, false, false);
        self.with_board(cx, |board, _, plane| {
            if board.finish(plane) {
                return None;
            }
            if board.is_busy() || board.tool().is_some() {
                board.escape();
                return None;
            }
            let found = board.at(pointer.at, false).map(str::to_string);
            let Some(id) = found else {
                return Some(false);
            };
            if !board.chosen().iter().any(|one| one.id() == id) {
                board.choose(&id);
            }
            Some(true)
        })
        .unwrap_or(Some(false))
    }

    /// A key while the keyboard belongs to the chart. Returns whether the drawings wanted it.
    pub fn handle_key(
        &mut self,
        cx: &mut Cx,
        key: &KeyEvent,
        keys: &zt_application::preferences::shortcuts::Keymap,
    ) -> bool {
        if self.board.is_typing() {
            return false;
        }
        use zt_application::preferences::shortcuts::{tool_of, Scope};
        let held = key.modifiers;
        let control = held.control || held.logo;
        let step = if held.shift { 10.0 } else { 1.0 };
        // Arrows move the table under the pointer, as a drawing is nudged.
        if !control && self.nudge_table(cx, key.key_code, step) {
            return true;
        }
        // The keys chosen in Keyboard shortcuts come first.
        let chosen = crate::features::shortcuts::chord_of(key)
            .and_then(|pressed| keys.action_for(&pressed, &[Scope::Drawing]));
        let done = self.with_board(cx, |board, ids, plane| match chosen {
            Some("drawing.undo") => board.undo(),
            Some("drawing.redo") => board.redo(),
            Some("drawing.copy") => board.copy(),
            Some("drawing.paste") => board.paste(plane, ids),
            Some("drawing.duplicate") => board.duplicate(plane, ids),
            Some(id) if tool_of(id).is_some() => {
                board.set_tool(tool_of(id).and_then(Tool::of));
                true
            }
            _ => match key.key_code {
                _ if control || held.alt => false,
                KeyCode::Escape => board.escape(),
                KeyCode::ReturnKey | KeyCode::NumpadEnter => board.finish(plane),
                KeyCode::Backspace => board.unplace() || board.delete(),
                KeyCode::Delete => board.delete(),
                KeyCode::ArrowLeft => board.nudge(plane, -step, 0.0),
                KeyCode::ArrowRight => board.nudge(plane, step, 0.0),
                KeyCode::ArrowUp => board.nudge(plane, 0.0, -step),
                KeyCode::ArrowDown => board.nudge(plane, 0.0, step),
                _ => false,
            },
        });
        let done = done == Some(true);
        if done {
            self.redraw(cx);
        }
        done
    }

    /// Updates the live WYSIWYG text being typed directly on the chart.
    pub fn set_live_text(&mut self, cx: &mut Cx, id: &str, text: &str) {
        self.board.set_live_text(id, text);
        self.redraw(cx);
    }

    /// Updates `(cursor_byte, anchor_byte)` of the live inline drawing text editor.
    pub fn set_live_selection(&mut self, cx: &mut Cx, selection: (usize, usize)) {
        self.board.set_live_selection(selection);
        self.redraw(cx);
    }

    /// Scrolls the viewport horizontally to center on the chosen drawing's anchor time.
    pub fn scroll_to_drawing(&mut self, cx: &mut Cx, id: &str) {
        let Some(drawing) = self.board.get(id) else {
            return;
        };
        if self.candles.is_empty() {
            return;
        }
        let raw_time = drawing
            .number("time")
            .or_else(|| drawing.number("points/0/time"));
        let Some(mut ts) = raw_time.filter(|t| t.is_finite() && *t > 0.0) else {
            return;
        };
        if ts > 1e11 {
            ts /= 1_000.0;
        }
        let idx = self
            .candles
            .partition_point(|c| (c.time.value() as f64) < ts)
            .min(self.candles.len() - 1);
        let half_bars = (self.plot.size.x / self.view.spacing.max(1.0)) * 0.5;
        self.view.right = idx as f64 + half_bars;
        self.prices = None;
        self.redraw(cx);
    }

    pub fn clear_live_text(&mut self, cx: &mut Cx) {
        self.board.clear_live_text();
        self.redraw(cx);
    }

    /// Paints every drawing (and read-only Pine `zt.position` outputs), returning axis tags.
    pub(super) fn paint_drawings(&mut self, cx: &mut Cx2d) -> Vec<Tag> {
        let (Some(scale), Some(timeframe)) = (self.scale(), self.timeframe) else {
            self.board.clear_shapes();
            return Vec::new();
        };
        let pine_drawings = self.studies.pine_drawings();
        if self.board.drawings().is_empty()
            && pine_drawings.is_empty()
            && self.board.is_calm()
            && self.board.tool().is_none()
        {
            self.board.clear_shapes();
            return Vec::new();
        }
        self.board
            .set_placeholder(self.locale.text(crate::i18n::Message::TypeText));
        let ground = self.ground(scale);
        let candles = match self.kind {
            ChartKind::HeikinAshi => &self.smoothed,
            _ => &self.candles,
        };
        let plane = ground.plane(candles, timeframe.as_str());
        let hover_only = self
            .look
            .as_ref()
            .is_none_or(|look| look.indicator_labels_on_hover);
        let pointer = self.pointed().map(|(x, y)| Pt { x, y });
        let finger = cfg!(target_os = "android");
        let paint = &mut self.paint;
        let mut measure =
            |text: &str, size: f64, bold: bool| paint.measure(cx, text, size, weight(bold)).x;
        let mut tags = Vec::new();
        let mut marks: Vec<Mark> = Vec::new();
        // Paint read-only Pine `zt.position` drawings first via `Shape::of` -> `position::draw`.
        for drawing in &pine_drawings {
            let base_looks = zt_core::drawings::Looks {
                hover_only,
                ..zt_core::drawings::Looks::default()
            };
            let Some(mut shape) =
                zt_core::drawings::Shape::of(drawing, &plane, base_looks, &mut measure)
            else {
                continue;
            };
            // When hover-only is enabled, reveal stats labels only for the hovered position
            // using the drawing's existing hit-test (`Shape::hit`).
            if hover_only {
                if let Some(at) = pointer {
                    if shape.hit(at, finger).is_some() {
                        if let Some(active_shape) = zt_core::drawings::Shape::of(
                            drawing,
                            &plane,
                            zt_core::drawings::Looks {
                                active: true,
                                hover_only: true,
                                ..zt_core::drawings::Looks::default()
                            },
                            &mut measure,
                        ) {
                            shape = active_shape;
                        }
                    }
                }
            }
            tags.extend(shape.tags.iter().copied());
            marks.extend(
                shape
                    .marks
                    .into_iter()
                    .filter(|mark| !matches!(mark, Mark::Knob { .. })),
            );
        }
        let preview = self.board.preview(&plane, &mut measure);
        let shapes = self.board.show(&plane, &mut measure).iter();
        let shapes = shapes.chain(&preview);
        // A Zoni preview with a drawing's id stands in for it while Zoni pulls its knobs.
        let stand_ins: Vec<&str> = self.zoni_previews.iter().map(|d| d.id()).collect();
        let shapes = shapes.filter(|shape| !stand_ins.contains(&shape.id.as_str()));
        for shape in shapes {
            tags.extend(shape.tags.iter().copied());
            marks.extend(shape.marks.iter().cloned());
        }
        // Live growing previews for secondary Zoni cursors in multi-cursor waves.
        for drawing in &self.zoni_previews {
            if let Some(shape) = zt_core::drawings::Shape::of(
                drawing,
                &plane,
                zt_core::drawings::Looks {
                    active: true,
                    ..zt_core::drawings::Looks::default()
                },
                &mut measure,
            ) {
                tags.extend(shape.tags.iter().copied());
                marks.extend(shape.marks);
            }
        }
        self.paint_marks(cx, &marks);
        // The box being pulled with Ctrl to choose several at once.
        if let Some((from, to)) = self.board.marquee() {
            let (left, top) = (from.x.min(to.x), from.y.min(to.y));
            let size = dvec2((from.x - to.x).abs(), (from.y - to.y).abs());
            let place = Rect {
                pos: self.plot.pos + dvec2(left, top),
                size,
            };
            // As choosing icons on a desktop: a clear tinted box with a thin even edge; what lies
            // fully inside it lights up while it is pulled.
            let accent = self.palette.accent;
            let ground = self.palette.background;
            let light = (ground[0] + ground[1] + ground[2]) / 3.0 > 0.5;
            let (tint, edge) = match light {
                true => (0.12, 0.80),
                false => (0.20, 0.95),
            };
            let fill = zt_ui::tokens::alpha(accent, tint);
            let line = zt_ui::tokens::alpha(accent, edge);
            self.paint.layer(cx);
            self.paint.bordered(cx, place, fill, 1.0, (line, 1.0));
            // How many it catches, on the corner where the pointer is.
            let count = self.board.marquee_count();
            if count > 0 {
                let text = count.to_string();
                let size = 11.0;
                let wide = self.paint.measure(cx, &text, size, Weight::Medium).x + 10.0;
                let corner = self.plot.pos + dvec2(to.x, to.y);
                let at = Rect {
                    pos: corner + dvec2(6.0, 6.0),
                    size: dvec2(wide.max(18.0), 18.0),
                };
                self.paint.face(cx, at, accent, 9.0);
                let ink = (size, Weight::Medium, self.palette.accent_text);
                self.paint.text(cx, &text, at, 0.5, ink);
            }
        }
        tags
    }

    fn paint_marks(&mut self, cx: &mut Cx2d, marks: &[Mark]) {
        if marks.is_empty() {
            return;
        }
        let start = self.plot.pos;
        let place = |at: &Pt| dvec2(start.x + at.x, start.y + at.y);
        cx.push_clip_rect(self.plot);
        self.draw_face.new_draw_call(cx);
        self.draw_band.new_draw_call(cx);
        self.draw_line.new_draw_call(cx);
        for mark in marks {
            match mark {
                Mark::Face { corners, colour } => {
                    let [a, b, c] = corners;
                    self.draw_face
                        .triangle(cx, [place(a), place(b), place(c)], *colour);
                }
                Mark::Band {
                    zone,
                    colours,
                    across,
                } => {
                    let at = rect(
                        start.x + zone.left,
                        start.y + zone.top,
                        zone.width(),
                        zone.height(),
                    );
                    self.draw_band.run(cx, at, *colours, *across);
                }
                Mark::Line {
                    from,
                    to,
                    width,
                    colour,
                    dash,
                    phase,
                } => {
                    self.draw_line.set_dash(*dash, *phase);
                    self.draw_line
                        .line(cx, place(from), place(to), *width, *colour);
                }
                _ => {}
            }
        }
        self.draw_line.set_dash([0.0; 4], 0.0);
        self.paint.layer(cx);
        for mark in marks {
            match mark {
                Mark::Card {
                    zone,
                    radius,
                    ground,
                    border,
                    width,
                } => {
                    let at = rect(
                        start.x + zone.left,
                        start.y + zone.top,
                        zone.width(),
                        zone.height(),
                    );
                    self.paint
                        .bordered(cx, at, *ground, *radius, (*border, *width));
                }
                Mark::Text {
                    at,
                    text,
                    size,
                    bold,
                    colour,
                    pivot,
                    angle,
                } => {
                    let at = rect(start.x + at.x, start.y + at.y, 10_000.0, size * 1.2);
                    let ink = (*size, weight(*bold), *colour);
                    self.paint
                        .text_rotated(cx, text, at, 0.0, ink, place(pivot), *angle);
                }
                _ => {}
            }
        }
        // Knobs lie over the words of other drawings.
        self.paint.layer(cx);
        for mark in marks {
            let Mark::Knob { at, square, colour } = mark else {
                continue;
            };
            let half = if *square { SQUARE_KNOB } else { KNOB };
            let at = rect(
                start.x + at.x - half,
                start.y + at.y - half,
                half * 2.0,
                half * 2.0,
            );
            // Every knob is round; the ones of edges are only smaller.
            self.paint
                .bordered(cx, at, WHITE, half, (*colour, KNOB_LINE));
        }
        cx.pop_clip_rect();
    }

    /// The prices of drawings at the axis, under the label of the last price.
    pub(super) fn paint_tags(&mut self, cx: &mut Cx2d, tags: &[Tag], scale: &PriceScale) {
        let Some(look) = self.look.clone() else {
            return;
        };
        let plot = self.plot;
        for tag in tags {
            let y = scale.y_of(tag.price);
            if !(0.0..=plot.size.y).contains(&y) {
                continue;
            }
            let text = self.price_text(&look, tag.price);
            let at = rect(
                plot.pos.x + plot.size.x,
                plot.pos.y + y - 9.0,
                super::PRICE_AXIS,
                18.0,
            );
            self.paint.face(cx, at, tag.ground, 2.0);
            let ink = (11.0, Weight::Regular, tag.text);
            self.paint.text(cx, &text, at, 0.5, ink);
        }
    }

    /// A second finger turns drawing into moving the chart.
    pub(super) fn drop_board(&mut self) {
        self.pending_draw_motion = None;
        if self.gesture == Gesture::Draw {
            self.board.cancel();
            self.gesture = Gesture::None;
        }
    }
}
