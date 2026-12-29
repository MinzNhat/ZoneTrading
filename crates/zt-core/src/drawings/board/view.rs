//! Building drawable shapes and live placement previews for the drawing board.

use super::{Board, Placing};
use crate::drawings::{
    build,
    geometry::{Pt, Zone},
    plane::{Anchor, Plane},
    shape::{Looks, Measure, Shape},
    templates,
    tools::Tool,
    Drawing, Kind,
};

impl Board {
    /// Everything to paint, the topmost last.
    pub fn show(&mut self, plane: &Plane<'_>, measure: &mut Measure<'_>) -> &[Shape] {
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
                selection: if editing { self.live_selection } else { None },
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
    pub fn place_of(&self, plane: &Plane<'_>, id: &str) -> Option<Zone> {
        let looks = Looks {
            active: true,
            chosen: true,
            ..Looks::default()
        };
        let mut measure = |text: &str, size: f64, _| text.chars().count() as f64 * size * 0.5;
        Shape::of(self.get(id)?, plane, looks, &mut measure)?.extent()
    }

    /// What is being drawn, and a measurement that is never kept.
    pub fn preview(&self, plane: &Plane<'_>, measure: &mut Measure<'_>) -> Option<Shape> {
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
    pub fn sketch(
        &self,
        tool: Tool,
        id: &str,
        points: &[(f64, f64)],
        plane: &Plane<'_>,
    ) -> Drawing {
        let anchors: Vec<Anchor> = points
            .iter()
            .map(|(time, price)| Anchor::new(*time, *price))
            .collect();
        let style = templates::default_for(&self.styles, tool);
        build::new(tool, id, &anchors, plane, style.as_ref())
    }

    pub(super) fn build(&self, placing: &Placing, points: &[Anchor], plane: &Plane<'_>) -> Drawing {
        let style = templates::default_for(&self.styles, placing.tool);
        build::new(placing.tool, &placing.id, points, plane, style.as_ref())
    }
}
