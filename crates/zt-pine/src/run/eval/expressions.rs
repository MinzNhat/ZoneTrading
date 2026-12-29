//! Expression evaluation, series lookups, identifier resolution, and function calls.

use super::{
    mix, name_hash, same, Args, Done, Flow, Function, ObjectData, QuickMap, Run, Value, MOST_DEPTH,
};
use crate::{library::builtins as library, source::parser::Expr};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

impl Run {
    pub fn series(&self, name: &str, back: usize) -> Option<Value> {
        let Some(at) = self.bar.checked_sub(back) else {
            return Some(Value::Na);
        };
        let candle = self.candles.get(at)?;
        let (o, h, l, c, v) = (
            candle.open,
            candle.high,
            candle.low,
            candle.close,
            candle.volume,
        );
        let value = match name {
            "open" => o,
            "high" => h,
            "low" => l,
            "close" => c,
            "volume" => v,
            "hl2" => (h + l) / 2.0,
            "hlc3" => (h + l + c) / 3.0,
            "ohlc4" => (o + h + l + c) / 4.0,
            "hlcc4" => (h + l + c + c) / 4.0,
            "time" | "time_close" => {
                let start = candle.time.value() as f64 * 1000.0;
                if name == "time" {
                    start
                } else {
                    start + crate::library::time::period_seconds(&self.period) as f64 * 1000.0
                }
            }
            "bar_index" => at as f64,
            _ => return None,
        };
        Some(Value::Num(value))
    }

    pub fn expr(&mut self, expr: &Expr) -> Done<Value> {
        self.tick_step()?;
        Ok(match expr {
            Expr::Number(value) => Value::Num(*value),
            Expr::Text(text) => Value::Text(Rc::from(text.as_str())),
            Expr::Bool(on) => Value::Bool(*on),
            Expr::Na => Value::Na,
            Expr::Colour(c) => Value::Colour(*c),
            Expr::Name(name) => self.name(name)?,
            Expr::Call { name, args, site } => self.call(name, args, *site)?,
            Expr::Field(target, field) => {
                let base = self.expr(target)?;
                match base {
                    Value::Object(obj) => {
                        obj.borrow().fields.get(field).cloned().unwrap_or_default()
                    }
                    _ => Value::Na,
                }
            }
            Expr::Back { value, back, site } => {
                let back = self.expr(back)?.num();
                if back.is_nan() || back < 0.0 {
                    return self.fail("History must be zero or more");
                }
                let back = back as usize;
                if let Expr::Name(name) = value.as_ref() {
                    if let Some(key) = self.find(name) {
                        let at = self.bar.checked_sub(back);
                        let cell = self.cells.get(&key);
                        return Ok(match (at, cell) {
                            (Some(at), Some(cell)) => cell.at(at),
                            _ => Value::Na,
                        });
                    }
                    if let Some(found) = self.series(name, back) {
                        return Ok(found);
                    }
                }
                let now = self.expr(value)?;
                let key = mix(self.ctx, u64::from(*site) | (1 << 40));
                self.write(key, now, false);
                let at = self.bar.checked_sub(back);
                match at {
                    Some(at) => self
                        .cells
                        .get(&key)
                        .map(|one| one.at(at))
                        .unwrap_or_default(),
                    None => Value::Na,
                }
            }
            Expr::Unary(op, value) => {
                let value = self.expr(value)?;
                match *op {
                    "-" => Value::Num(-value.num()),
                    _ => Value::Bool(!value.truth()),
                }
            }
            Expr::Binary(op, left, right) => {
                let left = self.expr(left)?;
                match *op {
                    "and" if !left.truth() => return Ok(Value::Bool(false)),
                    "or" if left.truth() => return Ok(Value::Bool(true)),
                    _ => {}
                }
                let right = self.expr(right)?;
                library::arithmetic(op, &left, &right)
            }
            Expr::Choose(test, yes, no) => {
                if self.expr(test)?.truth() {
                    self.expr(yes)?
                } else {
                    self.expr(no)?
                }
            }
            Expr::List(all) => {
                let mut values = Vec::with_capacity(all.len());
                for one in all {
                    values.push(self.expr(one)?);
                }
                Value::Tuple(Rc::new(values))
            }
            Expr::If {
                branches,
                otherwise,
            } => {
                for (test, body) in branches {
                    if self.expr(test)?.truth() {
                        return Ok(self.block_in(body, true)?.0);
                    }
                }
                match otherwise {
                    Some(body) => self.block_in(body, true)?.0,
                    None => Value::Na,
                }
            }
            Expr::Switch { subject, cases } => {
                let subject = match subject {
                    Some(one) => Some(self.expr(one)?),
                    None => None,
                };
                for (test, body) in cases {
                    let hit = match (test, &subject) {
                        (None, _) => true,
                        (Some(test), Some(subject)) => same(&self.expr(test)?, subject),
                        (Some(test), None) => self.expr(test)?.truth(),
                    };
                    if hit {
                        return Ok(self.block_in(body, true)?.0);
                    }
                }
                Value::Na
            }
            Expr::For {
                name,
                from,
                to,
                step,
                body,
            } => {
                let from = self.expr(from)?.num();
                let to = self.expr(to)?.num();
                if from.is_nan() || to.is_nan() {
                    return Ok(Value::Na);
                }
                let step = match step {
                    Some(one) => self.expr(one)?.num().abs(),
                    None => 1.0,
                };
                if step <= 0.0 || step.is_nan() {
                    return self.fail("The step of for must be more than zero");
                }
                let down = to < from;
                let key = mix(self.ctx, name_hash(name) ^ 0x5151);
                let mut at = from;
                let mut last = Value::Na;
                // One scope for the whole loop: a turn's names are declared again on the
                // next turn, so keeping the scope spares building it every time.
                self.scopes.push(QuickMap::default());
                let mut ended = Ok(());
                while (!down && at <= to) || (down && at >= to) {
                    self.write(key, Value::Num(at), false);
                    self.bind(name, key);
                    match self.block_in(body, false) {
                        Ok((value, flow)) => {
                            last = value;
                            if flow == Flow::Break {
                                break;
                            }
                        }
                        Err(problem) => {
                            ended = Err(problem);
                            break;
                        }
                    }
                    at += if down { -step } else { step };
                }
                self.scopes.pop();
                ended?;
                last
            }
            Expr::ForIn { names, list, body } => {
                let items: Vec<Value> = match self.expr(list)? {
                    Value::List(all) => all.borrow().clone(),
                    Value::Tuple(all) => all.as_ref().clone(),
                    _ => Vec::new(),
                };
                let mut last = Value::Na;
                for (index, item) in items.into_iter().enumerate() {
                    self.scopes.push(QuickMap::default());
                    let pairs: Vec<(String, Value)> = match names.len() {
                        1 => vec![(names[0].clone(), item)],
                        _ => vec![
                            (names[0].clone(), Value::Num(index as f64)),
                            (names[1].clone(), item),
                        ],
                    };
                    for (name, value) in pairs {
                        let key = mix(self.ctx, name_hash(&name) ^ 0x7171);
                        self.write(key, value, false);
                        self.bind(&name, key);
                    }
                    let found = self.block_in(body, false);
                    self.scopes.pop();
                    let (value, flow) = found?;
                    last = value;
                    if flow == Flow::Break {
                        break;
                    }
                }
                last
            }
            Expr::While { test, body } => {
                let mut last = Value::Na;
                while self.expr(test)?.truth() {
                    let (value, flow) = self.block_in(body, true)?;
                    last = value;
                    if flow == Flow::Break {
                        break;
                    }
                }
                last
            }
        })
    }

    pub(super) fn name(&mut self, name: &str) -> Done<Value> {
        if let Some(key) = self.find(name) {
            return Ok(self
                .cells
                .get(&key)
                .map(|one| one.now.clone())
                .unwrap_or_default());
        }
        if let Some(found) = self.series(name, 0) {
            return Ok(found);
        }
        if let Some((head, rest)) = name.split_once('.') {
            if let Some(members) = self.enums.get(head) {
                if let Some(val) = members.get(rest) {
                    return Ok(Value::Text(Rc::from(val.as_str())));
                }
            }
            if let Some(root_key) = self.find(head) {
                let mut current = self
                    .cells
                    .get(&root_key)
                    .map(|one| one.now.clone())
                    .unwrap_or_default();
                for seg in rest.split('.') {
                    current = match current {
                        Value::Object(obj) => {
                            obj.borrow().fields.get(seg).cloned().unwrap_or_default()
                        }
                        _ => Value::Na,
                    };
                }
                return Ok(current);
            }
        }
        match library::constant(self, name) {
            Some(found) => Ok(found),
            None => self.fail(format!("Unknown name '{name}'")),
        }
    }

    pub fn evaluate_args(&mut self, args: &[(Option<String>, Expr)]) -> Done<Args> {
        let mut found = Args::default();
        for (name, expr) in args {
            let value = self.expr(expr)?;
            match name {
                Some(name) => found.named.push((name.clone(), value)),
                None => found.list.push(value),
            }
            if let (None, Expr::Name(word)) = (name, expr) {
                found.source.get_or_insert(word.clone());
            }
            if let (Some(key), Expr::Name(word)) = (name, expr) {
                if key == "defval" {
                    found.source = Some(word.clone());
                }
            }
        }
        Ok(found)
    }

    pub(super) fn call(
        &mut self,
        name: &str,
        args: &[(Option<String>, Expr)],
        site: u32,
    ) -> Done<Value> {
        let key = mix(self.ctx, u64::from(site));
        // `request.security(sym, tf, expr, ...)` evaluates `expr` on resampled higher-TF candles.
        if name == "request.security" {
            return self.eval_security(args, key);
        }
        if name == "request.security_lower_tf" {
            return self.eval_lower_tf(args, key);
        }
        // UDT constructor: `MyType.new(...)`.
        if let Some(type_name) = name.strip_suffix(".new") {
            if let Some(fields) = self.types.get(type_name).cloned() {
                let given = self.evaluate_args(args)?;
                let mut map = HashMap::new();
                for (at, (fname, default_expr)) in fields.iter().enumerate() {
                    let val = match given.get(at, fname) {
                        Some(v) => v,
                        None => match default_expr {
                            Some(e) => self.expr(e)?,
                            None => Value::Na,
                        },
                    };
                    map.insert(fname.clone(), val);
                }
                return Ok(Value::Object(Rc::new(RefCell::new(ObjectData {
                    type_name: type_name.to_string(),
                    fields: map,
                }))));
            }
        }
        if let Some(function) = self.functions.get(name).cloned() {
            return self.call_own(&function, args, key);
        }
        let mut values = self.evaluate_args(args)?;
        values.key = key;
        // A method: `x.f(a)` is the f of the kind of x, or a user-defined `method f(this, ...)`.
        let resolved = match name.strip_prefix('.') {
            Some(method) => {
                if let Some(function) = self.functions.get(method).cloned() {
                    return self.call_own_values(&function, values, key);
                }
                match values.list.first() {
                    Some(Value::List(_)) => format!("array.{method}"),
                    Some(Value::Matrix(_)) => format!("matrix.{method}"),
                    Some(Value::Map(_)) => format!("map.{method}"),
                    Some(Value::Object(obj)) if method == "copy" => {
                        let cloned = obj.borrow().clone();
                        return Ok(Value::Object(Rc::new(RefCell::new(cloned))));
                    }
                    Some(Value::Handle(kind, _)) => format!("{kind}.{method}"),
                    Some(Value::Text(_)) => format!("str.{method}"),
                    _ => return self.fail(format!("Unknown method '{method}'")),
                }
            }
            None => match name.rsplit_once('.') {
                // A method on a variable: `a.push(x)`, `m.get(0, 0)`, `obj.my_method(1)`, or on
                // a field of one: `side.live.size()`.
                Some((base, method))
                    if self.find(base.split('.').next().unwrap_or(base)).is_some() =>
                {
                    let target = self.name(base)?;
                    if let Some(function) = self.functions.get(method).cloned() {
                        values.list.insert(0, target);
                        return self.call_own_values(&function, values, key);
                    }
                    if let Value::Object(obj) = &target {
                        if method == "copy" {
                            let cloned = obj.borrow().clone();
                            return Ok(Value::Object(Rc::new(RefCell::new(cloned))));
                        }
                    }
                    let kind = match &target {
                        Value::List(_) => "array",
                        Value::Matrix(_) => "matrix",
                        Value::Map(_) => "map",
                        Value::Handle(kind, _) => kind,
                        Value::Text(_) => "str",
                        _ => return self.fail(format!("Unknown method '{method}'")),
                    };
                    values.list.insert(0, target);
                    format!("{kind}.{method}")
                }
                _ => return library::call(self, name, values),
            },
        };
        library::call(self, &resolved, values)
    }

    pub(super) fn call_own_values(
        &mut self,
        function: &Function,
        given: Args,
        key: u64,
    ) -> Done<Value> {
        if self.frames.len() >= MOST_DEPTH {
            return self.fail("Functions call each other too deeply");
        }
        let saved_ctx = self.ctx;
        self.ctx = key;
        self.frames.push(self.scopes.len());
        self.scopes.push(QuickMap::default());
        let mut problem = None;
        for (at, (param, usual)) in function.params.iter().enumerate() {
            let value = match given.get(at, param) {
                Some(value) => value,
                None => match usual {
                    Some(expr) => match self.expr(expr) {
                        Ok(value) => value,
                        Err(found) => {
                            problem = Some(found);
                            break;
                        }
                    },
                    None => Value::Na,
                },
            };
            let cell = mix(key, 0xfeed_0000 + at as u64);
            self.write(cell, value, false);
            self.bind(param, cell);
        }
        let found = match problem {
            Some(problem) => Err(problem),
            None => self.block_in(&function.body, false).map(|(value, _)| value),
        };
        self.scopes.pop();
        self.frames.pop();
        self.ctx = saved_ctx;
        found
    }

    pub(super) fn call_own(
        &mut self,
        function: &Function,
        args: &[(Option<String>, Expr)],
        key: u64,
    ) -> Done<Value> {
        if self.frames.len() >= MOST_DEPTH {
            return self.fail("Functions call each other too deeply");
        }
        let given = self.evaluate_args(args)?;
        let saved_ctx = self.ctx;
        self.ctx = key;
        self.frames.push(self.scopes.len());
        self.scopes.push(QuickMap::default());
        let mut problem = None;
        for (at, (param, usual)) in function.params.iter().enumerate() {
            let value = match given.get(at, param) {
                Some(value) => value,
                None => match usual {
                    Some(expr) => match self.expr(expr) {
                        Ok(value) => value,
                        Err(found) => {
                            problem = Some(found);
                            break;
                        }
                    },
                    None => Value::Na,
                },
            };
            let cell = mix(key, 0xfeed_0000 + at as u64);
            self.write(cell, value, false);
            self.bind(param, cell);
        }
        let found = match problem {
            Some(problem) => Err(problem),
            None => self.block_in(&function.body, false).map(|(value, _)| value),
        };
        self.scopes.pop();
        self.frames.pop();
        self.ctx = saved_ctx;
        found
    }
}
