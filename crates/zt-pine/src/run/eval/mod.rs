//! Runs a script once for every bar, oldest first. A name, a `[]` and a stateful call each own a
//! cell or a state per place they are written and per call of the function around them, so
//! `x[1]` and `ta.ema` behave as in Pine.
mod args;
mod cell;
mod expressions;
mod statements;

pub(crate) use args::Args;
use args::Copies;
pub(crate) use cell::{Cell, State};

use crate::{
    library::broker::Broker,
    source::parser::{Expr, Stmt},
    Output, Problem,
};
use serde_json::{Map, Value as Json};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use zt_core::market::Candle;

/// A quick hash for the run's own tables: their keys are already mixed numbers or short
/// names, so the default hasher's protection against crafted keys only costs time.
#[derive(Default, Clone, Copy)]
pub struct Quick(u64);

impl std::hash::Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u64(u64::from(*byte));
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
}

pub type QuickMap<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<Quick>>;

/// More steps than this, plus `STEPS_PER_BAR` for each bar, and the script stops.
const MOST_STEPS: u64 = 30_000_000;
const STEPS_PER_BAR: u64 = 4_000;
pub(super) const MOST_DEPTH: usize = 64;
/// The most different warnings one run keeps.
const MOST_WARNINGS: usize = 20;

#[derive(Clone, Debug, Default)]
pub struct ObjectData {
    pub type_name: String,
    pub fields: HashMap<String, Value>,
}

#[derive(Clone, Debug, Default)]
pub struct MatrixData {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<Value>,
}

#[derive(Clone, Debug, Default)]
pub enum Value {
    #[default]
    Na,
    Num(f64),
    Bool(bool),
    Text(Rc<str>),
    /// rrggbbaa.
    Colour(u32),
    Tuple(Rc<Vec<Value>>),
    List(Rc<RefCell<Vec<Value>>>),
    Object(Rc<RefCell<ObjectData>>),
    Matrix(Rc<RefCell<MatrixData>>),
    Map(Rc<RefCell<Vec<(Value, Value)>>>),
    /// A plot, hline, label, line, box, table or polyline, by its kind and number.
    Handle(&'static str, usize),
}

impl Value {
    pub fn num(&self) -> f64 {
        match self {
            Value::Num(value) => *value,
            Value::Bool(on) => f64::from(u8::from(*on)),
            _ => f64::NAN,
        }
    }

    pub fn is_na(&self) -> bool {
        match self {
            Value::Na => true,
            Value::Num(value) => value.is_nan(),
            _ => false,
        }
    }

    pub fn truth(&self) -> bool {
        match self {
            Value::Bool(on) => *on,
            Value::Num(value) => !value.is_nan() && *value != 0.0,
            Value::Na => false,
            _ => true,
        }
    }

    pub fn text(&self) -> String {
        match self {
            Value::Text(text) => text.to_string(),
            Value::Num(value) if value.is_nan() => "NaN".into(),
            Value::Num(value) => crate::library::text::number_text(*value, None),
            Value::Bool(on) => on.to_string(),
            Value::Na => "NaN".into(),
            Value::Colour(c) => format!("#{c:08X}"),
            _ => String::new(),
        }
    }

    pub fn colour(&self) -> Option<u32> {
        match self {
            Value::Colour(c) => Some(*c),
            _ => None,
        }
    }
}

pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Text(x), Value::Text(y)) => x == y,
        (Value::Colour(x), Value::Colour(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Handle(k, x), Value::Handle(l, y)) => k == l && x == y,
        (Value::Na, Value::Na) => true,
        _ => {
            let (x, y) = (a.num(), b.num());
            !x.is_nan() && x == y
        }
    }
}

pub fn mix(a: u64, b: u64) -> u64 {
    let mut h = a ^ 0x9e37_79b9_7f4a_7c15;
    h = h.wrapping_mul(0x100_0000_01b3) ^ b;
    h ^= h >> 29;
    h.wrapping_mul(0xbf58_476d_1ce4_e5b9)
}

pub(super) fn name_hash(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

pub struct Function {
    pub params: Vec<(String, Option<Expr>)>,
    pub body: Vec<Stmt>,
}

#[derive(PartialEq)]
pub(super) enum Flow {
    Next,
    Break,
    Continue,
}

pub struct Run {
    pub candles: Rc<[Candle]>,
    pub bar: usize,
    pub saved: Rc<Map<String, Json>>,
    pub symbol: Rc<str>,
    pub period: Rc<str>,
    pub tick: f64,
    pub out: Output,
    pub strategy: Broker,
    pub(crate) functions: QuickMap<String, Rc<Function>>,
    pub(crate) types: QuickMap<String, Vec<(String, Option<Expr>)>>,
    pub(crate) enums: HashMap<String, HashMap<String, String>>,
    /// The titles of each enum's members, in the order they were written.
    pub(crate) enum_titles: Vec<Vec<String>>,
    /// Cached `request.security` results keyed by `(site_key, tf_seconds)`.
    pub(crate) security_cache: HashMap<(u64, i64), Vec<Value>>,
    /// Candles of other symbols and intervals that `request.*` calls read.
    pub(crate) feeds: Rc<[crate::Feed]>,
    scopes: Vec<QuickMap<String, u64>>,
    frames: Vec<usize>,
    cells: QuickMap<u64, Cell>,
    pub states: QuickMap<u64, State>,
    pub ctx: u64,
    pub line: usize,
    steps: u64,
    /// The ordinal of each input call, by its place.
    pub inputs_seen: QuickMap<u64, usize>,
    pub plots_seen: QuickMap<u64, usize>,
}

pub type Done<T> = Result<T, Problem>;

impl Run {
    pub fn new(
        candles: Rc<[Candle]>,
        saved: Rc<Map<String, Json>>,
        symbol: Rc<str>,
        period: Rc<str>,
        tick: f64,
    ) -> Self {
        let bars = candles.len();
        Self {
            candles,
            bar: 0,
            saved,
            symbol,
            period,
            tick,
            out: Output::new(bars),
            strategy: Broker::default(),
            functions: QuickMap::default(),
            types: QuickMap::default(),
            enums: HashMap::new(),
            enum_titles: Vec::new(),
            security_cache: HashMap::new(),
            feeds: Rc::from(Vec::new()),
            scopes: vec![QuickMap::default()],
            frames: Vec::new(),
            cells: QuickMap::default(),
            states: QuickMap::default(),
            ctx: 0,
            line: 0,
            steps: 0,
            inputs_seen: QuickMap::default(),
            plots_seen: QuickMap::default(),
        }
    }

    /// Notes a problem that does not stop the script. A message already noted is not
    /// noted again, so a call met on every bar warns once.
    pub fn warn(&mut self, message: impl Into<String>) {
        let message = message.into();
        let warnings = &mut self.out.warnings;
        if warnings.len() < MOST_WARNINGS && !warnings.iter().any(|one| one.message == message) {
            warnings.push(Problem {
                line: self.line,
                message,
            });
        }
    }

    /// Warns that `namespace.name` is not supported here and gives `na`.
    pub fn unsupported(&mut self, namespace: &str, name: &str) {
        self.warn(format!(
            "{namespace}.{name} is not supported: it returns na (no value)"
        ));
    }

    pub fn fail<T>(&self, message: impl Into<String>) -> Done<T> {
        Err(Problem {
            line: self.line,
            message: message.into(),
        })
    }

    pub fn run(&mut self, program: &[Stmt]) -> Done<()> {
        self.define(program);
        for bar in 0..self.candles.len() {
            self.step(program, bar)?;
        }
        Ok(())
    }

    /// Learns the script's functions, types and enums before any bar runs.
    pub fn define(&mut self, program: &[Stmt]) {
        for stmt in program {
            match stmt {
                Stmt::Function { name, params, body } => {
                    let function = Function {
                        params: params.clone(),
                        body: body.clone(),
                    };
                    self.functions.insert(name.clone(), Rc::new(function));
                }
                Stmt::TypeDef { name, fields } => {
                    self.types.insert(name.clone(), fields.clone());
                }
                Stmt::EnumDef { name, members } => {
                    let mut map = HashMap::new();
                    let mut titles = Vec::new();
                    for (m, title) in members {
                        let title = title.clone().unwrap_or_else(|| m.clone());
                        titles.push(title.clone());
                        map.insert(m.clone(), title);
                    }
                    self.enums.insert(name.clone(), map);
                    self.enum_titles.push(titles);
                }
                _ => {}
            }
        }
    }

    /// What the script drew and filled, once its bars have run.
    pub fn finish(mut self) -> crate::Output {
        self.out.orders = crate::library::strategy::order_marks(&self.strategy);
        self.out
    }

    /// Runs the script on one bar.
    pub fn step(&mut self, program: &[Stmt], bar: usize) -> Done<()> {
        self.bar = bar;
        // Orders the bars before placed fill along this bar first.
        self.strategy.before_bar(bar, &self.candles);
        self.scopes.truncate(1);
        self.scopes[0].clear();
        self.ctx = 0;
        self.block_in(program, false)?;
        // Equity is noted after the bar's script, once `strategy()` set the capital.
        self.strategy.after_bar(bar, &self.candles);
        Ok(())
    }

    /// Runs on these candles from now on: the outputs grow to their count, and
    /// answers worked out on the old candles are dropped.
    pub fn set_candles(&mut self, candles: Rc<[Candle]>) {
        self.out.grow(candles.len());
        self.candles = candles;
        self.security_cache.clear();
    }

    /// A copy that shares nothing it can change: a bar run on it leaves this one as it was,
    /// as TradingView rolls a forming bar back before it runs again.
    pub fn fork(&self) -> Run {
        let mut copies = Copies::default();
        let cells = self
            .cells
            .iter()
            .map(|(key, cell)| {
                let mut cell = cell.clone();
                cell.now = copies.of(&cell.now);
                for one in &mut cell.hist {
                    *one = copies.of(one);
                }
                (*key, cell)
            })
            .collect();
        Run {
            candles: self.candles.clone(),
            bar: self.bar,
            saved: self.saved.clone(),
            symbol: self.symbol.clone(),
            period: self.period.clone(),
            tick: self.tick,
            out: self.out.clone(),
            strategy: self.strategy.clone(),
            functions: self.functions.clone(),
            types: self.types.clone(),
            enums: self.enums.clone(),
            enum_titles: self.enum_titles.clone(),
            security_cache: HashMap::new(),
            feeds: self.feeds.clone(),
            scopes: self.scopes.clone(),
            frames: self.frames.clone(),
            cells,
            states: self.states.clone(),
            ctx: self.ctx,
            line: self.line,
            steps: self.steps,
            inputs_seen: self.inputs_seen.clone(),
            plots_seen: self.plots_seen.clone(),
        }
    }

    pub(super) fn tick_step(&mut self) -> Done<()> {
        self.steps += 1;
        if self.steps > MOST_STEPS + self.candles.len() as u64 * STEPS_PER_BAR {
            return self.fail("The script takes too long: fewer bars or simpler loops");
        }
        Ok(())
    }

    pub(super) fn find(&self, name: &str) -> Option<u64> {
        let base = self.frames.last().copied().unwrap_or(0);
        for scope in self.scopes[base..].iter().rev() {
            if let Some(key) = scope.get(name) {
                return Some(*key);
            }
        }
        if base > 0 {
            return self.scopes[0].get(name).copied();
        }
        None
    }

    /// Hands the names a script has set so far (inputs, constants) to a run on other bars,
    /// so `request.security(…, ta.ema(close, len))` can read `len`.
    pub(crate) fn share_names(&self, sub: &mut Run) {
        for scope in &self.scopes {
            for (name, key) in scope {
                let Some(cell) = self.cells.get(key) else {
                    continue;
                };
                sub.scopes[0].insert(name.clone(), *key);
                sub.cells.insert(
                    *key,
                    Cell {
                        now: cell.now.clone(),
                        bar: 0,
                        hist: Vec::new(),
                        keep: true,
                        set: cell.set,
                    },
                );
            }
        }
    }

    pub(super) fn bind(&mut self, name: &str, key: u64) {
        if let Some(scope) = self.scopes.last_mut() {
            match scope.get_mut(name) {
                Some(found) => *found = key,
                None => {
                    scope.insert(name.to_string(), key);
                }
            }
        }
    }

    pub(super) fn write(&mut self, key: u64, value: Value, keep: bool) {
        let bar = self.bar;
        let cell = self.cells.entry(key).or_default();
        cell.keep = keep;
        cell.write(value, bar);
    }
}
