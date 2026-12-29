//! Market structure on closed candles: a close beyond the last swing continues the trend (MSB,
//! BOS) or turns it (MSS, CHoCH). Filters only hide a turn; the direction still changes.
use super::{
    colour, list, number,
    series::{atr, confirmed_pivot, Direction, Pivot},
    switch, Dash, Line, Scene, Spot, Words, DASHES, DETECTION, VISUALS,
};
use crate::{Definition, Indicator, Input, Kind, Place, Setting};
use std::collections::HashSet;
use zt_core::market::Candle;

/// A close beyond a swing: the trend continued or turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Break {
    /// Index of the candle that closed beyond the swing.
    pub index: usize,
    /// The swing it closed beyond.
    pub anchor: Pivot,
    /// 1 up, -1 down.
    pub direction: Direction,
    /// Turned the trend (MSS) rather than continued it (MSB).
    pub turn: bool,
}

/// What can be set, as the old app has it.
pub struct Rules {
    /// Candles on each side that make a swing.
    pub length: usize,
    /// How far, in ATRs, the close must pass the swing.
    pub buffer: f64,
    /// Least body size, in ATRs, for a displacement candle.
    pub body: f64,
    /// Least body-to-range ratio for a displacement candle.
    pub ratio: f64,
    /// Candles in which a sweep of liquidity counts before a turn.
    pub sweep_window: usize,
    /// A turn shows only after a sweep.
    pub require_sweep: bool,
    /// Internal structure (the nearer swings) rather than external.
    pub internal: bool,
    /// A turn needs a displacement candle, not only a close.
    pub displacement: bool,
}

impl Rules {
    /// The settings saved in this indicator.
    pub fn of(one: &Indicator) -> Self {
        Self {
            length: one.number("pivotLength").round() as usize,
            buffer: one.number("breakBuffer"),
            body: one.number("displacementAtr"),
            ratio: one.number("bodyRatio"),
            sweep_window: one.number("sweepWindow").round() as usize,
            require_sweep: one.flag("requireSweep"),
            internal: one.word("structureMode") == "internal",
            displacement: one.word("mssConfirmation") != "close",
        }
    }
}

#[derive(Clone, Copy)]
struct Sweep {
    index: usize,
    target: Pivot,
}

/// The candle of the leg that turned before the break, not its last small swing.
fn leg_origin(
    candles: &[Candle],
    anchor: &Pivot,
    at: usize,
    side: Direction,
    fallback: Pivot,
) -> Pivot {
    let mut origin: Option<Pivot> = None;
    // Which of high and low came first in the breaking candle is unknown; it is left out.
    let between = candles.iter().enumerate().take(at).skip(anchor.index + 1);
    for (index, candle) in between {
        let price = if side == 1 { candle.low } else { candle.high };
        if origin.is_none_or(|one| (price - one.price) * f64::from(side) <= 0.0) {
            origin = Some(Pivot {
                index,
                price,
                confirmed_at: at,
            });
        }
    }
    origin.unwrap_or(fallback)
}

/// The breaks of structure in these candles, oldest first.
pub fn breaks(candles: &[Candle], rules: &Rules) -> Vec<Break> {
    let atr = atr(candles, 14);
    let mut events = Vec::new();
    let mut used: HashSet<(Direction, usize)> = HashSet::new();
    let mut direction: Direction = 0;
    let (mut high, mut low): (Option<Pivot>, Option<Pivot>) = (None, None);
    let (mut upper, mut lower): (Option<Pivot>, Option<Pivot>) = (None, None);
    let mut extreme: Option<(usize, f64)> = None;
    let (mut swept_high, mut swept_low): (Option<Sweep>, Option<Sweep>) = (None, None);
    for (index, bar) in candles.iter().enumerate() {
        let next_high = confirmed_pivot(candles, index, rules.length, 1);
        let next_low = confirmed_pivot(candles, index, rules.length, -1);
        high = next_high.or(high);
        low = next_low.or(low);
        if direction == 0 || rules.internal {
            (upper, lower) = (high, low);
        } else if let Some((at, price)) = extreme {
            let reach = if direction == 1 { bar.high } else { bar.low };
            if (reach - price) * f64::from(direction) >= 0.0 {
                extreme = Some((index, reach));
            }
            // Only the swing at the end of the leg counts, not a smaller one inside it.
            let end = extreme.map_or(at, |(at, _)| at);
            if direction == 1 && next_high.is_some_and(|one| one.index == end) {
                upper = next_high;
            } else if direction == -1 && next_low.is_some_and(|one| one.index == end) {
                lower = next_low;
            }
        }
        if let (Some(top), Some(bottom)) = (upper, lower) {
            if bar.high > top.price && bar.close <= top.price {
                swept_high = Some(Sweep {
                    index,
                    target: bottom,
                });
            }
            if bar.low < bottom.price && bar.close >= bottom.price {
                swept_low = Some(Sweep { index, target: top });
            }
        }
        for side in [1, -1] {
            let target = if side == 1 { upper } else { lower };
            let Some(target) = target.filter(|one| one.confirmed_at <= index) else {
                continue;
            };
            // The buffer is that of when the level was known, so a later calmer market does not
            // make an old close a new break.
            let level_atr = atr[target.confirmed_at.saturating_sub(1)];
            let threshold = target.price + f64::from(side) * level_atr * rules.buffer;
            if used.contains(&(side, target.index))
                || (bar.close - threshold) * f64::from(side) <= 0.0
            {
                continue;
            }
            used.insert((side, target.index));
            let turn = direction != 0 && direction != side;
            let volatility = atr[index.saturating_sub(1)].max(f64::EPSILON);
            let body = (bar.close - bar.open).abs();
            let ratio = body / (bar.high - bar.low).max(f64::EPSILON);
            let sweep = if side == 1 { swept_low } else { swept_high };
            let swept = sweep.is_some_and(|one| {
                one.index < index
                    && index - one.index <= rules.sweep_window
                    && one.target.index == target.index
            });
            let strong = (bar.close - bar.open) * f64::from(side) > 0.0
                && body / volatility >= rules.body
                && ratio >= rules.ratio;
            let shown =
                !turn || ((!rules.displacement || strong) && (!rules.require_sweep || swept));
            if shown {
                events.push(Break {
                    index,
                    anchor: target,
                    direction: side,
                    turn,
                });
            }
            let fallback = if side == 1 { low } else { high };
            let origin = leg_origin(candles, &target, index, side, fallback.unwrap_or(target));
            direction = side;
            upper = (side == -1).then_some(origin);
            lower = (side == 1).then_some(origin);
            extreme = Some((index, if side == 1 { bar.high } else { bar.low }));
            (swept_high, swept_low) = (None, None);
            break;
        }
    }
    events
}

/// What the market structure study draws over these candles.
pub fn scene(candles: &[Candle], one: &Indicator) -> Scene {
    let mut scene = Scene::default();
    let shown = breaks(candles, &Rules::of(one));
    let shown: Vec<&Break> = shown
        .iter()
        .filter(|event| one.flag(if event.turn { "showMss" } else { "showMsb" }))
        .collect();
    let keep = one.number("maxEvents").round() as usize;
    let opacity = one.number("lineOpacity") / 100.0;
    for event in &shown[shown.len().saturating_sub(keep)..] {
        let mut ink = one.ink(if event.direction == 1 {
            "bullColor"
        } else {
            "bearColor"
        });
        let kind = if event.turn { "mss" } else { "msb" };
        let (from, to) = (event.anchor.index as f64, event.index as f64);
        let price = event.anchor.price;
        if one.flag("showLines") {
            let mut line = ink;
            line[3] *= opacity as f32;
            let dash = Dash::read(one.word(&format!("{kind}LineStyle")));
            scene.lines.push(Line {
                from: Spot { bar: from, price },
                to: Spot { bar: to, price },
                colour: line,
                width: one.number(&format!("{kind}LineWidth")),
                dash: dash.unwrap_or(if event.turn {
                    Dash::Solid
                } else {
                    Dash::Dashed
                }),
            });
        }
        if one.flag("showLabels") {
            let bar = match one.word("textPosition") {
                "start" => from,
                "end" => to,
                _ => (from + to) * 0.5,
            };
            let away = one.number("textOffset");
            let side = match one.word("textSide") {
                "above" => -1.0,
                "below" => 1.0,
                _ => -f64::from(event.direction),
            };
            if !one.flag("textUseDirectionColor") {
                ink = one.ink("textColor");
            }
            let text: String = one.word(&format!("{kind}Text")).chars().take(40).collect();
            scene.words.push(Words {
                at: Spot { bar, price },
                text,
                colour: ink,
                size: one.number("textSize"),
                bold: one
                    .stored("textBold")
                    .and_then(|one| one.as_bool())
                    .unwrap_or(event.turn),
                align: 0.5,
                back: None,
                shift: (0.0, away * side),
            });
        }
    }
    scene
}

const fn whole(
    key: &'static str,
    label: &'static str,
    usual: f64,
    least: f64,
    most: f64,
    group: &'static str,
) -> Input {
    let mut input = number(key, label, usual, least, most, group);
    if let Setting::Number {
        usual, least, most, ..
    } = input.setting
    {
        input.setting = Setting::Number {
            usual,
            least,
            most,
            whole: true,
        };
    }
    input
}

const SCOPE: (&[&str], &[&str]) = (
    &["internal", "swing"],
    &["studyInternalSwings", "studyExternalSwingStructure"],
);
const CONFIRMATION: (&[&str], &[&str]) = (
    &["close", "displacement"],
    &["studyCloseBeyondStructure", "studyCloseWithDisplacement"],
);
const ANCHOR: (&[&str], &[&str]) = (
    &["start", "middle", "end"],
    &["studySwingAnchor", "studyMiddleAnchor", "studyBreakCandle"],
);
const SIDE: (&[&str], &[&str]) = (
    &["auto", "above", "below"],
    &["studyByDirection", "studyAboveLine", "studyBelowLine"],
);

/// The market structure study.
pub const DEFINITION: Definition = Definition {
    id: "ict.market-structure",
    name: "ICT · Market Structure (MSS / MSB)",
    version: 1,
    place: Place::Chart,
    kind: Kind::MarketStructure,
    lines: &[],
    alone: false,
    inputs: &[
        list(
            "structureMode",
            "studyStructureMode",
            "internal",
            SCOPE,
            DETECTION,
        ),
        list(
            "mssConfirmation",
            "studyMssConfirmation",
            "close",
            CONFIRMATION,
            DETECTION,
        ),
        whole("pivotLength", "studyPivotLength", 3.0, 1.0, 50.0, DETECTION),
        number("breakBuffer", "studyBreakBuffer", 0.05, 0.0, 3.0, DETECTION),
        number(
            "displacementAtr",
            "studyDisplacement",
            0.6,
            0.0,
            5.0,
            DETECTION,
        ),
        number("bodyRatio", "studyBodyRatio", 0.55, 0.0, 1.0, DETECTION),
        switch("requireSweep", "studyRequireSweep", false, DETECTION),
        whole(
            "sweepWindow",
            "studySweepWindow",
            20.0,
            1.0,
            200.0,
            DETECTION,
        ),
        switch("showMss", "studyShowMss", true, VISUALS),
        switch("showMsb", "studyShowMsb", true, VISUALS),
        switch("showLabels", "studyShowLabels", true, VISUALS),
        switch("showLines", "studyShowLines", true, VISUALS),
        whole("maxEvents", "studyMaxEvents", 50.0, 1.0, 200.0, VISUALS),
        whole("mssLineWidth", "studyMssLineWidth", 1.0, 1.0, 4.0, VISUALS),
        whole("msbLineWidth", "studyMsbLineWidth", 1.0, 1.0, 4.0, VISUALS),
        list(
            "mssLineStyle",
            "studyMssLineStyle",
            "solid",
            DASHES,
            VISUALS,
        ),
        list(
            "msbLineStyle",
            "studyMsbLineStyle",
            "solid",
            DASHES,
            VISUALS,
        ),
        number(
            "lineOpacity",
            "studyLineOpacity",
            100.0,
            5.0,
            100.0,
            VISUALS,
        ),
        Input {
            key: "mssText",
            label: "studyMssText",
            group: VISUALS,
            setting: Setting::Words("MSS"),
        },
        Input {
            key: "msbText",
            label: "studyMsbText",
            group: VISUALS,
            setting: Setting::Words("MSB"),
        },
        number("textSize", "studyTextSize", 8.0, 8.0, 28.0, VISUALS),
        switch("textBold", "studyTextBold", false, VISUALS),
        switch(
            "textUseDirectionColor",
            "studyTextDirectionColor",
            true,
            VISUALS,
        ),
        colour("textColor", "studyTextColor", "#96969f"),
        list(
            "textPosition",
            "studyTextPosition",
            "middle",
            ANCHOR,
            VISUALS,
        ),
        list("textSide", "studyTextSide", "auto", SIDE, VISUALS),
        number("textOffset", "studyTextOffset", 9.0, 0.0, 60.0, VISUALS),
        colour("bullColor", "studyBullColor", "#089981"),
        colour("bearColor", "studyBearColor", "#f23645"),
    ],
};

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::Indicator;
    use zt_core::{layout::Ids, market::UtcSeconds};

    fn candle(at: usize, open: f64, close: f64) -> Candle {
        Candle {
            time: UtcSeconds::new(60 + at as i64 * 60).unwrap(),
            open,
            high: open.max(close) + 0.2,
            low: open.min(close) - 0.2,
            close,
            volume: 1.0,
        }
    }

    /// Up to a high, down, up beyond it, then down below the low of the last leg.
    fn path() -> Vec<Candle> {
        let closes = [
            10.0, 11.0, 12.0, 13.0, 14.0, 13.0, 12.0, 11.0, 10.5, 11.5, 12.5, 13.5, 14.5, 15.5,
            16.0, 15.0, 14.0, 13.0, 12.0, 11.0, 10.0, 9.0, 8.0, 7.0,
        ];
        let mut open = 10.0;
        let mut all = Vec::new();
        for (at, close) in closes.into_iter().enumerate() {
            all.push(candle(at, open, close));
            open = close;
        }
        all
    }

    #[test]
    fn a_continuation_and_a_turn_are_found() {
        let one = Indicator::new(&DEFINITION, &mut Ids::new(1));
        let found = breaks(&path(), &Rules::of(&one));
        let kinds: Vec<(Direction, bool)> =
            found.iter().map(|one| (one.direction, one.turn)).collect();
        assert_eq!(kinds, [(1, false), (-1, true)]);
        assert!((found[0].anchor.price - 14.2).abs() < 1e-9);
        let scene = scene(&path(), &one);
        assert_eq!((scene.lines.len(), scene.words.len()), (2, 2));
        assert_eq!(scene.words[1].text, "MSS");
    }

    #[test]
    fn the_breaks_are_those_of_the_old_app() {
        let cases = [
        ("internal", "close", "17C+7 23T-13 39C-29 46T+34 61C+52 70T-57 83C-76 93T+81 105C+100 118T-102 128C-121 141T+126 151C+144 174T-168 196T+192 220T-213 243T+237 266T-257 290T+281 313T-305 336T+326 353C+344 360T-349 375C-367 384T+373 397C+392"),
        ("internal", "displacement", "17C+7 23T-13 39C-29 46T+34 61C+52 70T-57 83C-76 93T+81 105C+100 118T-102 128C-121 151C+144 174T-168 243T+237 266T-257 290T+281 313T-305 336T+326 353C+344 360T-349 375C-367 384T+373 397C+392"),
        ("swing", "close", "17C+7 23T-13 39C-29 46T+34 61C+52 70T-57 83C-76 93T+81 105C+100 118T-102 128C-121 141T+126 151C+144 174T-149 203T+159 250C+204 353C+344 360T-349 375C-367 384T+373 397C+392"),
        ("swing", "displacement", "17C+7 23T-13 39C-29 46T+34 61C+52 70T-57 83C-76 93T+81 105C+100 118T-102 128C-121 151C+144 174T-149 250C+204 353C+344 360T-349 375C-367 384T+373 397C+392"),
        ];
        let candles = crate::market::waves();
        for (mode, confirmation, expected) in cases {
            let mut one = Indicator::new(&DEFINITION, &mut Ids::new(1));
            one.put("inputs", "structureMode", mode.into());
            one.put("inputs", "mssConfirmation", confirmation.into());
            let found = breaks(&candles, &Rules::of(&one));
            let words: Vec<String> = found
                .iter()
                .map(|one| {
                    let kind = if one.turn { 'T' } else { 'C' };
                    let way = if one.direction > 0 { '+' } else { '-' };
                    format!("{}{kind}{way}{}", one.index, one.anchor.index)
                })
                .collect();
            assert_eq!(words.join(" "), expected, "{mode} {confirmation}");
        }
    }
}
