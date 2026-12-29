//! Window-local docking. A pinned bar belongs to one pane of one workspace.
use crate::app::{App, QuickTradePlace};
use makepad_widgets::makepad_draw::event::{DigitId, TouchState};
use makepad_widgets::*;
use zt_ui::components::{ZtButtonWidgetRefExt, ZtLabelWidgetRefExt};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum QuickDock {
    #[default]
    Top,
    Bottom,
    Pane {
        owner: u64,
        place: usize,
        bottom: bool,
    },
    /// Over the charts, its top-left this far from theirs.
    Float {
        x: i32,
        y: i32,
    },
}

/// How wide the floating bar is.
const FLOAT_WIDTH: f64 = 380.0;
/// Same as the right panel header, so the bar lines up with it.
const QUICK_BAR_HEIGHT: f64 = 34.0;
/// A bar dragged this close to the top or bottom of a chart pins there; farther in it floats.
const PIN_SNAP: f64 = 56.0;

impl QuickDock {
    /// Drawn by the pane host over the charts rather than in the top or bottom row.
    pub(in crate::app) fn detached(self) -> bool {
        matches!(self, Self::Pane { .. } | Self::Float { .. })
    }
}
pub(in crate::app) struct QuickDrag {
    start: Vec2d,
    digit: DigitId,
    moved: bool,
    target: Option<QuickDock>,
    /// Where a floating bar was when the drag began.
    from: Option<(i32, i32)>,
}
impl App {
    pub(in crate::app) fn quick_place(&self, cx: &mut Cx) -> Option<usize> {
        match self.desk.quick_dock {
            QuickDock::Pane { owner, place, .. } => (owner == self.workspaces.tabs().active().id.0
                && place < self.charts(cx).len())
            .then_some(place),
            _ => Some(self.place(cx)),
        }
    }
    pub(in crate::app) fn quick_bar(&self, cx: &mut Cx) -> WidgetRef {
        if self.desk.quick_dock.detached() {
            self.ui.widget(cx, ids!(quick_trade_pane))
        } else if self.quick_trade_mode(cx) == QuickTradePlace::Bottom {
            self.ui.widget(cx, ids!(quick_trade_bottom))
        } else {
            self.ui.widget(cx, ids!(quick_trade_top))
        }
    }
    pub(in crate::app) fn quick_quote(&self, cx: &mut Cx) -> (Option<(f64, f64)>, usize) {
        let Some(place) = self.quick_place(cx) else {
            return (None, 2);
        };
        let mut quote = (None, 2);
        self.with_chart(cx, place, |_, chart| {
            if self.replay.lead.is_none() || chart.replay_until() == self.replay.until {
                quote = chart.quote();
                if self.replay.lead.is_none() {
                    let offset = chart.decimals_shown().1;
                    quote.0 = quote.0.map(|(bid, ask)| (bid + offset, ask + offset));
                }
            }
        });
        quote
    }
    fn quick_rects(&self, cx: &mut Cx) -> Vec<Rect> {
        (0..self.charts(cx).len())
            .map(|place| {
                let mut r = Rect::default();
                self.with_pane(cx, place, |cx, p| r = p.dock_rect(cx));
                r
            })
            .collect()
    }
    /// The room of all the charts together.
    fn charts_room(&self, cx: &mut Cx) -> Rect {
        let rects = self.quick_rects(cx);
        let l = rects.iter().map(|r| r.pos.x).fold(f64::INFINITY, f64::min);
        let r = rects.iter().map(|r| r.pos.x + r.size.x).fold(0.0, f64::max);
        let t = rects.iter().map(|r| r.pos.y).fold(f64::INFINITY, f64::min);
        let b = rects.iter().map(|r| r.pos.y + r.size.y).fold(0.0, f64::max);
        if !l.is_finite() || r <= l || b <= t {
            return Rect::default();
        }
        Rect {
            pos: dvec2(l, t),
            size: dvec2(r - l, b - t),
        }
    }

    /// The floating bar's place, kept inside the charts.
    fn float_rect(&self, cx: &mut Cx, x: i32, y: i32) -> Rect {
        let room = self.charts_room(cx);
        let width = FLOAT_WIDTH.min(room.size.x.max(120.0));
        let most = room.size - dvec2(width, QUICK_BAR_HEIGHT);
        Rect {
            pos: room.pos
                + dvec2(
                    (x as f64).clamp(0.0, most.x.max(0.0)),
                    (y as f64).clamp(0.0, most.y.max(0.0)),
                ),
            size: dvec2(width, QUICK_BAR_HEIGHT),
        }
    }

    /// The switch on the bar: float it over the charts, or pin it back where it was.
    pub(in crate::app) fn toggle_quick_float(&mut self, cx: &mut Cx) {
        if let QuickDock::Float { .. } = self.desk.quick_dock {
            self.desk.quick_dock = match self.desk.quick_last_dock {
                QuickDock::Float { .. } => QuickDock::Top,
                dock => dock,
            };
            self.desk.quick_trade_place = Some(if self.desk.quick_dock == QuickDock::Bottom {
                crate::app::QuickTradePlace::Bottom
            } else {
                crate::app::QuickTradePlace::Top
            });
        } else {
            let bar = self.quick_bar(cx).area().rect(cx);
            let room = self.charts_room(cx);
            self.desk.quick_last_dock = if self.desk.quick_dock.detached() {
                self.desk.quick_dock
            } else if self.quick_trade_mode(cx) == crate::app::QuickTradePlace::Bottom {
                QuickDock::Bottom
            } else {
                QuickDock::Top
            };
            // It lifts off near where it was, a little into the charts.
            let off = bar.pos - room.pos;
            let at = dvec2(off.x.max(0.0) + 12.0, off.y.max(0.0) + 12.0);
            self.desk.quick_dock = QuickDock::Float {
                x: at.x as i32,
                y: at.y as i32,
            };
        }
        self.refresh_trading(cx);
    }

    fn quick_target(&self, cx: &mut Cx, at: Vec2d) -> Option<(QuickDock, Rect)> {
        let rects = self.quick_rects(cx);
        for (place, r) in rects.iter().enumerate() {
            let near_top = at.y - r.pos.y < PIN_SNAP;
            let near_bottom = r.pos.y + r.size.y - at.y < PIN_SNAP;
            if r.contains(at) && !near_top && !near_bottom {
                // In the middle of a chart: it floats where the pointer is.
                let room = self.charts_room(cx);
                let grab = at - room.pos - dvec2(14.0, 18.0);
                let (x, y) = (grab.x as i32, grab.y as i32);
                return Some((QuickDock::Float { x, y }, self.float_rect(cx, x, y)));
            }
            if r.contains(at) {
                let bottom = near_bottom;
                return Some((
                    QuickDock::Pane {
                        owner: self.workspaces.tabs().active().id.0,
                        place,
                        bottom,
                    },
                    Rect {
                        pos: dvec2(
                            r.pos.x,
                            if bottom {
                                r.pos.y + r.size.y - QUICK_BAR_HEIGHT
                            } else {
                                r.pos.y
                            },
                        ),
                        size: dvec2(r.size.x, QUICK_BAR_HEIGHT),
                    },
                ));
            }
        }
        let l = rects.iter().map(|r| r.pos.x).fold(f64::INFINITY, f64::min);
        let r = rects.iter().map(|r| r.pos.x + r.size.x).fold(0.0, f64::max);
        let t = rects.iter().map(|r| r.pos.y).fold(f64::INFINITY, f64::min);
        let b = rects.iter().map(|r| r.pos.y + r.size.y).fold(0.0, f64::max);
        if at.x < l || at.x > r {
            return None;
        }
        if at.y < t {
            Some((
                QuickDock::Top,
                Rect {
                    pos: dvec2(l, t),
                    size: dvec2(r - l, QUICK_BAR_HEIGHT),
                },
            ))
        } else if at.y >= b {
            Some((
                QuickDock::Bottom,
                Rect {
                    pos: dvec2(l, b - QUICK_BAR_HEIGHT),
                    size: dvec2(r - l, QUICK_BAR_HEIGHT),
                },
            ))
        } else {
            None
        }
    }
    pub(in crate::app) fn layout_quick_dock(&mut self, cx: &mut Cx) {
        let on = self.quick_trade_mode(cx) != QuickTradePlace::Off;
        let pin = match self.desk.quick_dock {
            QuickDock::Pane {
                owner,
                place,
                bottom,
            } if owner == self.workspaces.tabs().active().id.0 && place < self.charts(cx).len() => {
                Some((place, bottom))
            }
            _ => None,
        };
        let floating = match self.desk.quick_dock {
            QuickDock::Float { x, y } => Some(self.float_rect(cx, x, y)),
            _ => None,
        };
        let current = if self.desk.quick_dock.detached() {
            self.desk.quick_dock
        } else if self.quick_trade_mode(cx) == QuickTradePlace::Bottom {
            QuickDock::Bottom
        } else {
            QuickDock::Top
        };
        let preview = self
            .desk
            .quick_drag
            .as_ref()
            .filter(|d| d.moved)
            .and_then(|d| d.target)
            .filter(|dock| match dock {
                QuickDock::Pane { owner, place, .. } => {
                    *owner == self.workspaces.tabs().active().id.0 && *place < self.charts(cx).len()
                }
                _ => true,
            });
        let preview_pin = match preview {
            Some(QuickDock::Pane { place, bottom, .. }) => Some((place, bottom)),
            _ => None,
        };
        let preview_float = match preview {
            Some(QuickDock::Float { x, y }) => Some(self.float_rect(cx, x, y)),
            _ => None,
        };
        self.ui
            .widget(cx, ids!(quick_preview_top_space))
            .set_visible(
                cx,
                on && preview == Some(QuickDock::Top) && current != QuickDock::Top,
            );
        self.ui
            .widget(cx, ids!(quick_preview_bottom_space))
            .set_visible(
                cx,
                on && preview == Some(QuickDock::Bottom) && current != QuickDock::Bottom,
            );
        for place in 0..self.charts(cx).len() {
            self.with_pane(cx, place, |cx, p| {
                p.set_quick_dock(
                    cx,
                    on && (pin == Some((place, false)) || preview_pin == Some((place, false))),
                    on && (pin == Some((place, true)) || preview_pin == Some((place, true))),
                )
            });
        }
        let ghost = self.ui.widget(cx, ids!(quick_drop_host));
        ghost.set_visible(cx, on && (preview_pin.is_some() || preview_float.is_some()));
        let ghost_rect = preview_float.or_else(|| {
            let (place, bottom) = preview_pin?;
            Some({
                let r = self.quick_rects(cx)[place];
                Rect {
                    pos: dvec2(
                        r.pos.x,
                        if bottom {
                            r.pos.y + r.size.y - QUICK_BAR_HEIGHT
                        } else {
                            r.pos.y
                        },
                    ),
                    size: dvec2(r.size.x, QUICK_BAR_HEIGHT),
                }
            })
        });
        if let Some(r) = ghost_rect {
            if r.size.x > 0.0
                && (ghost.walk(cx).abs_pos != Some(r.pos) || ghost.area().rect(cx).size != r.size)
            {
                if let Some(mut panel) = ghost.borrow_mut::<zt_ui::components::ZtPanel>() {
                    panel.put_at(r.pos);
                    panel.set_width(r.size.x);
                    panel.set_height(QUICK_BAR_HEIGHT);
                }
                ghost.redraw(cx);
            }
        }
        let host = self.ui.view(cx, ids!(quick_dock_host));
        let shown = on && (pin.is_some() || floating.is_some());
        host.set_visible(cx, shown);
        self.ui
            .widget(cx, ids!(quick_trade_pane))
            .set_visible(cx, shown);
        let place_rect = pin.filter(|_| on).map(|(place, bottom)| {
            let r = self.quick_rects(cx)[place];
            Rect {
                pos: dvec2(
                    r.pos.x,
                    if bottom {
                        r.pos.y + r.size.y - QUICK_BAR_HEIGHT
                    } else {
                        r.pos.y
                    },
                ),
                size: dvec2(r.size.x, QUICK_BAR_HEIGHT),
            }
        });
        if let Some(r) = place_rect.or(floating.filter(|_| on)) {
            let walk = Walk {
                abs_pos: Some(r.pos),
                width: Size::Fixed(r.size.x),
                height: Size::Fixed(QUICK_BAR_HEIGHT),
                ..Walk::default()
            };
            if host.walk(cx).abs_pos != walk.abs_pos || host.area().rect(cx).size != r.size {
                host.set_walk(cx, walk);
                host.redraw(cx);
            }
        }
        // A floating bar is a card of its own, with a border all round.
        let pane_bar = self.ui.widget(cx, ids!(quick_trade_pane));
        if let Some(mut panel) = pane_bar.borrow_mut::<zt_ui::components::ZtPanel>() {
            let float = floating.is_some();
            panel.set_float_look(cx, float);
        }
        let pin_icon = if floating.is_some() {
            zt_ui::components::Icon::Pin
        } else {
            zt_ui::components::Icon::PopOut
        };
        let vi = self.locale == crate::i18n::Locale::Vi;
        let tip = match (floating.is_some(), vi) {
            (true, true) => "Đang nổi · bấm để ghim lại",
            (true, false) => "Floating · click to pin it back",
            (false, true) => "Đang ghim · bấm để thả nổi trên chart",
            (false, false) => "Pinned · click to float it over the charts",
        };
        for id in [
            ids!(quick_trade_top),
            ids!(quick_trade_bottom),
            ids!(quick_trade_pane),
        ] {
            let button = self.ui.widget(cx, id).zt_button(cx, ids!(qt_float));
            button.update(cx, |b| b.icon = pin_icon);
            button.set_active(cx, floating.is_some());
            button.set_tooltip(cx, tip);
        }
    }
    pub(in crate::app) fn handle_quick_dock(&mut self, cx: &mut Cx, event: &Event) {
        if matches!(event, Event::KeyDown(key) if key.key_code==KeyCode::Escape) {
            if let Some(drag) = self.desk.quick_drag.take() {
                cx.fingers.cancel_digit(drag.digit);
            }
            self.ui
                .widget(cx, ids!(quick_drop_host))
                .set_visible(cx, false);
            return;
        }
        if self.quick_trade_mode(cx) == QuickTradePlace::Off {
            self.desk.quick_drag = None;
            return;
        }
        let sample = match event {
            Event::MouseDown(e) if e.button.is_primary() => {
                Some((e.abs, live_id!(mouse).into(), 0, false))
            }
            Event::MouseMove(e) => Some((e.abs, live_id!(mouse).into(), 1, false)),
            Event::MouseUp(e) => Some((e.abs, live_id!(mouse).into(), 2, false)),
            Event::TouchUpdate(e) if e.touches.len() == 1 => {
                let t = &e.touches[0];
                Some((
                    t.abs,
                    live_id_num!(touch, t.uid).into(),
                    match t.state {
                        TouchState::Start => 0,
                        TouchState::Stop | TouchState::Cancel => 2,
                        _ => 1,
                    },
                    t.state == TouchState::Cancel,
                ))
            }
            Event::TouchUpdate(_) => {
                if let Some(drag) = self.desk.quick_drag.take() {
                    cx.fingers.cancel_digit(drag.digit);
                }
                self.ui
                    .widget(cx, ids!(quick_drop_host))
                    .set_visible(cx, false);
                None
            }
            _ => None,
        };
        let Some((at, digit, phase, cancelled)) = sample else {
            return;
        };
        if phase == 0 {
            let bar = self.quick_bar(cx);
            // Only the grip on the left moves the bar, so its buttons stay easy to press.
            if bar.widget(cx, ids!(qt_grip)).area().rect(cx).contains(at)
                && cx.sweep_lock_area().is_none()
            {
                self.desk.quick_drag = Some(QuickDrag {
                    start: at,
                    digit,
                    moved: false,
                    target: None,
                    from: match self.desk.quick_dock {
                        QuickDock::Float { x, y } => Some((x, y)),
                        _ => None,
                    },
                });
            }
        } else if let Some(mut drag) = self.desk.quick_drag.take() {
            if digit != drag.digit {
                self.desk.quick_drag = Some(drag);
                return;
            }
            if phase == 1 && (drag.moved || (at - drag.start).length() > 4.0) {
                if !drag.moved {
                    cx.fingers.cancel_digit(digit);
                    drag.moved = true;
                }
                let snap = self
                    .quick_target(cx, at)
                    .map(|(dock, _)| dock)
                    .filter(|dock| !matches!(dock, QuickDock::Float { .. }));
                if let Some((x, y)) = drag.from.filter(|_| snap.is_none()) {
                    // Floating: it follows the finger, kept inside the charts.
                    drag.target = None;
                    let room = self.charts_room(cx);
                    let to = self.float_rect(
                        cx,
                        x + (at.x - drag.start.x) as i32,
                        y + (at.y - drag.start.y) as i32,
                    );
                    self.desk.quick_dock = QuickDock::Float {
                        x: (to.pos.x - room.pos.x) as i32,
                        y: (to.pos.y - room.pos.y) as i32,
                    };
                    self.desk.quick_drag = Some(drag);
                    self.layout_quick_dock(cx);
                    return;
                }
                drag.target = self.quick_target(cx, at).map(|(dock, _)| dock);
                if let Some(target) = drag.target {
                    let place = match target {
                        QuickDock::Pane { place, .. } => place,
                        _ => self.place(cx),
                    };
                    let mut quote = (None, 2);
                    self.with_chart(cx, place, |_, chart| {
                        if self.replay.lead.is_none() || chart.replay_until() == self.replay.until {
                            quote = chart.quote();
                        }
                    });
                    let bid = quote
                        .0
                        .map_or("\u{2014}".into(), |(bid, _)| format!("{:.*}", quote.1, bid));
                    let ask = quote
                        .0
                        .map_or("\u{2014}".into(), |(_, ask)| format!("{:.*}", quote.1, ask));
                    for id in [
                        ids!(quick_drop_host),
                        ids!(quick_preview_top_space),
                        ids!(quick_preview_bottom_space),
                    ] {
                        let ghost = self.ui.widget(cx, id);
                        ghost.zt_label(cx, ids!(quick_ghost_sell)).set_text(
                            cx,
                            &format!(
                                "{}  {bid}",
                                self.locale.text(crate::i18n::Message::TradeSell)
                            ),
                        );
                        ghost.zt_label(cx, ids!(quick_ghost_buy)).set_text(
                            cx,
                            &format!(
                                "{}  {ask}",
                                self.locale.text(crate::i18n::Message::TradeBuy)
                            ),
                        );
                        ghost
                            .zt_label(cx, ids!(quick_ghost_lots))
                            .set_text(cx, &format!("{:.2}", self.desk.quick_trade_lots));
                    }
                }
            }
            if phase == 2 {
                self.ui
                    .widget(cx, ids!(quick_drop_host))
                    .set_visible(cx, false);
                if drag.moved && !cancelled {
                    if let Some(target) = drag.target {
                        if matches!(target, QuickDock::Float { .. })
                            && !self.desk.quick_dock.detached()
                        {
                            // Pinning it again brings it back here.
                            self.desk.quick_last_dock =
                                if self.quick_trade_mode(cx) == QuickTradePlace::Bottom {
                                    QuickDock::Bottom
                                } else {
                                    QuickDock::Top
                                };
                        }
                        self.desk.quick_dock = target;
                        self.desk.quick_trade_place = Some(if target == QuickDock::Bottom {
                            QuickTradePlace::Bottom
                        } else {
                            QuickTradePlace::Top
                        });
                        self.refresh_trading(cx);
                    }
                }
            } else {
                self.desk.quick_drag = Some(drag);
            }
        }
    }
}
