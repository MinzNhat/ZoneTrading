//! Zoni's own pointer: it flies to what it changes and taps it, so the person sees each step.
//! It is only drawn; it never moves the real mouse and lets every press through.
use makepad_widgets::*;
use zt_ui::components::{rect, Painter, Weight};
use zt_ui::tokens::{alpha, Theme, WHITE};

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.ZoniCursorBase = #(ZoniCursor::register_widget(vm))
    mod.widgets.ZoniCursor = set_type_default() do mod.widgets.ZoniCursorBase{
        width: Fill height: Fill
    }
}

/// Where the pointer is and what it says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CursorLook {
    /// The tip, in window points.
    pub at: DVec2,
    pub label: String,
    /// 0 to 1 through a tap.
    pub press: f64,
    /// 0 hidden to 1 shown.
    pub shown: f64,
    /// AI is thinking without a step yet: show a small rotating loading ring badge on the label.
    pub thinking: bool,
    /// Animation phase in seconds for the thinking ring.
    pub phase: f64,
}

#[derive(Script, Widget)]
pub struct ZoniCursor {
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
    draw_area: DrawQuad,
    #[live]
    paint: Painter,
    #[rust]
    looks: Vec<CursorLook>,
    /// Drawn above every popover and menu, the way the real pointer is.
    #[rust]
    draw_list: Option<DrawList2d>,
}

impl ScriptHook for ZoniCursor {
    fn on_after_new(&mut self, vm: &mut ScriptVm) {
        self.draw_list = Some(DrawList2d::script_new(vm));
    }
}

impl Widget for ZoniCursor {
    fn handle_event(&mut self, _cx: &mut Cx, _event: &Event, _scope: &mut Scope) {}

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        cx.walk_turtle(walk);
        let Some(mut list) = self.draw_list.take() else {
            return DrawStep::done();
        };
        list.begin_overlay_last(cx);
        let looks = if super::veiled(cx) {
            Vec::new()
        } else {
            self.looks.clone()
        };
        for look in looks.into_iter().filter(|one| one.shown > 0.01) {
            self.draw_pointer(cx, &look);
        }
        list.end(cx);
        self.draw_list = Some(list);
        DrawStep::done()
    }
}

impl ZoniCursor {
    fn draw_pointer(&mut self, cx: &mut Cx2d, look: &CursorLook) {
        let palette = Theme::current(cx).palette();
        let shown = look.shown as f32;
        let at = look.at;
        // The press: a dot under the tip and two rings that spread out after it.
        if look.press > 0.0 && look.press < 1.0 {
            let press = look.press;
            let ring = |grow: f64| {
                let size = 8.0 + 36.0 * grow;
                rect(at.x - size / 2.0, at.y - size / 2.0, size, size)
            };
            let clear = alpha(palette.accent, 0.0);
            let first = press;
            self.paint.outlined(
                cx,
                ring(first),
                clear,
                (8.0 + 36.0 * first) / 2.0,
                alpha(palette.accent, (1.0 - first as f32) * 0.9 * shown),
            );
            let second = ((press - 0.22) / 0.78).clamp(0.0, 1.0);
            if second > 0.0 {
                self.paint.outlined(
                    cx,
                    ring(second * 0.7),
                    clear,
                    (8.0 + 36.0 * second * 0.7) / 2.0,
                    alpha(palette.accent, (1.0 - second as f32) * 0.6 * shown),
                );
            }
            let dot = 12.0 * (1.0 - press * 0.6);
            let fade = (1.0 - press as f32) * 0.45 * shown;
            let disc = rect(at.x - dot / 2.0, at.y - dot / 2.0, dot, dot);
            self.paint
                .face(cx, disc, alpha(palette.accent, fade), dot / 2.0);
        }
        // A rounded arrow, white with a dark outline, that dips a little as it presses.
        let dip = if look.press > 0.0 && look.press < 1.0 {
            (look.press * std::f64::consts::PI).sin() * 0.14
        } else {
            0.0
        };
        let size = 24.0 * (1.0 - dip);
        let svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' width='24' height='24'>\
             <path d='M4.04 4.69a.5.5 0 0 1 .65-.65l16 6.5a.5.5 0 0 1-.06.95l-6.13 1.58a2 2 0 0 0-1.43 1.43l-1.58 6.13a.5.5 0 0 1-.95.06z' \
             fill='#ffffff' stroke='#111318' stroke-width='2' stroke-linejoin='round' stroke-linecap='round'/></svg>";
        let scale = size / 24.0;
        let tip = rect(at.x - 4.0 * scale, at.y - 4.0 * scale, size, size);
        self.paint.picture(cx, svg, dvec2(24.0, 24.0), tip);
        let words = if look.label.is_empty() && look.thinking {
            "Zoni"
        } else {
            look.label.as_str()
        };
        if words.is_empty() {
            return;
        }
        // The name sits just under the arrow's tail, touching it, as a small square tag.
        let wide = self.paint.measure(cx, words, 10.5, Weight::Medium).x + 12.0;
        let tag = rect(at.x + 12.0, at.y + 15.0, wide, 19.0);
        self.paint.face(cx, tag, alpha(palette.accent, shown), 4.0);
        let ink = alpha(WHITE, shown);
        self.paint
            .text(cx, words, tag, 0.5, (10.5, Weight::Medium, ink));
        if look.thinking {
            // A small 12px rotating arc badge overlapping the top-right corner of the label.
            let badge = rect(tag.pos.x + tag.size.x - 6.0, tag.pos.y - 5.0, 12.0, 12.0);
            self.paint.outlined(
                cx,
                badge,
                alpha(palette.surface, shown),
                6.0,
                alpha(palette.border, shown),
            );
            let angle = look.phase * 5.2;
            let span = std::f64::consts::TAU * 0.68;
            let r = 3.6;
            let x1 = 6.0 + r * angle.cos();
            let y1 = 6.0 + r * angle.sin();
            let x2 = 6.0 + r * (angle + span).cos();
            let y2 = 6.0 + r * (angle + span).sin();
            let hex = format!(
                "#{:02x}{:02x}{:02x}",
                (palette.accent[0] * 255.0).round() as u8,
                (palette.accent[1] * 255.0).round() as u8,
                (palette.accent[2] * 255.0).round() as u8,
            );
            let ring = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12' width='12' height='12'>\
                 <path d='M {x1:.2} {y1:.2} A {r:.1} {r:.1} 0 1 1 {x2:.2} {y2:.2}' \
                 fill='none' stroke='{hex}' stroke-opacity='{shown:.2}' stroke-width='1.5' stroke-linecap='round'/></svg>"
            );
            self.paint.picture(cx, &ring, dvec2(12.0, 12.0), badge);
        }
    }
}

impl ZoniCursorRef {
    pub fn show(&self, cx: &mut Cx, look: Option<CursorLook>) {
        let pool = look.into_iter().collect();
        self.show_pool(cx, pool);
    }

    /// Shows up to 3 synchronized Zoni cursors (used during multi-item chart drawing).
    pub fn show_pool(&self, cx: &mut Cx, mut looks: Vec<CursorLook>) {
        looks.truncate(3);
        if let Some(mut cursor) = self.borrow_mut() {
            if cursor.looks != looks {
                cursor.looks = looks;
                cursor.redraw(cx);
                if let Some(list) = &cursor.draw_list {
                    list.redraw(cx);
                }
            }
        }
    }
}
