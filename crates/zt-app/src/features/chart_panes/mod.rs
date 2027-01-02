//! The charts of the open workspace beside each other: where each one lies, the lines between
//! them that can be dragged, and moving a chart to the place of another.
mod arrangements;
pub mod board;
mod pane;

pub use arrangements::{ArrangementPickerWidgetRefExt, Picked};
pub use pane::{ChartPane, PaneAction, PaneState};

use makepad_widgets::makepad_draw::event::TouchState;
use makepad_widgets::*;
use zt_core::layout::arrangement::{Axis, Boundary, Shape, Tracks, MOST_CHARTS};
use zt_ui::{
    components::{rect, Painter, Weight},
    tokens::{alpha, vec, Theme, PHONE_WIDTH},
};

/// How far from a line a press still takes it.
const REACH: f64 = 6.0;
const LINE: f64 = 1.0;
/// A screen whose short side is below this is a phone's (tablets start near 600).
const PHONE_SIDE: f64 = 520.0;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.ChartGridBase = #(ChartGrid::register_widget(vm))
        mod.widgets.ChartGrid = set_type_default() do mod.widgets.ChartGridBase{
            width: Fill height: Fill
            // The others are made like this one when they are needed.
            pane := ChartPane{}
        }
    }
}
use dsl::script_mod as grid_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    pane::script_mod(vm);
    board::script_mod(vm);
    arrangements::script_mod(vm);
    grid_script_mod(vm);
}

#[derive(Clone, Debug, Default)]
pub enum GridAction {
    /// Pressed somewhere: the keyboard, the search and the settings are for this chart now.
    Activate(usize),
    /// These two change places.
    Swapped(usize, usize),
    Tracks(Tracks),
    /// The room became as narrow as on a phone, or wide again.
    Resized,
    /// Pressed beside the chart that fills the room: all of them come back.
    LeaveSolo(usize),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ChartGrid {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[live]
    draw_line: DrawColor,
    #[live]
    paint: Painter,

    #[rust]
    panes: Vec<WidgetRef>,
    #[rust]
    shape: Shape,
    #[rust(Shape::default().tracks().clone())]
    tracks: Tracks,
    #[rust]
    room: Rect,
    #[rust]
    narrow: bool,
    /// The screen of a phone, upright or on its side: its short side is a phone's.
    #[rust]
    phone: bool,
    #[rust]
    lines: Vec<Boundary>,
    #[rust]
    line_areas: Vec<Area>,
    #[rust]
    hovered: Option<usize>,
    /// Where a line was taken, and the tracks at that moment.
    #[rust]
    drag: Option<(Vec2d, Tracks)>,
    /// The chart being moved.
    #[rust]
    moving: Option<usize>,
    /// The chart currently hovered as the drop target while dragging.
    #[rust]
    drop_target: Option<usize>,
    /// Left, top, right and bottom: room kept for the docked drawing toolbar.
    #[rust]
    inset: [f64; 4],
    /// The chart that fills the room of all of them for now; the others wait unseen.
    #[rust]
    solo: Option<usize>,
    /// The chart growing back into its place after it filled the room.
    #[rust]
    leaving: Option<usize>,
    /// How far the chart has grown out of its place, 0 to 1, where it is going, and when it
    /// last moved.
    #[rust]
    zoom: f64,
    #[rust]
    zoom_goal: f64,
    #[rust]
    zoom_at: f64,
    #[rust]
    zoom_frame: NextFrame,
    /// The chart that fills the room is drawn in a list of its own, above the others.
    #[rust]
    solo_list: Option<DrawList2d>,
}

/// How long the chart takes to grow out of its place or back into it.
const ZOOM_SECONDS: f64 = 0.22;
/// The room left around the grown chart, where the others show behind it.
const ZOOM_PAD: f64 = 12.0;

impl ChartGrid {
    /// Where the charts are drawn, on the window.
    pub fn room(&self) -> Rect {
        self.room
    }

    fn tell(&self, cx: &mut Cx, action: GridAction) {
        cx.widget_action(self.widget_uid(), action);
    }

    /// Keeps room for the docked drawing toolbar: left, top, right and bottom.
    pub fn set_inset(&mut self, cx: &mut Cx, inset: [f64; 4]) {
        if self.inset != inset {
            self.inset = inset;
            self.view.redraw(cx);
        }
    }

    /// As narrow as on a phone, where only one chart fits.
    pub fn is_narrow(&self) -> bool {
        self.narrow
    }

    /// On a phone's screen, upright or on its side.
    pub fn is_phone(&self) -> bool {
        self.phone
    }

    /// The chart that fills the room for now, if one does.
    pub fn solo(&self) -> Option<usize> {
        self.solo
            .filter(|place| self.shape.count() > 1 && *place < self.shape.count())
    }

    /// Lets this chart fill the room of all of them, or gives the room back to all.
    pub fn toggle_solo(&mut self, cx: &mut Cx, place: usize) {
        if self.solo() == Some(place) {
            self.solo = None;
            self.leaving = Some(place);
            self.zoom_goal = 0.0;
        } else {
            if self.leaving != Some(place) {
                self.zoom = 0.0;
            }
            self.solo = Some(place);
            self.leaving = None;
            self.zoom_goal = 1.0;
        }
        self.zoom_at = Cx::time_now();
        self.zoom_frame = cx.new_next_frame();
        self.moving = None;
        self.drop_target = None;
        self.hovered = None;
        self.view.redraw(cx);
    }

    /// Where each chart lies in the room.
    fn places(&self, line: f64) -> Vec<zt_core::layout::arrangement::Place> {
        let size = self.room.size;
        self.tracks.places(&self.shape, size.x, size.y, line)
    }

    /// Where the chart that fills the room lies once grown: the room, less a margin where the
    /// others show behind it.
    fn solo_rect(&self) -> Rect {
        let pad = if self.room.size.x.min(self.room.size.y) > 360.0 {
            ZOOM_PAD
        } else {
            0.0
        };
        rect(
            self.room.pos.x + pad,
            self.room.pos.y + pad,
            (self.room.size.x - pad * 2.0).max(0.0),
            (self.room.size.y - pad * 2.0).max(0.0),
        )
    }

    /// Where a growing chart is drawn: between its place and the room, eased.
    fn zoom_rect(&self, from: Rect) -> Rect {
        let t = 1.0 - (1.0 - self.zoom.clamp(0.0, 1.0)).powi(3);
        let to = self.solo_rect();
        let mix = |a: f64, b: f64| a + (b - a) * t;
        rect(
            mix(from.pos.x, to.pos.x),
            mix(from.pos.y, to.pos.y),
            mix(from.size.x, to.size.x),
            mix(from.size.y, to.size.y),
        )
    }

    fn step_zoom(&mut self, cx: &mut Cx, event: &Event) {
        if self.zoom_frame.is_event(event).is_none() {
            return;
        }
        let now = Cx::time_now();
        let step = (now - self.zoom_at).clamp(0.0, 0.05) / ZOOM_SECONDS;
        self.zoom_at = now;
        self.zoom = if self.zoom_goal > self.zoom {
            (self.zoom + step).min(self.zoom_goal)
        } else {
            (self.zoom - step).max(self.zoom_goal)
        };
        if (self.zoom - self.zoom_goal).abs() > 1e-9 {
            self.zoom_frame = cx.new_next_frame();
        } else if self.zoom_goal == 0.0 {
            self.leaving = None;
        }
        self.view.redraw(cx);
    }

    pub fn arrange(&mut self, cx: &mut Cx, shape: &Shape, tracks: &Tracks) {
        self.make_panes(cx, shape.count());
        let other = self.shape != *shape;
        if other {
            self.solo = None;
        }
        if other || (self.drag.is_none() && self.tracks != *tracks) {
            self.shape = shape.clone();
            self.tracks = tracks.clone();
            self.drag = None;
            self.hovered = None;
            self.view.redraw(cx);
        }
    }

    /// Charts are made when a workspace first needs so many, and kept for the next one.
    fn make_panes(&mut self, cx: &mut Cx, count: usize) {
        if self.panes.is_empty() {
            self.panes.push(self.view.widget(cx, ids!(pane)));
        }
        let first = self.panes[0].borrow::<ChartPane>();
        let Some(like) = first.map(|pane| pane.like()) else {
            return;
        };
        for place in self.panes.len()..count.min(MOST_CHARTS) {
            let value: ScriptValue = like.as_object().into();
            let pane = cx.with_vm(|vm| WidgetRef::script_from_value(vm, value));
            let id = LiveId::from_str("pane").bytes_append(&[place as u8]);
            cx.widget_tree_insert_child_deep(self.view.widget_uid(), id, pane.clone());
            self.panes.push(pane);
        }
    }

    pub fn with_pane(&self, cx: &mut Cx, place: usize, run: impl FnOnce(&mut Cx, &mut ChartPane)) {
        let widget = self.panes.get(place);
        if let Some(mut pane) = widget.and_then(|pane| pane.borrow_mut::<ChartPane>()) {
            run(cx, &mut pane);
        }
    }

    /// With the place of the chart each one came from.
    pub fn pane_actions(&self, actions: &Actions) -> Vec<(usize, PaneAction)> {
        let mut found = Vec::new();
        for (place, pane) in self.panes.iter().enumerate() {
            let all = actions.filter_widget_actions_cast::<PaneAction>(pane.widget_uid());
            found.extend(all.into_iter().map(|action| (place, action)));
        }
        found
    }

    fn place_at(&self, point: Vec2d) -> Option<usize> {
        if let Some(solo) = self.solo() {
            return self.solo_rect().contains(point).then_some(solo);
        }
        let places = self.places(0.0);
        let at = point - self.room.pos;
        places.iter().position(|one| {
            (one.x..one.x + one.wide).contains(&at.x) && (one.y..one.y + one.tall).contains(&at.y)
        })
    }

    /// Any press makes its chart the active one, also on a button of it.
    fn handle_press(&mut self, cx: &mut Cx, event: &Event) {
        let point = match event {
            Event::MouseDown(press) => Some(press.abs),
            Event::TouchUpdate(touch) => {
                let mut points = touch.touches.iter();
                let start = points.find(|one| matches!(one.state, TouchState::Start));
                start.map(|one| one.abs)
            }
            _ => None,
        };
        if cx.sweep_lock_area().is_none() {
            if let Some(place) = point.and_then(|point| self.place_at(point)) {
                self.tell(cx, GridAction::Activate(place));
            } else if let Some(solo) = self.solo() {
                // Beside the grown chart, on the others behind it: they come back.
                let beside = point.filter(|point| self.room.contains(*point));
                if beside.is_some() {
                    self.tell(cx, GridAction::LeaveSolo(solo));
                }
            }
        }
    }

    fn handle_lines(&mut self, cx: &mut Cx, event: &Event) {
        for (index, line) in self.lines.clone().into_iter().enumerate() {
            let upright = line.axis == Axis::Columns;
            let cursor = if upright {
                MouseCursor::ColResize
            } else {
                MouseCursor::RowResize
            };
            let area = self.line_areas.get(index).copied().unwrap_or_default();
            match event.hits(cx, area) {
                Hit::FingerHoverIn(_) | Hit::FingerHoverOver(_) => {
                    cx.set_cursor(cursor);
                    if self.hovered != Some(index) {
                        self.hovered = Some(index);
                        self.view.redraw(cx);
                    }
                }
                Hit::FingerHoverOut(_) if self.drag.is_none() => {
                    self.hovered = None;
                    self.view.redraw(cx);
                }
                Hit::FingerDown(press) => {
                    self.hovered = Some(index);
                    self.drag = Some((press.abs, self.tracks.clone()));
                    cx.claim_finger_drag(press.digit_id);
                }
                Hit::FingerMove(press) => {
                    if let Some((from, tracks)) = &self.drag {
                        let moved = press.abs - *from;
                        let part = if upright {
                            moved.x / self.room.size.x.max(1.0)
                        } else {
                            moved.y / self.room.size.y.max(1.0)
                        };
                        self.tracks = tracks.dragged(line.axis, line.index, part);
                        cx.set_cursor(cursor);
                        self.view.redraw(cx);
                    }
                }
                Hit::FingerUp(_) => {
                    self.hovered = None;
                    self.view.redraw(cx);
                    if self.drag.take().is_some() {
                        self.tell(cx, GridAction::Tracks(self.tracks.clone()));
                    }
                }
                _ => {}
            }
        }
    }

    fn handle_grips(&mut self, cx: &mut Cx, event: &Event) {
        for place in 0..self.shape.count() {
            let mut grip = Area::Empty;
            self.with_pane(cx, place, |cx, pane| grip = pane.grip(cx));
            match event.hits(cx, grip) {
                Hit::FingerHoverIn(_) | Hit::FingerHoverOver(_) => {
                    cx.set_cursor(MouseCursor::Grab);
                }
                Hit::FingerDown(press) => {
                    self.moving = Some(place);
                    self.drop_target = Some(place);
                    cx.claim_finger_drag(press.digit_id);
                    cx.set_cursor(MouseCursor::Grabbing);
                    self.view.redraw(cx);
                }
                Hit::FingerMove(press) => {
                    cx.set_cursor(MouseCursor::Grabbing);
                    let target = self.place_at(press.abs);
                    if self.drop_target != target {
                        self.drop_target = target;
                        self.view.redraw(cx);
                    }
                }
                Hit::FingerUp(press) => {
                    let from = self.moving.take().filter(|_| !press.cancelled);
                    self.drop_target = None;
                    self.view.redraw(cx);
                    if let (Some(from), Some(to)) = (from, self.place_at(press.abs)) {
                        if from != to {
                            self.tell(cx, GridAction::Swapped(from, to));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn draw_lines(&mut self, cx: &mut Cx2d) {
        let palette = Theme::current(cx).palette();
        let (at, size) = (self.room.pos, self.room.size);
        self.lines = self.tracks.boundaries(&self.shape, size.x, size.y);
        self.line_areas.resize(self.lines.len(), Area::Empty);
        self.draw_line.new_draw_call(cx);
        for (index, line) in self.lines.iter().enumerate() {
            let upright = line.axis == Axis::Columns;
            let place = line.place;
            // Centred on the line, so thick.
            let around = |thick: f64| {
                let across = -(LINE + thick) * 0.5;
                let (x, y) = (at.x + place.x, at.y + place.y);
                if upright {
                    rect(x + across, y, thick, place.tall)
                } else {
                    rect(x, y + across, place.wide, thick)
                }
            };
            // Nothing lies on the line; it only lights up while it can be dragged.
            self.draw_line.color = vec(if self.hovered == Some(index) {
                palette.accent
            } else {
                palette.border
            });
            self.draw_line.draw_abs(cx, around(LINE));
            cx.add_rect_area(&mut self.line_areas[index], around(REACH * 2.0));
        }
    }
}

impl Widget for ChartGrid {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.step_zoom(cx, event);
        // Before the charts, which take every press that is left.
        self.handle_press(cx, event);
        let solo = self.solo();
        if self.shape.count() > 1 && solo.is_none() {
            self.handle_lines(cx, event);
            self.handle_grips(cx, event);
        }
        for (place, pane) in self.panes.iter().enumerate().take(self.shape.count()) {
            // A chart waiting unseen still hears what is not the pointer's: data, timers.
            if solo.is_some_and(|one| one != place) && event.requires_visibility() {
                continue;
            }
            pane.handle_event(cx, event, scope);
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        cx.begin_turtle(walk, Layout::flow_overlay());
        let [left, top, right, bottom] = self.inset;
        let whole = cx.turtle().rect();
        self.room = Rect {
            pos: whole.pos + dvec2(left, top),
            size: dvec2(
                (whole.size.x - left - right).max(0.0),
                (whole.size.y - top - bottom).max(0.0),
            ),
        };
        // Measure against the full window width rather than `self.room.size.x`, which shrinks
        // whenever docked side panels (`trade_spacer`, drawing rail) open — otherwise tablet
        // widths oscillate between narrow (overlay) and wide (docked) every frame.
        let pass = cx.current_pass_size();
        if pass.x > 1.0 {
            let narrow = pass.x < PHONE_WIDTH;
            // A small window on a computer is still a computer.
            let phone = cfg!(any(target_os = "android", target_os = "ios"))
                && pass.x.min(pass.y) < PHONE_SIDE;
            if narrow != self.narrow || phone != self.phone {
                self.narrow = narrow;
                self.phone = phone;
                self.tell(cx, GridAction::Resized);
            }
        }
        let places = self.places(LINE);
        let solo = self.solo();
        // The chart that fills the room, or still grows back into its place.
        let grown = solo
            .or(self.leaving)
            .filter(|one| *one < self.shape.count());
        let walk_at = |at: Rect| Walk {
            abs_pos: Some(at.pos),
            width: Size::Fixed(at.size.x),
            height: Size::Fixed(at.size.y),
            ..Walk::default()
        };
        let place_rect = |place: &zt_core::layout::arrangement::Place| {
            rect(
                self.room.pos.x + place.x,
                self.room.pos.y + place.y,
                place.wide,
                place.tall,
            )
        };
        for (index, (pane, place)) in self.panes.iter().zip(places.iter()).enumerate() {
            if grown == Some(index) {
                continue;
            }
            pane.draw_walk_all(cx, scope, walk_at(place_rect(place)));
        }
        if let Some(index) = grown {
            let palette = Theme::current(cx).palette();
            // The others fade behind a veil; the grown chart comes above it, in a list of its
            // own so none of the others' drawing lands on it.
            let t = self.zoom.clamp(0.0, 1.0);
            self.paint.layer(cx);
            self.paint.face(
                cx,
                self.room,
                alpha(palette.background, 0.55 * t as f32),
                0.0,
            );
            let at = places.get(index).map_or(self.room, place_rect);
            let at = self.zoom_rect(at);
            let list = self.solo_list.get_or_insert_with(|| DrawList2d::new(cx));
            list.begin_always(cx);
            // The chart leaves parts of its room unpainted: the others must not show there.
            self.paint.face(cx, at, palette.background, 0.0);
            if let Some(pane) = self.panes.get(index) {
                pane.draw_walk_all(cx, scope, walk_at(at));
            }
            let thin = 1.0 / cx.current_dpi_factor().max(1.0);
            let edge = rect(
                at.pos.x - thin,
                at.pos.y - thin,
                at.size.x + thin * 2.0,
                at.size.y + thin * 2.0,
            );
            self.paint
                .outlined(cx, edge, [0.0; 4], 0.0, alpha(palette.border, t as f32));
            if let Some(list) = self.solo_list.as_mut() {
                list.end(cx);
            }
        }
        if grown.is_none() {
            self.draw_lines(cx);
        } else {
            self.lines.clear();
            self.line_areas.clear();
        }
        if let Some(from) = self.moving {
            let palette = Theme::current(cx).palette();
            self.paint.layer(cx);
            if let Some(src) = places.get(from) {
                let area = rect(
                    self.room.pos.x + src.x + 2.0,
                    self.room.pos.y + src.y + 2.0,
                    (src.wide - 4.0).max(0.0),
                    (src.tall - 4.0).max(0.0),
                );
                self.paint.outlined(
                    cx,
                    area,
                    alpha(palette.background, 0.35),
                    6.0,
                    alpha(palette.muted, 0.6),
                );
            }
            if let Some(to) = self.drop_target.filter(|&to| to != from) {
                if let Some(dst) = places.get(to) {
                    let area = rect(
                        self.room.pos.x + dst.x + 4.0,
                        self.room.pos.y + dst.y + 4.0,
                        (dst.wide - 8.0).max(0.0),
                        (dst.tall - 8.0).max(0.0),
                    );
                    self.paint
                        .outlined(cx, area, alpha(palette.accent, 0.16), 6.0, palette.accent);
                    let badge_w = 88.0_f64.min((area.size.x - 16.0).max(40.0));
                    let badge_h = 26.0;
                    let badge = rect(
                        area.pos.x + (area.size.x - badge_w) * 0.5,
                        area.pos.y + (area.size.y - badge_h) * 0.5,
                        badge_w,
                        badge_h,
                    );
                    let mut bg = palette.surface;
                    bg[3] = 0.96;
                    self.paint.outlined(cx, badge, bg, 6.0, palette.accent);
                    self.paint.text(
                        cx,
                        &format!("{}  ⇄  {}", from + 1, to + 1),
                        badge,
                        0.5,
                        (11.5, Weight::Semibold, palette.accent),
                    );
                }
            }
        }
        cx.end_turtle();
        DrawStep::done()
    }
}
