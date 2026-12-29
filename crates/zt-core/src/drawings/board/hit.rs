//! Hit-testing, magnet snapping, and anchor resolution for the drawing board.

use super::{Board, Magnet, Pointer, SNAP};
use crate::drawings::{
    anchor::end_of,
    geometry::Pt,
    plane::{Anchor, Field, Origin, Plane},
    shape::{anchor_of, path_of, Grip, TimeKey},
    Drawing, Kind,
};

impl Board {
    pub(super) fn hit(&self, pointer: Pointer) -> Option<(String, Grip)> {
        // What is chosen goes first: its knobs may lie under another drawing.
        let found = |chosen: bool| {
            let mut shapes = self.shapes.iter().rev();
            shapes.find_map(|shape| {
                if chosen && !self.chosen.contains(&shape.id) {
                    return None;
                }
                self.get(&shape.id)?;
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
    pub(super) fn point(&self, plane: &Plane<'_>, at: Pt, around: Option<Pt>) -> Option<Anchor> {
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
    pub(super) fn channel_side(&self, plane: &Plane<'_>, at: Pt) -> Option<Anchor> {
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

    pub(super) fn magnetised(&self, plane: &Plane<'_>, point: Anchor, y: f64) -> Anchor {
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
    pub(super) fn centre(&self, plane: &Plane<'_>, pointer: Pointer) -> Option<Pt> {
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
}
