//! Drawing settings rows, persistence, and level list tests.

use super::{levels::level_values, *};
use crate::drawings::{Tool, GROUPS};

fn drawing(value: Value) -> Drawing {
    Drawing::read(&value).unwrap()
}

fn find(rows: &[Row], path: &str) -> Held {
    let mut parts = rows.iter().flat_map(|one| &one.parts);
    let found = parts.find(|one| one.path == path);
    found.unwrap_or_else(|| panic!("{path}")).held.clone()
}

#[test]
fn every_tool_has_settings() {
    for tool in GROUPS.iter().flat_map(|one| one.tools) {
        let mut value = json!({ "id": "a", "type": tool.id, "price": 1, "color": "#112233" });
        if tool.is_path() {
            value["type"] = "path".into();
            value["pathPattern"] = tool.id.into();
            value["pathPoints"] = json!([{ "time": 1, "price": 1 }]);
        }
        if ["ray", "extended", "measure"].contains(&tool.id) {
            value["type"] = "trendline".into();
            value["measure"] = (tool.id == "measure").into();
        }
        if tool.id.ends_with("position") {
            value["type"] = "position".into();
        }
        if tool.id == "sticker" {
            value["sticker"] = crate::drawings::FIRST_STICKER.into();
        }
        let one = drawing(value);
        // The page of looks shows a list of its own rather than rows.
        for page in pages(&one)
            .into_iter()
            .filter(|page| *page != Page::Templates)
        {
            let rows = rows(&one, page);
            assert!(!rows.is_empty(), "{} {page:?}", tool.id);
            for part in rows.iter().flat_map(|one| &one.parts) {
                // What is shown is what is stored when it is given back unchanged.
                let mut next = one.clone();
                put(&mut next, &part.path, stored(&part.path, &part.held));
                let again = rows_again(&next, page, &part.path);
                assert_eq!(
                    again.as_ref(),
                    Some(&part.held),
                    "{} {}",
                    tool.id,
                    part.path
                );
            }
        }
    }
    assert!(Tool::of("pitchfork").is_some());
}

fn rows_again(one: &Drawing, page: Page, path: &str) -> Option<Held> {
    let rows = rows(one, page);
    let mut parts = rows.into_iter().flat_map(|one| one.parts);
    parts.find(|one| one.path == path).map(|one| one.held)
}

#[test]
fn one_level_is_changed_among_the_others() {
    let mut one = drawing(json!({ "id": "a", "type": "fibonacci", "price": 1, "price2": 2 }));
    put(&mut one, "fibSettings/levels/1/enabled", false.into());
    put(&mut one, "fibSettings/levels/2/color", "#010203".into());
    let rows = rows(&one, Page::Levels);
    assert_eq!(rows.len(), 7);
    assert_eq!(
        find(&rows, "fibSettings/levels/1/enabled"),
        Held::Switch(false)
    );
    assert_eq!(one.word("fibSettings/levels/2/colorMode"), None);
    assert_eq!(
        one.value()["fibSettings"]["levels"][2]["colorMode"],
        "custom"
    );
}

#[test]
fn the_line_of_a_tool_gives_its_colour_to_the_drawing() {
    let mut one = drawing(json!({ "id": "a", "type": "pitchfork", "color": "#112233" }));
    put(&mut one, "toolOptions/median/color", "#445566".into());
    assert_eq!(one.word("color"), Some("#445566"));
    put(&mut one, "toolOptions/median/width", 4.into());
    assert_eq!(one.number("toolOptions/median/width"), Some(4.0));
    assert!(one.get("toolOptions/levels").is_none());
}

#[test]
fn an_older_drawing_keeps_its_look_when_one_option_changes() {
    let mut one = drawing(json!({ "id": "a", "type": "fib-circles", "color": "#112233" }));
    put(&mut one, "toolOptions/showLabels", false.into());
    assert!(!one.flag("toolOptions/background", true));
}

#[test]
fn a_part_is_typed_in_percent() {
    let one = drawing(json!({ "id": "a", "type": "circle", "fillOpacity": 0.14 }));
    let rows = rows(&one, Page::Style);
    let Held::Number { value, percent, .. } = find(&rows, "fillOpacity") else {
        panic!();
    };
    assert!(percent && (value - 14.0).abs() < 1e-9);
}
#[test]
fn levels_can_be_added_and_dropped() {
    let mut one = drawing(json!({ "id": "f", "type": "fibonacci", "price": 1 }));
    let before = level_values(&one, "fibSettings/levels").len();
    add_level(&mut one, "fibSettings/levels");
    let after = level_values(&one, "fibSettings/levels");
    assert_eq!(after.len(), before + 1);
    assert_eq!(
        after.last().and_then(|one| one["value"].as_f64()),
        Some(0.705)
    );
    assert_eq!(
        level_of("fibSettings/levels/3/color"),
        Some(("fibSettings/levels", 3))
    );
    drop_level(&mut one, "fibSettings/levels", 0);
    assert_eq!(level_values(&one, "fibSettings/levels").len(), before);
    assert_eq!(level_lists(&one), vec!["fibSettings/levels"]);
}
