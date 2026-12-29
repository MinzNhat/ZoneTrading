//! How one to sixteen charts share the room: the arrangements of the old app with their names,
//! and the ones a person draws on a board of 16 by 16.
use serde_json::{json, Map, Value};

/// Most charts one workspace shows at once.
pub const MOST_CHARTS: usize = 16;
/// The board has so many columns, and as many rows.
pub const BOARD: usize = 16;
/// A boundary leaves this part of the two tracks beside it to each of them.
const SMALLEST_SHARE: f64 = 0.15;

/// A named layout of the charts, as the old app offers them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Arrangement {
    /// One chart.
    #[default]
    One,
    /// Two side by side.
    TwoColumns,
    /// Two one above the other.
    TwoRows,
    /// Three side by side.
    ThreeColumns,
    /// Three one above the other.
    ThreeRows,
    /// A tall chart on the left and two on the right.
    ThreeLeft,
    /// Two on the left and a tall chart on the right.
    ThreeRight,
    /// A wide chart on top and two below.
    ThreeTop,
    /// Two on top and a wide chart below.
    ThreeBottom,
    /// Four in a square.
    Four,
}

/// A rectangle in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub wide: f64,
    /// Height.
    pub tall: f64,
}

/// Which tracks a boundary lies between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Between two columns: an upright line.
    Columns,
    /// Between two rows: a level line.
    Rows,
}

/// Where two tracks meet: a line between charts that can be dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boundary {
    /// Between columns or rows.
    pub axis: Axis,
    /// Between this track and the next one.
    pub index: usize,
    /// Without thickness along its axis.
    pub place: Place,
}

/// The shares of the columns and rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Tracks {
    /// Share of each column, left to right.
    pub columns: Vec<f64>,
    /// Share of each row, top to bottom.
    pub rows: Vec<f64>,
}

/// The place of one chart on the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    /// First column, from 0.
    pub x: usize,
    /// First row, from 0.
    pub y: usize,
    /// Columns it spans.
    pub wide: usize,
    /// Rows it spans.
    pub tall: usize,
}

impl Block {
    /// Everything between two cells, whichever comes first.
    pub fn between(one: (usize, usize), other: (usize, usize)) -> Self {
        let (x, y) = (one.0.min(other.0), one.1.min(other.1));
        Self {
            x,
            y,
            wide: one.0.max(other.0) - x + 1,
            tall: one.1.max(other.1) - y + 1,
        }
    }

    /// This cell is part of the block.
    pub fn holds(&self, x: usize, y: usize) -> bool {
        (self.x..self.x + self.wide).contains(&x) && (self.y..self.y + self.tall).contains(&y)
    }

    /// The two blocks share a cell.
    pub fn meets(&self, other: &Self) -> bool {
        self.x < other.x + other.wide
            && other.x < self.x + self.wide
            && self.y < other.y + other.tall
            && other.y < self.y + self.tall
    }

    fn is_on_board(&self) -> bool {
        let fits = |from: usize, long: usize| long > 0 && from < BOARD && long <= BOARD - from;
        fits(self.x, self.wide) && fits(self.y, self.tall)
    }
}

/// Which chart lies in which cell, and how large the cells are before someone drags a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    cells: Vec<Vec<Option<usize>>>,
    tracks: Tracks,
    blocks: Vec<Block>,
}

impl Default for Shape {
    fn default() -> Self {
        Self::preset(Arrangement::One)
    }
}

impl Shape {
    /// The shape of a named arrangement, with even tracks.
    pub fn preset(arrangement: Arrangement) -> Self {
        let cells = arrangement.cells();
        let (columns, rows) = (cells[0].len(), cells.len());
        let line = |index: usize, count: usize| (BOARD * index + count / 2) / count;
        let block = |chart: usize| {
            let all = (0..rows).flat_map(|row| (0..columns).map(move |column| (column, row)));
            let mut own = all.filter(|(column, row)| cells[*row][*column] == chart);
            let first = own.next().unwrap_or_default();
            let last = own.next_back().unwrap_or(first);
            let (x, y) = (line(first.0, columns), line(first.1, rows));
            Block {
                x,
                y,
                wide: line(last.0 + 1, columns) - x,
                tall: line(last.1 + 1, rows) - y,
            }
        };
        Self {
            blocks: (0..arrangement.count()).map(block).collect(),
            tracks: Tracks {
                columns: vec![1.0; columns],
                rows: vec![1.0; rows],
            },
            cells: cells
                .iter()
                .map(|row| row.iter().copied().map(Some).collect())
                .collect(),
        }
    }

    /// `None` when the blocks overlap, leave the board or are too many. Room around all of them
    /// is cut off; room between them stays empty.
    pub fn drawn(blocks: &[Block]) -> Option<Self> {
        let apart = |index: usize| {
            let one = &blocks[index];
            one.is_on_board() && !blocks[..index].iter().any(|other| other.meets(one))
        };
        let count = (1..=MOST_CHARTS).contains(&blocks.len());
        if !count || !(0..blocks.len()).all(apart) {
            return None;
        }
        let lines = |side: fn(&Block) -> [usize; 2]| {
            let mut lines: Vec<usize> = blocks.iter().flat_map(side).collect();
            lines.sort_unstable();
            lines.dedup();
            lines
        };
        let xs = lines(|one| [one.x, one.x + one.wide]);
        let ys = lines(|one| [one.y, one.y + one.tall]);
        let sizes = |lines: &[usize]| -> Vec<f64> {
            let pairs = lines.windows(2);
            pairs.map(|pair| (pair[1] - pair[0]) as f64).collect()
        };
        let cell = |x: usize, y: usize| blocks.iter().position(|one| one.holds(x, y));
        let row = |y: usize| xs[..xs.len() - 1].iter().map(|x| cell(*x, y)).collect();
        Some(Self {
            cells: ys[..ys.len() - 1].iter().map(|y| row(*y)).collect(),
            tracks: Tracks {
                columns: sizes(&xs),
                rows: sizes(&ys),
            },
            blocks: blocks.to_vec(),
        })
    }

    /// Charts it holds.
    pub fn count(&self) -> usize {
        self.blocks.len()
    }

    /// The same on the board, for drawing it there.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The even shares of its columns and rows.
    pub fn tracks(&self) -> &Tracks {
        &self.tracks
    }
}

impl Arrangement {
    /// Every named arrangement, in menu order.
    pub const ALL: [Self; 10] = [
        Self::One,
        Self::TwoColumns,
        Self::TwoRows,
        Self::ThreeColumns,
        Self::ThreeRows,
        Self::ThreeLeft,
        Self::ThreeRight,
        Self::ThreeTop,
        Self::ThreeBottom,
        Self::Four,
    ];

    /// Its name, as saved.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::One => "1",
            Self::TwoColumns => "2-columns",
            Self::TwoRows => "2-rows",
            Self::ThreeColumns => "3-columns",
            Self::ThreeRows => "3-rows",
            Self::ThreeLeft => "3-left",
            Self::ThreeRight => "3-right",
            Self::ThreeTop => "3-top",
            Self::ThreeBottom => "3-bottom",
            Self::Four => "4",
        }
    }

    /// The arrangement with this name.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.as_str() == text)
    }

    /// The chart in every cell, row by row.
    pub fn cells(self) -> &'static [&'static [usize]] {
        match self {
            Self::One => &[&[0]],
            Self::TwoColumns => &[&[0, 1]],
            Self::TwoRows => &[&[0], &[1]],
            Self::ThreeColumns => &[&[0, 1, 2]],
            Self::ThreeRows => &[&[0], &[1], &[2]],
            Self::ThreeLeft => &[&[0, 1], &[0, 2]],
            Self::ThreeRight => &[&[0, 1], &[2, 1]],
            Self::ThreeTop => &[&[0, 0], &[1, 2]],
            Self::ThreeBottom => &[&[0, 1], &[2, 2]],
            Self::Four => &[&[0, 1], &[2, 3]],
        }
    }

    /// Charts it holds.
    pub fn count(self) -> usize {
        let cells = self.cells().iter().flat_map(|row| row.iter());
        cells.max().map_or(1, |last| last + 1)
    }
}

/// Start and end of every track.
fn edges(shares: &[f64], size: f64) -> Vec<f64> {
    let total: f64 = shares.iter().sum();
    let mut at = 0.0;
    let mut edges = vec![0.0];
    for share in shares {
        at += share;
        edges.push((size * at / total).round());
    }
    edges
}

impl Tracks {
    /// The shares fit this shape: as many columns and rows, each one positive.
    pub fn fits(&self, shape: &Shape) -> bool {
        let even = shape.tracks();
        let good = |shares: &[f64]| shares.iter().all(|one| one.is_finite() && *one > 0.0);
        self.columns.len() == even.columns.len()
            && self.rows.len() == even.rows.len()
            && good(&self.columns)
            && good(&self.rows)
    }

    /// One place for each chart, on whole pixels, with `gap` between neighbours.
    pub fn places(&self, shape: &Shape, wide: f64, tall: f64, gap: f64) -> Vec<Place> {
        let (xs, ys) = (edges(&self.columns, wide), edges(&self.rows, tall));
        let place = |chart: usize| {
            let (mut left, mut top, mut right, mut bottom) = (wide, tall, 0.0_f64, 0.0_f64);
            for (row, cells) in shape.cells.iter().enumerate() {
                for column in (0..cells.len()).filter(|column| cells[*column] == Some(chart)) {
                    left = left.min(xs[column]);
                    top = top.min(ys[row]);
                    right = right.max(xs[column + 1]);
                    bottom = bottom.max(ys[row + 1]);
                }
            }
            let right = if right < wide { right - gap } else { right };
            let bottom = if bottom < tall { bottom - gap } else { bottom };
            Place {
                x: left,
                y: top,
                wide: (right - left).max(0.0),
                tall: (bottom - top).max(0.0),
            }
        };
        (0..shape.count()).map(place).collect()
    }

    /// Only where the charts at both sides differ; a large chart has no line through it.
    pub fn boundaries(&self, shape: &Shape, wide: f64, tall: f64) -> Vec<Boundary> {
        let (xs, ys) = (edges(&self.columns, wide), edges(&self.rows, tall));
        let cells = &shape.cells;
        let mut found: Vec<Boundary> = Vec::new();
        let mut add = |axis, index, place: Place| {
            if let Some(last) = found.last_mut() {
                let (one, next) = (&mut last.place, place);
                if last.axis == axis && last.index == index {
                    if axis == Axis::Columns && one.y + one.tall == next.y {
                        one.tall += next.tall;
                        return;
                    }
                    if axis == Axis::Rows && one.x + one.wide == next.x {
                        one.wide += next.wide;
                        return;
                    }
                }
            }
            found.push(Boundary { axis, index, place });
        };
        for index in 1..self.columns.len() {
            for (row, line) in cells.iter().enumerate() {
                if line[index - 1] != line[index] {
                    let tall = ys[row + 1] - ys[row];
                    let place = Place {
                        x: xs[index],
                        y: ys[row],
                        wide: 0.0,
                        tall,
                    };
                    add(Axis::Columns, index - 1, place);
                }
            }
        }
        for index in 1..self.rows.len() {
            for column in 0..self.columns.len() {
                if cells[index - 1][column] != cells[index][column] {
                    let wide = xs[column + 1] - xs[column];
                    let place = Place {
                        x: xs[column],
                        y: ys[index],
                        wide,
                        tall: 0.0,
                    };
                    add(Axis::Rows, index - 1, place);
                }
            }
        }
        found
    }

    /// The tracks after a boundary moved by `part` of the whole room since `self`.
    pub fn dragged(&self, axis: Axis, index: usize, part: f64) -> Self {
        let mut moved = self.clone();
        let shares = match axis {
            Axis::Columns => &mut moved.columns,
            Axis::Rows => &mut moved.rows,
        };
        if index + 1 < shares.len() {
            let pair = shares[index] + shares[index + 1];
            let least = pair * SMALLEST_SHARE;
            let total: f64 = shares.iter().sum();
            let first = (shares[index] + part * total).clamp(least, pair - least);
            shares[index] = first;
            shares[index + 1] = pair - first;
        }
        moved
    }

    /// Out of the text the old app keeps for all arrangements together.
    pub fn read(stored: &str, arrangement: Arrangement) -> Option<Self> {
        let all: Value = serde_json::from_str(stored).ok()?;
        let one = all.get(arrangement.as_str())?;
        let shares = |name| -> Option<Vec<f64>> {
            let values = one.get(name)?.as_array()?;
            values.iter().map(Value::as_f64).collect()
        };
        let read = Self {
            columns: shares("columns")?,
            rows: shares("rows")?,
        };
        read.fits(&Shape::preset(arrangement)).then_some(read)
    }

    /// That text with these tracks in it.
    pub fn write(&self, stored: &str, arrangement: Arrangement) -> String {
        let all: Option<Map<String, Value>> = serde_json::from_str(stored).ok();
        let mut all = all.unwrap_or_default();
        let one = all.entry(arrangement.as_str()).or_insert_with(|| json!({}));
        if !one.is_object() {
            *one = json!({});
        }
        one["columns"] = json!(self.columns);
        one["rows"] = json!(self.rows);
        Value::Object(all).to_string()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_arrangement_fills_the_room() {
        for one in Arrangement::ALL {
            assert_eq!(Arrangement::parse(one.as_str()), Some(one));
            let shape = Shape::preset(one);
            let places = shape.tracks().places(&shape, 901.0, 600.0, 0.0);
            assert_eq!(places.len(), one.count());
            let covered: f64 = places.iter().map(|place| place.wide * place.tall).sum();
            assert_eq!(covered, 901.0 * 600.0, "{}", one.as_str());
            let drawn = Shape::drawn(shape.blocks()).unwrap();
            assert_eq!(drawn.cells, shape.cells, "{}", one.as_str());
        }
        assert_eq!(Arrangement::parse("5"), None);
    }

    #[test]
    fn a_large_chart_has_no_line_through_it() {
        let left = Shape::preset(Arrangement::ThreeLeft);
        let lines = left.tracks().boundaries(&left, 200.0, 100.0);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].axis, lines[0].place.tall), (Axis::Columns, 100.0));
        assert_eq!((lines[1].place.x, lines[1].place.wide), (100.0, 100.0));
        let one = Shape::default();
        assert!(one.tracks().boundaries(&one, 9.0, 9.0).is_empty());
    }

    #[test]
    fn a_drawn_board_keeps_its_proportions() {
        let block = |x, y, wide, tall| Block { x, y, wide, tall };
        let blocks = [
            block(0, 0, 9, 9),
            block(9, 0, 3, 1),
            block(9, 1, 2, 1),
            block(0, 9, 4, 1),
        ];
        let shape = Shape::drawn(&blocks).unwrap();
        let places = shape.tracks().places(&shape, 1_200.0, 1_000.0, 0.0);
        let size = |index: usize| (places[index].wide, places[index].tall);
        assert_eq!((size(0), size(1)), ((900.0, 900.0), (300.0, 100.0)));
        assert_eq!((size(2), size(3)), ((200.0, 100.0), (400.0, 100.0)));
        assert!(Shape::drawn(&[blocks[0], block(8, 8, 2, 2)]).is_none());
        assert!(Shape::drawn(&[block(10, 0, 7, 1)]).is_none());
        assert!(Shape::drawn(&[block(0, 0, 0, 1)]).is_none());
        assert!(Shape::drawn(&[]).is_none());
        let many: Vec<Block> = (0..17).map(|at| block(at % 16, at / 16, 1, 1)).collect();
        assert_eq!(Shape::drawn(&many[..16]).unwrap().count(), 16);
        assert!(Shape::drawn(&many).is_none());
        assert_eq!(Block::between((5, 2), (3, 4)), block(3, 2, 3, 3));
    }

    #[test]
    fn a_dragged_line_keeps_both_sides() {
        let shape = Shape::preset(Arrangement::ThreeColumns);
        let tracks = shape.tracks();
        let moved = tracks.dragged(Axis::Columns, 0, 0.1);
        assert!((moved.columns[0] - 1.3).abs() < 1e-9);
        assert_eq!(moved.columns[2], 1.0);
        let moved = tracks.dragged(Axis::Columns, 0, -5.0);
        assert!((moved.columns[0] - 0.3).abs() < 1e-9);
    }

    #[test]
    fn stored_tracks_come_back_and_wrong_ones_do_not() {
        let four = Arrangement::Four;
        let tracks = Shape::preset(four).tracks().dragged(Axis::Rows, 0, 0.2);
        let stored = r#"{"2-rows":{"columns":[1],"rows":[2,1]},"4":{"mobileRows":[1,1]}}"#;
        let text = tracks.write(stored, four);
        assert_eq!(Tracks::read(&text, four), Some(tracks));
        assert!(text.contains("mobileRows"));
        assert!(Tracks::read(&text, Arrangement::TwoRows).is_some());
        let wrong = r#"{"4":{"columns":[1,0],"rows":[1,1]}}"#;
        assert_eq!(Tracks::read(wrong, four), None);
        assert_eq!(Tracks::read("", four), None);
    }
}
