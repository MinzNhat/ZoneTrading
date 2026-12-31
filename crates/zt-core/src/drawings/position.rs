//! The position tool: entry, stop and target, how large a trade its risk allows, and what the
//! candles in its span did with it. It is a plan on paper and never an order.
use super::{
    faded,
    geometry::{pt, Zone},
    position_levels, read_colour,
    shape::{Align, Builder, Grip, Label, Pen, PriceKey, TimeKey, WHITE},
    Colour, Dash, Drawing,
};
use crate::market::Candle;

/// What the candles in a Position plan's span did with it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    /// Price reached the entry.
    pub filled: bool,
    /// `true` for the target, `false` for the stop.
    pub exit: Option<bool>,
    /// The last price and when, once it is filled.
    pub last: Option<(f64, f64)>,
}

pub fn is_short(drawing: &Drawing) -> bool {
    drawing.word("side") == Some("short")
}

/// Candles do not tell which of their ends came first; the one nearer to the open is taken.
fn path_of(candle: &Candle) -> [f64; 4] {
    let up = (candle.open - candle.high).abs() < (candle.open - candle.low).abs();
    if up {
        [candle.open, candle.high, candle.low, candle.close]
    } else {
        [candle.open, candle.low, candle.high, candle.close]
    }
}

/// Walks the candles in the plan's span: entry fill, then stop or target, whichever came first.
pub fn progress(drawing: &Drawing, candles: &[Candle]) -> Progress {
    let nothing = Progress::default();
    let number = |key| drawing.number(key);
    let (Some(entry), Some(one), Some(other)) = (number("price"), number("time"), number("time2"))
    else {
        return nothing;
    };
    let long = !is_short(drawing);
    let end = match drawing.flag("extendFromCurrent", false) {
        true => f64::INFINITY,
        false => one.max(other),
    };
    let time = |candle: &Candle| candle.time.value() as f64;
    let from = candles.partition_point(|candle| time(candle) < one.min(other));
    let target = number("targetPrice").filter(|price| *price != entry && (*price > entry) == long);
    let stop = number("stopPrice").filter(|price| *price != entry && (*price < entry) == long);
    let between = |from: f64, to: f64, price: f64| (from.min(to)..=from.max(to)).contains(&price);
    // Which of the two a price meets first on its way.
    let met = |from: f64, to: f64| {
        let both = [(true, target), (false, stop)];
        both.into_iter()
            .filter_map(|(won, price)| Some((won, price?)))
            .filter(|(_, price)| between(from, to, *price))
            .min_by(|one, other| (one.1 - from).abs().total_cmp(&(other.1 - from).abs()))
    };
    let done = |won: bool, price: f64, at: f64| Progress {
        filled: true,
        exit: Some(won),
        last: Some((price, at)),
    };
    let mut filled = false;
    let mut last = None;
    for candle in candles[from..].iter().take_while(|one| time(one) <= end) {
        let at = time(candle);
        if filled {
            // It opened beyond one of them.
            let beyond = |price: f64, above: bool| match above {
                true => candle.open >= price,
                false => candle.open <= price,
            };
            if stop.is_some_and(|stop| beyond(stop, !long)) {
                return done(false, candle.open, at);
            }
            if target.is_some_and(|target| beyond(target, long)) {
                return done(true, candle.open, at);
            }
        }
        for way in path_of(candle).windows(2) {
            let (mut from, to) = (way[0], way[1]);
            if !filled && between(from, to, entry) {
                filled = true;
                from = entry;
            }
            if let Some((won, price)) = met(from, to).filter(|_| filled) {
                return done(won, price, at);
            }
        }
        last = Some((candle.close, at));
    }
    Progress {
        filled,
        exit: None,
        last: last.filter(|_| filled),
    }
}

fn ratio_of(drawing: &Drawing) -> Option<f64> {
    let locked = drawing.flag("lockRiskReward", false);
    locked.then(|| drawing.number("rewardRiskRatio").unwrap_or(2.0).max(0.01))
}

fn sign_of(drawing: &Drawing) -> f64 {
    if is_short(drawing) {
        -1.0
    } else {
        1.0
    }
}

/// Stop and target stay on their sides of the entry, and a locked ratio moves the target.
pub fn settle(drawing: &mut Drawing) {
    let Some(entry) = drawing.number("price") else {
        return;
    };
    let tick = drawing.number("tickSize").filter(|one| *one > 0.0);
    let gap = tick.unwrap_or(f64::EPSILON * entry.abs().max(1.0));
    let sign = sign_of(drawing);
    if let Some(stop) = drawing.number("stopPrice") {
        let away = ((entry - stop) * sign).max(gap);
        drawing.set_number("stopPrice", entry - sign * away);
    }
    if let Some(target) = drawing.number("targetPrice") {
        let away = ((target - entry) * sign).max(gap);
        drawing.set_number("targetPrice", entry + sign * away);
    }
    if let (Some(ratio), Some(stop)) = (ratio_of(drawing), drawing.number("stopPrice")) {
        let target = entry + sign * (entry - stop).abs() * ratio;
        drawing.set_number("targetPrice", target);
    }
    position_levels::settle_levels(drawing);
}

/// Moves the entry, and stop, target, and extra levels with it.
pub fn move_entry(drawing: &mut Drawing, price: f64) {
    let moved = price - drawing.number("price").unwrap_or(price);
    for key in ["stopPrice", "targetPrice"] {
        if let Some(old) = drawing.number(key) {
            drawing.set_number(key, old + moved);
        }
    }
    drawing.set_number("price", price);
    position_levels::shift_levels(drawing, moved);
    settle(drawing);
}

pub fn move_stop(drawing: &mut Drawing, price: f64) {
    drawing.set_number("stopPrice", price);
    settle(drawing);
}

pub fn move_target(drawing: &mut Drawing, price: f64) {
    if let Some(ratio) = ratio_of(drawing) {
        let entry = drawing.number("price").unwrap_or(price);
        let sign = sign_of(drawing);
        let least = drawing.number("tickSize").unwrap_or(0.01);
        let away = ((price - entry) * sign).max(least) / ratio;
        drawing.set_number("stopPrice", entry - sign * away);
    }
    drawing.set_number("targetPrice", price);
    settle(drawing);
}

/// What the plan risks and can win, with costs, in the account's money.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub account: f64,
    pub quantity: f64,
    pub to_stop: f64,
    pub to_target: f64,
    pub risk: f64,
    pub reward: f64,
    pub ratio: f64,
    /// A price difference times this is money, and the costs are taken off.
    per_price: f64,
    costs: f64,
}

/// The smallest step that is a whole number of both the broker's and the shown decimals.
fn common_step(step: f64, decimals: i32) -> f64 {
    let (whole, other) = ((step * 1e8).round(), 10f64.powi(8 - decimals));
    let (mut a, mut b) = (whole, other);
    while b > 0.0 {
        (a, b) = (b, a % b);
    }
    whole / a * other / 1e8
}

impl Plan {
    pub fn of(drawing: &Drawing) -> Self {
        let amount = |key: &str, fallback: f64| drawing.number(key).unwrap_or(fallback).max(0.0);
        let entry = drawing.number("price").unwrap_or_default();
        let away = |key: &str| (entry - drawing.number(key).unwrap_or(entry)).abs();
        let (to_stop, to_target) = (away("stopPrice"), away("targetPrice"));
        let account = amount("accountSize", 0.0);
        let each = amount("lotSize", 1.0).max(f64::EPSILON);
        let each = each * amount("pointValue", 1.0).max(f64::EPSILON);
        let slips = 2.0 * amount("slippageTicks", 0.0) * amount("tickSize", 0.01) * each;
        let fees = amount("commissionPerLot", 0.0) + slips;
        let loss = to_stop * each + fees;
        let budget = match drawing.word("riskMode") {
            Some("cash") => amount("riskAmount", 100.0),
            _ => account * amount("riskPct", 1.0) / 100.0,
        };
        let wanted = match drawing.word("riskMode") {
            Some("quantity") => amount("quantity", 1.0),
            _ if to_stop > 0.0 => budget / loss,
            _ => 0.0,
        };
        let worth = entry.abs() * each;
        let covered = match worth > 0.0 {
            true => account * amount("leverage", 1.0).max(1.0) / worth,
            false => 0.0,
        };
        let decimals = amount("quantityPrecision", 2.0).min(8.0).round() as i32;
        let step = common_step(amount("quantityStep", 0.01).max(1e-8), decimals);
        // Rounded down: more would risk more than was asked for.
        let quantity = (wanted.min(covered) / step + 1e-10).floor() * step;
        let quantity = if quantity.is_finite() { quantity } else { 0.0 };
        let costs = quantity * fees;
        Self {
            account,
            quantity,
            to_stop,
            to_target,
            risk: quantity * to_stop * each + costs,
            reward: quantity * to_target * each - costs,
            ratio: if to_stop > 0.0 {
                to_target / to_stop
            } else {
                0.0
            },
            per_price: quantity * each,
            costs,
        }
    }

    /// Money won or lost at a price.
    pub fn result(&self, drawing: &Drawing, price: f64) -> f64 {
        let entry = drawing.number("price").unwrap_or(price);
        (price - entry) * sign_of(drawing) * self.per_price - self.costs
    }
}

fn setting(name: &str) -> String {
    format!("positionSettings/{name}")
}

/// One side of the plan: the field to the stop or to the target.
fn field(b: &mut Builder<'_, '_>, zone: Zone, colour: Colour, opacity: f64, toward_top: bool) {
    let shown = |key: &str| b.drawing.flag(&setting(key), true);
    let (fills, borders) = (shown("showFills"), shown("showBorders"));
    if fills {
        let strong = faded(colour, opacity);
        let soft = faded(colour, opacity * 0.45);
        let pair = match b.drawing.word(&setting("fillStyle")) {
            Some("solid") => (strong, strong),
            _ if toward_top => (strong, soft),
            _ => (soft, strong),
        };
        b.band(zone, pair, false);
    }
    if borders {
        let strength = b.drawing.within(&setting("borderOpacity"), 0.38, 0.0, 1.0);
        let pen = Pen {
            colour: faded(colour, strength),
            width: 1.0,
            dash: Dash::Solid,
        };
        for x in [zone.left, zone.right] {
            b.trace(&[pt(x, zone.top), pt(x, zone.bottom)], pen, false);
        }
    }
}

fn level_line(b: &Builder<'_, '_>, name: &str, colour: Colour) -> Option<Pen> {
    let path = |key: &str| setting(&format!("{name}/{key}"));
    let shown = b.drawing.flag(&path("visible"), true);
    let own = b.drawing.colour(&path("color")).unwrap_or(colour);
    shown.then(|| Pen {
        colour: faded(own, b.drawing.within(&path("opacity"), 0.92, 0.0, 1.0)),
        width: b.drawing.within(&path("width"), 0.5, 0.1, 10.0),
        dash: Dash::of(b.drawing.word(&path("style"))).unwrap_or_default(),
    })
}

pub fn draw(b: &mut Builder<'_, '_>) -> Option<()> {
    let number = |key| b.drawing.number(key);
    let (entry, stop, target) = (
        number("price")?,
        number("stopPrice")?,
        number("targetPrice")?,
    );
    let (one, other) = (b.x_of(TimeKey::First)?, b.x_of(TimeKey::Second)?);
    let (left, own_right) = (one.min(other), one.max(other));
    let right = match b.drawing.reach().ahead {
        Some(bars) => b.plane.ahead(bars).max(left + 1.0),
        None => own_right,
    };
    let [y, to_stop, to_target] = [entry, stop, target].map(|price| b.plane.y_of(price));
    let known = |key: &str, fallback: &str| {
        let own = b.drawing.colour(key);
        own.or(read_colour(fallback)).unwrap_or(WHITE)
    };
    let (profit, loss) = (
        known("profitColor", "#089981"),
        known("lossColor", "#f23645"),
    );
    let path_colour = known("positionPriceLineColor", "#d1d4dc");
    let filled = b.drawing.within("positionFillOpacity", 0.22, 0.0, 1.0);
    let strength =
        |b: &Builder<'_, '_>, key: &str| b.drawing.within(&setting(key), filled, 0.0, 1.0);
    let sides = [
        (to_target, profit, strength(b, "profitOpacity")),
        (to_stop, loss, strength(b, "lossOpacity")),
    ];
    for (level, colour, opacity) in sides {
        field(
            b,
            Zone::around(pt(left, y), pt(right, level)),
            colour,
            opacity,
            level < y,
        );
    }
    b.area(Zone {
        left,
        right,
        top: y.min(to_stop).min(to_target),
        bottom: y.max(to_stop).max(to_target),
    });
    let went = progress(b.drawing, b.plane.candles);
    if let Some((price, time)) = went.last {
        let at = pt(b.plane.x_of(time)?, b.plane.y_of(price));
        if b.drawing.flag(&setting("showProgressFill"), true) {
            let won = (price - entry) * sign_of(b.drawing) >= 0.0;
            let colour = faded(if won { profit } else { loss }, 0.16);
            let zone = Zone::around(pt(left, y), pt(at.x.clamp(left, right), at.y));
            b.band(zone, (colour, colour), false);
        }
        if b.drawing.flag("showPositionPriceLine", true) {
            let pen = Pen {
                colour: faded(
                    path_colour,
                    b.drawing.within(&setting("progressOpacity"), 0.8, 0.0, 1.0),
                ),
                width: b.drawing.within(&setting("progressWidth"), 1.0, 0.1, 10.0),
                dash: Dash::of(b.drawing.word("positionPriceLineStyle")).unwrap_or(Dash::Dashed),
            };
            b.trace(&[pt(left, y), at], pen, false);
        }
    }
    for (name, level, colour) in [
        ("targetLine", to_target, profit),
        ("stopLine", to_stop, loss),
    ] {
        if let Some(pen) = level_line(b, name, colour) {
            b.trace(&[pt(left, level), pt(right, level)], pen, true);
        }
    }
    let mut pen = b.pen(0.5);
    pen.dash = Dash::of(b.drawing.word("lineStyle")).unwrap_or(Dash::Dashed);
    b.trace(&[pt(left, y), pt(right, y)], pen, true);
    // The knobs sit on what is drawn, also when it reaches the newest candle and beyond.
    let middle = (left + right) * 0.5;
    let level = |key| Grip::Point(None, Some(key));
    b.knob(level(PriceKey::Target), pt(middle, to_target));
    b.knob(level(PriceKey::Stop), pt(middle, to_stop));
    b.knob(level(PriceKey::First), pt(left, y));
    let last = if one > other {
        TimeKey::First
    } else {
        TimeKey::Second
    };
    b.knob(Grip::Point(Some(last), None), pt(right, y));
    let from_pine = b.drawing.flag("pineReadOnly", false);
    let shown = match b.drawing.word(&setting("statsVisibility")) {
        Some("off") => false,
        Some("always") if from_pine && b.looks.hover_only => b.looks.active,
        Some("always") => true,
        _ => b.looks.active,
    };
    if shown && b.drawing.flag("showPositionStats", true) {
        tags(
            b,
            went,
            (left, right),
            [y, to_stop, to_target],
            [loss, profit],
            from_pine,
        );
    }
    let tagged = match b.drawing.word(&setting("axisLabels")) {
        Some("off" | "none") => false,
        Some("all" | "always") => true,
        _ => b.looks.chosen,
    };
    let show_prices = tagged && b.drawing.flag("showPositionPrices", true);
    let hits = position_levels::level_hits(b.drawing, b.plane.candles);
    position_levels::draw_levels(
        b,
        left,
        right,
        entry,
        (entry - stop).abs(),
        &hits,
        show_prices,
    );
    if show_prices {
        b.tag(entry, b.drawing.ink());
        b.tag(stop, loss);
        b.tag(target, profit);
    }
    Some(())
}

/// Computes the horizontal center of a position's stats label.
/// Returns `None` when the box lies completely outside `[0.0, width]` horizontally so off-screen
/// positions never pile labels up on the left or right viewport edge.
/// For Pine read-only positions (`from_pine`), the label stays attached to its box center
/// without horizontal clamping; for manual positions, it clamps only while the box is visible.
pub(crate) fn label_x(span: (f64, f64), width: f64, half: f64, from_pine: bool) -> Option<f64> {
    let (left, right) = (span.0.min(span.1), span.0.max(span.1));
    if right < 0.0 || left > width {
        return None;
    }
    let middle = (left + right) * 0.5;
    if from_pine {
        Some(middle)
    } else if width > half * 2.0 {
        Some(middle.clamp(half, width - half))
    } else {
        Some(middle)
    }
}

/// What the plan risks, wins and has come to, on three plates.
fn tags(
    b: &mut Builder<'_, '_>,
    went: Progress,
    span: (f64, f64),
    levels: [f64; 3],
    colours: [Colour; 2],
    from_pine: bool,
) {
    let drawing = b.drawing;
    let plan = Plan::of(drawing);
    let flag = |key: &str, fallback| drawing.flag(&setting(key), fallback);
    let word = |key: &str, fallback: &str| -> String {
        drawing.word(&setting(key)).unwrap_or(fallback).to_string()
    };
    // Without an account there is no amount of money to tell.
    let cash = flag("showCash", true) && plan.account > 0.0;
    let money = |value: f64| {
        let sign = if value < 0.0 { '−' } else { '+' };
        format!("{sign}{:.2}", value.abs())
    };
    let base = (drawing.number("price").unwrap_or_default() + b.plane.offset).abs();
    let tick = drawing.number("tickSize").unwrap_or(0.01).max(1e-9);
    let side = |name: String, key: &str, distance: f64, amount: f64| {
        let mut parts = Vec::new();
        if flag("showPrice", true) {
            parts.push(b.plane.price_text(drawing.number(key).unwrap_or_default()));
        }
        if flag("showPercent", true) && base > 0.0 {
            parts.push(format!("{:.2}%", distance / base * 100.0));
        }
        if flag("showTicks", false) {
            parts.push(format!("{:.0} ticks", distance / tick));
        }
        if cash {
            parts.push(money(amount));
        }
        format!("{name}  {}", parts.join(" · "))
    };
    let target = side(
        word("targetLabel", "Target"),
        "targetPrice",
        plan.to_target,
        plan.reward,
    );
    let stop = side(
        word("stopLabel", "Stop"),
        "stopPrice",
        plan.to_stop,
        -plan.risk,
    );
    let mut parts = Vec::new();
    if flag("showRiskReward", true) {
        parts.push(format!("R/R {:.2}", plan.ratio));
    }
    if flag("showQuantity", true) && plan.account > 0.0 {
        let digits = drawing.within("quantityPrecision", 2.0, 0.0, 8.0) as usize;
        parts.push(format!("Qty {:.digits$}", plan.quantity));
    }
    if flag("showStatus", true) {
        let status = match (went.filled, went.exit) {
            (false, _) => "Not filled",
            (true, Some(true)) => "Target hit",
            (true, Some(false)) => "Stop hit",
            (true, None) => "Open",
        };
        parts.push(status.to_string());
    }
    let name = match is_short(drawing) {
        true => "Short",
        false => "Long",
    };
    let mut centre = format!("{}  {}", word("entryLabel", name), parts.join(" · "));
    let full = drawing.word(&setting("statsFormat")) == Some("full");
    if let Some((price, _)) = went.last.filter(|_| full && cash && flag("showPnl", true)) {
        centre += &format!("\nP&L {}", money(plan.result(drawing, price)));
    }
    let size = drawing.within(&setting("fontSize"), 8.0, 6.0, 48.0);
    let [y, to_stop, to_target] = levels;
    let beyond = |level: f64| match level < y {
        true => (level - 5.0, Align::End),
        false => (level + 5.0, Align::Start),
    };
    let width = b.width();
    let height = b.plane.height();
    let entry_plate = if to_target < y {
        (y - 6.0, Align::End)
    } else {
        (y + 6.0, Align::Start)
    };
    let plates = [
        (target, beyond(to_target), colours[1]),
        (centre, entry_plate, drawing.ink()),
        (stop, beyond(to_stop), colours[0]),
    ];
    let text_pos = drawing
        .word(&setting("textPosition"))
        .filter(|s| matches!(*s, "left" | "center" | "right"))
        .unwrap_or("center");
    let custom_text_colour = drawing.colour(&setting("textColor"));
    for (text, (raw_y, align), colour) in plates {
        let half =
            (b.measure)(text.split('\n').next().unwrap_or_default(), size, false) * 0.5 + 9.0;
        let (x, h_align) = match text_pos {
            "left" => {
                if span.1 < 0.0 || span.0 > width {
                    continue;
                }
                (span.0.max(4.0) + 4.0, Align::Start)
            }
            "right" => {
                if span.1 < 0.0 || span.0 > width {
                    continue;
                }
                (span.1.min(width - 4.0) - 4.0, Align::End)
            }
            _ => {
                let Some(cx) = label_x(span, width, half, from_pine) else {
                    continue;
                };
                (cx, Align::Middle)
            }
        };
        let y = if height > 28.0 {
            raw_y.clamp(12.0, height - 12.0)
        } else {
            raw_y
        };
        let card = faded(colour, 0.90);
        if let Some(ink) = custom_text_colour {
            b.label(Label {
                text: &text,
                at: pt(x, y),
                align: (h_align, align),
                size,
                bold: false,
                colour: ink,
                card: Some(card),
            });
        } else {
            b.plate(&text, pt(x, y), (h_align, align), size, card);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::plane::tests::candles;
    use super::*;
    use serde_json::json;

    fn long() -> Drawing {
        Drawing::read(&json!({
            "id": "p", "type": "position", "side": "long", "price": 100, "stopPrice": 80,
            "targetPrice": 140, "time": 60_000, "time2": 63_000, "tickSize": 0.01,
        }))
        .unwrap()
    }

    #[test]
    fn it_is_filled_and_waits_then_wins() {
        let mut candles = candles();
        assert_eq!(progress(&long(), &candles).exit, None);
        assert!(progress(&long(), &candles).filled);
        candles[4].high = 150.0;
        let won = progress(&long(), &candles);
        assert_eq!((won.exit, won.last), (Some(true), Some((140.0, 60_240.0))));
        candles[2].low = 70.0;
        assert_eq!(progress(&long(), &candles).exit, Some(false));
        let mut far = long();
        move_entry(&mut far, 500.0);
        assert!(!progress(&far, &candles).filled);
    }

    #[test]
    fn stop_and_target_cannot_pass_the_entry() {
        let mut one = long();
        move_stop(&mut one, 120.0);
        assert_eq!(one.number("stopPrice"), Some(99.99));
        one.set("lockRiskReward", true);
        move_target(&mut one, 120.0);
        assert_eq!(one.number("stopPrice"), Some(90.0));
        assert_eq!(one.number("targetPrice"), Some(120.0));
        move_entry(&mut one, 110.0);
        assert_eq!(one.number("stopPrice"), Some(100.0));
        assert_eq!(one.number("targetPrice"), Some(130.0));
    }

    #[test]
    fn the_size_is_rounded_down_to_what_the_risk_allows() {
        let mut one = long();
        one.set("accountSize", 10_000);
        one.set("leverage", 100);
        one.set("riskPct", 1);
        let plan = Plan::of(&one);
        assert!((plan.quantity - 5.0).abs() < 1e-9);
        assert!((plan.risk - 100.0).abs() < 1e-6 && (plan.reward - 200.0).abs() < 1e-6);
        assert_eq!(plan.ratio, 2.0);
        assert!((plan.result(&one, 110.0) - 50.0).abs() < 1e-6);
        // A step of 0.025 with two decimals can only be 0.05.
        one.set("quantityStep", 0.025);
        one.set("riskPct", 0.0199);
        assert!((Plan::of(&one).quantity - 0.05).abs() < 1e-9);
        // Without leverage the account cannot pay for more than this.
        one.set("leverage", 1);
        one.set("riskPct", 100);
        assert!((Plan::of(&one).quantity - 100.0).abs() < 1e-9);
    }

    #[test]
    fn offscreen_boxes_omit_labels_and_pine_labels_never_clamp_horizontally() {
        // Completely off-screen left: no label for either Pine or manual.
        assert_eq!(label_x((-200.0, -50.0), 800.0, 60.0, true), None);
        assert_eq!(label_x((-200.0, -50.0), 800.0, 60.0, false), None);
        // Completely off-screen right: no label.
        assert_eq!(label_x((850.0, 1000.0), 800.0, 60.0, true), None);
        assert_eq!(label_x((850.0, 1000.0), 800.0, 60.0, false), None);
        // Partially scrolled off-screen left: Pine keeps exact box center (no edge clamping).
        assert_eq!(label_x((-40.0, 20.0), 800.0, 60.0, true), Some(-10.0));
        // Manual position still clamps while its box is horizontally visible.
        assert_eq!(label_x((-40.0, 20.0), 800.0, 60.0, false), Some(60.0));
    }

    #[test]
    fn partial_targets_and_be_level_shift_clamp_and_detect_hits() {
        let mut one = long();
        one.set_in(
            "positionSettings",
            "beTarget",
            json!({
                "enabled": true,
                "price": 115.0,
                "label": "BE",
                "color": "#f59e0b",
                "width": 1.5,
                "style": "dashed",
                "textColor": "#f59e0b",
                "textPosition": "right",
            }),
        );
        one.set_in(
            "positionSettings",
            "targets",
            json!([
                {
                    "enabled": true,
                    "price": 120.0,
                    "percent": 40.0,
                    "label": "TP1",
                    "color": "#00bcd4",
                    "width": 1.0,
                    "style": "solid",
                    "textColor": "#00bcd4",
                    "textPosition": "right",
                },
                {
                    "enabled": true,
                    "price": 130.0,
                    "percent": 30.0,
                    "label": "TP2",
                    "color": "#22c55e",
                    "width": 1.0,
                    "style": "solid",
                    "textColor": "#22c55e",
                    "textPosition": "left",
                }
            ]),
        );

        let be = position_levels::be_target(&one).unwrap();
        assert!(be.enabled && (be.price - 115.0).abs() < 1e-9);
        let tps = position_levels::targets(&one);
        assert_eq!(tps.len(), 2);
        assert_eq!(tps[0].percent, Some(40.0));
        assert_eq!(tps[1].text_position, "left");

        // Moving entry shifts BE and TP1/TP2 along with it.
        move_entry(&mut one, 110.0);
        assert!((position_levels::be_target(&one).unwrap().price - 125.0).abs() < 1e-9);
        assert!((position_levels::targets(&one)[0].price - 130.0).abs() < 1e-9);

        // Moving a partial target below entry clamps it to the profit side.
        position_levels::move_partial_target(&mut one, 0, 90.0);
        assert!(position_levels::targets(&one)[0].price > 110.0);

        // Hit detection marks BE and TP1 when candles touch them after entry fills.
        let mut two = long();
        two.set_in(
            "positionSettings",
            "beTarget",
            json!({ "enabled": true, "price": 115.0 }),
        );
        two.set_in(
            "positionSettings",
            "targets",
            json!([
                { "enabled": true, "price": 122.0, "percent": 50.0 },
                { "enabled": true, "price": 135.0, "percent": 25.0 }
            ]),
        );
        let mut bars = candles();
        bars[3].high = 125.0;
        let hits = position_levels::level_hits(&two, &bars);
        assert!(hits.be_hit);
        assert_eq!(hits.targets_hit, vec![true, false]);

        // Narrow box truncation keeps level labels strictly inside the box width.
        let parts = vec![
            "TP1".to_string(),
            "30%".to_string(),
            "0.5R".to_string(),
            "3539.61".to_string(),
        ];
        // Assume ~6px per character.
        let measure = |s: &str| s.chars().count() as f64 * 6.0;
        let full = position_levels::fit_level_label(&parts, 200.0, measure).unwrap();
        assert_eq!(full, "TP1 · 30% · 0.5R · 3539.61");
        let mid = position_levels::fit_level_label(&parts, 60.0, measure).unwrap();
        assert_eq!(mid, "TP1 · 30%");
        let tight = position_levels::fit_level_label(&parts, 20.0, measure).unwrap();
        assert_eq!(tight, "TP1");
        let tiny = position_levels::fit_level_label(&parts, 12.0, measure).unwrap();
        assert!(tiny.ends_with('…'));
        assert!(position_levels::fit_level_label(&parts, 4.0, measure).is_none());
    }
}
