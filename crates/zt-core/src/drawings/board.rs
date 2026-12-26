//! Drawing by hand: placing a new one, choosing, moving, deleting and taking back. It knows no
//! window and no server; what changed comes out as [`Mutation`]s.
use super::{
    alerts,
    anchor::end_of,
    build, edit,
    geometry::{Pt, Zone},
    number,
    plane::{Anchor, Field, Origin, Plane},
    settings,
    shape::{anchor_of, path_of, Grip, Looks, Measure, Shape, TimeKey},
    sync::{equal, Mutation},
    templates,
    tools::{Points, Tool, MEASURE},
    Drawing, Kind,
};
use crate::layout::Ids;
use serde_json::{Map, Value};

/// A press that moves farther than this draws with one stroke instead of two clicks.
const STROKE: f64 = 10.0;
/// Another drawing's point catches the pointer this near.
const SNAP: f64 = 8.0;
const MOST_STEPS: usize = 100;
const MOST_POINTS: usize = 4_000;
const PASTE_BARS: f64 = 3.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Magnet {
    #[default]
    Off,
    /// Only near an open, high, low or close.
    Weak,
    Strong,
}

impl Magnet {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Weak,
            Self::Weak => Self::Strong,
            Self::Strong => Self::Off,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "none",
            Self::Weak => "weak",
            Self::Strong => "strong",
        }
    }

    pub fn of(name: &str) -> Self {
        match name {
            "weak" => Self::Weak,
            "strong" => Self::Strong,
            _ => Self::Off,
        }
    }

    fn reach(self) -> f64 {
        match self {
            // The price stays, but the point remembers its candle.
            Self::Off => 2.0,
            Self::Weak => 14.0,
            Self::Strong => f64::INFINITY,
        }
    }
}

/// What the pointer looks like on the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Free,
    Hand,
    Grabbing,
}

#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    pub at: Pt,
    pub shift: bool,
    pub finger: bool,
}

struct Placing {
    tool: Tool,
    id: String,
    points: Vec<Anchor>,
    /// Where the next point would go.
    next: Anchor,
    pressed: Pt,
    held: bool,
    /// A measurement with Shift, without choosing the tool.
    passing: bool,
}

impl Placing {
    /// The points so far with the one under the pointer.
    fn preview(&self) -> Vec<Anchor> {
        let mut points = self.points.clone();
        if self.tool.points != Points::Freehand {
            points.push(self.next.clone());
        }
        points
    }
}

struct Drag {
    grip: Grip,
    from: Pt,
    before: Vec<Drawing>,
    /// The one under the pointer; the others of the choice follow it.
    main: usize,
    moved: bool,
}

#[derive(Default)]
pub struct Board {
    drawings: Vec<Drawing>,
    shapes: Vec<Shape>,
    chosen: Vec<String>,
    under: Option<String>,
    tool: Option<Tool>,
    hover_anchor: Option<Anchor>,
    /// A tool stays after a drawing is finished.
    pub stay: bool,
    pub magnet: Magnet,
    /// All of them are out of sight, and the pointer finds none.
    pub hidden: bool,
    placing: Option<Placing>,
    measured: Option<Drawing>,
    drag: Option<Drag>,
    past: Vec<Vec<Mutation>>,
    future: Vec<Vec<Mutation>>,
    copied: Vec<Drawing>,
    styles: Map<String, Value>,
    watch: alerts::Watch,
    /// The field the last step gave another look, which the next such change joins.
    styled: Option<String>,
    changes: Vec<Mutation>,
    /// A text that was just placed and has no words yet.
    draft: Option<String>,
    editing: Option<String>,
    /// Its words are being edited directly on the chart right now: `(id, live_text)`.
    typed: Option<String>,
    live_text: Option<(String, String)>,
    placeholder: &'static str,
    /// Ctrl is held: a press adds to the choice or starts a box, like on other charts.
    pub ctrl: bool,
    /// The box being pulled with Ctrl, from where it began to where the pointer is.
    marquee: Option<(Pt, Pt)>,
}

impl Board {
    /// The box being pulled to choose drawings, if any.
    pub fn marquee(&self) -> Option<(Pt, Pt)> {
        self.marquee
    }

    /// How many would be chosen if the box were let go now.
    pub fn marquee_count(&self) -> usize {
        let Some((from, to)) = self.marquee else {
            return 0;
        };
        let caught = self.shapes.iter().filter(|one| one.inside_box(from, to));
        let fresh = caught.filter(|one| !self.chosen.contains(&one.id)).count();
        self.chosen.len() + fresh
    }

    pub fn drawings(&self) -> &[Drawing] {
        &self.drawings
    }

    pub fn get(&self, id: &str) -> Option<&Drawing> {
        self.drawings
            .iter()
            .find(|one| one.id() == id)
            .or_else(|| self.measured.as_ref().filter(|one| one.id() == id))
    }

    pub fn tool(&self) -> Option<Tool> {
        self.tool
    }

    pub fn chosen(&self) -> Vec<&Drawing> {
        if self.chosen.is_empty() {
            return self.measured.iter().collect();
        }
        self.chosen.iter().filter_map(|id| self.get(id)).collect()
    }

    /// Whether the pointer draws or moves something right now.
    pub fn is_busy(&self) -> bool {
        self.placing.is_some() || self.drag.is_some()
    }

    /// Whether a press it took still has something to do while it moves: a drawing to
    /// place or drag, a box to choose with, a tool. A press that only chose (a locked
    /// drawing, Ctrl or Shift on one) has nothing more, so its drag can pan the chart.
    pub fn holds_press(&self) -> bool {
        self.placing.is_some()
            || self.drag.is_some()
            || self.marquee.is_some()
            || self.tool.is_some()
    }

    /// Nothing is drawn or measured.
    pub fn is_calm(&self) -> bool {
        self.placing.is_none() && self.measured.is_none() && self.marquee.is_none()
    }

    /// The drawing as it was painted last.
    pub fn shape(&self, id: &str) -> Option<&Shape> {
        self.shapes.iter().find(|one| one.id == id)
    }

    pub fn set_tool(&mut self, tool: Option<Tool>) {
        self.hover_anchor = None;
        self.placing = None;
        self.measured = None;
        self.tool = tool;
        if tool.is_some() {
            self.chosen.clear();
        }
    }

    pub fn styles(&self) -> &Map<String, Value> {
        &self.styles
    }

    pub fn set_styles(&mut self, styles: Map<String, Value>) {
        self.styles = styles;
    }

    /// What changed since the last call.
    pub fn take_changes(&mut self) -> Vec<Mutation> {
        std::mem::take(&mut self.changes)
    }

    /// A text that wants its words typed.
    pub fn take_editing(&mut self) -> Option<String> {
        let id = self.editing.take()?;
        self.typed = Some(id.clone());
        Some(id)
    }

    /// Another symbol: nothing of the old one stays.
    pub fn open(&mut self, drawings: Vec<Drawing>) {
        let board = std::mem::take(self);
        *self = Self {
            drawings,
            tool: board.tool,
            stay: board.stay,
            magnet: board.magnet,
            hidden: board.hidden,
            copied: board.copied,
            styles: board.styles,
            changes: board.changes,
            ..Self::default()
        };
    }

    /// The same symbol as another chart or device has it now. What a hand holds stays.
    pub fn replace(&mut self, mut drawings: Vec<Drawing>) {
        let held = self.drag.iter().flat_map(|drag| &drag.before);
        let held = held.map(Drawing::id).chain(self.draft.as_deref());
        for id in held {
            let Some(own) = self.get(id) else {
                continue;
            };
            match drawings.iter_mut().find(|one| one.id() == id) {
                Some(one) => *one = own.clone(),
                None => drawings.push(own.clone()),
            }
        }
        self.drawings = drawings;
        let drawings = &self.drawings;
        self.chosen
            .retain(|id| drawings.iter().any(|one| one.id() == id));
    }

    pub fn set_placeholder(&mut self, placeholder: &'static str) {
        self.placeholder = placeholder;
    }

    pub fn set_live_text(&mut self, id: &str, text: &str) {
        self.typed = Some(id.to_string());
        self.live_text = Some((id.to_string(), text.to_string()));
    }

    pub fn clear_live_text(&mut self) {
        self.typed = None;
        self.live_text = None;
    }

    /// Everything to paint, the topmost last.
    pub fn show(&mut self, plane: &Plane, measure: &mut Measure) -> &[Shape] {
        // While a box is pulled, what it would catch already shows chosen.
        let boxed: Vec<String> = match self.marquee {
            Some((from, to)) => self
                .shapes
                .iter()
                .filter(|one| one.inside_box(from, to))
                .map(|one| one.id.clone())
                .collect(),
            None => Vec::new(),
        };
        self.shapes.clear();
        if self.hidden {
            return &self.shapes;
        }
        for drawing in &self.drawings {
            if !drawing.is_on(plane.timeframe) {
                continue;
            }
            let editing = self.typed.as_deref() == Some(drawing.id());
            let chosen = self
                .chosen
                .iter()
                .chain(&boxed)
                .any(|id| id == drawing.id());
            let looks = Looks {
                active: chosen || self.under.as_deref() == Some(drawing.id()),
                chosen,
                hover_only: false,
                editing,
                placeholder: self.placeholder,
            };
            if editing {
                let mut live = drawing.clone();
                if let Some((_, text)) =
                    self.live_text.as_ref().filter(|(id, _)| id == drawing.id())
                {
                    live.set("text", text.as_str());
                    if matches!(
                        live.kind(),
                        Kind::InfoLine | Kind::TrendAngle | Kind::HorizontalRay | Kind::CrossLine
                    ) {
                        live.set_in("toolOptions", "text", text.as_str());
                    }
                }
                self.shapes.extend(Shape::of(&live, plane, looks, measure));
            } else {
                self.shapes
                    .extend(Shape::of(drawing, plane, looks, measure));
            }
        }
        &self.shapes
    }

    /// Where a drawing lies, painted or not.
    pub fn place_of(&self, plane: &Plane, id: &str) -> Option<Zone> {
        let looks = Looks {
            active: true,
            chosen: true,
            ..Looks::default()
        };
        let mut measure = |text: &str, size: f64, _| text.chars().count() as f64 * size * 0.5;
        Shape::of(self.get(id)?, plane, looks, &mut measure)?.extent()
    }

    /// What is being drawn, and a measurement that is never kept.
    pub fn preview(&self, plane: &Plane, measure: &mut Measure) -> Option<Shape> {
        let drawing = match &self.placing {
            Some(placing) => self.build(placing, &placing.preview(), plane),
            None => {
                if let (Some(tool), Some(anchor)) = (self.tool, self.hover_anchor.clone()) {
                    // Before the first point only a knob shows where it would go: a whole
                    // tool squeezed under the pointer looks broken.
                    let style = templates::default_for(&self.styles, tool);
                    let one = build::new(
                        tool,
                        "hover-preview",
                        std::slice::from_ref(&anchor),
                        plane,
                        style.as_ref(),
                    );
                    let x = plane.place_of(&anchor, None)?;
                    let at = Pt {
                        x,
                        y: plane.y_of(anchor.price),
                    };
                    return Some(Shape::point("hover-preview", at, one.ink()));
                } else {
                    self.measured.clone()?
                }
            }
        };
        let looks = Looks {
            active: true,
            chosen: true,
            ..Looks::default()
        };
        Shape::of(&drawing, plane, looks, measure)
    }

    /// A drawing of `tool` through `points` (time, price), exactly as the tool would make it
    /// with this chart's styles; it is not put on the board.
    pub fn sketch(&self, tool: Tool, id: &str, points: &[(f64, f64)], plane: &Plane) -> Drawing {
        let anchors: Vec<Anchor> = points
            .iter()
            .map(|(time, price)| Anchor::new(*time, *price))
            .collect();
        let style = templates::default_for(&self.styles, tool);
        build::new(tool, id, &anchors, plane, style.as_ref())
    }

    fn build(&self, placing: &Placing, points: &[Anchor], plane: &Plane) -> Drawing {
        let style = templates::default_for(&self.styles, placing.tool);
        build::new(placing.tool, &placing.id, points, plane, style.as_ref())
    }

    fn hit(&self, pointer: Pointer) -> Option<(String, Grip)> {
        // What is chosen goes first: its knobs may lie under another drawing.
        let found = |chosen: bool| {
            let mut shapes = self.shapes.iter().rev();
            shapes.find_map(|shape| {
                if chosen && !self.chosen.contains(&shape.id) {
                    return None;
                }
                let grip = shape.hit(pointer.at, pointer.finger)?;
                (!chosen || grip != Grip::Body).then(|| (shape.id.clone(), grip))
            })
        };
        found(true).or_else(|| found(false))
    }

    /// The drawing under a place.
    pub fn at(&self, at: Pt, finger: bool) -> Option<&str> {
        let pointer = Pointer {
            at,
            shift: false,
            finger,
        };
        let (id, _) = self.hit(pointer)?;
        self.drawings
            .iter()
            .map(Drawing::id)
            .find(|one| **one == id)
    }

    /// The place as a point in time and price, caught by other drawings and by candles.
    fn point(&self, plane: &Plane, at: Pt, around: Option<Pt>) -> Option<Anchor> {
        if let Some(around) = around {
            return plane.point_at(at.turned(around));
        }
        for shape in &self.shapes {
            let moving = self.drag.iter().flat_map(|drag| &drag.before);
            if moving.map(Drawing::id).any(|id| id == shape.id) {
                continue;
            }
            let Some(drawing) = self.get(&shape.id) else {
                continue;
            };
            if drawing
                .word("pathKind")
                .is_some_and(|kind| kind != "polyline")
            {
                continue;
            }
            let points = match drawing.kind() {
                Kind::Path => path_of(drawing),
                _ => TimeKey::ALL
                    .into_iter()
                    .filter_map(|key| anchor_of(drawing, key))
                    .collect(),
            };
            let created = drawing.word("createdTf");
            let near = points.into_iter().find(|one| {
                let x = plane.place_of(one, created);
                x.is_some_and(|x| {
                    at.to(Pt {
                        x,
                        y: plane.y_of(one.price),
                    }) <= SNAP
                })
            });
            if near.is_some() {
                return near;
            }
        }
        Some(self.magnetised(plane, plane.point_at(at)?, at.y))
    }

    /// The far side of a channel being drawn: right under the pointer, as far from the line as
    /// the pointer is where it is, with no magnet and no candle steps to make it jump.
    fn channel_side(&self, plane: &Plane, at: Pt) -> Option<Anchor> {
        let placing = self.placing.as_ref()?;
        if placing.tool.id != "channel" || placing.points.len() != 2 {
            return None;
        }
        let (first, second) = (&placing.points[0], &placing.points[1]);
        let (x1, x2) = (plane.x_of(first.time)?, plane.x_of(second.time)?);
        let (y1, y2) = (plane.y_of(first.price), plane.y_of(second.price));
        let on_line = match (x2 - x1).abs() > f64::EPSILON {
            true => y1 + (y2 - y1) * (at.x - x1) / (x2 - x1),
            false => y2,
        };
        let away = plane.price_at(at.y) - plane.price_at(on_line);
        // On the first point's time the line is at the first price, so the distance stays as is.
        Some(Anchor::new(first.time, first.price + away))
    }

    fn magnetised(&self, plane: &Plane, point: Anchor, y: f64) -> Anchor {
        let index = plane.first_from(point.time);
        let candle = plane.candles.get(index);
        let Some(candle) = candle.filter(|one| one.time.value() as f64 == point.time) else {
            return point;
        };
        let nearest = Field::ALL
            .into_iter()
            .map(|field| (field, (plane.y_of(field.of(candle)) - y).abs()))
            .filter(|(_, away)| *away < self.magnet.reach())
            .min_by(|one, other| one.1.total_cmp(&other.1));
        let Some((field, _)) = nearest else {
            return point;
        };
        let value = field.of(candle);
        let price = match self.magnet {
            Magnet::Off => point.price,
            _ => value,
        };
        Anchor {
            time: point.time,
            price,
            origin: Some(Origin {
                time: point.time,
                end: end_of(plane, index),
                field,
                value,
                price,
            }),
        }
    }

    /// The point a line turns around while Shift is down.
    fn centre(&self, plane: &Plane, pointer: Pointer) -> Option<Pt> {
        if !pointer.shift {
            return None;
        }
        let (drawing, key) = match (&self.placing, &self.drag) {
            (Some(placing), _) if placing.tool.id == "trendline" => {
                let first = placing.points.first()?;
                let x = plane.x_of(first.time)?;
                return Some(Pt {
                    x,
                    y: plane.y_of(first.price),
                });
            }
            (None, Some(drag)) => match drag.grip {
                Grip::Point(Some(TimeKey::First), Some(_)) => {
                    (&drag.before[drag.main], TimeKey::Second)
                }
                Grip::Point(Some(TimeKey::Second), Some(_)) => {
                    (&drag.before[drag.main], TimeKey::First)
                }
                _ => return None,
            },
            _ => return None,
        };
        if drawing.kind() != Kind::Trendline {
            return None;
        }
        let anchor = anchor_of(drawing, key)?;
        let x = plane.place_of(&anchor, drawing.word("createdTf"))?;
        Some(Pt {
            x,
            y: plane.y_of(anchor.price),
        })
    }

    /// Whether the board takes the press. If not, it belongs to the chart.
    pub fn press(&mut self, plane: &Plane, pointer: Pointer, ids: &mut Ids) -> bool {
        self.hover_anchor = None;
        self.measured = None;
        // A measurement begun with Shift and left half-way ends when Shift is no longer held:
        // the press goes back to the chart instead of finishing a ruler nobody asked for.
        let passing = self.placing.as_ref().is_some_and(|one| one.passing);
        if passing && !pointer.shift && self.tool.is_none() {
            self.placing = None;
        }
        if self.placing.is_some() || self.tool.is_some() {
            self.place(plane, pointer, ids);
            return true;
        }
        let Some((id, grip)) = self.hit(pointer) else {
            // Ctrl is held on a keyboard, so this is a mouse or a tablet with one: box to choose.
            // With nothing on the chart to choose, the press pans as usual.
            if self.ctrl && !self.shapes.is_empty() {
                self.marquee = Some((pointer.at, pointer.at));
                return true;
            }
            if pointer.shift {
                self.begin(MEASURE, plane, pointer, ids, true);
                return true;
            }
            self.chosen.clear();
            return false;
        };
        if pointer.shift || self.ctrl {
            match self.chosen.iter().position(|one| *one == id) {
                Some(at) => drop(self.chosen.remove(at)),
                None => self.chosen.push(id),
            }
            return true;
        }
        if !self.chosen.contains(&id) {
            self.chosen = vec![id.clone()];
        }
        let group = grip == Grip::Body && self.chosen.len() > 1;
        let moving = |one: &&Drawing| {
            let own = one.id() == id;
            !one.is_locked() && (own || group && self.chosen.iter().any(|id| id == one.id()))
        };
        let before: Vec<Drawing> = self.drawings.iter().filter(moving).cloned().collect();
        if let Some(main) = before.iter().position(|one| one.id() == id) {
            self.drag = Some(Drag {
                grip,
                from: pointer.at,
                before,
                main,
                moved: false,
            });
        }
        true
    }

    fn begin(&mut self, tool: Tool, plane: &Plane, pointer: Pointer, ids: &mut Ids, passing: bool) {
        let Some(first) = self.point(plane, pointer.at, None) else {
            return;
        };
        self.placing = Some(Placing {
            tool,
            id: ids.create(),
            points: vec![first.clone()],
            next: first,
            pressed: pointer.at,
            held: true,
            passing,
        });
        if tool.points == Points::One {
            self.commit(plane);
        }
    }

    fn place(&mut self, plane: &Plane, pointer: Pointer, ids: &mut Ids) {
        let Some(placing) = &self.placing else {
            if let Some(tool) = self.tool {
                self.begin(tool, plane, pointer, ids, false);
            }
            return;
        };
        let (tool, count) = (placing.tool, placing.points.len());
        let around = self.centre(plane, pointer);
        if tool.id == "polyline" && count > 2 {
            let first = placing.points.first().and_then(|first| {
                let x = plane.x_of(first.time)?;
                Some(Pt {
                    x,
                    y: plane.y_of(first.price),
                })
            });
            if first.is_some_and(|first| first.to(pointer.at) <= SNAP) {
                self.commit(plane);
                return;
            }
        }
        let point = match self.channel_side(plane, pointer.at) {
            Some(side) => Some(side),
            None => self.point(plane, pointer.at, around),
        };
        let Some(point) = point else {
            return;
        };
        if let Some(placing) = &mut self.placing {
            placing.points.push(point.clone());
            placing.next = point;
            placing.pressed = pointer.at;
            placing.held = true;
        }
        self.commit_full(plane);
    }

    /// Finishes the drawing once it has all the points it asks for.
    fn commit_full(&mut self, plane: &Plane) {
        let Some(placing) = &self.placing else {
            return;
        };
        let full = match placing.tool.points {
            Points::One => 1,
            Points::Two => 2,
            Points::Three => 3,
            Points::Path(Some(count)) => count,
            Points::Path(None) | Points::Freehand => return,
        };
        if placing.points.len() >= full {
            self.commit(plane);
        }
    }

    fn commit(&mut self, plane: &Plane) {
        let Some(mut placing) = self.placing.take() else {
            return;
        };
        let least = match placing.tool.points {
            Points::One => 1,
            Points::Two | Points::Freehand => 2,
            Points::Three => 3,
            Points::Path(count) => {
                // The second press of a double click puts a point twice.
                placing.points.dedup();
                count.unwrap_or(if placing.tool.id == "polyline" { 3 } else { 2 })
            }
        };
        if placing.points.len() < least {
            return;
        }
        let mut drawing = self.build(&placing, &placing.points, plane);
        if placing.tool == MEASURE {
            self.measured = Some(drawing);
            if !placing.passing && !self.stay {
                self.tool = None;
            }
            return;
        }
        let top = self.drawings.iter().filter_map(|one| one.number("zIndex"));
        if let Some(top) = top.max_by(f64::total_cmp) {
            drawing.set("zIndex", number(top + 1.0));
        }
        let id = placing.id;
        if drawing.kind() == Kind::Text {
            self.drawings.push(drawing);
            self.draft = Some(id.clone());
            self.editing = Some(id.clone());
        } else {
            self.apply(vec![Mutation {
                id: id.clone(),
                before: None,
                after: Some(drawing),
            }]);
        }
        if !self.stay {
            self.tool = None;
        }
        self.chosen = vec![id];
    }

    /// The pointer moves; `down` is whether it is held.
    pub fn glide(&mut self, plane: &Plane, pointer: Pointer, down: bool) -> Cursor {
        if let Some((from, _)) = self.marquee {
            if down {
                self.marquee = Some((from, pointer.at));
            }
            return Cursor::Free;
        }
        if self.placing.is_some() {
            let freehand = self
                .placing
                .as_ref()
                .is_some_and(|one| one.tool.points == Points::Freehand);
            if freehand && down {
                self.freehand(plane, pointer.at);
                return Cursor::Free;
            }
            let around = self.centre(plane, pointer);
            let next = match self.channel_side(plane, pointer.at) {
                Some(side) => Some(side),
                None => self.point(plane, pointer.at, around),
            };
            if let (Some(placing), Some(next)) = (&mut self.placing, next) {
                placing.next = next;
            }
            return Cursor::Free;
        }
        if self.drag.is_some() {
            self.pull(plane, pointer);
            return Cursor::Grabbing;
        }
        if self.tool.is_some() {
            self.hover_anchor = self.point(plane, pointer.at, None);
            return Cursor::Free;
        }
        self.under = self.hit(pointer).map(|(id, _)| id);
        match self.under {
            Some(_) => Cursor::Hand,
            None => Cursor::Free,
        }
    }

    pub fn leave(&mut self) {
        self.hover_anchor = None;
        self.under = None;
    }

    fn freehand(&mut self, plane: &Plane, at: Pt) {
        let (Some(time), Some(placing)) = (plane.moment_at(at.x), &mut self.placing) else {
            return;
        };
        if placing.pressed.to(at) >= 2.0 && placing.points.len() < MOST_POINTS {
            placing.pressed = at;
            let point = Anchor::new(time.round(), plane.price_at(at.y));
            placing.points.push(point);
        }
    }

    fn pull(&mut self, plane: &Plane, pointer: Pointer) {
        let around = self.centre(plane, pointer);
        let Some(drag) = &self.drag else {
            return;
        };
        // A press that trembles is a click.
        if !drag.moved && drag.from.to(pointer.at) < 2.0 {
            return;
        }
        let Some(at) = self.point(plane, pointer.at, around) else {
            return;
        };
        let way = (drag.from, pointer.at);
        let by = (way.1.x - way.0.x, way.1.y - way.0.y);
        let moved: Vec<Drawing> = drag
            .before
            .iter()
            .enumerate()
            .filter_map(|(index, one)| match index == drag.main {
                true => edit::drag(one, plane, drag.grip, way, &at),
                false => edit::shift(one, plane, by),
            })
            .collect();
        for one in moved {
            self.put(one);
        }
        if let Some(drag) = &mut self.drag {
            drag.moved = true;
        }
    }

    fn put(&mut self, drawing: Drawing) {
        match self
            .drawings
            .iter_mut()
            .find(|one| one.id() == drawing.id())
        {
            Some(one) => *one = drawing,
            None => self.drawings.push(drawing),
        }
    }

    pub fn release(&mut self, plane: &Plane, pointer: Pointer) {
        if let Some((from, _)) = self.marquee.take() {
            let to = pointer.at;
            let caught = self.shapes.iter().filter(|one| one.inside_box(from, to));
            let caught: Vec<String> = caught.map(|one| one.id.clone()).collect();
            for id in caught {
                if !self.chosen.contains(&id) {
                    self.chosen.push(id);
                }
            }
            return;
        }
        if let Some(drag) = self.drag.take() {
            if !drag.moved && drag.grip == Grip::Body {
                if let Some(main) = drag.before.get(drag.main) {
                    let id = main.id().to_string();
                    if main.has_words()
                        && self
                            .shapes
                            .iter()
                            .find(|one| one.id == id)
                            .is_some_and(|one| one.hits_text(pointer.at))
                    {
                        self.edit_text(&id);
                        return;
                    }
                }
            }
            let changes = drag.before.into_iter().filter_map(|before| {
                let after = self.get(before.id()).cloned();
                let id = before.id().to_string();
                let changed = after.is_some() && !equal(Some(&before), after.as_ref());
                changed.then_some(Mutation {
                    id,
                    before: Some(before),
                    after,
                })
            });
            let changes = changes.collect();
            self.record(changes);
            return;
        }
        let Some(placing) = &mut self.placing else {
            return;
        };
        if !std::mem::take(&mut placing.held) {
            return;
        }
        match placing.tool.points {
            Points::Freehand => self.commit(plane),
            // One stroke from the first point to the second. A channel takes three presses
            // (both ends of its line, then its side): a stroke there would end the line on a
            // finger's slide and leave one press to finish it.
            Points::Two | Points::Three
                if placing.points.len() == 1
                    && placing.tool.id != "channel"
                    && placing.pressed.to(pointer.at) >= STROKE =>
            {
                let around = self.centre(plane, pointer);
                let next = self.point(plane, pointer.at, around);
                if let (Some(placing), Some(next)) = (&mut self.placing, next) {
                    placing.points.push(next);
                }
                self.commit_full(plane);
            }
            _ => {}
        }
    }

    /// The gesture became another one, such as two fingers on the chart.
    pub fn cancel(&mut self) {
        self.placing = None;
        self.marquee = None;
        if let Some(drag) = self.drag.take() {
            for one in drag.before {
                self.put(one);
            }
        }
    }

    /// How many points the drawing being placed has so far (0 when none is).
    pub fn placed_points(&self) -> usize {
        self.placing.as_ref().map_or(0, |one| one.points.len())
    }

    /// Ends an open path. `false` when there is none.
    pub fn finish(&mut self, plane: &Plane) -> bool {
        let open = |one: &Placing| matches!(one.tool.points, Points::Path(None));
        let found = self.placing.as_ref().is_some_and(open);
        if found {
            self.commit(plane);
        }
        found
    }

    /// Takes back the last point of what is being drawn.
    pub fn unplace(&mut self) -> bool {
        let Some(placing) = &mut self.placing else {
            return false;
        };
        placing.points.pop();
        if placing.points.is_empty() {
            self.placing = None;
        }
        true
    }

    /// Leaves one thing after the other: the drawing begun, the tool, the choice.
    pub fn escape(&mut self) -> bool {
        if self.placing.take().is_some() || self.measured.take().is_some() {
            return true;
        }
        if self.tool.take().is_some() {
            return true;
        }
        let any = !self.chosen.is_empty();
        self.chosen.clear();
        any
    }

    pub fn choose(&mut self, id: &str) {
        self.chosen = self
            .get(id)
            .map(|one| one.id().to_string())
            .into_iter()
            .collect();
    }

    /// Types the words of a text; without any it is removed.
    pub fn edit_text(&mut self, id: &str) {
        if self.get(id).is_some_and(Drawing::has_words) {
            self.editing = Some(id.to_string());
        }
    }

    pub fn set_text(&mut self, id: &str, text: &str) {
        self.typed = None;
        self.live_text = None;
        let text = text.trim_end();
        let draft = self.draft.take_if(|one| one == id).is_some();
        let Some(at) = self.drawings.iter().position(|one| one.id() == id) else {
            return;
        };
        let before = self.drawings[at].clone();
        let mut after = before.clone();
        after.set("text", text);
        if matches!(
            before.kind(),
            Kind::InfoLine | Kind::TrendAngle | Kind::HorizontalRay | Kind::CrossLine
        ) {
            after.set_in("toolOptions", "text", text);
        }
        let keep = !text.trim().is_empty() || before.kind() != Kind::Text;
        if draft {
            self.drawings.remove(at);
        }
        self.apply(vec![Mutation {
            id: id.to_string(),
            before: (!draft).then_some(before),
            after: keep.then_some(after),
        }]);
        if draft && keep {
            self.choose(id);
        }
    }

    /// Remembers changes that are on the board already.
    fn record(&mut self, mut changes: Vec<Mutation>) {
        // A text not typed yet is only here: moving it is no change to save. It is saved,
        // where it was moved to, once it has words.
        if let Some(draft) = &self.draft {
            changes.retain(|one| one.id != *draft);
        }
        if changes.is_empty() {
            return;
        }
        self.styled = None;
        self.changes.extend(changes.iter().cloned());
        self.past.push(changes);
        self.future.clear();
        if self.past.len() > MOST_STEPS {
            self.past.remove(0);
        }
    }

    fn apply(&mut self, mut changes: Vec<Mutation>) {
        changes.retain(|one| !equal(one.before.as_ref(), one.after.as_ref()));
        for one in &changes {
            self.perform(one);
        }
        self.record(changes);
    }

    fn perform(&mut self, change: &Mutation) {
        match &change.after {
            Some(after) => self.put(after.clone()),
            None => {
                self.drawings.retain(|one| one.id() != change.id);
                self.chosen.retain(|id| *id != change.id);
            }
        }
        super::in_order(&mut self.drawings);
    }

    /// Takes the last step back. Only what it changed changes back.
    pub fn undo(&mut self) -> bool {
        let Some(step) = self.past.pop() else {
            return false;
        };
        let back: Vec<Mutation> = step.iter().rev().map(Mutation::back).collect();
        self.step(&back);
        self.future.push(step);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(step) = self.future.pop() else {
            return false;
        };
        self.step(&step);
        self.past.push(step);
        true
    }

    fn step(&mut self, changes: &[Mutation]) {
        for one in changes {
            let mut one = one.clone();
            // It may have changed on another device since.
            one.before = self.get(&one.id).cloned();
            self.perform(&one);
            self.changes.push(one);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Changes every chosen drawing that is not locked.
    fn each(&mut self, change: impl Fn(&Drawing) -> Option<Drawing>) {
        let chosen = self.chosen();
        let changes = chosen.into_iter().filter(|one| !one.is_locked());
        let changes = changes.filter_map(|one| {
            Some(Mutation {
                id: one.id().to_string(),
                before: Some(one.clone()),
                after: Some(change(one)?),
            })
        });
        let changes = changes.collect();
        self.apply(changes);
    }

    pub fn delete(&mut self) -> bool {
        let chosen = self.chosen();
        let gone = chosen.into_iter().filter(|one| !one.is_locked());
        let gone: Vec<Mutation> = gone.map(removal).collect();
        let any = !gone.is_empty();
        self.apply(gone);
        any
    }

    /// Removes everything of this symbol; taking back brings it again.
    pub fn clear(&mut self) {
        let all = self.drawings.iter().map(removal).collect();
        self.apply(all);
    }

    /// Adds multiple drawings in one atomic batch (one undo entry, one persistence save).
    pub fn add_batch(&mut self, items: Vec<Drawing>) {
        let changes: Vec<Mutation> = items
            .into_iter()
            .map(|drawing| Mutation {
                id: drawing.id().to_string(),
                before: None,
                after: Some(drawing),
            })
            .collect();
        self.apply(changes);
    }

    /// Applies an explicit list of mutations in one atomic batch.
    pub fn apply_mutations(&mut self, changes: Vec<Mutation>) {
        self.apply(changes);
    }

    /// Removes drawings matching `ids` in one atomic batch, skipping locked ones.
    pub fn remove_ids(&mut self, ids: &[String]) -> usize {
        let gone: Vec<Mutation> = self
            .drawings
            .iter()
            .filter(|one| !one.is_locked() && ids.iter().any(|id| id == one.id()))
            .map(removal)
            .collect();
        let count = gone.len();
        self.apply(gone);
        count
    }

    /// Moves what is chosen by so many points.
    pub fn nudge(&mut self, plane: &Plane, dx: f64, dy: f64) -> bool {
        if self.chosen.is_empty() {
            return false;
        }
        // Sideways it goes from candle to candle.
        let dx = dx * (plane.view.spacing.max(1.0));
        self.each(|one| edit::shift(one, plane, (dx, dy)));
        true
    }

    pub fn copy(&mut self) -> bool {
        self.copied = self.chosen().into_iter().cloned().collect();
        !self.copied.is_empty()
    }

    pub fn paste(&mut self, plane: &Plane, ids: &mut Ids) -> bool {
        let by = (PASTE_BARS * plane.view.spacing, 0.0);
        let lower = (0.0, 16.0);
        let added = self.copied.iter().filter_map(|one| {
            let by = match one.kind() {
                Kind::Horizontal => lower,
                _ => by,
            };
            let mut copy = edit::shift(one, plane, by)?;
            let id = ids.create();
            copy.set("id", id.as_str());
            copy.set("createdTf", plane.timeframe);
            copy.remove("locked");
            Some(Mutation {
                id,
                before: None,
                after: Some(copy),
            })
        });
        let added: Vec<Mutation> = added.collect();
        let chosen: Vec<String> = added.iter().map(|one| one.id.clone()).collect();
        // The next copy goes on from this one.
        self.copied = added.iter().filter_map(|one| one.after.clone()).collect();
        self.apply(added);
        let any = !chosen.is_empty();
        if any {
            self.chosen = chosen;
        }
        any
    }

    pub fn duplicate(&mut self, plane: &Plane, ids: &mut Ids) -> bool {
        let copied = std::mem::take(&mut self.copied);
        let done = self.copy() && self.paste(plane, ids);
        self.copied = copied;
        done
    }

    /// Above or below every other drawing.
    pub fn raise(&mut self, front: bool) {
        let order = |one: &Drawing| one.number("zIndex").unwrap_or(0.0);
        let all = self.drawings.iter().map(order);
        let edge = match front {
            true => all.fold(0.0, f64::max) + 1.0,
            false => all.fold(0.0, f64::min) - 1.0,
        };
        self.set_chosen("zIndex", number(edge));
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.set_chosen("locked", locked.into());
    }

    /// Lines that can tell of a crossing begin to, or stop.
    pub fn toggle_alert(&mut self) {
        let able = |one: &&Drawing| alerts::can_alert(one);
        let chosen: Vec<_> = self.chosen().into_iter().filter(able).collect();
        let told = chosen.iter().all(|one| one.flag("alertEnabled", false));
        let changes = chosen.into_iter().map(|one| {
            let mut after = one.clone();
            after.set("alertEnabled", !told);
            Mutation {
                id: one.id().to_string(),
                before: Some(one.clone()),
                after: Some(after),
            }
        });
        let changes = changes.collect();
        self.apply(changes);
    }

    /// A horizontal line that tells, as the old app draws it.
    pub fn add_alert(&mut self, price: f64, plane: &Plane, ids: &mut Ids) {
        let Some(tool) = Tool::of("horizontal") else {
            return;
        };
        let id = ids.create();
        let at = Anchor::new(0.0, price);
        let mut line = build::new(tool, &id, &[at], plane, None);
        line.set("alertEnabled", true);
        self.apply(vec![Mutation {
            id,
            before: None,
            after: Some(line),
        }]);
    }

    /// The lines that this price crossed.
    pub fn watch(&mut self, price: f64, now: f64) -> Vec<String> {
        self.watch.see(&self.drawings, price, now)
    }

    pub fn hide_chosen(&mut self) {
        self.set_chosen("hidden", true.into());
        self.chosen.clear();
    }

    /// Sets a field of every chosen drawing, locked or not.
    pub fn set_chosen(&mut self, key: &str, value: Value) {
        let changes = self.chosen().into_iter().map(|one| {
            let mut after = one.clone();
            after.set(key, value.clone());
            Mutation {
                id: one.id().to_string(),
                before: Some(one.clone()),
                after: Some(after),
            }
        });
        let changes = changes.collect();
        self.apply(changes);
    }

    /// Updates current-bar projection on chosen drawings that support it.
    pub fn set_current_bar_extension(&mut self, enabled: bool, bars: u32) {
        // Only these drawings: the next one of the tool starts without it.
        let changes = self
            .chosen()
            .into_iter()
            .filter(|one| one.supports_current_bar_extension())
            .map(|one| {
                let mut after = one.clone();
                after.set_current_bar_extension(enabled, bars);
                Mutation {
                    id: one.id().to_string(),
                    before: Some(one.clone()),
                    after: Some(after),
                }
            })
            .collect();
        self.apply(changes);
    }

    /// Another look for what is chosen; the next drawing of the same tool begins with it.
    pub fn style(&mut self, key: &str, value: Value) {
        for tool in self
            .chosen()
            .into_iter()
            .filter_map(Tool::made)
            .collect::<Vec<_>>()
        {
            let own = self.styles.entry(tool.id).or_insert(Value::Null);
            if !own.is_object() {
                *own = Value::Object(Map::new());
            }
            own[key] = value.clone();
        }
        let (steps, joins) = (self.past.len(), self.styled.as_deref() == Some(key));
        self.each(|one| {
            let mut next = one.clone();
            next.set(key, value.clone());
            if key == "color" && one.kind().is_fib() {
                next.set_in("fibSettings", "trendColor", value.clone());
            }
            // A note shows these, not the colour of the drawing.
            if key == "color" && matches!(one.kind(), Kind::Note | Kind::PriceNote) {
                for part in ["backgroundColor", "lineColor"] {
                    next.set_in("noteSettings", part, value.clone());
                }
            }
            if key == "textColor" && matches!(one.kind(), Kind::Note | Kind::PriceNote) {
                next.set_in("noteSettings", "textColor", value.clone());
            }
            if matches!(
                key,
                "textColor" | "fontSize" | "bold" | "textAlign" | "textPosition"
            ) && matches!(
                one.kind(),
                Kind::InfoLine | Kind::TrendAngle | Kind::HorizontalRay | Kind::CrossLine
            ) {
                let mapped = if key == "textPosition" {
                    match value.as_str() {
                        Some("above") => Value::String("top".into()),
                        Some("below") => Value::String("bottom".into()),
                        _ => value.clone(),
                    }
                } else {
                    value.clone()
                };
                next.set_in("toolOptions", key, mapped);
            }
            if key == "textAlign" && matches!(one.kind(), Kind::Note | Kind::PriceNote) {
                next.set_in("noteSettings", "textAlign", value.clone());
            }
            Some(next)
        });
        if self.chosen.is_empty() {
            if let Some(measured) = &mut self.measured {
                measured.set(key, value);
            }
        } else {
            let ids: Vec<String> = self.chosen.clone();
            for id in ids {
                self.keep_look(&id);
            }
        }
        if self.past.len() > steps {
            if joins {
                self.join_steps();
            }
            self.styled = Some(key.to_string());
        }
    }

    /// Another value in the settings of a drawing, locked or not.
    pub fn change(&mut self, id: &str, path: &str, value: Value) {
        if let Some(measured) = self.measured.as_mut().filter(|one| one.id() == id) {
            settings::put(measured, path, value.clone());
            let own = self.styles.entry("measure").or_insert(Value::Null);
            if !own.is_object() {
                *own = Value::Object(Map::new());
            }
            if let Some(root) = path.split('/').next() {
                if let Some(updated) = measured.get(root).cloned() {
                    own[root] = updated;
                }
            }
            return;
        }
        if let Some(mut one) = self.get(id).cloned() {
            settings::put(&mut one, path, value);
            self.renew(one, path);
        }
    }

    /// A drawing as its settings made it. Changes of one thing in a row are one step back.
    pub fn renew(&mut self, drawing: Drawing, what: &str) {
        let steps = self.past.len();
        let id = drawing.id().to_string();
        let name = format!("{id}/{what}");
        let joins = self.styled.as_deref() == Some(&name);
        self.alter(&id, |one| *one = drawing);
        self.keep_look(&id);
        if self.past.len() > steps {
            if joins {
                self.join_steps();
            }
            self.styled = Some(name);
        }
    }

    /// The next drawings of its tool look as this one.
    pub fn keep_look(&mut self, id: &str) {
        let Some(drawing) = self.get(id) else {
            return;
        };
        if let Some(tool) = Tool::made(drawing) {
            let look = templates::look(drawing);
            self.styles.insert(tool.id.into(), Value::Object(look));
        }
    }

    /// Puts a kept look on a drawing, or that of a new one.
    pub fn dress(&mut self, id: &str, style: Option<&Map<String, Value>>, plane: &Plane) {
        let Some(tool) = self.get(id).and_then(Tool::made) else {
            return;
        };
        let nowhere = [(); 4].map(|_| Anchor::new(0.0, 0.0));
        let fresh = build::new(tool, "", &nowhere, plane, None);
        self.alter(id, |one| templates::dress(one, &fresh, style));
    }

    fn alter(&mut self, id: &str, change: impl FnOnce(&mut Drawing)) {
        let Some(before) = self.get(id).cloned() else {
            return;
        };
        let mut after = before.clone();
        change(&mut after);
        self.apply(vec![Mutation {
            id: id.to_string(),
            before: Some(before),
            after: Some(after),
        }]);
    }

    /// Dragging over colours is one step back, not a hundred.
    fn join_steps(&mut self) {
        let Some(last) = self.past.pop() else {
            return;
        };
        let names =
            |step: &[Mutation]| -> Vec<String> { step.iter().map(|one| one.id.clone()).collect() };
        match self.past.last_mut() {
            Some(step) if names(step) == names(&last) => {
                for (one, newer) in step.iter_mut().zip(last) {
                    one.after = newer.after;
                }
            }
            _ => self.past.push(last),
        }
    }
}

fn removal(one: &Drawing) -> Mutation {
    Mutation {
        id: one.id().to_string(),
        before: Some(one.clone()),
        after: None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        geometry::pt,
        plane::tests::{candles, plane},
        shape::PriceKey,
    };
    use super::*;

    fn at(x: f64, y: f64) -> Pointer {
        Pointer {
            at: pt(x, y),
            shift: false,
            finger: false,
        }
    }

    struct Desk {
        board: Board,
        candles: Vec<crate::market::Candle>,
        ids: Ids,
    }

    impl Desk {
        fn new(tool: &str) -> Self {
            let mut board = Board::default();
            board.set_tool(Tool::of(tool));
            Self {
                board,
                candles: candles(),
                ids: Ids::new(1),
            }
        }

        fn stroke(&mut self, from: (f64, f64), to: (f64, f64)) -> bool {
            let plane = plane(&self.candles);
            let mut measure = |text: &str, size: f64, _| text.chars().count() as f64 * size * 0.6;
            self.board.show(&plane, &mut measure);
            let taken = self.board.press(&plane, at(from.0, from.1), &mut self.ids);
            self.board.glide(&plane, at(to.0, to.1), true);
            self.board.release(&plane, at(to.0, to.1));
            self.board.show(&plane, &mut measure);
            taken
        }

        fn click(&mut self, x: f64, y: f64) -> bool {
            self.stroke((x, y), (x, y))
        }

        fn number(&self, key: &str) -> f64 {
            self.board.drawings()[0].number(key).unwrap()
        }
    }

    #[test]
    fn two_clicks_or_one_stroke_draw_a_line() {
        let mut desk = Desk::new("trendline");
        assert!(desk.click(100.0, 50.0));
        assert!(desk.board.is_busy());
        assert!(desk.click(200.0, 150.0));
        assert_eq!(desk.board.drawings().len(), 1);
        assert_eq!(desk.board.tool(), None);
        assert_eq!(desk.number("time"), 60_600.0);
        assert_eq!(desk.number("price"), 150.0);
        assert_eq!(desk.number("price2"), 50.0);
        desk.board.set_tool(Tool::of("rectangle"));
        desk.stroke((300.0, 20.0), (400.0, 80.0));
        assert_eq!(desk.board.drawings().len(), 2);
        assert_eq!(desk.board.take_changes().len(), 2);
    }

    #[test]
    fn a_channel_is_its_line_then_the_side_under_the_pointer() {
        let mut desk = Desk::new("channel");
        desk.click(100.0, 50.0);
        desk.click(200.0, 150.0);
        assert!(desk.board.is_busy(), "the line alone does not finish it");
        // Halfway the line is at 100; the pointer is 30 below it, between candles too.
        let plane = plane(&desk.candles);
        desk.board.glide(&plane, at(153.0, 133.0), false);
        let mut measure = |text: &str, size: f64, _| text.chars().count() as f64 * size * 0.6;
        let preview = desk.board.preview(&plane, &mut measure);
        assert!(preview.is_some());
        desk.click(153.0, 133.0);
        assert_eq!(desk.board.drawings().len(), 1);
        assert_eq!(desk.number("price"), 150.0);
        assert_eq!(desk.number("price2"), 50.0);
        assert_eq!(desk.number("time3"), desk.number("time"));
        assert!((desk.number("price3") - 120.0).abs() < 1e-6);
    }

    #[test]
    fn a_channel_takes_three_presses_even_when_the_first_slides() {
        let mut desk = Desk::new("channel");
        desk.stroke((100.0, 50.0), (200.0, 150.0));
        assert!(desk.board.is_busy(), "a slide is not the line's second end");
        desk.click(200.0, 150.0);
        assert!(desk.board.is_busy(), "the line alone does not finish it");
        desk.click(153.0, 133.0);
        assert_eq!(desk.board.drawings().len(), 1);
    }

    #[test]
    fn a_press_beside_it_belongs_to_the_chart() {
        let mut desk = Desk::new("horizontal");
        desk.click(100.0, 50.0);
        assert!(!desk.click(100.0, 100.0));
        assert!(desk.board.chosen().is_empty());
        assert!(desk.stroke((500.0, 52.0), (600.0, 72.0)));
        assert_eq!(desk.number("price"), 128.0);
    }

    #[test]
    fn steps_go_back_and_forth() {
        let mut desk = Desk::new("trendline");
        desk.stroke((100.0, 50.0), (200.0, 150.0));
        // The whole line, one candle to the right and ten points down.
        desk.stroke((150.0, 100.0), (160.0, 110.0));
        assert_eq!(
            (desk.number("time"), desk.number("price")),
            (60_660.0, 140.0)
        );
        assert!(desk.board.undo());
        assert_eq!(desk.number("price"), 150.0);
        assert!(desk.board.undo() && !desk.board.undo());
        assert!(desk.board.drawings().is_empty());
        assert!(desk.board.redo() && desk.board.redo() && !desk.board.redo());
        assert_eq!(desk.number("price"), 140.0);
    }

    #[test]
    fn the_magnet_pulls_to_a_candle() {
        let mut desk = Desk::new("horizontal");
        desk.board.magnet = Magnet::Weak;
        desk.click(100.0, 85.0);
        assert_eq!(desk.number("price"), 110.0);
        desk.board.set_tool(Tool::of("trendline"));
        desk.board.magnet = Magnet::Strong;
        desk.stroke((100.0, 10.0), (300.0, 190.0));
        let line = &desk.board.drawings()[1];
        assert_eq!(line.number("price"), Some(110.0));
        assert_eq!(line.number("price2"), Some(90.0));
        assert_eq!(line.word("candleAnchors/time/field"), Some("high"));
    }

    #[test]
    fn pulling_the_end_of_a_ray_ends_it_there() {
        let mut desk = Desk::new("ray");
        desk.stroke((100.0, 100.0), (200.0, 90.0));
        // It reaches the edge of the plot at 1000, 10.
        desk.stroke((1_000.0, 10.0), (600.0, 60.0));
        let ray = &desk.board.drawings()[0];
        assert!(!ray.flag("extendRight", true));
        assert_eq!(ray.number("time2"), Some(63_600.0));
        assert_eq!(ray.number("price2"), Some(140.0));
    }

    #[test]
    fn a_path_ends_when_it_is_told() {
        let mut desk = Desk::new("path");
        for (x, y) in [(100.0, 50.0), (200.0, 90.0), (300.0, 40.0), (300.0, 40.0)] {
            desk.click(x, y);
        }
        assert!(desk.board.finish(&plane(&candles())));
        assert_eq!(path_of(&desk.board.drawings()[0]).len(), 3);
        desk.board.set_tool(Tool::of("abcd"));
        for x in [400.0, 450.0, 500.0, 550.0] {
            desk.click(x, 100.0 + x % 100.0);
        }
        assert_eq!(desk.board.drawings().len(), 2);
    }

    #[test]
    fn moving_a_text_before_typing_saves_nothing_until_it_has_words() {
        let mut desk = Desk::new("draft");
        desk.board.set_tool(Tool::of("text"));
        desk.click(100.0, 100.0);
        let id = desk.board.take_editing().unwrap();
        desk.stroke((100.0, 100.0), (160.0, 130.0));
        assert!(desk.board.take_changes().is_empty());
        desk.board.set_text(&id, "Hello");
        let changes = desk.board.take_changes();
        assert_eq!(changes.len(), 1);
        assert!(changes[0].before.is_none() && changes[0].after.is_some());
    }

    #[test]
    fn a_measurement_and_an_empty_text_are_not_kept() {
        let mut desk = Desk::new("measure");
        desk.stroke((100.0, 50.0), (200.0, 150.0));
        assert!(desk.board.measured.is_some() && desk.board.drawings().is_empty());
        desk.board.set_tool(Tool::of("text"));
        desk.click(100.0, 100.0);
        let id = desk.board.take_editing().unwrap();
        desk.board.set_text(&id, "  ");
        assert!(desk.board.drawings().is_empty() && desk.board.take_changes().is_empty());
        desk.board.set_tool(Tool::of("text"));
        desk.click(100.0, 100.0);
        let id = desk.board.take_editing().unwrap();
        desk.board.set_text(&id, "Hello");
        assert_eq!(desk.board.take_changes().len(), 1);
    }

    #[test]
    fn locked_ones_stay_where_they_are() {
        let mut desk = Desk::new("horizontal");
        desk.click(100.0, 50.0);
        desk.board.set_locked(true);
        desk.stroke((500.0, 50.0), (500.0, 90.0));
        assert_eq!(desk.number("price"), 150.0);
        assert!(!desk.board.delete());
        desk.board.set_locked(false);
        assert!(desk.board.delete());
    }

    #[test]
    fn copies_have_their_own_names_and_places() {
        let mut desk = Desk::new("trendline");
        desk.stroke((100.0, 50.0), (200.0, 150.0));
        let candles = candles();
        assert!(desk.board.duplicate(&plane(&candles), &mut desk.ids));
        let [one, other] = desk.board.drawings() else {
            panic!("two drawings");
        };
        assert_ne!(one.id(), other.id());
        assert_eq!(other.number("time"), Some(60_780.0));
        assert_eq!(other.number("price"), Some(150.0));
    }

    #[test]
    fn every_tool_makes_something_that_shows_and_is_found() {
        for tool in Tool::all().filter(|tool| *tool != MEASURE) {
            let mut desk = Desk::new(tool.id);
            let count = match tool.points {
                Points::One => 1,
                Points::Two => 2,
                Points::Three => 3,
                Points::Path(count) => count.unwrap_or(4),
                Points::Freehand => {
                    desk.stroke((100.0, 50.0), (200.0, 90.0));
                    0
                }
            };
            for index in 0..count {
                let x = 100.0 + index as f64 * 60.0;
                desk.click(x, if index % 2 == 0 { 60.0 } else { 120.0 });
            }
            desk.board.finish(&plane(&candles()));
            desk.click(900.0, 190.0);
            if let Some(id) = desk.board.take_editing() {
                desk.board.set_text(&id, "Words");
                desk.click(900.0, 190.0);
            }
            let drawing = desk.board.drawings().first().expect(tool.id).clone();
            assert_eq!(Tool::made(&drawing), Some(tool));
            assert_eq!(desk.board.shapes.len(), 1, "{}", tool.id);
            let shape = &desk.board.shapes[0];
            assert!(!shape.marks.is_empty(), "{}", tool.id);
            let knob = shape.extent().expect(tool.id);
            let corner = pt(knob.left, knob.top);
            let reached =
                shape.hit(corner, true).is_some() || shape.hit(knob.middle(), true).is_some();
            assert!(reached, "{}", tool.id);
        }
    }

    #[test]
    fn a_position_moves_its_stop_only_to_its_own_side() {
        let mut desk = Desk::new("long-position");
        desk.stroke((100.0, 100.0), (300.0, 60.0));
        assert_eq!(
            (desk.number("targetPrice"), desk.number("stopPrice")),
            (140.0, 60.0)
        );
        let shape = &desk.board.shapes[0];
        let stop = shape
            .place_of(Grip::Point(None, Some(PriceKey::Stop)))
            .unwrap();
        desk.stroke((stop.x, stop.y), (stop.x, 120.0));
        assert_eq!(desk.number("stopPrice"), 80.0);
        desk.stroke((stop.x, 120.0), (stop.x, 20.0));
        assert_eq!(desk.number("stopPrice"), 99.99);
    }
}
