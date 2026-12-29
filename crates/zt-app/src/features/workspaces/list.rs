//! The rows of the library: what is saved, with the buttons of each row.
use makepad_widgets::{tip::TipAction, *};
use zt_ui::{
    components::{centered, rect, DrawBox, Icon, Painter, Weight},
    tokens::{alpha, Theme},
};

const ROW: f64 = 42.0;
const GAP: f64 = 4.0;
const BUTTON: f64 = 26.0;
const EMPTY: f64 = 130.0;
const LABEL: f64 = 150.0;
/// Below this width the buttons show only their icons.
const WIDE: f64 = 480.0;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.LibraryListBase = #(LibraryList::register_widget(vm))
        mod.widgets.LibraryList = set_type_default() do mod.widgets.LibraryListBase{
            width: Fill height: Fit
        }
    }
}
use dsl::script_mod as list_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    list_script_mod(vm);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Row,
    Open,
    Apply,
    Delete,
    Confirm,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub press: Press,
    pub icon: Icon,
    /// Beside the icon where there is room.
    pub label: String,
    pub tip: String,
    pub disabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub detail: String,
    pub active: bool,
    /// A press beside the buttons does something.
    pub selectable: bool,
    pub buttons: Vec<Button>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum ListAction {
    Pressed(usize, Press),
    #[default]
    None,
}

/// A row, and one of its buttons.
type Spot = (usize, Option<usize>);

#[derive(Script, ScriptHook, Widget)]
pub struct LibraryList {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    /// The area that takes presses.
    #[redraw]
    #[live]
    draw_area: DrawBox,
    #[live]
    paint: Painter,
    #[rust]
    rows: Vec<Row>,
    /// Shown instead of rows.
    #[rust]
    empty: String,
    /// Places relative to the list, buttons before their row.
    #[rust]
    spots: Vec<(Rect, Spot)>,
    #[rust]
    pointed: Option<Spot>,
}

impl LibraryList {
    fn spot_at(&self, cx: &Cx, point: Vec2d) -> Option<Spot> {
        let point = point - self.draw_area.area().rect(cx).pos;
        let spot = self.spots.iter().find(|(place, _)| place.contains(point));
        spot.map(|(_, spot)| *spot)
    }

    fn press_of(&self, spot: Spot) -> Option<Press> {
        let row = self.rows.get(spot.0)?;
        match spot.1 {
            Some(button) => {
                let button = row.buttons.get(button)?;
                (!button.disabled).then_some(button.press)
            }
            None => row.selectable.then_some(Press::Row),
        }
    }

    fn point_at(&mut self, cx: &mut Cx, spot: Option<Spot>) {
        if spot == self.pointed {
            return;
        }
        self.pointed = spot;
        self.redraw(cx);
        let tip = spot.and_then(|(row, button)| {
            let button = self.rows.get(row)?.buttons.get(button?)?;
            let place = self.spots.iter().find(|(_, one)| Some(*one) == spot)?.0;
            Some((button.tip.clone(), place))
        });
        let action = match tip {
            Some((text, place)) if !text.is_empty() => {
                let base = self.draw_area.area().rect(cx).pos;
                let anchor = Rect {
                    pos: place.pos + base,
                    size: place.size,
                };
                TipAction::HoverIn(text, anchor)
            }
            _ => TipAction::HoverOut,
        };
        cx.widget_action(self.uid, action);
    }

    fn draw_row(&mut self, cx: &mut Cx2d, index: usize, row: &Row, area: Rect) {
        let look = Theme::current(cx).palette();
        let base = cx.turtle().rect().pos;
        let pointed = self.pointed.is_some_and(|(row, _)| row == index);
        if row.active || pointed {
            let depth = if row.active { 0.06 } else { 0.04 };
            self.paint
                .face(cx, area, alpha(look.foreground, depth), 5.0);
        }
        let icon = centered(rect(area.pos.x + 6.0, area.pos.y, 18.0, ROW), 14.0);
        self.paint.icon(cx, Icon::Layers, icon, 1.7, look.muted);

        let mut right = area.pos.x + area.size.x - 4.0;
        for (at, button) in row.buttons.iter().enumerate().rev() {
            let named = area.size.x >= WIDE && !button.label.is_empty();
            let wide = if named {
                let text = self.paint.measure(cx, &button.label, 10.0, Weight::Regular);
                text.x.ceil().min(LABEL) + 30.0
            } else {
                BUTTON
            };
            let place = rect(
                right - wide,
                area.pos.y + (ROW - BUTTON) * 0.5,
                wide,
                BUTTON,
            );
            right -= wide + 2.0;
            let spot = (index, Some(at));
            let hot = self.pointed == Some(spot) && !button.disabled;
            let danger = matches!(button.press, Press::Delete | Press::Confirm);
            if hot {
                let ink = if danger { look.danger } else { look.foreground };
                self.paint.face(cx, place, alpha(ink, 0.1), 4.0);
            }
            let ink = match () {
                _ if button.disabled => alpha(look.muted, 0.4),
                _ if button.press == Press::Confirm || danger && hot => look.danger,
                _ if hot => look.foreground,
                _ => look.muted,
            };
            let icon = if named {
                centered(rect(place.pos.x + 5.0, place.pos.y, 16.0, BUTTON), 13.0)
            } else {
                centered(place, 13.0)
            };
            self.paint.icon(cx, button.icon, icon, 1.7, ink);
            if named {
                let text = rect(place.pos.x + 24.0, place.pos.y, wide - 28.0, BUTTON);
                let ink = (10.0, Weight::Regular, look.foreground);
                self.paint.text(cx, &button.label, text, 0.0, ink);
            }
            let place = Rect {
                pos: place.pos - base,
                size: place.size,
            };
            self.spots.push((place, spot));
        }
        let place = Rect {
            pos: area.pos - base,
            size: area.size,
        };
        self.spots.push((place, (index, None)));

        let left = area.pos.x + 31.0;
        let room = (right - left - 4.0).max(0.0);
        let name = (11.0, Weight::Medium, look.foreground);
        let place = rect(left, area.pos.y + 6.0, room, 14.0);
        self.paint.text(cx, &row.name, place, 0.0, name);
        let detail = (10.0, Weight::Regular, look.muted);
        let place = rect(left, area.pos.y + 23.0, room, 12.0);
        self.paint.text(cx, &row.detail, place, 0.0, detail);
    }
}

impl Widget for LibraryList {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        match event.hits(cx, self.draw_area.area()) {
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                let spot = self.spot_at(cx, hover.abs);
                if spot.and_then(|spot| self.press_of(spot)).is_some() {
                    cx.set_cursor(MouseCursor::Hand);
                }
                self.point_at(cx, spot);
            }
            Hit::FingerHoverOut(_) => self.point_at(cx, None),
            Hit::FingerDown(press) if press.is_primary_hit() => {
                let spot = self.spot_at(cx, press.abs);
                self.point_at(cx, spot);
            }
            Hit::FingerUp(press) if press.is_over && press.was_tap() => {
                let spot = self.spot_at(cx, press.abs);
                let pressed = spot.and_then(|spot| Some((spot.0, self.press_of(spot)?)));
                if let Some((row, press)) = pressed {
                    cx.widget_action(self.uid, ListAction::Pressed(row, press));
                }
            }
            _ => {}
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let tall = match self.rows.len() {
            0 => EMPTY,
            rows => rows as f64 * (ROW + GAP) - GAP,
        };
        let walk = Walk {
            height: Size::Fixed(tall),
            ..walk
        };
        cx.begin_turtle(walk, Layout::default());
        let area = cx.turtle().rect();
        self.draw_area.draw_abs(cx, area);
        self.spots.clear();
        if self.rows.is_empty() {
            let look = Theme::current(cx).palette();
            let icon = centered(rect(area.pos.x, area.pos.y + 36.0, area.size.x, 24.0), 22.0);
            self.paint.icon(cx, Icon::Layers, icon, 1.4, look.muted);
            let place = rect(area.pos.x, area.pos.y + 70.0, area.size.x, 16.0);
            let ink = (11.0, Weight::Regular, look.muted);
            let text = self.empty.clone();
            self.paint.text(cx, &text, place, 0.5, ink);
        }
        let rows = std::mem::take(&mut self.rows);
        for (index, row) in rows.iter().enumerate() {
            let top = area.pos.y + index as f64 * (ROW + GAP);
            self.draw_row(cx, index, row, rect(area.pos.x, top, area.size.x, ROW));
        }
        self.rows = rows;
        cx.end_turtle();
        DrawStep::done()
    }
}

impl LibraryListRef {
    pub fn set_rows(&self, cx: &mut Cx, rows: Vec<Row>, empty: &str) {
        if let Some(mut list) = self.borrow_mut() {
            if list.rows != rows || list.empty != empty {
                list.rows = rows;
                list.empty = empty.to_string();
                list.redraw(cx);
            }
        }
    }

    pub fn pressed(&self, actions: &Actions) -> Option<(usize, Press)> {
        actions
            .filter_widget_actions_cast::<ListAction>(self.widget_uid())
            .find_map(|action| match action {
                ListAction::Pressed(row, press) => Some((row, press)),
                ListAction::None => None,
            })
    }
}
