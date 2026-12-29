//! Pointer gestures for placing, dragging, marquee-selecting, and cancelling drawings.

use super::{Board, Cursor, Drag, Placing, Pointer, MOST_POINTS, SNAP, STROKE};
use crate::{
    drawings::{
        edit,
        geometry::Pt,
        number,
        plane::{Anchor, Plane},
        shape::Grip,
        sync::{equal, Mutation},
        tools::{Points, Tool, MEASURE},
        Drawing, Kind,
    },
    layout::Ids,
};

impl Board {
    /// Whether the board takes the press. If not, it belongs to the chart.
    pub fn press(&mut self, plane: &Plane<'_>, pointer: Pointer, ids: &mut Ids) -> bool {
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

    pub(super) fn begin(
        &mut self,
        tool: Tool,
        plane: &Plane<'_>,
        pointer: Pointer,
        ids: &mut Ids,
        passing: bool,
    ) {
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

    pub(super) fn place(&mut self, plane: &Plane<'_>, pointer: Pointer, ids: &mut Ids) {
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
    pub(super) fn commit_full(&mut self, plane: &Plane<'_>) {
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

    pub(super) fn commit(&mut self, plane: &Plane<'_>) {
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
    pub fn glide(&mut self, plane: &Plane<'_>, pointer: Pointer, down: bool) -> Cursor {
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

    /// The pointer left the plot.
    pub fn leave(&mut self) {
        self.hover_anchor = None;
        self.under = None;
    }

    pub(super) fn freehand(&mut self, plane: &Plane<'_>, at: Pt) {
        let (Some(time), Some(placing)) = (plane.moment_at(at.x), &mut self.placing) else {
            return;
        };
        if placing.pressed.to(at) >= 2.0 && placing.points.len() < MOST_POINTS {
            placing.pressed = at;
            let point = Anchor::new(time.round(), plane.price_at(at.y));
            placing.points.push(point);
        }
    }

    pub(super) fn pull(&mut self, plane: &Plane<'_>, pointer: Pointer) {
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

    pub(super) fn put(&mut self, drawing: Drawing) {
        match self
            .drawings
            .iter_mut()
            .find(|one| one.id() == drawing.id())
        {
            Some(one) => *one = drawing,
            None => self.drawings.push(drawing),
        }
    }

    /// The pointer or finger was let go.
    pub fn release(&mut self, plane: &Plane<'_>, pointer: Pointer) {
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
    pub fn finish(&mut self, plane: &Plane<'_>) -> bool {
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
}
