//! Lines and channels, with the numbers they show.
use super::{
    faded,
    geometry::{pt, Pt, Zone},
    read_colour,
    shape::{Align, Builder, Grip, Label, Pen, PriceKey, TimeKey, WHITE},
    Dash, Drawing,
};

const BOTH: [TimeKey; 2] = [TimeKey::First, TimeKey::Second];
const CENTRED: (Align, Align) = (Align::Middle, Align::Middle);

fn ends(b: &Builder<'_, '_>) -> Option<(Pt, Pt)> {
    Some((b.anchor(TimeKey::First)?, b.anchor(TimeKey::Second)?))
}

/// The same line with its left or right end beyond the plot.
fn extended(b: &Builder<'_, '_>, from: Pt, to: Pt, left: bool, right: bool) -> (Pt, Pt) {
    let far = |at: Pt, other: Pt| {
        let long = at.to(other);
        if long < 1e-6 {
            return at;
        }
        let part = (b.width() + b.height()) * 2.0 / long;
        at.moved((at.x - other.x) * part, (at.y - other.y) * part)
    };
    let (first, last) = if from.x <= to.x {
        (left, right)
    } else {
        (right, left)
    };
    (
        if first { far(from, to) } else { from },
        if last { far(to, from) } else { to },
    )
}

/// A span of seconds in words everyone reads.
pub fn duration(seconds: f64) -> String {
    let seconds = seconds.abs() as i64;
    let (days, hours) = (seconds / 86_400, seconds % 86_400 / 3_600);
    let minutes = seconds % 3_600 / 60;
    match (days, hours) {
        (0, 0) => format!("{minutes}m"),
        (0, _) => format!("{hours}h {minutes}m"),
        _ => format!("{days}d {hours}h"),
    }
}

/// `+100.00 (50.00%) 10000 ticks`, each part when it is wanted.
pub fn price_line(b: &Builder<'_, '_>, change: bool, percent: bool, ticks: bool) -> String {
    let price = b.drawing.number("price").unwrap_or_default();
    let moved = b.drawing.number("price2").unwrap_or(price) - price;
    let base = price + b.plane.offset;
    let part = if base == 0.0 {
        0.0
    } else {
        moved / base * 100.0
    };
    let mut parts = Vec::new();
    if change {
        let sign = if moved >= 0.0 { '+' } else { '−' };
        parts.push(format!("{sign}{}", b.plane.distance_text(moved.abs())));
    }
    if percent {
        let sign = if part >= 0.0 { "+" } else { "" };
        parts.push(match change {
            true => format!("({part:.2}%)"),
            false => format!("{sign}{part:.2}%"),
        });
    }
    if ticks {
        let count = (moved * 10f64.powi(b.plane.decimals as i32)).round();
        parts.push(format!("{count:+} ticks"));
    }
    parts.join(" ")
}

/// `20 bars, 20m`, each part when it is wanted.
pub fn time_line(b: &Builder<'_, '_>, bars: bool, span: bool) -> String {
    let time = |key| b.drawing.number(key);
    let (Some(from), Some(to)) = (time("time"), time("time2")) else {
        return String::new();
    };
    let mut parts = Vec::new();
    let index = |time| b.plane.index_of(time);
    if let (true, Some(from), Some(to)) = (bars, index(from), index(to)) {
        parts.push(format!("{} bars", (to - from).round()));
    }
    if span {
        parts.push(duration(to - from));
    }
    parts.join(", ")
}

fn angle(from: Pt, to: Pt) -> f64 {
    (from.y - to.y).atan2(to.x - from.x).to_degrees()
}

/// The numbers of a line that are switched on.
fn numbers(b: &Builder<'_, '_>, from: Pt, to: Pt, shown: [bool; 4]) -> Vec<String> {
    let [price, bars, span, turn] = shown;
    let price = price_line(
        b,
        b.option("showPriceRange", price),
        b.option("showPercentChange", price),
        b.option("showTicks", false),
    );
    let time = time_line(
        b,
        b.option("showBars", bars),
        b.option("showDateRange", span),
    );
    let mut all = vec![price, time];
    if b.option("showDistance", false) {
        all.push(format!("{} px", from.to(to).round()));
    }
    if b.option("showAngle", turn) {
        all.push(format!("{:.1}°", angle(from, to)));
    }
    all.retain(|one| !one.is_empty());
    all
}

/// Price tags at both ends, away from the line.
fn end_prices(b: &mut Builder<'_, '_>, from: Pt, to: Pt) {
    let ink = b.drawing.ink();
    for (at, other, key) in [(from, to, "price"), (to, from, "price2")] {
        let text = b
            .plane
            .price_text(b.drawing.number(key).unwrap_or_default());
        let (away, align) = if at.y > other.y {
            (10.0, Align::Start)
        } else {
            (-10.0, Align::End)
        };
        b.plate(
            &text,
            at.moved(0.0, away),
            (Align::Middle, align),
            10.0,
            ink,
        );
    }
}

fn middle_point(b: &mut Builder<'_, '_>, from: Pt, to: Pt, pen: Pen) {
    let zone = Zone::around(from.middle(to), from.middle(to)).grown(3.5);
    b.card(zone, 3.5, WHITE, (pen.colour, 1.5));
}

/// Draws a line segment `[from, to]`, splitting cleanly around a text gap when `pos_mode == "middle"`.
fn trace_line_with_text(
    b: &mut Builder<'_, '_>,
    from: Pt,
    to: Pt,
    pen: Pen,
    allow_placeholder: bool,
    default_middle: bool,
) {
    let raw_text = b.drawing.word("text").unwrap_or("").trim();
    let placeholder_full = if b.looks.placeholder.is_empty() {
        "+ Add text"
    } else {
        b.looks.placeholder
    };
    let placeholder_bare = placeholder_full
        .strip_prefix("+ ")
        .unwrap_or(placeholder_full);

    let (shown, is_placeholder, caret_at_start) = if !raw_text.is_empty() {
        (
            raw_text.to_string(),
            false,
            b.looks.editing.then_some(false),
        )
    } else if b.looks.editing {
        (placeholder_bare.to_string(), true, Some(true))
    } else if allow_placeholder && b.looks.active {
        (placeholder_full.to_string(), true, None)
    } else {
        b.trace(&[from, to], pen, true);
        return;
    };

    let (left, right) = if from.x <= to.x {
        (from, to)
    } else {
        (to, from)
    };
    let dx = right.x - left.x;
    let dy = right.y - left.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        b.trace(&[from, to], pen, true);
        return;
    }
    let ux = dx / len;
    let uy = dy / len;
    let angle = dy.atan2(dx);

    let side = Align::of(b.drawing.word("textAlign"), Align::Middle);
    let pos_mode =
        b.drawing
            .word("textPosition")
            .unwrap_or(if default_middle { "middle" } else { "above" });
    let (size, bold) = (
        b.drawing.within("fontSize", 12.0, 6.0, 72.0),
        b.drawing.flag("bold", false),
    );
    let base_colour = b.drawing.colour("textColor").unwrap_or(b.drawing.ink());
    let colour = if is_placeholder {
        faded(base_colour, 0.55)
    } else {
        base_colour
    };
    let moved = |key| b.drawing.within(key, 0.0, -500.0, 500.0);
    let ox = moved("textOffsetX");
    let oy = moved("textOffsetY");

    let text_w = shown
        .split('\n')
        .map(|one| (b.measure)(one, size, bold))
        .fold(0.0, f64::max);

    // Flush-to-edge placement for Left/Right (matching TradingView), centred for Middle.
    let center_dist = match side {
        Align::Start => (text_w * 0.5).min(len * 0.5),
        Align::Middle => len * 0.5,
        Align::End => (len - text_w * 0.5).max(len * 0.5),
    };
    let base_at = pt(left.x + ux * center_dist, left.y + uy * center_dist);

    if pos_mode == "middle" && ox.abs() < 0.5 && oy.abs() < 0.5 && len > text_w + 16.0 {
        // Split the line into two segments leaving a clean geometric gap behind the text.
        let gap_half = text_w * 0.5 + 6.0;
        let g1 = (center_dist - gap_half).max(0.0);
        let g2 = (center_dist + gap_half).min(len);
        if g1 > 2.0 {
            b.trace(&[left, pt(left.x + ux * g1, left.y + uy * g1)], pen, true);
        }
        if g2 < len - 2.0 {
            b.trace(&[pt(left.x + ux * g2, left.y + uy * g2), right], pen, true);
        }
        let zone = b.label_rotated(
            Label {
                text: &shown,
                at: base_at,
                align: (Align::Middle, Align::Middle),
                size,
                bold,
                colour,
                card: None,
            },
            base_at,
            angle,
            caret_at_start,
        );
        b.mark_text_zone(zone, base_at, angle);
    } else {
        b.trace(&[from, to], pen, true);
        let (dist, v_align) = match pos_mode {
            "middle" => (0.0, Align::Middle),
            "below" => (6.0, Align::Start),
            _ => (-6.0, Align::End),
        };
        let nx = -uy;
        let ny = ux;
        let at = pt(base_at.x + nx * dist + ox, base_at.y + ny * dist + oy);
        let zone = b.label_rotated(
            Label {
                text: &shown,
                at,
                align: (Align::Middle, v_align),
                size,
                bold,
                colour,
                card: None,
            },
            at,
            angle,
            caret_at_start,
        );
        b.mark_text_zone(zone, at, angle);
    }
}

/// A person's own words on a line.
fn line_text(b: &mut Builder<'_, '_>, from: Pt, to: Pt) {
    let raw_text = b.drawing.word("text").unwrap_or("").trim();
    let placeholder_bare =
        b.looks
            .placeholder
            .strip_prefix("+ ")
            .unwrap_or(if b.looks.placeholder.is_empty() {
                "Add text"
            } else {
                b.looks.placeholder
            });
    let (shown, is_placeholder, caret_at_start) = if !raw_text.is_empty() {
        (raw_text, false, b.looks.editing.then_some(false))
    } else if b.looks.editing {
        (placeholder_bare, true, Some(true))
    } else {
        return;
    };
    let (left, right) = if from.x <= to.x {
        (from, to)
    } else {
        (to, from)
    };
    let side = Align::of(b.drawing.word("textAlign"), Align::Middle);
    let part = side.part();
    let at = pt(
        left.x + (right.x - left.x) * part,
        left.y + (right.y - left.y) * part,
    );
    let (away, above) = match b.drawing.word("textPosition") {
        Some("middle") => (0.0, Align::Middle),
        Some("below") => (6.0, Align::Start),
        _ => (-6.0, Align::End),
    };
    let moved = |key| b.drawing.within(key, 0.0, -500.0, 500.0);
    let at = at.moved(moved("textOffsetX"), away + moved("textOffsetY"));
    let (size, bold) = (
        b.drawing.within("fontSize", 12.0, 6.0, 72.0),
        b.drawing.flag("bold", false),
    );
    let base_colour = b.drawing.colour("textColor").unwrap_or(b.drawing.ink());
    let colour = if is_placeholder {
        faded(base_colour, 0.55)
    } else {
        base_colour
    };
    b.label_rotated(
        Label {
            text: shown,
            at,
            align: (side, above),
            size,
            bold,
            colour,
            card: None,
        },
        at,
        0.0,
        caret_at_start,
    );
}

/// The words kept among the options of the newer tools.
fn option_text(b: &mut Builder<'_, '_>, from: Pt, to: Pt) {
    let text = b
        .drawing
        .word("text")
        .filter(|one| !one.trim().is_empty())
        .or_else(|| b.option_word("text").filter(|one| !one.trim().is_empty()));
    let Some(text) = text else {
        return;
    };
    let text = text.to_string();
    let (left, right) = if from.x <= to.x {
        (from, to)
    } else {
        (to, from)
    };
    let side = Align::of(b.option_word("textAlign"), Align::Middle);
    let part = side.part();
    let (away, above) = match b.option_word("textPosition") {
        Some("middle") => (0.0, Align::Middle),
        Some("bottom") => (6.0, Align::Start),
        _ => (-6.0, Align::End),
    };
    let colour = b
        .drawing
        .colour("textColor")
        .unwrap_or_else(|| b.option_colour("textColor", b.drawing.ink()));
    let size = b
        .drawing
        .number("fontSize")
        .unwrap_or_else(|| b.drawing.within("toolOptions/fontSize", 12.0, 6.0, 48.0))
        .clamp(6.0, 72.0);
    b.label(Label {
        text: &text,
        at: pt(
            left.x + (right.x - left.x) * part,
            left.y + (right.y - left.y) * part + away,
        ),
        align: (side, above),
        size,
        bold: b.drawing.flag("bold", b.option("bold", false)),
        colour,
        card: None,
    });
}

/// The ends of a trend line as they show: at the edge of the plot for a side that goes on.
pub fn shown_ends(drawing: &Drawing, plane: &super::Plane<'_>, from: Pt, to: Pt) -> (Pt, Pt) {
    let reach = drawing.reach();
    let slope = (to.y - from.y) / (to.x - from.x);
    if !slope.is_finite() {
        return (from, to);
    }
    let at = |x: f64| pt(x, from.y + (x - from.x) * slope);
    // "From the current bar": the line's own end point goes on to that many bars after the
    // newest candle, along the line, whichever way the line was drawn.
    let to = match reach.ahead {
        Some(bars) => at(plane.ahead(bars).max(from.x + 1.0)),
        None => to,
    };
    let forward = from.x <= to.x;
    let (mut left, mut right) = if forward { (from, to) } else { (to, from) };
    if reach.ahead.is_none() && reach.right && right.x < plane.width() {
        right = at(plane.width());
    }
    if reach.left && left.x > 0.0 {
        left = at(0.0);
    }
    if forward {
        (left, right)
    } else {
        (right, left)
    }
}

pub fn trend(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = ends(b)?;
    let measures = b.drawing.flag("measure", false);
    let (from, to) = shown_ends(b.drawing, b.plane, from, to);
    let mut pen = b.pen(0.5);
    if measures {
        guides(b, from, to);
        let own = b.drawing.colour("measureSettings/lineColor");
        pen.colour = own.unwrap_or(pen.colour);
        b.trace(&[from, to], pen, true);
    } else {
        trace_line_with_text(b, from, to, pen, true, true);
    }
    let arrows = !measures || b.drawing.flag("measureSettings/showArrows", true);
    let size = (pen.width * 4.0).max(12.0);
    if arrows && b.drawing.flag("arrowEnd", false) {
        b.arrow(from, to, size, pen.colour);
    }
    if arrows && b.drawing.flag("arrowStart", false) {
        b.arrow(to, from, size, pen.colour);
    }
    if b.option("priceLabels", false) {
        end_prices(b, from, to);
    }
    if b.option("middlePoint", false) {
        middle_point(b, from, to, pen);
    }
    if measures || b.looks.chosen || b.option("alwaysShowStats", false) {
        stats(b, from, to);
    }
    alert_dot(b, if from.x >= to.x { from } else { to });
    b.knob(knob_of(TimeKey::First), from);
    b.knob(knob_of(TimeKey::Second), to);
    if b.looks.chosen && !measures {
        for key in ["price", "price2"] {
            if let Some(price) = b.drawing.number(key) {
                b.tag(price, b.drawing.ink());
            }
        }
    }
    Some(())
}

/// Marks a line that tells when the price crosses it.
fn alert_dot(b: &mut Builder<'_, '_>, at: Pt) {
    if b.drawing.flag("alertEnabled", false) {
        let zone = Zone::around(at.moved(-4.5, -4.5), at.moved(4.5, 4.5));
        let colours = ["#f0b90b", "#1b1f2a"].map(|one| read_colour(one).unwrap_or(WHITE));
        b.card(zone, 4.5, colours[0], (colours[1], 1.0));
    }
}

fn knob_of(key: TimeKey) -> Grip {
    Grip::Point(Some(key), Some(key.price()))
}

/// The field and the two dashed sides under a measured line.
fn guides(b: &mut Builder<'_, '_>, from: Pt, to: Pt) {
    let setting = |key: &str| format!("measureSettings/{key}");
    let shown = |b: &Builder<'_, '_>, key: &str| b.drawing.flag(&setting(key), true);
    let ink = b.drawing.ink();
    if shown(b, "showBackground") {
        let ground = b.drawing.colour(&setting("backgroundColor")).unwrap_or(ink);
        let strength = b
            .drawing
            .within(&setting("backgroundOpacity"), 0.12, 0.0, 1.0);
        let ground = faded(ground, strength);
        b.band(Zone::around(from, to), (ground, ground), false);
    }
    let pen = Pen {
        colour: ink,
        width: 1.0,
        dash: Dash::Dashed,
    };
    let corner = pt(to.x, from.y);
    if shown(b, "showHorizontal") {
        b.trace(&[from, corner], pen, false);
    }
    if shown(b, "showVertical") {
        b.trace(&[corner, to], pen, false);
    }
}

/// The small card with the numbers of a trend line beside its second point.
fn stats(b: &mut Builder<'_, '_>, from: Pt, to: Pt) {
    let lines = numbers(b, from, to, [true, true, false, true]);
    if lines.is_empty() {
        return;
    }
    let dark = read_colour("#141823").map(|one| faded(one, 0.92));
    let ground = b.option_colour("statsBackground", dark.unwrap_or(WHITE));
    let colour = b.option_colour("statsTextColor", [0.878, 0.89, 0.918, 1.0]);
    let left = b.option_word("statsPosition") == Some("left");
    let size = 10.0;
    let widest = lines
        .iter()
        .map(|one| (b.measure)(one, size, false))
        .fold(0.0, f64::max);
    let (width, height) = (widest + 12.0, lines.len() as f64 * 14.0 + 8.0);
    let anchor = if left { from } else { to };
    // It stays on the plot and off the line.
    let x = match left {
        true => anchor.x - width - 12.0,
        false if anchor.x + 12.0 + width > b.width() => anchor.x - width - 12.0,
        false => anchor.x + 12.0,
    };
    let y = (anchor.y - height * 0.5).clamp(2.0, (b.height() - height - 2.0).max(2.0));
    let zone = Zone::sized(x.max(2.0), y, width, height);
    b.card(zone, 4.0, ground, ([0.0; 4], 0.0));
    for (index, line) in lines.iter().enumerate() {
        let at = pt(zone.left + 6.0, zone.top + 5.0 + index as f64 * 14.0);
        b.text(line, at, size, false, colour);
    }
}

pub fn arrow(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = ends(b)?;
    let pen = b.pen(0.5);
    trace_line_with_text(b, from, to, pen, true, true);
    b.arrow(from, to, (pen.width * 4.0).max(12.0), pen.colour);
    b.knobs(&BOTH);
    Some(())
}

pub fn horizontal(b: &mut Builder<'_, '_>) -> Option<()> {
    let price = b.drawing.number("price")?;
    let y = b.plane.y_of(price);
    let pen = b.pen(0.5);
    let (from, to) = (pt(0.0, y), pt(b.width(), y));
    trace_line_with_text(b, from, to, pen, true, true);
    let grip = Grip::Point(None, Some(PriceKey::First));
    b.moves(grip);
    b.knob(grip, pt(b.width() * 0.5, y));
    if b.option("showPriceLabel", true) {
        b.tag(price, b.drawing.ink());
    }
    alert_dot(b, to.moved(-14.0, 0.0));
    Some(())
}

pub fn vertical(b: &mut Builder<'_, '_>) -> Option<()> {
    let x = b.x_of(TimeKey::First)?;
    let y = b.y_of(PriceKey::First);
    let pen = b.pen(0.5);
    let (mut top, mut bottom) = (0.0, b.height());
    match b.option_word("extend") {
        Some("up") => bottom = y.unwrap_or(bottom),
        Some("down") => top = y.unwrap_or(top),
        _ => {}
    }
    b.trace(&[pt(x, top), pt(x, bottom)], pen, true);
    line_text(b, pt(x, top + 6.0), pt(x, bottom - 6.0));
    let grip = Grip::Point(Some(TimeKey::First), None);
    b.moves(grip);
    b.knob(grip, pt(x, (top + bottom) * 0.5));
    Some(())
}

fn edge_price(b: &mut Builder<'_, '_>, y: f64) {
    if b.option("showPriceLabel", false) {
        let text = b
            .plane
            .price_text(b.drawing.number("price").unwrap_or_default());
        let at = pt(b.width() - 6.0, y);
        b.plate(
            &text,
            at,
            (Align::End, Align::Middle),
            10.0,
            b.drawing.ink(),
        );
    }
}

pub fn ray(b: &mut Builder<'_, '_>) -> Option<()> {
    let at = b.anchor(TimeKey::First)?;
    let end = pt(b.width().max(at.x), at.y);
    b.trace(&[at, end], b.pen(0.5), true);
    edge_price(b, at.y);
    option_text(b, at, end.moved(-6.0, 0.0));
    b.knobs(&BOTH[..1]);
    tag_chosen(b);
    Some(())
}

fn tag_chosen(b: &mut Builder<'_, '_>) {
    if let Some(price) = b.drawing.number("price").filter(|_| b.looks.chosen) {
        b.tag(price, b.drawing.ink());
    }
}

pub fn cross(b: &mut Builder<'_, '_>) -> Option<()> {
    let at = b.anchor(TimeKey::First)?;
    let pen = b.pen(0.5);
    let (width, height) = (b.width(), b.height());
    b.trace(&[pt(0.0, at.y), pt(width, at.y)], pen, true);
    b.trace(&[pt(at.x, 0.0), pt(at.x, height)], pen, true);
    edge_price(b, at.y);
    option_text(b, pt(6.0, at.y), pt(width - 6.0, at.y));
    b.knobs(&BOTH[..1]);
    tag_chosen(b);
    Some(())
}

/// The line with its numbers on cards, and the one that shows its angle.
pub fn info(b: &mut Builder<'_, '_>, turned: bool) -> Option<()> {
    let (from, to) = ends(b)?;
    let pen = b.pen(0.5);
    let (left, right) = (
        b.option("extendLeft", false),
        b.option("extendRight", false),
    );
    let (first, last) = extended(b, from, to, left, right);
    b.trace(&[first, last], pen, true);
    let size = (pen.width * 4.0).max(8.0);
    if b.option_word("leftEnd") == Some("arrow") {
        b.arrow(to, from, size, pen.colour);
    }
    if b.option_word("rightEnd") == Some("arrow") {
        b.arrow(from, to, size, pen.colour);
    }
    let shown = b.looks.active || b.option("alwaysShowStats", true);
    if turned {
        let long = from.to(to).clamp(30.0, 80.0);
        let turn = (to.y - from.y).atan2(to.x - from.x);
        let side = Pen {
            colour: faded(pen.colour, 0.6),
            dash: Dash::Dashed,
            ..pen
        };
        b.trace(&[from, from.moved(long, 0.0)], side, false);
        let bow: Vec<Pt> = (0..=24)
            .map(|at| {
                let angle = turn * f64::from(at) / 24.0;
                from.moved(long * 0.6 * angle.cos(), long * 0.6 * angle.sin())
            })
            .collect();
        let thin = Pen {
            colour: faded(pen.colour, 0.8),
            width: 1.0,
            dash: Dash::Solid,
        };
        b.trace(&bow, thin, false);
        if shown && b.option("showAngle", true) {
            let away = if turn < 0.0 { -8.0 } else { 8.0 };
            b.label(Label {
                text: &format!("{:.1}°", angle(from, to)),
                at: from.moved(long + 6.0, away),
                align: (Align::Start, Align::Middle),
                size: 11.0,
                bold: false,
                colour: pen.colour,
                card: None,
            });
        }
    }
    if shown {
        let mut lines = numbers(b, from, to, [!turned, !turned, !turned, true]);
        if turned && b.option("showAngle", true) {
            // It stands at the angle itself.
            lines.pop();
        }
        let count = lines.len() as f64;
        let place = b
            .option_word("statsPosition")
            .unwrap_or("right")
            .to_string();
        for (index, line) in lines.iter().enumerate() {
            let index = index as f64;
            let spread = (index - (count - 1.0) * 0.5) * 22.0;
            let (at, align) = match place.as_str() {
                "left" => (from.moved(-10.0, spread), (Align::End, Align::Middle)),
                "center" => (from.middle(to).moved(0.0, 18.0 + index * 22.0), CENTRED),
                _ => (to.moved(10.0, spread), (Align::Start, Align::Middle)),
            };
            b.plate(line, at, align, 11.0, b.drawing.ink());
        }
    }
    if b.option("middlePoint", false) {
        middle_point(b, from, to, pen);
    }
    if b.option("priceLabels", false) {
        end_prices(b, from, to);
    }
    option_text(b, from, to);
    b.knobs(&BOTH);
    Some(())
}

/// Two lines with the field between them; the prices are those of their four ends.
fn pair(b: &mut Builder<'_, '_>, one: (Pt, Pt), other: (Pt, Pt), prices: [f64; 4], fill: f64) {
    let pen = b.pen(0.5);
    let (left, right) = (
        b.option("extendLeft", false),
        b.option("extendRight", false),
    );
    let first = extended(b, one.0, one.1, left, right);
    let second = extended(b, other.0, other.1, left, right);
    if b.option("showBackground", true) {
        let colour = b.filling(fill);
        b.fill(&[first.0, first.1, second.1, second.0], colour, false);
    }
    b.trace(&[first.0, first.1], pen, true);
    b.trace(&[second.0, second.1], pen, true);
    if let Some(middle) = b.option_pen("middleLine") {
        let from = one.0.middle(other.0);
        let to = one.1.middle(other.1);
        let (from, to) = extended(b, from, to, left, right);
        b.trace(&[from, to], middle, false);
    }
    if b.option("priceLabels", false) {
        let places = [one.0, one.1, other.0, other.1];
        let starts_left = one.0.x <= one.1.x;
        for (index, (at, price)) in places.into_iter().zip(prices).enumerate() {
            let left = starts_left == (index % 2 == 0);
            let (away, align) = match left {
                true => (-8.0, Align::End),
                false => (8.0, Align::Start),
            };
            let text = b.plane.price_text(price);
            b.plate(
                &text,
                at.moved(away, 0.0),
                (align, Align::Middle),
                10.0,
                b.drawing.ink(),
            );
        }
    }
}

pub fn channel(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = ends(b)?;
    let number = |key| b.drawing.number(key);
    let (first, second) = (number("price")?, number("price2")?);
    let third = number("price3")?;
    let away = b.plane.y_of(third) - from.y;
    let other = (from.moved(0.0, away), to.moved(0.0, away));
    let prices = [first, second, third, second + third - first];
    pair(b, (from, to), other, prices, 0.1);
    b.knobs(&BOTH);
    b.knob(knob_of(TimeKey::Third), other.0);
    b.knob(
        Grip::Point(Some(TimeKey::Second), Some(PriceKey::Third)),
        other.1,
    );
    Some(())
}

pub fn flat_channel(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = ends(b)?;
    let number = |key| b.drawing.number(key);
    let (first, second) = (number("price")?, number("price2")?);
    let flat = number("price3").unwrap_or(second);
    let y = b.plane.y_of(flat);
    let other = (pt(from.x, y), pt(to.x, y));
    pair(b, (from, to), other, [first, second, flat, flat], 0.12);
    b.knobs(&BOTH);
    b.knob(
        Grip::Point(Some(TimeKey::First), Some(PriceKey::Third)),
        other.0,
    );
    b.knob(
        Grip::Point(Some(TimeKey::Second), Some(PriceKey::Third)),
        other.1,
    );
    Some(())
}

pub fn disjoint_channel(b: &mut Builder<'_, '_>) -> Option<()> {
    let (from, to) = ends(b)?;
    let number = |key| b.drawing.number(key);
    let (first, second) = (number("price")?, number("price2")?);
    let start = number("price3").unwrap_or(first);
    let y = b.plane.y_of(start);
    let other = (pt(from.x, y), pt(to.x, y - (to.y - from.y)));
    let prices = [first, second, start, start - (second - first)];
    pair(b, (from, to), other, prices, 0.12);
    b.knobs(&BOTH);
    b.knob(Grip::Point(None, Some(PriceKey::Third)), other.0);
    b.knob(
        Grip::Point(Some(TimeKey::Second), Some(PriceKey::Third)),
        other.1,
    );
    Some(())
}
