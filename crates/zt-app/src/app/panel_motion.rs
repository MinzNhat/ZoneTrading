//! Short, event-driven panel transitions. No frame is requested at rest.
use super::App;
use makepad_widgets::*;

#[derive(Default)]
pub(super) struct PanelSlide {
    pub(super) target: bool,
    pub(super) progress: f64,
    last: f64,
}

pub(in crate::app) struct PanelDesk {
    /// The panel under the charts, for this window only.
    pub(in crate::app) bottom_open: bool,
    pub(in crate::app) bottom_tab: super::BottomTab,
    pub(in crate::app) bottom_height: f64,
    pub(in crate::app) bottom_drag: Option<(f64, f64)>,
    /// The order ticket at the right, for this window only.
    pub(in crate::app) trade_open: bool,
    pub(in crate::app) panel_slides: [PanelSlide; 3],
    pub(in crate::app) panel_frame: NextFrame,
}

impl Default for PanelDesk {
    fn default() -> Self {
        Self {
            bottom_open: Default::default(),
            bottom_tab: Default::default(),
            bottom_height: 200.0,
            bottom_drag: Default::default(),
            trade_open: Default::default(),
            panel_slides: Default::default(),
            panel_frame: Default::default(),
        }
    }
}

impl App {
    pub(super) fn is_panel_shown(&self, index: usize, target: bool) -> bool {
        target || self.panels.panel_slides[index].progress > 0.0
    }

    pub(super) fn show_sliding_panel(&mut self, cx: &mut Cx, index: usize, shown: bool) {
        let slide = &mut self.panels.panel_slides[index];
        if slide.target != shown {
            slide.target = shown;
            slide.last = Cx::time_now();
            self.apply_panel_slide(cx, index);
            self.panels.panel_frame = cx.new_next_frame();
        } else {
            self.apply_panel_slide(cx, index);
        }
    }

    fn apply_panel_slide(&mut self, cx: &mut Cx, index: usize) {
        let slide = &self.panels.panel_slides[index];
        let visible = slide.target || slide.progress > 0.0;
        let eased = 1.0 - (1.0 - slide.progress).powi(3);
        match index {
            0 => {
                let view = self.ui.view(cx, ids!(level_sheet_row));
                view.set_visible(cx, visible);
                if let Some(mut view) = view.borrow_mut() {
                    let distance = view.area().rect(cx).size.y.max(160.0);
                    view.set_scroll_pos_unclipped(cx, dvec2(0.0, -distance * (1.0 - eased)));
                    view.redraw(cx);
                };
            }
            1 => {
                let view = self.ui.view(cx, ids!(trade_overlay));
                view.set_visible(cx, visible);
                if let Some(mut view) = view.borrow_mut() {
                    view.set_scroll_pos_unclipped(cx, dvec2(-272.0 * (1.0 - eased), 0.0));
                    view.redraw(cx);
                }
                if !visible {
                    self.ui
                        .widget(cx, ids!(trade_ticket))
                        .set_visible(cx, false);
                }
                // Docked beside the charts, the room it takes grows with it, so the charts
                // give way as smoothly as they do for the bottom panel.
                let docked = visible && !self.is_narrow(cx);
                for id in [
                    ids!(trade_spacer),
                    ids!(quick_top_spacer),
                    ids!(quick_bottom_spacer),
                ] {
                    let spacer = self.ui.view(cx, id);
                    spacer.set_visible(cx, docked);
                    if let Some(mut spacer) = spacer.borrow_mut() {
                        spacer.walk.width = Size::Fixed((272.0 * eased).max(1.0));
                    }
                    spacer.redraw(cx);
                }
            }
            _ => {
                let body = self.ui.widget(cx, ids!(bottom_body));
                body.set_visible(cx, visible);
                if visible {
                    if let Some(mut panel) = body.borrow_mut::<zt_ui::components::ZtPanel>() {
                        panel.set_height((self.panels.bottom_height * eased).max(1.0));
                    }
                    body.redraw(cx);
                }
            }
        }
    }

    pub(super) fn animate_panels(&mut self, cx: &mut Cx, event: &Event) {
        if self.panels.panel_frame.is_event(event).is_none() {
            return;
        }
        let now = Cx::time_now();
        let mut moving = false;
        for index in 0..3 {
            let slide = &mut self.panels.panel_slides[index];
            let dt = (now - slide.last).max(0.0) / 0.18;
            slide.last = now;
            let next = (slide.progress + if slide.target { dt } else { -dt }).clamp(0.0, 1.0);
            let changed = (next - slide.progress).abs() > 1e-6;
            slide.progress = next;
            moving |= slide.progress > 0.0 && slide.progress < 1.0;
            if changed || slide.progress == 0.0 || slide.progress == 1.0 {
                self.apply_panel_slide(cx, index);
            }
        }
        if moving {
            self.panels.panel_frame = cx.new_next_frame();
        }
    }
}
