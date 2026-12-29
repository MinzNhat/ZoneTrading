//! Pine drawing conversions: `zt.position` plans, strategy order marks, linefills, and arrowheads.

use super::{colour, plots::segment, words, FAR};
use crate::market::{Field, Scene, Spot};
use serde_json::{json, Map, Value as Json};
use zt_core::{
    drawings::{Colour, Drawing},
    market::Candle,
};
use zt_pine::{Output, PositionOut};

fn hex_colour(c: u32) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (c >> 24) & 0xff,
        (c >> 16) & 0xff,
        (c >> 8) & 0xff
    )
}

/// Converts a bar index (including future bars past the newest candle) into UTC seconds.
fn bar_to_time(candles: &[Candle], bar: f64) -> Option<f64> {
    if candles.is_empty() || !bar.is_finite() {
        return None;
    }
    let last = candles.len() - 1;
    let step = if last > 0 {
        (candles[last].time.value() - candles[last - 1].time.value()).max(1) as f64
    } else {
        60.0
    };
    if bar <= 0.0 {
        return Some(candles[0].time.value() as f64 + bar * step);
    }
    if bar >= last as f64 {
        return Some(candles[last].time.value() as f64 + (bar - last as f64) * step);
    }
    let lo = bar.floor() as usize;
    let hi = (lo + 1).min(last);
    let frac = bar - lo as f64;
    let t0 = candles[lo].time.value() as f64;
    let t1 = candles[hi].time.value() as f64;
    Some(t0 + (t1 - t0) * frac)
}

/// Converts a Pine `zt.position` output into a temporary read-only `Drawing` (`Kind::Position`)
/// so the chart renders it directly via `position::draw` with zero duplicated paint logic.
pub(super) fn position_drawing(
    pos: &PositionOut,
    candles: &[Candle],
    index: usize,
) -> Option<Drawing> {
    if !pos.entry.is_finite() || !pos.stop.is_finite() || !pos.target.is_finite() {
        return None;
    }
    let last_time = candles.last()?.time.value() as f64;
    let t1 = bar_to_time(candles, pos.x1)?;
    // Replay guard: only show positions whose start point is on or before the replay cursor.
    if t1 > last_time {
        return None;
    }
    let t2 = bar_to_time(candles, pos.x2)?;
    let mut settings = Map::new();
    settings.insert("profitOpacity".into(), json!(pos.profit_opacity));
    settings.insert("lossOpacity".into(), json!(pos.loss_opacity));
    settings.insert("fillStyle".into(), json!(pos.fill_style));
    settings.insert("showFills".into(), json!(pos.show_fills));
    settings.insert("showBorders".into(), json!(pos.show_borders));
    settings.insert("borderOpacity".into(), json!(pos.border_opacity));
    settings.insert("showProgressFill".into(), json!(pos.show_progress_fill));
    settings.insert("progressOpacity".into(), json!(pos.progress_opacity));
    settings.insert("progressWidth".into(), json!(pos.progress_width));
    settings.insert(
        "stopLine".into(),
        json!({
            "visible": pos.stop_line_visible,
            "color": hex_colour(pos.stop_line_color.unwrap_or(pos.loss_color)),
            "width": pos.stop_line_width,
            "style": pos.stop_line_style,
            "opacity": 0.92,
        }),
    );
    settings.insert(
        "targetLine".into(),
        json!({
            "visible": pos.target_line_visible,
            "color": hex_colour(pos.target_line_color.unwrap_or(pos.profit_color)),
            "width": pos.target_line_width,
            "style": pos.target_line_style,
            "opacity": 0.92,
        }),
    );
    if let Some(label) = &pos.entry_label {
        settings.insert("entryLabel".into(), json!(label));
    }
    if let Some(label) = &pos.stop_label {
        settings.insert("stopLabel".into(), json!(label));
    }
    if let Some(label) = &pos.target_label {
        settings.insert("targetLabel".into(), json!(label));
    }
    settings.insert("showPrice".into(), json!(pos.show_prices));
    settings.insert("showRiskReward".into(), json!(pos.show_risk_reward));
    settings.insert("showTicks".into(), json!(pos.show_ticks));
    settings.insert("showPercent".into(), json!(pos.show_percent));
    settings.insert("showCash".into(), json!(pos.show_cash));
    settings.insert("showQuantity".into(), json!(pos.show_quantity));
    settings.insert("showPnl".into(), json!(pos.show_pnl));
    settings.insert("showStatus".into(), json!(pos.show_status));
    settings.insert("statsVisibility".into(), json!(pos.stats_visibility));
    settings.insert("statsFormat".into(), json!(pos.stats_format));
    settings.insert("axisLabels".into(), json!(pos.axis_labels));
    settings.insert("fontSize".into(), json!(pos.font_size));

    let value = json!({
        "id": format!("pine-pos-{index}"),
        "type": "position",
        "pineReadOnly": true,
        "side": pos.side,
        "price": pos.entry,
        "stopPrice": pos.stop,
        "targetPrice": pos.target,
        "time": t1,
        "time2": t2,
        "extendFromCurrent": pos.extend_from_current,
        "rewardRiskRatio": pos.reward_risk,
        "lockRiskReward": pos.lock_reward_risk,
        "profitColor": hex_colour(pos.profit_color),
        "lossColor": hex_colour(pos.loss_color),
        "positionFillOpacity": pos.profit_opacity,
        "color": hex_colour(pos.entry_line_color),
        "width": pos.entry_line_width,
        "lineStyle": pos.entry_line_style,
        "showPositionStats": true,
        "showPositionPrices": true,
        "showPositionPriceLine": true,
        "positionPriceLineColor": "#d1d4dc",
        "positionPriceLineStyle": "dashed",
        "accountSize": pos.account_size,
        "riskMode": pos.risk_mode,
        "riskPct": pos.risk_pct,
        "riskAmount": pos.risk_amount,
        "quantity": pos.quantity,
        "lotSize": pos.lot_size,
        "pointValue": pos.point_value,
        "tickSize": pos.tick_size,
        "leverage": pos.leverage,
        "commissionPerLot": pos.commission_per_lot,
        "slippageTicks": pos.slippage_ticks,
        "quantityStep": pos.quantity_step,
        "quantityPrecision": pos.quantity_precision,
        "positionSettings": Json::Object(settings),
    });
    Drawing::read(&value)
}

/// The marks of a strategy drawn in a pane of its own: they belong on the price chart.
pub fn order_scene(output: &Output, candles: &[Candle]) -> Scene {
    let mut scene = Scene::default();
    order_marks(&mut scene, output, candles);
    scene
}

/// A strategy's filled orders: an arrow under the bar for a buy and over it for a sell,
/// then the order's signal and its signed size, as TradingView marks them.
pub(super) fn order_marks(scene: &mut Scene, output: &Output, candles: &[Candle]) {
    const LONG: u32 = 0x2962ffff;
    const SHORT: u32 = 0xf23645ff;
    const EXIT: u32 = 0xc800ffff;
    for mark in &output.orders {
        let Some(candle) = candles.get(mark.bar) else {
            continue;
        };
        let tint = colour(match (mark.entry, mark.buy) {
            (false, _) => EXIT,
            (true, true) => LONG,
            (true, false) => SHORT,
        });
        let (price, step) = match mark.buy {
            true => (candle.low, 1.0),
            false => (candle.high, -1.0),
        };
        let bar = mark.bar as f64;
        let mut arrow = words(
            bar,
            price,
            if mark.buy { "↑" } else { "↓" },
            tint,
            13.0,
            9.0 * step,
        );
        arrow.bold = true;
        scene.words.push(arrow);
        let qty = (mark.qty * 1e8).round() / 1e8;
        let size = format!("{}{qty}", if mark.buy { "+" } else { "−" });
        let lines = match mark.signal.is_empty() {
            true => vec![size],
            false => vec![mark.signal.clone(), size],
        };
        // Below a buy the signal comes first; above a sell the size sits next to the arrow.
        let count = lines.len();
        for (at, line) in lines.into_iter().enumerate() {
            let away = match mark.buy {
                true => at,
                false => count - 1 - at,
            };
            let shift = (22.0 + 11.0 * away as f64) * step;
            scene.words.push(words(bar, price, &line, tint, 9.0, shift));
        }
    }
}

/// The ends of a line as drawn: its extension reaches far to either side.
pub(super) fn reached(line: &zt_pine::LineOut, last: f64) -> Option<((f64, f64), (f64, f64))> {
    let (mut from, mut to) = (line.from, line.to);
    if [from.0, from.1, to.0, to.1].iter().any(|one| one.is_nan()) {
        return None;
    }
    let slope = (to.1 - from.1) / (to.0 - from.0);
    if slope.is_finite() {
        if matches!(line.extend.as_str(), "right" | "both") {
            to = (last + FAR, from.1 + slope * (last + FAR - from.0));
        }
        if matches!(line.extend.as_str(), "left" | "both") {
            from = (-FAR, to.1 + slope * (-FAR - to.0));
        }
    }
    Some((from, to))
}

pub(super) fn linefills(output: &Output, last: f64, scene: &mut Scene) {
    for fill in output.linefills.iter().flatten() {
        let line = |id: usize| {
            output
                .lines
                .get(id)?
                .as_ref()
                .and_then(|one| reached(one, last))
        };
        let (Some(a), Some(b)) = (line(fill.line1), line(fill.line2)) else {
            continue;
        };
        scene.fields.push(Field {
            corners: vec![
                Spot {
                    bar: a.0 .0,
                    price: a.0 .1,
                },
                Spot {
                    bar: a.1 .0,
                    price: a.1 .1,
                },
                Spot {
                    bar: b.1 .0,
                    price: b.1 .1,
                },
                Spot {
                    bar: b.0 .0,
                    price: b.0 .1,
                },
            ],
            colour: colour(fill.colour),
        });
    }
}

/// Two short strokes at `to`, pointing away from `from`.
pub(super) fn arrow_head(
    scene: &mut Scene,
    from: (f64, f64),
    to: (f64, f64),
    ink: Colour,
    width: f64,
) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if !(dx.is_finite() && dy.is_finite()) || (dx == 0.0 && dy == 0.0) {
        return;
    }
    let reach = 0.12;
    for turn in [0.45_f64, -0.45] {
        let (sin, cos) = turn.sin_cos();
        let back = (
            -(dx * cos - dy * sin) * reach,
            -(dx * sin + dy * cos) * reach,
        );
        let tip = (to.0 + back.0, to.1 + back.1);
        scene.lines.push(segment(to, tip, ink, width));
    }
}
