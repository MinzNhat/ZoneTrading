//! Round and bent shapes, arrows that mark a place, and labels on a card.
use super::{
    faded,
    geometry::{bow, pt, Pt, Zone},
    options::Options,
    shape::{Align, Builder, Grip, Label, Pen, TimeKey, WHITE},
    shapes::broken,
    Colour, Dash,
};
use std::f64::consts::TAU;

const BOTH: [TimeKey; 2] = [TimeKey::First, TimeKey::Second];
const DARK: Colour = [0.075, 0.09, 0.133, 1.0];
const INSET: f64 = 4.0;

fn around(points: &[Pt]) -> Option<Zone> {
    let (first, rest) = points.split_first()?;
    let mut zone = Zone::around(*first, *first);
    for one in rest {
        zone.left = zone.left.min(one.x);
        zone.right = zone.right.max(one.x);
        zone.top = zone.top.min(one.y);
        zone.bottom = zone.bottom.max(one.y);
    }
    Some(zone)
}

fn own_words(b: &Builder<'_, '_>) -> Option<String> {
    let text = b.drawing.word("text")?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// A person's own words; `colour` unless they have one.
fn write(b: &mut Builder<'_, '_>, text: &str, at: Pt, align: (Align, Align), colour: Colour) {
    let colour = b.drawing.colour("textColor").unwrap_or(colour);
    b.label(Label {
        text,
        at,
        align,
        size: b.drawing.within("fontSize", 8.0, 6.0, 72.0),
        bold: b.drawing.flag("bold", false),
        colour: faded(colour, b.drawing.opacity()),
        card: None,
    });
}

/// The words inside a shape.
fn words(b: &mut Builder<'_, '_>, options: &Options, points: &[Pt]) {
    let (Some(text), Some(zone)) = (own_words(b), around(points)) else {
        return;
    };
    let side = Align::of(Some(options.word("textHAlign")), Align::Middle);
    let above = Align::of(Some(options.word("textVAlign")), Align::Middle);
    let size = b.drawing.within("fontSize", 8.0, 6.0, 72.0);
    let room = zone.width() - INSET * 2.0;
    let text = match options.flag("wrap") && room > 0.0 {
        true => broken(b, &text, size, room).join("\n"),
        false => text,
    };
    let inner = zone.grown(-INSET);
    let at = pt(
        inner.left + inner.width() * side.part(),
        inner.top + inner.height() * above.part(),
    );
    write(b, &text, at, (side, above), b.drawing.ink());
}

pub fn circle(b: &mut Builder<'_, '_>) -> Option<()> {
    let (centre, edge) = b.ends()?;
    let options = Options::of(b.drawing);
    let radius = centre.to(edge);
    let round = bow(centre, (radius, radius), (0.0, TAU));
    if options.flag("background") {
        let ground = b.filling(0.14);
        b.strip(&[centre], &round, ground);
        b.covers(centre, round.clone());
    }
    let pen = b.pen(0.5);
    b.trace(&round, pen, true);
    words(b, &options, &round);
    b.knobs(&BOTH);
    Some(())
}

pub fn turned_rectangle(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let long = from.to(to);
    b.knobs(&BOTH);
    if long < 1.0 {
        return Some(());
    }
    let normal = pt((from.y - to.y) / long, (to.x - from.x) / long);
    let third = b.anchor(TimeKey::Third).unwrap_or(to);
    let wide = (third.x - from.x) * normal.x + (third.y - from.y) * normal.y;
    let across = |at: Pt, part: f64| at.moved(normal.x * wide * part, normal.y * wide * part);
    let reach = (options.flag("extendLeft"), options.flag("extendRight"));
    let [start, end] = b.plane.lengthened(from, to, reach);
    let corners = [start, end, across(end, 1.0), across(start, 1.0)];
    if options.flag("background") {
        let ground = b.filling(0.14);
        b.fill(&corners, ground, true);
    }
    let pen = b.pen(0.5);
    b.outline(&corners, pen, true);
    if let Some(pen) = options.switched("middleLine") {
        b.trace(&[across(start, 0.5), across(end, 0.5)], pen, true);
    }
    words(b, &options, &[from, to, across(to, 1.0), across(from, 1.0)]);
    let grip = Grip::Point(Some(TimeKey::Third), Some(TimeKey::Third.price()));
    b.knob(grip, across(from.middle(to), 1.0));
    Some(())
}

/// The part of a circle from one point over another to the last.
fn arc_through(from: Pt, over: Pt, to: Pt) -> Option<Vec<Pt>> {
    let (a, b, c) = (from, to, over);
    let det = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
    if det.abs() < 1e-3 {
        return None;
    }
    let square = |one: Pt| one.x * one.x + one.y * one.y;
    let centre = pt(
        (square(a) * (b.y - c.y) + square(b) * (c.y - a.y) + square(c) * (a.y - b.y)) / det,
        (square(a) * (c.x - b.x) + square(b) * (a.x - c.x) + square(c) * (b.x - a.x)) / det,
    );
    let radius = a.to(centre);
    let angle = |one: Pt| (one.y - centre.y).atan2(one.x - centre.x);
    let start = angle(a);
    let turn = |one: Pt| (angle(one) - start).rem_euclid(TAU);
    let whole = match turn(over) < turn(to) {
        true => turn(to),
        false => turn(to) - TAU,
    };
    Some(bow(centre, (radius, radius), (start, start + whole)))
}

pub fn arc(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let over = b.anchor(TimeKey::Third).unwrap_or(from.middle(to));
    let points = arc_through(from, over, to);
    let bent = points.is_some();
    let points = points.unwrap_or_else(|| vec![from, to]);
    if bent && options.flag("background") {
        let ground = b.filling(0.1);
        b.strip(&[from.middle(to)], &points, ground);
        b.covers(from, points.clone());
    }
    let pen = b.pen(0.5);
    b.trace(&points, pen, true);
    words(b, &options, &points);
    b.knobs(&TimeKey::ALL);
    Some(())
}

pub fn curve(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let pull = b.anchor(TimeKey::Third).unwrap_or(from.middle(to));
    let points: Vec<Pt> = (0..=48)
        .map(|at| {
            let after = f64::from(at) / 48.0;
            let before = 1.0 - after;
            let mix = |one: f64, middle: f64, other: f64| {
                before * before * one + 2.0 * before * after * middle + after * after * other
            };
            pt(mix(from.x, pull.x, to.x), mix(from.y, pull.y, to.y))
        })
        .collect();
    if options.flag("background") {
        let ground = b.filling(0.14);
        b.strip(&[from.middle(to)], &points, ground);
        b.covers(from, points.clone());
    }
    let pen = b.pen(0.5);
    b.trace(&points, pen, true);
    let (first, last) = match from.x <= to.x {
        true => ("leftEnd", "rightEnd"),
        false => ("rightEnd", "leftEnd"),
    };
    let size = (pen.width * 4.0).max(8.0);
    if options.word(first) == "arrow" {
        b.arrow(points[2], from, size, pen.colour);
    }
    if options.word(last) == "arrow" {
        b.arrow(points[46], to, size, pen.colour);
    }
    if options.flag("controlLines") {
        let thin = Pen {
            colour: faded(pen.colour, 0.35),
            width: 1.0,
            dash: Dash::Dotted,
        };
        b.trace(&[from, pull, to], thin, true);
    }
    words(b, &options, &points);
    b.knobs(&TimeKey::ALL);
    Some(())
}

pub fn marker(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let long = from.to(to);
    b.knobs(&BOTH);
    if long < 2.0 {
        return Some(());
    }
    let way = pt((to.x - from.x) / long, (to.y - from.y) / long);
    let head = (long * 0.45).min(22.0);
    let neck = to.moved(-way.x * head, -way.y * head);
    let beside = |at: Pt, by: f64| at.moved(-way.y * by, way.x * by);
    let ground = b.filling(1.0);
    b.solid(
        &[
            beside(from, 4.0),
            beside(neck, 4.0),
            beside(neck, 11.0),
            to,
            beside(neck, -11.0),
            beside(neck, -4.0),
            beside(from, -4.0),
        ],
        ground,
        true,
    );
    if let Some(text) = own_words(b) {
        let at_head = options.word("textPosition") == "head";
        let (at, away) = if at_head { (to, 8.0) } else { (from, -8.0) };
        let side = match (way.x > 0.0) == at_head {
            true => Align::Start,
            false => Align::End,
        };
        let at = at.moved(way.x * away, way.y * away);
        write(b, &text, at, (side, Align::Middle), b.drawing.ink());
    }
    Some(())
}

fn scale(options: &Options) -> f64 {
    match options.word("size") {
        "small" => 0.7,
        "large" => 1.5,
        _ => 1.0,
    }
}

pub fn mark(b: &mut Builder<'_, '_>, up: bool) -> Option<()> {
    let tip = b.anchor(TimeKey::First)?;
    let options = Options::of(b.drawing);
    let scale = scale(&options);
    let down = if up { 1.0 } else { -1.0 };
    let at = |x: f64, y: f64| tip.moved(x * scale, y * scale * down);
    let ground = b.filling(1.0);
    b.solid(
        &[
            tip,
            at(9.0, 10.0),
            at(4.0, 10.0),
            at(4.0, 22.0),
            at(-4.0, 22.0),
            at(-4.0, 10.0),
            at(-9.0, 10.0),
        ],
        ground,
        true,
    );
    if let Some(text) = own_words(b) {
        let at_head = options.word("textPosition") == "head";
        let y = if at_head { -4.0 } else { 26.0 * scale };
        let above = if up == at_head {
            Align::End
        } else {
            Align::Start
        };
        let at = tip.moved(0.0, y * down);
        write(b, &text, at, (Align::Middle, above), b.drawing.ink());
    }
    b.knobs(&BOTH[..1]);
    Some(())
}

pub fn flag(b: &mut Builder<'_, '_>) -> Option<()> {
    let foot = b.anchor(TimeKey::First)?;
    let scale = scale(&Options::of(b.drawing));
    let top = foot.moved(0.0, -26.0 * scale);
    let ground = b.filling(1.0);
    let end = top.moved(16.0 * scale, 4.0 * scale);
    b.solid(&[top, end, top.moved(0.0, 10.0 * scale)], ground, true);
    let pen = Pen {
        dash: Dash::Solid,
        ..b.pen(0.5)
    };
    b.trace(&[foot, top], pen, true);
    b.knobs(&BOTH[..1]);
    Some(())
}

/// The most code points a sticker's picture keeps.
const STICKER_MOST_CHARS: usize = 16;

/// A picture centred on its point, as large and as turned as it was left. Chosen, it shows
/// its frame with four corners that make it larger or smaller and a knob above that turns it.
pub fn sticker(b: &mut Builder<'_, '_>) -> Option<()> {
    let at = b.anchor(TimeKey::First)?;
    let emoji = b.drawing.word("sticker").filter(|one| !one.is_empty())?;
    // One picture: the longest emoji (a family, a flag) is a few code points. A drawing
    // edited by hand or sent from elsewhere never lays out a whole text at icon size.
    let emoji: String = emoji.chars().take(STICKER_MOST_CHARS).collect();
    let emoji = emoji.as_str();
    let side = sticker_side(b.drawing);
    let angle = b.drawing.number("angle").unwrap_or(0.0);
    let turn = |x: f64, y: f64| {
        let (c, s) = (angle.cos(), angle.sin());
        at.moved(x * c - y * s, x * s + y * c)
    };
    let label = Label {
        text: emoji,
        at,
        align: (Align::Middle, Align::Middle),
        size: side * STICKER_FONT,
        bold: false,
        colour: WHITE,
        card: None,
    };
    b.label_rotated(label, at, angle, None);
    let half = side * 0.5;
    let corners = [
        turn(-half, -half),
        turn(half, -half),
        turn(half, half),
        turn(-half, half),
    ];
    b.covers(at, corners.to_vec());
    if b.looks.chosen {
        let pen = Pen {
            colour: [0.53, 0.55, 0.6, 0.9],
            width: 1.0,
            dash: Dash::Dashed,
        };
        b.outline(&corners, pen, true);
        let above = turn(0.0, -half - STICKER_TURN);
        b.trace(&[turn(0.0, -half), above], pen, false);
        b.knob(Grip::Turn, above);
    }
    for corner in corners {
        b.knob(Grip::Scale, corner);
    }
    b.moves(Grip::Body);
    Some(())
}

/// How far above its frame the knob that turns a sticker sits.
const STICKER_TURN: f64 = 18.0;
/// The emoji's font size for a frame of one pixel: its glyph nearly fills the frame.
const STICKER_FONT: f64 = 0.78;

/// The side of a sticker's frame in pixels: its size in the settings, times how much its corners
/// made it larger or smaller.
pub fn sticker_side(drawing: &super::Drawing) -> f64 {
    let side = sticker_base(drawing) * drawing.number("stickerScale").unwrap_or(1.0);
    side.clamp(STICKER_LEAST, STICKER_MOST)
}

/// The side of a sticker of this size in the settings, before its corners were dragged.
pub fn sticker_base(drawing: &super::Drawing) -> f64 {
    let word = match drawing.word("size") {
        Some("small") => 0.7,
        Some("large") => 1.5,
        _ => 1.0,
    };
    34.0 * word
}

/// The smallest and the largest frame of a sticker.
pub const STICKER_LEAST: f64 = 12.0;
pub const STICKER_MOST: f64 = 480.0;

/// The look of a label: its ground and its words.
struct Plate {
    ground: Colour,
    words: Colour,
}

impl Plate {
    /// `ground` for a label without a colour of its own: that of the drawing.
    fn of(b: &Builder<'_, '_>, ground: Option<Colour>, words: Colour) -> Self {
        let own = b.drawing.colour("fillColor").or(ground);
        Self {
            ground: faded(own.unwrap_or(b.drawing.ink()), b.strength(1.0)),
            words: b.drawing.colour("textColor").unwrap_or(words),
        }
    }

    /// A card with words; it breaks them where the options say so.
    fn write(&self, b: &mut Builder<'_, '_>, text: &str, at: Pt, align: (Align, Align)) -> Zone {
        let options = Options::of(b.drawing);
        let size = b.drawing.within("fontSize", 8.0, 6.0, 72.0);
        let text = match options.flag("wrap") {
            true => {
                let most = options.number("wrapWidth", 40.0, 1_000.0);
                broken(b, text, size, most).join("\n")
            }
            false => text.to_string(),
        };
        let zone = b.label(Label {
            text: &text,
            at,
            align,
            size,
            bold: b.drawing.flag("bold", false),
            colour: faded(self.words, b.drawing.opacity()),
            card: Some(self.ground),
        });
        if let Some(border) = options.switched("border") {
            let width = options.number("borderWidth", 0.5, 6.0);
            b.card(zone, 3.0, [0.0; 4], (border.colour, width));
        }
        zone
    }
}

pub fn callout(b: &mut Builder<'_, '_>) -> Option<()> {
    let (tip, at) = b.ends()?;
    let plate = Plate::of(b, None, WHITE);
    let text = own_words(b).unwrap_or_else(|| "Callout".to_string());
    b.solid(
        &[tip, at.moved(0.0, -6.0), at.moved(0.0, 6.0)],
        plate.ground,
        true,
    );
    plate.write(b, &text, at, (Align::Start, Align::Middle));
    b.knobs(&BOTH);
    Some(())
}

pub fn comment(b: &mut Builder<'_, '_>) -> Option<()> {
    let tip = b.anchor(TimeKey::First)?;
    let plate = Plate::of(b, Some(WHITE), DARK);
    let text = own_words(b).unwrap_or_else(|| "Comment".to_string());
    let at = tip.moved(10.0, -14.0);
    b.solid(&[tip, at.moved(10.0, 0.0), at], plate.ground, true);
    let align = (Align::Start, Align::End);
    plate.write(b, &text, at.moved(-4.0, 0.0), align);
    b.knobs(&BOTH[..1]);
    Some(())
}

pub fn price_label(b: &mut Builder<'_, '_>) -> Option<()> {
    let tip = b.anchor(TimeKey::First)?;
    let plate = Plate::of(b, None, WHITE);
    let price = b.plane.price_text(b.drawing.number("price")?);
    let text = match (own_words(b), Options::of(b.drawing).flag("showPrice")) {
        (Some(own), true) => format!("{own} {price}"),
        (Some(own), false) => own,
        (None, _) => price,
    };
    let at = tip.moved(6.0, -10.0);
    b.solid(
        &[tip, at.moved(4.0, 0.0), at.moved(-2.0, 0.0)],
        plate.ground,
        true,
    );
    let align = (Align::Start, Align::End);
    plate.write(b, &text, at.moved(-4.0, 0.0), align);
    b.knobs(&BOTH[..1]);
    Some(())
}

pub fn signpost(b: &mut Builder<'_, '_>) -> Option<()> {
    let foot = b.anchor(TimeKey::First)?;
    let options = Options::of(b.drawing);
    let mut top = foot.moved(0.0, -42.0);
    let pen = Pen {
        width: 1.0,
        dash: Dash::Solid,
        ..b.pen(0.5)
    };
    b.trace(&[foot, top], pen, true);
    let align = (Align::Middle, Align::End);
    let sign = options.word("emojiChar").trim();
    if options.flag("emoji") && !sign.is_empty() {
        let size = (b.drawing.within("fontSize", 8.0, 6.0, 72.0) * 1.8).round();
        b.caption(sign, top, align, size, WHITE);
        top.y -= size * 1.35 + 2.0;
    }
    let text = own_words(b).unwrap_or_else(|| "Signpost".to_string());
    if options.flag("plate") {
        Plate::of(b, None, WHITE).write(b, &text, top, align);
    } else {
        write(b, &text, top, align, b.drawing.ink());
    }
    b.knobs(&BOTH[..1]);
    Some(())
}

/// The candles between two points once more, beginning at the third one.
pub fn bars(b: &mut Builder<'_, '_>) -> Option<()> {
    /// No more of them than that.
    const MOST: usize = 300;
    let (from, to) = b.ends()?;
    let options = Options::of(b.drawing);
    let plane = b.plane;
    let (first, second) = (b.drawing.number("time")?, b.drawing.number("time2")?);
    let range = plane.between(first.min(second), first.max(second));
    let mut candles = plane.candles[range].to_vec();
    candles.truncate(MOST);
    let mirrored = options.flag("mirrored");
    if mirrored {
        candles.reverse();
    }
    let pen = b.pen(0.5);
    let light = Pen {
        colour: faded(pen.colour, 0.45),
        width: 1.0,
        dash: Dash::Dashed,
    };
    b.trace(&[from, to], light, true);
    b.knobs(&TimeKey::ALL);
    let target = b.anchor(TimeKey::Third).unwrap_or(to);
    let Some(base) = candles.first().map(|one| plane.y_of(one.close)) else {
        return Some(());
    };
    let space = plane.view.x_of(1.0) - plane.view.x_of(0.0);
    let half = (space * 0.35).max(0.5);
    let flipped = options.flag("flipped");
    let y_of = |price: f64| {
        let y = plane.y_of(price);
        let y = if flipped { 2.0 * base - y } else { y };
        y + target.y - base
    };
    let x_of = |at: usize| target.x + space * at as f64;
    let mode = options.word("mode");
    if let Some(price) = mode.strip_prefix("line-") {
        let points = candles.iter().enumerate();
        let points: Vec<Pt> = points
            .map(|(at, one)| pt(x_of(at), y_of(super::pitchforks::source(one, price))))
            .collect();
        b.trace(&points, pen, true);
        return Some(());
    }
    let ground = b.filling(0.35);
    for (at, one) in candles.iter().enumerate() {
        let x = x_of(at);
        let (open, close) = (y_of(one.open), y_of(one.close));
        let whole = [pt(x, y_of(one.high)), pt(x, y_of(one.low))];
        match mode {
            "hl-bars" => b.trace(&whole, pen, true),
            "oc-bars" => b.trace(&[pt(x, open), pt(x, close)], pen, true),
            _ => {
                let thin = Pen {
                    colour: faded(pen.colour, 0.8),
                    width: 1.0,
                    ..pen
                };
                b.trace(&whole, thin, true);
                let body = Zone::around(pt(x - half, open), pt(x + half, close));
                // Backwards in time its open is where it ends.
                let rising = if mirrored {
                    open <= close
                } else {
                    close <= open
                };
                let strength = if rising { 0.6 } else { 1.0 };
                let colour = faded(ground, strength);
                let body = Zone {
                    bottom: body.bottom.max(body.top + 1.0),
                    ..body
                };
                b.band(body, (colour, colour), false);
                b.area(body);
            }
        }
    }
    Some(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn an_arc_goes_over_its_third_point() {
        let points = arc_through(pt(-1.0, 0.0), pt(0.0, 1.0), pt(1.0, 0.0)).unwrap();
        assert!(points.iter().any(|one| one.to(pt(0.0, 1.0)) < 0.05));
        assert!(points.iter().all(|one| one.y > -1e-9));
        let points = arc_through(pt(-1.0, 0.0), pt(0.0, -1.0), pt(1.0, 0.0)).unwrap();
        assert!(points.iter().all(|one| one.y < 1e-9));
        assert!(arc_through(pt(0.0, 0.0), pt(1.0, 1.0), pt(2.0, 2.0)).is_none());
    }
}
