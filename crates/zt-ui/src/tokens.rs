//! Colours and sizes shared by every screen. Colours are the ones the current Web app renders.
use makepad_widgets::{vec4, Cx, Vec4f};
use std::sync::atomic::{AtomicU32, Ordering};

/// The chosen accent as `0x1rrggbb`, or 0 for the theme's own.
static ACCENT: AtomicU32 = AtomicU32::new(0);

/// The accents of the old app's appearance menu: name and colour.
pub const ACCENTS: [(&str, u32); 11] = [
    ("Default", 0x006fee),
    ("Sky", 0x0ea5e9),
    ("Lavender", 0xa855f7),
    ("Mint", 0x14b8a6),
    ("Netflix", 0xe50914),
    ("Uber", 0x78716c),
    ("Spotify", 0x1db954),
    ("Coinbase", 0x1652f0),
    ("Airbnb", 0xff5a5f),
    ("Discord", 0x5865f2),
    ("Rabbit", 0xf97316),
];

/// Every control takes this accent from the next frame; `None` restores the theme default.
pub fn set_accent_colour(cx: &mut Cx, colour: Option<u32>) {
    set_accent_colour_quiet(colour);
    cx.redraw_all();
}

/// The accent, without a redraw: for restoring before the first frame.
pub fn set_accent_colour_quiet(colour: Option<u32>) {
    let encoded = colour.map_or(0, |rgb| (rgb & 0xff_ffff) | 0x100_0000);
    ACCENT.store(encoded, Ordering::Relaxed);
}

/// Current custom accent colour, or `None` for the theme default.
pub fn accent_colour() -> Option<u32> {
    match ACCENT.load(Ordering::Relaxed) {
        0 => None,
        encoded => Some(encoded & 0xff_ffff),
    }
}

/// Preset name if `colour` matches one of `ACCENTS` (skipping index 0).
pub fn accent_name(colour: Option<u32>) -> Option<&'static str> {
    let hex = match colour {
        None => return Some(ACCENTS[0].0),
        Some(hex) => hex & 0xff_ffff,
    };
    ACCENTS
        .iter()
        .skip(1)
        .find(|(_, preset)| *preset == hex)
        .map(|(name, _)| *name)
}

/// Every control takes this accent from the next frame; 0 is the default.
pub fn set_accent(cx: &mut Cx, preset: usize) {
    set_accent_quiet(preset);
    cx.redraw_all();
}

/// The accent, without a redraw: for restoring before the first frame.
pub fn set_accent_quiet(preset: usize) {
    let colour = match preset {
        0 => None,
        at => ACCENTS.get(at).map(|one| one.1),
    };
    set_accent_colour_quiet(colour);
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3],
    ]
}

fn accented(mut palette: Palette, hex: u32, dark: bool) -> Palette {
    let accent = rgb(hex);
    let (white, black) = ([1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0]);
    palette.accent = accent;
    palette.accent_hover = mix(accent, if dark { white } else { black }, 0.1);
    palette.accent_text = match dark {
        true => mix(accent, white, 0.35),
        false => mix(accent, black, 0.3),
    };
    palette.accent_tint = alpha(accent, if dark { 0.15 } else { 0.12 });
    palette
}

/// Height of a control, in pixels: taller on Android for fingers.
pub const CONTROL_HEIGHT: f64 = if cfg!(target_os = "android") {
    44.0
} else {
    36.0
};
/// The top bar. Buttons already carry vertical touch margins, so 40px keeps tabs aligned everywhere.
pub const NAVBAR_HEIGHT: f64 = 40.0;
/// Below this width the bar switches to its phone layout, so tabs keep readable names.
pub const PHONE_WIDTH: f64 = 680.0;
/// Below this width the search box becomes an icon.
pub const TABLET_WIDTH: f64 = 900.0;

/// A colour: red, green, blue and alpha, 0 to 1.
pub type Rgba = [f32; 4];

/// The app's theme.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    /// Dark.
    #[default]
    Dark,
    /// Light.
    Light,
}

/// The loading screen has colours of its own.
#[derive(Clone, Copy)]
pub struct LoaderLook {
    /// Background of the loading screen.
    pub ground: Rgba,
    /// The grid's cells; the light theme leaves them open.
    pub face: Rgba,
    /// Lines between the grid's cells.
    pub line: Rgba,
    /// The part of the logo that is not filled yet.
    pub logo: Rgba,
}

/// Every colour of a theme.
#[derive(Clone, Copy)]
pub struct Palette {
    /// The chart itself.
    pub background: Rgba,
    /// Main text.
    pub foreground: Rgba,
    /// Quieter text.
    pub muted: Rgba,
    /// Lines of the chart's grid.
    pub grid: Rgba,
    /// The chart's crosshair.
    pub crosshair: Rgba,
    /// Same candle accents as the current chart themes.
    pub up: Rgba,
    /// Down candles and losses.
    pub down: Rgba,
    /// Bars and toolbars.
    pub bar: Rgba,
    /// Popovers, cards and the active tab.
    pub surface: Rgba,
    /// Filled controls.
    pub secondary: Rgba,
    /// Filled controls under the pointer.
    pub secondary_hover: Rgba,
    /// Borders.
    pub border: Rgba,
    /// Lines between parts of a list or panel.
    pub separator: Rgba,
    /// The accent.
    pub accent: Rgba,
    /// The accent under the pointer.
    pub accent_hover: Rgba,
    /// Accent text on a filled control.
    pub accent_text: Rgba,
    /// A faint accent ground for the chosen one.
    pub accent_tint: Rgba,
    /// Warnings.
    pub warning: Rgba,
    /// The window's close button.
    pub danger: Rgba,
    /// Errors and actions that take something away.
    pub error: Rgba,
}

/// A colour from `0xrrggbb`, fully opaque.
pub const fn rgb(hex: u32) -> Rgba {
    [
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
        1.0,
    ]
}

/// White.
pub const WHITE: Rgba = rgb(0xffffff);
/// Fully transparent.
pub const CLEAR: Rgba = [0.0; 4];

/// The same colour with this alpha.
pub const fn alpha(colour: Rgba, alpha: f32) -> Rgba {
    [colour[0], colour[1], colour[2], alpha]
}

/// A colour as a shader vector.
pub fn vec(colour: Rgba) -> Vec4f {
    vec4(colour[0], colour[1], colour[2], colour[3])
}

impl Theme {
    /// The theme every shared component draws with.
    pub fn current(cx: &mut Cx) -> Self {
        *cx.global::<Self>()
    }

    /// Makes this the theme every component draws with, and redraws.
    pub fn set_current(self, cx: &mut Cx) {
        *cx.global::<Self>() = self;
        cx.redraw_all();
        // Phones draw their clock and battery over the app's bar.
        cx.set_system_bar_appearance(match self {
            Self::Dark => makepad_widgets::makepad_platform::SystemBarAppearance::LightIcons,
            Self::Light => makepad_widgets::makepad_platform::SystemBarAppearance::DarkIcons,
        });
    }

    /// Colours of the loading screen.
    pub fn loader(self) -> LoaderLook {
        match self {
            Self::Dark => LoaderLook {
                ground: rgb(0x080808),
                face: rgb(0x38383f),
                line: rgb(0x080808),
                logo: rgb(0xfafafa),
            },
            Self::Light => LoaderLook {
                ground: rgb(0xffffff),
                face: alpha(rgb(0x64748b), 0.0),
                line: rgb(0x64748b),
                logo: rgb(0x27272a),
            },
        }
    }

    /// Colours of this theme, with the person's accent if they chose one.
    pub fn palette(self) -> Palette {
        let palette = self.base_palette();
        match ACCENT.load(Ordering::Relaxed) {
            0 => palette,
            hex => accented(palette, hex & 0xff_ffff, self == Self::Dark),
        }
    }

    fn base_palette(self) -> Palette {
        match self {
            Self::Dark => Palette {
                background: [0.065, 0.067, 0.075, 1.0],
                foreground: rgb(0xfcfcfc),
                muted: rgb(0x9f9fa9),
                grid: [0.12, 0.125, 0.14, 1.0],
                crosshair: [0.38, 0.40, 0.45, 1.0],
                up: [0.090, 0.722, 0.565, 1.0],
                down: [0.941, 0.412, 0.486, 1.0],
                bar: rgb(0x121214),
                surface: rgb(0x18181b),
                secondary: rgb(0x27272a),
                secondary_hover: rgb(0x303034),
                border: rgb(0x28282c),
                separator: rgb(0x212124),
                accent: rgb(0x006fee),
                accent_hover: rgb(0x1a7df0),
                accent_text: rgb(0x5a99f6),
                accent_tint: alpha(rgb(0x0072eb), 0.15),
                warning: rgb(0xf7b750),
                danger: rgb(0xc42b1c),
                error: rgb(0xdb3b3e),
            },
            // Following the old app: a white chart with a faint grid, quiet hairlines.
            Self::Light => Palette {
                background: rgb(0xffffff),
                foreground: rgb(0x18181b),
                muted: rgb(0x6b6f78),
                grid: rgb(0xf0f2f5),
                crosshair: rgb(0x9a9ca3),
                up: rgb(0x0f9d7a),
                down: rgb(0xe0485e),
                bar: rgb(0xffffff),
                surface: rgb(0xffffff),
                secondary: rgb(0xf4f4f5),
                secondary_hover: rgb(0xececee),
                border: rgb(0xe4e4e7),
                separator: rgb(0xeeeef1),
                accent: rgb(0x006fee),
                accent_hover: rgb(0x005fd0),
                accent_text: rgb(0x1954a9),
                accent_tint: alpha(rgb(0x0072eb), 0.12),
                warning: rgb(0xf5a524),
                danger: rgb(0xc42b1c),
                error: rgb(0xe5343b),
            },
        }
    }
}
