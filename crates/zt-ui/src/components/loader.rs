//! The loading screen of the old Web app: a slanted grid with the logo in its cells, which fill
//! with the accent colour as the work gets done. The Web version shows the same picture from the
//! page itself (scripts/loader.js), before this code has arrived.
use super::rect;
use crate::tokens::{vec, Rgba, Theme};
use makepad_widgets::*;

/// Column, row and coverage of each logo cell; made by scripts/make_loader_cells.py.
const CELLS: &[u8] = include_bytes!("loader_cells.bin");
const COLUMNS: f64 = 88.0;
const REACH: f64 = 44.0;
const LOGO_SIZE: f64 = 480.0;
/// tan(12°)
const SLOPE: f64 = 0.212_556_561_670_022_13;
/// Free space on each side of a cell, as a part of it.
const GAP: f64 = 0.1;
const FADE_SECONDS: f64 = 0.44;

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.DrawLoaderGroundBase = #(DrawLoaderGround::script_component(vm))
    set_type_default() do #(DrawLoaderGround::script_shader(vm)){
        ..mod.draw.DrawQuad

        pixel: fn() {
            let p = (self.pos - vec2(0.5, 0.5)) * self.rect_size
            let scale = self.draw_pass.dpi_factor
            // Lines lie between the cells, half a cell from the middle.
            let u = fract(p.x / self.cell) - 0.5
            let v = fract((p.y - p.x * self.slope) / self.cell) - 0.5
            let near = min(abs(u), abs(v)) * self.cell
            let half = min(0.6, self.cell * 0.12) * 0.5
            let line = clamp((half - near) * scale + 0.5, 0.0, 1.0) * min(1.0, half * 2.0 * scale)
            // The halo stays round: it is measured on the screen, not along the cells.
            let d = length(p) / self.halo
            let a = mix(0.28, 0.24, clamp(d / 0.25, 0.0, 1.0))
            let b = mix(a, 0.12, clamp((d - 0.25) / 0.3, 0.0, 1.0))
            let c = mix(b, 0.035, clamp((d - 0.55) / 0.25, 0.0, 1.0))
            let mask = mix(c, 0.0, clamp((d - 0.8) / 0.2, 0.0, 1.0))
            let drawn = mix(self.face.w, 1.0, line) * mask
            let ink = mix(self.face.xyz, self.line.xyz, line)
            return vec4(mix(self.ground.xyz, ink, drawn) * self.opacity, self.opacity)
        }
    }

    mod.widgets.DrawLoaderCellBase = #(DrawLoaderCell::script_component(vm))
    set_type_default() do #(DrawLoaderCell::script_shader(vm)){
        ..mod.draw.DrawQuad

        pixel: fn() {
            let p = self.pos * self.rect_size
            let y = p.y - p.x * self.slope
            let scale = self.draw_pass.dpi_factor
            let inside = clamp(y * scale + 0.5, 0.0, 1.0) * clamp((self.rect_size.x - y) * scale + 0.5, 0.0, 1.0)
            let a = inside * self.color.w
            return vec4(self.color.xyz * a, a)
        }
    }

    mod.widgets.ZtLoaderBase = #(ZtLoader::register_widget(vm))
    mod.widgets.ZtLoader = set_type_default() do mod.widgets.ZtLoaderBase{
        width: Fill
        height: Fill
    }
}

#[derive(Script, ScriptHook)]
#[repr(C)]
struct DrawLoaderGround {
    #[deref]
    draw_super: DrawQuad,
    #[live]
    ground: Vec4f,
    #[live]
    face: Vec4f,
    #[live]
    line: Vec4f,
    #[live]
    cell: f32,
    #[live]
    slope: f32,
    #[live]
    halo: f32,
    #[live]
    opacity: f32,
}

#[derive(Script, ScriptHook)]
#[repr(C)]
struct DrawLoaderCell {
    #[deref]
    draw_super: DrawQuad,
    #[live]
    color: Vec4f,
    #[live]
    slope: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Hidden,
    Filling,
    /// Since when, in seconds.
    Fading(f64),
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtLoader {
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
    draw_ground: DrawLoaderGround,
    #[live]
    draw_cell: DrawLoaderCell,
    #[rust]
    stage: Stage,
    /// Where the work is, 0 to 1.
    #[rust]
    target: f64,
    /// What is on screen; it follows the target.
    #[rust]
    shown: f64,
    #[rust]
    last: Option<f64>,
    #[rust]
    next: NextFrame,
    #[rust]
    pointer: Option<Vec2d>,
    /// Cells the pointer went over, and how much of their colour is left.
    #[rust]
    hovered: Vec<((i32, i32), f64)>,
    #[rust]
    place: Rect,
}

struct Grid {
    middle: Vec2d,
    cell: f64,
    logo: f64,
}

impl Grid {
    fn new(place: Rect) -> Self {
        let size = place.size;
        let room = (size.x - 32.0).min((size.y - 32.0) / (1.0 + SLOPE));
        let logo = room.clamp(0.0, LOGO_SIZE);
        Self {
            middle: place.pos + size * 0.5,
            cell: if logo > 0.0 { logo } else { LOGO_SIZE } / COLUMNS,
            logo,
        }
    }

    /// The box around the slanted square of one cell.
    fn bounds(&self, column: f64, row: f64) -> Rect {
        let side = self.cell * (1.0 - GAP * 2.0);
        let x = (column - 0.5 + GAP) * self.cell;
        let y = (row - 0.5 + GAP) * self.cell + x * SLOPE;
        let at = self.middle + dvec2(x, y);
        rect(at.x, at.y, side, side * (1.0 + SLOPE))
    }

    fn at(&self, point: Vec2d) -> (i32, i32) {
        let from = point - self.middle;
        let index = |length: f64| (length / self.cell + 0.5).floor() as i32;
        (index(from.x), index(from.y - from.x * SLOPE))
    }
}

/// How full a cell is when `progress` of the work is done: the logo fills along its diagonal.
fn fill(progress: f64, column: f64, row: f64) -> f64 {
    if progress >= 1.0 {
        return 1.0;
    }
    let from = (column + row + REACH * 2.0) / (REACH * 4.0);
    ((progress - from) * 12.0 + 0.65).clamp(0.0, 1.0)
}

fn faded(colour: Rgba, opacity: f64) -> Vec4f {
    let [red, green, blue, alpha] = colour;
    vec([red, green, blue, alpha * opacity as f32])
}

impl ZtLoader {
    fn step(&mut self, cx: &mut Cx, now: f64) {
        let elapsed = self.last.map_or(0.0, |last| (now - last).clamp(0.0, 0.05));
        self.last = Some(now);
        self.shown += (self.target - self.shown) * (1.0 - (-elapsed / 0.095).exp());
        if (self.target - self.shown).abs() < 0.0005 {
            self.shown = self.target;
        }
        let grid = Grid::new(self.place);
        let under = self.pointer.map(|point| grid.at(point));
        if let Some(cell) = under {
            if !self.hovered.iter().any(|(one, _)| *one == cell) {
                self.hovered.push((cell, 0.0));
            }
        }
        for (cell, opacity) in &mut self.hovered {
            let goal = if Some(*cell) == under { 1.0 } else { 0.0 };
            *opacity += (goal - *opacity) * (1.0 - (-elapsed / 0.1).exp());
        }
        self.hovered
            .retain(|(cell, opacity)| Some(*cell) == under || *opacity > 0.001);
        match self.stage {
            Stage::Filling if self.shown >= 1.0 => self.stage = Stage::Fading(now),
            Stage::Fading(since) if now - since >= FADE_SECONDS => self.stage = Stage::Hidden,
            _ => {}
        }
        self.redraw(cx);
        if self.stage != Stage::Hidden {
            self.next = cx.new_next_frame();
        }
    }

    fn opacity(&self) -> f64 {
        match (self.stage, self.last) {
            (Stage::Fading(since), Some(now)) => {
                let left = 1.0 - ((now - since) / FADE_SECONDS).clamp(0.0, 1.0);
                // Slow at both ends, like the `ease` of the old one.
                left * left * (3.0 - 2.0 * left)
            }
            _ => 1.0,
        }
    }
}

impl Widget for ZtLoader {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope<'_, '_>) {
        if self.stage == Stage::Hidden {
            return;
        }
        match event {
            Event::MouseMove(moved) => self.pointer = Some(moved.abs),
            Event::MouseLeave(_) => self.pointer = None,
            _ => {}
        }
        if let Some(frame) = self.next.is_event(event) {
            self.step(cx, frame.time);
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        _scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        let place = cx.walk_turtle(walk);
        self.place = place;
        if self.stage == Stage::Hidden {
            return DrawStep::done();
        }
        let theme = Theme::current(cx);
        let look = theme.loader();
        let accent = theme.palette().accent;
        let grid = Grid::new(place);
        let opacity = self.opacity();

        self.draw_ground.ground = vec(look.ground);
        self.draw_ground.face = vec(look.face);
        self.draw_ground.line = vec(look.line);
        self.draw_ground.cell = grid.cell as f32;
        self.draw_ground.slope = SLOPE as f32;
        let halo = (grid.logo * 0.85).max(place.size.x.min(place.size.y) * 0.62);
        self.draw_ground.halo = halo.max(1.0) as f32;
        self.draw_ground.opacity = opacity as f32;
        self.draw_ground.draw_abs(cx, place);

        self.draw_cell.slope = SLOPE as f32;
        for ((column, row), strength) in &self.hovered {
            self.draw_cell.color = faded(accent, strength * 0.24 * opacity);
            let at = grid.bounds(f64::from(*column), f64::from(*row));
            self.draw_cell.draw_abs(cx, at);
        }
        if grid.logo > 0.0 {
            for cell in CELLS.as_chunks::<3>().0 {
                let (column, row) = (f64::from(cell[0] as i8), f64::from(cell[1] as i8));
                let full = fill(self.shown, column, row);
                let ink = ((f64::from(cell[2]) / 255.0).sqrt() * 1.25).min(1.0);
                let colour = if full > 0.1 { accent } else { look.logo };
                self.draw_cell.color = faded(colour, (0.1 + full * 0.9) * ink * opacity);
                self.draw_cell.draw_abs(cx, grid.bounds(column, row));
            }
        }
        DrawStep::done()
    }
}

impl ZtLoaderRef {
    /// Covers its place from now on, until the progress is 1 and the logo has filled.
    pub fn start(&self, cx: &mut Cx) {
        if let Some(mut loader) = self.borrow_mut() {
            loader.stage = Stage::Filling;
            loader.target = 0.0;
            loader.shown = 0.0;
            loader.last = None;
            loader.hovered.clear();
            loader.next = cx.new_next_frame();
            loader.redraw(cx);
        }
    }

    /// 0 to 1. It never goes back.
    pub fn set_progress(&self, progress: f64) {
        if let Some(mut loader) = self.borrow_mut() {
            loader.target = loader.target.max(progress.clamp(0.0, 1.0));
        }
    }

    /// Gone at once, for showing a problem instead.
    pub fn stop(&self, cx: &mut Cx) {
        if let Some(mut loader) = self.borrow_mut() {
            if loader.stage != Stage::Hidden {
                loader.stage = Stage::Hidden;
                loader.redraw(cx);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_logo_is_complete_and_centred() {
        assert_eq!(CELLS.len() % 3, 0);
        assert!(CELLS.len() / 3 > 1_000);
        let columns = CELLS.as_chunks::<3>().0.iter().map(|cell| cell[0] as i8);
        let (low, high) = (columns.clone().min().unwrap(), columns.max().unwrap());
        assert!((low + high).abs() <= 1, "{low} {high}");
    }

    #[test]
    fn it_fills_along_the_diagonal() {
        assert!(fill(0.5, -20.0, -20.0) > 0.99);
        assert!(fill(0.5, 30.0, 30.0) < 0.01);
        assert!(CELLS.as_chunks::<3>().0.iter().all(|cell| fill(
            1.0,
            f64::from(cell[0] as i8),
            f64::from(cell[1] as i8)
        ) == 1.0));
    }

    #[test]
    fn a_point_finds_its_own_cell() {
        let grid = Grid::new(rect(0.0, 0.0, 1_280.0, 800.0));
        for cell in [(0, 0), (12, -7), (-30, 21)] {
            let bounds = grid.bounds(f64::from(cell.0), f64::from(cell.1));
            assert_eq!(grid.at(bounds.pos + bounds.size * 0.5), cell);
        }
    }
}
