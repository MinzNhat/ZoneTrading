//! Lines that tell when the price crosses them.
use super::{Drawing, Kind};
use std::collections::HashMap;

/// A line stays quiet this long after it told.
const QUIET: f64 = 30.0;

/// A price alert can be set on this drawing: a horizontal line or a trendline.
pub fn can_alert(drawing: &Drawing) -> bool {
    matches!(drawing.kind(), Kind::Horizontal | Kind::Trendline)
}

/// Where a line with an alert is at this time.
fn price_at(drawing: &Drawing, time: f64) -> Option<f64> {
    if !drawing.flag("alertEnabled", false) {
        return None;
    }
    let first = drawing.number("price")?;
    if drawing.kind() == Kind::Horizontal {
        return Some(first);
    }
    if drawing.kind() != Kind::Trendline {
        return None;
    }
    let (start, end) = (drawing.number("time")?, drawing.number("time2")?);
    let rise = drawing.number("price2")? - first;
    (start != end).then_some(first + rise * (time - start) / (end - start))
}

/// Watches the prices of one symbol.
#[derive(Clone, Debug, Default)]
pub struct Watch {
    last: Option<f64>,
    told: HashMap<String, f64>,
}

impl Watch {
    /// The lines crossed since the price before this one.
    pub fn see(&mut self, drawings: &[Drawing], price: f64, now: f64) -> Vec<String> {
        let Some(before) = self.last.replace(price) else {
            return Vec::new();
        };
        let crossed = drawings.iter().filter(|one| {
            let line = price_at(one, now);
            line.is_some_and(|line| (before < line) != (price < line))
        });
        let told = &self.told;
        let quiet = |id: &str| told.get(id).is_some_and(|at| now - at < QUIET);
        let crossed = crossed.map(|one| one.id().to_string());
        let crossed: Vec<String> = crossed.filter(|id| !quiet(id)).collect();
        for id in &crossed {
            self.told.insert(id.clone(), now);
        }
        crossed
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_line_tells_once_when_the_price_crosses_it() {
        let line = json!({ "id": "a", "type": "horizontal", "price": 10, "alertEnabled": true });
        let rising = json!({
            "id": "b", "type": "trendline", "price": 0, "time": 0, "price2": 10, "time2": 100,
            "alertEnabled": true,
        });
        let quiet = json!({ "id": "c", "type": "horizontal", "price": 10 });
        let all = [line, rising, quiet].map(|one| Drawing::read(&one).unwrap());
        let mut watch = Watch::default();
        assert!(watch.see(&all, 9.0, 100.0).is_empty());
        assert_eq!(watch.see(&all, 10.5, 100.0), ["a", "b"]);
        assert!(watch.see(&all, 9.0, 110.0).is_empty());
        // The rising line is at 14 by now.
        assert_eq!(watch.see(&all, 10.5, 140.0), ["a"]);
        assert_eq!(watch.see(&all, 15.0, 141.0), ["b"]);
    }
}
