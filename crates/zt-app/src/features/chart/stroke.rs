//! One straight piece of a price line, and the tint between such a piece and the floor.
use makepad_widgets::*;
use zt_ui::tokens::Rgba;

script_mod! {
    use mod.prelude.widgets_internal.*

    set_type_default() do #(DrawStroke::script_shader(vm)){
        ..mod.draw.DrawQuad

        pixel: fn() {
            let here = self.pos * self.rect_size
            let along = self.to - self.start
            let t = clamp(dot(here - self.start, along) / max(dot(along, along), 0.0001), 0.0, 1.0)
            let away = length(here - self.start - along * t)
            let scale = self.draw_pass.dpi_factor
            // A line thinner than a pixel is drawn a pixel wide and lighter, so it stays smooth.
            let half = max(self.half_width, 0.5 / scale)
            let thin = clamp(self.half_width * 2.0 * scale, 0.0, 1.0)
            let cover = clamp((half - away) * scale + 0.5, 0.0, 1.0) * thin
            let first = self.dash.x + self.dash.y
            let whole = first + self.dash.z + self.dash.w
            let place = modf(self.phase + t * length(along), max(whole, 0.0001))
            let one = min(place, self.dash.x - place)
            let two = min(place - first, first + self.dash.z - place)
            let drawn = clamp(max(one, two) * scale + 0.5, 0.0, 1.0)
            let a = cover * mix(1.0, drawn, step(0.001, whole)) * self.color.w
            return vec4(self.color.xyz * a, a)
        }
    }

    set_type_default() do #(DrawFace::script_shader(vm)){
        ..mod.draw.DrawQuad

        // Two triangles side by side share their edge exactly, so it is not smoothed. The small
        // step aside keeps an edge through the middle of pixels from counting for both.
        pixel: fn() {
            let here = self.pos * self.rect_size + vec2(0.013, 0.007)
            let ab = self.b - self.a
            let bc = self.c - self.b
            let ca = self.a - self.c
            let pa = here - self.a
            let pb = here - self.b
            let pc = here - self.c
            let one = ab.x * pa.y - ab.y * pa.x
            let two = bc.x * pb.y - bc.y * pb.x
            let three = ca.x * pc.y - ca.y * pc.x
            let a = step(0.0, min(one, min(two, three))) * self.color.w
            return vec4(self.color.xyz * a, a)
        }
    }

    // One blade of the quick ring: a slice of a ring with an even gap to its neighbours.
    set_type_default() do #(DrawSector::script_shader(vm)){
        ..mod.draw.DrawQuad

        pixel: fn() {
            let here = self.pos * self.rect_size - self.centre
            let r = length(here)
            // The point in the blade's own frame: along its middle, and how far to the side.
            let along = here.x * sin(self.mid) - here.y * cos(self.mid)
            let side = abs(here.x * cos(self.mid) + here.y * sin(self.mid))
            let radial = max(self.inner - r, r - self.outer)
            let angular = side * cos(self.half) - along * sin(self.half)
            let dist = max(radial, angular + self.gap * 0.5)
            let scale = self.draw_pass.dpi_factor
            let inside = clamp(0.5 - dist * scale, 0.0, 1.0)
            let rim = clamp(0.5 - (abs(dist + self.edge_width * 0.5) - self.edge_width * 0.5) * scale, 0.0, 1.0)
            let fill = inside * self.color.w
            let edge = rim * inside * self.edge.w
            let a = (fill * (1.0 - edge) + edge) * self.fade
            let rgb = (self.color.xyz * fill * (1.0 - edge) + self.edge.xyz * edge) * self.fade
            return vec4(rgb, a)
        }
    }

    set_type_default() do #(DrawBand::script_shader(vm)){
        ..mod.draw.DrawQuad

        pixel: fn() {
            let color = mix(self.color, self.last, mix(self.pos.y, self.pos.x, self.across))
            return vec4(color.xyz * color.w, color.w)
        }
    }

    set_type_default() do #(DrawTint::script_shader(vm)){
        ..mod.draw.DrawQuad

        pixel: fn() {
            let here = self.pos * self.rect_size
            let line = mix(self.left, self.right, self.pos.x)
            let cover = clamp((here.y - line) * self.draw_pass.dpi_factor + 0.5, 0.0, 1.0)
            let depth = clamp((here.y + self.above) / max(self.whole, 1.0), 0.0, 1.0)
            let a = cover * self.color.w * (1.0 - depth)
            return vec4(self.color.xyz * a, a)
        }
    }
}

#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawStroke {
    #[deref]
    draw_super: DrawQuad,
    #[live]
    color: Vec4f,
    /// Both ends inside the drawn box.
    #[live]
    start: Vec2f,
    #[live]
    to: Vec2f,
    #[live]
    half_width: f32,
    /// Drawn and left out, in turn; all zero is a whole line.
    #[live]
    dash: Vec4f,
    #[live]
    phase: f32,
}

/// One triangle of a filled shape.
#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawFace {
    #[deref]
    draw_super: DrawQuad,
    #[live]
    color: Vec4f,
    /// Inside the drawn box, turning to the right.
    #[live]
    a: Vec2f,
    #[live]
    b: Vec2f,
    #[live]
    c: Vec2f,
}

impl DrawFace {
    pub fn triangle(&mut self, cx: &mut Cx2d, [a, b, c]: [Vec2d; 3], color: Rgba) {
        let turn = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        let (b, c) = if turn < 0.0 { (c, b) } else { (b, c) };
        let corner = dvec2(a.x.min(b.x).min(c.x), a.y.min(b.y).min(c.y));
        let end = dvec2(a.x.max(b.x).max(c.x), a.y.max(b.y).max(c.y));
        let inside = |point: Vec2d| {
            let point = point - corner;
            vec2(point.x as f32, point.y as f32)
        };
        (self.a, self.b, self.c) = (inside(a), inside(b), inside(c));
        self.color = vec4(color[0], color[1], color[2], color[3]);
        let at = Rect {
            pos: corner,
            size: end - corner,
        };
        self.draw_abs(cx, at);
    }
}

/// One blade of the quick ring.
#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawSector {
    #[deref]
    draw_super: DrawQuad,
    #[live]
    color: Vec4f,
    #[live]
    edge: Vec4f,
    /// The ring's centre, inside the drawn box.
    #[live]
    centre: Vec2f,
    #[live]
    inner: f32,
    #[live]
    outer: f32,
    /// The blade's middle, a turn clockwise from the top.
    #[live]
    mid: f32,
    /// Half the blade's width, as a turn.
    #[live]
    half: f32,
    /// Pixels left empty between neighbouring blades.
    #[live]
    gap: f32,
    #[live]
    edge_width: f32,
    #[live]
    fade: f32,
}

/// How one blade looks.
pub struct Blade {
    pub inner: f64,
    pub outer: f64,
    pub mid: f64,
    pub half: f64,
    pub gap: f64,
    pub fill: Rgba,
    pub edge: Rgba,
    pub fade: f64,
}

impl DrawSector {
    pub fn blade(&mut self, cx: &mut Cx2d, centre: Vec2d, blade: &Blade) {
        let reach = blade.outer + 2.0;
        let at = Rect {
            pos: centre - dvec2(reach, reach),
            size: dvec2(reach * 2.0, reach * 2.0),
        };
        let colour = |c: Rgba| vec4(c[0], c[1], c[2], c[3]);
        self.centre = vec2(reach as f32, reach as f32);
        self.inner = blade.inner as f32;
        self.outer = blade.outer as f32;
        self.mid = blade.mid as f32;
        self.half = blade.half as f32;
        self.gap = blade.gap as f32;
        self.color = colour(blade.fill);
        self.edge = colour(blade.edge);
        self.edge_width = 1.0;
        self.fade = blade.fade as f32;
        self.draw_abs(cx, at);
    }
}

/// A box that runs from one colour to another, down or to the right.
#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawBand {
    #[deref]
    draw_super: DrawQuad,
    #[live]
    color: Vec4f,
    #[live]
    last: Vec4f,
    #[live]
    across: f32,
}

impl DrawBand {
    pub fn run(&mut self, cx: &mut Cx2d, at: Rect, colours: (Rgba, Rgba), across: bool) {
        let [first, last] = [colours.0, colours.1].map(|one| vec4(one[0], one[1], one[2], one[3]));
        (self.color, self.last) = (first, last);
        self.across = if across { 1.0 } else { 0.0 };
        self.draw_abs(cx, at);
    }
}

impl DrawStroke {
    /// The lines from now on are drawn and left out so; `before` lies ahead of the next one.
    pub fn set_dash(&mut self, dash: [f64; 4], before: f64) {
        let [a, b, c, d] = dash.map(|one| one as f32);
        self.dash = vec4(a, b, c, d);
        self.phase = before as f32;
    }

    pub fn line(&mut self, cx: &mut Cx2d, from: Vec2d, to: Vec2d, width: f64, color: Rgba) {
        let room = width * 0.5 + 1.0;
        let corner = dvec2(from.x.min(to.x) - room, from.y.min(to.y) - room);
        let size = dvec2((from.x - to.x).abs(), (from.y - to.y).abs());
        let inside = |point: Vec2d| {
            let point = point - corner;
            vec2(point.x as f32, point.y as f32)
        };
        self.start = inside(from);
        self.to = inside(to);
        self.half_width = (width * 0.5) as f32;
        self.color = vec4(color[0], color[1], color[2], color[3]);
        let at = Rect {
            pos: corner,
            size: size + dvec2(room * 2.0, room * 2.0),
        };
        self.draw_abs(cx, at);
    }
}

/// Everything under one piece of the line: strongest at the top of the chart, gone at its floor.
#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawTint {
    #[deref]
    draw_super: DrawQuad,
    #[live]
    color: Vec4f,
    /// How far the line is below the top of the box, at its two sides.
    #[live]
    left: f32,
    #[live]
    right: f32,
    /// From the highest point of the whole line to this box, and from there to the floor.
    #[live]
    above: f32,
    #[live]
    whole: f32,
}

impl DrawTint {
    pub fn under(
        &mut self,
        cx: &mut Cx2d,
        (from, to): (Vec2d, Vec2d),
        (highest, floor): (f64, f64),
        color: Rgba,
    ) {
        let top = from.y.min(to.y);
        self.left = (from.y - top) as f32;
        self.right = (to.y - top) as f32;
        self.above = (top - highest) as f32;
        self.whole = (floor - highest) as f32;
        self.color = vec4(color[0], color[1], color[2], color[3]);
        let at = Rect {
            pos: dvec2(from.x, top),
            size: dvec2(to.x - from.x, (floor - top).max(0.0)),
        };
        self.draw_abs(cx, at);
    }
}
