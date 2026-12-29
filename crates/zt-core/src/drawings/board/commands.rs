//! Editing commands on board drawings (selection, text, style, alerts, clipboard, z-order).

use super::{Board, PASTE_BARS};
use crate::{
    drawings::{
        alerts, build, edit, number,
        plane::{Anchor, Plane},
        settings,
        sync::Mutation,
        templates,
        tools::Tool,
        Drawing, Kind,
    },
    layout::Ids,
};
use serde_json::{Map, Value};

impl Board {
    /// Makes this drawing the only chosen one.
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

    /// Saves the text of a drawing; an empty text drawing is removed.
    pub fn set_text(&mut self, id: &str, text: &str) {
        self.typed = None;
        self.live_text = None;
        self.live_selection = None;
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

    /// Changes every chosen drawing that is not locked.
    pub(super) fn each(&mut self, change: impl Fn(&Drawing) -> Option<Drawing>) {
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

    /// Deletes the chosen drawings that are not locked. `false` when none went.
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
    pub fn nudge(&mut self, plane: &Plane<'_>, dx: f64, dy: f64) -> bool {
        if self.chosen.is_empty() {
            return false;
        }
        // Sideways it goes from candle to candle.
        let dx = dx * (plane.view.spacing.max(1.0));
        self.each(|one| edit::shift(one, plane, (dx, dy)));
        true
    }

    /// Copies the chosen drawings. `false` when none are chosen.
    pub fn copy(&mut self) -> bool {
        self.copied = self.chosen().into_iter().cloned().collect();
        !self.copied.is_empty()
    }

    /// Pastes what was copied, a little to the right and lower. `false` when nothing was copied.
    pub fn paste(&mut self, plane: &Plane<'_>, ids: &mut Ids) -> bool {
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

    /// Copies and pastes the chosen drawings in one step. `false` when none are chosen.
    pub fn duplicate(&mut self, plane: &Plane<'_>, ids: &mut Ids) -> bool {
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

    /// Locks or unlocks the chosen drawings.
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
    pub fn add_alert(&mut self, price: f64, plane: &Plane<'_>, ids: &mut Ids) {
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

    /// Hides the chosen drawings and chooses none.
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
    pub fn dress(&mut self, id: &str, style: Option<&Map<String, Value>>, plane: &Plane<'_>) {
        let Some(tool) = self.get(id).and_then(Tool::made) else {
            return;
        };
        let nowhere = [(); 4].map(|_| Anchor::new(0.0, 0.0));
        let fresh = build::new(tool, "", &nowhere, plane, None);
        self.alter(id, |one| templates::dress(one, &fresh, style));
    }

    pub(super) fn alter(&mut self, id: &str, change: impl FnOnce(&mut Drawing)) {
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
}

pub(super) fn removal(one: &Drawing) -> Mutation {
    Mutation {
        id: one.id().to_string(),
        before: Some(one.clone()),
        after: None,
    }
}
