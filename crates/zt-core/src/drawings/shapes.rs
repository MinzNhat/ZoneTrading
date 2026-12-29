//! Boxes, paths with their patterns, and words on the chart.
use super::{
    faded,
    geometry::{pt, Pt, Zone},
    shape::{Align, Builder, Grip, Label, Pen, PriceKey, TimeKey, WHITE},
    tools::Pattern,
    Dash,
};

fn corners(zone: Zone) -> [Pt; 4] {
    [
        pt(zone.left, zone.top),
        pt(zone.right, zone.top),
        pt(zone.right, zone.bottom),
        pt(zone.left, zone.bottom),
    ]
}

fn ends(b: &Builder<'_, '_>) -> Option<(Pt, Pt)> {
    Some((b.anchor(TimeKey::First)?, b.anchor(TimeKey::Second)?))
}

/// Each corner changes both time and price; each edge midpoint changes only one axis so
/// stretching a box horizontally or vertically never drifts the other axis.
pub(super) fn corner_knobs(b: &mut Builder<'_, '_>, from: Pt, to: Pt) {
    let (first, second) = (TimeKey::First, TimeKey::Second);
    let mid = from.middle(to);
    for (time, price, at) in [
        (Some(first), Some(PriceKey::First), from),
        (Some(second), Some(PriceKey::Second), to),
        (Some(first), Some(PriceKey::Second), pt(from.x, to.y)),
        (Some(second), Some(PriceKey::First), pt(to.x, from.y)),
        // Horizontal-only edge midpoints (lock top/bottom prices).
        (Some(first), None, pt(from.x, mid.y)),
        (Some(second), None, pt(to.x, mid.y)),
        // Vertical-only edge midpoints (lock left/right times).
        (None, Some(PriceKey::First), pt(mid.x, from.y)),
        (None, Some(PriceKey::Second), pt(mid.x, to.y)),
    ] {
        b.knob(Grip::Point(time, price), at);
    }
}

/// A person's own words at the middle of a box, inside, above or below it.
fn words(b: &mut Builder<'_, '_>, zone: Zone, place: &str) {
    let raw = b.drawing.word("text").unwrap_or("").trim();
    let placeholder_full = if b.looks.placeholder.is_empty() {
        "+ Add text"
    } else {
        b.looks.placeholder
    };
    let placeholder_bare = placeholder_full
        .strip_prefix("+ ")
        .unwrap_or(placeholder_full);
    let (text, is_placeholder, caret) = if !raw.is_empty() {
        (raw, false, b.looks.editing.then_some(false))
    } else if b.looks.editing {
        (placeholder_bare, true, Some(true))
    } else if b.looks.active {
        (placeholder_full, true, None)
    } else {
        return;
    };
    let side = Align::of(b.drawing.word("textAlign"), Align::Middle);
    let x = zone.left + zone.width() * side.part();
    let pad = match side {
        Align::Start => 6.0,
        Align::Middle => 0.0,
        Align::End => -6.0,
    };
    let (y, above) = match place {
        "middle" => (zone.middle().y, Align::Middle),
        "below" => (zone.bottom + 6.0, Align::Start),
        "top" => (zone.top + 6.0, Align::Start),
        "bottom" => (zone.bottom - 6.0, Align::End),
        _ => (zone.top - 6.0, Align::End),
    };
    let base_colour = b.drawing.colour("textColor").unwrap_or(b.drawing.ink());
    let colour = if is_placeholder {
        faded(base_colour, 0.55)
    } else {
        base_colour
    };
    let at = pt(x + pad, y);
    let label_zone = b.label_rotated(
        Label {
            text,
            at,
            align: (side, above),
            size: b.drawing.within("fontSize", 12.0, 6.0, 72.0),
            bold: b.drawing.flag("bold", false),
            colour,
            card: None,
        },
        at,
        0.0,
        caret,
    );
    b.mark_text_zone(label_zone, at, 0.0);
}

pub fn rectangle(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = ends(b)?;
    let own = Zone::around(from, to);
    let reach = b.drawing.reach();
    let mut zone = own;
    if let Some(bars) = reach.ahead {
        zone.right = b.plane.ahead(bars).max(own.left + 1.0);
    } else if reach.right {
        zone.right = b.width().max(own.right);
    }
    if reach.left {
        zone.left = own.left.min(0.0);
    }
    let setting = |key: &str| format!("rectangleSettings/{key}");
    if b.drawing.flag(&setting("showFill"), true) {
        let first = b.filling(0.14);
        let gradient = b.drawing.word(&setting("fillStyle")) == Some("gradient");
        let other = b.drawing.colour(&setting("fillColor2")).unwrap_or(WHITE);
        let last = if gradient {
            faded(other, f64::from(first[3]))
        } else {
            first
        };
        b.band(zone, (first, last), false);
    }
    b.area(zone);
    let pen = b.pen(0.5);
    if b.drawing.flag(&setting("showBorder"), true) {
        b.outline(&corners(zone), pen, true);
    }
    if b.drawing.flag(&setting("showCenterLine"), false) {
        let colour = b.drawing.colour(&setting("centerLineColor"));
        let middle = Pen {
            colour: colour.unwrap_or(pen.colour),
            width: b
                .drawing
                .within(&setting("centerLineWidth"), 0.5, 0.1, 10.0),
            dash: Dash::of(b.drawing.word(&setting("centerLineStyle"))).unwrap_or(Dash::Dashed),
        };
        let y = zone.middle().y;
        b.trace(&[pt(zone.left, y), pt(zone.right, y)], middle, false);
    }
    let place = match b.drawing.word(&setting("textPlacement")) {
        Some("above") => "above",
        Some("below") => "below",
        _ => match b.drawing.word(&setting("textVertical")) {
            Some("top") => "top",
            Some("bottom") => "bottom",
            _ => "middle",
        },
    };
    words(b, zone, place);
    // Reaching the newest candle, its right knobs go with the edge that is drawn.
    let (mut from, mut to) = (from, to);
    if reach.ahead.is_some() {
        match from.x >= to.x {
            true => from.x = zone.right,
            false => to.x = zone.right,
        }
    }
    corner_knobs(b, from, to);
    tag_both(b);
    Some(())
}

fn tag_both(b: &mut Builder<'_, '_>) {
    if b.looks.chosen {
        for key in ["price", "price2"] {
            if let Some(price) = b.drawing.number(key) {
                b.tag(price, b.drawing.ink());
            }
        }
    }
}

pub fn ellipse(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = ends(b)?;
    let zone = Zone::around(from, to);
    let middle = zone.middle();
    let round: Vec<Pt> = (0..72)
        .map(|at| {
            let angle = std::f64::consts::TAU * f64::from(at) / 72.0;
            middle.moved(
                zone.width() * 0.5 * angle.cos(),
                zone.height() * 0.5 * angle.sin(),
            )
        })
        .collect();
    if b.option("showBackground", true) {
        let colour = b.filling(0.14);
        b.fill(&round, colour, false);
    }
    b.area(zone);
    let pen = b.pen(0.5);
    if b.option("border", true) {
        b.outline(&round, pen, true);
    }
    if let Some(line) = b.option_pen("middleLine") {
        let left = match b.option("extendLeft", false) {
            true => 0.0,
            false => zone.left,
        };
        let right = match b.option("extendRight", false) {
            true => b.width(),
            false => zone.right,
        };
        b.trace(&[pt(left, middle.y), pt(right, middle.y)], line, false);
    }
    words(b, zone, text_place(b));
    corner_knobs(b, from, to);
    tag_both(b);
    Some(())
}

fn text_place(b: &Builder<'_, '_>) -> &'static str {
    match b.drawing.word("textPosition") {
        Some("middle") => "middle",
        Some("below") => "below",
        _ => "above",
    }
}

pub fn triangle(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = ends(b)?;
    let zone = Zone::around(from, to);
    let points = [pt(zone.middle().x, from.y), to, pt(from.x, to.y)];
    if b.option("showBackground", true) {
        let colour = b.filling(0.14);
        b.fill(&points, colour, false);
    }
    b.area(zone);
    if b.option("border", true) {
        b.outline(&points, b.pen(0.5), true);
    }
    words(b, zone, text_place(b));
    corner_knobs(b, from, to);
    tag_both(b);
    Some(())
}

/// A line through points held down by hand, rounded between them.
fn smooth(points: &[Pt]) -> Vec<Pt> {
    let mut line = vec![points[0]];
    let mut from = points[0];
    for pair in points[1..].windows(2) {
        let (through, to) = (pair[0], pair[0].middle(pair[1]));
        // Two pieces are enough: the points lie close to each other.
        line.push(from.middle(through).middle(through.middle(to)));
        line.push(to);
        from = to;
    }
    line.extend(points.last());
    line
}

pub fn path(b: &mut Builder<'_, '_>) -> Option<()> {
    let created = b.drawing.word("createdTf");
    let points: Option<Vec<Pt>> = super::shape::path_of(b.drawing)
        .iter()
        .map(|one| Some(pt(b.plane.place_of(one, created)?, b.plane.y_of(one.price))))
        .collect();
    let points = points.filter(|all| all.len() > 1)?;
    let kind = b.drawing.word("pathKind");
    if matches!(kind, Some("brush" | "highlighter")) {
        let marker = kind == Some("highlighter");
        let mut pen = b.pen(if marker { 14.0 } else { 0.5 });
        if marker {
            pen.dash = Dash::Solid;
            if b.drawing.number("opacity").is_none() {
                pen.colour = faded(b.drawing.ink(), 0.35);
            }
        }
        b.trace(&smooth(&points), pen, true);
        // Its points are too many to change one by one.
        let grip = Grip::Body;
        b.knob(grip, points[0]);
        b.knob(grip, points[points.len() - 1]);
        return Some(());
    }
    let pattern = Pattern::of(b.drawing);
    let pen = b.pen(0.5);
    let polyline = kind == Some("polyline");
    let (closed, filled) = match pattern {
        Some(_) => (false, false),
        None => (b.option("closePath", polyline), b.option("fill", polyline)),
    };
    if filled && points.len() > 2 {
        let colour = b.filling(0.15);
        b.fill(&points, colour, true);
    }
    if let Some(pattern) = pattern {
        let colour = b.filling(0.14);
        for corners in pattern.fills() {
            if let Some(corners) = corners
                .map(|at| points.get(at).copied())
                .into_iter()
                .collect::<Option<Vec<_>>>()
            {
                b.fill(&corners, colour, true);
            }
        }
        let thin = Pen {
            colour: faded(pen.colour, 0.7),
            width: 1.0,
            dash: Dash::Dashed,
        };
        for (from, to) in pattern.connectors() {
            if let (Some(from), Some(to)) = (points.get(*from), points.get(*to)) {
                b.trace(&[*from, *to], thin, false);
            }
        }
        if pattern.has_neckline() && b.drawing.flag("showNeckline", true) && points.len() > 4 {
            neckline(b, &points, pen);
        }
    }
    if closed {
        b.outline(&points, pen, true);
    } else {
        b.trace(&points, pen, true);
    }
    let (first, last) = (points[0], points[points.len() - 1]);
    let head = (pen.width * 4.0).max(12.0);
    if !closed && b.drawing.flag("arrowEnd", false) {
        b.arrow(points[points.len() - 2], last, head, pen.colour);
    }
    if !closed && b.drawing.flag("arrowStart", false) {
        b.arrow(points[1], first, head, pen.colour);
    }
    let shown = b.drawing.flag("showPatternLabels", true) && b.drawing.flag("showWaveLabels", true);
    match pattern.filter(|_| shown) {
        Some(pattern) => pattern_labels(b, &points, pattern),
        None => {
            let around = points
                .iter()
                .fold(Zone::around(first, first), |zone, at| Zone {
                    left: zone.left.min(at.x),
                    top: zone.top.min(at.y),
                    right: zone.right.max(at.x),
                    bottom: zone.bottom.max(at.y),
                });
            words(b, around, text_place(b));
        }
    }
    for (index, at) in points.iter().enumerate() {
        b.knob(Grip::Path(index), *at);
    }
    Some(())
}

/// Through the two low points between the shoulders, from the first point to the last.
fn neckline(b: &mut Builder<'_, '_>, points: &[Pt], pen: Pen) {
    let (left, right) = (points[2], points[4]);
    let way = right.x - left.x;
    let line = if way.abs() < 0.001 {
        [left, right]
    } else {
        let slope = (right.y - left.y) / way;
        let at = |x: f64| pt(x, left.y + (x - left.x) * slope);
        [at(points[0].x), at(points[points.len() - 1].x)]
    };
    let dash = Dash::Dashed;
    b.trace(&line, Pen { dash, ..pen }, true);
}

fn pattern_labels(b: &mut Builder<'_, '_>, points: &[Pt], pattern: Pattern) {
    let colour = b.drawing.colour("textColor").unwrap_or(b.drawing.ink());
    let size = b.drawing.within("fontSize", 12.0, 6.0, 72.0);
    for (index, (at, text)) in points.iter().zip(pattern.labels()).enumerate() {
        let before = points[index.saturating_sub(1)];
        let after = points[(index + 1).min(points.len() - 1)];
        let above = match b.drawing.word("textPosition") {
            Some("above") => true,
            Some("below") => false,
            _ => at.y <= (before.y + after.y) * 0.5,
        };
        let (away, align) = if above {
            (-8.0, Align::End)
        } else {
            (8.0, Align::Start)
        };
        if !text.is_empty() {
            b.label(Label {
                text,
                at: at.moved(0.0, away),
                align: (Align::Middle, align),
                size,
                bold: b.drawing.flag("bold", false),
                colour,
                card: None,
            });
        }
    }
}

/// Lines no longer than asked for, broken between words.
pub fn broken(b: &mut Builder<'_, '_>, text: &str, size: f64, most: f64) -> Vec<String> {
    let bold = b.drawing.flag("bold", false);
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let next = match line.is_empty() {
                true => word.to_string(),
                false => format!("{line} {word}"),
            };
            if !line.is_empty() && (b.measure)(&next, size, bold) > most {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = next;
            }
        }
        lines.push(line);
    }
    lines
}

fn wrapped(b: &mut Builder<'_, '_>, text: &str, size: f64) -> Vec<String> {
    let most = b
        .drawing
        .within("toolOptions/maxWidth", 200.0, 20.0, 2_000.0);
    match b.option("wordWrap", false) {
        true => broken(b, text, size, most),
        false => text.split('\n').map(str::to_string).collect(),
    }
}

pub fn text(b: &mut Builder<'_, '_>) -> Option<()> {
    let at = b.anchor(TimeKey::First)?;
    let size = b.drawing.within("fontSize", 14.0, 6.0, 96.0);
    let bold = b.drawing.flag("bold", false);
    let raw_words = b.drawing.word("text").unwrap_or("");
    let is_empty = raw_words.is_empty();
    let placeholder_bare =
        b.looks
            .placeholder
            .strip_prefix("+ ")
            .unwrap_or(if b.looks.placeholder.is_empty() {
                "Add text"
            } else {
                b.looks.placeholder
            });
    let words = if is_empty {
        if b.looks.editing {
            placeholder_bare.to_string()
        } else {
            "Text".to_string()
        }
    } else {
        raw_words.to_string()
    };
    let lines = wrapped(b, &words, size);
    let pad = b.drawing.within("noteSettings/padding", 4.0, 0.0, 60.0);
    let widths: Vec<f64> = lines
        .iter()
        .map(|one| (b.measure)(one, size, bold))
        .collect();
    let widest = widths.iter().copied().fold(size * 0.5, f64::max);
    let line = size * 1.3;
    // Older ones are centred on their point.
    let side = Align::of(b.option_word("horizontalAnchor"), Align::Middle);
    let above = Align::of(b.option_word("verticalAlign"), Align::Middle);
    let (width, height) = (widest + pad * 2.0, lines.len() as f64 * line + pad * 2.0);
    let zone = Zone::sized(
        at.x - width * side.part(),
        at.y - height * above.part(),
        width,
        height,
    );
    let ink = b.drawing.ink();
    let ground = match b.drawing.flag("textBg", false) {
        true => b.drawing.colour("textBgColor").unwrap_or(faded(ink, 0.15)),
        false => [0.0; 4],
    };
    let border = match b.drawing.flag("textBorder", false) {
        true => (b.drawing.colour("textBorderColor").unwrap_or(ink), 1.0),
        false if b.looks.active => (faded(ink, 0.5), 1.0),
        false => ([0.0; 4], 0.0),
    };
    b.card(zone, 3.0, ground, border);
    let own = match side {
        Align::Middle => Align::Middle,
        _ => Align::Start,
    };
    let own = Align::of(b.drawing.word("textAlign"), own);
    let base_colour = b.drawing.colour("textColor").unwrap_or(ink);
    let colour = faded(
        base_colour,
        b.drawing.opacity()
            * if is_empty && b.looks.editing {
                0.55
            } else {
                1.0
            },
    );
    let mut first_at = pt(zone.left + pad, zone.top + pad);
    let mut last_end = first_at;
    for (index, (one, long)) in lines.iter().zip(widths).enumerate() {
        let at = pt(
            zone.left + pad + (widest - long) * own.part(),
            zone.top + pad + index as f64 * line,
        );
        if index == 0 {
            first_at = at;
        }
        last_end = pt(at.x + long + 1.0, at.y);
        b.text(one, at, size, bold, colour);
    }
    if b.looks.editing {
        let caret_pt = if is_empty {
            pt(first_at.x - 1.5, first_at.y)
        } else {
            last_end
        };
        b.caret(caret_pt, size * 1.15, base_colour, caret_pt, 0.0);
    }
    Some(())
}

/// A card on a connector; `priced` is the one that tells the price of its point.
pub fn note(b: &mut Builder<'_, '_>, priced: bool) -> Option<()> {
    let at = b.anchor(TimeKey::First)?;
    let setting = |key: &str| format!("noteSettings/{key}");
    let own = b.drawing.word("text").unwrap_or_default().to_string();
    let price = b.drawing.number("price").unwrap_or_default();
    let price = match b.drawing.number(&setting("decimalPlaces")) {
        Some(digits) => format!(
            "{:.*}",
            digits.clamp(0.0, 8.0) as usize,
            price + b.plane.offset
        ),
        None => b.plane.price_text(price),
    };
    let placeholder_full = if b.looks.placeholder.is_empty() {
        "+ Add text"
    } else {
        b.looks.placeholder
    };
    let placeholder_bare = placeholder_full
        .strip_prefix("+ ")
        .unwrap_or(placeholder_full);
    let mut is_placeholder = false;
    let words = if priced {
        match b.option_word("priceDisplay") {
            Some("always") if !own.is_empty() => format!("{own}  {price}"),
            Some("never") => own.clone(),
            _ if own.is_empty() => {
                if b.looks.editing {
                    is_placeholder = true;
                    placeholder_bare.to_string()
                } else {
                    price
                }
            }
            _ => own.clone(),
        }
    } else if own.is_empty() {
        is_placeholder = true;
        if b.looks.editing {
            placeholder_bare.to_string()
        } else if b.looks.active {
            placeholder_full.to_string()
        } else {
            "Note".to_string()
        }
    } else {
        own.clone()
    };
    let size = b.drawing.within("fontSize", 12.0, 6.0, 72.0);
    let bold = b.drawing.flag("bold", false);
    let lines = wrapped(b, &words, size);
    let padding = b.drawing.number(&setting("padding"));
    let (pad_x, pad_y) = (
        padding.unwrap_or(8.0).clamp(0.0, 60.0),
        padding.map_or(4.0, |one| (one * 0.5).clamp(0.0, 60.0)),
    );
    let line = size * 1.35;
    let widths: Vec<f64> = lines
        .iter()
        .map(|one| (b.measure)(one, size, bold))
        .collect();
    let widest = widths.iter().copied().fold(0.0, f64::max);
    let height = lines.len() as f64 * line + pad_y * 2.0;
    let left = at.x + b.drawing.number(&setting("offsetX")).unwrap_or(28.0);
    let middle = at.y + b.drawing.number(&setting("offsetY")).unwrap_or(-28.0);
    let zone = Zone::sized(left, middle - height * 0.5, widest + pad_x * 2.0, height);
    let centre = zone.middle();
    let (dx, dy) = (at.x - centre.x, at.y - centre.y);
    let sideways = dx.abs() / zone.width() > dy.abs() / zone.height();
    let end = match sideways {
        true => pt(if dx < 0.0 { zone.left } else { zone.right }, centre.y),
        false => pt(centre.x, if dy < 0.0 { zone.top } else { zone.bottom }),
    };
    let (ink, opacity) = (b.drawing.ink(), b.drawing.opacity());
    let colour = |key: &str| b.drawing.colour(&setting(key));
    let pen = Pen {
        colour: faded(colour("lineColor").unwrap_or(ink), opacity),
        width: b.drawing.within(&setting("lineWidth"), 0.5, 0.1, 10.0),
        dash: Dash::Solid,
    };
    let strength = b
        .drawing
        .within(&setting("backgroundOpacity"), opacity, 0.0, 1.0);
    let ground = faded(colour("backgroundColor").unwrap_or(ink), strength);
    let border = match b.drawing.flag(&setting("showBorder"), false) {
        true => (
            colour("borderColor").unwrap_or(ink),
            b.drawing.within(&setting("borderWidth"), 0.5, 0.5, 10.0),
        ),
        false => ([0.0; 4], 0.0),
    };
    let base_text = colour("textColor").unwrap_or(WHITE);
    let words_colour = faded(base_text, opacity * if is_placeholder { 0.6 } else { 1.0 });
    let side = Align::of(b.drawing.word(&setting("textAlign")), Align::Middle);
    if b.drawing.flag(&setting("showLine"), true) {
        b.trace(&[at, end], pen, true);
    }
    b.card(zone, 5.0, ground, border);
    b.mark_text_zone(zone, zone.middle(), 0.0);
    let mut first_at = pt(zone.left + pad_x, zone.top + pad_y);
    let mut last_end = first_at;
    for (index, (one, long)) in lines.iter().zip(widths).enumerate() {
        let at = pt(
            zone.left + pad_x + (widest - long) * side.part(),
            zone.top + pad_y + index as f64 * line + (line - size * 1.2) * 0.5,
        );
        if index == 0 {
            first_at = at;
        }
        last_end = pt(at.x + long + 1.0, at.y);
        b.text(one, at, size, bold, words_colour);
    }
    if b.looks.editing {
        let caret_pt = if own.is_empty() {
            pt(first_at.x - 1.5, first_at.y)
        } else {
            last_end
        };
        b.caret(caret_pt, size * 1.15, base_text, caret_pt, 0.0);
    }
    b.knobs(&TimeKey::ALL[..1]);
    b.knob(Grip::Card, end);
    if b.looks.chosen {
        b.tag(b.drawing.number("price")?, ink);
    }
    Some(())
}
