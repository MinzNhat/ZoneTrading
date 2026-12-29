//! One set of drawings on several devices. Every change is kept as what a drawing was and what
//! it became, so changes of others stay and only the same field changed twice needs a choice.
use super::Drawing;
use crate::layout::same;
use serde_json::{json, Value};

/// One change of a drawing: how it was and how it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Mutation {
    /// Id of the drawing.
    pub id: String,
    /// `None` for a new drawing.
    pub before: Option<Drawing>,
    /// `None` for one that was deleted.
    pub after: Option<Drawing>,
}

impl Mutation {
    /// From what it became back to what it was.
    pub fn back(&self) -> Self {
        Self {
            id: self.id.clone(),
            before: self.after.clone(),
            after: self.before.clone(),
        }
    }

    /// The change as JSON, as it waits on the device.
    pub fn value(&self) -> Value {
        let side = |one: &Option<Drawing>| one.as_ref().map_or(Value::Null, Drawing::value);
        json!({ "id": self.id, "before": side(&self.before), "after": side(&self.after) })
    }

    /// A change as [`Mutation::value`] kept it.
    pub fn read(value: &Value) -> Option<Self> {
        let side = |key: &str| value.get(key).and_then(Drawing::read);
        let one = Self {
            id: value.get("id")?.as_str()?.to_string(),
            before: side("before"),
            after: side("after"),
        };
        (one.before.is_some() || one.after.is_some()).then_some(one)
    }
}

/// What a set of changes made of a newer saved set.
#[derive(Clone, Debug, PartialEq)]
pub struct Rebased {
    /// The drawings with the changes applied.
    pub drawings: Vec<Drawing>,
    /// Drawings whose change met another one of the same field, or a deletion.
    pub conflicts: Vec<String>,
}

fn same_value(one: Option<&Value>, other: Option<&Value>) -> bool {
    match (one, other) {
        (None, None) => true,
        (Some(one), Some(other)) => same(one, other),
        _ => false,
    }
}

pub(super) fn equal(one: Option<&Drawing>, other: Option<&Drawing>) -> bool {
    let value = |one: Option<&Drawing>| one.map(Drawing::value);
    same_value(value(one).as_ref(), value(other).as_ref())
}

/// The changed fields on top of what the drawing is by now; `None` when one of them was
/// changed elsewhere as well.
fn merged(current: &Drawing, before: &Drawing, after: &Drawing) -> Option<Drawing> {
    let mut merged = current.clone();
    for key in before.0.keys().chain(after.0.keys()) {
        let (old, new, now) = (before.0.get(key), after.0.get(key), current.0.get(key));
        if same_value(old, new) {
            continue;
        }
        if !same_value(now, old) && !same_value(now, new) {
            return None;
        }
        match new {
            Some(new) => merged.set(key, new.clone()),
            None => merged.remove(key),
        }
    }
    Some(merged)
}

/// Applies changes made on this device to the drawings Core has now.
pub fn rebase(base: &[Drawing], mutations: &[Mutation]) -> Rebased {
    let mut drawings = base.to_vec();
    let mut conflicts = Vec::new();
    for one in mutations {
        let place = drawings.iter().position(|drawing| drawing.id() == one.id);
        let current = place.map(|at| &drawings[at]);
        if equal(current, one.after.as_ref()) {
            continue;
        }
        let next = if equal(current, one.before.as_ref()) {
            Some(one.after.clone())
        } else {
            match (current, &one.before, &one.after) {
                (Some(now), Some(before), Some(after)) => merged(now, before, after).map(Some),
                _ => None,
            }
        };
        match (next, place) {
            (Some(Some(next)), Some(at)) => drawings[at] = next,
            (Some(Some(next)), None) => drawings.push(next),
            (Some(None), Some(at)) => {
                drawings.remove(at);
            }
            (Some(None), None) => {}
            (None, _) => conflicts.push(one.id.clone()),
        }
    }
    Rebased {
        drawings,
        conflicts,
    }
}

/// Adds a change to those that wait: two of one drawing become one.
pub fn add(waiting: &mut Vec<Mutation>, change: Mutation) {
    let Some(at) = waiting.iter().position(|one| one.id == change.id) else {
        waiting.push(change);
        return;
    };
    waiting[at].after = change.after;
    if equal(waiting[at].before.as_ref(), waiting[at].after.as_ref()) {
        waiting.remove(at);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn drawing(id: &str, price: f64) -> Drawing {
        Drawing::read(&json!({
            "id": id, "type": "horizontal", "price": price, "color": "#123456",
        }))
        .unwrap()
    }

    fn change(before: Option<Drawing>, after: Option<Drawing>) -> Mutation {
        let id = before.as_ref().or(after.as_ref()).unwrap().id().to_string();
        Mutation { id, before, after }
    }

    #[test]
    fn drawings_of_two_devices_come_together() {
        let local = change(None, Some(drawing("local", 1.0)));
        let both = rebase(&[drawing("remote", 1.0)], &[local]);
        assert_eq!(both.drawings.len(), 2);
        assert!(both.conflicts.is_empty());
    }

    #[test]
    fn another_colour_stays_under_a_new_price() {
        let mut remote = drawing("same", 10.0);
        remote.set("color", "#abcdef");
        let moved = change(Some(drawing("same", 10.0)), Some(drawing("same", 15.0)));
        let both = rebase(&[remote], &[moved]);
        assert!(both.conflicts.is_empty());
        assert_eq!(both.drawings[0].number("price"), Some(15.0));
        assert_eq!(both.drawings[0].word("color"), Some("#abcdef"));
    }

    #[test]
    fn what_changed_twice_waits_for_a_choice() {
        let moved = change(Some(drawing("same", 10.0)), Some(drawing("same", 15.0)));
        let moved = std::slice::from_ref(&moved);
        let twice = rebase(&[drawing("same", 12.0)], moved);
        assert_eq!(twice.conflicts, ["same"]);
        assert_eq!(twice.drawings[0].number("price"), Some(12.0));
        assert_eq!(rebase(&[], moved).conflicts, ["same"]);
        let gone = change(Some(drawing("same", 10.0)), None);
        let gone = rebase(&[drawing("same", 12.0)], &[gone]);
        assert_eq!(gone.conflicts, ["same"]);
        // It had arrived, only the answer was lost. The server writes 15 for 15.0.
        let mut there = drawing("same", 15.0);
        there.set("price", 15);
        assert!(rebase(&[there], moved).conflicts.is_empty());
    }

    #[test]
    fn changes_that_wait_become_one() {
        let (a, b) = (drawing("a", 1.0), drawing("a", 2.0));
        let mut waiting = Vec::new();
        add(&mut waiting, change(None, Some(a.clone())));
        add(&mut waiting, change(Some(a), Some(b.clone())));
        assert_eq!(waiting, [change(None, Some(b.clone()))]);
        add(&mut waiting, change(Some(b), None));
        assert!(waiting.is_empty());
        let one = change(None, Some(drawing("a", 1.0)));
        assert_eq!(Mutation::read(&one.value()), Some(one));
    }
}
