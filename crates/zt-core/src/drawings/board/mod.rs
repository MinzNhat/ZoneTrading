//! Drawing by hand: placing a new one, choosing, moving, deleting and taking back. It knows no
//! window and no server; what changed comes out as [`Mutation`]s.
mod commands;
mod gestures;
mod history;
mod hit;
mod view;

use crate::drawings::{
    alerts,
    geometry::Pt,
    plane::Anchor,
    shape::{Grip, Shape},
    sync::Mutation,
    tools::{Points, Tool},
    Drawing,
};
use serde_json::{Map, Value};

/// A press that moves farther than this draws with one stroke instead of two clicks.
pub(super) const STROKE: f64 = 10.0;
/// Another drawing's point catches the pointer this near.
pub(super) const SNAP: f64 = 8.0;
pub(super) const MOST_STEPS: usize = 100;
pub(super) const MOST_POINTS: usize = 4_000;
pub(super) const PASTE_BARS: f64 = 3.0;

/// How points of a drawing snap to the candles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Magnet {
    /// They do not snap.
    #[default]
    Off,
    /// Only near an open, high, low or close.
    Weak,
    /// Always to the nearest open, high, low or close.
    Strong,
}

impl Magnet {
    /// The next one, as the toolbar button cycles them.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Weak,
            Self::Weak => Self::Strong,
            Self::Strong => Self::Off,
        }
    }

    /// Its name, as saved.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "none",
            Self::Weak => "weak",
            Self::Strong => "strong",
        }
    }

    /// The magnet with this name; [`Magnet::Off`] for any other.
    pub fn of(name: &str) -> Self {
        match name {
            "weak" => Self::Weak,
            "strong" => Self::Strong,
            _ => Self::Off,
        }
    }

    pub(super) fn reach(self) -> f64 {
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
    /// The usual arrow.
    Free,
    /// A hand: something can be grabbed here.
    Hand,
    /// A closed hand: something is being dragged.
    Grabbing,
}

/// Where the pointer is and what is held with it.
#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    /// Its place on the plot.
    pub at: Pt,
    /// Shift is held.
    pub shift: bool,
    /// A finger, not a mouse.
    pub finger: bool,
}

pub(super) struct Placing {
    pub(super) tool: Tool,
    pub(super) id: String,
    pub(super) points: Vec<Anchor>,
    /// Where the next point would go.
    pub(super) next: Anchor,
    pub(super) pressed: Pt,
    pub(super) held: bool,
    /// A measurement with Shift, without choosing the tool.
    pub(super) passing: bool,
}

impl Placing {
    /// The points so far with the one under the pointer.
    pub(super) fn preview(&self) -> Vec<Anchor> {
        let mut points = self.points.clone();
        if self.tool.points != Points::Freehand {
            points.push(self.next.clone());
        }
        points
    }
}

pub(super) struct Drag {
    pub(super) grip: Grip,
    pub(super) from: Pt,
    pub(super) before: Vec<Drawing>,
    /// The one under the pointer; the others of the choice follow it.
    pub(super) main: usize,
    pub(super) moved: bool,
}

/// The drawings of one chart, and what the person is doing with them.
#[derive(Default)]
pub struct Board {
    pub(super) drawings: Vec<Drawing>,
    pub(super) shapes: Vec<Shape>,
    pub(super) chosen: Vec<String>,
    pub(super) under: Option<String>,
    pub(super) tool: Option<Tool>,
    pub(super) hover_anchor: Option<Anchor>,
    /// A tool stays after a drawing is finished.
    pub stay: bool,
    /// How new points snap to the candles.
    pub magnet: Magnet,
    /// All of them are out of sight, and the pointer finds none.
    pub hidden: bool,
    pub(super) placing: Option<Placing>,
    pub(super) measured: Option<Drawing>,
    pub(super) drag: Option<Drag>,
    pub(super) past: Vec<Vec<Mutation>>,
    pub(super) future: Vec<Vec<Mutation>>,
    pub(super) copied: Vec<Drawing>,
    pub(super) styles: Map<String, Value>,
    pub(super) watch: alerts::Watch,
    /// The field the last step gave another look, which the next such change joins.
    pub(super) styled: Option<String>,
    pub(super) changes: Vec<Mutation>,
    /// A text that was just placed and has no words yet.
    pub(super) draft: Option<String>,
    pub(super) editing: Option<String>,
    /// Its words are being edited directly on the chart right now: `(id, live_text)`.
    pub(super) typed: Option<String>,
    pub(super) live_text: Option<(String, String)>,
    pub(super) live_selection: Option<(usize, usize)>,
    pub(super) placeholder: &'static str,
    /// Ctrl is held: a press adds to the choice or starts a box, like on other charts.
    pub ctrl: bool,
    /// The box being pulled with Ctrl, from where it began to where the pointer is.
    pub(super) marquee: Option<(Pt, Pt)>,
}

impl Board {
    /// The box being pulled to choose drawings, if any.
    pub fn marquee(&self) -> Option<(Pt, Pt)> {
        self.marquee
    }

    /// Sets or clears the Ctrl-marquee box in plot-local pixels (used for animated selection).
    pub fn set_marquee(&mut self, rect: Option<(Pt, Pt)>) {
        self.marquee = rect;
    }

    /// Selects the given drawing ids (keeping only ids currently present on the board).
    pub fn choose_many(&mut self, ids: &[String]) {
        self.measured = None;
        self.chosen = ids
            .iter()
            .filter(|id| self.drawings.iter().any(|one| one.id() == id.as_str()))
            .cloned()
            .collect();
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

    /// Every drawing, in paint order.
    pub fn drawings(&self) -> &[Drawing] {
        &self.drawings
    }

    /// The drawing with this id.
    pub fn get(&self, id: &str) -> Option<&Drawing> {
        self.drawings
            .iter()
            .find(|one| one.id() == id)
            .or_else(|| self.measured.as_ref().filter(|one| one.id() == id))
    }

    /// The tool being drawn with, if any.
    pub fn tool(&self) -> Option<Tool> {
        self.tool
    }

    /// The chosen drawings.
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

    /// Drops cached painted shapes and hover state (e.g. when nothing is painted).
    pub fn clear_shapes(&mut self) {
        self.shapes.clear();
        self.under = None;
    }

    /// Chooses a tool, or none, and drops a drawing half placed.
    pub fn set_tool(&mut self, tool: Option<Tool>) {
        self.hover_anchor = None;
        self.placing = None;
        self.measured = None;
        self.tool = tool;
        if tool.is_some() {
            self.chosen.clear();
        }
    }

    /// Styles new drawings start with, by tool.
    pub fn styles(&self) -> &Map<String, Value> {
        &self.styles
    }

    /// Sets the styles new drawings start with.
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
        self.shapes
            .retain(|shape| drawings.iter().any(|one| one.id() == shape.id));
        if self
            .under
            .as_deref()
            .is_some_and(|id| !drawings.iter().any(|one| one.id() == id))
        {
            self.under = None;
        }
    }

    /// Text an empty text drawing shows while it is edited.
    pub fn set_placeholder(&mut self, placeholder: &'static str) {
        self.placeholder = placeholder;
    }

    /// Text being typed into a drawing right now, shown before it is saved.
    pub fn set_live_text(&mut self, id: &str, text: &str) {
        self.typed = Some(id.to_string());
        self.live_text = Some((id.to_string(), text.to_string()));
    }

    /// Updates `(cursor_byte, anchor_byte)` of the live inline drawing text editor.
    pub fn set_live_selection(&mut self, selection: (usize, usize)) {
        self.live_selection = Some(selection);
    }

    /// Whether a drawing's inline text is actively being typed.
    pub fn is_typing(&self) -> bool {
        self.typed.is_some()
    }

    /// Stops showing text being typed.
    pub fn clear_live_text(&mut self) {
        self.typed = None;
        self.live_text = None;
        self.live_selection = None;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
