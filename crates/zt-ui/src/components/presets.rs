//! The accent presets of the appearance popover: a grid of round, shaded swatches with
//! their names, as in the old app.
use super::{icon_set::Icon, paint::Painter, rect, DrawBox, Weight};
use crate::tokens::{rgb, Rgba, Theme, ACCENTS, CLEAR, WHITE};
use makepad_widgets::*;

const COLUMNS: usize = 4;
const CELL_HEIGHT: f64 = 58.0;
const GAP: f64 = 4.0;
const ORB: f64 = 30.0;

/// The two ends of each preset's shading, top left to bottom right, in `ACCENTS` order.
const SHADES: [(u32, u32); 11] = [
    (0x38bdf8, 0x2847ed),
    (0x67e8f9, 0x1682ed),
    (0xf0abfc, 0x981ce7),
    (0x6ee7b7, 0x0d9488),
    (0xff959b, 0xe50914),
    (0xa8a29e, 0x292524),
    (0x6ee7b7, 0x087f42),
    (0x60a5fa, 0x2339b1),
    (0xfda4af, 0xef3340),
    (0x9585ff, 0x432cce),
    (0xfde68a, 0xfa4818),
];

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    set_type_default() do #(DrawOrb::script_shader(vm)){
        ..mod.draw.DrawQuad

        pixel: fn() {
            let here = self.pos * self.rect_size
            let scale = self.draw_pass.dpi_factor
            let centre = self.rect_size * 0.5
            let away = length(here - centre)
            let radius = self.rect_size.x * 0.5 - 3.0
            let inside = clamp((radius - away) * scale + 0.5, 0.0, 1.0)
            let t = clamp((here.x + here.y - centre.x - centre.y) / (radius * 2.6) + 0.5, 0.0, 1.0)
            let shade = mix(self.first, self.last, t)
            // The chosen one: a thin ring with a small gap around the swatch.
            let ring = clamp(0.5 - (abs(away - radius - 2.5) - 0.5) * scale, 0.0, 1.0) * self.ring.w
            let a = inside + ring * (1.0 - inside)
            let rgb = shade.xyz * inside + self.ring.xyz * ring * (1.0 - inside)
            return vec4(rgb, a)
        }
    }

    mod.widgets.ZtAccentPresetsBase = #(ZtAccentPresets::register_widget(vm))
    mod.widgets.ZtAccentPresets = set_type_default() do mod.widgets.ZtAccentPresetsBase{
        width: Fill
        height: Fit
    }
}

#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawOrb {
    #[deref]
    draw_super: DrawQuad,
    #[live]
    first: Vec4f,
    #[live]
    last: Vec4f,
    #[live]
    ring: Vec4f,
}

#[derive(Clone, Debug, Default)]
pub enum ZtAccentPresetsAction {
    /// A preset's accent colour.
    Picked(u32),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtAccentPresets {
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
    draw_bg: DrawBox,
    #[live]
    draw_orb: DrawOrb,
    #[live]
    paint: Painter,
    #[live(true)]
    #[visible]
    visible: bool,
    /// The accent in use; `None` is the default preset.
    #[rust]
    chosen: Option<u32>,
    #[rust]
    hover: Option<usize>,
    #[rust]
    cells: Vec<Rect>,
}

impl ZtAccentPresets {
    fn picked(&self) -> usize {
        let hex = self
            .chosen
            .map(|one| one & 0xff_ffff)
            .unwrap_or(ACCENTS[0].1);
        ACCENTS
            .iter()
            .position(|(_, preset)| *preset == hex)
            .unwrap_or(usize::MAX)
    }

    fn at(&self, point: Vec2d) -> Option<usize> {
        self.cells.iter().position(|cell| cell.contains(point))
    }
}

impl Widget for ZtAccentPresets {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope<'_, '_>) {
        if !self.visible {
            return;
        }
        match event.hits(cx, self.draw_bg.area()) {
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                let over = self.at(hover.abs);
                cx.set_cursor(match over {
                    Some(_) => MouseCursor::Hand,
                    None => MouseCursor::Default,
                });
                if over != self.hover {
                    self.hover = over;
                    self.redraw(cx);
                }
            }
            Hit::FingerHoverOut(_) => {
                self.hover = None;
                self.redraw(cx);
            }
            Hit::FingerUp(press) if press.is_over && !press.cancelled => {
                if let Some(index) = self.at(press.abs) {
                    let colour = ACCENTS[index].1;
                    self.chosen = Some(colour);
                    cx.widget_action(self.uid, ZtAccentPresetsAction::Picked(colour));
                    self.redraw(cx);
                }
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
        if !self.visible {
            return DrawStep::done();
        }
        let rows = ACCENTS.len().div_ceil(COLUMNS);
        let height = rows as f64 * CELL_HEIGHT + (rows - 1) as f64 * GAP;
        let at = cx.walk_turtle(Walk {
            height: Size::Fixed(height),
            ..walk
        });
        self.draw_bg.color = vec4(0.0, 0.0, 0.0, 0.0);
        self.draw_bg.draw_abs(cx, at);
        let look = Theme::current(cx).palette();
        let width = (at.size.x - GAP * (COLUMNS - 1) as f64) / COLUMNS as f64;
        let picked = self.picked();
        let tone = |colour: Rgba, part: f32| [colour[0], colour[1], colour[2], colour[3] * part];
        self.cells.clear();
        for (index, (name, _)) in ACCENTS.iter().enumerate() {
            let (row, column) = (index / COLUMNS, index % COLUMNS);
            let cell = rect(
                at.pos.x + column as f64 * (width + GAP),
                at.pos.y + row as f64 * (CELL_HEIGHT + GAP),
                width,
                CELL_HEIGHT,
            );
            self.cells.push(cell);
            let chosen = index == picked;
            let ground = match (chosen, self.hover == Some(index)) {
                (true, true) => tone(look.foreground, 0.08),
                (true, false) => tone(look.foreground, 0.06),
                (false, true) => tone(look.foreground, 0.04),
                (false, false) => CLEAR,
            };
            if ground != CLEAR {
                self.paint.face(cx, cell, ground, 5.0);
            }
            let orb = ORB + 6.0;
            let place = rect(cell.pos.x + (width - orb) * 0.5, cell.pos.y + 4.0, orb, orb);
            let (first, last) = SHADES[index];
            let colour = |one: Rgba| vec4(one[0], one[1], one[2], one[3]);
            self.draw_orb.first = colour(rgb(first));
            self.draw_orb.last = colour(rgb(last));
            self.draw_orb.ring = colour(if chosen { look.accent } else { CLEAR });
            self.draw_orb.draw_abs(cx, place);
            if chosen {
                let mark = rect(place.pos.x + 11.0, place.pos.y + 11.0, 14.0, 14.0);
                self.paint.icon(cx, Icon::Check, mark, 2.2, WHITE);
            }
            let ink = if chosen || self.hover == Some(index) {
                look.foreground
            } else {
                look.muted
            };
            let label = rect(cell.pos.x + 2.0, place.pos.y + orb + 1.0, width - 4.0, 14.0);
            self.paint
                .text(cx, name, label, 0.5, (10.0, Weight::Regular, ink));
        }
        DrawStep::done()
    }
}

impl ZtAccentPresetsRef {
    /// Shows `colour` as the accent in use (`None` is the default).
    pub fn show(&self, cx: &mut Cx, colour: Option<u32>) {
        if let Some(mut presets) = self.borrow_mut() {
            if presets.chosen != colour {
                presets.chosen = colour;
                presets.redraw(cx);
            }
        }
    }

    pub fn picked(&self, actions: &Actions) -> Option<u32> {
        actions
            .filter_widget_actions_cast::<ZtAccentPresetsAction>(self.widget_uid())
            .find_map(|action| match action {
                ZtAccentPresetsAction::Picked(colour) => Some(colour),
                ZtAccentPresetsAction::None => None,
            })
    }
}
