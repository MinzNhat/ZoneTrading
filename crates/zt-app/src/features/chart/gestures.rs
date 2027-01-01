//! Drawing goes first: a tool, or a drawing under the pointer, takes the press.
//! Mouse: drag pans, wheel zooms, hover shows the crosshair. Dragging an axis stretches it, and a
//! double click on it goes back to what fits.
//! Touch: one finger pans, two fingers zoom and pan, long press moves the crosshair.
use super::{CandleChart, ChartAction, TIME_AXIS};
use makepad_widgets::makepad_draw::event::{TouchState, TouchUpdateEvent};
use makepad_widgets::*;
use zt_core::drawings::Cursor;
use zt_core::layout::viewport::PriceScale;

/// The cursor over the candles and the panes. Natively the chart paints its own small pointer
/// and hides the system one; a browser shows canvas frames a frame or two after the mouse
/// moved, so there the system cursor draws the cross and never trails the mouse.
pub(super) const OWN_POINTER: MouseCursor = if cfg!(target_arch = "wasm32") {
    MouseCursor::Crosshair
} else {
    MouseCursor::Hidden
};

/// How long a finger rests on the plot before the crosshair shows, in seconds.
const HOLD_SECS: f64 = 0.45;
/// How far a held finger may drift and still bring up the crosshair, in points.
const HOLD_SLOP: f64 = 8.0;

/// A glide starts only when the finger still moved this fast at release (points a second).
const COAST_MIN_PACE: f64 = 350.0;
/// The fastest a glide starts.
const COAST_MAX_PACE: f64 = 6000.0;
/// A glide ends below this speed.
const COAST_STOP_PACE: f64 = 25.0;
/// How fast a glide slows (per second, exponential): about as long as a phone list glides.
const COAST_FRICTION: f64 = 2.8;
/// A finger that held still this long before letting go does not glide.
const COAST_STALE: f64 = 0.08;
/// A mouse drag glides too, as on TradingView, but only after a quicker throw and for a
/// shorter way, so a careful drag stops where it is let go.
const MOUSE_COAST_MIN_PACE: f64 = 600.0;
const MOUSE_COAST_FRICTION: f64 = 5.0;
/// The moves the speed at release is worked out from, in seconds.
const PACE_WINDOW: f64 = 0.1;
/// The axes glide shorter and slower than the chart: a stretch grows with each step, so the
/// chart's glide carried them much too far.
const AXIS_COAST_FRICTION: f64 = 2.5;
const AXIS_COAST_MAX_PACE: f64 = 1500.0;
/// How fast the wheel zoom still to go runs out, in seconds: about 95% of a notch lands within
/// three of these, whatever the frame rate.
/// The browser already glides each notch over a few frames, and gliding it twice made the web
/// zoom lurch: there each part lands in the next frame whole.
const WHEEL_ZOOM_EASE: f64 = if cfg!(target_arch = "wasm32") {
    0.0
} else {
    0.04
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Gesture {
    #[default]
    None,
    Pan {
        last: Vec2d,
    },
    /// The price axis, taken at this height while the prices were like this.
    Prices {
        from: f64,
        scale: PriceScale,
    },
    /// The time axis, taken this far from its right end while bars were so wide.
    Times {
        from: f64,
        spacing: f64,
    },
    Pinch {
        middle: f64,
        distance: f64,
    },
    Crosshair,
    /// The press belongs to the drawings.
    Draw,
    /// The top edge of a pane; the first is the one under the axis of the times.
    PaneEdge {
        index: usize,
    },
    /// The axis of a pane, taken at this height while its values were like this.
    PaneValues {
        index: usize,
        from: f64,
        scale: PriceScale,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Plot,
    Prices,
    Times,
    /// The indicators below the axis of the times.
    Panes,
    /// The edge over a pane, which makes it taller or shorter.
    PaneEdge(usize),
    /// The axis at the right of a pane, which stretches its values.
    PaneAxis(usize),
}

/// How near the edge of a pane the pointer takes it.
const EDGE_REACH: f64 = 4.0;

impl CandleChart {
    /// The right-button menu at `at`: a drawing's own menu over a drawing, else the chart's.
    fn open_menu(&mut self, cx: &mut Cx, at: DVec2) {
        let on_plot = self.part_at(at) == Part::Plot;
        let found = match on_plot {
            true => self.point_out(cx, at),
            false => Some(false),
        };
        let price = self.price_text_at(at.y - self.plot.pos.y);
        let action = match found {
            None => return,
            Some(true) => ChartAction::DrawingMenu(at),
            Some(false) => ChartAction::Menu(at, price),
        };
        self.hand_over_pointer(cx);
        cx.widget_action(self.uid, action);
    }

    /// A popup opened from the chart takes the pointer from here: show the system one again
    /// and let the crosshair go, or the pointer stays hidden while the popup is open.
    pub(super) fn hand_over_pointer(&mut self, cx: &mut Cx) {
        cx.set_cursor(MouseCursor::Default);
        if self.crosshair.take().is_some() {
            self.area.redraw(cx);
        }
    }

    fn part_at(&self, point: Vec2d) -> Part {
        let at = point - self.plot.pos;
        let panes = self.pane_rects(self.studies.whole);
        let wide = self.plot.size.x + super::PRICE_AXIS;
        if (0.0..=wide).contains(&at.x) {
            let edge = panes
                .iter()
                .position(|one| (point.y - one.pos.y).abs() <= EDGE_REACH);
            if let Some(index) = edge {
                return Part::PaneEdge(index);
            }
        }
        let times = self.time_axis_top() - self.plot.pos.y;
        if at.y > self.plot.size.y && at.y < times {
            let inside = panes
                .iter()
                .position(|one| point.y >= one.pos.y && point.y < one.pos.y + one.size.y);
            match inside {
                Some(index) if at.x > self.plot.size.x => Part::PaneAxis(index),
                _ => Part::Panes,
            }
        } else if at.y >= times {
            Part::Times
        } else if at.x > self.plot.size.x {
            Part::Prices
        } else {
            Part::Plot
        }
    }

    /// The pointer inside the plot, measured from its corner.
    pub(super) fn pointed(&self) -> Option<(f64, f64)> {
        let at = self.crosshair? - self.plot.pos;
        let inside =
            (0.0..=self.plot.size.x).contains(&at.x) && (0.0..=self.plot.size.y).contains(&at.y);
        inside.then_some((at.x, at.y))
    }

    fn take_axis(&mut self, part: Part, point: Vec2d, twice: bool) {
        let at = point - self.plot.pos;
        self.crosshair = None;
        self.gesture = Gesture::None;
        match part {
            Part::Prices if twice => self.prices = None,
            Part::Times if twice => self.needs_reset = true,
            Part::Prices => {
                if let Some(scale) = self.scale() {
                    self.gesture = Gesture::Prices { from: at.y, scale };
                    self.axis_last_y = at.y;
                }
            }
            _ => {
                let from = (self.plot.size.x - at.x).max(1.0);
                let spacing = self.view.spacing;
                self.gesture = Gesture::Times { from, spacing };
                self.axis_last_x = from;
            }
        }
    }

    /// The edge over pane `index` follows the pointer: the first one moves all of them against
    /// the candles, any other moves the line between two panes.
    fn drag_pane_edge(&mut self, index: usize, y: f64) {
        let whole = self.studies.whole;
        if whole <= 0.0 {
            return;
        }
        let panes = self.pane_rects(whole);
        if index == 0 {
            // The panes end where the axis of the times begins.
            let bottom = self.plot.pos.y + whole - TIME_AXIS;
            self.studies.set_room((bottom - y) / whole);
            return;
        }
        let (Some(above), Some(below)) = (panes.get(index - 1), panes.get(index)) else {
            return;
        };
        let span = below.pos.y + below.size.y - above.pos.y;
        if span <= 2.0 * super::studies::LEAST_PANE {
            return;
        }
        let least = super::studies::LEAST_PANE / span;
        let part = ((y - above.pos.y) / span).clamp(least, 1.0 - least);
        let mut shares = self.studies.shares(panes.len());
        let pair = shares[index - 1] + shares[index];
        shares[index - 1] = pair * part;
        shares[index] = pair * (1.0 - part);
        self.studies.set_shares(shares);
    }

    /// The chart follows the pointer; up and down only when the prices do not fit themselves.
    fn pan(&mut self, moved: Vec2d) {
        self.view.pan(moved.x, self.candles.len());
        if let Some(scale) = self.scale().filter(|_| self.prices.is_some()) {
            let scale = scale.moved(moved.y);
            self.prices = Some((scale.top, scale.bottom));
        }
    }

    /// The chart draws its own pointer once it draws anything.
    fn show_cursor(&self, cx: &mut Cx) {
        let own = self.look.is_some() && !self.candles.is_empty();
        cx.set_cursor(match self.hand {
            Cursor::Hand => MouseCursor::Hand,
            Cursor::Grabbing => MouseCursor::Grabbing,
            Cursor::Free if own => OWN_POINTER,
            Cursor::Free => MouseCursor::Crosshair,
        });
    }

    /// Returns true when the picture changed.
    pub(super) fn handle_gestures(&mut self, cx: &mut Cx, event: &Event) -> bool {
        let hit = event.hits(cx, self.area);
        if let Event::TouchUpdate(touch) = event {
            if self.gesture != Gesture::None && self.handle_pinch(touch) {
                return true;
            }
        }
        // A new left press or touch: a ring or a line drag whose release was lost lets go,
        // or every move of this press would still go to it and the chart would not pan.
        if let Hit::FingerDown(finger) = &hit {
            if finger.mouse_button().is_none_or(|one| one.is_primary()) {
                self.ring_drop(cx);
                self.level_drag = None;
                self.edge_scroll = None;
            }
        }
        if self.handle_level_hit(cx, &hit) {
            return true;
        }
        if let Hit::FingerDown(finger) = &hit {
            if self.plus.is_some_and(|plus| plus.contains(finger.abs)) {
                let price = self.price_text_at(finger.abs.y - self.plot.pos.y);
                let at = self.plus.map_or(finger.abs, |plus| plus.pos);
                if let Some(price) = price {
                    self.hand_over_pointer(cx);
                    cx.widget_action(self.uid, ChartAction::PriceMenu(at, price));
                }
                return false;
            }
        }
        match hit {
            // A right press: dragged, it opens the quick ring; let go where it began, the menu.
            Hit::FingerDown(finger)
                if finger
                    .mouse_button()
                    .is_some_and(|button| button.is_secondary()) =>
            {
                cx.set_key_focus(self.area);
                match self.part_at(finger.abs) == Part::Plot {
                    true => self.ring_begin(finger.abs),
                    false => self.open_menu(cx, finger.abs),
                }
                true
            }
            Hit::FingerMove(finger) if self.ring.is_some() => {
                self.ring_move(cx, finger.abs);
                true
            }
            Hit::FingerUp(finger) if self.ring.is_some() => {
                let from = self.ring.map_or(finger.abs, |one| one.from);
                if self.ring_end(cx).is_none() {
                    self.open_menu(cx, from);
                }
                true
            }
            Hit::FingerDown(finger) => self.handle_finger_down(cx, finger),
            Hit::FingerMove(finger) => self.handle_finger_move(cx, finger),
            Hit::FingerLongPress(finger) => {
                if finger.device.is_touch() {
                    self.begin_touch_crosshair(cx, finger.abs);
                }
                true
            }
            Hit::FingerUp(finger)
                if self.picking && finger.was_tap() && self.part_at(finger.abs) == Part::Plot =>
            {
                self.gesture = Gesture::None;
                self.pick_at(cx, finger.abs.x)
            }
            Hit::FingerUp(finger) => self.handle_finger_up(cx, finger),
            Hit::FingerHoverIn(finger) | Hit::FingerHoverOver(finger) => {
                self.handle_finger_hover(cx, finger)
            }
            Hit::FingerHoverOut(_) => self.handle_finger_hover_out(cx),
            Hit::FingerScroll(wheel) => {
                self.coast = None;
                self.axis_coast = None;
                self.time_coast = None;
                if wheel.scroll.x.abs() > wheel.scroll.y.abs() {
                    self.view.pan(-wheel.scroll.x, self.candles.len());
                } else {
                    // The same zoom as before, spread over a few frames instead of one jump.
                    let log = -wheel.scroll.y.clamp(-240.0, 240.0) * 0.0015;
                    if WHEEL_ZOOM_EASE <= 0.0 {
                        // The Web hands the notch over in glided parts, one a frame: each lands
                        // now. Waiting for the next frame to zoom put the draw a frame later
                        // again, so a notch drew every other frame while the app drew each.
                        self.wheel_zoom = None;
                        self.zoom_at(wheel.abs.x, log.exp());
                        self.scale_easing = true;
                        self.redraw(cx);
                        return true;
                    }
                    let (pending, last) = self
                        .wheel_zoom
                        .map_or((0.0, Cx::time_now()), |(left, _, last, _)| (left, last));
                    self.wheel_zoom = Some((pending + log, wheel.abs.x, last, cx.new_next_frame()));
                }
                true
            }
            Hit::FingerPinch(pinch) => {
                self.zoom_at(pinch.abs.x, pinch.scale);
                true
            }
            _ => false,
        }
    }

    /// Handles pane close buttons and trade-level taps/drags before drawings and panning.
    fn handle_level_hit(&mut self, cx: &mut Cx, hit: &Hit) -> bool {
        // The lines of positions and orders come before drawings and panning.
        match hit {
            Hit::FingerDown(finger) if finger.mouse_button().is_none_or(|one| one.is_primary()) => {
                if let Some(id) = self.pane_close_at(finger.abs) {
                    cx.widget_action(self.uid, ChartAction::RemoveIndicator(id));
                    return true;
                }
                if let Some((index, action)) = self.level_at(finger.abs) {
                    if !action.is_drag() {
                        self.tap_level_action(cx, index, action, finger.abs);
                        return true;
                    }
                    self.begin_level_drag(index, finger.abs.y);
                    return true;
                }
            }
            Hit::FingerMove(finger) if self.level_drag.is_some() => {
                self.drag_level(finger.abs.y);
                // Near an edge the chart follows, as long as the line is held there.
                let moved = self.level_drag.is_some_and(|drag| drag.moved);
                if moved && self.near_edge(finger.abs.y) != 0.0 {
                    let last = self.edge_scroll.map_or(Cx::time_now(), |(_, last, _)| last);
                    self.edge_scroll = Some((finger.abs.y, last, cx.new_next_frame()));
                } else {
                    self.edge_scroll = None;
                }
                cx.set_cursor(MouseCursor::NsResize);
                return true;
            }
            Hit::FingerUp(_) if self.level_drag.is_some() => {
                self.edge_scroll = None;
                self.finish_level(cx);
                return true;
            }
            _ => {}
        }
        false
    }

    /// Handles a primary press on the plot, news pills, axes, or indicator panes.
    fn handle_finger_down(&mut self, cx: &mut Cx, finger: FingerDownEvent) -> bool {
        // A touch stops a glide where it is.
        self.coast = None;
        self.axis_coast = None;
        self.time_coast = None;
        self.pan_pace.clear();
        // The keys of the chart work again, wherever the keyboard was.
        cx.set_key_focus(self.area);
        if finger.device.is_touch() {
            self.crosshair = None;
        }
        // A news pill opens its card; anywhere else closes it.
        let pill = self
            .news_hits
            .iter()
            .find(|(at, _)| at.contains(finger.abs))
            .map(|(at, _)| at.pos.x + at.size.x * 0.5);
        if let Some(x) = pill {
            let same = self.news_open.is_some_and(|open| (open - x).abs() < 1.0);
            self.news_open = (!same).then_some(x);
            self.area.redraw(cx);
            return true;
        }
        if self.news_open.take().is_some() {
            self.area.redraw(cx);
        }
        match self.part_at(finger.abs) {
            Part::Plot if self.press_board(cx, &finger) => {
                if finger.tap_count == 2 {
                    let id = self
                        .board
                        .chosen()
                        .into_iter()
                        .next()
                        .filter(|one| one.has_words())
                        .map(|one| one.id().to_string());
                    if let Some(id) = id {
                        self.board.edit_text(&id);
                        if let Some(id) = self.board.take_editing() {
                            cx.widget_action(self.uid, ChartAction::Words(id));
                        }
                    }
                }
                // A text just placed has the keyboard by the end of this press.
                cx.fingers.mark_press_as_keeping_key_focus(finger.digit_id);
                self.gesture = Gesture::Draw;
            }
            Part::Plot | Part::Panes => {
                self.gesture = Gesture::Pan { last: finger.abs };
                if finger.device.is_touch() {
                    let timer = cx.start_timeout(HOLD_SECS);
                    self.hold = Some((timer, finger.abs));
                }
            }
            Part::PaneEdge(_) if finger.tap_count == 2 => {
                self.studies.reset_room();
                self.gesture = Gesture::None;
            }
            Part::PaneEdge(index) => self.gesture = Gesture::PaneEdge { index },
            Part::PaneAxis(index) if finger.tap_count == 2 => {
                self.studies.set_pane_values(index, None);
                self.gesture = Gesture::None;
            }
            Part::PaneAxis(index) => {
                self.crosshair = None;
                let panes = self.pane_rects(self.studies.whole);
                let place = panes.get(index).copied();
                let scale = place.and_then(|place| self.pane_scale(index, place));
                if let (Some(place), Some(scale)) = (place, scale) {
                    let from = finger.abs.y - place.pos.y;
                    self.gesture = Gesture::PaneValues { index, from, scale };
                }
            }
            axis => self.take_axis(axis, finger.abs, finger.tap_count == 2),
        }
        cx.claim_finger_drag(finger.digit_id);
        if cfg!(target_os = "android")
            && matches!(self.gesture, Gesture::Pan { .. })
            && self.look.is_some()
            && !self.candles.is_empty()
        {
            cx.set_cursor(MouseCursor::Hidden);
        }
        true
    }

    /// A finger held still on the plot shows the crosshair, with the price and the time, and
    /// moves it from then on, as a phone trading app does.
    pub(super) fn begin_touch_crosshair(&mut self, cx: &mut Cx, at: DVec2) {
        if let Some((timer, _)) = self.hold.take() {
            cx.stop_timer(timer);
        }
        if !matches!(self.gesture, Gesture::Pan { .. }) {
            return;
        }
        self.coast = None;
        self.gesture = Gesture::Crosshair;
        self.crosshair = Some(at);
        self.redraw(cx);
    }

    /// Handles pointer movement for active pan, draw, crosshair, axis, and pane gestures.
    fn handle_finger_move(&mut self, cx: &mut Cx, finger: FingerMoveEvent) -> bool {
        // A finger that moves away pans: it is no longer held for the crosshair.
        if let Some((timer, from)) = self.hold {
            if (finger.abs - from).length() > HOLD_SLOP {
                cx.stop_timer(timer);
                self.hold = None;
            }
        }
        match &mut self.gesture {
            Gesture::Pan { last } => {
                let moved = finger.abs - std::mem::replace(last, finger.abs);
                self.pan(moved);
                self.track_pace(finger.time, moved.x, moved.y);
                // A pan brings bars in and out of view every few points: the fitted prices
                // glide to them rather than jump, as on TradingView and phone trading apps.
                self.scale_easing = true;
                if cfg!(target_os = "android") {
                    cx.set_cursor(MouseCursor::Hidden);
                }
                if !finger.device.is_touch() {
                    self.crosshair = Some(finger.abs);
                }
                true
            }
            Gesture::Crosshair => {
                self.crosshair = Some(finger.abs);
                true
            }
            // A press the drawings took but had nothing to move with pans instead: a
            // stuck choice can never leave the chart unable to move.
            Gesture::Draw if !self.board.holds_press() => {
                self.gesture = Gesture::Pan { last: finger.abs };
                true
            }
            Gesture::Draw => {
                let touch = finger.device.is_touch();
                let shift = finger.modifiers.shift;
                let freehand = self
                    .board
                    .tool()
                    .is_some_and(|tool| tool.points == zt_core::drawings::Points::Freehand);
                if (touch || cfg!(target_os = "android")) && !freehand {
                    self.pending_draw_motion = Some((finger.abs, shift, touch));
                } else {
                    self.hand = self.glide_board(cx, finger.abs, shift, touch, true);
                }
                self.show_cursor(cx);
                self.crosshair = (!touch || self.board().is_busy()).then_some(finger.abs);
                true
            }
            Gesture::Prices { from, scale } => {
                let y = finger.abs.y - self.plot.pos.y;
                let scale = scale.stretched(*from, y);
                self.prices = Some((scale.top, scale.bottom));
                let moved = y - std::mem::replace(&mut self.axis_last_y, y);
                self.track_pace(finger.time, 0.0, moved);
                cx.set_cursor(MouseCursor::NsResize);
                true
            }
            Gesture::PaneEdge { index } => {
                let index = *index;
                self.edge_lit = Some(index);
                // The crosshair follows the pointer while the pane is resized.
                self.crosshair = Some(finger.abs);
                self.drag_pane_edge(index, finger.abs.y);
                cx.set_cursor(MouseCursor::NsResize);
                true
            }
            Gesture::PaneValues { index, from, scale } => {
                let (index, from, scale) = (*index, *from, *scale);
                let panes = self.pane_rects(self.studies.whole);
                if let Some(place) = panes.get(index) {
                    let now = scale.stretched(from, finger.abs.y - place.pos.y);
                    self.studies
                        .set_pane_values(index, Some((now.top, now.bottom)));
                }
                cx.set_cursor(MouseCursor::NsResize);
                true
            }
            Gesture::Times { from, spacing } => {
                let now = (self.plot.pos.x + self.plot.size.x - finger.abs.x).max(1.0);
                let spacing = *spacing * now / *from;
                self.view.stretch(spacing, self.candles.len());
                let moved = now - std::mem::replace(&mut self.axis_last_x, now);
                self.track_pace(finger.time, moved, 0.0);
                cx.set_cursor(MouseCursor::EwResize);
                true
            }
            _ => false,
        }
    }

    /// Finishes an active drag or drawing gesture when the pointer releases.
    fn handle_finger_up(&mut self, cx: &mut Cx, finger: FingerUpEvent) -> bool {
        if let Some((timer, _)) = self.hold.take() {
            cx.stop_timer(timer);
        }
        if matches!(self.gesture, Gesture::PaneEdge { .. }) {
            self.edge_lit = None;
            self.area.redraw(cx);
        }
        if cfg!(target_os = "android") && matches!(self.gesture, Gesture::Pan { .. }) {
            cx.set_cursor(if self.plot.contains(finger.abs) {
                MouseCursor::Hidden
            } else {
                MouseCursor::Default
            });
        }
        let panned = matches!(self.gesture, Gesture::Pan { .. });
        if panned {
            self.start_coast(cx, finger.time, finger.device.is_touch());
        }
        if matches!(self.gesture, Gesture::Prices { .. }) {
            self.start_axis_coast(cx, finger.time, finger.device.is_touch());
        }
        if matches!(self.gesture, Gesture::Times { .. }) {
            self.start_time_coast(cx, finger.time, finger.device.is_touch());
        }
        self.pan_pace.clear();
        let drew = std::mem::take(&mut self.gesture) == Gesture::Draw;
        if drew {
            self.release_board(
                cx,
                finger.abs,
                finger.modifiers.shift,
                finger.device.is_touch(),
            );
            if finger.device.is_touch() {
                self.crosshair = None;
            }
        }
        drew
    }

    /// Updates cursor shape, hover highlights, and crosshair while hovering over the chart.
    fn handle_finger_hover(&mut self, cx: &mut Cx, finger: FingerHoverEvent) -> bool {
        let lit = match self.part_at(finger.abs) {
            Part::PaneEdge(index) => Some(index),
            _ => None,
        };
        if lit != self.edge_lit {
            self.edge_lit = lit;
            self.area.redraw(cx);
        }
        // A news pill lights up under the pointer, and takes the hand.
        let pill = self
            .news_hits
            .iter()
            .find(|(at, _)| at.contains(finger.abs))
            .map(|(at, _)| at.pos.x + at.size.x * 0.5);
        if pill != self.news_lit {
            self.news_lit = pill;
            self.area.redraw(cx);
        }
        if pill.is_some() {
            cx.set_cursor(MouseCursor::Hand);
            self.crosshair = None;
            return true;
        }
        // The × of an indicator pane takes the hand; it lights up under the pointer.
        if self.pane_close_at(finger.abs).is_some() {
            cx.set_cursor(MouseCursor::Hand);
            self.crosshair = Some(finger.abs);
            self.area.redraw(cx);
            return true;
        }
        // The chart draws its own pointer once it draws anything.
        match self.part_at(finger.abs) {
            Part::Prices => cx.set_cursor(MouseCursor::NsResize),
            Part::Times => cx.set_cursor(MouseCursor::EwResize),
            // The chart draws the same small pointer as over the candles.
            Part::Panes => cx.set_cursor(OWN_POINTER),
            Part::PaneEdge(_) | Part::PaneAxis(_) => cx.set_cursor(MouseCursor::NsResize),
            Part::Plot if self.plus.is_some_and(|plus| plus.contains(finger.abs)) => {
                self.on_plus = true;
                cx.set_cursor(MouseCursor::Hand);
            }
            Part::Plot if self.level_at(finger.abs).is_some() => {
                self.on_plus = true;
                let is_drag = self.level_at(finger.abs).is_some_and(|one| one.1.is_drag());
                let cursor = if is_drag {
                    MouseCursor::NsResize
                } else {
                    MouseCursor::Hand
                };
                cx.set_cursor(cursor);
            }
            Part::Plot => {
                self.on_plus = false;
                let shift = finger.modifiers.shift;
                self.hand = self.glide_board(cx, finger.abs, shift, false, false);
                self.show_cursor(cx);
            }
        }
        self.crosshair = Some(finger.abs);
        true
    }

    /// Clears hover highlights and restores the OS cursor when the pointer leaves the chart.
    fn handle_finger_hover_out(&mut self, cx: &mut Cx) -> bool {
        if self.edge_lit.take().is_some() && !matches!(self.gesture, Gesture::PaneEdge { .. }) {
            self.area.redraw(cx);
        }
        // Android emits hover-exit at mouse-button capture as well as leaving the plot.
        // A captured pan must keep the chart cursor hidden until release.
        if cfg!(target_os = "android") && matches!(self.gesture, Gesture::Pan { .. }) {
            cx.set_cursor(MouseCursor::Hidden);
            return true;
        }
        if matches!(
            cx.mouse_cursor(),
            MouseCursor::Hidden | MouseCursor::Crosshair
        ) {
            cx.set_cursor(MouseCursor::Default);
        }
        self.crosshair = None;
        if self.news_lit.take().is_some() {
            self.area.redraw(cx);
        }
        self.set_board(cx, |board| board.leave());
        true
    }

    fn handle_pinch(&mut self, touch: &TouchUpdateEvent) -> bool {
        let mut fingers = touch
            .touches
            .iter()
            .filter(|point| !matches!(point.state, TouchState::Stop | TouchState::Cancel))
            .map(|point| point.abs);
        let first = fingers.next();
        let (Some(a), Some(b)) = (first, fingers.next()) else {
            if matches!(self.gesture, Gesture::Pinch { .. }) {
                // Continue with the remaining finger without a jump.
                self.gesture = first.map_or(Gesture::None, |last| Gesture::Pan { last });
                return true;
            }
            return false;
        };
        if matches!(self.gesture, Gesture::Prices { .. } | Gesture::Times { .. }) {
            return false;
        }
        self.drop_board();
        let middle = (a.x + b.x) * 0.5;
        let distance = (a - b).length().max(1.0);
        if let Gesture::Pinch {
            middle: last_middle,
            distance: last_distance,
        } = self.gesture
        {
            self.view.pan(middle - last_middle, self.candles.len());
            self.zoom_at(middle, distance / last_distance);
            self.scale_easing = true;
        }
        self.crosshair = None;
        self.gesture = Gesture::Pinch { middle, distance };
        true
    }

    /// Keeps a finger's moves of the last moment, by when each happened. Browsers hand
    /// several moves to one frame, so the time the move was made is what counts.
    fn track_pace(&mut self, at: f64, dx: f64, dy: f64) {
        self.pan_pace.push((at, dx, dy));
        let last = at;
        self.pan_pace
            .retain(|(when, _, _)| last - *when <= PACE_WINDOW * 2.0);
    }

    /// How fast the finger moved over its last moves, across and down, in points a second.
    fn pace(&self, up: f64) -> Option<(f64, f64)> {
        let &(last, _, _) = self.pan_pace.last()?;
        if up - last >= COAST_STALE {
            return None;
        }
        let recent: Vec<_> = self
            .pan_pace
            .iter()
            .filter(|(when, _, _)| last - *when <= PACE_WINDOW)
            .collect();
        let first = recent.first()?.0;
        // The first move only marks the start of the span; the distance is after it.
        let across: f64 = recent.iter().skip(1).map(|(_, dx, _)| dx).sum();
        let down: f64 = recent.iter().skip(1).map(|(_, _, dy)| dy).sum();
        let span = last - first;
        (span >= 0.016).then(|| (across / span, down / span))
    }

    /// The least speed a glide starts from and how fast it slows, for a finger or a mouse.
    fn coast_feel(&mut self, touch: bool) -> f64 {
        let (least, friction) = match touch {
            true => (COAST_MIN_PACE, COAST_FRICTION),
            false => (MOUSE_COAST_MIN_PACE, MOUSE_COAST_FRICTION),
        };
        self.coast_friction = friction;
        least
    }

    /// A finger let go while it still moved fast: the chart glides on and slows down, up and
    /// down as well when the user set the prices (the fitted prices follow the bars).
    fn start_coast(&mut self, cx: &mut Cx, up: f64, touch: bool) {
        let Some((across, down)) = self.pace(up) else {
            return;
        };
        let least = self.coast_feel(touch);
        let down = if self.prices.is_some() { down } else { 0.0 };
        if across.hypot(down) >= least {
            self.coast = Some((
                across.clamp(-COAST_MAX_PACE, COAST_MAX_PACE),
                down.clamp(-COAST_MAX_PACE, COAST_MAX_PACE),
                Cx::time_now(),
                cx.new_next_frame(),
            ));
        }
    }

    /// The price axis let go while it still moved fast: it keeps stretching and slows down,
    /// as the chart glides after a flick.
    fn start_axis_coast(&mut self, cx: &mut Cx, up: f64, touch: bool) {
        let Some((_, down)) = self.pace(up) else {
            return;
        };
        let least = self.coast_feel(touch);
        self.coast_friction *= AXIS_COAST_FRICTION;
        if down.abs() >= least {
            self.axis_coast = Some((
                down.clamp(-AXIS_COAST_MAX_PACE, AXIS_COAST_MAX_PACE),
                self.axis_last_y,
                Cx::time_now(),
                cx.new_next_frame(),
            ));
        }
    }

    /// The time axis let go while it still moved fast: it keeps stretching and slows down.
    fn start_time_coast(&mut self, cx: &mut Cx, up: f64, touch: bool) {
        let Some((across, _)) = self.pace(up) else {
            return;
        };
        let least = self.coast_feel(touch);
        self.coast_friction *= AXIS_COAST_FRICTION;
        if across.abs() >= least {
            self.time_coast = Some((
                across.clamp(-AXIS_COAST_MAX_PACE, AXIS_COAST_MAX_PACE),
                self.axis_last_x,
                Cx::time_now(),
                cx.new_next_frame(),
            ));
        }
    }

    /// Steps a glide after a flick and the smoothed wheel zoom.
    pub(super) fn handle_coast(&mut self, cx: &mut Cx, event: &Event) {
        if let Some((across, down, last, next)) = self.coast {
            if next.is_event(event).is_some() {
                let now = Cx::time_now();
                let dt = (now - last).clamp(0.0, 0.05);
                self.pan(Vec2d {
                    x: across * dt,
                    y: down * dt,
                });
                self.scale_easing = true;
                let slow = (-self.coast_friction * dt).exp();
                let (across, down) = (across * slow, down * slow);
                self.coast = (across.hypot(down) >= COAST_STOP_PACE)
                    .then(|| (across, down, now, cx.new_next_frame()));
                self.redraw(cx);
            }
        }
        if let Some((across, from, last, next)) = self.time_coast {
            if next.is_event(event).is_some() {
                let now = Cx::time_now();
                let dt = (now - last).clamp(0.0, 0.05);
                // As the drag did: the bars stretch by how the distance to the right edge changes.
                let spacing = self.view.spacing * (from + across * dt).max(1.0) / from;
                self.view.stretch(spacing, self.candles.len());
                self.scale_easing = true;
                let across = across * (-self.coast_friction * dt).exp();
                self.time_coast = (across.abs() >= COAST_STOP_PACE)
                    .then(|| (across, from, now, cx.new_next_frame()));
                self.redraw(cx);
            }
        }
        if let Some((down, from, last, next)) = self.axis_coast {
            if next.is_event(event).is_some() {
                let now = Cx::time_now();
                let dt = (now - last).clamp(0.0, 0.05);
                if let Some(scale) = self.scale() {
                    let scale = scale.stretched(from, from + down * dt);
                    self.prices = Some((scale.top, scale.bottom));
                }
                let down = down * (-self.coast_friction * dt).exp();
                self.axis_coast = (down.abs() >= COAST_STOP_PACE && self.prices.is_some())
                    .then(|| (down, from, now, cx.new_next_frame()));
                self.redraw(cx);
            }
        }
        if let Some((left, x, last, next)) = self.wheel_zoom {
            if next.is_event(event).is_some() {
                // By the time that passed, not by the frame: late frames take a bigger step.
                let now = Cx::time_now();
                let share = if WHEEL_ZOOM_EASE > 0.0 {
                    1.0 - (-(now - last).max(0.0) / WHEEL_ZOOM_EASE).exp()
                } else {
                    1.0
                };
                let step = if left.abs() < 0.002 {
                    left
                } else {
                    left * share
                };
                self.zoom_at(x, step.exp());
                self.scale_easing = true;
                let left = left - step;
                self.wheel_zoom = (left != 0.0).then(|| (left, x, now, cx.new_next_frame()));
                self.redraw(cx);
            }
        }
    }

    fn zoom_at(&mut self, x: f64, factor: f64) {
        let x = (x - self.plot.pos.x).clamp(0.0, self.plot.size.x);
        self.view.zoom(factor, x, self.candles.len());
    }
}
