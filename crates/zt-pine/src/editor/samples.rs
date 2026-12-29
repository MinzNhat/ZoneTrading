//! Stress-test scripts: test fixtures for the built-ins, the formatter and the warnings (no
//! longer offered in the app).

/// Title and source of each stress script.
pub const STRESS: [(&str, &str); 16] = [
    (
        "Pine stress 1 · Trend confluence",
        include_str!("samples/stress_1_trend.pine"),
    ),
    (
        "Pine stress 2 · Volume & statistics",
        include_str!("samples/stress_2_volume_stats.pine"),
    ),
    (
        "Pine stress 3 · ALMA/SAR strategy",
        include_str!("samples/stress_3_strategy.pine"),
    ),
    (
        "Pine stress 4 · Drawings & loops",
        include_str!("samples/stress_4_drawings.pine"),
    ),
    (
        "Pine stress 5 · Everything mixed",
        include_str!("samples/stress_5_mixed.pine"),
    ),
    (
        "Pine stress 6 · Oscillator pane",
        include_str!("samples/stress_6_oscillators.pine"),
    ),
    (
        "Pine stress 7 · Pyramiding & partial exits",
        include_str!("samples/stress_7_strategy_multi.pine"),
    ),
    (
        "Pine stress 8 · Multi-timeframe",
        include_str!("samples/stress_8_multi_tf.pine"),
    ),
    (
        "Pine stress 9 · Strings, maps & matrices",
        include_str!("samples/stress_9_text_maps.pine"),
    ),
    (
        "Pine stress 10 · Drawing churn",
        include_str!("samples/stress_10_drawing_churn.pine"),
    ),
    (
        "Pine stress 11 · Every drawing (trade idea)",
        include_str!("samples/stress_11_drawing_showcase.pine"),
    ),
    (
        "Pine stress 12 · Own candles & area",
        include_str!("samples/stress_12_custom_candles.pine"),
    ),
    (
        "Pine stress 13 · Volume columns & bars",
        include_str!("samples/stress_13_volume_columns.pine"),
    ),
    (
        "Pine stress 14 · Other symbols & intervals",
        include_str!("samples/stress_14_cross_symbol.pine"),
    ),
    (
        "Pine stress 15 · Legacy v4 & AI repairs",
        include_str!("samples/stress_15_legacy_v4.pine"),
    ),
    (
        "Pine stress 16 · Script on 4h (timeframe=)",
        include_str!("samples/stress_16_declared_tf.pine"),
    ),
];
