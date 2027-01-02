//! Keyboard shortcuts: the actions a key can start, their usual keys, and the keys a person
//! chose instead. The same list and rules as the old app's keyboard-shortcuts registry.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One key with the keys held with it. `code` names the key as the web does (`KeyZ`,
/// `Digit1`, `ArrowLeft`, `F2`); `command` is Ctrl, or Cmd on a Mac.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Chord {
    /// Name of the key, as the web names it.
    pub code: String,
    /// Ctrl, or Cmd on a Mac, is held.
    #[serde(default, rename = "mod", skip_serializing_if = "is_false")]
    pub command: bool,
    /// Shift is held.
    #[serde(default, skip_serializing_if = "is_false")]
    pub shift: bool,
    /// Alt is held.
    #[serde(default, skip_serializing_if = "is_false")]
    pub alt: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl Chord {
    /// This key alone.
    pub fn key(code: &str) -> Self {
        Self {
            code: code.into(),
            command: false,
            shift: false,
            alt: false,
        }
    }

    /// This key with Ctrl, or Cmd on a Mac.
    pub fn command(code: &str) -> Self {
        Self {
            command: true,
            ..Self::key(code)
        }
    }

    /// This key with Alt.
    pub fn alt(code: &str) -> Self {
        Self {
            alt: true,
            ..Self::key(code)
        }
    }

    /// The same with Shift held too.
    pub fn shifted(mut self) -> Self {
        self.shift = true;
        self
    }

    /// As written on a key cap: `Ctrl+Shift+Z`, `Alt+T`, `←`.
    pub fn label(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.command {
            parts.push("Ctrl".into());
        }
        if self.alt {
            parts.push("Alt".into());
        }
        if self.shift {
            parts.push("Shift".into());
        }
        parts.push(key_name(&self.code));
        parts.join("+")
    }

    /// The text the old app keys its tables with, such as `mod+shift+KeyZ`.
    fn index(&self) -> String {
        let mut text = String::new();
        if self.command {
            text.push_str("mod+");
        }
        if self.alt {
            text.push_str("alt+");
        }
        if self.shift {
            text.push_str("shift+");
        }
        text.push_str(&self.code);
        text
    }

    /// Whether it may be bound at all: a real key, and a letter or digit needs no Shift alone.
    pub fn is_valid(&self) -> bool {
        let code = self.code.as_str();
        code.starts_with("Key") && code.len() == 4
            || code.starts_with("Digit") && code.len() == 6
            || code.starts_with('F') && code[1..].parse::<u8>().is_ok_and(|n| (1..=12).contains(&n))
            || matches!(
                code,
                "ArrowLeft"
                    | "ArrowRight"
                    | "ArrowUp"
                    | "ArrowDown"
                    | "Home"
                    | "End"
                    | "PageUp"
                    | "PageDown"
                    | "Insert"
                    | "Space"
                    | "Minus"
                    | "Equal"
                    | "BracketLeft"
                    | "BracketRight"
                    | "Semicolon"
                    | "Quote"
                    | "Comma"
                    | "Period"
                    | "Slash"
                    | "Backslash"
                    | "Backquote"
            )
    }
}

/// How a key is shown: the letter, the digit, or an arrow.
pub fn key_name(code: &str) -> String {
    if let Some(letter) = code.strip_prefix("Key") {
        return letter.into();
    }
    if let Some(digit) = code.strip_prefix("Digit") {
        return digit.into();
    }
    match code {
        "ArrowLeft" => "←".into(),
        "ArrowRight" => "→".into(),
        "ArrowUp" => "↑".into(),
        "ArrowDown" => "↓".into(),
        "PageUp" => "PgUp".into(),
        "PageDown" => "PgDn".into(),
        "Minus" => "-".into(),
        "Equal" => "=".into(),
        "BracketLeft" => "[".into(),
        "BracketRight" => "]".into(),
        "Semicolon" => ";".into(),
        "Quote" => "'".into(),
        "Comma" => ",".into(),
        "Period" => ".".into(),
        "Slash" => "/".into(),
        "Backslash" => "\\".into(),
        "Backquote" => "`".into(),
        other => other.into(),
    }
}

/// Where a shortcut listens. Chart, drawing and replay keys all listen while a chart has the
/// keyboard, so they cannot share a key; global ones reach everything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Everywhere in the app.
    Global,
    /// While a chart has the keyboard.
    Chart,
    /// While a drawing is chosen.
    Drawing,
    /// While Replay runs.
    Replay,
}

impl Scope {
    fn meets(self, other: Scope) -> bool {
        self == Scope::Global || other == Scope::Global || self == other || {
            let chart = |one: Scope| matches!(one, Scope::Chart | Scope::Drawing | Scope::Replay);
            chart(self) && chart(other)
        }
    }
}

/// The groups of the settings page, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// Moving between charts, workspaces and panels.
    Navigation,
    /// The chart itself.
    Chart,
    /// Drawing tools.
    Drawing,
    /// Other tools.
    Tools,
    /// Replay.
    Replay,
}

/// Every group, in the order of the settings page.
pub const GROUPS: [Group; 5] = [
    Group::Navigation,
    Group::Chart,
    Group::Drawing,
    Group::Tools,
    Group::Replay,
];

/// One thing a key can do.
#[derive(Clone, Debug)]
pub struct Action {
    /// Stable id of the action, as saved in a keymap.
    pub id: &'static str,
    /// Where it listens.
    pub scope: Scope,
    /// Group it is listed in.
    pub group: Group,
    /// Its usual keys.
    pub defaults: Vec<Chord>,
    /// Fixed rows only describe their keys (typing a symbol, nudging, deleting).
    pub rebindable: bool,
    /// What a fixed row shows instead of keys.
    pub display: Option<&'static str>,
}

fn action(id: &'static str, scope: Scope, group: Group, defaults: Vec<Chord>) -> Action {
    Action {
        id,
        scope,
        group,
        defaults,
        rebindable: true,
        display: None,
    }
}

fn fixed(id: &'static str, scope: Scope, group: Group, display: &'static str) -> Action {
    Action {
        id,
        scope,
        group,
        defaults: Vec::new(),
        rebindable: false,
        display: Some(display),
    }
}

/// The drawing tools a key can pick, and their usual keys.
pub const TOOLS: [(&str, &str, Option<&str>); 12] = [
    ("drawing.tool.trendline", "trendline", Some("KeyT")),
    ("drawing.tool.horizontal", "horizontal", Some("KeyH")),
    ("drawing.tool.fibonacci", "fibonacci", Some("KeyF")),
    ("drawing.tool.rectangle", "rectangle", Some("KeyR")),
    ("drawing.tool.ray", "ray", None),
    ("drawing.tool.vertical", "vertical", None),
    ("drawing.tool.parallelChannel", "channel", None),
    ("drawing.tool.longPosition", "long-position", None),
    ("drawing.tool.shortPosition", "short-position", None),
    ("drawing.tool.text", "text", None),
    ("drawing.tool.arrow", "arrow", None),
    ("drawing.tool.measure", "measure", None),
];

/// Every action, in the order of the settings page.
pub fn actions() -> Vec<Action> {
    use Group as G;
    use Scope as S;
    let mut all = vec![
        action(
            "app.symbolSearch",
            S::Global,
            G::Navigation,
            vec![Chord::command("KeyK")],
        ),
        action(
            "chart.typeCandles",
            S::Chart,
            G::Chart,
            vec![Chord::key("KeyC")],
        ),
        action(
            "chart.typeLine",
            S::Chart,
            G::Chart,
            vec![Chord::key("KeyL")],
        ),
        action(
            "chart.toggleFootprint",
            S::Chart,
            G::Chart,
            vec![Chord::key("KeyF")],
        ),
        action("chart.expand", S::Chart, G::Chart, vec![Chord::key("KeyZ")]),
        fixed("chart.intervalPrompt", S::Chart, G::Chart, "0–9"),
        fixed("chart.symbolPrompt", S::Chart, G::Chart, "A–Z"),
        action(
            "drawing.undo",
            S::Drawing,
            G::Drawing,
            vec![Chord::command("KeyZ")],
        ),
        action(
            "drawing.redo",
            S::Drawing,
            G::Drawing,
            vec![Chord::command("KeyZ").shifted(), Chord::command("KeyY")],
        ),
        action(
            "drawing.copy",
            S::Drawing,
            G::Drawing,
            vec![Chord::command("KeyC")],
        ),
        action(
            "drawing.paste",
            S::Drawing,
            G::Drawing,
            vec![Chord::command("KeyV")],
        ),
        action(
            "drawing.duplicate",
            S::Drawing,
            G::Drawing,
            vec![Chord::command("KeyD")],
        ),
        fixed("drawing.delete", S::Drawing, G::Drawing, "Del / Backspace"),
        fixed(
            "drawing.nudge",
            S::Drawing,
            G::Drawing,
            "← ↑ → ↓ (Shift ×10)",
        ),
        fixed("drawing.cancel", S::Drawing, G::Drawing, "Esc"),
        fixed("drawing.measure", S::Drawing, G::Drawing, "Shift + drag"),
    ];
    for (id, _, code) in TOOLS {
        let defaults = code.map(Chord::alt).into_iter().collect();
        all.push(action(id, S::Drawing, G::Tools, defaults));
    }
    all.push(action(
        "replay.stepBack",
        S::Replay,
        G::Replay,
        vec![Chord::key("ArrowLeft")],
    ));
    all.push(action(
        "replay.stepForward",
        S::Replay,
        G::Replay,
        vec![Chord::key("ArrowRight")],
    ));
    all.push(action(
        "replay.playPause",
        S::Replay,
        G::Replay,
        vec![Chord::key("Space")],
    ));
    all
}

/// The tool a `drawing.tool.*` action picks.
pub fn tool_of(id: &str) -> Option<&'static str> {
    TOOLS
        .iter()
        .find(|(action, _, _)| *action == id)
        .map(|(_, tool, _)| *tool)
}

/// Why a key cannot be given to an action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check {
    /// The key can be given.
    Ok,
    /// The browser, the system or every text field needs it.
    Reserved,
    /// A fixed key such as Delete or Escape.
    Fixed,
    /// A bare letter or digit types a symbol or an interval.
    Typing,
    /// Other actions already use it where this one listens.
    Taken(Vec<&'static str>),
}

const RESERVED: [&str; 30] = [
    "mod+KeyW",
    "mod+KeyT",
    "mod+KeyN",
    "mod+KeyL",
    "mod+KeyR",
    "mod+KeyQ",
    "mod+KeyP",
    "mod+KeyS",
    "mod+KeyF",
    "mod+KeyH",
    "mod+KeyJ",
    "mod+Tab",
    "mod+shift+KeyT",
    "mod+shift+KeyN",
    "mod+shift+KeyW",
    "mod+shift+KeyR",
    "mod+shift+KeyI",
    "mod+shift+KeyJ",
    "alt+F4",
    "alt+ArrowLeft",
    "alt+ArrowRight",
    "F1",
    "F5",
    "F11",
    "F12",
    "mod+F5",
    "shift+F5",
    "mod+KeyA",
    "mod+KeyX",
    "mod+shift+F12",
];

const FIXED: [&str; 7] = [
    "Delete",
    "Backspace",
    "Escape",
    "Enter",
    "shift+ArrowLeft",
    "shift+ArrowRight",
    "Tab",
];

/// The keys a person chose; actions not listed keep their usual keys. An empty list unbinds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Keymap {
    /// Version of the saved form; 1.
    #[serde(default)]
    pub version: u32,
    /// Chosen keys by action id; `None` unbinds the action.
    #[serde(default)]
    pub overrides: BTreeMap<String, Option<Vec<Chord>>>,
}

/// At most this many keys per action, as in the old app.
pub const MOST_CHORDS: usize = 3;

impl Keymap {
    /// Reads a saved map; anything broken or unknown is left out.
    pub fn parse(text: &str) -> Self {
        let mut map: Keymap = serde_json::from_str(text).unwrap_or_default();
        let known = actions();
        map.overrides.retain(|id, chords| {
            let ok = known.iter().any(|one| one.id == id && one.rebindable);
            if let Some(list) = chords {
                list.retain(Chord::is_valid);
                list.truncate(MOST_CHORDS);
            }
            ok
        });
        map.version = 1;
        map
    }

    /// The map as saved.
    pub fn to_text(&self) -> String {
        let mut out = self.clone();
        out.version = 1;
        serde_json::to_string(&out).unwrap_or_default()
    }

    /// The keys an action answers to now.
    pub fn chords(&self, id: &str) -> Vec<Chord> {
        match self.overrides.get(id) {
            Some(Some(list)) => list.clone(),
            Some(None) => Vec::new(),
            None => actions()
                .into_iter()
                .find(|one| one.id == id)
                .map(|one| one.defaults)
                .unwrap_or_default(),
        }
    }

    /// The person chose other keys for this action.
    pub fn is_changed(&self, id: &str) -> bool {
        self.overrides.contains_key(id)
    }

    /// Whether a pressed key starts this action.
    pub fn is(&self, id: &str, pressed: &Chord) -> bool {
        self.chords(id).iter().any(|one| one == pressed)
    }

    /// The first action of these scopes the pressed key starts.
    pub fn action_for(&self, pressed: &Chord, scopes: &[Scope]) -> Option<&'static str> {
        actions()
            .into_iter()
            .filter(|one| one.rebindable && scopes.contains(&one.scope))
            .find(|one| self.is(one.id, pressed))
            .map(|one| one.id)
    }

    /// Whether `chord` may be added to `id`.
    pub fn check(&self, id: &str, chord: &Chord) -> Check {
        let index = chord.index();
        if !chord.is_valid() || RESERVED.contains(&index.as_str()) {
            return Check::Reserved;
        }
        if FIXED.contains(&index.as_str()) {
            return Check::Fixed;
        }
        let all = actions();
        let Some(me) = all.iter().find(|one| one.id == id) else {
            return Check::Reserved;
        };
        let bare = !chord.command && !chord.alt;
        let typed = chord.code.starts_with("Key") || chord.code.starts_with("Digit");
        // A bare letter is fine for the usual chart keys (C, L, F) but not for drawing and
        // replay keys, which would steal the first letter of a symbol.
        let usual = me.defaults.iter().any(|one| one == chord);
        if bare && typed && me.scope != Scope::Chart && !usual {
            return Check::Typing;
        }
        let taken: Vec<&'static str> = all
            .iter()
            .filter(|other| other.id != id && other.scope.meets(me.scope))
            .filter(|other| self.chords(other.id).iter().any(|one| one == chord))
            .map(|other| other.id)
            .collect();
        if taken.is_empty() {
            Check::Ok
        } else {
            Check::Taken(taken)
        }
    }

    /// Gives `chord` to `id`, taking it away from the actions that had it.
    pub fn bind(&mut self, id: &str, chord: Chord) {
        if let Check::Taken(others) = self.check(id, &chord) {
            for other in others {
                let left: Vec<Chord> = self
                    .chords(other)
                    .into_iter()
                    .filter(|one| *one != chord)
                    .collect();
                self.overrides.insert(other.into(), Some(left));
            }
        }
        let mut now = self.chords(id);
        if !now.contains(&chord) {
            now.insert(0, chord);
        }
        now.truncate(MOST_CHORDS);
        self.overrides.insert(id.into(), Some(now));
        self.tidy();
    }

    /// Takes one key away from an action.
    pub fn unbind(&mut self, id: &str, chord: &Chord) {
        let left: Vec<Chord> = self
            .chords(id)
            .into_iter()
            .filter(|one| one != chord)
            .collect();
        self.overrides.insert(id.into(), Some(left));
        self.tidy();
    }

    /// Gives an action its usual keys again.
    pub fn reset(&mut self, id: &str) {
        self.overrides.remove(id);
    }

    /// Gives every action its usual keys again.
    pub fn reset_all(&mut self) {
        self.overrides.clear();
    }

    /// Drops choices that equal the usual keys.
    fn tidy(&mut self) {
        let all = actions();
        self.overrides.retain(|id, chords| {
            let usual = all.iter().find(|one| one.id == id).map(|one| &one.defaults);
            let list = chords.clone().unwrap_or_default();
            usual != Some(&list)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_keys_work_until_changed() {
        let mut map = Keymap::default();
        assert!(map.is("drawing.undo", &Chord::command("KeyZ")));
        assert_eq!(
            map.action_for(&Chord::alt("KeyT"), &[Scope::Drawing]),
            Some("drawing.tool.trendline")
        );
        map.bind("drawing.undo", Chord::command("KeyU"));
        assert!(map.is("drawing.undo", &Chord::command("KeyU")));
        map.reset("drawing.undo");
        assert!(!map.is("drawing.undo", &Chord::command("KeyU")));
    }

    #[test]
    fn a_key_moves_from_the_action_that_had_it() {
        let mut map = Keymap::default();
        let key = Chord::alt("KeyT");
        assert_eq!(
            map.check("drawing.tool.ray", &key),
            Check::Taken(vec!["drawing.tool.trendline"])
        );
        map.bind("drawing.tool.ray", key.clone());
        assert!(map.is("drawing.tool.ray", &key));
        assert!(!map.is("drawing.tool.trendline", &key));
    }

    #[test]
    fn reserved_fixed_and_typing_keys_are_refused() {
        let map = Keymap::default();
        assert_eq!(
            map.check("drawing.undo", &Chord::command("KeyW")),
            Check::Reserved
        );
        assert_eq!(
            map.check("drawing.undo", &Chord::key("Delete")),
            Check::Reserved
        );
        assert_eq!(
            map.check("drawing.undo", &Chord::key("Escape")),
            Check::Reserved
        );
        assert_eq!(
            map.check("drawing.copy", &Chord::key("KeyQ")),
            Check::Typing
        );
        assert_eq!(map.check("chart.typeLine", &Chord::key("KeyQ")), Check::Ok);
    }

    #[test]
    fn a_saved_map_reads_back_and_drops_unknown_actions() {
        let mut map = Keymap::default();
        map.bind("replay.stepForward", Chord::key("Period"));
        let text = map
            .to_text()
            .replace("\"overrides\":{", "\"overrides\":{\"nope.x\":null,");
        let back = Keymap::parse(&text);
        assert!(back.is("replay.stepForward", &Chord::key("Period")));
        assert!(!back.overrides.contains_key("nope.x"));
        assert!(text.contains("\"mod\"") || !text.contains("command"));
    }
}
