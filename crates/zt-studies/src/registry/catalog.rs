//! Built-in indicator catalog and lookup helpers.

use super::{lines, number, period, Definition, Kind, Place, Setting, DEVIATIONS, PINE};
use crate::market;

/// In the order of the list.
pub const ALL: &[Definition] = &[
    lines(
        "builtin.sma",
        "SMA",
        Place::Chart,
        &[period("period", "period", 20.0)],
        &[("SMA", "#006fee")],
    ),
    lines(
        "builtin.ema",
        "EMA",
        Place::Chart,
        &[period("period", "period", 50.0)],
        &[("EMA", "#f59e0b")],
    ),
    lines(
        "builtin.vwap",
        "VWAP",
        Place::Chart,
        &[],
        &[("VWAP", "#a855f7")],
    ),
    lines(
        "builtin.bollinger",
        "Bollinger Bands",
        Place::Chart,
        &[period("period", "period", 20.0), DEVIATIONS],
        &[
            ("upper", "#14b8a6"),
            ("middle", "#14b8a6"),
            ("lower", "#14b8a6"),
        ],
    ),
    lines(
        "builtin.rsi",
        "RSI",
        Place::Pane,
        &[period("period", "period", 14.0)],
        &[("RSI", "#a855f7")],
    ),
    lines(
        "builtin.atr",
        "ATR",
        Place::Pane,
        &[period("period", "period", 14.0)],
        &[("ATR", "#f59e0b")],
    ),
    lines(
        "builtin.macd",
        "MACD",
        Place::Pane,
        &[
            period("fast", "fast", 12.0),
            period("slow", "slow", 26.0),
            period("signal", "signal", 9.0),
        ],
        &[
            ("macd", "#006fee"),
            ("signal", "#f59e0b"),
            ("histogram", "#14b8a6"),
        ],
    ),
    lines(
        "builtin.stochastic",
        "Stochastic",
        Place::Pane,
        &[
            period("period", "period", 14.0),
            period("smoothing", "smoothing", 3.0),
        ],
        &[("k", "#006fee"), ("d", "#f59e0b")],
    ),
    lines(
        "builtin.wma",
        "WMA",
        Place::Chart,
        &[period("period", "period", 20.0)],
        &[("WMA", "#22c55e")],
    ),
    lines(
        "builtin.hma",
        "Hull MA",
        Place::Chart,
        &[period("period", "period", 21.0)],
        &[("HMA", "#ec4899")],
    ),
    lines(
        "builtin.keltner",
        "Keltner Channels",
        Place::Chart,
        &[
            period("period", "period", 20.0),
            number("multiplier", 2.0, 0.1, 20.0),
        ],
        &[
            ("upper", "#0ea5e9"),
            ("middle", "#0ea5e9"),
            ("lower", "#0ea5e9"),
        ],
    ),
    lines(
        "builtin.donchian",
        "Donchian Channels",
        Place::Chart,
        &[period("period", "period", 20.0)],
        &[
            ("upper", "#2563eb"),
            ("middle", "#f59e0b"),
            ("lower", "#2563eb"),
        ],
    ),
    lines(
        "builtin.ichimoku",
        "Ichimoku Cloud",
        Place::Chart,
        &[
            period("conversion", "conversion", 9.0),
            period("base", "base", 26.0),
            period("span", "span", 52.0),
        ],
        &[
            ("conversion", "#2962ff"),
            ("base", "#b71c1c"),
            ("leadA", "#43a047"),
            ("leadB", "#f23645"),
            ("lagging", "#7e57c2"),
        ],
    ),
    lines(
        "builtin.sar",
        "Parabolic SAR",
        Place::Chart,
        &[
            number("step", 0.02, 0.001, 1.0),
            number("maximum", 0.2, 0.01, 1.0),
        ],
        &[("SAR", "#2962ff")],
    ),
    lines(
        "builtin.supertrend",
        "Supertrend",
        Place::Chart,
        &[
            period("period", "period", 10.0),
            number("multiplier", 3.0, 0.1, 20.0),
        ],
        &[("Supertrend", "#16a34a")],
    ),
    lines(
        "builtin.cci",
        "CCI",
        Place::Pane,
        &[period("period", "period", 20.0)],
        &[("CCI", "#2962ff")],
    ),
    lines(
        "builtin.williams",
        "Williams %R",
        Place::Pane,
        &[period("period", "period", 14.0)],
        &[("%R", "#7e57c2")],
    ),
    lines(
        "builtin.adx",
        "ADX / DMI",
        Place::Pane,
        &[period("period", "period", 14.0)],
        &[("+DI", "#16a34a"), ("-DI", "#dc2626"), ("ADX", "#f59e0b")],
    ),
    lines(
        "builtin.mfi",
        "Money Flow Index",
        Place::Pane,
        &[period("period", "period", 14.0)],
        &[("MFI", "#7e57c2")],
    ),
    lines(
        "builtin.obv",
        "On Balance Volume",
        Place::Pane,
        &[],
        &[("OBV", "#2962ff")],
    ),
    lines(
        "builtin.roc",
        "Rate of Change",
        Place::Pane,
        &[period("period", "period", 9.0)],
        &[("ROC", "#2962ff")],
    ),
    lines(
        "builtin.momentum",
        "Momentum",
        Place::Pane,
        &[period("period", "period", 10.0)],
        &[("Momentum", "#0ea5e9")],
    ),
    market::trendlines::DEFINITION,
    market::structure::DEFINITION,
    market::watch::DEFINITION,
    PINE,
    market::ict::DEFINITIONS[0],
    market::ict::DEFINITIONS[1],
    market::ict::DEFINITIONS[2],
    market::ict::DEFINITIONS[3],
    market::ict::DEFINITIONS[4],
    market::ict::DEFINITIONS[5],
    market::ict::DEFINITIONS[6],
    market::ict::DEFINITIONS[7],
    market::ict::DEFINITIONS[8],
    market::ict::DEFINITIONS[9],
    market::ict::DEFINITIONS[10],
    market::ict::DEFINITIONS[11],
    market::ict::DEFINITIONS[12],
    market::ict::DEFINITIONS[13],
    market::ict::DEFINITIONS[14],
    market::ict::DEFINITIONS[15],
    market::ict::DEFINITIONS[16],
    market::ict::DEFINITIONS[17],
];

/// Whether it is offered in the list for new ones. Studies of one school of trading (ICT,
/// automatic trend lines, market structure) stay known so saved charts keep them, but a fresh
/// app offers the standard ones.
pub fn offered(definition: &Definition) -> bool {
    !matches!(
        definition.kind,
        Kind::Ict | Kind::Trendlines | Kind::MarketStructure | Kind::Pine
    )
}

/// The definition with this id, if the app knows it.
pub fn definition(id: &str) -> Option<&'static Definition> {
    ALL.iter().find(|one| one.id == id)
}

/// The dictionary name of one word of the list of an input with this key.
pub fn choice_label(key: &str, word: &str) -> Option<&'static str> {
    let inputs = ALL.iter().flat_map(|one| one.inputs);
    inputs.filter(|one| one.key == key).find_map(|input| {
        let Setting::Choice { all, names, .. } = input.setting else {
            return None;
        };
        let place = all.iter().position(|one| *one == word)?;
        names.get(place).copied()
    })
}
