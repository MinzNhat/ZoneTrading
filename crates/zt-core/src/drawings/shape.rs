//! What one drawing looks like right now: lines, faces, cards and texts to paint, and the knobs
//! that change it. What is painted is also what a pointer finds, so the two always agree.
use super::{
    annotations, faded, fib_tools, gann,
    geometry::{pt, triangles, Pt, Zone},
    lines, pitchforks,
    plane::{Anchor, Field, Origin, Plane},
    ranges, shapes, volume, Colour, Dash, Drawing, Kind,
};

/// Width of a text of one line: the text, its size and whether it is bold.
pub type Measure<'a> = dyn FnMut(&str, f64, bool) -> f64 + 'a;

pub const WHITE: Colour = [1.0; 4];
const DARK: Colour = [0.075, 0.09, 0.133, 1.0];

/// One piece a drawing is painted with, in pixels.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// A straight line.
    Line {
        /// Start.
        from: Pt,
        /// End.
        to: Pt,
        /// Width in pixels.
        width: f64,
        /// Colour.
        colour: Colour,
        /// Dash pattern: drawn and left out in turn; all zero is a whole line.
        dash: [f64; 4],
        /// How much of the dash pattern lies before it.
        phase: f64,
    },
    /// A filled triangle.
    Face {
        /// Its corners.
        corners: [Pt; 3],
        /// Fill colour.
        colour: Colour,
    },
    /// Runs from one colour to the other, down or to the right.
    Band {
        /// The area it fills.
        zone: Zone,
        /// Colour at the start and at the end.
        colours: (Colour, Colour),
        /// Runs to the right; otherwise down.
        across: bool,
    },
    /// A rounded box with a border.
    Card {
        /// The area it fills.
        zone: Zone,
        /// Corner radius in pixels.
        radius: f64,
        /// Fill colour.
        ground: Colour,
        /// Border colour.
        border: Colour,
        /// Border width in pixels.
        width: f64,
    },
    /// Its upper left corner; one line, optionally rotated around `pivot` by `angle` radians.
    Text {
        /// Upper left corner of the text.
        at: Pt,
        /// The text.
        text: String,
        /// Font size in pixels.
        size: f64,
        /// Bold text.
        bold: bool,
        /// Colour.
        colour: Colour,
        /// Point it turns around.
        pivot: Pt,
        /// Angle in radians.
        angle: f64,
    },
    /// A knob to drag a point by.
    Knob {
        /// Its centre.
        at: Pt,
        /// Square; otherwise round.
        square: bool,
        /// Colour.
        colour: Colour,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeKey {
    First,
    Second,
    Third,
}

impl TimeKey {
    pub const ALL: [Self; 3] = [Self::First, Self::Second, Self::Third];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::First => "time",
            Self::Second => "time2",
            Self::Third => "time3",
        }
    }

    pub fn price(self) -> PriceKey {
        match self {
            Self::First => PriceKey::First,
            Self::Second => PriceKey::Second,
            Self::Third => PriceKey::Third,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceKey {
    First,
    Second,
    Third,
    Stop,
    Target,
    /// Break-even trigger level on a position plan.
    BreakEven,
    /// Partial take-profit level at index `0..N` on a position plan.
    PartialTarget(usize),
}

impl PriceKey {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::First => "price",
            Self::Second => "price2",
            Self::Third => "price3",
            Self::Stop => "stopPrice",
            Self::Target => "targetPrice",
            Self::BreakEven => "positionSettings/beTarget/price",
            Self::PartialTarget(_) => "positionSettings/targets",
        }
    }
}

/// What dragging a place of a drawing changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Body,
    Point(Option<TimeKey>, Option<PriceKey>),
    /// One point of a path.
    Path(usize),
    /// The card of a note, at the end of its connector.
    Card,
    /// A corner of a sticker's frame: it makes it larger or smaller around its centre.
    Scale,
    /// The knob above a sticker: it turns it around its centre.
    Turn,
}

/// How a drawing is shown now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Looks {
    /// Its knobs show.
    pub active: bool,
    /// Its axis tag and its numbers show as well.
    pub chosen: bool,
    /// When true on a read-only indicator drawing (e.g. Pine `zt.position`), its stats labels
    /// show only while hovered (`active == true`).
    pub hover_only: bool,
    /// The person is typing its words directly on the chart right now.
    pub editing: bool,
    /// `(cursor_byte, anchor_byte)` while `editing` is true.
    pub selection: Option<(usize, usize)>,
    /// Localized placeholder shown on active/editing empty drawings (e.g. "+ Thêm văn bản").
    pub placeholder: &'static str,
}

/// A tag at the price axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tag {
    /// Price the tag sits at.
    pub price: f64,
    /// Background of the tag.
    pub ground: Colour,
    /// Text colour of the tag.
    pub text: Colour,
}

/// What a drawing paints on the chart, and where it can be dragged.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    /// Id of the drawing.
    pub id: String,
    /// Pieces, in paint order.
    pub marks: Vec<Mark>,
    /// Tags at the price axis.
    pub tags: Vec<Tag>,
    grips: Vec<(Grip, Pt)>,
    /// Pieces that are found within a few points.
    pieces: Vec<(Pt, Pt, f64)>,
    /// Areas that are found inside.
    areas: Vec<Vec<Pt>>,
    /// Editable text / "+ Add text" hit target: `(unrotated_zone, pivot, angle)`.
    text_zone: Option<(Zone, Pt, f64)>,
    /// What a hit without a knob means.
    body: Option<Grip>,
}

impl Shape {
    /// Only a knob: where the first point of a tool would go, before anything is drawn.
    pub fn point(id: &str, at: Pt, colour: Colour) -> Self {
        Self {
            id: id.to_string(),
            marks: vec![Mark::Knob {
                at,
                square: false,
                colour,
            }],
            tags: Vec::new(),
            grips: Vec::new(),
            pieces: Vec::new(),
            areas: Vec::new(),
            text_zone: None,
            body: None,
        }
    }

    /// Whether any of its knobs, lines or areas has a point inside the box from `a` to `b`.
    pub fn inside_box(&self, a: Pt, b: Pt) -> bool {
        let (left, right) = (a.x.min(b.x), a.x.max(b.x));
        let (top, bottom) = (a.y.min(b.y), a.y.max(b.y));
        let within = |p: &Pt| p.x >= left && p.x <= right && p.y >= top && p.y <= bottom;
        self.grips.iter().any(|(_, p)| within(p))
            || self
                .pieces
                .iter()
                .any(|(from, to, _)| within(from) || within(to))
            || self.areas.iter().flatten().any(within)
    }

    /// Whether `at` lies on this drawing's editable text or "+ Add text" placeholder.
    pub fn hits_text(&self, at: Pt) -> bool {
        let Some((zone, pivot, angle)) = self.text_zone else {
            return false;
        };
        let local = if angle.abs() < 1e-4 {
            at
        } else {
            let (c, s) = ((-angle).cos(), (-angle).sin());
            let (dx, dy) = (at.x - pivot.x, at.y - pivot.y);
            pt(pivot.x + dx * c - dy * s, pivot.y + dx * s + dy * c)
        };
        zone.grown(6.0).holds(local)
    }
}

/// How a line is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pen {
    pub colour: Colour,
    pub width: f64,
    pub dash: Dash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Middle,
    End,
}

impl Align {
    pub fn part(self) -> f64 {
        match self {
            Self::Start => 0.0,
            Self::Middle => 0.5,
            Self::End => 1.0,
        }
    }

    pub fn of(word: Option<&str>, fallback: Self) -> Self {
        match word {
            Some("left" | "top") => Self::Start,
            Some("center" | "middle") => Self::Middle,
            Some("right" | "bottom") => Self::End,
            _ => fallback,
        }
    }
}

/// A text of some lines, with or without a card behind it.
#[derive(Clone, Debug)]
pub struct Label<'a> {
    pub text: &'a str,
    pub at: Pt,
    /// The part of it that lies before `at`, sideways and up.
    pub align: (Align, Align),
    pub size: f64,
    pub bold: bool,
    pub colour: Colour,
    pub card: Option<Colour>,
}

/// Text on a colour: white, unless the colour is too light for it.
pub fn text_on(ground: Colour) -> Colour {
    let part = |one: f32| {
        let one = f64::from(one);
        match one <= 0.03928 {
            true => one / 12.92,
            false => ((one + 0.055) / 1.055).powf(2.4),
        }
    };
    let bright = 0.2126 * part(ground[0]) + 0.7152 * part(ground[1]) + 0.0722 * part(ground[2]);
    if 1.05 / (bright + 0.05) < 1.6 {
        DARK
    } else {
        WHITE
    }
}

/// Builds one shape.
pub struct Builder<'a, 'b> {
    pub drawing: &'a Drawing,
    pub plane: &'a Plane<'a>,
    pub looks: Looks,
    pub measure: &'a mut Measure<'b>,
    shape: Shape,
}

impl Builder<'_, '_> {
    /// The line of the drawing itself.
    pub fn pen(&self, width: f64) -> Pen {
        Pen {
            colour: faded(self.drawing.ink(), self.drawing.opacity()),
            width: self.drawing.width(width),
            dash: self.drawing.dash(),
        }
    }

    /// The colour inside it.
    pub fn filling(&self, opacity: f64) -> Colour {
        let ink = self
            .drawing
            .colour("fillColor")
            .unwrap_or(self.drawing.ink());
        faded(ink, self.strength(opacity))
    }

    /// How strong its fields are.
    pub fn strength(&self, opacity: f64) -> f64 {
        self.drawing.within("fillOpacity", opacity, 0.0, 1.0) * self.drawing.opacity()
    }

    /// Its first two points.
    pub fn ends(&self) -> Option<(Pt, Pt)> {
        Some((self.anchor(TimeKey::First)?, self.anchor(TimeKey::Second)?))
    }

    pub fn option(&self, key: &str, fallback: bool) -> bool {
        self.drawing.flag(&format!("toolOptions/{key}"), fallback)
    }

    pub fn option_word(&self, key: &str) -> Option<&str> {
        self.drawing.word(&format!("toolOptions/{key}"))
    }

    /// A colour with its own opacity among the options.
    pub fn option_colour(&self, key: &str, fallback: Colour) -> Colour {
        let colour = self.drawing.colour(&format!("toolOptions/{key}/color"));
        let opacity = self.drawing.number(&format!("toolOptions/{key}/opacity"));
        let colour = colour.unwrap_or(fallback);
        faded(colour, opacity.unwrap_or(1.0))
    }

    /// A line that is switched on among the options.
    pub fn option_pen(&self, key: &str) -> Option<Pen> {
        let path = |name: &str| format!("toolOptions/{key}/{name}");
        let shown = self.drawing.flag(&path("enabled"), false);
        shown.then(|| Pen {
            colour: self
                .drawing
                .colour(&path("color"))
                .unwrap_or(self.drawing.ink()),
            width: self.drawing.within(&path("width"), 1.0, 0.1, 10.0),
            dash: Dash::of(self.drawing.word(&path("style"))).unwrap_or(Dash::Dashed),
        })
    }

    /// Where an anchor of the drawing shows.
    pub fn anchor(&self, key: TimeKey) -> Option<Pt> {
        let price = self.drawing.number(key.price().as_str())?;
        let x = self.x_of(key)?;
        Some(pt(x, self.plane.y_of(price)))
    }

    pub fn x_of(&self, key: TimeKey) -> Option<f64> {
        // The far side of a position has a time of its own, but no price.
        let alone = || Some(Anchor::new(self.drawing.number(key.as_str())?, 0.0));
        let anchor = anchor_of(self.drawing, key).or_else(alone)?;
        self.plane.place_of(&anchor, self.drawing.word("createdTf"))
    }

    pub fn y_of(&self, key: PriceKey) -> Option<f64> {
        Some(self.plane.y_of(self.drawing.number(key.as_str())?))
    }

    pub fn width(&self) -> f64 {
        self.plane.width()
    }

    pub fn height(&self) -> f64 {
        self.plane.height()
    }

    /// A line through points; `grabs` is whether a pointer finds it.
    pub fn trace(&mut self, points: &[Pt], pen: Pen, grabs: bool) {
        let pattern = pen.dash.pattern();
        let whole: f64 = pattern.iter().sum();
        let mut phase = 0.0;
        // Far outside is cut off, or a dash pattern would start where nobody looks.
        let sight = Zone::sized(0.0, 0.0, self.width(), self.height()).grown(40.0);
        for pair in points.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let long = from.to(to);
            if grabs {
                self.shape.pieces.push((from, to, pen.width));
            }
            if let Some((first, last)) = sight.crossed(from, to) {
                let at = |part: f64| from.moved((to.x - from.x) * part, (to.y - from.y) * part);
                let before = phase + long * first;
                self.shape.marks.push(Mark::Line {
                    from: at(first),
                    to: at(last),
                    width: pen.width,
                    colour: pen.colour,
                    dash: pattern,
                    phase: if whole > 0.0 { before % whole } else { 0.0 },
                });
            }
            phase += long;
        }
    }

    /// A line around points back to the first one.
    pub fn outline(&mut self, points: &[Pt], pen: Pen, grabs: bool) {
        let mut round = points.to_vec();
        round.extend(points.first());
        self.trace(&round, pen, grabs);
    }

    /// A filled head at the end of a line.
    pub fn arrow(&mut self, from: Pt, to: Pt, size: f64, colour: Colour) {
        let angle = (to.y - from.y).atan2(to.x - from.x);
        let spread = std::f64::consts::PI / 7.0;
        let side = |turn: f64| {
            let angle = angle + turn;
            to.moved(-size * angle.cos(), -size * angle.sin())
        };
        self.solid(&[to, side(-spread), side(spread)], colour, false);
    }

    /// A filled shape with smooth edges.
    pub fn solid(&mut self, points: &[Pt], colour: Colour, grabs: bool) {
        self.fill(points, colour, grabs);
        // Over a field that lets the chart through, the line would show.
        if colour[3] > 0.95 {
            let (width, dash) = (1.0, Dash::Solid);
            let pen = Pen {
                colour,
                width,
                dash,
            };
            self.outline(points, pen, false);
        }
    }

    pub fn fill(&mut self, points: &[Pt], colour: Colour, grabs: bool) {
        if grabs {
            self.shape.areas.push(points.to_vec());
        }
        if colour[3] <= 0.0 {
            return;
        }
        for corners in triangles(points) {
            self.shape.marks.push(Mark::Face { corners, colour });
        }
    }

    /// The field between two lines with as many points; one point alone goes with all of them.
    pub fn strip(&mut self, inner: &[Pt], outer: &[Pt], colour: Colour) {
        if colour[3] <= 0.0 || inner.is_empty() {
            return;
        }
        let place = |at: usize| inner[at.min(inner.len() - 1)];
        for (at, pair) in outer.windows(2).enumerate() {
            let (one, other) = (place(at), place(at + 1));
            for corners in [[one, pair[0], pair[1]], [one, pair[1], other]] {
                if corners[0] != corners[2] {
                    self.shape.marks.push(Mark::Face { corners, colour });
                }
            }
        }
    }

    /// Found inside a line around a centre.
    pub fn covers(&mut self, centre: Pt, mut edge: Vec<Pt>) {
        edge.push(centre);
        self.shape.areas.push(edge);
    }

    /// One line without a card.
    pub fn caption(
        &mut self,
        text: &str,
        at: Pt,
        align: (Align, Align),
        size: f64,
        colour: Colour,
    ) {
        if !text.is_empty() {
            self.label(Label {
                text,
                at,
                align,
                size,
                bold: false,
                colour,
                card: None,
            });
        }
    }

    pub fn band(&mut self, zone: Zone, colours: (Colour, Colour), across: bool) {
        self.shape.marks.push(Mark::Band {
            zone,
            colours,
            across,
        });
    }

    /// A card that is found inside.
    pub fn card(&mut self, zone: Zone, radius: f64, ground: Colour, border: (Colour, f64)) {
        self.area(zone);
        self.shape.marks.push(Mark::Card {
            zone,
            radius,
            ground,
            border: border.0,
            width: border.1,
        });
    }

    /// Nothing to see, but a pointer finds it.
    pub fn area(&mut self, zone: Zone) {
        self.shape.areas.push(vec![
            pt(zone.left, zone.top),
            pt(zone.right, zone.top),
            pt(zone.right, zone.bottom),
            pt(zone.left, zone.bottom),
        ]);
    }

    pub fn text(&mut self, text: &str, at: Pt, size: f64, bold: bool, colour: Colour) {
        self.text_rotated(text, at, size, bold, colour, at, 0.0);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text_rotated(
        &mut self,
        text: &str,
        at: Pt,
        size: f64,
        bold: bool,
        colour: Colour,
        pivot: Pt,
        angle: f64,
    ) {
        self.shape.marks.push(Mark::Text {
            at,
            text: text.to_string(),
            size,
            bold,
            colour,
            pivot,
            angle,
        });
    }

    /// Draws a crisp 2.0 px full-opacity vertical caret rotated around `pivot` by `angle` radians.
    pub fn caret(&mut self, at: Pt, height: f64, colour: Colour, pivot: Pt, angle: f64) {
        let rot = |p: Pt| -> Pt {
            if angle.abs() < 1e-4 {
                return p;
            }
            let (c, s) = (angle.cos(), angle.sin());
            let (dx, dy) = (p.x - pivot.x, p.y - pivot.y);
            pt(pivot.x + dx * c - dy * s, pivot.y + dx * s + dy * c)
        };
        let solid = [colour[0], colour[1], colour[2], 1.0];
        let top = rot(pt(at.x, at.y));
        let bot = rot(pt(at.x, at.y + height));
        self.shape.marks.push(Mark::Line {
            from: top,
            to: bot,
            width: 2.0,
            colour: solid,
            dash: [0.0; 4],
            phase: 0.0,
        });
    }

    pub fn mark_text_zone(&mut self, zone: Zone, pivot: Pt, angle: f64) {
        self.shape.text_zone = Some((zone, pivot, angle));
    }

    /// A text of some lines around its place, rotated around `pivot` by `angle` radians,
    /// with an optional live editing caret (`Some(true)` = at start, `Some(false)` = at end).
    pub fn label_rotated(
        &mut self,
        label: Label<'_>,
        pivot: Pt,
        angle: f64,
        caret_at_start: Option<bool>,
    ) -> Zone {
        let pad = if label.card.is_some() { 5.0 } else { 0.0 };
        let line = label.size * 1.35;
        let lines: Vec<&str> = label.text.split('\n').collect();
        let widths: Vec<f64> = lines
            .iter()
            .map(|one| (self.measure)(one, label.size, label.bold))
            .collect();
        let widest = widths.iter().copied().fold(0.0, f64::max);
        let (width, height) = (widest + pad * 2.0, lines.len() as f64 * line + pad * 2.0);
        let zone = Zone::sized(
            label.at.x - width * label.align.0.part(),
            label.at.y - height * label.align.1.part(),
            width,
            height,
        );
        if let Some(card) = label.card {
            self.card(zone, 3.0, card, ([0.0; 4], 0.0));
        } else {
            self.area(zone);
        }
        let mut last_end = pt(zone.left + pad, zone.top + pad);
        let mut first_start = last_end;
        let mut caret_pt_override: Option<Pt> = None;
        let sel_range = if caret_at_start == Some(false) {
            self.looks.selection
        } else {
            None
        };
        let mut line_byte_start = 0usize;
        for (index, (one, long)) in lines.iter().zip(widths).enumerate() {
            let left = match label.card {
                Some(_) => 0.0,
                None => (widest - long) * label.align.0.part(),
            };
            let at = pt(
                zone.left + pad + left,
                zone.top + pad + index as f64 * line + (line - label.size * 1.2) * 0.5,
            );
            if index == 0 {
                first_start = at;
            }
            let line_byte_end = line_byte_start + one.len();
            if let Some((cursor_b, anchor_b)) = sel_range {
                let (sel_lo, sel_hi) = if cursor_b <= anchor_b {
                    (cursor_b, anchor_b)
                } else {
                    (anchor_b, cursor_b)
                };
                if sel_lo < sel_hi && sel_hi > line_byte_start && sel_lo < line_byte_end {
                    let local_lo = clamp_char_boundary(one, sel_lo.saturating_sub(line_byte_start));
                    let local_hi =
                        clamp_char_boundary(one, (sel_hi - line_byte_start).min(one.len()));
                    let pre_w = (self.measure)(&one[..local_lo], label.size, label.bold);
                    let sel_w =
                        (self.measure)(&one[local_lo..local_hi], label.size, label.bold).max(2.0);
                    let rx0 = at.x + pre_w;
                    let rx1 = rx0 + sel_w;
                    let ry0 = at.y - 1.0;
                    let ry1 = at.y + label.size * 1.25;
                    let sel_col = [0.20, 0.56, 0.97, 0.42];
                    if angle.abs() <= 1e-4 {
                        self.card(
                            Zone::sized(rx0, ry0, sel_w, ry1 - ry0),
                            2.0,
                            sel_col,
                            ([0.0; 4], 0.0),
                        );
                    } else {
                        let (s, c) = angle.sin_cos();
                        let rot = |p: Pt| {
                            let dx = p.x - pivot.x;
                            let dy = p.y - pivot.y;
                            pt(pivot.x + dx * c - dy * s, pivot.y + dx * s + dy * c)
                        };
                        self.fill(
                            &[
                                rot(pt(rx0, ry0)),
                                rot(pt(rx1, ry0)),
                                rot(pt(rx1, ry1)),
                                rot(pt(rx0, ry1)),
                            ],
                            sel_col,
                            false,
                        );
                    }
                }
                if cursor_b >= line_byte_start && cursor_b <= line_byte_end {
                    let local_c = clamp_char_boundary(one, cursor_b - line_byte_start);
                    let cx_off = (self.measure)(&one[..local_c], label.size, label.bold);
                    caret_pt_override = Some(pt(at.x + cx_off, at.y));
                }
            }
            last_end = pt(at.x + long + 1.0, at.y);
            self.text_rotated(one, at, label.size, label.bold, label.colour, pivot, angle);
            line_byte_start = line_byte_end + 1; // +1 for '\n'
        }
        if let Some(at_start) = caret_at_start {
            let caret_pt = if at_start {
                pt(first_start.x - 1.5, first_start.y)
            } else {
                caret_pt_override.unwrap_or(last_end)
            };
            self.caret(caret_pt, label.size * 1.15, label.colour, pivot, angle);
        }
        zone
    }

    /// A text of some lines around its place; what it covers.
    pub fn label(&mut self, label: Label<'_>) -> Zone {
        let at = label.at;
        self.label_rotated(label, at, 0.0, None)
    }

    /// A price or a number on the colour of the drawing.
    pub fn plate(&mut self, text: &str, at: Pt, align: (Align, Align), size: f64, card: Colour) {
        self.label(Label {
            text,
            at,
            align,
            size,
            bold: false,
            colour: text_on(card),
            card: Some(card),
        });
    }

    /// A knob, shown while the pointer or the choice is on the drawing.
    pub fn knob(&mut self, grip: Grip, at: Pt) {
        self.shape.grips.push((grip, at));
    }

    pub fn knobs(&mut self, keys: &[TimeKey]) {
        for key in keys {
            if let Some(at) = self.anchor(*key) {
                self.knob(Grip::Point(Some(*key), Some(key.price())), at);
            }
        }
    }

    /// Any place on it moves this, rather than the whole drawing.
    pub fn moves(&mut self, grip: Grip) {
        self.shape.body = Some(grip);
    }

    pub fn tag(&mut self, price: f64, ground: Colour) {
        self.shape.tags.push(Tag {
            price,
            ground,
            text: text_on(ground),
        });
    }

    fn finish(mut self) -> Shape {
        if self.looks.active {
            let colour = self.drawing.ink();
            for (grip, at) in &self.shape.grips {
                let square = matches!(grip, Grip::Point(None, _) | Grip::Point(_, None));
                self.shape.marks.push(Mark::Knob {
                    at: *at,
                    square,
                    colour,
                });
            }
        }
        self.shape
    }
}

/// An anchor as it is saved.
pub fn anchor_of(drawing: &Drawing, key: TimeKey) -> Option<Anchor> {
    let time = drawing.number(key.as_str())?;
    let price = drawing.number(key.price().as_str())?;
    let origin = drawing
        .get("candleAnchors")
        .and_then(|all| all.get(key.as_str()));
    Some(Anchor {
        time,
        price,
        origin: origin.and_then(origin_of),
    })
}

fn origin_of(value: &serde_json::Value) -> Option<Origin> {
    let number = |name: &str| value.get(name)?.as_f64();
    let field = value.get("field")?.as_str()?;
    Some(Origin {
        time: number("time")?,
        end: number("endTime")?,
        field: Field::ALL.into_iter().find(|one| one.as_str() == field)?,
        value: number("value")?,
        price: number("price")?,
    })
}

/// The points of a path.
pub fn path_of(drawing: &Drawing) -> Vec<Anchor> {
    let points = drawing.get("pathPoints").and_then(|all| all.as_array());
    let points = points.into_iter().flatten();
    points
        .filter_map(|one| {
            let number = |name: &str| one.get(name)?.as_f64();
            Some(Anchor {
                time: number("time")?,
                price: number("price")?,
                origin: one.get("candleAnchor").and_then(origin_of),
            })
        })
        .collect()
}

impl Shape {
    /// `None` when nothing of it has a place on this plot.
    pub fn of(
        drawing: &Drawing,
        plane: &Plane<'_>,
        looks: Looks,
        measure: &mut Measure<'_>,
    ) -> Option<Self> {
        let shape = Self {
            id: drawing.id().to_string(),
            ..Self::default()
        };
        let mut builder = Builder {
            drawing,
            plane,
            looks,
            measure,
            shape,
        };
        let b = &mut builder;
        match drawing.kind() {
            Kind::Trendline => lines::trend(b),
            Kind::Arrow => lines::arrow(b),
            Kind::Horizontal => lines::horizontal(b),
            Kind::Vertical => lines::vertical(b),
            Kind::HorizontalRay => lines::ray(b),
            Kind::CrossLine => lines::cross(b),
            Kind::InfoLine => lines::info(b, false),
            Kind::TrendAngle => lines::info(b, true),
            Kind::Channel => lines::channel(b),
            Kind::FlatChannel => lines::flat_channel(b),
            Kind::DisjointChannel => lines::disjoint_channel(b),
            Kind::Rectangle => shapes::rectangle(b),
            Kind::Ellipse => shapes::ellipse(b),
            Kind::Triangle => shapes::triangle(b),
            Kind::Path => shapes::path(b),
            Kind::Text => shapes::text(b),
            Kind::Note => shapes::note(b, false),
            Kind::PriceNote => shapes::note(b, true),
            Kind::Fibonacci | Kind::Extension => super::fibonacci::draw(b),
            Kind::Position => super::position::draw(b),
            Kind::DateRange => ranges::range(b, true, false),
            Kind::PriceRange => ranges::range(b, false, true),
            Kind::DatePriceRange => ranges::range(b, true, true),
            Kind::Forecast => ranges::forecast(b),
            Kind::Projection => ranges::projection(b),
            Kind::Regression => pitchforks::regression(b),
            Kind::Pitchfork => pitchforks::pitchfork(b),
            Kind::GannBox => gann::square_box(b),
            Kind::GannSquare => gann::square(b),
            Kind::GannFan => gann::fan(b),
            Kind::CyclicLines => gann::cyclic_lines(b),
            Kind::TimeCycles => gann::time_cycles(b),
            Kind::SineLine => gann::sine(b),
            Kind::FibChannel => fib_tools::channel(b),
            Kind::FibTimeZone => fib_tools::time_zone(b),
            Kind::FibSpeedFan => fib_tools::speed_fan(b),
            Kind::FibCircles => fib_tools::circles(b),
            Kind::FibArcs => fib_tools::arcs(b),
            Kind::FibWedge => fib_tools::wedge(b),
            Kind::FibSpiral => fib_tools::spiral(b),
            Kind::Circle => annotations::circle(b),
            Kind::TurnedRectangle => annotations::turned_rectangle(b),
            Kind::Arc => annotations::arc(b),
            Kind::Curve => annotations::curve(b),
            Kind::ArrowMarker => annotations::marker(b),
            Kind::ArrowUp => annotations::mark(b, true),
            Kind::ArrowDown => annotations::mark(b, false),
            Kind::Callout => annotations::callout(b),
            Kind::Comment => annotations::comment(b),
            Kind::PriceLabel => annotations::price_label(b),
            Kind::Signpost => annotations::signpost(b),
            Kind::Flag => annotations::flag(b),
            Kind::Sticker => annotations::sticker(b),
            Kind::BarsPattern => annotations::bars(b),
            Kind::AnchoredVwap => volume::average(b),
            Kind::FixedProfile => volume::profile(b, true),
            Kind::AnchoredProfile => volume::profile(b, false),
            Kind::Unknown => None,
        }?;
        Some(builder.finish())
    }

    /// What lies under a place. A finger reaches twice as far as a pointer.
    pub fn hit(&self, at: Pt, finger: bool) -> Option<Grip> {
        let scale = if finger { 2.0 } else { 1.0 };
        let (knob, line) = (8.0 * scale, 6.0 * scale);
        let near = self.grips.iter().find(|(_, one)| one.to(at) <= knob);
        if let Some((grip, _)) = near {
            return Some(*grip);
        }
        let on_line =
            |piece: &(Pt, Pt, f64)| at.to_piece(piece.0, piece.1) <= line.max(piece.2 * 0.5 + 2.0);
        let found =
            self.pieces.iter().any(on_line) || self.areas.iter().any(|one| at.is_inside(one));
        found.then_some(self.body.unwrap_or(Grip::Body))
    }

    /// The box of its points: where a menu belongs, and whether a frame touches it.
    pub fn extent(&self) -> Option<Zone> {
        let knobs = self.grips.iter().map(|(_, at)| *at);
        // A text has no knobs, only its card.
        let alone = self.grips.is_empty();
        let corners = self.areas.iter().flatten().copied().filter(|_| alone);
        knobs
            .chain(corners)
            .map(|at| Zone::around(at, at))
            .reduce(|one, other| Zone {
                left: one.left.min(other.left),
                top: one.top.min(other.top),
                right: one.right.max(other.right),
                bottom: one.bottom.max(other.bottom),
            })
    }

    /// Where this grip of the drawing is.
    pub fn place_of(&self, grip: Grip) -> Option<Pt> {
        let found = self.grips.iter().find(|(one, _)| *one == grip);
        found.map(|(_, at)| *at)
    }
}

fn clamp_char_boundary(s: &str, mut byte: usize) -> usize {
    byte = byte.min(s.len());
    while byte > 0 && !s.is_char_boundary(byte) {
        byte -= 1;
    }
    byte
}
