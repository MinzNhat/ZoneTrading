//! The inputs of the ICT modules, as the old app's `ict/inputs.ts` has them (derived from the
//! user-supplied ICT.pine, MPL-2.0). Made by a script from that file: keep its doc comments
//! when it is made again.
use super::super::VISUALS;
use crate::{Input, Setting, PARAMETERS};

/// The default value of one ICT input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Usual {
    /// A switch, on or off.
    On(bool),
    /// A number.
    Number(f64),
    /// A word or a colour.
    Word(&'static str),
}

/// Every input: its key, its usual value and the section it belongs to.
#[rustfmt::skip]
pub const ALL: &[(&str, Usual, &str)] = &[
    ("showSwingLines", Usual::On(true), "1. Swing High/Low (BSL / SSL)"),
    ("deleteSweptSwing", Usual::On(true), "1. Swing High/Low (BSL / SSL)"),
    ("liqPivotLookback", Usual::Number(10.0), "1. Swing High/Low (BSL / SSL)"),
    ("liqExtendBars", Usual::Number(15.0), "1. Swing High/Low (BSL / SSL)"),
    ("bslText", Usual::Word(""), "1. Swing High/Low (BSL / SSL)"),
    ("bslColor", Usual::Word("#000000"), "1. Swing High/Low (BSL / SSL)"),
    ("bslTextColor", Usual::Word("#000000"), "1. Swing High/Low (BSL / SSL)"),
    ("bslTextSizeOpt", Usual::Word("tiny"), "1. Swing High/Low (BSL / SSL)"),
    ("bslOffsetTicks", Usual::Number(5.0), "1. Swing High/Low (BSL / SSL)"),
    ("sslText", Usual::Word(""), "1. Swing High/Low (BSL / SSL)"),
    ("sslColor", Usual::Word("#000000"), "1. Swing High/Low (BSL / SSL)"),
    ("sslTextColor", Usual::Word("#000000"), "1. Swing High/Low (BSL / SSL)"),
    ("sslTextSizeOpt", Usual::Word("tiny"), "1. Swing High/Low (BSL / SSL)"),
    ("sslOffsetTicks", Usual::Number(-5.0), "1. Swing High/Low (BSL / SSL)"),
    ("swingLineStyleOpt", Usual::Word("─"), "1. Swing High/Low (BSL / SSL)"),
    ("swingLineWidth", Usual::Number(1.0), "1. Swing High/Low (BSL / SSL)"),
    ("showEqhl", Usual::On(false), "2. Equal High / Low (EQH / EQL)"),
    ("eqLookback", Usual::Number(5.0), "2. Equal High / Low (EQH / EQL)"),
    ("eqThreshold", Usual::Number(0.5), "2. Equal High / Low (EQH / EQL)"),
    ("eqhText", Usual::Word(""), "2. Equal High / Low (EQH / EQL)"),
    ("eqhColor", Usual::Word("#000000"), "2. Equal High / Low (EQH / EQL)"),
    ("eqhTextColor", Usual::Word("#000000"), "2. Equal High / Low (EQH / EQL)"),
    ("eqhOffsetTicks", Usual::Number(5.0), "2. Equal High / Low (EQH / EQL)"),
    ("eqlText", Usual::Word(""), "2. Equal High / Low (EQH / EQL)"),
    ("eqlColor", Usual::Word("#000000"), "2. Equal High / Low (EQH / EQL)"),
    ("eqlTextColor", Usual::Word("#000000"), "2. Equal High / Low (EQH / EQL)"),
    ("eqlOffsetTicks", Usual::Number(-5.0), "2. Equal High / Low (EQH / EQL)"),
    ("eqTextSizeOpt", Usual::Word("tiny"), "2. Equal High / Low (EQH / EQL)"),
    ("eqLineStyleOpt", Usual::Word("─"), "2. Equal High / Low (EQH / EQL)"),
    ("eqLineWidth", Usual::Number(1.0), "2. Equal High / Low (EQH / EQL)"),
    ("showPDH_L", Usual::On(true), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("pdhText", Usual::Word("PDH        "), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("pdhColor", Usual::Word("#000000"), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("pdlText", Usual::Word("PDL        "), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("pdlColor", Usual::Word("#000000"), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("showPWH_L", Usual::On(true), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("pwhText", Usual::Word("PWH        "), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("pwhColor", Usual::Word("#000000"), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("pwlText", Usual::Word("PWL        "), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("pwlColor", Usual::Word("#000000"), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("showPMH_L", Usual::On(false), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("pmhText", Usual::Word("PMH        "), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("pmhColor", Usual::Word("#000000"), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("pmlText", Usual::Word("PML        "), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("pmlColor", Usual::Word("#000000"), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("htfTextColor", Usual::Word("#000000"), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("htfTextSizeOpt", Usual::Word("tiny"), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("htfHighOffsetTicks", Usual::Number(5.0), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("htfLowOffsetTicks", Usual::Number(-5.0), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("htfExtendBars", Usual::Number(15.0), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("htfLineStyleOpt", Usual::Word("─"), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("htfLineWidth", Usual::Number(1.0), "3. HTF Liquidity (PDH/L, PWH/L, PMH/L)"),
    ("showSessLiqLines", Usual::On(true), "4. Recent 3-Sessions Liquidity Lines"),
    ("sessTimezoneOpt", Usual::Word("America/New_York"), "4. Recent 3-Sessions Liquidity Lines"),
    ("showAsiaLiq", Usual::On(true), "4. Recent 3-Sessions Liquidity Lines"),
    ("asiaTime", Usual::Word("2000-0000"), "4. Recent 3-Sessions Liquidity Lines"),
    ("asiaColor", Usual::Word("#000000"), "4. Recent 3-Sessions Liquidity Lines"),
    ("asiaHighText", Usual::Word("As.H        "), "4. Recent 3-Sessions Liquidity Lines"),
    ("asiaLowText", Usual::Word("As.L        "), "4. Recent 3-Sessions Liquidity Lines"),
    ("showLonLiq", Usual::On(true), "4. Recent 3-Sessions Liquidity Lines"),
    ("lonTime", Usual::Word("0200-0500"), "4. Recent 3-Sessions Liquidity Lines"),
    ("lonColor", Usual::Word("#000000"), "4. Recent 3-Sessions Liquidity Lines"),
    ("lonHighText", Usual::Word("Lo.H        "), "4. Recent 3-Sessions Liquidity Lines"),
    ("lonLowText", Usual::Word("Lo.L        "), "4. Recent 3-Sessions Liquidity Lines"),
    ("showNyLiq", Usual::On(true), "4. Recent 3-Sessions Liquidity Lines"),
    ("nyTime", Usual::Word("0830-1200"), "4. Recent 3-Sessions Liquidity Lines"),
    ("nyColor", Usual::Word("#000000"), "4. Recent 3-Sessions Liquidity Lines"),
    ("nyHighText", Usual::Word("Ny.H        "), "4. Recent 3-Sessions Liquidity Lines"),
    ("nyLowText", Usual::Word("Ny.L        "), "4. Recent 3-Sessions Liquidity Lines"),
    ("sessTextColor", Usual::Word("#000000"), "4. Recent 3-Sessions Liquidity Lines"),
    ("sessTextSizeOpt", Usual::Word("tiny"), "4. Recent 3-Sessions Liquidity Lines"),
    ("sessHighOffsetTicks", Usual::Number(5.0), "4. Recent 3-Sessions Liquidity Lines"),
    ("sessLowOffsetTicks", Usual::Number(-5.0), "4. Recent 3-Sessions Liquidity Lines"),
    ("sessLineStyleOpt", Usual::Word("─"), "4. Recent 3-Sessions Liquidity Lines"),
    ("sessLineWidth", Usual::Number(1.0), "4. Recent 3-Sessions Liquidity Lines"),
    ("sessExtendBars", Usual::Number(15.0), "4. Recent 3-Sessions Liquidity Lines"),
    ("showAsiaBg", Usual::On(true), "4b. Sessions Background Highlight"),
    ("asiaBgColor", Usual::Word("#3179f514"), "4b. Sessions Background Highlight"),
    ("asiaMaxHist", Usual::Number(2.0), "4b. Sessions Background Highlight"),
    ("showLonBg", Usual::On(true), "4b. Sessions Background Highlight"),
    ("lonBgColor", Usual::Word("#ff980014"), "4b. Sessions Background Highlight"),
    ("lonMaxHist", Usual::Number(2.0), "4b. Sessions Background Highlight"),
    ("showNyBg", Usual::On(true), "4b. Sessions Background Highlight"),
    ("nyBgColor", Usual::Word("#4caf5014"), "4b. Sessions Background Highlight"),
    ("nyMaxHist", Usual::Number(2.0), "4b. Sessions Background Highlight"),
    ("showMidnightOpen", Usual::On(true), "4c. New York Midnight Open"),
    ("midnightOpenText", Usual::Word("MO        "), "4c. New York Midnight Open"),
    ("midnightOpenColor", Usual::Word("#9c27b0"), "4c. New York Midnight Open"),
    ("midnightOpenTextColor", Usual::Word("#000000"), "4c. New York Midnight Open"),
    ("midnightOpenTextSizeOpt", Usual::Word("tiny"), "4c. New York Midnight Open"),
    ("midnightOpenOffsetTicks", Usual::Number(5.0), "4c. New York Midnight Open"),
    ("midnightOpenStyleOpt", Usual::Word("─"), "4c. New York Midnight Open"),
    ("midnightOpenWidth", Usual::Number(1.0), "4c. New York Midnight Open"),
    ("midnightExtendBars", Usual::Number(15.0), "4c. New York Midnight Open"),
    ("midnightHistoryDays", Usual::Number(5.0), "4c. New York Midnight Open"),
    ("showNWOG", Usual::On(true), "4d. ICT New Week Opening Gap (NWOG)"),
    ("nwogHighText", Usual::Word("NWOG.H        "), "4d. ICT New Week Opening Gap (NWOG)"),
    ("nwogHighColor", Usual::Word("#ff9800"), "4d. ICT New Week Opening Gap (NWOG)"),
    ("nwogLowText", Usual::Word("NWOG.L        "), "4d. ICT New Week Opening Gap (NWOG)"),
    ("nwogLowColor", Usual::Word("#ff9800"), "4d. ICT New Week Opening Gap (NWOG)"),
    ("nwogTextColor", Usual::Word("#000000"), "4d. ICT New Week Opening Gap (NWOG)"),
    ("nwogTextSizeOpt", Usual::Word("tiny"), "4d. ICT New Week Opening Gap (NWOG)"),
    ("nwogHighOffsetTicks", Usual::Number(5.0), "4d. ICT New Week Opening Gap (NWOG)"),
    ("nwogLowOffsetTicks", Usual::Number(-5.0), "4d. ICT New Week Opening Gap (NWOG)"),
    ("nwogLineStyleOpt", Usual::Word("─"), "4d. ICT New Week Opening Gap (NWOG)"),
    ("nwogLineWidth", Usual::Number(1.0), "4d. ICT New Week Opening Gap (NWOG)"),
    ("nwogExtendBars", Usual::Number(15.0), "4d. ICT New Week Opening Gap (NWOG)"),
    ("nwogHistoryDays", Usual::Number(60.0), "4d. ICT New Week Opening Gap (NWOG)"),
    ("minTfFilterOpt", Usual::Word("Off"), "5. FVG & IFVG Architecture"),
    ("showFvg", Usual::On(true), "5. FVG & IFVG Architecture"),
    ("showIfvg", Usual::On(true), "5. FVG & IFVG Architecture"),
    ("maxBullFvgCount", Usual::Number(3.0), "5. FVG & IFVG Architecture"),
    ("maxBearFvgCount", Usual::Number(3.0), "5. FVG & IFVG Architecture"),
    ("signal_pref", Usual::Word("Close"), "5. FVG & IFVG Architecture"),
    ("fvgMinSizeTicks", Usual::Number(0.0), "5. FVG & IFVG Architecture"),
    ("fvgMaxSizeTicks", Usual::Number(50000.0), "5. FVG & IFVG Architecture"),
    ("imbExtendBars", Usual::Number(15.0), "5. FVG & IFVG Architecture"),
    ("showMidline", Usual::On(false), "5. FVG & IFVG Architecture"),
    ("fvgText", Usual::Word(""), "5. FVG & IFVG Architecture"),
    ("ifvgText", Usual::Word(""), "5. FVG & IFVG Architecture"),
    ("fvgShowVolAsText", Usual::On(true), "5. FVG & IFVG Architecture"),
    ("fvgVolTextMode", Usual::Word("Total Volume"), "5. FVG & IFVG Architecture"),
    ("fvgTextRightSpaces", Usual::Number(2.0), "5. FVG & IFVG Architecture"),
    ("bullFvgColor", Usual::Word("#08998133"), "5. FVG & IFVG Architecture"),
    ("bearFvgColor", Usual::Word("#f2364533"), "5. FVG & IFVG Architecture"),
    ("bullIfvgColor", Usual::Word("#26a69a40"), "5. FVG & IFVG Architecture"),
    ("bearIfvgColor", Usual::Word("#e91e6340"), "5. FVG & IFVG Architecture"),
    ("midlineColor", Usual::Word("#787b86b2"), "5. FVG & IFVG Architecture"),
    ("imbTextColor", Usual::Word("#ffffff"), "5. FVG & IFVG Architecture"),
    ("imbTextSizeOpt", Usual::Word("tiny"), "5. FVG & IFVG Architecture"),
    ("enableFvgVp", Usual::On(true), "5b. FVG Volume Profile & POC"),
    ("vpOpacity", Usual::Number(100.0), "5b. FVG Volume Profile & POC"),
    ("autoVpTf", Usual::On(true), "5b. FVG Volume Profile & POC"),
    ("customVpTf", Usual::Word("1"), "5b. FVG Volume Profile & POC"),
    ("vpBins", Usual::Number(10.0), "5b. FVG Volume Profile & POC"),
    ("showPocLine", Usual::On(true), "5b. FVG Volume Profile & POC"),
    ("vpLblExtendBars", Usual::Number(1.0), "5b. FVG Volume Profile & POC"),
    ("vpMinGapPoints", Usual::Number(0.0), "5b. FVG Volume Profile & POC"),
    ("vpMaxGapPoints", Usual::Number(50000.0), "5b. FVG Volume Profile & POC"),
    ("showSmt", Usual::On(false), "6. SMT Divergence"),
    ("maxSmtCount", Usual::Number(3.0), "6. SMT Divergence"),
    ("smtTicker", Usual::Word("OANDA:XAGUSD"), "6. SMT Divergence"),
    ("smtLookback", Usual::Number(3.0), "6. SMT Divergence"),
    ("smtPivotTiming", Usual::Word("Nearby"), "6. SMT Divergence"),
    ("smtInverse", Usual::On(false), "6. SMT Divergence"),
    ("smtText", Usual::Word("SMT"), "6. SMT Divergence"),
    ("smtColor", Usual::Word("#000000"), "6. SMT Divergence"),
    ("smtTextColor", Usual::Word("#000000"), "6. SMT Divergence"),
    ("smtOffsetTicks", Usual::Number(5.0), "6. SMT Divergence"),
    ("smtTextSizeOpt", Usual::Word("tiny"), "6. SMT Divergence"),
    ("smtLineStyleOpt", Usual::Word("─"), "6. SMT Divergence"),
    ("smtLineWidth", Usual::Number(1.0), "6. SMT Divergence"),
    ("showEMA1", Usual::On(false), "7. Institutional EMAs & MTF Table"),
    ("lenEMA1", Usual::Number(20.0), "7. Institutional EMAs & MTF Table"),
    ("colEMA1", Usual::Word("#f44336"), "7. Institutional EMAs & MTF Table"),
    ("showEMA2", Usual::On(false), "7. Institutional EMAs & MTF Table"),
    ("lenEMA2", Usual::Number(50.0), "7. Institutional EMAs & MTF Table"),
    ("colEMA2", Usual::Word("#ff9800"), "7. Institutional EMAs & MTF Table"),
    ("showEMA3", Usual::On(false), "7. Institutional EMAs & MTF Table"),
    ("lenEMA3", Usual::Number(100.0), "7. Institutional EMAs & MTF Table"),
    ("colEMA3", Usual::Word("#00bcd4"), "7. Institutional EMAs & MTF Table"),
    ("showEMA4", Usual::On(false), "7. Institutional EMAs & MTF Table"),
    ("lenEMA4", Usual::Number(200.0), "7. Institutional EMAs & MTF Table"),
    ("colEMA4", Usual::Word("#2196f3"), "7. Institutional EMAs & MTF Table"),
    ("show_mtf_table", Usual::On(false), "7. Institutional EMAs & MTF Table"),
    ("tbl_pos_str", Usual::Word("Bottom Right"), "7. Institutional EMAs & MTF Table"),
];

/// Inputs of the swing liquidity module.
#[rustfmt::skip]
pub const SWING: &[Input] = &[
    Input { key: "deleteSweptSwing", label: "Hide / Delete Swings Once Swept", group: PARAMETERS, setting: Setting::Switch(true) },
    Input { key: "liqPivotLookback", label: "Swing Pivot Lookback", group: PARAMETERS, setting: Setting::Number { usual: 10.0, least: 2.0, most: 50.0, whole: true } },
    Input { key: "liqExtendBars", label: "Extend Right Beyond Current Bar", group: PARAMETERS, setting: Setting::Number { usual: 15.0, least: 0.0, most: 200.0, whole: true } },
    Input { key: "bslText", label: "BSL Text", group: VISUALS, setting: Setting::Words("") },
    Input { key: "bslColor", label: "Line Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "bslTextColor", label: "Text Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "bslTextSizeOpt", label: "Size", group: VISUALS, setting: Setting::Choice { usual: "tiny", all: &["tiny", "small", "normal", "large"], names: &["tiny", "small", "normal", "large"] } },
    Input { key: "bslOffsetTicks", label: "Offset (px)", group: VISUALS, setting: Setting::Number { usual: 5.0, least: -500.0, most: 500.0, whole: false } },
    Input { key: "sslText", label: "SSL Text", group: VISUALS, setting: Setting::Words("") },
    Input { key: "sslColor", label: "Line Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "sslTextColor", label: "Text Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "sslTextSizeOpt", label: "Size", group: VISUALS, setting: Setting::Choice { usual: "tiny", all: &["tiny", "small", "normal", "large"], names: &["tiny", "small", "normal", "large"] } },
    Input { key: "sslOffsetTicks", label: "Offset (px)", group: VISUALS, setting: Setting::Number { usual: -5.0, least: -500.0, most: 500.0, whole: false } },
    Input { key: "swingLineStyleOpt", label: "Line Style", group: VISUALS, setting: Setting::Choice { usual: "─", all: &["─", "┈", "╌"], names: &["─", "┈", "╌"] } },
    Input { key: "swingLineWidth", label: "Width", group: VISUALS, setting: Setting::Number { usual: 1.0, least: 0.01, most: 5.0, whole: false } },
];

/// Inputs of the equal highs / lows module.
#[rustfmt::skip]
pub const EQUAL: &[Input] = &[
    Input { key: "eqLookback", label: "Pivot Lookback", group: PARAMETERS, setting: Setting::Number { usual: 5.0, least: 2.0, most: 20.0, whole: true } },
    Input { key: "eqThreshold", label: "Max Difference (Ticks/Points)", group: PARAMETERS, setting: Setting::Number { usual: 0.5, least: 0.0, most: 1000000000.0, whole: false } },
    Input { key: "eqhOffsetTicks", label: "Offset (px)", group: PARAMETERS, setting: Setting::Number { usual: 5.0, least: -500.0, most: 500.0, whole: false } },
    Input { key: "eqlOffsetTicks", label: "Offset (px)", group: PARAMETERS, setting: Setting::Number { usual: -5.0, least: -500.0, most: 500.0, whole: false } },
    Input { key: "eqhText", label: "EQH Text", group: VISUALS, setting: Setting::Words("") },
    Input { key: "eqhColor", label: "Line Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "eqhTextColor", label: "Text Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "eqlText", label: "EQL Text", group: VISUALS, setting: Setting::Words("") },
    Input { key: "eqlColor", label: "Line Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "eqlTextColor", label: "Text Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "eqTextSizeOpt", label: "Text Size", group: VISUALS, setting: Setting::Choice { usual: "tiny", all: &["tiny", "small", "normal", "large"], names: &["tiny", "small", "normal", "large"] } },
    Input { key: "eqLineStyleOpt", label: "Line Style", group: VISUALS, setting: Setting::Choice { usual: "─", all: &["─", "┈", "╌"], names: &["─", "┈", "╌"] } },
    Input { key: "eqLineWidth", label: "Width", group: VISUALS, setting: Setting::Number { usual: 1.0, least: 0.01, most: 5.0, whole: false } },
];

/// Inputs of the previous day, week and month level modules.
#[rustfmt::skip]
pub const HTF: &[Input] = &[
    Input { key: "htfHighOffsetTicks", label: "High Offset (px)", group: PARAMETERS, setting: Setting::Number { usual: 5.0, least: -500.0, most: 500.0, whole: false } },
    Input { key: "htfLowOffsetTicks", label: "Low Offset (px)", group: PARAMETERS, setting: Setting::Number { usual: -5.0, least: -500.0, most: 500.0, whole: false } },
    Input { key: "htfExtendBars", label: "HTF Line Extend Right (Bars)", group: PARAMETERS, setting: Setting::Number { usual: 15.0, least: 0.0, most: 200.0, whole: true } },
    Input { key: "pdhText", label: "PDH Text", group: VISUALS, setting: Setting::Words("PDH        ") },
    Input { key: "pdhColor", label: "Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "pdlText", label: "PDL Text", group: VISUALS, setting: Setting::Words("PDL        ") },
    Input { key: "pdlColor", label: "Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "pwhText", label: "PWH Text", group: VISUALS, setting: Setting::Words("PWH        ") },
    Input { key: "pwhColor", label: "Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "pwlText", label: "PWL Text", group: VISUALS, setting: Setting::Words("PWL        ") },
    Input { key: "pwlColor", label: "Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "pmhText", label: "PMH Text", group: VISUALS, setting: Setting::Words("PMH        ") },
    Input { key: "pmhColor", label: "Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "pmlText", label: "PML Text", group: VISUALS, setting: Setting::Words("PML        ") },
    Input { key: "pmlColor", label: "Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "htfTextColor", label: "HTF Text Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "htfTextSizeOpt", label: "Size", group: VISUALS, setting: Setting::Choice { usual: "tiny", all: &["tiny", "small", "normal", "large"], names: &["tiny", "small", "normal", "large"] } },
    Input { key: "htfLineStyleOpt", label: "HTF Style", group: VISUALS, setting: Setting::Choice { usual: "─", all: &["─", "┈", "╌"], names: &["─", "┈", "╌"] } },
    Input { key: "htfLineWidth", label: "Width", group: VISUALS, setting: Setting::Number { usual: 1.0, least: 0.01, most: 5.0, whole: false } },
];

/// Inputs of the session liquidity module.
#[rustfmt::skip]
pub const SESSIONS: &[Input] = &[
    Input { key: "sessTimezoneOpt", label: "Sessions Timezone", group: PARAMETERS, setting: Setting::Choice { usual: "America/New_York", all: &["America/New_York", "UTC", "Exchange"], names: &["America/New_York", "UTC", "Exchange"] } },
    Input { key: "showAsiaLiq", label: "Asia Session", group: PARAMETERS, setting: Setting::Switch(true) },
    Input { key: "asiaTime", label: "Hours", group: PARAMETERS, setting: Setting::Words("2000-0000") },
    Input { key: "showLonLiq", label: "London Session", group: PARAMETERS, setting: Setting::Switch(true) },
    Input { key: "lonTime", label: "Hours", group: PARAMETERS, setting: Setting::Words("0200-0500") },
    Input { key: "showNyLiq", label: "New York Session (AM)", group: PARAMETERS, setting: Setting::Switch(true) },
    Input { key: "nyTime", label: "Hours", group: PARAMETERS, setting: Setting::Words("0830-1200") },
    Input { key: "sessHighOffsetTicks", label: "High Offset", group: PARAMETERS, setting: Setting::Number { usual: 5.0, least: -500.0, most: 500.0, whole: false } },
    Input { key: "sessLowOffsetTicks", label: "Low Offset", group: PARAMETERS, setting: Setting::Number { usual: -5.0, least: -500.0, most: 500.0, whole: false } },
    Input { key: "sessExtendBars", label: "Extend Bars from Current Price", group: PARAMETERS, setting: Setting::Number { usual: 15.0, least: 0.0, most: 100.0, whole: true } },
    Input { key: "asiaColor", label: "Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "asiaHighText", label: "High Text", group: VISUALS, setting: Setting::Words("As.H        ") },
    Input { key: "asiaLowText", label: "Low Text", group: VISUALS, setting: Setting::Words("As.L        ") },
    Input { key: "lonColor", label: "Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "lonHighText", label: "High Text", group: VISUALS, setting: Setting::Words("Lo.H        ") },
    Input { key: "lonLowText", label: "Low Text", group: VISUALS, setting: Setting::Words("Lo.L        ") },
    Input { key: "nyColor", label: "Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "nyHighText", label: "High Text", group: VISUALS, setting: Setting::Words("Ny.H        ") },
    Input { key: "nyLowText", label: "Low Text", group: VISUALS, setting: Setting::Words("Ny.L        ") },
    Input { key: "sessTextColor", label: "Text Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "sessTextSizeOpt", label: "Size", group: VISUALS, setting: Setting::Choice { usual: "tiny", all: &["tiny", "small", "normal", "large"], names: &["tiny", "small", "normal", "large"] } },
    Input { key: "sessLineStyleOpt", label: "Lines Style", group: VISUALS, setting: Setting::Choice { usual: "─", all: &["─", "┈", "╌"], names: &["─", "┈", "╌"] } },
    Input { key: "sessLineWidth", label: "Width", group: VISUALS, setting: Setting::Number { usual: 1.0, least: 0.01, most: 5.0, whole: false } },
];

/// Inputs of the session background module.
#[rustfmt::skip]
pub const BACKGROUND: &[Input] = &[
    Input { key: "showAsiaBg", label: "Asia Background", group: PARAMETERS, setting: Setting::Switch(true) },
    Input { key: "asiaMaxHist", label: "Asia Max History", group: PARAMETERS, setting: Setting::Number { usual: 2.0, least: 1.0, most: 50.0, whole: true } },
    Input { key: "showLonBg", label: "London Background", group: PARAMETERS, setting: Setting::Switch(true) },
    Input { key: "lonMaxHist", label: "London Max History", group: PARAMETERS, setting: Setting::Number { usual: 2.0, least: 1.0, most: 50.0, whole: true } },
    Input { key: "showNyBg", label: "New York Background", group: PARAMETERS, setting: Setting::Switch(true) },
    Input { key: "nyMaxHist", label: "NY Max History", group: PARAMETERS, setting: Setting::Number { usual: 2.0, least: 1.0, most: 50.0, whole: true } },
    Input { key: "asiaBgColor", label: "Asia Background color", group: VISUALS, setting: Setting::Colour("#3179f514") },
    Input { key: "lonBgColor", label: "London Background color", group: VISUALS, setting: Setting::Colour("#ff980014") },
    Input { key: "nyBgColor", label: "New York Background color", group: VISUALS, setting: Setting::Colour("#4caf5014") },
];

/// Inputs of the midnight open module.
#[rustfmt::skip]
pub const MIDNIGHT: &[Input] = &[
    Input { key: "midnightExtendBars", label: "Extend Right Beyond Current Bar (Bars)", group: PARAMETERS, setting: Setting::Number { usual: 15.0, least: 0.0, most: 200.0, whole: true } },
    Input { key: "midnightHistoryDays", label: "Number of Midnight Lines to Keep", group: PARAMETERS, setting: Setting::Number { usual: 5.0, least: 1.0, most: 20.0, whole: true } },
    Input { key: "midnightOpenText", label: "Line Text", group: VISUALS, setting: Setting::Words("MO        ") },
    Input { key: "midnightOpenColor", label: "Line Color", group: VISUALS, setting: Setting::Colour("#9c27b0") },
    Input { key: "midnightOpenTextColor", label: "Text Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "midnightOpenTextSizeOpt", label: "Text Size", group: VISUALS, setting: Setting::Choice { usual: "tiny", all: &["tiny", "small", "normal", "large"], names: &["tiny", "small", "normal", "large"] } },
    Input { key: "midnightOpenOffsetTicks", label: "Text Offset (px)", group: VISUALS, setting: Setting::Number { usual: 5.0, least: -500.0, most: 500.0, whole: false } },
    Input { key: "midnightOpenStyleOpt", label: "Line Style", group: VISUALS, setting: Setting::Choice { usual: "─", all: &["─", "┈", "╌"], names: &["─", "┈", "╌"] } },
    Input { key: "midnightOpenWidth", label: "Width", group: VISUALS, setting: Setting::Number { usual: 1.0, least: 0.01, most: 5.0, whole: false } },
];

/// Inputs of the new week opening gap module.
#[rustfmt::skip]
pub const NWOG: &[Input] = &[
    Input { key: "nwogHighOffsetTicks", label: "High Offset (px)", group: PARAMETERS, setting: Setting::Number { usual: 5.0, least: -500.0, most: 500.0, whole: false } },
    Input { key: "nwogLowOffsetTicks", label: "Low Offset (px)", group: PARAMETERS, setting: Setting::Number { usual: -5.0, least: -500.0, most: 500.0, whole: false } },
    Input { key: "nwogExtendBars", label: "Extend Bars From Current Bar", group: PARAMETERS, setting: Setting::Number { usual: 15.0, least: 0.0, most: 200.0, whole: true } },
    Input { key: "nwogHistoryDays", label: "History (Calendar Days, Max 60)", group: PARAMETERS, setting: Setting::Number { usual: 60.0, least: 1.0, most: 60.0, whole: true } },
    Input { key: "nwogHighText", label: "High Text", group: VISUALS, setting: Setting::Words("NWOG.H        ") },
    Input { key: "nwogHighColor", label: "Line Color", group: VISUALS, setting: Setting::Colour("#ff9800") },
    Input { key: "nwogLowText", label: "Low Text", group: VISUALS, setting: Setting::Words("NWOG.L        ") },
    Input { key: "nwogLowColor", label: "Line Color", group: VISUALS, setting: Setting::Colour("#ff9800") },
    Input { key: "nwogTextColor", label: "Text Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "nwogTextSizeOpt", label: "Size", group: VISUALS, setting: Setting::Choice { usual: "tiny", all: &["tiny", "small", "normal", "large"], names: &["tiny", "small", "normal", "large"] } },
    Input { key: "nwogLineStyleOpt", label: "Line Style", group: VISUALS, setting: Setting::Choice { usual: "─", all: &["─", "┈", "╌"], names: &["─", "┈", "╌"] } },
    Input { key: "nwogLineWidth", label: "Width", group: VISUALS, setting: Setting::Number { usual: 1.0, least: 0.01, most: 5.0, whole: false } },
];

/// Inputs of the fair value gap and inversion gap modules.
#[rustfmt::skip]
pub const GAPS: &[Input] = &[
    Input { key: "minTfFilterOpt", label: "Hide Imbalances at or below TF", group: PARAMETERS, setting: Setting::Choice { usual: "Off", all: &["Off", "1", "3", "5", "15", "30", "60", "240", "D"], names: &["Off", "1", "3", "5", "15", "30", "60", "240", "D"] } },
    Input { key: "maxBullFvgCount", label: "Max Bullish FVG/IFVG Count", group: PARAMETERS, setting: Setting::Number { usual: 3.0, least: 1.0, most: 50.0, whole: true } },
    Input { key: "maxBearFvgCount", label: "Max Bearish FVG/IFVG Count", group: PARAMETERS, setting: Setting::Number { usual: 3.0, least: 1.0, most: 50.0, whole: true } },
    Input { key: "signal_pref", label: "Signal Preference", group: PARAMETERS, setting: Setting::Choice { usual: "Close", all: &["Close", "Wick"], names: &["Close", "Wick"] } },
    Input { key: "fvgMinSizeTicks", label: "Min Size (Ticks)", group: PARAMETERS, setting: Setting::Number { usual: 0.0, least: -1000000000.0, most: 1000000000.0, whole: false } },
    Input { key: "fvgMaxSizeTicks", label: "Max Size (Ticks)", group: PARAMETERS, setting: Setting::Number { usual: 50000.0, least: -1000000000.0, most: 1000000000.0, whole: false } },
    Input { key: "imbExtendBars", label: "Extend Right Beyond Current Bar", group: PARAMETERS, setting: Setting::Number { usual: 15.0, least: 0.0, most: 100.0, whole: true } },
    Input { key: "fvgShowVolAsText", label: "Display Volume instead of FVG/IFVG Text", group: PARAMETERS, setting: Setting::Switch(true) },
    Input { key: "fvgVolTextMode", label: "Vol Text Mode", group: PARAMETERS, setting: Setting::Choice { usual: "Total Volume", all: &["Total Volume", "POC Volume"], names: &["Total Volume", "POC Volume"] } },
    Input { key: "showMidline", label: "Display 50% Midline (C.E)", group: VISUALS, setting: Setting::Switch(false) },
    Input { key: "fvgText", label: "FVG Text", group: VISUALS, setting: Setting::Words("") },
    Input { key: "ifvgText", label: "IFVG Text", group: VISUALS, setting: Setting::Words("") },
    Input { key: "fvgTextRightSpaces", label: "Text Space Right (Padding)", group: VISUALS, setting: Setting::Number { usual: 2.0, least: 0.0, most: 20.0, whole: true } },
    Input { key: "bullFvgColor", label: "Bull FVG", group: VISUALS, setting: Setting::Colour("#08998133") },
    Input { key: "bearFvgColor", label: "Bear FVG", group: VISUALS, setting: Setting::Colour("#f2364533") },
    Input { key: "bullIfvgColor", label: "Bull IFVG", group: VISUALS, setting: Setting::Colour("#26a69a40") },
    Input { key: "bearIfvgColor", label: "Bear IFVG", group: VISUALS, setting: Setting::Colour("#e91e6340") },
    Input { key: "midlineColor", label: "Midline Color", group: VISUALS, setting: Setting::Colour("#787b86b2") },
    Input { key: "imbTextColor", label: "Text Color", group: VISUALS, setting: Setting::Colour("#ffffff") },
    Input { key: "imbTextSizeOpt", label: "Size", group: VISUALS, setting: Setting::Choice { usual: "tiny", all: &["tiny", "small", "normal"], names: &["tiny", "small", "normal"] } },
];

/// Inputs of the fair value gap volume profile module.
#[rustfmt::skip]
pub const PROFILE: &[Input] = &[
    Input { key: "minTfFilterOpt", label: "Hide Imbalances at or below TF", group: PARAMETERS, setting: Setting::Choice { usual: "Off", all: &["Off", "1", "3", "5", "15", "30", "60", "240", "D"], names: &["Off", "1", "3", "5", "15", "30", "60", "240", "D"] } },
    Input { key: "showFvg", label: "Enable Regular FVG", group: PARAMETERS, setting: Setting::Switch(true) },
    Input { key: "showIfvg", label: "Enable Inversion (IFVG)", group: PARAMETERS, setting: Setting::Switch(true) },
    Input { key: "maxBullFvgCount", label: "Max Bullish FVG/IFVG Count", group: PARAMETERS, setting: Setting::Number { usual: 3.0, least: 1.0, most: 50.0, whole: true } },
    Input { key: "maxBearFvgCount", label: "Max Bearish FVG/IFVG Count", group: PARAMETERS, setting: Setting::Number { usual: 3.0, least: 1.0, most: 50.0, whole: true } },
    Input { key: "signal_pref", label: "Signal Preference", group: PARAMETERS, setting: Setting::Choice { usual: "Close", all: &["Close", "Wick"], names: &["Close", "Wick"] } },
    Input { key: "fvgMinSizeTicks", label: "Min Size (Ticks)", group: PARAMETERS, setting: Setting::Number { usual: 0.0, least: -1000000000.0, most: 1000000000.0, whole: false } },
    Input { key: "fvgMaxSizeTicks", label: "Max Size (Ticks)", group: PARAMETERS, setting: Setting::Number { usual: 50000.0, least: -1000000000.0, most: 1000000000.0, whole: false } },
    Input { key: "imbExtendBars", label: "Extend Right Beyond Current Bar", group: PARAMETERS, setting: Setting::Number { usual: 15.0, least: 0.0, most: 100.0, whole: true } },
    Input { key: "fvgShowVolAsText", label: "Display Volume instead of FVG/IFVG Text", group: PARAMETERS, setting: Setting::Switch(true) },
    Input { key: "fvgVolTextMode", label: "Vol Text Mode", group: PARAMETERS, setting: Setting::Choice { usual: "Total Volume", all: &["Total Volume", "POC Volume"], names: &["Total Volume", "POC Volume"] } },
    Input { key: "vpOpacity", label: "Volume profile opacity (%)", group: PARAMETERS, setting: Setting::Number { usual: 100.0, least: 0.0, most: 100.0, whole: false } },
    Input { key: "autoVpTf", label: "Auto LTF for Volume", group: PARAMETERS, setting: Setting::Switch(true) },
    Input { key: "customVpTf", label: "Custom LTF", group: PARAMETERS, setting: Setting::Words("1") },
    Input { key: "vpBins", label: "Resolution (Bins)", group: PARAMETERS, setting: Setting::Number { usual: 10.0, least: 5.0, most: 100.0, whole: true } },
    Input { key: "showPocLine", label: "Show POC Level & Volume", group: PARAMETERS, setting: Setting::Switch(true) },
    Input { key: "vpLblExtendBars", label: "Extend Label Vol from Zone End (Bars)", group: PARAMETERS, setting: Setting::Number { usual: 1.0, least: 0.0, most: 50.0, whole: true } },
    Input { key: "vpMinGapPoints", label: "Min Gap (Points)", group: PARAMETERS, setting: Setting::Number { usual: 0.0, least: 0.0, most: 1000000000.0, whole: false } },
    Input { key: "vpMaxGapPoints", label: "Max Gap (Points)", group: PARAMETERS, setting: Setting::Number { usual: 50000.0, least: 0.0, most: 1000000000.0, whole: false } },
    Input { key: "showMidline", label: "Display 50% Midline (C.E)", group: VISUALS, setting: Setting::Switch(false) },
    Input { key: "fvgText", label: "FVG Text", group: VISUALS, setting: Setting::Words("") },
    Input { key: "ifvgText", label: "IFVG Text", group: VISUALS, setting: Setting::Words("") },
    Input { key: "fvgTextRightSpaces", label: "Text Space Right (Padding)", group: VISUALS, setting: Setting::Number { usual: 2.0, least: 0.0, most: 20.0, whole: true } },
    Input { key: "bullFvgColor", label: "Bull FVG", group: VISUALS, setting: Setting::Colour("#08998133") },
    Input { key: "bearFvgColor", label: "Bear FVG", group: VISUALS, setting: Setting::Colour("#f2364533") },
    Input { key: "bullIfvgColor", label: "Bull IFVG", group: VISUALS, setting: Setting::Colour("#26a69a40") },
    Input { key: "bearIfvgColor", label: "Bear IFVG", group: VISUALS, setting: Setting::Colour("#e91e6340") },
    Input { key: "midlineColor", label: "Midline Color", group: VISUALS, setting: Setting::Colour("#787b86b2") },
    Input { key: "imbTextColor", label: "Text Color", group: VISUALS, setting: Setting::Colour("#ffffff") },
    Input { key: "imbTextSizeOpt", label: "Size", group: VISUALS, setting: Setting::Choice { usual: "tiny", all: &["tiny", "small", "normal"], names: &["tiny", "small", "normal"] } },
];

/// Inputs of the SMT divergence module.
#[rustfmt::skip]
pub const SMT: &[Input] = &[
    Input { key: "maxSmtCount", label: "Max SMT Count Displayed", group: PARAMETERS, setting: Setting::Number { usual: 3.0, least: 1.0, most: 50.0, whole: true } },
    Input { key: "smtTicker", label: "Correlated Asset", group: PARAMETERS, setting: Setting::Words("OANDA:XAGUSD") },
    Input { key: "smtLookback", label: "Pivot Lookback", group: PARAMETERS, setting: Setting::Number { usual: 3.0, least: 2.0, most: 30.0, whole: true } },
    Input { key: "smtPivotTiming", label: "Pivot timing", group: PARAMETERS, setting: Setting::Choice { usual: "Nearby", all: &["Nearby", "Same bar"], names: &["Nearby", "Same bar"] } },
    Input { key: "smtInverse", label: "Invert Asset (e.g., vs DXY)", group: PARAMETERS, setting: Setting::Switch(false) },
    Input { key: "smtOffsetTicks", label: "Top Offset (px)", group: PARAMETERS, setting: Setting::Number { usual: 5.0, least: 0.0, most: 500.0, whole: false } },
    Input { key: "smtText", label: "SMT Text", group: VISUALS, setting: Setting::Words("SMT") },
    Input { key: "smtColor", label: "Line Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "smtTextColor", label: "Text Color", group: VISUALS, setting: Setting::Colour("#000000") },
    Input { key: "smtTextSizeOpt", label: "Size", group: VISUALS, setting: Setting::Choice { usual: "tiny", all: &["tiny", "small", "normal", "large"], names: &["tiny", "small", "normal", "large"] } },
    Input { key: "smtLineStyleOpt", label: "Line Style", group: VISUALS, setting: Setting::Choice { usual: "─", all: &["─", "┈", "╌"], names: &["─", "┈", "╌"] } },
    Input { key: "smtLineWidth", label: "Width", group: VISUALS, setting: Setting::Number { usual: 1.0, least: 0.01, most: 5.0, whole: false } },
];

/// Inputs of the first EMA module.
#[rustfmt::skip]
pub const EMA_1: &[Input] = &[
    Input { key: "lenEMA1", label: "Length", group: PARAMETERS, setting: Setting::Number { usual: 20.0, least: 1.0, most: 1000000000.0, whole: true } },
    Input { key: "colEMA1", label: "EMA 1 color", group: VISUALS, setting: Setting::Colour("#f44336") },
];

/// Inputs of the second EMA module.
#[rustfmt::skip]
pub const EMA_2: &[Input] = &[
    Input { key: "lenEMA2", label: "Length", group: PARAMETERS, setting: Setting::Number { usual: 50.0, least: 1.0, most: 1000000000.0, whole: true } },
    Input { key: "colEMA2", label: "EMA 2 color", group: VISUALS, setting: Setting::Colour("#ff9800") },
];

/// Inputs of the third EMA module.
#[rustfmt::skip]
pub const EMA_3: &[Input] = &[
    Input { key: "lenEMA3", label: "Length", group: PARAMETERS, setting: Setting::Number { usual: 100.0, least: 1.0, most: 1000000000.0, whole: true } },
    Input { key: "colEMA3", label: "EMA 3 color", group: VISUALS, setting: Setting::Colour("#00bcd4") },
];

/// Inputs of the fourth EMA module.
#[rustfmt::skip]
pub const EMA_4: &[Input] = &[
    Input { key: "lenEMA4", label: "Length", group: PARAMETERS, setting: Setting::Number { usual: 200.0, least: 1.0, most: 1000000000.0, whole: true } },
    Input { key: "colEMA4", label: "EMA 4 color", group: VISUALS, setting: Setting::Colour("#2196f3") },
];

/// Inputs of the multi-timeframe bias table module.
#[rustfmt::skip]
pub const BIAS: &[Input] = &[
    Input { key: "tbl_pos_str", label: "Table Position", group: PARAMETERS, setting: Setting::Choice { usual: "Bottom Right", all: &["Top Right", "Bottom Right", "Top Left", "Bottom Left"], names: &["Top Right", "Bottom Right", "Top Left", "Bottom Left"] } },
];
