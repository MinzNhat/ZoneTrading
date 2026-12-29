//! Statement execution (if, or, while, switch, declarations, and assignments).

use super::{mix, Done, Flow, QuickMap, Run, Value};
use crate::{
    library::builtins as library,
    source::parser::{Keep, Stmt},
};

impl Run {
    pub(super) fn block_in(&mut self, block: &[Stmt], scoped: bool) -> Done<(Value, Flow)> {
        if scoped {
            self.scopes.push(QuickMap::default());
        }
        let mut last = Value::Na;
        let mut flow = Flow::Next;
        for stmt in block {
            let (value, next) = match self.statement(stmt) {
                Ok(found) => found,
                Err(problem) => {
                    if scoped {
                        self.scopes.pop();
                    }
                    return Err(problem);
                }
            };
            last = value;
            if next != Flow::Next {
                flow = next;
                break;
            }
        }
        if scoped {
            self.scopes.pop();
        }
        Ok((last, flow))
    }

    pub(super) fn statement(&mut self, stmt: &Stmt) -> Done<(Value, Flow)> {
        self.tick_step()?;
        match stmt {
            Stmt::Expr(expr, line) => {
                self.line = *line;
                let value = self.expr(expr)?;
                Ok((value, Flow::Next))
            }
            Stmt::Declare {
                names,
                keep,
                value,
                site,
                line,
            } => {
                self.line = *line;
                let key = mix(self.ctx, u64::from(*site));
                if *keep == Keep::Var && self.cells.get(&key).is_some_and(|one| one.set) {
                    for (at, name) in names.iter().enumerate() {
                        self.bind(name, mix(key, at as u64));
                    }
                    let first = self.cells.get(&mix(key, 0)).map(|one| one.now.clone());
                    return Ok((first.unwrap_or_default(), Flow::Next));
                }
                let found = self.expr(value)?;
                let keep_on = *keep == Keep::Var;
                if names.len() == 1 {
                    let cell = mix(key, 0);
                    self.write(cell, found.clone(), keep_on);
                    self.cells.entry(key).or_default().set = true;
                    self.bind(&names[0], cell);
                } else {
                    let parts = match &found {
                        Value::Tuple(all) => all.as_ref().clone(),
                        Value::Na => vec![Value::Na; names.len()],
                        _ => return self.fail("Expected several values on the right"),
                    };
                    for (at, name) in names.iter().enumerate() {
                        let cell = mix(key, at as u64);
                        self.write(cell, parts.get(at).cloned().unwrap_or_default(), keep_on);
                        self.bind(name, cell);
                    }
                    self.cells.entry(key).or_default().set = true;
                }
                Ok((found, Flow::Next))
            }
            Stmt::Assign {
                name,
                op,
                value,
                line,
            } => {
                self.line = *line;
                let Some(key) = self.find(name) else {
                    return self.fail(format!("Undeclared '{name}'"));
                };
                let right = self.expr(value)?;
                let result = if *op == ":=" {
                    right
                } else {
                    let left = self
                        .cells
                        .get(&key)
                        .map(|one| one.now.clone())
                        .unwrap_or_default();
                    library::arithmetic(op, &left, &right)
                };
                let keep = self.cells.get(&key).is_some_and(|one| one.keep);
                self.write(key, result.clone(), keep);
                Ok((result, Flow::Next))
            }
            Stmt::AssignField {
                path,
                op,
                value,
                line,
            } => {
                self.line = *line;
                let right = self.expr(value)?;
                let Some(root_key) = self.find(&path[0]) else {
                    return self.fail(format!("Undeclared '{}'", path[0]));
                };
                let mut current = self
                    .cells
                    .get(&root_key)
                    .map(|one| one.now.clone())
                    .unwrap_or_default();
                for seg in &path[1..path.len() - 1] {
                    current = match current {
                        Value::Object(obj) => {
                            obj.borrow().fields.get(seg).cloned().unwrap_or_default()
                        }
                        _ => Value::Na,
                    };
                }
                let last = &path[path.len() - 1];
                if let Value::Object(obj) = current {
                    let mut guard = obj.borrow_mut();
                    let next = if *op == ":=" {
                        right
                    } else {
                        let left = guard.fields.get(last).cloned().unwrap_or_default();
                        library::arithmetic(op, &left, &right)
                    };
                    guard.fields.insert(last.clone(), next.clone());
                    return Ok((next, Flow::Next));
                }
                Ok((Value::Na, Flow::Next))
            }
            Stmt::Function { .. } | Stmt::TypeDef { .. } | Stmt::EnumDef { .. } | Stmt::Nothing => {
                Ok((Value::Na, Flow::Next))
            }
            Stmt::Break => Ok((Value::Na, Flow::Break)),
            Stmt::Continue => Ok((Value::Na, Flow::Continue)),
        }
    }
}
