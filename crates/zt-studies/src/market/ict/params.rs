//! The values the ICT engine works with: the old app's defaults, what is saved, and the switches
//! of the module.
use super::{table, Module, GATES};
use serde_json::Value;
use std::collections::HashMap;
use table::Usual;

enum Held {
    On(bool),
    Number(f64),
    Word(String),
}

/// The settings of one ICT module: the saved ones, defaults for the rest, and its switches.
pub struct Params(HashMap<&'static str, Held>);

impl Params {
    /// Settings from the saved ones of this module, with defaults where nothing is saved.
    pub fn of(saved: Option<&Value>, module: &Module) -> Self {
        let mut all = HashMap::with_capacity(table::ALL.len());
        for (key, usual, _) in table::ALL {
            let stored = saved.and_then(|one| one.get(key));
            let value = match (usual, stored) {
                (Usual::On(_), Some(Value::Bool(on))) => Held::On(*on),
                (Usual::Number(_), Some(Value::Number(number))) => {
                    Held::Number(number.as_f64().unwrap_or_default())
                }
                (Usual::Word(_), Some(Value::String(text))) => Held::Word(text.clone()),
                (Usual::Word(_), Some(Value::Number(number))) => {
                    let size = number.as_f64().unwrap_or(10.0).clamp(1.0, 64.0);
                    Held::Word(format!("{size}"))
                }
                (Usual::On(on), _) => Held::On(*on),
                (Usual::Number(number), _) => Held::Number(*number),
                (Usual::Word(word), _) => Held::Word((*word).into()),
            };
            all.insert(*key, value);
        }
        for gate in GATES.iter().filter(|gate| !module.chooses(gate)) {
            all.insert(gate, Held::On(module.gates.contains(gate)));
        }
        Self(all)
    }

    /// A number setting; 0 when it is not set or not a number.
    pub fn number(&self, key: &str) -> f64 {
        match self.0.get(key) {
            Some(Held::Number(number)) => *number,
            Some(Held::Word(word)) => word.parse().unwrap_or_default(),
            _ => 0.0,
        }
    }

    /// A switch setting; false when it is not set.
    pub fn flag(&self, key: &str) -> bool {
        matches!(self.0.get(key), Some(Held::On(true)))
    }

    /// A text setting; empty when it is not set.
    pub fn word(&self, key: &str) -> String {
        match self.0.get(key) {
            Some(Held::Word(word)) => word.clone(),
            Some(Held::Number(number)) => format!("{number}"),
            _ => String::new(),
        }
    }
}
