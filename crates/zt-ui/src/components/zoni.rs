//! Zoni, the guides' own mascot from the old Web app: a small bullish candle with a wick
//! (no third-party character or artwork). Its mood follows the step of the guide.
use super::Painter;
use makepad_widgets::*;
use std::f64::consts::TAU;

const BODY: &str = "#22c55e";
const SHADE: &str = "#15803d";
const INK: &str = "#0f2a1a";
const CHEEK: &str = "#fb7185";
const SIZE: f64 = 80.0;

script_mod! {
    use mod.prelude.widgets_internal.*

    mod.widgets.ZtZoniBase = #(ZtZoni::register_widget(vm))
    mod.widgets.ZtZoni = set_type_default() do mod.widgets.ZtZoniBase{
        width: 84
        height: 84
    }
}

/// How Zoni, the app's mascot, looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    /// Waves.
    #[default]
    Wave,
    /// Points.
    Point,
    /// Looks focused.
    Focused,
    /// Thinks.
    Thinking,
    /// Is excited.
    Excited,
    /// Winks.
    Wink,
    /// Is proud.
    Proud,
    /// Is curious.
    Curious,
    /// Celebrates.
    Celebrate,
}

fn line(path: &str, colour: &str, width: f64) -> String {
    format!(
        "<path d='{path}' fill='none' stroke='{colour}' stroke-width='{width}' \
         stroke-linecap='round'/>"
    )
}

fn circle(x: f64, y: f64, r: f64, colour: &str) -> String {
    format!("<circle cx='{x}' cy='{y}' r='{r}' fill='{colour}'/>")
}

fn open_eye(x: f64, y: f64, r: f64) -> String {
    circle(x, y, r, INK) + &circle(x + 1.1, y - 1.2, 1.1, "#ffffff")
}

/// The left eye is at 32, the right one at 48.
fn eye(mood: Mood, x: f64) -> String {
    let (left, right) = (x - 3.5, x + 3.5);
    let smile = line(&format!("M{left} 37 Q{x} 32 {right} 37"), INK, 2.2);
    match mood {
        Mood::Wave | Mood::Proud => smile,
        Mood::Wink if x > 40.0 => smile,
        Mood::Excited | Mood::Celebrate => format!(
            "<path d='M{x} 31.5 L{} 34.7 L{} 36 L{} 37.3 L{x} 40.5 L{} 37.3 L{} 36 L{} 34.7 Z' \
             fill='{INK}'/>",
            x + 1.3,
            x + 4.5,
            x + 1.3,
            x - 1.3,
            x - 4.5,
            x - 1.3,
        ),
        Mood::Focused => {
            let (left, right) = (x - 4.0, x + 4.0);
            circle(x, 37.0, 3.0, INK)
                + &line(&format!("M{left} 34.5 L{right} 34.5"), BODY, 3.0)
                + &line(&format!("M{left} 34 L{right} 35"), INK, 1.6)
        }
        Mood::Curious => open_eye(x, 36.0, 4.2),
        // Looking up and aside while it thinks.
        Mood::Thinking => open_eye(x + 0.5, 34.0, 3.4),
        Mood::Point | Mood::Wink => open_eye(x, 36.0, 3.4),
    }
}

fn mouth(mood: Mood) -> String {
    match mood {
        Mood::Excited | Mood::Celebrate => {
            format!("<path d='M33 44 Q40 54 47 44 Z' fill='{INK}'/>")
        }
        Mood::Curious => format!("<ellipse cx='40' cy='47' rx='2.6' ry='3.2' fill='{INK}'/>"),
        Mood::Thinking => line("M36 46 Q41 49 45 45.5", INK, 2.2),
        Mood::Focused => line("M35 46.5 L45 46.5", INK, 2.2),
        _ => line("M34 45 Q40 51 46 45", INK, 2.2),
    }
}

/// Little arms: raised, pointing or resting by the body.
fn arms(mood: Mood, swing: f64) -> String {
    let arm = |path: &str| line(path, SHADE, 4.0);
    let raised = "M59 40 Q67 33 68 24";
    let left = match mood {
        Mood::Excited | Mood::Celebrate => arm("M21 40 Q13 33 12 24"),
        _ => arm("M21 44 Q14 48 13 54"),
    };
    let right = match mood {
        Mood::Wave => format!(
            "<g transform='rotate({:.2} 59 40)'>{}</g>",
            -18.0 * swing,
            arm(raised)
        ),
        Mood::Point | Mood::Focused => arm("M59 42 L71 38"),
        Mood::Excited | Mood::Celebrate => arm(raised),
        Mood::Thinking => arm("M59 46 Q60 52 50 50"),
        _ => arm("M59 44 Q66 48 67 54"),
    };
    left + &right
}

fn extras(mood: Mood) -> String {
    match mood {
        Mood::Thinking => line(
            "M61 8 Q61 4 65 4 Q69 4 69 8 Q69 11 65 12.5 L65 14 M65 18.4 L65 18.6",
            BODY,
            2.4,
        ),
        Mood::Curious => line("M65 4 L65 13 M65 17.8 L65 18", BODY, 2.6),
        Mood::Celebrate => format!(
            "<path d='M8 11 L12 9.6 L13.4 13.6 L9.4 15 Z' fill='#facc15'/>\
             <path d='M66 9 L70 8 L71 12 L67 13 Z' fill='#60a5fa'/>{}{}",
            circle(72.0, 30.0, 2.0, CHEEK),
            circle(6.0, 30.0, 2.0, "#a78bfa"),
        ),
        Mood::Proud => "<path d='M64 12 L65.4 15.6 L69 17 L65.4 18.4 L64 22 L62.6 18.4 L59 17 \
             L62.6 15.6 Z' fill='#facc15'/>"
            .into(),
        _ => String::new(),
    }
}

/// The whole figure `time` seconds into its movement.
fn figure(mood: Mood, time: f64) -> String {
    // From 0 to 1 and back once every so many seconds.
    let swing = |seconds: f64| 0.5 - 0.5 * (time / seconds * TAU).cos();
    let (lift, lean) = match mood {
        Mood::Excited | Mood::Celebrate => (-5.0 * swing(0.9), 0.0),
        _ => (-2.0 * swing(2.4), -2.0 * swing(2.4)),
    };
    let cheek = |x: f64| {
        format!("<ellipse cx='{x}' cy='43' rx='3.2' ry='2' fill='{CHEEK}' fill-opacity='0.55'/>")
    };
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 80 80' width='80' height='80'>\
         <g transform='translate(0 {lift:.2}) rotate({lean:.2} 40 70)'>{wick}{arms}\
         <rect x='20' y='16' width='40' height='48' rx='13' fill='{BODY}' stroke='{SHADE}' \
         stroke-width='2'/>\
         <rect x='25' y='20' width='8' height='14' rx='4' fill='#ffffff' fill-opacity='0.28'/>\
         {left}{right}{cheek_left}{cheek_right}{mouth}</g>{extras}</svg>",
        wick = line("M40 4 L40 16 M40 64 L40 76", SHADE, 3.0),
        arms = arms(mood, swing(1.2)),
        left = eye(mood, 32.0),
        right = eye(mood, 48.0),
        cheek_left = cheek(27.0),
        cheek_right = cheek(53.0),
        mouth = mouth(mood),
        extras = extras(mood),
    )
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtZoni {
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
    mood: Mood,
    #[rust]
    time: f64,
}

impl Widget for ZtZoni {
    fn handle_event(&mut self, _cx: &mut Cx, _event: &Event, _scope: &mut Scope<'_, '_>) {}

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        _scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        let place = cx.walk_turtle(walk);
        let svg = figure(self.mood, self.time);
        self.paint.picture(cx, &svg, dvec2(SIZE, SIZE), place);
        DrawStep::done()
    }
}

impl ZtZoniRef {
    /// How it looks, and how many seconds it has been moving.
    pub fn show(&self, mood: Mood, time: f64) {
        if let Some(mut zoni) = self.borrow_mut() {
            zoni.mood = mood;
            zoni.time = time;
        }
    }
}
