//! Choices in one row that scrolls sideways when they do not fit, with arrows at its ends.
use super::{
    centered,
    paint::{rect, Painter},
    DrawBox, Icon, Weight,
};
use crate::tokens::{alpha, Rgba, Theme, CLEAR};
use makepad_widgets::*;

const GAP: f64 = 4.0;
const PADDING: f64 = 8.0;
const ICON: f64 = 14.0;
const ICON_GAP: f64 = 7.5;
const ARROW: f64 = 24.0;
const DRAG_START: f64 = 6.0;

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.ZtStripBase = #(ZtStrip::register_widget(vm))
    mod.widgets.ZtStrip = set_type_default() do mod.widgets.ZtStripBase{
        width: Fill
        height: 28
    }
}

/// One choice of a strip of buttons.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ZtChoice {
    /// With [`Icon::None`], empty `logo_key` and empty `mark`, there is only the text.
    pub icon: Icon,
    /// Optional fetched PNG logo key (`"source"` or `"source|symbol"`).
    pub logo_key: String,
    /// Optional 1-3 character brand monogram rendered in a coloured badge as fallback.
    pub mark: String,
    /// Colour of the monogram's badge.
    pub tint: Rgba,
    /// Its text.
    pub label: String,
}

#[derive(Clone, Debug, Default)]
pub enum ZtStripAction {
    Picked(usize),
    #[default]
    None,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Choice(usize),
    Back,
    Forward,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtStrip {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    #[redraw]
    #[live]
    draw_area: DrawBox,
    #[live]
    paint: Painter,
    #[live(10.0)]
    size: f64,

    #[rust]
    choices: Vec<ZtChoice>,
    #[rust]
    chosen: usize,
    /// Where each choice begins and how wide it is, without scrolling.
    #[rust]
    places: Vec<(f64, f64)>,
    #[rust]
    pointed: Option<Part>,
    #[rust]
    scroll: f64,
    #[rust]
    drag: Option<(f64, bool)>,
}

impl ZtStrip {
    fn most(&self, shown: f64) -> f64 {
        let all = self.places.last().map_or(0.0, |(left, wide)| left + wide);
        (all - shown).max(0.0)
    }

    fn scroll_to(&mut self, cx: &mut Cx, scroll: f64) {
        let shown = self.draw_area.area().rect(cx).size.x;
        self.scroll = scroll.clamp(0.0, self.most(shown));
        self.redraw(cx);
    }

    fn part_at(&self, cx: &Cx, point: Vec2d) -> Option<Part> {
        let area = self.draw_area.area().rect(cx);
        if !area.contains(point) {
            return None;
        }
        let x = point.x - area.pos.x;
        if self.scroll > 0.5 && x < ARROW {
            return Some(Part::Back);
        }
        if self.scroll < self.most(area.size.x) - 0.5 && x > area.size.x - ARROW {
            return Some(Part::Forward);
        }
        let x = x + self.scroll;
        let mut places = self.places.iter();
        let index = places.position(|(left, wide)| (*left..left + wide).contains(&x))?;
        Some(Part::Choice(index))
    }
}

impl Widget for ZtStrip {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope<'_, '_>) {
        match event.hits(cx, self.draw_area.area()) {
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                let part = self.part_at(cx, hover.abs);
                if part.is_some() {
                    cx.set_cursor(MouseCursor::Hand);
                }
                if part != self.pointed {
                    self.pointed = part;
                    self.redraw(cx);
                }
            }
            Hit::FingerHoverOut(_) => {
                self.pointed = None;
                self.redraw(cx);
            }
            Hit::FingerDown(press) if press.is_primary_hit() => {
                self.drag = Some((self.scroll, false));
            }
            Hit::FingerMove(press) => {
                if let Some((start, dragging)) = self.drag {
                    let moved = press.abs_start.x - press.abs.x;
                    if dragging || moved.abs() > DRAG_START {
                        self.drag = Some((start, true));
                        self.scroll_to(cx, start + moved);
                    }
                }
            }
            Hit::FingerUp(press) => {
                let dragged = self.drag.take().is_none_or(|(_, dragged)| dragged);
                if dragged || press.cancelled || !press.is_over {
                    return;
                }
                let page = self.draw_area.area().rect(cx).size.x * 0.7;
                match self.part_at(cx, press.abs) {
                    Some(Part::Back) => self.scroll_to(cx, self.scroll - page),
                    Some(Part::Forward) => self.scroll_to(cx, self.scroll + page),
                    Some(Part::Choice(index)) => {
                        cx.widget_action(self.uid, ZtStripAction::Picked(index));
                    }
                    None => {}
                }
            }
            Hit::FingerScroll(wheel) => {
                let moved = wheel.scroll.x + wheel.scroll.y;
                self.scroll_to(cx, self.scroll + moved);
            }
            _ => {}
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        _scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        let look = Theme::current(cx).palette();
        let layout = Layout {
            clip_x: true,
            clip_y: true,
            ..Layout::default()
        };
        cx.begin_turtle(walk, layout);
        let area = cx.turtle().rect();
        self.draw_area.draw_abs(cx, area);
        let choices = std::mem::take(&mut self.choices);
        self.places.clear();
        let mut left = 0.0;
        for choice in &choices {
            let text = &choice.label;
            let text = self.paint.measure(cx, text, self.size, Weight::Medium).x;
            let icon = if !choice.logo_key.is_empty()
                || !choice.mark.is_empty()
                || choice.icon != Icon::None
            {
                ICON + ICON_GAP
            } else {
                0.0
            };
            let wide = text.ceil() + icon + PADDING * 2.0;
            self.places.push((left, wide));
            left += wide + GAP;
        }
        let most = self.most(area.size.x);
        self.scroll = self.scroll.clamp(0.0, most);
        let places = std::mem::take(&mut self.places);
        for (index, (choice, (left, wide))) in choices.iter().zip(&places).enumerate() {
            let at = rect(
                area.pos.x + left - self.scroll,
                area.pos.y,
                *wide,
                area.size.y,
            );
            if at.pos.x > area.pos.x + area.size.x || at.pos.x + wide < area.pos.x {
                continue;
            }
            let chosen = index == self.chosen;
            let over = self.pointed == Some(Part::Choice(index));
            let (ground, ink) = match () {
                _ if chosen => (look.secondary, look.foreground),
                _ if over => (alpha(look.foreground, 0.06), look.foreground),
                _ => (CLEAR, look.muted),
            };
            self.paint.face(cx, at, ground, 6.0);
            let mut text = at;
            let place = rect(at.pos.x + PADDING, at.pos.y, ICON + 2.0, at.size.y);
            let badge = centered(place, ICON + 2.0);
            if !choice.logo_key.is_empty() && self.paint.logo(cx, &choice.logo_key, badge, 4.0) {
                text.pos.x += ICON + ICON_GAP;
                text.size.x -= ICON + ICON_GAP;
            } else if !choice.mark.is_empty() {
                self.paint.face(cx, badge, alpha(choice.tint, 0.22), 4.0);
                self.paint.text(
                    cx,
                    &choice.mark,
                    badge,
                    0.5,
                    (7.5, Weight::Semibold, choice.tint),
                );
                text.pos.x += ICON + ICON_GAP;
                text.size.x -= ICON + ICON_GAP;
            } else if choice.icon != Icon::None {
                let place = rect(at.pos.x + PADDING, at.pos.y, ICON, at.size.y);
                let place = centered(place, ICON);
                self.paint.icon(cx, choice.icon, place, 2.0, choice.tint);
                text.pos.x += ICON + ICON_GAP;
                text.size.x -= ICON + ICON_GAP;
            }
            let ink = (self.size, Weight::Medium, ink);
            self.paint.text(cx, &choice.label, text, 0.5, ink);
        }
        self.places = places;
        self.choices = choices;
        let ends = [
            (self.scroll > 0.5, Part::Back, area.pos.x),
            (
                self.scroll < most - 0.5,
                Part::Forward,
                area.pos.x + area.size.x - ARROW,
            ),
        ];
        if ends.iter().any(|(shown, ..)| *shown) {
            self.paint.layer(cx);
        }
        for (_, part, x) in ends.into_iter().filter(|(shown, ..)| *shown) {
            let at = rect(x, area.pos.y, ARROW, area.size.y);
            self.paint.face(cx, at, look.surface, 0.0);
            let ink = if self.pointed == Some(part) {
                look.foreground
            } else {
                look.muted
            };
            let icon = match part {
                Part::Back => Icon::ChevronLeft,
                _ => Icon::ChevronRight,
            };
            self.paint.icon(cx, icon, centered(at, 13.0), 2.0, ink);
        }
        cx.end_turtle();
        DrawStep::done()
    }
}

impl ZtStripRef {
    pub fn show(&self, cx: &mut Cx, choices: Vec<ZtChoice>, chosen: usize) {
        if let Some(mut strip) = self.borrow_mut() {
            if strip.choices != choices || strip.chosen != chosen {
                if strip.choices != choices {
                    strip.scroll = 0.0;
                }
                strip.choices = choices;
                strip.chosen = chosen;
                strip.redraw(cx);
            }
        }
    }

    /// Lights one choice, keeping the choices.
    pub fn set_chosen(&self, cx: &mut Cx, chosen: usize) {
        if let Some(mut strip) = self.borrow_mut() {
            if strip.chosen != chosen {
                strip.chosen = chosen;
                strip.redraw(cx);
            }
        }
    }

    /// Where a choice is on the window, scrolled into sight first; `None` while not drawn.
    pub fn spot(&self, cx: &mut Cx, index: usize) -> Option<Rect> {
        let mut strip = self.borrow_mut()?;
        let (left, wide) = *strip.places.get(index)?;
        let area = strip.draw_area.area().rect(cx);
        if area.size.x < 1.0 {
            return None;
        }
        if left < strip.scroll || left + wide > strip.scroll + area.size.x {
            let wanted = left - (area.size.x - wide) / 2.0;
            strip.scroll_to(cx, wanted);
        }
        let x = area.pos.x + left - strip.scroll;
        Some(Rect {
            pos: dvec2(x, area.pos.y),
            size: dvec2(wide, area.size.y),
        })
    }

    pub fn picked(&self, actions: &Actions) -> Option<usize> {
        actions
            .filter_widget_actions_cast::<ZtStripAction>(self.widget_uid())
            .find_map(|action| match action {
                ZtStripAction::Picked(index) => Some(index),
                ZtStripAction::None => None,
            })
    }
}
