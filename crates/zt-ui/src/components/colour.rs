//! Picks a colour like the old Web app: shade square, hue bar, optional opacity bar, preview +
//! hex + copy + eyedropper row, 10×8 preset palette and recent colours. Put a `ZtField` beside
//! it for typing the value.
use super::{
    eyedropper,
    paint::{Painter, Weight},
    rect, DrawBox, Icon,
};
use crate::tokens::{alpha, rgb, vec, Rgba, Theme, CLEAR, WHITE};
use makepad_widgets::*;
use std::sync::Mutex;

const SHADE: f64 = 96.0;
const HUE: f64 = 12.0;
const ALPHA: f64 = 12.0;
const TOOLS: f64 = 22.0;
const GAP: f64 = 8.0;
const SWATCH: f64 = 16.0;
const SWATCH_GAP: f64 = 3.0;
const COLS: usize = 10;
const ROWS: usize = 8;
const RECENT_LIMIT: usize = 10;
const PALETTE_HEIGHT: f64 = ROWS as f64 * SWATCH + (ROWS - 1) as f64 * SWATCH_GAP;

/// The exact 10×8 palette of the old Web app (`shared/ui/color-picker/colors.ts`).
pub const DEFAULT_PALETTE: [u32; 80] = [
    // Grayscale
    0xffffff, 0xebebeb, 0xc2c2c2, 0xa3a3a3, 0x858585, 0x666666, 0x474747, 0x292929, 0x141414,
    0x000000, // Very light
    0xffebee, 0xfce4ec, 0xf3e5f5, 0xede7f6, 0xe3f2fd, 0xe0f7fa, 0xe0f2f1, 0xe8f5e9, 0xfffde7,
    0xfff3e0, // Light
    0xffcdd2, 0xf8bbd0, 0xe1bee7, 0xd1c4e9, 0xbbdefb, 0xb2ebf2, 0xb2dfdb, 0xc8e6c9, 0xfff9c4,
    0xffe0b2, // Soft
    0xef9a9a, 0xf48fb1, 0xce93d8, 0xb39ddb, 0x90caf9, 0x80deea, 0x80cbc4, 0xa5d6a7, 0xfff59d,
    0xffcc80, // Medium
    0xef5350, 0xec407a, 0xab47bc, 0x7e57c2, 0x42a5f5, 0x26c6da, 0x26a69a, 0x66bb6a, 0xffee58,
    0xffa726, // Primary trading colors
    0xf23645, 0xe91e63, 0x9c27b0, 0x673ab7, 0x2962ff, 0x00bcd4, 0x089981, 0x4caf50, 0xfdd835,
    0xff9800, // Dark
    0xc62828, 0xad1457, 0x6a1b9a, 0x4527a0, 0x1565c0, 0x00838f, 0x00695c, 0x2e7d32, 0xf9a825,
    0xef6c00, // Very dark
    0x880e0e, 0x880e4f, 0x4a148c, 0x311b92, 0x0d47a1, 0x006064, 0x004d40, 0x1b5e20, 0x827717,
    0xe65100,
];

/// Base height without opacity bar (includes recent row space).
pub const PICKER_HEIGHT: f64 =
    SHADE + GAP + HUE + GAP + TOOLS + GAP + PALETTE_HEIGHT + GAP + SWATCH + 4.0;

static RECENT: Mutex<Vec<u32>> = Mutex::new(Vec::new());

pub fn recent_colours() -> Vec<u32> {
    RECENT
        .lock()
        .map_or_else(|_| Vec::new(), |list| list.clone())
}

pub fn remember_colour(colour: u32) {
    let rgb = colour & 0xff_ffff;
    if let Ok(mut list) = RECENT.lock() {
        list.retain(|&one| one != rgb);
        list.insert(0, rgb);
        list.truncate(RECENT_LIMIT);
    }
}

pub fn clear_recent_colours() {
    if let Ok(mut list) = RECENT.lock() {
        list.clear();
    }
}

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.ZtColourPickerBase = #(ZtColourPicker::register_widget(vm))
    mod.widgets.ZtColourPicker = set_type_default() do mod.widgets.ZtColourPickerBase{
        width: Fill
        height: #(PICKER_HEIGHT)
        // `color` is the pure hue; white comes in from the left, black from below.
        draw_shade +: {
            pixel: fn() {
                let light = 1.0 - self.pos.y
                let s = self.pos.x
                return vec4(
                    (1.0 + (self.color.x - 1.0) * s) * light,
                    (1.0 + (self.color.y - 1.0) * s) * light,
                    (1.0 + (self.color.z - 1.0) * s) * light,
                    1.0
                )
            }
        }
        draw_hue +: {
            pixel: fn() {
                let h = self.pos.x
                let r = clamp(abs(fract(h + 1.0) * 6.0 - 3.0) - 1.0, 0.0, 1.0)
                let g = clamp(abs(fract(h + 0.6666667) * 6.0 - 3.0) - 1.0, 0.0, 1.0)
                let b = clamp(abs(fract(h + 0.3333333) * 6.0 - 3.0) - 1.0, 0.0, 1.0)
                return vec4(r, g, b, 1.0)
            }
        }
        draw_alpha +: {
            pixel: fn() {
                let cell_x = floor(self.pos.x * 36.0)
                let cell_y = floor(self.pos.y * 2.0)
                let checker = mix(0.28, 0.50, mod(cell_x + cell_y, 2.0))
                let bg = vec3(checker, checker, checker)
                let a = self.pos.x
                return vec4(mix(bg, self.color.xyz, a), 1.0)
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub enum ZtColourAction {
    Changed(u32),
    ChangedRgba(u32, u8),
    #[default]
    None,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Shade,
    Hue,
    Alpha,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtColourPicker {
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
    draw_shade: DrawColor,
    #[live]
    draw_hue: DrawColor,
    #[live]
    draw_alpha: DrawColor,
    #[live]
    paint: Painter,
    #[live(false)]
    show_opacity: bool,
    /// Hue, saturation and brightness, each 0 to 1. Kept apart from the colour, so grey and
    /// black do not forget the hue.
    #[rust]
    hsv: [f64; 3],
    #[rust(255)]
    opacity: u8,
    #[rust]
    part: Option<Part>,
    #[rust]
    copied: bool,
    /// The swatch or button under the pointer, lit up.
    #[rust]
    hovered: Option<Rect>,
}

fn hsv_to_rgb([hue, saturation, value]: [f64; 3]) -> u32 {
    [1.0, 2.0 / 3.0, 1.0 / 3.0].iter().fold(0, |colour, shift| {
        let pure = (((hue + shift).fract() * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0);
        let channel = (1.0 + (pure - 1.0) * saturation) * value;
        colour << 8 | (channel * 255.0).round() as u32
    })
}

fn rgb_to_hsv(colour: u32, old_hue: f64) -> [f64; 3] {
    let [r, g, b] = [16, 8, 0].map(|shift| f64::from(colour >> shift & 255) / 255.0);
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let span = high - low;
    if span <= 0.0 {
        return [old_hue, 0.0, high];
    }
    let hue = if high == r {
        (g - b) / span
    } else if high == g {
        (b - r) / span + 2.0
    } else {
        (r - g) / span + 4.0
    };
    [(hue / 6.0).rem_euclid(1.0), span / high, high]
}

fn contrast_ink(colour: u32) -> Rgba {
    let channel = |shift: u32| {
        let n = f64::from((colour >> shift) & 255) / 255.0;
        if n <= 0.04045 {
            n / 12.92
        } else {
            ((n + 0.055) / 1.055).powf(2.4)
        }
    };
    let lum = 0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0);
    if lum > 0.179 {
        rgb(0x000000)
    } else {
        WHITE
    }
}

impl ZtColourPicker {
    fn alpha_y(&self, at: Rect) -> f64 {
        at.pos.y + SHADE + GAP + HUE + GAP
    }

    fn tools_y(&self, at: Rect) -> f64 {
        let base = at.pos.y + SHADE + GAP + HUE + GAP;
        if self.show_opacity {
            base + ALPHA + GAP
        } else {
            base
        }
    }

    fn palette_y(&self, at: Rect) -> f64 {
        self.tools_y(at) + TOOLS + GAP
    }

    fn recent_y(&self, at: Rect) -> f64 {
        self.palette_y(at) + PALETTE_HEIGHT + GAP
    }

    fn swatch_cell(at: Rect, top: f64, col: usize, row: usize) -> Rect {
        let max_w = (at.size.x - SWATCH_GAP * (COLS - 1) as f64) / COLS as f64;
        let side = max_w.clamp(8.0, SWATCH);
        let total_w = side * COLS as f64 + SWATCH_GAP * (COLS - 1) as f64;
        let start_x = at.pos.x + ((at.size.x - total_w) * 0.5).max(0.0);
        let x = start_x + (side + SWATCH_GAP) * col as f64;
        let y = top + (SWATCH + SWATCH_GAP) * row as f64;
        rect(x, y, side, side)
    }

    fn copy_button(&self, at: Rect) -> Rect {
        let y = self.tools_y(at);
        let right = at.pos.x + at.size.x;
        let offset = if eyedropper::is_supported() {
            46.0
        } else {
            22.0
        };
        rect(right - offset, y, 22.0, TOOLS)
    }

    fn eyedropper_button(&self, at: Rect) -> Option<Rect> {
        eyedropper::is_supported().then_some(rect(
            at.pos.x + at.size.x - 22.0,
            self.tools_y(at),
            22.0,
            TOOLS,
        ))
    }

    fn clear_recent_button(&self, at: Rect) -> Rect {
        rect(
            at.pos.x + at.size.x - SWATCH,
            self.recent_y(at),
            SWATCH,
            SWATCH,
        )
    }

    fn follow(&mut self, cx: &mut Cx, finger: Vec2d) {
        let at = self.draw_area.area().rect(cx);
        let x = ((finger.x - at.pos.x) / at.size.x).clamp(0.0, 1.0);
        match self.part {
            Some(Part::Shade) => {
                self.hsv[1] = x;
                self.hsv[2] = 1.0 - ((finger.y - at.pos.y) / SHADE).clamp(0.0, 1.0);
            }
            // The right end would be red again.
            Some(Part::Hue) => self.hsv[0] = x.min(0.999),
            Some(Part::Alpha) => {
                self.opacity = (x * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            None => return,
        }
        self.copied = false;
        self.report(cx, hsv_to_rgb(self.hsv));
    }

    fn report(&mut self, cx: &mut Cx, colour: u32) {
        cx.widget_action(self.uid, ZtColourAction::Changed(colour));
        cx.widget_action(self.uid, ZtColourAction::ChangedRgba(colour, self.opacity));
        self.redraw(cx);
    }

    fn pick_preset(&mut self, cx: &mut Cx, colour: u32) {
        self.hsv = rgb_to_hsv(colour, self.hsv[0]);
        self.copied = false;
        remember_colour(colour);
        self.report(cx, colour);
    }
}

impl ZtColourPicker {
    /// What lies under `point`: a part that drags (`None` rect) or a swatch or button.
    fn target(&self, at: Rect, point: Vec2d) -> Option<(Option<Rect>, MouseCursor)> {
        if !at.contains(point) {
            return None;
        }
        let y = point.y - at.pos.y;
        if y <= SHADE {
            return Some((None, MouseCursor::Crosshair));
        }
        if y <= SHADE + GAP + HUE + GAP * 0.5 {
            return Some((None, MouseCursor::Hand));
        }
        if self.show_opacity {
            let ay = self.alpha_y(at);
            if point.y >= ay - 2.0 && point.y <= ay + ALPHA + 2.0 {
                return Some((None, MouseCursor::Hand));
            }
        }
        let mut buttons = vec![self.copy_button(at)];
        buttons.extend(self.eyedropper_button(at));
        let py = self.palette_y(at);
        buttons.extend(
            (0..DEFAULT_PALETTE.len())
                .map(|index| Self::swatch_cell(at, py, index % COLS, index / COLS)),
        );
        let recent = recent_colours();
        if !recent.is_empty() {
            buttons.push(self.clear_recent_button(at));
            let ry = self.recent_y(at);
            let slots = (COLS - 1).min(recent.len());
            buttons.extend((0..slots).map(|index| Self::swatch_cell(at, ry, index, 0)));
        }
        buttons
            .into_iter()
            .find(|one| one.contains(point))
            .map(|one| (Some(one), MouseCursor::Hand))
    }
}

impl Widget for ZtColourPicker {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope<'_, '_>) {
        if let Some(sampled) = eyedropper::take_result(self.uid) {
            self.pick_preset(cx, sampled);
        }
        if let Event::Signal = event {
            if eyedropper::is_picking(self.uid) {
                self.redraw(cx);
            }
        }
        match event.hits(cx, self.draw_area.area()) {
            Hit::FingerDown(press) if press.is_primary_hit() => {
                let at = self.draw_area.area().rect(cx);
                let y = press.abs.y - at.pos.y;
                if y <= SHADE {
                    self.part = Some(Part::Shade);
                    self.follow(cx, press.abs);
                    return;
                }
                if y <= SHADE + GAP + HUE + GAP * 0.5 {
                    self.part = Some(Part::Hue);
                    self.follow(cx, press.abs);
                    return;
                }
                if self.show_opacity {
                    let ay = self.alpha_y(at);
                    if press.abs.y >= ay - 2.0 && press.abs.y <= ay + ALPHA + 2.0 {
                        self.part = Some(Part::Alpha);
                        self.follow(cx, press.abs);
                        return;
                    }
                }
                self.part = None;
                if let Some(btn) = self.eyedropper_button(at) {
                    if btn.contains(press.abs) {
                        eyedropper::start(cx, self.uid);
                        self.redraw(cx);
                        return;
                    }
                }
                if self.copy_button(at).contains(press.abs) {
                    let hex = format!("#{:06X}", hsv_to_rgb(self.hsv));
                    cx.copy_to_clipboard(&hex);
                    self.copied = true;
                    self.redraw(cx);
                    return;
                }
                let py = self.palette_y(at);
                for (index, &colour) in DEFAULT_PALETTE.iter().enumerate() {
                    let cell = Self::swatch_cell(at, py, index % COLS, index / COLS);
                    if cell.contains(press.abs) {
                        self.pick_preset(cx, colour);
                        return;
                    }
                }
                let recent = recent_colours();
                if !recent.is_empty() {
                    if self.clear_recent_button(at).contains(press.abs) {
                        clear_recent_colours();
                        self.redraw(cx);
                        return;
                    }
                    let ry = self.recent_y(at);
                    let max_slots = (COLS - 1).min(recent.len());
                    for (index, &colour) in recent.iter().take(max_slots).enumerate() {
                        let cell = Self::swatch_cell(at, ry, index, 0);
                        if cell.contains(press.abs) {
                            self.pick_preset(cx, colour);
                            return;
                        }
                    }
                }
            }
            Hit::FingerMove(press) => self.follow(cx, press.abs),
            Hit::FingerUp(_) => {
                if self.part.take().is_some() {
                    remember_colour(hsv_to_rgb(self.hsv));
                    self.redraw(cx);
                }
            }
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                let at = self.draw_area.area().rect(cx);
                let (lit, cursor) = self
                    .target(at, hover.abs)
                    .unwrap_or((None, MouseCursor::Default));
                cx.set_cursor(cursor);
                if lit != self.hovered {
                    self.hovered = lit;
                    self.redraw(cx);
                }
            }
            Hit::FingerHoverOut(_) if self.hovered.is_some() => {
                self.hovered = None;
                self.redraw(cx);
            }
            _ => {}
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        _scope: &mut Scope<'_, '_>,
        mut walk: Walk,
    ) -> DrawStep {
        let extra = if self.show_opacity { ALPHA + GAP } else { 0.0 };
        walk.height = Size::Fixed(PICKER_HEIGHT + extra);
        let look = Theme::current(cx).palette();
        let at = cx.walk_turtle(walk);
        self.draw_area.draw_abs(cx, at);
        let [hue, saturation, value] = self.hsv;
        let current = hsv_to_rgb(self.hsv);
        self.draw_shade.color = vec(rgb(hsv_to_rgb([hue, 1.0, 1.0])));
        self.draw_shade
            .draw_abs(cx, rect(at.pos.x, at.pos.y, at.size.x, SHADE));
        let bar = rect(at.pos.x, at.pos.y + SHADE + GAP, at.size.x, HUE);
        self.draw_hue.draw_abs(cx, bar);
        if self.show_opacity {
            let ay = self.alpha_y(at);
            self.draw_alpha.color = vec(rgb(current));
            self.draw_alpha
                .draw_abs(cx, rect(at.pos.x, ay, at.size.x, ALPHA));
        }
        self.paint.layer(cx);
        // Shade crosshair thumb
        let x = at.pos.x + at.size.x * saturation;
        let y = at.pos.y + SHADE * (1.0 - value);
        for (size, colour) in [(13.0, [0.0, 0.0, 0.0, 0.6]), (11.0, WHITE)] {
            let ring = rect(x - size * 0.5, y - size * 0.5, size, size);
            self.paint.outlined(cx, ring, CLEAR, size * 0.5, colour);
        }
        // Hue thumb
        let mark = rect(
            at.pos.x + (at.size.x - 5.0) * hue,
            bar.pos.y - 2.0,
            5.0,
            HUE + 4.0,
        );
        self.paint.outlined(cx, mark, WHITE, 2.0, look.border);
        // Opacity thumb
        if self.show_opacity {
            let ratio = f64::from(self.opacity) / 255.0;
            let amark = rect(
                at.pos.x + (at.size.x - 5.0) * ratio,
                self.alpha_y(at) - 2.0,
                5.0,
                ALPHA + 4.0,
            );
            self.paint.outlined(cx, amark, WHITE, 2.0, look.border);
        }
        // Tools row: preview swatch + hex readout + copy + eyedropper
        let ty = self.tools_y(at);
        let preview = rect(at.pos.x, ty + 2.0, 18.0, 18.0);
        // While picking from the screen: the colour a click would take.
        let current = eyedropper::hovering(self.uid).unwrap_or(current);
        let swatch_rgba = alpha(rgb(current), f32::from(self.opacity) / 255.0);
        self.paint
            .outlined(cx, preview, swatch_rgba, 4.0, look.border);
        let readout = if self.show_opacity {
            let pct = (f64::from(self.opacity) * 100.0 / 255.0).round() as u32;
            format!("#{current:06X}  {pct}%")
        } else {
            format!("#{current:06X}")
        };
        let label_box = rect(at.pos.x + 24.0, ty, at.size.x - 74.0, TOOLS);
        self.paint.text(
            cx,
            &readout,
            label_box,
            0.0,
            (11.0, Weight::Medium, look.foreground),
        );
        let copy_box = self.copy_button(at);
        let copy_icon = if self.copied { Icon::Check } else { Icon::Copy };
        let copy_tint = if self.copied { look.accent } else { look.muted };
        self.paint.icon(
            cx,
            copy_icon,
            rect(copy_box.pos.x + 4.0, copy_box.pos.y + 4.0, 14.0, 14.0),
            1.7,
            copy_tint,
        );
        if let Some(eye_box) = self.eyedropper_button(at) {
            let picking = eyedropper::is_picking(self.uid);
            if picking {
                self.paint
                    .outlined(cx, eye_box, look.accent_tint, 4.0, look.accent);
            }
            let eye_tint = if picking { look.accent } else { look.muted };
            self.paint.icon(
                cx,
                Icon::Pipette,
                rect(eye_box.pos.x + 4.0, eye_box.pos.y + 4.0, 14.0, 14.0),
                1.7,
                eye_tint,
            );
        }
        // 10×8 preset palette
        let py = self.palette_y(at);
        for (index, colour) in DEFAULT_PALETTE.into_iter().enumerate() {
            let place = Self::swatch_cell(at, py, index % COLS, index / COLS);
            self.paint
                .outlined(cx, place, rgb(colour), 3.0, look.border);
            if colour == current {
                let mark = rect(
                    place.pos.x + (place.size.x - 10.0) * 0.5,
                    place.pos.y + (place.size.y - 10.0) * 0.5,
                    10.0,
                    10.0,
                );
                self.paint
                    .icon(cx, Icon::Check, mark, 2.2, contrast_ink(colour));
            }
        }
        // Recent colours row + clear button
        let recent = recent_colours();
        if !recent.is_empty() {
            let ry = self.recent_y(at);
            let max_slots = (COLS - 1).min(recent.len());
            for (index, colour) in recent.into_iter().take(max_slots).enumerate() {
                let place = Self::swatch_cell(at, ry, index, 0);
                self.paint
                    .outlined(cx, place, rgb(colour), 3.0, look.border);
                if colour == current {
                    let mark = rect(
                        place.pos.x + (place.size.x - 10.0) * 0.5,
                        place.pos.y + (place.size.y - 10.0) * 0.5,
                        10.0,
                        10.0,
                    );
                    self.paint
                        .icon(cx, Icon::Check, mark, 2.2, contrast_ink(colour));
                }
            }
            let trash = self.clear_recent_button(at);
            self.paint.icon(
                cx,
                Icon::Trash,
                rect(trash.pos.x + 2.0, trash.pos.y + 2.0, 12.0, 12.0),
                1.7,
                look.muted,
            );
        }
        if let Some(lit) = self.hovered {
            // A ring on a swatch, a light ground on a button.
            let grow = 1.0;
            let ring = rect(
                lit.pos.x - grow,
                lit.pos.y - grow,
                lit.size.x + grow * 2.0,
                lit.size.y + grow * 2.0,
            );
            self.paint.outlined(cx, ring, CLEAR, 4.0, look.accent);
        }
        DrawStep::done()
    }
}

impl ZtColourPickerRef {
    pub fn show(&self, cx: &mut Cx, colour: u32) {
        if let Some(mut picker) = self.borrow_mut() {
            let rgb = colour & 0xff_ffff;
            if hsv_to_rgb(picker.hsv) != rgb {
                picker.hsv = rgb_to_hsv(rgb, picker.hsv[0]);
            }
            picker.redraw(cx);
        }
    }

    pub fn show_rgba(&self, cx: &mut Cx, colour: u32, opacity: u8) {
        if let Some(mut picker) = self.borrow_mut() {
            let rgb = colour & 0xff_ffff;
            if hsv_to_rgb(picker.hsv) != rgb {
                picker.hsv = rgb_to_hsv(rgb, picker.hsv[0]);
            }
            picker.opacity = opacity;
            picker.show_opacity = true;
            picker.redraw(cx);
        }
    }

    pub fn changed(&self, actions: &Actions) -> Option<u32> {
        actions
            .filter_widget_actions_cast::<ZtColourAction>(self.widget_uid())
            .filter_map(|action| match action {
                ZtColourAction::Changed(colour) => Some(colour),
                ZtColourAction::ChangedRgba(_, _) | ZtColourAction::None => None,
            })
            .last()
    }

    pub fn changed_rgba(&self, actions: &Actions) -> Option<(u32, u8)> {
        actions
            .filter_widget_actions_cast::<ZtColourAction>(self.widget_uid())
            .filter_map(|action| match action {
                ZtColourAction::ChangedRgba(colour, alpha) => Some((colour, alpha)),
                ZtColourAction::Changed(_) | ZtColourAction::None => None,
            })
            .last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_survives_the_picker() {
        for colour in DEFAULT_PALETTE
            .into_iter()
            .chain([0x123456, 0xfedcba, 0x010203])
        {
            assert_eq!(hsv_to_rgb(rgb_to_hsv(colour, 0.3)), colour, "{colour:06x}");
        }
        assert_eq!(rgb_to_hsv(0x808080, 0.3)[0], 0.3);
    }

    #[test]
    fn recent_colours_deduplicate_cap_and_clear() {
        clear_recent_colours();
        for index in 0..15u32 {
            remember_colour(0x100000 + index);
        }
        let list = recent_colours();
        assert_eq!(list.len(), RECENT_LIMIT);
        assert_eq!(list[0], 0x10000e);
        remember_colour(0x100008);
        let list = recent_colours();
        assert_eq!(list.len(), RECENT_LIMIT);
        assert_eq!(list[0], 0x100008);
        clear_recent_colours();
        assert!(recent_colours().is_empty());
    }

    #[test]
    fn contrast_ink_picks_black_on_white_and_white_on_black() {
        assert_eq!(contrast_ink(0xffffff), rgb(0x000000));
        assert_eq!(contrast_ink(0x000000), WHITE);
    }
}
