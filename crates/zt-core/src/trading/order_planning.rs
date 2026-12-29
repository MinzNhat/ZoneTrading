//! Planning an order before it is sent: lots from the money at risk, the stop from the lots,
//! the profit or loss at a level, and grids of orders. Ported from the old terminal's
//! services/orderPlanning.ts; nothing here sends anything.
use super::Kind;
use crate::market::symbols::Symbol;

const EPSILON: f64 = 1e-9;
/// The most orders one grid places, as in the old terminal.
pub const MAX_GRID_LEGS: usize = 20;

/// What sizing needs to know of an instrument.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Spec {
    /// Least price step.
    pub tick_size: f64,
    /// Account money per lot for a move of one in price.
    pub value_per_price: f64,
    /// Fewest lots an order may have.
    pub min_lot: f64,
    /// Step between lot sizes.
    pub lot_step: f64,
    /// Most lots an order may have.
    pub max_lot: f64,
}

impl Spec {
    /// The spec of a symbol, when its source says enough about its contract.
    pub fn of(symbol: &Symbol) -> Option<Spec> {
        let tick_size = symbol.tick_size.filter(|one| *one > 0.0)?;
        let value_per_price = match symbol.tick_value.filter(|one| *one > 0.0) {
            Some(value) => value / tick_size,
            None => symbol.contract_size.filter(|one| *one > 0.0)?,
        };
        Some(Spec {
            tick_size,
            value_per_price,
            min_lot: symbol.volume_min.filter(|one| *one > 0.0).unwrap_or(0.01),
            lot_step: symbol.volume_step.filter(|one| *one > 0.0).unwrap_or(0.01),
            max_lot: symbol.volume_max.filter(|one| *one > 0.0).unwrap_or(1000.0),
        })
    }
}

/// Why a plan cannot be made; each has its message in the dictionaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanError {
    /// No risk amount, or not a positive one.
    NoRisk,
    /// No entry or no stop price.
    NoPrices,
    /// The stop is at the entry.
    StopAtEntry,
    /// The risk is too small for the fewest lots.
    RiskTooSmall,
    /// The grid has no orders or more than it may.
    GridCount,
    /// The grid has no start price.
    GridStart,
    /// The step is smaller than one tick.
    GridStep,
    /// The lot factor is not positive.
    GridFactor,
    /// A stop or target distance is not positive.
    GridBracket,
    /// A level's lots outside the broker's limits; the level counts from one.
    GridVolume(usize),
    /// A level would fall at or below zero.
    GridBelowZero,
    /// A level's stop or target falls at or below zero; the level counts from one.
    GridSide(usize),
}

fn clean(value: f64) -> f64 {
    (value * 1e10).round() / 1e10
}

/// Lots on the broker's grid, or nothing when they fall below its minimum.
pub fn snap_lots(lots: f64, spec: &Spec, floor: bool) -> Option<f64> {
    if !lots.is_finite() || spec.lot_step <= 0.0 {
        return None;
    }
    let steps = lots / spec.lot_step;
    let steps = if floor {
        (steps + EPSILON).floor()
    } else {
        steps.round()
    };
    let bounded = clean(steps * spec.lot_step).min(spec.max_lot);
    (bounded >= spec.min_lot - EPSILON).then_some((bounded * 1e8).round() / 1e8)
}

/// Which way a price is moved onto the tick grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    /// Up.
    Up,
    /// Down.
    Down,
    /// To the nearest tick.
    Nearest,
}

/// A price on the tick grid.
pub fn snap_price(price: f64, tick_size: f64, round: Round) -> f64 {
    if tick_size <= 0.0 {
        return price;
    }
    let steps = price / tick_size;
    let steps = match round {
        Round::Up => (steps - EPSILON).ceil(),
        Round::Down => (steps + EPSILON).floor(),
        Round::Nearest => steps.round(),
    };
    let decimals = ((-tick_size.log10()).ceil() + 2.0).clamp(0.0, 10.0) as i32;
    let scale = 10f64.powi(decimals);
    (steps * tick_size * scale).round() / scale
}

/// Market, limit or stop for a level, against the side of the market it would fill on.
pub fn smart_kind(buy: bool, price: f64, bid: f64, ask: f64, tick_size: f64) -> Kind {
    let reference = if buy { ask } else { bid };
    if (price - reference).abs() <= tick_size / 2.0 + EPSILON {
        return Kind::Market;
    }
    match (buy, price < reference) {
        (true, true) | (false, false) => Kind::Limit,
        _ => Kind::Stop,
    }
}

/// Money lost at the stop for these lots.
pub fn risk_at(entry: f64, stop: f64, lots: f64, spec: &Spec) -> f64 {
    (entry - stop).abs() * lots * spec.value_per_price
}

/// Money made (or lost, below zero) if the price goes from the entry to the level.
pub fn profit_at(buy: bool, entry: f64, level: f64, lots: f64, spec: &Spec) -> f64 {
    let sign = if buy { 1.0 } else { -1.0 };
    (level - entry) * sign * lots * spec.value_per_price
}

/// Lots so that the stop loses no more than `risk`, and what it then loses.
pub fn lots_for_risk(
    risk: f64,
    entry: f64,
    stop: f64,
    spec: &Spec,
) -> Result<(f64, f64), PlanError> {
    if !(risk.is_finite() && risk > 0.0) {
        return Err(PlanError::NoRisk);
    }
    if !(entry > 0.0 && stop > 0.0) {
        return Err(PlanError::NoPrices);
    }
    let per_lot = (entry - stop).abs() * spec.value_per_price;
    if (entry - stop).abs() < spec.tick_size / 2.0 || per_lot <= 0.0 {
        return Err(PlanError::StopAtEntry);
    }
    let lots =
        snap_lots((risk / per_lot).min(spec.max_lot), spec, true).ok_or(PlanError::RiskTooSmall)?;
    Ok((
        lots,
        (risk_at(entry, stop, lots, spec) * 100.0).round() / 100.0,
    ))
}

/// The stop for these lots so that it loses no more than `risk`, and what it then loses.
pub fn stop_for_risk(
    risk: f64,
    entry: f64,
    lots: f64,
    buy: bool,
    spec: &Spec,
) -> Result<(f64, f64), PlanError> {
    if !(risk > 0.0 && lots > 0.0 && entry > 0.0) {
        return Err(PlanError::NoRisk);
    }
    let distance = risk / (lots * spec.value_per_price);
    if distance < spec.tick_size - EPSILON {
        return Err(PlanError::RiskTooSmall);
    }
    // Towards the entry, so rounding never loses more.
    let stop = match buy {
        true => snap_price(entry - distance, spec.tick_size, Round::Up),
        false => snap_price(entry + distance, spec.tick_size, Round::Down),
    };
    if stop <= 0.0 || (entry - stop).abs() < spec.tick_size / 2.0 {
        return Err(PlanError::RiskTooSmall);
    }
    Ok((
        stop,
        (risk_at(entry, stop, lots, spec) * 100.0).round() / 100.0,
    ))
}

/// What a grid asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    /// Buys step down from the start; otherwise sells step up.
    pub buy: bool,
    /// Price of the first level.
    pub start: f64,
    /// Number of levels.
    pub count: usize,
    /// Price between two levels.
    pub step: f64,
    /// Lots of the first level.
    pub base_lots: f64,
    /// Lots of level i are `base × factor^i`.
    pub factor: f64,
    /// Stop loss and take profit as distances from each level's entry.
    pub stop_offset: Option<f64>,
    /// Take profit as a distance from each level's entry.
    pub target_offset: Option<f64>,
}

/// One order of a grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    /// How it is placed.
    pub kind: Kind,
    /// Its price.
    pub price: f64,
    /// Its lots.
    pub lots: f64,
    /// Its stop loss, if any.
    pub stop_loss: Option<f64>,
    /// Its take profit, if any.
    pub take_profit: Option<f64>,
}

/// The orders a grid places.
#[derive(Clone, Debug, PartialEq)]
pub struct GridPlan {
    /// The orders, from the start out.
    pub legs: Vec<Leg>,
    /// Lots of every order together.
    pub total_lots: f64,
    /// Average entry price, weighted by lots.
    pub average: f64,
    /// Money lost if every level fills and stops out, when all have a stop.
    pub risk: Option<f64>,
}

/// A ladder of orders: buys step down from the start and sells up, like limit orders.
pub fn build_grid(grid: &Grid, bid: f64, ask: f64, spec: &Spec) -> Result<GridPlan, PlanError> {
    if !(1..=MAX_GRID_LEGS).contains(&grid.count) {
        return Err(PlanError::GridCount);
    }
    if !(grid.start.is_finite() && grid.start > 0.0) {
        return Err(PlanError::GridStart);
    }
    let step = grid.step.abs();
    if grid.count > 1 && step < spec.tick_size - EPSILON {
        return Err(PlanError::GridStep);
    }
    if !(grid.factor.is_finite() && grid.factor > 0.0) {
        return Err(PlanError::GridFactor);
    }
    for offset in [grid.stop_offset, grid.target_offset].into_iter().flatten() {
        if !(offset.is_finite() && offset > 0.0) {
            return Err(PlanError::GridBracket);
        }
    }
    let sign = if grid.buy { -1.0 } else { 1.0 };
    let mut legs = Vec::with_capacity(grid.count);
    for index in 0..grid.count {
        let price = snap_price(
            grid.start + sign * step * index as f64,
            spec.tick_size,
            Round::Nearest,
        );
        if price <= 0.0 {
            return Err(PlanError::GridBelowZero);
        }
        let raw = grid.base_lots * grid.factor.powi(index as i32);
        let lots = snap_lots(raw, spec, false)
            .filter(|_| raw <= spec.max_lot + EPSILON)
            .ok_or(PlanError::GridVolume(index + 1))?;
        let kind = smart_kind(grid.buy, price, bid, ask, spec.tick_size);
        let entry = match (kind, grid.buy) {
            (Kind::Market, true) => ask,
            (Kind::Market, false) => bid,
            _ => price,
        };
        let away = |offset: f64, below: bool| {
            let level = entry + if below { -offset } else { offset };
            snap_price(level, spec.tick_size, Round::Nearest)
        };
        let stop_loss = grid.stop_offset.map(|offset| away(offset, grid.buy));
        let take_profit = grid.target_offset.map(|offset| away(offset, !grid.buy));
        if stop_loss.is_some_and(|stop| stop <= 0.0) || take_profit.is_some_and(|one| one <= 0.0) {
            return Err(PlanError::GridSide(index + 1));
        }
        legs.push(Leg {
            kind,
            price: entry,
            lots,
            stop_loss,
            take_profit,
        });
    }
    let total_lots = (legs.iter().map(|leg| leg.lots).sum::<f64>() * 1e8).round() / 1e8;
    let average = legs.iter().map(|leg| leg.price * leg.lots).sum::<f64>() / total_lots;
    let average = snap_price(average, spec.tick_size / 10.0, Round::Nearest);
    let risk = legs
        .iter()
        .map(|leg| Some(risk_at(leg.price, leg.stop_loss?, leg.lots, spec)))
        .sum::<Option<f64>>()
        .map(|risk| (risk * 100.0).round() / 100.0);
    Ok(GridPlan {
        legs,
        total_lots,
        average,
        risk,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOLD: Spec = Spec {
        tick_size: 0.01,
        value_per_price: 100.0,
        min_lot: 0.01,
        lot_step: 0.01,
        max_lot: 100.0,
    };

    #[test]
    fn sizes_lots_and_stops_from_risk() {
        // 5.00 away at 100 per price per lot: 500 a lot, so 100 buys 0.2 lots.
        assert_eq!(
            lots_for_risk(100.0, 2000.0, 1995.0, &GOLD),
            Ok((0.2, 100.0))
        );
        assert_eq!(
            lots_for_risk(1.0, 2000.0, 1995.0, &GOLD),
            Err(PlanError::RiskTooSmall)
        );
        assert_eq!(
            lots_for_risk(100.0, 2000.0, 2000.0, &GOLD),
            Err(PlanError::StopAtEntry)
        );
        assert_eq!(
            stop_for_risk(100.0, 2000.0, 0.2, true, &GOLD),
            Ok((1995.0, 100.0))
        );
        assert_eq!(
            stop_for_risk(100.0, 2000.0, 0.2, false, &GOLD),
            Ok((2005.0, 100.0))
        );
        assert_eq!(profit_at(false, 2000.0, 1990.0, 0.1, &GOLD), 100.0);
    }

    #[test]
    fn builds_a_grid() {
        let grid = Grid {
            buy: true,
            start: 1999.0,
            count: 3,
            step: 2.0,
            base_lots: 0.01,
            factor: 2.0,
            stop_offset: Some(5.0),
            target_offset: None,
        };
        let plan = build_grid(&grid, 1999.9, 2000.0, &GOLD).expect("plans");
        let prices: Vec<f64> = plan.legs.iter().map(|leg| leg.price).collect();
        assert_eq!(prices, vec![1999.0, 1997.0, 1995.0]);
        assert_eq!(plan.legs[0].kind, Kind::Limit);
        assert_eq!(plan.legs[2].lots, 0.04);
        assert_eq!(plan.legs[1].stop_loss, Some(1992.0));
        assert_eq!(plan.total_lots, 0.07);
        assert_eq!(plan.risk, Some(35.0));
        let wrong = Grid { count: 0, ..grid };
        assert_eq!(
            build_grid(&wrong, 1.0, 1.0, &GOLD),
            Err(PlanError::GridCount)
        );
        assert_eq!(smart_kind(false, 1990.0, 1999.9, 2000.0, 0.01), Kind::Stop);
    }
}
