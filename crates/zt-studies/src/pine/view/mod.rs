//! What a Pine script gives, as the lines and the scene every study draws with.
mod drawings;
mod plots;

pub use drawings::order_scene;
pub use plots::plots;

use crate::market::{Dash, Field, Line, Scene, Spot, Words};
use drawings::{arrow_head, linefills, order_marks, position_drawing};
use plots::{candles_of, styled_plots};
use zt_core::{drawings::Colour, market::Candle};
use zt_pine::{Edge, Output, PlotStyle};

/// Bars a line drawn to the right reaches past the newest one.
pub(super) const FAR: f64 = 500.0;

/// A Pine colour (rrggbbaa) as a chart colour.
pub fn colour(c: u32) -> Colour {
    let part = |shift: u32| ((c >> shift) & 0xff) as f32 / 255.0;
    [part(24), part(16), part(8), part(0)]
}

fn dash(style: &str) -> Dash {
    match style.trim_start_matches("style_") {
        "dashed" => Dash::Dashed,
        "dotted" => Dash::Dotted,
        _ => Dash::Solid,
    }
}

fn glyph(shape: &str) -> &str {
    match shape {
        "triangleup" => "▲",
        "triangledown" => "▼",
        "arrowup" => "↑",
        "arrowdown" => "↓",
        "circle" => "●",
        "square" => "■",
        "diamond" => "◆",
        "cross" => "+",
        "flag" => "⚑",
        "labelup" => "▲",
        "labeldown" => "▼",
        "xcross" => "✕",
        other => other,
    }
}

fn size(word: &str) -> f64 {
    match word {
        "tiny" => 7.0,
        "small" => 9.0,
        "large" => 15.0,
        "huge" => 19.0,
        _ => 11.0,
    }
}

/// Shapes, labels, lines, boxes, backgrounds and fills; only charts over the candles draw them.
pub fn scene(output: &Output, candles: &[Candle]) -> Scene {
    scene_of(output, candles, false)
}

/// What a script in its own pane draws over the candles (`force_overlay`); its plots are
/// drawn as lines there, since the price chart has no legend or scale of theirs.
pub fn forced_scene(output: &Output, candles: &[Candle]) -> Option<Scene> {
    output
        .has_forced()
        .then(|| scene_of(&output.part(true), candles, true))
}

fn scene_of(output: &Output, candles: &[Candle], all_plots: bool) -> Scene {
    let mut scene = Scene::default();
    let (low, high) = candles.iter().fold((f64::MAX, f64::MIN), |(l, h), one| {
        (l.min(one.low), h.max(one.high))
    });
    let span = (high - low).max(1e-9);
    let (floor, ceiling) = (low - span * 50.0, high + span * 50.0);
    push_backgrounds(output, floor, ceiling, &mut scene);
    styled_plots(output, &mut scene, all_plots);
    candles_of(output, candles, &mut scene);
    push_fills(output, &mut scene);
    push_plot_marks_and_shapes(output, candles, low, high, &mut scene);
    if output.declaration.overlay {
        order_marks(&mut scene, output, candles);
    }
    push_labels(output, candles, &mut scene);
    let last = candles.len() as f64 - 1.0;
    push_lines(output, last, &mut scene);
    linefills(output, last, &mut scene);
    push_boxes(output, last, &mut scene);
    push_polylines(output, &mut scene);
    let mut tables = output
        .tables
        .iter()
        .flatten()
        .filter_map(super::tables::table);
    scene.table = tables.next();
    scene.more_tables = tables.collect();
    scene.drawings = output
        .positions
        .iter()
        .flatten()
        .enumerate()
        .filter_map(|(index, pos)| position_drawing(pos, candles, index))
        .collect();
    scene
}

/// Appends per-bar `bgcolor` background columns to `scene`.
fn push_backgrounds(output: &Output, floor: f64, ceiling: f64, scene: &mut Scene) {
    for (bar, back) in output.backgrounds.iter().enumerate() {
        if let Some(back) = back {
            let (x0, x1) = (bar as f64 - 0.5, bar as f64 + 0.5);
            scene.fields.push(Field {
                corners: vec![
                    Spot {
                        bar: x0,
                        price: floor,
                    },
                    Spot {
                        bar: x1,
                        price: floor,
                    },
                    Spot {
                        bar: x1,
                        price: ceiling,
                    },
                    Spot {
                        bar: x0,
                        price: ceiling,
                    },
                ],
                colour: colour(*back),
            });
        }
    }
}

/// Appends shaded `fill` quads between plots and hlines to `scene`.
fn push_fills(output: &Output, scene: &mut Scene) {
    let edge = |edge: Edge, bar: usize| -> f64 {
        match edge {
            Edge::Plot(at) => output.plots.get(at).map_or(f64::NAN, |one| one.values[bar]),
            Edge::Hline(at) => output.hlines.get(at).map_or(f64::NAN, |one| one.price),
        }
    };
    for fill in &output.fills {
        for bar in 1..fill.colours.len() {
            let Some(c) = fill.colours[bar] else {
                continue;
            };
            let (a0, b0) = (edge(fill.a, bar - 1), edge(fill.b, bar - 1));
            let (a1, b1) = (edge(fill.a, bar), edge(fill.b, bar));
            if [a0, b0, a1, b1].iter().any(|one| one.is_nan()) {
                continue;
            }
            let (x0, x1) = ((bar - 1) as f64, bar as f64);
            scene.fields.push(Field {
                corners: vec![
                    Spot { bar: x0, price: a0 },
                    Spot { bar: x1, price: a1 },
                    Spot { bar: x1, price: b1 },
                    Spot { bar: x0, price: b0 },
                ],
                colour: colour(c),
            });
        }
    }
}

/// Appends circle/cross plot markers and `plotshape`/`plotchar` glyphs to `scene`.
fn push_plot_marks_and_shapes(
    output: &Output,
    candles: &[Candle],
    low: f64,
    high: f64,
    scene: &mut Scene,
) {
    for one in output.plots.iter().filter(|one| one.shown) {
        if !matches!(one.style, PlotStyle::Circles | PlotStyle::Cross) {
            continue;
        }
        let mark = if one.style == PlotStyle::Circles {
            "●"
        } else {
            "+"
        };
        for (bar, value) in one.values.iter().enumerate() {
            let Some(c) = one.colours[bar].filter(|_| !value.is_nan()) else {
                continue;
            };
            scene.words.push(words(
                bar as f64,
                *value,
                mark,
                colour(c),
                6.0 + one.width,
                0.0,
            ));
        }
    }
    for shape in &output.shapes {
        let Some(candle) = candles.get(shape.bar) else {
            continue;
        };
        let (price, shift) = match shape.place.as_str() {
            "abovebar" => (candle.high, -10.0),
            "belowbar" => (candle.low, 10.0),
            "top" => (high, 8.0),
            "bottom" => (low, -8.0),
            _ => (shape.price, 0.0),
        };
        let mut mark = words(
            shape.bar as f64,
            price,
            glyph(&shape.shape),
            colour(shape.colour),
            size(&shape.size),
            shift,
        );
        if !shape.text.is_empty() {
            let mut label = mark.clone();
            label.text = shape.text.clone();
            label.colour = colour(shape.text_colour);
            label.size = 9.0;
            label.shift.1 += if shift < 0.0 { -12.0 } else { 12.0 };
            scene.words.push(label);
        }
        mark.bold = true;
        scene.words.push(mark);
    }
}

/// Appends Pine `label` objects (both mark-shaped and text-box styles) to `scene`.
fn push_labels(output: &Output, candles: &[Candle], scene: &mut Scene) {
    for label in output.labels.iter().flatten() {
        let price = match (label.yloc.as_str(), candles.get(label.bar as usize)) {
            ("abovebar", Some(candle)) => candle.high,
            ("belowbar", Some(candle)) => candle.low,
            _ => label.price,
        };
        if price.is_nan() {
            continue;
        }
        let style = label.style.trim_start_matches("style_");
        let shift = match style {
            "label_down" | "label_lower_left" | "label_lower_right" => -12.0,
            "label_up" | "label_upper_left" | "label_upper_right" => 12.0,
            _ => 0.0,
        };
        // A label shaped as a mark: the mark at the point, its words beside it.
        if let Some(mark) = label_mark(style) {
            let below = matches!(style, "triangleup" | "arrowup");
            let mut sign = words(
                label.bar,
                price,
                mark,
                colour(label.colour),
                size(&label.size) + 2.0,
                0.0,
            );
            sign.bold = true;
            scene.words.push(sign);
            if !label.text.is_empty() {
                let gap = if below { 14.0 } else { -14.0 };
                let note = words(
                    label.bar,
                    price,
                    &label.text,
                    colour(label.text_colour),
                    size(&label.size),
                    gap,
                );
                scene.words.push(note);
            }
            continue;
        }
        let plain = matches!(style, "none" | "text_outline");
        let back = (label.colour & 0xff != 0 && !plain).then_some(colour(label.colour));
        let mut found = words(
            label.bar,
            price,
            &label.text,
            colour(label.text_colour),
            size(&label.size),
            shift,
        );
        found.back = back;
        found.align = match style {
            "label_left" => 0.0,
            "label_right" => 1.0,
            "label_lower_left" | "label_upper_left" => 0.0,
            "label_lower_right" | "label_upper_right" => 1.0,
            _ => 0.5,
        };
        if style == "label_left" {
            found.shift.0 = 6.0;
        } else if style == "label_right" {
            found.shift.0 = -6.0;
        }
        scene.words.push(found);
    }
}

/// Appends Pine `line` segments (with extensions and arrow heads) to `scene`.
fn push_lines(output: &Output, last: f64, scene: &mut Scene) {
    for line in output.lines.iter().flatten() {
        let (mut from, mut to) = (line.from, line.to);
        if [from.0, from.1, to.0, to.1].iter().any(|one| one.is_nan()) {
            continue;
        }
        let slope = (to.1 - from.1) / (to.0 - from.0);
        let reach = |x: f64, base: (f64, f64)| (x, base.1 + slope * (x - base.0));
        if matches!(line.extend.as_str(), "right" | "both") && slope.is_finite() {
            to = reach(last + FAR, from);
        }
        if matches!(line.extend.as_str(), "left" | "both") && slope.is_finite() {
            from = reach(-FAR, to);
        }
        let ink = colour(line.colour);
        scene.lines.push(Line {
            from: Spot {
                bar: from.0,
                price: from.1,
            },
            to: Spot {
                bar: to.0,
                price: to.1,
            },
            colour: ink,
            width: line.width,
            dash: dash(&line.style),
        });
        let style = line.style.trim_start_matches("style_");
        if matches!(style, "arrow_right" | "arrow_both") {
            arrow_head(scene, line.from, line.to, ink, line.width);
        }
        if matches!(style, "arrow_left" | "arrow_both") {
            arrow_head(scene, line.to, line.from, ink, line.width);
        }
    }
}

/// Appends Pine `box` fills, borders, and aligned interior text to `scene`.
fn push_boxes(output: &Output, last: f64, scene: &mut Scene) {
    for item in output.boxes.iter().flatten() {
        let mut item = item.clone();
        if matches!(item.extend.as_str(), "right" | "both") {
            item.right = item.right.max(last + FAR);
        }
        if matches!(item.extend.as_str(), "left" | "both") {
            item.left = item.left.min(-FAR);
        }
        let corners = [
            Spot {
                bar: item.left,
                price: item.top,
            },
            Spot {
                bar: item.right,
                price: item.top,
            },
            Spot {
                bar: item.right,
                price: item.bottom,
            },
            Spot {
                bar: item.left,
                price: item.bottom,
            },
        ];
        if corners
            .iter()
            .any(|one| one.bar.is_nan() || one.price.is_nan())
        {
            continue;
        }
        scene.fields.push(Field {
            corners: corners.to_vec(),
            colour: colour(item.fill),
        });
        for side in 0..4 {
            scene.lines.push(Line {
                from: corners[side],
                to: corners[(side + 1) % 4],
                colour: colour(item.border),
                width: item.width,
                dash: dash(&item.style),
            });
        }
        if !item.text.is_empty() {
            let right_end = if item.extend == "none" {
                item.right
            } else {
                last
            };
            let (bar, align, nudge) = match item.text_halign.trim_start_matches("align_") {
                "left" => (item.left, 0.0, 4.0),
                "right" => (right_end, 1.0, -4.0),
                _ => ((item.left + right_end) / 2.0, 0.5, 0.0),
            };
            let (price, lift) = match item.text_valign.trim_start_matches("align_") {
                "top" => (item.top.max(item.bottom), 8.0),
                "bottom" => (item.top.min(item.bottom), -8.0),
                _ => ((item.top + item.bottom) / 2.0, 0.0),
            };
            let text_size = if item.text_size == "auto" {
                9.0
            } else {
                size(&item.text_size)
            };
            let mut note = words(
                bar,
                price,
                &item.text,
                colour(item.text_colour),
                text_size,
                lift,
            );
            note.align = align;
            note.shift.0 = nudge;
            scene.words.push(note);
        }
    }
}

/// Appends Pine `polyline` fills and line segments to `scene`.
fn push_polylines(output: &Output, scene: &mut Scene) {
    for poly in output.polylines.iter().flatten() {
        let spots: Vec<Spot> = poly
            .points
            .iter()
            .filter(|(b, p)| b.is_finite() && p.is_finite())
            .map(|&(bar, price)| Spot { bar, price })
            .collect();
        if spots.len() < 2 {
            continue;
        }
        if let Some(fill) = poly.fill {
            if spots.len() >= 3 {
                scene.fields.push(Field {
                    corners: spots.clone(),
                    colour: colour(fill),
                });
            }
        }
        let line_colour = colour(poly.colour);
        let line_dash = dash(&poly.style);
        for pair in spots.windows(2) {
            scene.lines.push(Line {
                from: pair[0],
                to: pair[1],
                colour: line_colour,
                width: poly.width,
                dash: line_dash,
            });
        }
        if poly.closed && spots.len() >= 3 {
            scene.lines.push(Line {
                from: *spots
                    .last()
                    .expect("a closed polyline has at least 3 points"),
                to: spots[0],
                colour: line_colour,
                width: poly.width,
                dash: line_dash,
            });
        }
    }
}

/// Script text as the chart can draw it: the few symbols scripts like that the app's fonts lack
/// become the nearest ones they have (meters of ▰▱ become ■□), so they never show as boxes.
pub fn drawable(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '▰' | '▮' | '▬' => '■',
            '▱' | '▯' | '▭' => '□',
            '✕' | '✖' | '❌' => '×',
            '✔' | '✅' => '✓',
            other => other,
        })
        .collect()
}

pub(super) fn words(
    bar: f64,
    price: f64,
    text: &str,
    colour: Colour,
    size: f64,
    shift: f64,
) -> Words {
    Words {
        at: Spot { bar, price },
        text: drawable(text),
        colour,
        size,
        bold: false,
        align: 0.5,
        back: None,
        shift: (0.0, shift),
    }
}

/// Label styles that are a mark rather than a bubble of words.
fn label_mark(style: &str) -> Option<&'static str> {
    Some(match style {
        "circle" => "●",
        "square" => "■",
        "diamond" => "◆",
        "triangleup" => "▲",
        "triangledown" => "▼",
        "arrowup" => "↑",
        "arrowdown" => "↓",
        "cross" => "+",
        "xcross" => "✕",
        "flag" => "⚑",
        _ => return None,
    })
}

#[cfg(test)]
mod drawable_tests {
    use super::drawable;

    #[test]
    fn meters_use_symbols_the_fonts_have() {
        assert_eq!(drawable("OB ▰▰▱"), "OB ■■□");
        assert_eq!(drawable("✕ held ✔"), "× held ✓");
        assert_eq!(drawable("plain"), "plain");
    }
}
