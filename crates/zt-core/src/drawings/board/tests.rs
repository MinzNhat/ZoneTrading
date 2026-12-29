//! Drawing board interaction, history, and geometry tests.

use super::super::{
    geometry::pt,
    plane::tests::{candles, plane},
    shape::{PriceKey, TimeKey},
};
use super::*;
use crate::{
    drawings::{shape::path_of, tools::MEASURE},
    layout::Ids,
};

fn at(x: f64, y: f64) -> Pointer {
    Pointer {
        at: pt(x, y),
        shift: false,
        finger: false,
    }
}

struct Desk {
    board: Board,
    candles: Vec<crate::market::Candle>,
    ids: Ids,
}

impl Desk {
    fn new(tool: &str) -> Self {
        let mut board = Board::default();
        board.set_tool(Tool::of(tool));
        Self {
            board,
            candles: candles(),
            ids: Ids::new(1),
        }
    }

    fn stroke(&mut self, from: (f64, f64), to: (f64, f64)) -> bool {
        let plane = plane(&self.candles);
        let mut measure = |text: &str, size: f64, _| text.chars().count() as f64 * size * 0.6;
        self.board.show(&plane, &mut measure);
        let taken = self.board.press(&plane, at(from.0, from.1), &mut self.ids);
        self.board.glide(&plane, at(to.0, to.1), true);
        self.board.release(&plane, at(to.0, to.1));
        self.board.show(&plane, &mut measure);
        taken
    }

    fn click(&mut self, x: f64, y: f64) -> bool {
        self.stroke((x, y), (x, y))
    }

    fn number(&self, key: &str) -> f64 {
        self.board.drawings()[0].number(key).unwrap()
    }
}

#[test]
fn two_clicks_or_one_stroke_draw_a_line() {
    let mut desk = Desk::new("trendline");
    assert!(desk.click(100.0, 50.0));
    assert!(desk.board.is_busy());
    assert!(desk.click(200.0, 150.0));
    assert_eq!(desk.board.drawings().len(), 1);
    assert_eq!(desk.board.tool(), None);
    assert_eq!(desk.number("time"), 60_600.0);
    assert_eq!(desk.number("price"), 150.0);
    assert_eq!(desk.number("price2"), 50.0);
    desk.board.set_tool(Tool::of("rectangle"));
    desk.stroke((300.0, 20.0), (400.0, 80.0));
    assert_eq!(desk.board.drawings().len(), 2);
    assert_eq!(desk.board.take_changes().len(), 2);
}

#[test]
fn a_channel_is_its_line_then_the_side_under_the_pointer() {
    let mut desk = Desk::new("channel");
    desk.click(100.0, 50.0);
    desk.click(200.0, 150.0);
    assert!(desk.board.is_busy(), "the line alone does not finish it");
    // Halfway the line is at 100; the pointer is 30 below it, between candles too.
    let plane = plane(&desk.candles);
    desk.board.glide(&plane, at(153.0, 133.0), false);
    let mut measure = |text: &str, size: f64, _| text.chars().count() as f64 * size * 0.6;
    let preview = desk.board.preview(&plane, &mut measure);
    assert!(preview.is_some());
    desk.click(153.0, 133.0);
    assert_eq!(desk.board.drawings().len(), 1);
    assert_eq!(desk.number("price"), 150.0);
    assert_eq!(desk.number("price2"), 50.0);
    assert_eq!(desk.number("time3"), desk.number("time"));
    assert!((desk.number("price3") - 120.0).abs() < 1e-6);
}

#[test]
fn a_channel_takes_three_presses_even_when_the_first_slides() {
    let mut desk = Desk::new("channel");
    desk.stroke((100.0, 50.0), (200.0, 150.0));
    assert!(desk.board.is_busy(), "a slide is not the line's second end");
    desk.click(200.0, 150.0);
    assert!(desk.board.is_busy(), "the line alone does not finish it");
    desk.click(153.0, 133.0);
    assert_eq!(desk.board.drawings().len(), 1);
}

#[test]
fn a_press_beside_it_belongs_to_the_chart() {
    let mut desk = Desk::new("horizontal");
    desk.click(100.0, 50.0);
    assert!(!desk.click(100.0, 100.0));
    assert!(desk.board.chosen().is_empty());
    assert!(desk.stroke((500.0, 52.0), (600.0, 72.0)));
    assert_eq!(desk.number("price"), 128.0);
}

#[test]
fn steps_go_back_and_forth() {
    let mut desk = Desk::new("trendline");
    desk.stroke((100.0, 50.0), (200.0, 150.0));
    // The whole line, one candle to the right and ten points down.
    desk.stroke((150.0, 100.0), (160.0, 110.0));
    assert_eq!(
        (desk.number("time"), desk.number("price")),
        (60_660.0, 140.0)
    );
    assert!(desk.board.undo());
    assert_eq!(desk.number("price"), 150.0);
    assert!(desk.board.undo() && !desk.board.undo());
    assert!(desk.board.drawings().is_empty());
    assert!(desk.board.redo() && desk.board.redo() && !desk.board.redo());
    assert_eq!(desk.number("price"), 140.0);
}

#[test]
fn the_magnet_pulls_to_a_candle() {
    let mut desk = Desk::new("horizontal");
    desk.board.magnet = Magnet::Weak;
    desk.click(100.0, 85.0);
    assert_eq!(desk.number("price"), 110.0);
    desk.board.set_tool(Tool::of("trendline"));
    desk.board.magnet = Magnet::Strong;
    desk.stroke((100.0, 10.0), (300.0, 190.0));
    let line = &desk.board.drawings()[1];
    assert_eq!(line.number("price"), Some(110.0));
    assert_eq!(line.number("price2"), Some(90.0));
    assert_eq!(line.word("candleAnchors/time/field"), Some("high"));
}

#[test]
fn pulling_the_end_of_a_ray_ends_it_there() {
    let mut desk = Desk::new("ray");
    desk.stroke((100.0, 100.0), (200.0, 90.0));
    // It reaches the edge of the plot at 1000, 10.
    desk.stroke((1_000.0, 10.0), (600.0, 60.0));
    let ray = &desk.board.drawings()[0];
    assert!(!ray.flag("extendRight", true));
    assert_eq!(ray.number("time2"), Some(63_600.0));
    assert_eq!(ray.number("price2"), Some(140.0));
}

#[test]
fn a_path_ends_when_it_is_told() {
    let mut desk = Desk::new("path");
    for (x, y) in [(100.0, 50.0), (200.0, 90.0), (300.0, 40.0), (300.0, 40.0)] {
        desk.click(x, y);
    }
    assert!(desk.board.finish(&plane(&candles())));
    assert_eq!(path_of(&desk.board.drawings()[0]).len(), 3);
    desk.board.set_tool(Tool::of("abcd"));
    for x in [400.0, 450.0, 500.0, 550.0] {
        desk.click(x, 100.0 + x % 100.0);
    }
    assert_eq!(desk.board.drawings().len(), 2);
}

#[test]
fn moving_a_text_before_typing_saves_nothing_until_it_has_words() {
    let mut desk = Desk::new("draft");
    desk.board.set_tool(Tool::of("text"));
    desk.click(100.0, 100.0);
    let id = desk.board.take_editing().unwrap();
    desk.stroke((100.0, 100.0), (160.0, 130.0));
    assert!(desk.board.take_changes().is_empty());
    desk.board.set_text(&id, "Hello");
    let changes = desk.board.take_changes();
    assert_eq!(changes.len(), 1);
    assert!(changes[0].before.is_none() && changes[0].after.is_some());
}

#[test]
fn a_measurement_and_an_empty_text_are_not_kept() {
    let mut desk = Desk::new("measure");
    desk.stroke((100.0, 50.0), (200.0, 150.0));
    assert!(desk.board.measured.is_some() && desk.board.drawings().is_empty());
    desk.board.set_tool(Tool::of("text"));
    desk.click(100.0, 100.0);
    let id = desk.board.take_editing().unwrap();
    desk.board.set_text(&id, "  ");
    assert!(desk.board.drawings().is_empty() && desk.board.take_changes().is_empty());
    desk.board.set_tool(Tool::of("text"));
    desk.click(100.0, 100.0);
    let id = desk.board.take_editing().unwrap();
    desk.board.set_text(&id, "Hello");
    assert_eq!(desk.board.take_changes().len(), 1);
}

#[test]
fn locked_ones_stay_where_they_are() {
    let mut desk = Desk::new("horizontal");
    desk.click(100.0, 50.0);
    desk.board.set_locked(true);
    desk.stroke((500.0, 50.0), (500.0, 90.0));
    assert_eq!(desk.number("price"), 150.0);
    assert!(!desk.board.delete());
    desk.board.set_locked(false);
    assert!(desk.board.delete());
}

#[test]
fn copies_have_their_own_names_and_places() {
    let mut desk = Desk::new("trendline");
    desk.stroke((100.0, 50.0), (200.0, 150.0));
    let candles = candles();
    assert!(desk.board.duplicate(&plane(&candles), &mut desk.ids));
    let [one, other] = desk.board.drawings() else {
        panic!("two drawings");
    };
    assert_ne!(one.id(), other.id());
    assert_eq!(other.number("time"), Some(60_780.0));
    assert_eq!(other.number("price"), Some(150.0));
}

#[test]
fn every_tool_makes_something_that_shows_and_is_found() {
    for tool in Tool::all().filter(|tool| *tool != MEASURE) {
        let mut desk = Desk::new(tool.id);
        let count = match tool.points {
            Points::One => 1,
            Points::Two => 2,
            Points::Three => 3,
            Points::Path(count) => count.unwrap_or(4),
            Points::Freehand => {
                desk.stroke((100.0, 50.0), (200.0, 90.0));
                0
            }
        };
        for index in 0..count {
            let x = 100.0 + index as f64 * 60.0;
            desk.click(x, if index % 2 == 0 { 60.0 } else { 120.0 });
        }
        desk.board.finish(&plane(&candles()));
        desk.click(900.0, 190.0);
        if let Some(id) = desk.board.take_editing() {
            desk.board.set_text(&id, "Words");
            desk.click(900.0, 190.0);
        }
        let drawing = desk.board.drawings().first().expect(tool.id).clone();
        assert_eq!(Tool::made(&drawing), Some(tool));
        assert_eq!(desk.board.shapes.len(), 1, "{}", tool.id);
        let shape = &desk.board.shapes[0];
        assert!(!shape.marks.is_empty(), "{}", tool.id);
        let knob = shape.extent().expect(tool.id);
        let top_left = pt(knob.left, knob.top);
        let top_right = pt(knob.right, knob.top);
        let reached = shape.hit(top_left, true).is_some()
            || shape.hit(top_right, true).is_some()
            || shape.hit(knob.middle(), true).is_some();
        assert!(reached, "{}", tool.id);
    }
}

#[test]
fn a_position_moves_its_stop_only_to_its_own_side() {
    let mut desk = Desk::new("long-position");
    desk.stroke((100.0, 100.0), (300.0, 60.0));
    assert_eq!(
        (desk.number("targetPrice"), desk.number("stopPrice")),
        (140.0, 60.0)
    );
    let shape = &desk.board.shapes[0];
    let stop = shape
        .place_of(Grip::Point(None, Some(PriceKey::Stop)))
        .unwrap();
    desk.stroke((stop.x, stop.y), (stop.x, 120.0));
    assert_eq!(desk.number("stopPrice"), 80.0);
    desk.stroke((stop.x, 120.0), (stop.x, 20.0));
    assert_eq!(desk.number("stopPrice"), 99.99);
}

#[test]
fn deleted_last_drawing_leaves_no_ghost_hover_or_press() {
    let mut desk = Desk::new("trendline");
    desk.stroke((100.0, 50.0), (200.0, 150.0));
    let view = plane(&desk.candles);
    assert_eq!(
        desk.board.glide(&view, at(150.0, 100.0), false),
        Cursor::Hand
    );

    // Deleting the last drawing must never leave a stale shape that hijacks hover or press,
    // even before the next paint calls `show`.
    assert!(desk.board.delete());
    assert!(desk.board.drawings().is_empty());
    assert_eq!(
        desk.board.glide(&view, at(150.0, 100.0), false),
        Cursor::Free
    );
    assert!(!desk.board.press(&view, at(150.0, 100.0), &mut desk.ids));

    // Same for `replace` clearing drawings from another pane/device.
    desk.board.set_tool(Tool::of("trendline"));
    desk.stroke((100.0, 50.0), (200.0, 150.0));
    let view = plane(&desk.candles);
    assert_eq!(
        desk.board.glide(&view, at(150.0, 100.0), false),
        Cursor::Hand
    );
    desk.board.replace(Vec::new());
    assert!(desk.board.shapes.is_empty());
    assert_eq!(
        desk.board.glide(&view, at(150.0, 100.0), false),
        Cursor::Free
    );
}

#[test]
fn rectangle_edge_midpoints_stretch_single_axis() {
    let mut desk = Desk::new("rectangle");
    desk.stroke((100.0, 60.0), (200.0, 140.0));
    let (t1, t2, p1, p2) = (
        desk.number("time"),
        desk.number("time2"),
        desk.number("price"),
        desk.number("price2"),
    );

    // Drag right-edge midpoint horizontally + vertically: only time2 changes, prices stay locked.
    let right_mid = desk.board.shapes[0]
        .place_of(Grip::Point(Some(TimeKey::Second), None))
        .expect("right edge midpoint grip");
    desk.stroke(
        (right_mid.x, right_mid.y),
        (right_mid.x + 80.0, right_mid.y + 30.0),
    );
    assert!(desk.number("time2") > t2);
    assert_eq!(desk.number("time"), t1);
    assert_eq!(desk.number("price"), p1);
    assert_eq!(desk.number("price2"), p2);

    // Drag top-edge midpoint vertically + horizontally: only price changes, times stay locked.
    let t2_after = desk.number("time2");
    let top_mid = desk.board.shapes[0]
        .place_of(Grip::Point(None, Some(PriceKey::First)))
        .expect("top edge midpoint grip");
    desk.stroke((top_mid.x, top_mid.y), (top_mid.x + 40.0, top_mid.y - 20.0));
    assert_ne!(desk.number("price"), p1);
    assert_eq!(desk.number("price2"), p2);
    assert_eq!(desk.number("time"), t1);
    assert_eq!(desk.number("time2"), t2_after);
}

#[test]
fn parallel_channel_has_fourth_handle_that_resizes_in_parallel() {
    let mut desk = Desk::new("channel");
    desk.click(100.0, 120.0);
    desk.click(220.0, 80.0);
    desk.click(100.0, 160.0);
    let (t2_before, p1, p2) = (
        desk.number("time2"),
        desk.number("price"),
        desk.number("price2"),
    );

    let fourth = desk.board.shapes[0]
        .place_of(Grip::Point(Some(TimeKey::Second), Some(PriceKey::Third)))
        .expect("parallel channel 4th corner grip");
    let target_y = fourth.y + 20.0;
    desk.stroke((fourth.x, fourth.y), (fourth.x + 60.0, target_y));

    assert!(desk.number("time2") > t2_before);
    let p3_after = desk.number("price3");
    let fourth_price_after = p2 + p3_after - p1;
    let expected_price = plane(&desk.candles).price_at(target_y);
    assert!((fourth_price_after - expected_price).abs() < 1e-6);
}
