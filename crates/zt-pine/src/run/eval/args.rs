//! Evaluated call arguments (Args) and deep value cloner (Copies).

use super::{MatrixData, ObjectData, Value};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(Default)]
pub struct Args {
    pub list: Vec<Value>,
    pub named: Vec<(String, Value)>,
    /// The name of the first plain name given, for `input.source(close)`.
    pub source: Option<String>,
    pub key: u64,
}

impl Args {
    pub fn get(&self, at: usize, name: &str) -> Option<Value> {
        self.named
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
            .or_else(|| self.list.get(at).cloned())
    }

    pub fn num(&self, at: usize, name: &str) -> f64 {
        self.get(at, name).map_or(f64::NAN, |one| one.num())
    }

    pub fn num_or(&self, at: usize, name: &str, usual: f64) -> f64 {
        match self.get(at, name) {
            Some(value) if !value.is_na() => value.num(),
            _ => usual,
        }
    }

    pub fn text(&self, at: usize, name: &str) -> Option<String> {
        match self.get(at, name)? {
            Value::Na => None,
            other => Some(other.text()),
        }
    }

    pub fn colour(&self, at: usize, name: &str) -> Option<u32> {
        self.get(at, name).and_then(|one| one.colour())
    }

    pub fn flag(&self, at: usize, name: &str, usual: bool) -> bool {
        match self.get(at, name) {
            Some(Value::Na) | None => usual,
            Some(value) => value.truth(),
        }
    }
}

/// Deep copies of a script's lists, maps, matrices and objects, each copied once so two
/// names for one list still name one list in the copy.
#[derive(Default)]
pub(super) struct Copies {
    done: HashMap<usize, Value>,
}

impl Copies {
    pub(super) fn of(&mut self, value: &Value) -> Value {
        let key = match value {
            Value::List(one) => Rc::as_ptr(one) as *const () as usize,
            Value::Map(one) => Rc::as_ptr(one) as *const () as usize,
            Value::Matrix(one) => Rc::as_ptr(one) as *const () as usize,
            Value::Object(one) => Rc::as_ptr(one) as *const () as usize,
            Value::Tuple(one) => Rc::as_ptr(one) as *const () as usize,
            _ => return value.clone(),
        };
        if let Some(done) = self.done.get(&key) {
            return done.clone();
        }
        let copy = match value {
            Value::List(one) => {
                let fresh = Rc::new(RefCell::new(Vec::new()));
                self.done.insert(key, Value::List(fresh.clone()));
                let items: Vec<Value> = one.borrow().iter().map(|v| self.of(v)).collect();
                *fresh.borrow_mut() = items;
                Value::List(fresh)
            }
            Value::Map(one) => {
                let fresh = Rc::new(RefCell::new(Vec::new()));
                self.done.insert(key, Value::Map(fresh.clone()));
                let items: Vec<(Value, Value)> = one
                    .borrow()
                    .iter()
                    .map(|(k, v)| (self.of(k), self.of(v)))
                    .collect();
                *fresh.borrow_mut() = items;
                Value::Map(fresh)
            }
            Value::Matrix(one) => {
                let fresh = Rc::new(RefCell::new(MatrixData::default()));
                self.done.insert(key, Value::Matrix(fresh.clone()));
                let old = one.borrow();
                let data = old.data.iter().map(|v| self.of(v)).collect();
                *fresh.borrow_mut() = MatrixData {
                    rows: old.rows,
                    cols: old.cols,
                    data,
                };
                Value::Matrix(fresh)
            }
            Value::Object(one) => {
                let fresh = Rc::new(RefCell::new(ObjectData::default()));
                self.done.insert(key, Value::Object(fresh.clone()));
                let old = one.borrow();
                let fields = old
                    .fields
                    .iter()
                    .map(|(k, v)| (k.clone(), self.of(v)))
                    .collect();
                *fresh.borrow_mut() = ObjectData {
                    type_name: old.type_name.clone(),
                    fields,
                };
                Value::Object(fresh)
            }
            Value::Tuple(one) => {
                let items: Vec<Value> = one.iter().map(|v| self.of(v)).collect();
                Value::Tuple(Rc::new(items))
            }
            _ => unreachable!(),
        };
        self.done.insert(key, copy.clone());
        copy
    }
}
