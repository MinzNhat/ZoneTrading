//! Pine Script indicator storage, input probing, and execution helpers.

use super::Indicator;
use crate::{market, Place, PINE};
use serde_json::{json, Map, Value};
use zt_core::{layout::Ids, market::Candle};
use zt_pine as pine;

/// A Pine script saved as the old app saves it.
impl Indicator {
    pub(super) fn pine_new(source: &str, ids: &mut Ids) -> Self {
        let mut found = Self(Map::from_iter([
            ("id".into(), ids.create().into()),
            ("definitionId".into(), PINE.id.into()),
            ("version".into(), 1.into()),
            ("enabled".into(), true.into()),
            ("inputs".into(), json!({})),
            ("style".into(), json!({})),
            ("extensions".into(), json!({})),
        ]));
        if let Ok(output) = Self::probe(source) {
            found.set_pine(source, &output);
        }
        found
    }

    /// A new Pine indicator with this source, already compiled.
    pub fn pine_with(source: &str, output: &pine::Output, ids: &mut Ids) -> Self {
        let mut found = Self::pine_new("", ids);
        found.set_pine(source, output);
        found
    }

    /// Runs a source on one made-up candle, for its title, place and inputs.
    pub fn probe(source: &str) -> Result<pine::Output, pine::Problem> {
        let script = pine::compile(source)?;
        let candle = Candle {
            time: zt_core::market::UtcSeconds::new(1_700_000_000).expect("valid time"),
            open: 1.0,
            high: 1.0,
            low: 1.0,
            close: 1.0,
            volume: 0.0,
        };
        let context = pine::Context {
            symbol: "",
            period: "60",
            tick: 0.01,
        };
        pine::run(&script, &[candle], &Map::new(), context)
    }

    /// Keeps a new source and its input list; inputs keep their values where they can.
    pub fn set_pine(&mut self, source: &str, output: &pine::Output) {
        let old_specs = self
            .pine_document()
            .and_then(|one| one.get("inputs"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let old_values = self
            .0
            .get("inputs")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut values = old_values.clone();
        values.extend(pine::carry_inputs(&old_values, &old_specs, output));
        self.0.insert("inputs".into(), Value::Object(values));
        let extensions = self.0.entry("extensions").or_insert_with(|| json!({}));
        if let Some(map) = extensions.as_object_mut() {
            map.insert("pine".into(), pine::document(source, output));
        }
    }

    fn pine_document(&self) -> Option<&Value> {
        self.0.get("extensions")?.get("pine")
    }

    /// Source of the Pine script; empty when it has none.
    pub fn pine_source(&self) -> &str {
        let found = self.pine_document().and_then(|one| one.get("source"));
        found.and_then(Value::as_str).unwrap_or("")
    }

    /// Title the script declared; `Pine Script` when it has none.
    pub fn pine_title(&self) -> String {
        let found = self.pine_document().and_then(|one| one.get("title"));
        found
            .and_then(Value::as_str)
            .unwrap_or("Pine Script")
            .to_string()
    }

    /// The inputs the script declared, as the old app lists them.
    pub fn pine_inputs(&self) -> Vec<Value> {
        let found = self.pine_document().and_then(|one| one.get("inputs"));
        found.and_then(Value::as_array).cloned().unwrap_or_default()
    }

    /// Saved input values of the script, by input id.
    pub fn pine_values(&self) -> Map<String, Value> {
        let found = self.0.get("inputs").and_then(Value::as_object);
        found.cloned().unwrap_or_default()
    }

    /// Saves one input value of the script under its id.
    pub fn set_pine_value(&mut self, id: &str, value: Value) {
        let inputs = self.0.entry("inputs").or_insert_with(|| json!({}));
        if let Some(map) = inputs.as_object_mut() {
            map.insert(id.to_string(), value);
        }
    }

    /// Over the price, or in a pane of its own below.
    pub fn place(&self) -> Place {
        if self.definition_id() == PINE.id {
            let overlay = self.pine_document().and_then(|one| one.get("overlay"));
            return match overlay.and_then(Value::as_bool) {
                Some(false) => Place::Pane,
                _ => Place::Chart,
            };
        }
        self.definition().map_or(Place::Chart, |one| one.place)
    }

    /// A session of the saved script, kept to run each new price on the forming bar only.
    pub fn pine_session(
        &self,
        market: &market::ict::engine::Market,
    ) -> Result<pine::Session, pine::Problem> {
        let script = pine::compile(self.pine_source())?;
        let period = pine::period_of_seconds(market.seconds);
        let context = pine::Context {
            symbol: &market.symbol,
            period: &period,
            tick: market.tick,
        };
        Ok(pine::Session::new(script, self.pine_values(), context))
    }

    /// Runs the saved script over these candles.
    pub fn run_pine(
        &self,
        candles: &[Candle],
        market: &market::ict::engine::Market,
    ) -> Result<pine::Output, pine::Problem> {
        let script = pine::compile(self.pine_source())?;
        let period = pine::period_of_seconds(market.seconds);
        let context = pine::Context {
            symbol: &market.symbol,
            period: &period,
            tick: market.tick,
        };
        pine::run(&script, candles, &self.pine_values(), context)
    }
}
