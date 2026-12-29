//! Indicator instances stored in chart panes, their values, and plot/scene evaluation.

mod pine;

use crate::{
    averages::{self, closes, exponential, mean, Series},
    definition, market, Definition, Input, Kind, Setting, MOST, PINE,
};
use serde_json::{json, Map, Value};
use zt_core::{
    drawings::{read_colour, Colour},
    layout::Ids,
    market::Candle,
};

/// One line, with a value for each candle and `NaN` where it has none.
#[derive(Clone, Debug, PartialEq)]
pub struct Plot {
    /// Name shown in the legend.
    pub name: String,
    /// Colour of the line.
    pub colour: Colour,
    /// Line width in pixels.
    pub width: f64,
    /// One value per candle; NaN where it has none.
    pub values: Series,
}

/// One saved indicator of a chart.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Indicator(pub(crate) Map<String, Value>);

impl Indicator {
    /// A fresh instance of this definition with its default inputs and a new id.
    pub fn new(definition: &Definition, ids: &mut Ids) -> Self {
        let usual = |input: &Input| (input.key.to_string(), input.usual());
        let inputs: Map<String, Value> = match definition.kind {
            Kind::Ict => Map::from_iter([("settings".into(), market::ict::fresh(definition.id))]),
            Kind::Pine => return Self::pine_new(zt_pine::DEFAULT_SOURCE, ids),
            _ => definition.inputs.iter().map(usual).collect(),
        };
        Self(Map::from_iter([
            ("id".into(), ids.create().into()),
            ("definitionId".into(), definition.id.into()),
            ("version".into(), definition.version.into()),
            ("enabled".into(), true.into()),
            ("inputs".into(), inputs.into()),
            ("style".into(), json!({})),
            ("extensions".into(), json!({})),
        ]))
    }

    /// `None` for something that is no indicator; the list then keeps it as it is.
    pub fn read(value: &Value) -> Option<Self> {
        let found = Self(value.as_object()?.clone());
        (!found.id().is_empty() && !found.definition_id().is_empty()).then_some(found)
    }

    /// The saved document of the indicator, as it is stored in the chart pane.
    pub fn value(&self) -> Value {
        Value::Object(self.0.clone())
    }

    fn text(&self, key: &str) -> &str {
        self.0.get(key).and_then(Value::as_str).unwrap_or_default()
    }

    /// Id of this instance; empty when the document has none.
    pub fn id(&self) -> &str {
        self.text("id")
    }

    /// Id of its definition, such as `builtin.ema`; empty when the document has none.
    pub fn definition_id(&self) -> &str {
        self.text("definitionId")
    }

    /// What it is, unless this app does not know it or only an older version of it.
    pub fn definition(&self) -> Option<&'static Definition> {
        let version = self.0.get("version").and_then(Value::as_u64)?;
        definition(self.definition_id()).filter(|one| version <= one.version)
    }

    /// Turned on: unless the document says `enabled: false`.
    pub fn is_enabled(&self) -> bool {
        self.0.get("enabled") != Some(&Value::Bool(false))
    }

    /// Turns it on or off.
    pub fn enable(&mut self, on: bool) {
        self.0.insert("enabled".into(), on.into());
    }

    /// The intervals it is shown on; `None` is every one.
    pub fn timeframes(&self) -> Option<Vec<&str>> {
        let all = self
            .0
            .get("extensions")?
            .pointer("/visibility/timeframes")?;
        let all: Vec<&str> = all.as_array()?.iter().filter_map(Value::as_str).collect();
        (!all.is_empty()).then_some(all)
    }

    /// Shown on these intervals only. No interval at all is a word of its own in the document.
    pub fn show_on(&mut self, chosen: Option<Vec<&str>>) {
        let extensions = self.group("extensions");
        let Some(chosen) = chosen else {
            let rest = extensions
                .get_mut("visibility")
                .and_then(Value::as_object_mut);
            let empty = rest.is_some_and(|rest| {
                rest.remove("timeframes");
                rest.is_empty()
            });
            if empty {
                extensions.remove("visibility");
            }
            return;
        };
        let chosen = if chosen.is_empty() {
            vec!["none"]
        } else {
            chosen
        };
        let kept = extensions.entry("visibility").or_insert_with(|| json!({}));
        if !kept.is_object() {
            *kept = json!({});
        }
        kept["timeframes"] = json!(chosen);
    }

    /// Drawn on a chart of this interval: turned on and shown there.
    pub fn is_shown(&self, timeframe: &str) -> bool {
        let here = self.timeframes().is_none_or(|all| all.contains(&timeframe));
        self.is_enabled() && here
    }

    fn group(&mut self, name: &str) -> &mut Map<String, Value> {
        let group = self.0.entry(name).or_insert_with(|| json!({}));
        if !group.is_object() {
            *group = json!({});
        }
        group.as_object_mut().expect("just made an object")
    }

    /// ICT modules keep their inputs where the old app does.
    fn is_ict(&self) -> bool {
        self.definition().is_some_and(|one| one.kind == Kind::Ict)
    }

    fn kept(&self, group: &str, key: &str) -> Option<&Value> {
        if group == "inputs" && self.is_ict() {
            return self
                .0
                .get("inputs")?
                .get("settings")?
                .get("inputs")?
                .get(key);
        }
        self.0.get(group)?.get(key)
    }

    /// Sets one saved value: `group` is `inputs` or `style`, `key` its name. ICT modules keep their inputs one level deeper, as the old app does.
    pub fn put(&mut self, group: &str, key: &str, value: Value) {
        if group == "inputs" && self.is_ict() {
            let mut place = self.group("inputs");
            for name in ["settings", "inputs"] {
                let next = place.entry(name).or_insert_with(|| json!({}));
                if !next.is_object() {
                    *next = json!({});
                }
                place = next.as_object_mut().expect("just made an object");
            }
            place.insert(key.into(), value);
            return;
        }
        self.group(group).insert(key.into(), value);
    }

    fn input(&self, key: &str) -> Option<&'static Input> {
        let inputs = self.definition()?.inputs;
        inputs.iter().find(|one| one.key == key)
    }

    /// The number that is used for an input, whatever is stored.
    pub fn number(&self, key: &str) -> f64 {
        let Some(Setting::Number {
            usual,
            least,
            most,
            whole,
        }) = self.input(key).map(|one| one.setting)
        else {
            return 0.0;
        };
        let stored = self.kept("inputs", key).and_then(Value::as_f64);
        let value = stored.filter(|one| one.is_finite()).unwrap_or(usual);
        let value = value.clamp(least, most);
        if whole {
            value.round()
        } else {
            value
        }
    }

    /// A switch is off only when it is stored as off.
    pub fn flag(&self, key: &str) -> bool {
        let usual = match self.input(key).map(|one| one.setting) {
            Some(Setting::Switch(on)) => on,
            _ => true,
        };
        let stored = self.kept("inputs", key).and_then(Value::as_bool);
        stored.unwrap_or(usual)
    }

    /// A word of a list or a text, as stored or as usual.
    pub fn word(&self, key: &str) -> &str {
        let usual = match self.input(key).map(|one| one.setting) {
            Some(Setting::Choice { usual, .. } | Setting::Words(usual)) => usual,
            _ => "",
        };
        let stored = self.kept("inputs", key).and_then(Value::as_str);
        stored.unwrap_or(usual)
    }

    /// A chosen colour; one that cannot be read is the usual one.
    pub fn ink(&self, key: &str) -> Colour {
        let usual = match self.input(key).map(|one| one.setting) {
            Some(Setting::Colour(usual)) => usual,
            _ => "#808080",
        };
        let stored = self.kept("inputs", key).and_then(Value::as_str);
        let stored = stored.and_then(read_colour);
        stored
            .or(read_colour(usual))
            .unwrap_or([0.5, 0.5, 0.5, 1.0])
    }

    /// What is stored for an input, whatever it is.
    pub fn stored(&self, key: &str) -> Option<&Value> {
        self.kept("inputs", key)
    }

    /// The settings of an ICT module as saved.
    pub fn settings(&self) -> Option<&Value> {
        self.0.get("inputs")?.get("settings")
    }

    /// Line width in pixels, 1 to 4; 1 when nothing is saved.
    pub fn width(&self) -> f64 {
        let stored = self.kept("style", "lineWidth").and_then(Value::as_f64);
        stored.unwrap_or(1.0).round().clamp(1.0, 4.0)
    }

    /// The colour of one of its lines. The signal keeps its own when another is chosen.
    pub(crate) fn colour(&self, line: usize) -> Colour {
        let (name, usual) = self.definition().map_or(("", ""), |one| one.lines[line]);
        let key = match name {
            "signal" | "d" => "signalColor",
            _ => "color",
        };
        let chosen = self.kept("style", key).and_then(Value::as_str);
        let chosen = chosen.and_then(read_colour);
        chosen.or(read_colour(usual)).unwrap_or([1.0; 4])
    }

    /// Its name, with the period as the old app writes it.
    pub fn label(&self, name: &str) -> String {
        if self.definition_id() == PINE.id {
            return self.pine_title();
        }
        match self.kept("inputs", "period").and_then(Value::as_f64) {
            Some(period) => format!("{name} {period}"),
            None => name.to_string(),
        }
    }

    /// What it draws over these closed candles that is not a line of values.
    pub fn scene(
        &self,
        closed: &[Candle],
        market: &market::ict::engine::Market,
    ) -> Option<market::Scene> {
        match self.definition()?.kind {
            Kind::Lines => None,
            Kind::MarketStructure => Some(market::structure::scene(closed, self)),
            Kind::Trendlines => Some(market::trendlines::scene(closed, self)),
            Kind::Ict => Some(market::ict::scene(closed, self, market)),
            Kind::Pine => None,
            Kind::Watch => Some(market::watch::scene(
                self,
                &market.symbol,
                &market.side.frames,
                market.now,
            )),
        }
    }

    /// The lines a `Lines` indicator draws over these candles; empty for any other kind.
    pub fn plots(&self, candles: &[Candle]) -> Vec<Plot> {
        let Some(definition) = self.definition().filter(|one| one.kind == Kind::Lines) else {
            return Vec::new();
        };
        let count = |key| self.number(key) as usize;
        let all: Vec<Series> = match definition.id {
            "builtin.sma" => vec![mean(&closes(candles), count("period"))],
            "builtin.ema" => vec![exponential(&closes(candles), count("period"))],
            "builtin.vwap" => vec![averages::vwap(candles)],
            "builtin.bollinger" => {
                let apart = self.number("deviations");
                averages::bollinger(candles, count("period"), apart).into()
            }
            "builtin.rsi" => vec![averages::rsi(candles, count("period"))],
            "builtin.atr" => vec![averages::atr(candles, count("period"))],
            "builtin.macd" => {
                averages::macd(candles, count("fast"), count("slow"), count("signal")).into()
            }
            "builtin.stochastic" => {
                averages::stochastic(candles, count("period"), count("smoothing")).into()
            }
            "builtin.wma" => vec![averages::weighted(&closes(candles), count("period"))],
            "builtin.hma" => vec![averages::hull(candles, count("period"))],
            "builtin.keltner" => {
                averages::keltner(candles, count("period"), self.number("multiplier")).into()
            }
            "builtin.donchian" => averages::donchian(candles, count("period")).into(),
            "builtin.ichimoku" => {
                averages::ichimoku(candles, count("conversion"), count("base"), count("span"))
                    .into()
            }
            "builtin.sar" => {
                vec![averages::parabolic(
                    candles,
                    self.number("step"),
                    self.number("maximum"),
                )]
            }
            "builtin.supertrend" => {
                vec![averages::supertrend(
                    candles,
                    count("period"),
                    self.number("multiplier"),
                )]
            }
            "builtin.cci" => vec![averages::cci(candles, count("period"))],
            "builtin.williams" => vec![averages::williams(candles, count("period"))],
            "builtin.adx" => averages::adx(candles, count("period")).into(),
            "builtin.mfi" => vec![averages::mfi(candles, count("period"))],
            "builtin.obv" => vec![averages::obv(candles)],
            "builtin.roc" => vec![averages::roc(candles, count("period"))],
            "builtin.momentum" => vec![averages::momentum(candles, count("period"))],
            _ => Vec::new(),
        };
        let plot = |(at, values): (usize, Series)| Plot {
            name: definition.lines[at].0.to_string(),
            colour: self.colour(at),
            width: self.width(),
            values,
        };
        all.into_iter().enumerate().map(plot).collect()
    }
}

/// The saved indicators of a chart in their order.
pub fn read_all(list: &Value) -> Vec<Indicator> {
    let all = list.as_array().map_or(&[][..], Vec::as_slice);
    all.iter().filter_map(Indicator::read).collect()
}

/// What a person does to the indicators of a chart.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Adds one of this definition with its default inputs.
    Add(&'static Definition),
    /// Turns the one with this id on or off.
    Enable(String, bool),
    /// Removes the one with this id.
    Remove(String),
    /// The one with the same id has other settings.
    Put(Indicator),
    /// A new Pine script with this source; nothing when it does not compile.
    AddPine(String),
}

/// The saved list after a change. What is not changed stays to the letter, known here or not.
pub fn change(list: &Value, change: Change, ids: &mut Ids) -> Vec<Value> {
    let mut all = list.as_array().cloned().unwrap_or_default();
    let place = |all: &[Value], id: &str| all.iter().position(|one| one["id"] == id);
    match change {
        Change::Add(definition) if can_add(&read_all(list), definition) => {
            all.push(Indicator::new(definition, ids).value());
        }
        Change::Add(_) => {}
        Change::AddPine(source) => {
            if let Ok(output) = Indicator::probe(&source) {
                all.push(Indicator::pine_with(&source, &output, ids).value());
            }
        }
        Change::Enable(id, on) => {
            if let Some(at) = place(&all, &id) {
                all[at]["enabled"] = on.into();
            }
        }
        Change::Remove(id) => all.retain(|one| one["id"] != id.as_str()),
        Change::Put(one) => {
            if let Some(at) = place(&all, one.id()) {
                all[at] = one.value();
            }
        }
    }
    all
}

/// Whether another of these fits on a chart that has these.
pub fn can_add(all: &[Indicator], definition: &Definition) -> bool {
    let same = all
        .iter()
        .filter(|one| one.definition_id() == definition.id);
    all.len() < MOST && !(definition.alone && same.count() > 0)
}

/// The lowest and the highest value of these lines between two candles.
pub fn bounds<'a>(
    plots: impl IntoIterator<Item = &'a Plot>,
    from: usize,
    to: usize,
) -> Option<(f64, f64)> {
    let mut found: Option<(f64, f64)> = None;
    for plot in plots {
        let to = to.min(plot.values.len());
        let shown = &plot.values[from.min(to)..to];
        for one in shown.iter().filter(|one| one.is_finite()) {
            let (low, high) = found.unwrap_or((*one, *one));
            found = Some((low.min(*one), high.max(*one)));
        }
    }
    found
}
