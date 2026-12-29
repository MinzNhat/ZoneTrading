//! Trendlines between confirmed swings, adapted like the old app from the user-supplied
//! Trendline Architect (Quantum Algo): checked geometry, no near copies, touches that confirm a
//! line, graded breaks, retests and a channel of two lines that run alike.
use super::{
    colour, list, number,
    series::{atr, confirmed_pivot, Direction, Pivot},
    switch, Dash, Field, Line, Scene, Spot, Words, DASHES, DETECTION, LIFECYCLE, VISUALS,
};
use crate::{Definition, Indicator, Kind, Place};
use zt_core::market::Candle;

/// Where a trendline is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Not touched enough yet.
    Forming,
    /// Touched enough: a trendline.
    Confirmed,
    /// Closed through.
    Broken,
}

impl Stage {
    fn key(self) -> &'static str {
        match self {
            Self::Forming => "forming",
            Self::Confirmed => "confirmed",
            Self::Broken => "broken",
        }
    }
}

/// A trendline from a swing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trendline {
    /// The swing it starts at.
    pub anchor: Pivot,
    /// Price change per bar.
    pub slope: f64,
    /// 1 below the price (support), -1 above it.
    pub side: Direction,
    /// Times the price touched it.
    pub touches: u32,
    /// Where it is in its life.
    pub stage: Stage,
    born: usize,
    broke_at: Option<usize>,
    /// Bar index where it is drawn to.
    pub end: usize,
}

impl Trendline {
    /// Price of the line at this bar place.
    pub fn price(&self, index: f64) -> f64 {
        self.anchor.price + self.slope * (index - self.anchor.index as f64)
    }
}

/// What price did at a trendline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// Came back to it and held.
    Touch,
    /// Closed through it; the letter grades the break, `A` the strongest.
    Break(char),
    /// Came back to it after a break.
    Retest,
}

/// A signal at a trendline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    /// Index of the candle.
    pub index: usize,
    /// Price of the signal.
    pub price: f64,
    /// 1 up, -1 down.
    pub direction: Direction,
    /// What happened.
    pub signal: Signal,
}

/// What the trendline study found.
#[derive(Debug, Default)]
pub struct Found {
    /// Trendlines.
    pub lines: Vec<Trendline>,
    /// Signals, oldest first.
    pub events: Vec<Event>,
    /// Two lines that run alike, when they make a channel.
    pub channel: Option<(Trendline, Trendline)>,
}

/// How unusual the volume of a candle is against the fifty before it and itself.
fn volume_z(candles: &[Candle], index: usize) -> f64 {
    if index < 49 {
        return 0.0;
    }
    let values: Vec<f64> = candles[index - 49..=index]
        .iter()
        .map(|one| one.volume)
        .collect();
    let mean = values.iter().sum::<f64>() / 50.0;
    let variance = values.iter().map(|one| (one - mean).powi(2)).sum::<f64>() / 50.0;
    match variance > 0.0 {
        true => (candles[index].volume - mean) / variance.sqrt(),
        false => 0.0,
    }
}

/// The trendlines and signals of these candles with this indicator's settings.
pub fn find(candles: &[Candle], one: &Indicator) -> Found {
    let n = |key| one.number(key);
    let length = n("pivotLength").round() as usize;
    let (span, per_side, age, keep) =
        (n("maxSpan"), n("maxPerSide"), n("maxAge"), n("keepHistory"));
    let geometry = n("geometryTolerance");
    let (same_price, same_slope) = (n("duplicatePrice"), n("duplicateSlope"));
    let (touch, needed, buffer) = (n("touchTolerance"), n("touchesNeeded"), n("breakBuffer"));
    let (retest_window, extension) = (n("retestWindow"), n("extensionBars") as usize);
    let atr = atr(candles, 14);
    let mut active: Vec<Trendline> = Vec::new();
    let mut history: Vec<Trendline> = Vec::new();
    let mut events: Vec<Event> = Vec::new();
    let mut previous: [Option<Pivot>; 2] = [None, None];
    for (index, bar) in candles.iter().enumerate() {
        let volatility = atr[index];
        for side in [-1, 1] {
            let slot = usize::from(side == 1);
            let Some(pivot) = confirmed_pivot(candles, index, length, -side) else {
                continue;
            };
            let first = previous[slot].replace(pivot);
            // The average range of Pine is not there for the first 13 candles.
            let Some(first) = first.filter(|first| {
                let apart = pivot.index - first.index;
                index >= 13 && apart >= length && apart as f64 <= span
            }) else {
                continue;
            };
            let slope = (pivot.price - first.price) / (pivot.index - first.index) as f64;
            let line = Trendline {
                anchor: first,
                slope,
                side,
                touches: 2,
                stage: Stage::Forming,
                born: index,
                broke_at: None,
                end: index + extension,
            };
            let crossed = (first.index..=pivot.index).any(|at| {
                (candles[at].close - line.price(at as f64)) * f64::from(side)
                    < -volatility * geometry
            });
            let copy = active.iter().any(|other| {
                other.side == side
                    && other.stage != Stage::Broken
                    && (other.price(index as f64) - line.price(index as f64)).abs()
                        < volatility * same_price
                    && (other.slope - slope).abs() * 50.0 < volatility * same_slope
            });
            if crossed || copy {
                continue;
            }
            let mut same: Vec<usize> = (0..active.len())
                .filter(|at| active[*at].side == side && active[*at].stage != Stage::Broken)
                .collect();
            if same.len() as f64 >= per_side {
                same.sort_by(|a, b| {
                    let (a, b) = (&active[*a], &active[*b]);
                    (a.touches, a.anchor.index).cmp(&(b.touches, b.anchor.index))
                });
                active.remove(same[0]);
            }
            active.push(line);
        }
        for at in (0..active.len()).rev() {
            let line = &mut active[at];
            let before = line.stage;
            let price = line.price(index as f64);
            line.end = if one.flag("followCurrentBar") {
                index
            } else {
                line.born
            } + extension;
            let mut retire = false;
            let side = f64::from(line.side);
            if before != Stage::Broken {
                let extreme = if line.side == 1 { bar.low } else { bar.high };
                let touched = (extreme - price).abs() <= volatility * touch
                    && (bar.close - price) * side > 0.0;
                if touched {
                    line.touches += 1;
                    if f64::from(line.touches) >= needed {
                        events.push(Event {
                            index,
                            price,
                            direction: line.side,
                            signal: Signal::Touch,
                        });
                        line.stage = Stage::Confirmed;
                    }
                }
                if (bar.close - price) * side < -volatility * buffer {
                    if one.flag("confirmedBreakOnly") && before == Stage::Forming {
                        retire = true;
                    } else {
                        let into = (bar.close - price).abs() / volatility.max(f64::EPSILON);
                        let body =
                            (bar.close - bar.open).abs() / (bar.high - bar.low).max(f64::EPSILON);
                        let grade = 1
                            + u8::from(volume_z(candles, index) > 1.0)
                            + u8::from(into > 0.5)
                            + u8::from(body > 0.6);
                        let least = match one.word("minimumGrade") {
                            "A" => 4,
                            "C" => 1,
                            _ => 3,
                        };
                        if grade >= least {
                            let letter = match grade {
                                4.. => 'A',
                                3 => 'B',
                                _ => 'C',
                            };
                            events.push(Event {
                                index,
                                price: if line.side == -1 { bar.low } else { bar.high },
                                direction: -line.side,
                                signal: Signal::Break(letter),
                            });
                        }
                        line.stage = Stage::Broken;
                        line.broke_at = Some(index);
                    }
                }
                retire |= (index - line.anchor.index) as f64 > age;
            } else if let Some(broke) = line.broke_at {
                if (index - broke) as f64 > retest_window {
                    retire = true;
                } else {
                    let near = volatility * touch;
                    let retested = match line.side {
                        1 => bar.high >= price - near && bar.close < price,
                        _ => bar.low <= price + near && bar.close > price,
                    };
                    if retested {
                        events.push(Event {
                            index,
                            price: if line.side == -1 { bar.low } else { bar.high },
                            direction: -line.side,
                            signal: Signal::Retest,
                        });
                        retire = true;
                    }
                }
            }
            if retire {
                let mut gone = active.remove(at);
                // Its end stays where it was retired, never on later candles.
                gone.stage = Stage::Broken;
                history.push(gone);
                while history.len() as f64 > keep {
                    history.remove(0);
                }
            }
        }
    }
    let mut channel = None;
    let mut best = f64::INFINITY;
    let last = candles.len().saturating_sub(1) as f64;
    let safe = atr.last().copied().unwrap_or_default().max(f64::EPSILON);
    let open = |side: Direction| {
        active
            .iter()
            .filter(move |one| one.side == side && one.stage != Stage::Broken)
    };
    for support in open(1) {
        for resistance in open(-1) {
            let reference = support
                .slope
                .abs()
                .max(resistance.slope.abs())
                .max(safe * 0.01);
            let apart = (support.slope - resistance.slope).abs() / reference;
            if apart <= n("channelTolerance") / 100.0
                && apart < best
                && resistance.price(last) > support.price(last)
            {
                channel = Some((*support, *resistance));
                best = apart;
            }
        }
    }
    // Keeping none keeps them all, as in the old app.
    let newest = |all: Vec<Event>, keep: f64| {
        let keep = match keep.round() as usize {
            0 => all.len(),
            keep => keep,
        };
        all[all.len().saturating_sub(keep)..].to_vec()
    };
    let (touches, others): (Vec<Event>, Vec<Event>) = events
        .into_iter()
        .partition(|one| one.signal == Signal::Touch);
    let mut events = newest(touches, n("maxTouchDots"));
    events.extend(newest(others, n("maxSignals")));
    history.extend(active);
    Found {
        lines: history,
        events,
        channel,
    }
}

/// What the trendline study draws over these candles.
pub fn scene(candles: &[Candle], one: &Indicator) -> Scene {
    let found = find(candles, one);
    let mut scene = Scene::default();
    let shown = |line: &Trendline| {
        let side = if line.side == 1 {
            "showSupport"
        } else {
            "showResistance"
        };
        let stage = match line.stage {
            Stage::Forming => "showForming",
            Stage::Confirmed => "showConfirmed",
            Stage::Broken => "showBroken",
        };
        one.flag(side) && one.flag(stage)
    };
    let (support, resistance) = (one.ink("supportColor"), one.ink("resistanceColor"));
    for line in found.lines.iter().filter(|line| shown(line)) {
        let colour = match (line.stage, line.side) {
            (Stage::Broken, _) => one.ink("brokenColor"),
            (_, 1) => support,
            _ => resistance,
        };
        let key = line.stage.key();
        let end = Spot {
            bar: line.end as f64,
            price: line.price(line.end as f64),
        };
        scene.lines.push(Line {
            from: Spot {
                bar: line.anchor.index as f64,
                price: line.anchor.price,
            },
            to: end,
            colour,
            width: one.number(&format!("{key}Width")),
            dash: Dash::read(one.word(&format!("{key}Style"))).unwrap_or_default(),
        });
        if one.flag("showTouchCount") && f64::from(line.touches) >= one.number("touchesNeeded") {
            scene.words.push(Words {
                at: end,
                text: format!("×{}", line.touches),
                colour,
                size: 10.0,
                bold: false,
                align: 0.0,
                back: None,
                shift: (5.0, 0.0),
            });
        }
    }
    for event in &found.events {
        let key = match event.signal {
            Signal::Touch => "showTouches",
            Signal::Break(_) => "showBreakout",
            Signal::Retest => "showRetest",
        };
        if !one.flag(key) {
            continue;
        }
        let colour = match (event.signal, event.direction) {
            (Signal::Break('A'), _) => one.ink("breakColor"),
            (_, 1) => support,
            _ => resistance,
        };
        let text = match event.signal {
            Signal::Touch => "●".to_string(),
            Signal::Break(grade) => format!("B · {grade}"),
            Signal::Retest => "R".to_string(),
        };
        let size = if event.signal == Signal::Touch {
            8.0
        } else {
            10.0
        };
        let below = if event.direction == 1 { 11.0 } else { -11.0 };
        scene.words.push(Words {
            at: Spot {
                bar: event.index as f64,
                price: event.price,
            },
            text,
            colour,
            size,
            bold: true,
            align: 0.5,
            back: None,
            shift: (0.0, below),
        });
    }
    if let Some((lower, upper)) = found
        .channel
        .filter(|(a, b)| one.flag("showChannel") && shown(a) && shown(b))
    {
        let start = lower.anchor.index.max(upper.anchor.index) as f64;
        let end = lower.end.min(upper.end) as f64;
        let mut colour = one.ink("channelColor");
        colour[3] = 0x1a as f32 / 255.0;
        if end > start {
            let spot = |line: &Trendline, bar: f64| Spot {
                bar,
                price: line.price(bar),
            };
            scene.fields.push(Field {
                corners: vec![
                    spot(&lower, start),
                    spot(&lower, end),
                    spot(&upper, end),
                    spot(&upper, start),
                ],
                colour,
            });
        }
    }
    scene
}

const fn steps(
    key: &'static str,
    label: &'static str,
    usual: f64,
    least: f64,
    most: f64,
    group: &'static str,
) -> crate::Input {
    number(key, label, usual, least, most, group)
}

const GRADES: (&[&str], &[&str]) = (&["A", "B", "C"], &["A", "B", "C"]);

/// The trendline study.
pub const DEFINITION: Definition = Definition {
    id: "zonetrading.trendline-architect",
    name: "Trendline Architect · Quantum Algo",
    version: 1,
    place: Place::Chart,
    kind: Kind::Trendlines,
    lines: &[],
    alone: false,
    inputs: &[
        steps("pivotLength", "studyPivotLength", 8.0, 3.0, 30.0, DETECTION),
        steps("maxSpan", "studyMaxSpan", 150.0, 20.0, 300.0, DETECTION),
        steps("maxPerSide", "studyMaxPerSide", 3.0, 1.0, 5.0, DETECTION),
        steps("maxAge", "studyMaxAge", 250.0, 50.0, 500.0, DETECTION),
        steps("keepHistory", "studyKeepLines", 8.0, 0.0, 30.0, DETECTION),
        steps(
            "geometryTolerance",
            "studyGeometry",
            0.02,
            0.0,
            0.5,
            DETECTION,
        ),
        steps(
            "duplicatePrice",
            "studyDuplicatePrice",
            0.5,
            0.05,
            3.0,
            DETECTION,
        ),
        steps(
            "duplicateSlope",
            "studyDuplicateSlope",
            0.5,
            0.05,
            3.0,
            DETECTION,
        ),
        steps(
            "touchTolerance",
            "studyTouchTolerance",
            0.2,
            0.05,
            2.0,
            LIFECYCLE,
        ),
        steps(
            "touchesNeeded",
            "studyTouchesNeeded",
            3.0,
            3.0,
            6.0,
            LIFECYCLE,
        ),
        steps("breakBuffer", "studyBreakBuffer", 0.1, 0.0, 3.0, LIFECYCLE),
        steps(
            "retestWindow",
            "studyRetestWindow",
            30.0,
            5.0,
            100.0,
            LIFECYCLE,
        ),
        switch(
            "confirmedBreakOnly",
            "studyConfirmedLinesOnly",
            true,
            LIFECYCLE,
        ),
        list("minimumGrade", "studyMinimumGrade", "B", GRADES, LIFECYCLE),
        switch("showSupport", "studyShowSupport", true, VISUALS),
        switch("showResistance", "studyShowResistance", true, VISUALS),
        switch("showForming", "studyShowForming", true, VISUALS),
        switch("showConfirmed", "studyShowConfirmed", true, VISUALS),
        switch("showBroken", "studyShowBroken", true, VISUALS),
        switch("showTouches", "studyShowTouches", true, VISUALS),
        switch("showTouchCount", "studyShowTouchCount", true, VISUALS),
        switch("showBreakout", "studyShowBreakout", true, VISUALS),
        switch("showRetest", "studyShowRetest", true, VISUALS),
        switch("showChannel", "studyShowChannel", true, VISUALS),
        steps(
            "channelTolerance",
            "studyChannelTolerance",
            25.0,
            5.0,
            60.0,
            VISUALS,
        ),
        switch("followCurrentBar", "studyFollowCurrentBar", true, VISUALS),
        steps("extensionBars", "studyExtension", 6.0, 0.0, 300.0, VISUALS),
        steps(
            "maxTouchDots",
            "studyMaxTouchDots",
            30.0,
            0.0,
            80.0,
            VISUALS,
        ),
        steps("maxSignals", "studyMaxSignals", 10.0, 0.0, 40.0, VISUALS),
        steps("formingWidth", "studyFormingWidth", 1.0, 1.0, 4.0, VISUALS),
        list(
            "formingStyle",
            "studyFormingStyle",
            "dotted",
            DASHES,
            VISUALS,
        ),
        steps(
            "confirmedWidth",
            "studyConfirmedWidth",
            2.0,
            1.0,
            4.0,
            VISUALS,
        ),
        list(
            "confirmedStyle",
            "studyConfirmedStyle",
            "solid",
            DASHES,
            VISUALS,
        ),
        steps("brokenWidth", "studyBrokenWidth", 1.0, 1.0, 4.0, VISUALS),
        list("brokenStyle", "studyBrokenStyle", "dashed", DASHES, VISUALS),
        colour("supportColor", "studyBullColor", "#00a89d"),
        colour("resistanceColor", "studyBearColor", "#e8365f"),
        colour("breakColor", "studyGradeColor", "#d99b1e"),
        colour("brokenColor", "studyBrokenColor", "#5c6b80"),
        colour("channelColor", "studyChannelColor", "#d99b1e"),
    ],
};

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use zt_core::{layout::Ids, market::UtcSeconds};

    #[test]
    fn a_rising_market_has_support_lines() {
        let candles: Vec<Candle> = (0..200)
            .map(|at| {
                let wave = (at as f64 * 0.4).sin() * 3.0;
                let close = 100.0 + at as f64 * 0.2 + wave;
                let open = close - 0.5 * (at as f64 * 0.9).cos();
                Candle {
                    time: UtcSeconds::new(60 + at * 60).unwrap(),
                    open,
                    high: open.max(close) + 0.3,
                    low: open.min(close) - 0.3,
                    close,
                    volume: 1.0 + (at % 7) as f64,
                }
            })
            .collect();
        let one = Indicator::new(&DEFINITION, &mut Ids::new(1));
        let found = find(&candles, &one);
        assert!(found
            .lines
            .iter()
            .any(|line| line.side == 1 && line.slope > 0.0));
        let scene = scene(&candles, &one);
        assert!(!scene.lines.is_empty());
    }

    #[test]
    fn the_lines_are_those_of_the_old_app() {
        let candles = crate::market::waves();
        let found = find(&candles, &Indicator::new(&DEFINITION, &mut Ids::new(1)));
        let lines: Vec<String> = found
            .lines
            .iter()
            .map(|one| {
                let way = if one.side > 0 { '+' } else { '-' };
                let stage = &one.stage.key()[..1];
                format!(
                    "{way}{}/{stage}/{}/{}",
                    one.anchor.index, one.touches, one.end
                )
            })
            .collect();
        assert_eq!(lines.join(" "), "+227/b/2/271 -19/b/3/276 +42/b/4/299 +275/b/2/321 -310/b/2/340 +334/b/2/363 -251/b/6/364 +135/b/9/384 -204/c/7/405 +286/c/9/405");
        let events: Vec<String> = found
            .events
            .iter()
            .map(|one| match one.signal {
                Signal::Touch => format!("{}t", one.index),
                Signal::Break(grade) => format!("{}b{grade}", one.index),
                Signal::Retest => format!("{}r", one.index),
            })
            .collect();
        assert_eq!(events.join(" "), "89t 111t 133t 134t 226t 227t 228t 273t 275t 309t 310t 331t 332t 333t 334t 334t 342t 343t 354t 355t 356t 357t 376t 377t 378t 380t 399t 90bB 353bB 358r 378r");
        assert!(found.channel.is_none());
    }
}
