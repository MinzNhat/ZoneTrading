//! Points on the plot, measured from its upper left corner.

/// A point on the plot, in pixels from its upper left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pt {
    /// Pixels to the right.
    pub x: f64,
    /// Pixels down.
    pub y: f64,
}

pub fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

impl Pt {
    /// Distance to another point, in pixels.
    pub fn to(self, other: Self) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    /// The same point moved by `dx`, `dy`.
    pub fn moved(self, dx: f64, dy: f64) -> Self {
        pt(self.x + dx, self.y + dy)
    }

    /// Halfway to another point.
    pub fn middle(self, other: Self) -> Self {
        pt((self.x + other.x) * 0.5, (self.y + other.y) * 0.5)
    }

    /// How far it is from the piece between two points.
    pub fn to_piece(self, from: Self, to: Self) -> f64 {
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let long = dx * dx + dy * dy;
        if long == 0.0 {
            return self.to(from);
        }
        let part = ((self.x - from.x) * dx + (self.y - from.y) * dy) / long;
        let part = part.clamp(0.0, 1.0);
        self.to(from.moved(part * dx, part * dy))
    }

    /// Around `anchor` at the nearest eighth of a turn.
    pub fn turned(self, anchor: Self) -> Self {
        let far = self.to(anchor);
        if far < 1.0 {
            return self;
        }
        let step = std::f64::consts::FRAC_PI_4;
        let angle = (self.y - anchor.y).atan2(self.x - anchor.x);
        let angle = (angle / step).round() * step;
        anchor.moved(far * angle.cos(), far * angle.sin())
    }

    /// Inside the polygon with these corners.
    pub fn is_inside(self, corners: &[Self]) -> bool {
        let mut inside = false;
        let mut last = corners.len().wrapping_sub(1);
        for (index, one) in corners.iter().enumerate() {
            let other = corners[last];
            if (one.y > self.y) != (other.y > self.y) {
                let part = (self.y - one.y) / (other.y - one.y);
                inside ^= self.x < one.x + (other.x - one.x) * part;
            }
            last = index;
        }
        inside
    }
}

/// A box on the plot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Zone {
    /// Left edge.
    pub left: f64,
    /// Top edge.
    pub top: f64,
    /// Right edge.
    pub right: f64,
    /// Bottom edge.
    pub bottom: f64,
}

impl Zone {
    /// The box with these two points at opposite corners.
    pub fn around(one: Pt, other: Pt) -> Self {
        Self {
            left: one.x.min(other.x),
            top: one.y.min(other.y),
            right: one.x.max(other.x),
            bottom: one.y.max(other.y),
        }
    }

    /// The box at `left`, `top` of this size.
    pub fn sized(left: f64, top: f64, width: f64, height: f64) -> Self {
        Self {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    /// Width in pixels.
    pub fn width(&self) -> f64 {
        self.right - self.left
    }

    /// Height in pixels.
    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }

    /// Its centre.
    pub fn middle(&self) -> Pt {
        pt(
            (self.left + self.right) * 0.5,
            (self.top + self.bottom) * 0.5,
        )
    }

    /// The same box larger by `by` on every side.
    pub fn grown(self, by: f64) -> Self {
        Self {
            left: self.left - by,
            top: self.top - by,
            right: self.right + by,
            bottom: self.bottom + by,
        }
    }

    /// The point is inside or on its edge.
    pub fn holds(&self, at: Pt) -> bool {
        (self.left..=self.right).contains(&at.x) && (self.top..=self.bottom).contains(&at.y)
    }

    /// The two boxes overlap.
    pub fn meets(&self, other: &Self) -> bool {
        self.left < other.right
            && self.right > other.left
            && self.top < other.bottom
            && self.bottom > other.top
    }

    /// The parts of the way from 0 to 1 between two points that lie inside.
    pub fn crossed(&self, from: Pt, to: Pt) -> Option<(f64, f64)> {
        let (mut first, mut last) = (0.0_f64, 1.0_f64);
        for (start, way, least, most) in [
            (from.x, to.x - from.x, self.left, self.right),
            (from.y, to.y - from.y, self.top, self.bottom),
        ] {
            if way.abs() < 1e-9 {
                if start < least || start > most {
                    return None;
                }
                continue;
            }
            let (one, other) = ((least - start) / way, (most - start) / way);
            first = first.max(one.min(other));
            last = last.min(one.max(other));
        }
        (first < last).then_some((first, last))
    }
}

/// A bent line around a centre, as wide and high as `radius`, from one angle to another.
pub fn bow(centre: Pt, radius: (f64, f64), (from, to): (f64, f64)) -> Vec<Pt> {
    let whole = (to - from).abs() / std::f64::consts::TAU;
    let steps = (whole * 96.0).ceil().max(12.0);
    (0..=steps as usize)
        .map(|at| {
            let angle = from + (to - from) * at as f64 / steps;
            centre.moved(angle.cos() * radius.0, angle.sin() * radius.1)
        })
        .collect()
}

/// Triangles that fill a simple polygon.
pub fn triangles(corners: &[Pt]) -> Vec<[Pt; 3]> {
    let turn = |a: Pt, b: Pt, c: Pt| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let mut left: Vec<Pt> = corners.to_vec();
    left.dedup();
    let around: f64 = (0..left.len())
        .map(|at| {
            let (one, next) = (left[at], left[(at + 1) % left.len()]);
            one.x * next.y - next.x * one.y
        })
        .sum();
    if around < 0.0 {
        left.reverse();
    }
    let mut found = Vec::new();
    while left.len() > 3 {
        let count = left.len();
        let ear = (0..count).find(|at| {
            let (a, b, c) = (
                left[(at + count - 1) % count],
                left[*at],
                left[(at + 1) % count],
            );
            let free = left
                .iter()
                .filter(|one| **one != a && **one != b && **one != c)
                .all(|one| {
                    turn(a, b, *one) < 0.0 || turn(b, c, *one) < 0.0 || turn(c, a, *one) < 0.0
                });
            turn(a, b, c) > 0.0 && free
        });
        // One that crosses itself has no ear left at some point.
        let at = ear.unwrap_or(0);
        found.push([
            left[(at + count - 1) % count],
            left[at],
            left[(at + 1) % count],
        ]);
        left.remove(at);
    }
    if let [a, b, c] = *left.as_slice() {
        found.push([a, b, c]);
    }
    found
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn distance_to_a_piece_ends_at_its_ends() {
        assert_eq!(pt(5.0, 3.0).to_piece(pt(0.0, 0.0), pt(10.0, 0.0)), 3.0);
        assert_eq!(pt(13.0, 4.0).to_piece(pt(0.0, 0.0), pt(10.0, 0.0)), 5.0);
    }

    #[test]
    fn shift_turns_to_an_eighth() {
        let turned = pt(10.0, 1.0).turned(pt(0.0, 0.0));
        assert!(turned.y.abs() < 1e-9 && turned.x > 10.0);
    }

    #[test]
    fn a_bent_shape_is_filled_once() {
        let shape = [
            pt(0.0, 0.0),
            pt(4.0, 0.0),
            pt(4.0, 4.0),
            pt(2.0, 1.0),
            pt(0.0, 4.0),
        ];
        let size = |[a, b, c]: [Pt; 3]| {
            ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs() * 0.5
        };
        let whole: f64 = triangles(&shape).into_iter().map(size).sum();
        assert!((whole - 10.0).abs() < 1e-9, "{whole}");
        assert!(pt(1.0, 1.0).is_inside(&shape));
        assert!(!pt(2.0, 3.0).is_inside(&shape));
    }

    #[test]
    fn a_line_is_cut_at_a_box() {
        let zone = Zone::sized(2.0, -1.0, 4.0, 2.0);
        let cut = zone.crossed(pt(0.0, 0.0), pt(10.0, 0.0)).unwrap();
        assert!((cut.0 - 0.2).abs() < 1e-9 && (cut.1 - 0.6).abs() < 1e-9);
        assert_eq!(zone.crossed(pt(0.0, 5.0), pt(10.0, 5.0)), None);
    }
}
