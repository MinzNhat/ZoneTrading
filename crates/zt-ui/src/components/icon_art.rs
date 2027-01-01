//! Draws the icons sharply. Each one is worked out once for the exact number of screen pixels it
//! takes, with its upright and level lines on whole pixels, and kept in shared atlas pages that never overwrite queued icons.
use super::Icon;
use crate::tokens::{vec, Rgba};
use makepad_widgets::{
    makepad_draw::{
        svg::parse_path_data,
        vector::{PathCmd, VectorPath},
    },
    *,
};
use std::collections::HashMap;

/// Icons are drawn on a 24 by 24 grid.
const GRID: f64 = 24.0;
const ATLAS: usize = 512;
/// Free pixels around each picture, so a thick line on the edge is whole.
const PAD: usize = 2;
/// How much wider curves and slanted lines are drawn on a phone's dense screen, where that
/// keeps them as full as straight lines. None on a desktop screen: there a wider one read as
/// thicker and blurred.
const SLANTED: f64 = 0.2;

script_mod! {
    use mod.prelude.widgets_internal.*

    mod.widgets.DrawIconBase = #(DrawIcon::script_component(vm))
    set_type_default() do #(DrawIcon::script_shader(vm)){
        ..mod.draw.DrawQuad
        atlas: texture_2d(float)

        // On a device pixel where it lands on screen, after the shifts of the views it sits in:
        // the picture's lines were worked out on whole pixels, and half a pixel off (a view
        // placed at a fractional height at 125%) split every level line over two rows.
        vertex: fn() {
            let dpi = max(self.draw_pass.dpi_factor, 0.0001)
            let shift = self.draw_list.view_shift
            let at = self.rect_pos + shift
            let snapped = vec2(floor(at.x * dpi + 0.5), floor(at.y * dpi + 0.5)) / dpi - shift
            let place = mix(self.rect_pos, snapped, step(dpi, 1.99))
            self.vertex_pos = self.clip_and_transform_vertex(place, self.rect_size)
        }

        // Dark ink on a light desktop screen: the faintest edge pixels read as blur there and
        // are dropped; light ink, and phones, are left as they are.
        pixel: fn() {
            let at = (self.origin + self.pos * self.extent) / 512.0
            let cover = self.atlas.sample(at).x
            let ink = dot(self.color.xyz, vec3(0.2126, 0.7152, 0.0722))
            let dpi = max(self.draw_pass.dpi_factor, 0.0001)
            let dark = (1.0 - smoothstep(0.35, 0.65, ink)) * step(dpi, 1.99)
            let a = mix(cover, smoothstep(0.06, 0.94, cover), dark) * self.color.w
            return vec4(self.color.xyz * a, a)
        }
    }
}

#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawIcon {
    #[deref]
    draw_super: DrawQuad,
    #[live]
    color: Vec4f,
    /// The picture's place in the texture, in pixels.
    #[live]
    origin: Vec2f,
    #[live]
    extent: Vec2f,
}

type Point = (f64, f64);

#[derive(Default)]
struct Atlas {
    texture: Option<Texture>,
    places: HashMap<PlaceKey, (Texture, usize, usize)>,
    next: (usize, usize),
    row: usize,
}

impl DrawIcon {
    /// Puts the icons drawn next above everything so far.
    pub fn layer(&mut self, cx: &mut Cx2d<'_, '_>) {
        self.draw_super.new_draw_call(cx);
    }

    pub fn draw(&mut self, cx: &mut Cx2d<'_, '_>, icon: Icon, at: Rect, stroke: f64, colour: Rgba) {
        let scale = cx.current_dpi_factor().max(0.5);
        let pixels = ((at.size.x * scale).round() as usize).clamp(4, 128);
        // Dark ink (the light theme) reads thinner than light ink at the same width, a
        // light line on dark spreads into the ground: give it a heavier line to match.
        let ink = 0.2126 * colour[0] + 0.7152 * colour[1] + 0.0722 * colour[2];
        // Phones (2x and more) keep their lines as they were.
        let look = match (scale < 1.99, ink < 0.5) {
            (false, _) => Look::Phone,
            (true, false) => Look::Desktop,
            // Its pointed slanted lines meet in dense tips: heavier, it read bolder than the rest.
            (true, true) if icon == Icon::Agent => Look::Desktop,
            (true, true) => Look::DesktopHeavy,
        };
        let (texture, x, y) = place_of(cx, icon, pixels, stroke, look);
        let full = pixels + PAD * 2;
        let half = full as f64 / scale * 0.5;
        let middle = at.pos + at.size * 0.5;
        let snap = |value: f64| ((value - half) * scale).round() / scale;
        self.color = vec(colour);
        self.origin = vec2(x as f32, y as f32);
        self.extent = vec2(full as f32, full as f32);
        if self.draw_super.draw_vars.texture_slots[0]
            .as_ref()
            .map(|t| t.texture_id())
            != Some(texture.texture_id())
        {
            self.draw_super.new_draw_call(cx);
        }
        self.draw_super.draw_vars.set_texture(0, &texture);
        let place = Rect {
            pos: dvec2(snap(middle.x), snap(middle.y)),
            size: dvec2(half * 2.0, half * 2.0),
        };
        self.draw_super.draw_abs(cx, place);
    }
}

fn place_of(
    cx: &mut Cx2d<'_, '_>,
    icon: Icon,
    pixels: usize,
    stroke: f64,
    look: Look,
) -> (Texture, usize, usize) {
    let key = (icon, pixels, (stroke * 16.0).round() as u32, look);
    if let Some(place) = cx.global::<Atlas>().places.get(&key) {
        return place.clone();
    }
    let full = pixels + PAD * 2;
    let mut texture = match &cx.global::<Atlas>().texture {
        Some(texture) => texture.clone(),
        None => {
            let format = TextureFormat::VecRu8 {
                width: ATLAS,
                height: ATLAS,
                data: Some(vec![0; ATLAS * ATLAS]),
                unpack_row_length: None,
                updated: TextureUpdated::Full,
            };
            Texture::new_with_format(cx, format)
        }
    };
    let atlas = cx.global::<Atlas>();
    atlas.texture = Some(texture.clone());
    if atlas.next.0 + full > ATLAS {
        atlas.next = (0, atlas.next.1 + atlas.row);
        atlas.row = 0;
    }
    if atlas.next.1 + full > ATLAS {
        // Full: only after many sizes, for example while the window's scale changes.
        // Never overwrite a page referenced by icons already queued in this frame.
        // Cached entries retain their own texture; new icons allocate a fresh page.
        texture = Texture::new_with_format(
            cx,
            TextureFormat::VecRu8 {
                width: ATLAS,
                height: ATLAS,
                data: Some(vec![0; ATLAS * ATLAS]),
                unpack_row_length: None,
                updated: TextureUpdated::Full,
            },
        );
        let atlas = cx.global::<Atlas>();
        atlas.texture = Some(texture.clone());
        atlas.next = (0, 0);
        atlas.row = 0;
        cx.redraw_all();
    }
    let atlas = cx.global::<Atlas>();
    let (x, y) = atlas.next;
    atlas.next.0 += full;
    atlas.row = atlas.row.max(full);
    atlas.places.insert(key, (texture.clone(), x, y));
    let picture = picture(
        &lines(icon.shapes()),
        pixels,
        line_width(pixels, stroke, look),
        look.slanted(),
    );
    let mut data = texture.take_vec_u8(cx);
    for (row, line) in picture.chunks(full).enumerate() {
        let from = (y + row) * ATLAS + x;
        data[from..from + full].copy_from_slice(line);
    }
    texture.put_back_vec_u8(cx, data, None);
    (texture, x, y)
}

/// The value of one attribute of a shape.
fn attribute<'a>(shape: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = shape.split_once(&format!(" {name}='"))?;
    rest.split_once('\'').map(|(value, _)| value)
}

/// The shapes of an icon as lines of short straight pieces on the 24 grid.
fn lines(shapes: &str) -> Vec<Vec<Point>> {
    let mut lines = Vec::new();
    for shape in shapes.split('<').filter(|shape| !shape.is_empty()) {
        let number = |name| attribute(shape, name).and_then(|value| value.parse::<f32>().ok());
        let value = |name| number(name).unwrap_or(0.0);
        let mut path = VectorPath::new();
        match shape.split(' ').next() {
            Some("path") => parse_path_data(attribute(shape, "d").unwrap_or_default(), &mut path),
            Some("rect") => {
                let (x, y) = (value("x"), value("y"));
                path.rounded_rect(x, y, value("width"), value("height"), value("rx"));
            }
            Some("circle") => path.circle(value("cx"), value("cy"), value("r")),
            Some("ellipse") => path.ellipse(value("cx"), value("cy"), value("rx"), value("ry")),
            Some("line") => {
                path.move_to(value("x1"), value("y1"));
                path.line_to(value("x2"), value("y2"));
            }
            _ => {}
        }
        flatten(&path, &mut lines);
    }
    lines
}

fn flatten(path: &VectorPath, lines: &mut Vec<Vec<Point>>) {
    const PIECES: usize = 12;
    let point = |x: f32, y: f32| (f64::from(x), f64::from(y));
    let mut line: Vec<Point> = Vec::new();
    for command in &path.cmds {
        match *command {
            PathCmd::MoveTo(x, y) => {
                lines.push(std::mem::replace(&mut line, vec![point(x, y)]));
            }
            PathCmd::LineTo(x, y) => line.push(point(x, y)),
            PathCmd::BezierTo(ax, ay, bx, by, x, y) => {
                let from = line.last().copied().unwrap_or_default();
                let (a, b, to) = (point(ax, ay), point(bx, by), point(x, y));
                for piece in 1..=PIECES {
                    let t = piece as f64 / PIECES as f64;
                    let u = 1.0 - t;
                    let along = |p0: f64, p1: f64, p2: f64, p3: f64| {
                        u * u * u * p0
                            + 3.0 * u * u * t * p1
                            + 3.0 * u * t * t * p2
                            + t * t * t * p3
                    };
                    line.push((along(from.0, a.0, b.0, to.0), along(from.1, a.1, b.1, to.1)));
                }
            }
            PathCmd::Close => {
                if let Some(first) = line.first().copied() {
                    line.push(first);
                }
            }
            PathCmd::Winding(_) => {}
        }
    }
    lines.push(line);
    lines.retain(|line| !line.is_empty());
}

/// Moves upright (or level) lines onto whole pixels and everything between them along.
struct Fit(Vec<(f64, f64)>);

impl Fit {
    fn new(mut stops: Vec<f64>, width: f64) -> Self {
        // A line of one pixel sits on a pixel, one of two pixels between two.
        let half = (width * 0.5).fract();
        stops.sort_by(f64::total_cmp);
        stops.dedup_by(|a, b| (*a - *b).abs() < 0.05);
        let fit = |stop: f64| (stop, (stop - half).round() + half);
        Self(stops.into_iter().map(fit).collect())
    }

    fn apply(&self, value: f64) -> f64 {
        let after = self.0.partition_point(|(from, _)| *from < value);
        let shift = |at: usize| self.0.get(at).map(|(from, to)| to - from);
        match (after.checked_sub(1).and_then(shift), shift(after)) {
            (None, None) => value,
            (Some(only), None) | (None, Some(only)) => value + only,
            (Some(before), Some(next)) => {
                let (low, high) = (self.0[after - 1].0, self.0[after].0);
                let part = (value - low) / (high - low).max(1e-9);
                value + before + (next - before) * part
            }
        }
    }
}

/// An icon at a size, line weight and look, as kept in the atlas.
type PlaceKey = (Icon, usize, u32, Look);

/// How an icon's lines are drawn for the screen and ink it is shown with.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Look {
    Phone,
    Desktop,
    DesktopHeavy,
}

impl Look {
    /// How much wider its curves and slanted lines are than its straight ones.
    fn slanted(self) -> f64 {
        match self {
            Look::Phone => SLANTED,
            Look::Desktop | Look::DesktopHeavy => 0.0,
        }
    }
}

/// The width of an icon's lines in pixels.
fn line_width(pixels: usize, stroke: f64, look: Look) -> f64 {
    let scale = pixels as f64 / GRID;
    if look == Look::Phone {
        return (stroke * scale + 0.1).floor().max(1.0);
    }
    if look == Look::DesktopHeavy {
        // A little heavier, not to whole or half pixels: the straight lines get a solid pixel
        // and a faint one beside it, about as heavy as the curves around them.
        return ((stroke * scale * 1.1 * 20.0).round() / 20.0).max(1.0);
    }
    // Whole pixels, a part of a pixel only blurs the line: the nearest, rather thinner at a
    // half. Always rounding down left a big icon (at 150% and more) with the one-pixel lines
    // of a small one, thin beside its text.
    (stroke * scale + 0.3).floor().max(1.0)
}

/// How much of each pixel the lines cover, 0 to 255, row by row.
fn picture(lines: &[Vec<Point>], pixels: usize, width: f64, slanted: f64) -> Vec<u8> {
    let scale = pixels as f64 / GRID;
    let full = pixels + PAD * 2;
    let place = |value: f64| value * scale + PAD as f64;
    let mut lines: Vec<Vec<Point>> = lines
        .iter()
        .map(|line| line.iter().map(|(x, y)| (place(*x), place(*y))).collect())
        .collect();
    let straight = |across: fn(&Point) -> f64, along: fn(&Point) -> f64| {
        let pieces = lines.iter().flat_map(|line| line.windows(2));
        let long = pieces.filter(|piece| {
            (across(&piece[0]) - across(&piece[1])).abs() < 0.01
                && (along(&piece[0]) - along(&piece[1])).abs() > 2.0
        });
        long.map(|piece| across(&piece[0])).collect::<Vec<f64>>()
    };
    let fit_x = Fit::new(straight(|point| point.0, |point| point.1), width);
    let fit_y = Fit::new(straight(|point| point.1, |point| point.0), width);
    for point in lines.iter_mut().flatten() {
        *point = (fit_x.apply(point.0), fit_y.apply(point.1));
    }
    // Each piece only touches the pixels around it: a pixel further than half the line
    // and half a pixel away stays empty. Going over every pixel for every piece took
    // seconds on a phone's dense screen for the hundred icons of the tools menu.
    let mut near = vec![f64::NEG_INFINITY; full * full];
    let reach = width * 0.5 + slanted + 1.0;
    let span = |low: f64, high: f64| {
        let from = (low - reach).floor().max(0.0) as usize;
        let to = ((high + reach).ceil().max(0.0) as usize).min(full);
        from..to
    };
    for line in &lines {
        let pieces: Vec<(Point, Point)> = match line.as_slice() {
            [only] => vec![(*only, *only)],
            line => line.windows(2).map(|piece| (piece[0], piece[1])).collect(),
        };
        for (a, b) in pieces {
            for row in span(a.1.min(b.1), a.1.max(b.1)) {
                for column in span(a.0.min(b.0), a.0.max(b.0)) {
                    let pixel = (column as f64 + 0.5, row as f64 + 0.5);
                    let slot = &mut near[row * full + column];
                    *slot = slot.max(depth(a, b, pixel, width, slanted));
                }
            }
        }
    }
    near.into_iter()
        .map(|near| ((near + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8)
        .collect()
}

/// How far inside the drawn piece from `a` to `b` a point lies; below zero outside it.
fn depth(a: Point, b: Point, at: Point, width: f64, slanted: f64) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let part = if length > 0.0 {
        (((at.0 - a.0) * dx + (at.1 - a.1) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let level = dx.abs() < 0.01 || dy.abs() < 0.01;
    let width = if level { width } else { width + slanted };
    width * 0.5 - (a.0 + dx * part - at.0).hypot(a.1 + dy * part - at.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_lines_fill_whole_pixels() {
        // 14 px at a scale of 1.25.
        let picture = picture(
            &lines(Icon::Minimize.shapes()),
            18,
            line_width(18, 2.0, Look::Desktop),
            Look::Desktop.slanted(),
        );
        let middle = |row: usize| picture[row * 22 + 11];
        let ink = (0..22).map(middle).filter(|ink| *ink > 0);
        assert_eq!(ink.collect::<Vec<u8>>(), [255]);
    }

    /// Every pixel against every piece, as the icons were first drawn.
    fn picture_by_every_pixel(
        lines: &[Vec<Point>],
        pixels: usize,
        width: f64,
        slanted: f64,
    ) -> Vec<u8> {
        let scale = pixels as f64 / GRID;
        let full = pixels + PAD * 2;
        let place = |value: f64| value * scale + PAD as f64;
        let mut lines: Vec<Vec<Point>> = lines
            .iter()
            .map(|line| line.iter().map(|(x, y)| (place(*x), place(*y))).collect())
            .collect();
        let straight = |across: fn(&Point) -> f64, along: fn(&Point) -> f64| {
            let pieces = lines.iter().flat_map(|line| line.windows(2));
            let long = pieces.filter(|piece| {
                (across(&piece[0]) - across(&piece[1])).abs() < 0.01
                    && (along(&piece[0]) - along(&piece[1])).abs() > 2.0
            });
            long.map(|piece| across(&piece[0])).collect::<Vec<f64>>()
        };
        let fit_x = Fit::new(straight(|point| point.0, |point| point.1), width);
        let fit_y = Fit::new(straight(|point| point.1, |point| point.0), width);
        for point in lines.iter_mut().flatten() {
            *point = (fit_x.apply(point.0), fit_y.apply(point.1));
        }
        let mut result = Vec::new();
        for row in 0..full {
            for column in 0..full {
                let pixel = (column as f64 + 0.5, row as f64 + 0.5);
                let near = lines.iter().map(|line| match line.as_slice() {
                    [only] => depth(*only, *only, pixel, width, slanted),
                    line => line
                        .windows(2)
                        .map(|piece| depth(piece[0], piece[1], pixel, width, slanted))
                        .fold(f64::NEG_INFINITY, f64::max),
                });
                let near = near.fold(f64::NEG_INFINITY, f64::max);
                result.push(((near + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
        result
    }

    #[test]
    fn drawing_near_each_piece_gives_the_same_picture() {
        for icon in [
            Icon::Settings,
            Icon::Moon,
            Icon::Binance,
            Icon::ToolFibSpiral,
            Icon::ToolGannFan,
            Icon::ToolElliottImpulse,
            Icon::ToolPitchfork,
            Icon::Close,
        ] {
            let lines = lines(icon.shapes());
            for (pixels, stroke) in [(14, 1.7), (21, 2.0), (51, 1.5), (64, 1.2)] {
                for look in [Look::Phone, Look::Desktop, Look::DesktopHeavy] {
                    let width = line_width(pixels, stroke, look);
                    assert_eq!(
                        picture(&lines, pixels, width, look.slanted()),
                        picture_by_every_pixel(&lines, pixels, width, look.slanted()),
                        "{icon:?} {pixels} {look:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_shape_is_understood() {
        for icon in [
            Icon::Server,
            Icon::Database,
            Icon::Settings,
            Icon::Help,
            Icon::Close,
        ] {
            let lines = lines(icon.shapes());
            let shapes = icon.shapes().matches('<').count();
            assert!(lines.len() >= shapes, "{icon:?}");
            let inside = |value: f64| (0.0..=GRID).contains(&value);
            assert!(lines
                .iter()
                .flatten()
                .all(|(x, y)| inside(*x) && inside(*y)));
        }
    }
}
