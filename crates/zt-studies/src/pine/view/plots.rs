//! Pine plot series, styled plot fills/histograms, and plotcandle/barcolor rendering.

use super::{colour, FAR};
use crate::{
    market::{Dash, Field, Line, Scene, Spot},
    Plot,
};
use zt_core::{drawings::Colour, market::Candle};
use zt_pine::{Output, PlotStyle};

/// The lines of values, with their offset applied; a bar whose colour is `na` is left out.
pub fn plots(output: &Output) -> Vec<Plot> {
    let mut all = Vec::new();
    for one in output.plots.iter().filter(|one| one.shown) {
        if matches!(one.style, PlotStyle::Circles | PlotStyle::Cross) {
            continue;
        }
        let count = one.values.len();
        let mut values = vec![f64::NAN; count];
        for (at, value) in one.values.iter().enumerate() {
            let target = at as i64 + one.offset;
            let shown = one.colours.get(at).copied().flatten().is_some();
            if let (Ok(target), true) = (usize::try_from(target), shown) {
                if target < count {
                    values[target] = *value;
                }
            }
        }
        let last = one
            .colours
            .iter()
            .rev()
            .find_map(|c| *c)
            .unwrap_or(0x2962ffff);
        // Drawn in the scene instead; kept here, unseen, for the scale and the legend.
        let last = if in_scene(one) {
            last & 0xffff_ff00
        } else {
            last
        };
        all.push(Plot {
            name: one.title.clone(),
            colour: colour(last),
            width: one.width,
            values,
        });
    }
    for line in &output.hlines {
        all.push(Plot {
            name: line.title.clone(),
            colour: colour(line.colour),
            width: line.width,
            values: vec![line.price; output.backgrounds.len()],
        });
    }
    all
}

/// Plots that cannot be one line of one colour: columns, histograms, areas, steps, and lines
/// whose colour changes from bar to bar.
pub(super) fn in_scene(one: &zt_pine::PlotOut) -> bool {
    match one.style {
        PlotStyle::Histogram | PlotStyle::Columns | PlotStyle::Area | PlotStyle::Step => true,
        PlotStyle::Circles | PlotStyle::Cross => false,
        PlotStyle::Line => {
            let mut seen = None;
            one.values.iter().zip(&one.colours).any(|(value, c)| {
                if value.is_nan() {
                    return false;
                }
                match (seen, c) {
                    (_, None) => true,
                    (None, Some(c)) => {
                        seen = Some(*c);
                        false
                    }
                    (Some(before), Some(c)) => before != *c,
                }
            })
        }
    }
}

pub(super) fn styled_plots(output: &Output, scene: &mut Scene, all: bool) {
    let drawn = |one: &&zt_pine::PlotOut| {
        let dots = matches!(one.style, PlotStyle::Circles | PlotStyle::Cross);
        one.shown && (in_scene(one) || all && !dots)
    };
    for one in output.plots.iter().filter(drawn) {
        let count = one.values.len() as i64;
        let at = |bar: usize| -> Option<(f64, u32)> {
            let value = *one.values.get(bar)?;
            let c = (*one.colours.get(bar)?)?;
            (!value.is_nan()).then_some((value, c))
        };
        for bar in 0..one.values.len() {
            let x = bar as i64 + one.offset;
            if x < 0 || x >= count + FAR as i64 {
                continue;
            }
            let x = x as f64;
            let Some((value, c)) = at(bar) else {
                continue;
            };
            let ink = colour(c);
            match one.style {
                PlotStyle::Columns | PlotStyle::Histogram => {
                    let half = if one.style == PlotStyle::Columns {
                        0.35
                    } else {
                        (0.04 * one.width.max(1.0)).min(0.35)
                    };
                    scene.fields.push(Field {
                        corners: vec![
                            Spot {
                                bar: x - half,
                                price: one.histbase,
                            },
                            Spot {
                                bar: x + half,
                                price: one.histbase,
                            },
                            Spot {
                                bar: x + half,
                                price: value,
                            },
                            Spot {
                                bar: x - half,
                                price: value,
                            },
                        ],
                        colour: ink,
                    });
                }
                PlotStyle::Area => {
                    let Some((before, _)) = bar.checked_sub(1).and_then(at) else {
                        continue;
                    };
                    let mut soft = ink;
                    soft[3] *= 0.35;
                    scene.fields.push(Field {
                        corners: vec![
                            Spot {
                                bar: x - 1.0,
                                price: before,
                            },
                            Spot {
                                bar: x,
                                price: value,
                            },
                            Spot {
                                bar: x,
                                price: one.histbase,
                            },
                            Spot {
                                bar: x - 1.0,
                                price: one.histbase,
                            },
                        ],
                        colour: soft,
                    });
                    scene
                        .lines
                        .push(segment((x - 1.0, before), (x, value), ink, one.width));
                }
                PlotStyle::Step => {
                    let Some((before, _)) = bar.checked_sub(1).and_then(at) else {
                        continue;
                    };
                    scene
                        .lines
                        .push(segment((x - 1.0, before), (x, before), ink, one.width));
                    scene
                        .lines
                        .push(segment((x, before), (x, value), ink, one.width));
                }
                _ => {
                    let Some((before, _)) = bar.checked_sub(1).and_then(at) else {
                        continue;
                    };
                    scene
                        .lines
                        .push(segment((x - 1.0, before), (x, value), ink, one.width));
                }
            }
        }
    }
}

pub(super) fn segment(from: (f64, f64), to: (f64, f64), colour: Colour, width: f64) -> Line {
    Line {
        from: Spot {
            bar: from.0,
            price: from.1,
        },
        to: Spot {
            bar: to.0,
            price: to.1,
        },
        colour,
        width,
        dash: Dash::Solid,
    }
}

/// One candle or OHLC bar drawn over the chart's own.
fn candle_shape(
    scene: &mut Scene,
    bar: f64,
    ohlc: [f64; 4],
    body: u32,
    wick: u32,
    border: u32,
    as_bar: bool,
) {
    let [open, high, low, close] = ohlc;
    if as_bar {
        let ink = colour(body);
        scene.lines.push(segment((bar, high), (bar, low), ink, 1.0));
        scene
            .lines
            .push(segment((bar - 0.35, open), (bar, open), ink, 1.0));
        scene
            .lines
            .push(segment((bar, close), (bar + 0.35, close), ink, 1.0));
        return;
    }
    scene
        .lines
        .push(segment((bar, high), (bar, low), colour(wick), 1.0));
    let (top, bottom) = (open.max(close), open.min(close));
    let corners = vec![
        Spot {
            bar: bar - 0.35,
            price: top,
        },
        Spot {
            bar: bar + 0.35,
            price: top,
        },
        Spot {
            bar: bar + 0.35,
            price: bottom,
        },
        Spot {
            bar: bar - 0.35,
            price: bottom,
        },
    ];
    scene.fields.push(Field {
        corners: corners.clone(),
        colour: colour(body),
    });
    for side in 0..4 {
        let line = Line {
            from: corners[side],
            to: corners[(side + 1) % 4],
            colour: colour(border),
            width: 0.5,
            dash: Dash::Solid,
        };
        scene.lines.push(line);
    }
}

/// `barcolor` paints the chart's candles; `plotcandle` and `plotbar` draw the script's own.
pub(super) fn candles_of(output: &Output, candles: &[Candle], scene: &mut Scene) {
    for (bar, c) in output.bar_colours.iter().enumerate() {
        let (Some(c), Some(candle)) = (c, candles.get(bar)) else {
            continue;
        };
        let ohlc = [candle.open, candle.high, candle.low, candle.close];
        candle_shape(scene, bar as f64, ohlc, *c, *c, *c, false);
    }
    for one in &output.candle_plots {
        for (bar, ohlc) in one.bars.iter().enumerate() {
            let Some(ohlc) = ohlc else {
                continue;
            };
            let body = one.colours[bar].unwrap_or(0x2962ffff);
            let wick = one.wicks[bar].unwrap_or(body);
            let border = one.borders[bar].unwrap_or(body);
            candle_shape(scene, bar as f64, *ohlc, body, wick, border, one.as_bars);
        }
    }
}
