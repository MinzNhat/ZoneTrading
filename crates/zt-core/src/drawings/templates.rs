//! Looks that are kept: how the next drawing of each tool looks, and the named templates. Both
//! apps keep them with the account, as texts among its preferences.
use super::{Drawing, Tool};
use serde_json::{json, Map, Value};
use std::cmp::Ordering;

/// Where an account's preferences hold them.
const PLACE: &str = "/document/namespaces/trader";
const DEFAULTS: &str = "drawingDefaults";
const TEMPLATES: &str = "drawingTemplates";
/// Longest template name, in characters.
pub const LONGEST_NAME: usize = 80;

/// What belongs to the look of a drawing; its points, words and intervals do not.
const LOOK: [&str; 38] = [
    // The picture of a sticker: the next one is the last chosen.
    "sticker",
    "color",
    "width",
    "lineStyle",
    "showPatternLabels",
    "showNeckline",
    "showWaveLabels",
    "fillColor",
    "fillOpacity",
    "arrowStart",
    "arrowEnd",
    "fontSize",
    "textColor",
    "textAlign",
    "textPosition",
    "textAlongLine",
    "textOffsetX",
    "textOffsetY",
    "bold",
    "textBg",
    "textBgColor",
    "textBorder",
    "textBorderColor",
    "opacity",
    "extendFromCurrent",
    "extendBars",
    "fibLevels",
    "fibSettings",
    "positionSettings",
    "rectangleSettings",
    "profitColor",
    "lossColor",
    "positionFillOpacity",
    "showPositionPriceLine",
    "positionPriceLineColor",
    "positionPriceLineStyle",
    "measureSettings",
    "noteSettings",
];

/// The same, with the options of the tool.
fn is_look(key: &str) -> bool {
    key == "toolOptions" || LOOK.contains(&key)
}

/// The look of a drawing, for the next ones of its tool.
pub fn look(drawing: &Drawing) -> Map<String, Value> {
    let Value::Object(mut all) = drawing.value() else {
        return Map::new();
    };
    all.retain(|key, _| is_look(key));
    // The words of one line are not those of the next, nor are its intervals.
    if let Some(options) = all.get_mut("toolOptions").and_then(Value::as_object_mut) {
        options.remove("text");
    }
    for group in ["fibSettings", "positionSettings"] {
        if let Some(group) = all.get_mut(group).and_then(Value::as_object_mut) {
            group.remove("timeframes");
            group.remove("restrictTimeframes");
        }
    }
    all
}

/// A saved look for a type of drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    /// Name of the template.
    pub name: String,
    /// The type of drawing it is for; templates from long ago do not tell.
    pub kind: Option<String>,
    /// Fields of the drawing it sets.
    pub style: Map<String, Value>,
}

impl Template {
    /// Everything but the place of a drawing: its look, words and intervals.
    pub fn of(name: &str, drawing: &Drawing) -> Option<Self> {
        let name: String = name.trim().chars().take(LONGEST_NAME).collect();
        if name.is_empty() {
            return None;
        }
        let mut style = look(drawing);
        let text = drawing.word("text").unwrap_or_default();
        style.insert("text".into(), text.into());
        let options = drawing.get("toolOptions/text");
        if let (Some(own), Some(text)) = (style.get_mut("toolOptions"), options) {
            own["text"] = text.clone();
        }
        let intervals = drawing.timeframes().map(|all| json!(all));
        style.insert("visibleTimeframes".into(), intervals.unwrap_or_default());
        let kind = drawing.word("type").map(str::to_string);
        Some(Self { name, kind, style })
    }

    fn read(value: &Value) -> Option<Self> {
        Some(Self {
            name: value.get("name")?.as_str()?.to_string(),
            kind: value.get("type").and_then(Value::as_str).map(Into::into),
            style: value.get("style")?.as_object()?.clone(),
        })
    }

    fn value(&self) -> Value {
        let mut value = json!({ "name": self.name, "style": self.style });
        if let Some(kind) = &self.kind {
            value["type"] = kind.as_str().into();
        }
        value
    }

    /// The template can be used for this type of drawing.
    pub fn is_for(&self, kind: &str) -> bool {
        let holds = |keys: &[&str]| keys.iter().any(|key| self.style.contains_key(*key));
        match &self.kind {
            Some(own) => own == kind,
            None if holds(&["fibSettings", "fibLevels"]) => {
                ["fibonacci", "fibextension"].contains(&kind)
            }
            None if holds(&["positionSettings", "profitColor", "lossColor"]) => kind == "position",
            None if holds(&["rectangleSettings"]) => kind == "rectangle",
            None => true,
        }
    }
}

/// Puts a kept look on a drawing. What the look does not name is as on `fresh`, a new drawing of
/// the same tool.
pub fn dress(drawing: &mut Drawing, fresh: &Drawing, style: Option<&Map<String, Value>>) {
    let Value::Object(mut all) = drawing.value() else {
        return;
    };
    all.retain(|key, _| !is_look(key));
    all.extend(look(fresh));
    for (key, value) in style.into_iter().flatten() {
        let more = match key.as_str() {
            // Templates of long ago have no words; an empty text takes them away.
            "text" => value.is_string(),
            "visibleTimeframes" => true,
            key => is_look(key) && !value.is_null(),
        };
        if more {
            all.insert(key.clone(), value.clone());
        }
    }
    if let Some(next) = Drawing::read(&Value::Object(all)) {
        *drawing = next;
    }
}

/// One change, so that what another device changed meanwhile stays.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Sets the look new drawings of this tool start with.
    Default(String, Value),
    /// Saves a template, replacing one of the same name for the same type.
    Save(Template),
    /// Deletes the template with this name for this type.
    Delete(String, Option<String>),
}

/// The person's drawing looks: what each tool starts with, and their saved templates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Looks {
    /// By the name of the tool.
    pub defaults: Map<String, Value>,
    templates: Vec<Value>,
}

fn parsed(text: Option<&Value>) -> Option<Value> {
    serde_json::from_str(text?.as_str()?).ok()
}

impl Looks {
    /// Out of the preferences of an account, as Core answers them.
    pub fn read(answer: &Value) -> Self {
        let place = answer.pointer(PLACE).unwrap_or(&Value::Null);
        let defaults = parsed(place.get(DEFAULTS));
        let templates = parsed(place.get(TEMPLATES));
        let object = |value: Value| value.as_object().cloned();
        let array = |value: Value| value.as_array().cloned();
        Self {
            defaults: defaults.and_then(object).unwrap_or_default(),
            templates: templates.and_then(array).unwrap_or_default(),
        }
    }

    /// The request that stores these among everything else the answer holds.
    pub fn request(&self, answer: &Value) -> Value {
        let mut answer = answer.clone();
        let defaults = Value::Object(self.defaults.clone()).to_string();
        let templates = Value::Array(self.templates.clone()).to_string();
        let mut place = &mut answer;
        for step in PLACE.split('/').skip(1) {
            if !place[step].is_object() {
                place[step] = json!({});
            }
            place = &mut place[step];
        }
        place[DEFAULTS] = defaults.into();
        place[TEMPLATES] = templates.into();
        json!({ "revision": answer["revision"], "document": answer["document"] })
    }

    /// The looks as saved.
    pub fn encode(&self) -> Vec<u8> {
        let all = json!({ "defaults": self.defaults, "templates": self.templates });
        all.to_string().into_bytes()
    }

    /// Looks as [`Looks::encode`] saved them.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let all: Value = serde_json::from_slice(bytes).ok()?;
        Some(Self {
            defaults: all.get("defaults")?.as_object()?.clone(),
            templates: all.get("templates")?.as_array()?.clone(),
        })
    }

    /// Applies one change.
    pub fn apply(&mut self, change: &Change) {
        match change {
            Change::Default(tool, look) => {
                self.defaults.insert(tool.clone(), look.clone());
            }
            Change::Save(template) => {
                let kind = template.kind.as_deref().unwrap_or_default();
                self.templates.retain(|one| {
                    let one = Template::read(one);
                    !one.is_some_and(|one| one.name == template.name && one.is_for(kind))
                });
                self.templates.push(template.value());
            }
            Change::Delete(name, kind) => self.templates.retain(|one| {
                let one = Template::read(one);
                !one.is_some_and(|one| one.name == *name && one.kind == *kind)
            }),
        }
    }

    /// The templates for a type of drawing, by name.
    pub fn templates_for(&self, kind: &str) -> Vec<Template> {
        let all = self.templates.iter().filter_map(Template::read);
        let mut all: Vec<Template> = all.filter(|one| one.is_for(kind)).collect();
        let order = |one: &Template, other: &Template| -> Ordering {
            let names = (one.name.to_lowercase(), other.name.to_lowercase());
            names.0.cmp(&names.1)
        };
        all.sort_by(order);
        all
    }
}

/// What the next drawing of a tool begins with. The old app keeps one look for the tools that
/// draw the same type.
pub fn default_for(defaults: &Map<String, Value>, tool: Tool) -> Option<Map<String, Value>> {
    let shared = match tool.id {
        "ray" | "extended" => "trendline",
        "long-position" | "short-position" => "position",
        _ => "",
    };
    let own = defaults.get(tool.id).or_else(|| defaults.get(shared))?;
    let mut own = own.as_object()?.clone();
    own.retain(|key, value| is_look(key) && !value.is_null());
    // A new drawing is placed where it is meant to be: it never starts out reaching the newest
    // candle because the last one did (it would jump right after being placed).
    own.remove("extendFromCurrent");
    own.remove("extendBars");
    if let Some(fib) = own.get_mut("fibSettings").and_then(Value::as_object_mut) {
        fib.remove("extendFromCurrent");
        fib.remove("extendBars");
    }
    Some(own)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn drawing(value: Value) -> Drawing {
        Drawing::read(&value).unwrap()
    }

    /// As the old app stores them.
    fn answer() -> Value {
        json!({
            "revision": 4,
            "updatedAt": "x",
            "document": { "version": 1, "later": true, "namespaces": {
                "locale": { "language": "vi" },
                "trader": {
                    "other": "stays",
                    "drawingDefaults": "{\"position\":{\"profitColor\":\"#010203\",\"measure\":true}}",
                    "drawingTemplates": "[{\"name\":\"b\",\"type\":\"rectangle\",\"style\":{\"color\":\"#111111\"}},{\"name\":\"A\",\"style\":{\"color\":\"#222222\"}},{\"odd\":1}]",
                },
            }},
        })
    }

    #[test]
    fn looks_of_the_old_app_are_read_and_kept_with_the_rest() {
        let mut looks = Looks::read(&answer());
        let names = |looks: &Looks, kind| -> Vec<String> {
            let all = looks.templates_for(kind).into_iter();
            all.map(|one| one.name).collect()
        };
        assert_eq!(names(&looks, "rectangle"), ["A", "b"]);
        assert_eq!(names(&looks, "trendline"), ["A"]);
        let tool = Tool::of("long-position").unwrap();
        let look = default_for(&looks.defaults, tool).unwrap();
        assert_eq!(Value::Object(look), json!({ "profitColor": "#010203" }));
        looks.apply(&Change::Delete("b".into(), Some("rectangle".into())));
        let sent = looks.request(&answer());
        assert_eq!(sent["revision"], 4);
        assert_eq!(sent["document"]["later"], true);
        let trader = &sent["document"]["namespaces"]["trader"];
        assert_eq!(trader["other"], "stays");
        let again = Looks::read(&sent);
        assert_eq!(names(&again, "rectangle"), ["A"]);
        assert_eq!(again.templates.len(), 2);
        assert_eq!(Looks::decode(&looks.encode()), Some(looks));
    }

    #[test]
    fn a_template_takes_the_place_of_one_with_its_name() {
        let mut looks = Looks::default();
        let one = drawing(json!({ "id": "a", "type": "rectangle", "color": "#111111" }));
        let two = drawing(json!({ "id": "a", "type": "rectangle", "color": "#222222" }));
        for one in [one, two] {
            looks.apply(&Change::Save(Template::of(" mine ", &one).unwrap()));
        }
        let all = looks.templates_for("rectangle");
        assert_eq!((all.len(), all[0].name.as_str()), (1, "mine"));
        assert_eq!(all[0].style["color"], "#222222");
        assert_eq!(Template::of("  ", &Drawing::default()), None);
    }

    #[test]
    fn a_look_is_put_on_without_moving_the_drawing() {
        let mut one = drawing(json!({
            "id": "a", "type": "rectangle", "price": 1, "color": "#111111", "bold": true,
            "text": "words", "locked": true,
        }));
        let fresh = drawing(json!({ "id": "b", "type": "rectangle", "price": 9, "width": 2 }));
        let style = json!({ "color": "#333333", "price": 7, "text": "" });
        dress(&mut one, &fresh, style.as_object());
        let wanted = json!({
            "id": "a", "type": "rectangle", "price": 1, "color": "#333333", "width": 2,
            "text": "", "locked": true,
        });
        assert_eq!(one.value(), wanted);
    }
}
