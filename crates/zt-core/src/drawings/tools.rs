//! The tools a person draws with, in the order of the menu, and the chart patterns among them.
use super::Drawing;

/// How many points a tool asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Points {
    /// One point, such as a horizontal line.
    One,
    /// Two points, such as a trendline.
    Two,
    /// Three points, such as a channel.
    Three,
    /// So many, or until the person ends it.
    Path(Option<usize>),
    /// As long as the pointer is down.
    Freehand,
}

/// One tool of the drawing rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tool {
    /// Id of the tool; also the drawing type it makes.
    pub id: &'static str,
    /// Points it takes.
    pub points: Points,
}

/// A group of tools behind one rail button.
pub struct Group {
    /// Id of the group.
    pub id: &'static str,
    /// Its tools, in menu order.
    pub tools: &'static [Tool],
}

const fn tool(id: &'static str, points: Points) -> Tool {
    Tool { id, points }
}

const fn one(id: &'static str) -> Tool {
    tool(id, Points::One)
}

const fn two(id: &'static str) -> Tool {
    tool(id, Points::Two)
}

const fn three(id: &'static str) -> Tool {
    tool(id, Points::Three)
}

const fn pattern(id: &'static str, count: usize) -> Tool {
    tool(id, Points::Path(Some(count)))
}

/// The ruler, which measures without being chosen on the rail.
pub const MEASURE: Tool = two("measure");

/// Every group of the rail, in order.
pub const GROUPS: [Group; 8] = [
    Group {
        id: "lines",
        tools: &[
            two("trendline"),
            two("ray"),
            two("info-line"),
            two("extended"),
            two("trend-angle"),
            one("horizontal"),
            one("horizontal-ray"),
            one("vertical"),
            one("cross-line"),
        ],
    },
    Group {
        id: "channels",
        tools: &[
            three("channel"),
            two("regression-trend"),
            three("flat-top-bottom"),
            three("disjoint-channel"),
            three("pitchfork"),
            three("schiff-pitchfork"),
            three("modified-schiff-pitchfork"),
            three("inside-pitchfork"),
        ],
    },
    Group {
        id: "fib",
        tools: &[
            two("fibonacci"),
            three("fibextension"),
            three("fib-channel"),
            two("fib-time-zone"),
            two("fib-speed-fan"),
            two("fib-circles"),
            two("fib-spiral"),
            two("fib-arcs"),
            three("fib-wedge"),
            two("gann-box"),
            two("gann-square"),
            two("gann-fan"),
        ],
    },
    Group {
        id: "patterns",
        tools: &[
            pattern("xabcd", 5),
            pattern("cypher", 5),
            pattern("head-and-shoulders", 7),
            pattern("abcd", 4),
            pattern("triangle-pattern", 4),
            pattern("three-drives", 6),
            pattern("elliott-impulse", 6),
            pattern("elliott-correction", 4),
            pattern("elliott-triangle", 6),
            pattern("elliott-double-combo", 4),
            pattern("elliott-triple-combo", 6),
            two("cyclic-lines"),
            two("time-cycles"),
            two("sine-line"),
        ],
    },
    Group {
        id: "trade",
        tools: &[
            two("long-position"),
            two("short-position"),
            two("forecast"),
            three("bars-pattern"),
            three("projection"),
            one("anchored-vwap"),
            two("fixed-range-volume-profile"),
            one("anchored-volume-profile"),
            two("price-range"),
            two("date-range"),
            two("date-price-range"),
            MEASURE,
        ],
    },
    Group {
        id: "shapes",
        tools: &[
            tool("brush", Points::Freehand),
            tool("highlighter", Points::Freehand),
            two("rectangle"),
            three("rotated-rectangle"),
            tool("path", Points::Path(None)),
            tool("polyline", Points::Path(None)),
            two("circle"),
            two("ellipse"),
            two("triangle"),
            three("arc"),
            three("curve"),
            two("arrow"),
            two("arrow-marker"),
            one("arrow-mark-up"),
            one("arrow-mark-down"),
        ],
    },
    Group {
        id: "text",
        tools: &[
            one("text"),
            one("note"),
            one("price-note"),
            two("callout"),
            one("comment"),
            one("price-label"),
            one("signpost"),
            one("flag-mark"),
        ],
    },
    // A picture put on the chart: its button opens the picker of emoji.
    Group {
        id: "stickers",
        tools: &[one("sticker")],
    },
];

impl Tool {
    /// Every tool of the rail.
    pub fn all() -> impl Iterator<Item = Self> {
        GROUPS.iter().flat_map(|group| group.tools).copied()
    }

    /// The tool with this id.
    pub fn of(id: &str) -> Option<Self> {
        Self::all().find(|one| one.id == id)
    }

    /// It takes a path of points rather than a fixed number.
    pub fn is_path(self) -> bool {
        matches!(self.points, Points::Path(_) | Points::Freehand)
    }

    /// The tool a drawing was made with: its name and its icon.
    pub fn made(drawing: &Drawing) -> Option<Self> {
        let flag = |key| drawing.flag(key, false);
        let kind = drawing.word("type")?;
        let id = match kind {
            "trendline" if flag("measure") => "measure",
            // A ray or extended line capped at the newest bar keeps the tool it was made with.
            "trendline" if matches!(drawing.word("toolId"), Some("ray" | "extended")) => {
                drawing.word("toolId").unwrap_or(kind)
            }
            "trendline" if flag("extendLeft") && flag("extendRight") => "extended",
            "trendline" if flag("extendRight") => "ray",
            "position" if drawing.word("side") == Some("short") => "short-position",
            "position" => "long-position",
            "path" => {
                if let Some(wave) = drawing.word("elliottPattern") {
                    return Self::of(&format!("elliott-{wave}"));
                }
                let own = drawing.word("pathPattern");
                own.or(drawing.word("pathKind")).unwrap_or(kind)
            }
            _ => kind,
        };
        Self::of(id)
    }
}

/// A path whose points have names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pattern(&'static str);

impl Pattern {
    pub fn of(drawing: &Drawing) -> Option<Self> {
        let id = match drawing.word("elliottPattern") {
            Some(wave) => format!("elliott-{wave}"),
            None => drawing.word("pathPattern")?.to_string(),
        };
        let tool = Tool::of(&id)?;
        matches!(tool.points, Points::Path(Some(_))).then_some(Self(tool.id))
    }

    pub fn labels(self) -> &'static [&'static str] {
        match self.0 {
            "xabcd" | "cypher" => &["X", "A", "B", "C", "D"],
            "head-and-shoulders" => &["", "Left Shoulder", "", "Head", "", "Right Shoulder", ""],
            "abcd" | "triangle-pattern" => &["A", "B", "C", "D"],
            "three-drives" => &["", "1", "A", "2", "B", "3"],
            "elliott-impulse" => &["0", "1", "2", "3", "4", "5"],
            "elliott-correction" => &["0", "A", "B", "C"],
            "elliott-triangle" => &["0", "A", "B", "C", "D", "E"],
            "elliott-double-combo" => &["0", "W", "X", "Y"],
            "elliott-triple-combo" => &["0", "W", "X", "Y", "X", "Z"],
            _ => &[],
        }
    }

    pub fn fills(self) -> &'static [[usize; 3]] {
        match self.0 {
            "xabcd" | "cypher" => &[[0, 1, 2], [2, 3, 4]],
            "triangle-pattern" => &[[0, 1, 2], [1, 2, 3]],
            _ => &[],
        }
    }

    pub fn connectors(self) -> &'static [(usize, usize)] {
        match self.0 {
            "xabcd" | "cypher" => &[(0, 2), (1, 3), (2, 4), (0, 4)],
            "abcd" => &[(0, 2), (1, 3)],
            "three-drives" => &[(1, 3), (3, 5)],
            _ => &[],
        }
    }

    pub fn has_neckline(self) -> bool {
        self.0 == "head-and-shoulders"
    }
}
