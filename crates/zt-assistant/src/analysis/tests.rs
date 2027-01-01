//! Unit tests for nalysis.
use super::*;
use zt_core::{
    drawings::{Board, Plane, Pt},
    layout::viewport::{PriceScale, Viewport},
    market::UtcSeconds,
};

fn bar(time: i64, o: f64, h: f64, l: f64, c: f64, v: f64) -> Candle {
    Candle {
        time: UtcSeconds::new(time).unwrap(),
        open: o,
        high: h,
        low: l,
        close: c,
        volume: v,
    }
}

fn synthetic_structure_candles() -> Vec<Candle> {
    // Builds a clear swing high, swing low, bullish BOS with FVG, then bearish CHoCH.
    let mut out = Vec::new();
    let base = 1_700_000_000i64;
    let prices: [(f64, f64, f64, f64); 22] = [
        (100.0, 102.0, 99.0, 101.0),
        (101.0, 104.0, 100.5, 103.5),
        (103.5, 106.0, 103.0, 105.0),
        (105.0, 110.0, 104.5, 109.0), // swing high @ 3 = 110
        (109.0, 108.5, 105.0, 106.0),
        (106.0, 106.5, 103.0, 104.0),
        (104.0, 104.5, 101.0, 102.0),
        (102.0, 103.0, 98.0, 99.0), // swing low @ 7 = 98
        (99.0, 102.0, 99.0, 101.5),
        (101.5, 105.0, 101.0, 104.0),
        (104.0, 108.0, 103.5, 107.0),
        (107.0, 106.5, 104.5, 105.0), // bearish candle (OB candidate)
        (105.0, 114.0, 105.0, 113.0), // impulsive bullish break > 110 (BOS)
        (113.0, 118.0, 112.0, 117.0), // bullish FVG between bar 11 high (106.5) and bar 13 low (112.0)
        (117.0, 120.0, 115.0, 119.0), // swing high @ 14 = 120
        (119.0, 118.0, 114.0, 115.0),
        (115.0, 116.0, 113.0, 114.0),
        (114.0, 115.0, 112.5, 113.0),
        (113.0, 113.5, 104.0, 105.0),
        (105.0, 106.0, 95.0, 96.0), // closes below swing low 98 -> bearish CHoCH
        (96.0, 98.0, 94.0, 95.0),
        (95.0, 97.0, 93.0, 94.0),
    ];
    for (i, (o, h, l, c)) in prices.into_iter().enumerate() {
        out.push(bar(base + i as i64 * 3600, o, h, l, c, 100.0));
    }
    out
}

#[test]
fn market_structure_detects_pivots_bos_choch_and_fvg() {
    let candles = synthetic_structure_candles();
    let ms = market_structure(&candles, 2, 2);
    assert!(ms
        .swings
        .iter()
        .any(|s| s.high && (s.price - 110.0).abs() < 1e-6));
    assert!(ms
        .swings
        .iter()
        .any(|s| !s.high && (s.price - 98.0).abs() < 1e-6));
    assert!(
        ms.events
            .iter()
            .any(|e| e.kind == "BOS" && e.direction == "bullish"),
        "events: {:?}",
        ms.events
    );
    assert!(
        ms.events
            .iter()
            .any(|e| e.kind == "CHoCH" && e.direction == "bearish"),
        "events: {:?}",
        ms.events
    );
    // Check FVG on the bullish leg before the bearish drop (or on the bearish leg).
    let bullish_leg = market_structure(&candles[..15], 2, 2);
    assert!(
        bullish_leg.fvgs.iter().any(|g| g.direction == "bullish"),
        "expected unfilled bullish FVG on bars 0..15"
    );
}

#[test]
fn plane_time_price_round_trip() {
    let candles = synthetic_structure_candles();
    let view = Viewport {
        width: 800.0,
        spacing: 20.0,
        right: candles.len() as f64,
    };
    let scale = PriceScale {
        top: 125.0,
        bottom: 90.0,
        height: 400.0,
    };
    let plane = Plane {
        candles: &candles,
        bar: 3600,
        timeframe: "1h",
        view,
        scale,
        decimals: 2,
        offset: 0.0,
        up: [0.0, 1.0, 0.0, 1.0],
    };
    let target_t = candles[10].time.value() as f64;
    let target_p = 107.5;
    let x = plane.x_of(target_t).expect("x_of");
    let y = plane.y_of(target_p);
    let back = plane.point_at(Pt { x, y }).expect("point_at");
    assert!((back.time - target_t).abs() < 1e-6);
    assert!((back.price - target_p).abs() < 1e-6);
}

#[test]
fn draw_validation_skips_invalid_items_and_protects_user_and_locked_drawings() {
    let candles = synthetic_structure_candles();
    let t0 = candles[5].time.value() as f64;
    let t1 = candles[10].time.value() as f64;
    // Invalid price <= 0 rejected.
    let bad = DrawItem::Level {
        price: -5.0,
        from_time: None,
        label: None,
        color: None,
        style: None,
        extend_bars: None,
        font_size: None,
        extras: Map::new(),
    };
    assert!(build_zoni_drawing("z1".into(), &bad, &candles, 3600, 0.01, None).is_err());

    // Valid zone built with Zoni author tag.
    let good = DrawItem::Zone {
        from_time: t0,
        to_time: Some(t1),
        extend_right: false,
        top: 110.0,
        bottom: 105.0,
        label: Some("OB".into()),
        color: None,
        opacity: None,
        extend_bars: None,
        font_size: None,
        extras: Map::new(),
    };
    let mut zoni_drawing =
        build_zoni_drawing("z2".into(), &good, &candles, 3600, 0.01, None).unwrap();
    assert!(is_zoni_drawing(&zoni_drawing));
    assert!(can_zoni_modify(&zoni_drawing).is_ok());

    // Locked Zoni drawing is refused.
    zoni_drawing.set("locked", true);
    assert!(can_zoni_modify(&zoni_drawing).is_err());

    // User drawing without Zoni tag is refused.
    let user_drawing = Drawing::read(&json!({
        "id": "u1",
        "type": "horizontal",
        "time": t0,
        "price": 100.0,
    }))
    .unwrap();
    assert!(!is_zoni_drawing(&user_drawing));
    assert!(can_zoni_modify(&user_drawing).is_err());
}

#[test]
fn replay_filter_drops_future_and_incomplete_htf_candles() {
    let base = 1_700_000_000i64;
    // 4h (14400s) candles: bar 0 closes at base+14400, bar 1 closes at base+28800.
    let h4 = vec![
        bar(base, 100.0, 105.0, 99.0, 104.0, 10.0),
        bar(base + 14400, 104.0, 109.0, 103.0, 108.0, 12.0),
    ];
    // Replay cursor is at base + 18000 (inside bar 1 of 4h on a 15m chart).
    let filtered = filter_replay_candles(&h4, 14400, 900, Some(base + 18000));
    assert_eq!(filtered.len(), 1, "incomplete 4h candle must be dropped");
    assert_eq!(filtered[0].time.value(), base);
}

#[test]
fn candles_bundle_enforces_40kb_budget_and_returns_all_timeframes() {
    let base = 1_700_000_000i64;
    let make = |n: usize, step: i64| -> Vec<Candle> {
        (0..n)
            .map(|i| {
                bar(
                    base + i as i64 * step,
                    2345.12,
                    2348.99,
                    2341.05,
                    2346.77,
                    123.45,
                )
            })
            .collect()
    };
    let frames = vec![
        CandleFrameInput {
            timeframe: "1d".into(),
            symbol: "XAUUSD".into(),
            source: "mt5".into(),
            timezone: "UTC".into(),
            tick_size: 0.01,
            last_closed: true,
            stale: false,
            as_of: None,
            candles: make(500, 86400),
        },
        CandleFrameInput {
            timeframe: "4h".into(),
            symbol: "XAUUSD".into(),
            source: "mt5".into(),
            timezone: "UTC".into(),
            tick_size: 0.01,
            last_closed: true,
            stale: false,
            as_of: None,
            candles: make(500, 14400),
        },
        CandleFrameInput {
            timeframe: "15m".into(),
            symbol: "XAUUSD".into(),
            source: "mt5".into(),
            timezone: "UTC".into(),
            tick_size: 0.01,
            last_closed: false,
            stale: false,
            as_of: None,
            candles: make(500, 900),
        },
    ];
    let payload = encode_candles_bundle(&frames, 500, CANDLES_BUDGET_BYTES);
    assert!(
        payload.to_string().len() <= CANDLES_BUDGET_BYTES,
        "payload size {} exceeded {}",
        payload.to_string().len(),
        CANDLES_BUDGET_BYTES
    );
    assert_eq!(payload["truncated"], json!(true));
    let out_frames = payload["frames"].as_array().unwrap();
    assert_eq!(out_frames.len(), 3);
    assert_eq!(out_frames[0]["timeframe"], "1d");
    assert_eq!(out_frames[1]["timeframe"], "4h");
    assert_eq!(out_frames[2]["timeframe"], "15m");
}

#[test]
fn analysis_cache_hits_within_60s_and_deduplicates_in_flight() {
    let mut cache = AnalysisCandleCache::default();
    let tf = Timeframe::parse("4h").unwrap();
    let bars = synthetic_structure_candles();
    assert!(cache.begin_fetch("XAUUSD", tf));
    // Duplicate fetch while in-flight is deduplicated.
    assert!(!cache.begin_fetch("XAUUSD", tf));
    cache.put("XAUUSD", tf, bars.clone(), 1000.0);
    // Hit within 60s -> no new fetch needed.
    assert!(cache.get("XAUUSD", tf, 1059.0, None).is_some());
    // Expired at >= 60s -> cache miss.
    assert!(cache.get("XAUUSD", tf, 1060.0, None).is_none());
}

#[test]
fn drawing_twelve_items_produces_single_batch_save() {
    let candles = synthetic_structure_candles();
    let mut board = Board::default();
    let mut built = Vec::new();
    for i in 0..12 {
        let item = DrawItem::Level {
            price: 100.0 + i as f64,
            from_time: None,
            label: Some(format!("L{i}")),
            color: None,
            style: None,
            extend_bars: None,
            font_size: None,
            extras: Map::new(),
        };
        built.push(
            build_zoni_drawing(format!("zoni-{i}"), &item, &candles, 3600, 0.01, None).unwrap(),
        );
    }
    // Apply all 12 drawings in one batch -> exactly 1 save event with 12 mutations.
    board.replace(Vec::new());
    board.add_batch(built);
    let changes = board.take_changes();
    assert_eq!(changes.len(), 12);
    assert_eq!(board.drawings().len(), 12);
    // Draining again yields empty: only ONE batch save was produced.
    assert!(board.take_changes().is_empty());
}

#[test]
fn viewport_waves_group_nearby_items_and_split_far_items() {
    let base = 1_700_000_000i64;
    let candles: Vec<Candle> = (0..300)
        .map(|i| bar(base + i * 3600, 100.0, 105.0, 95.0, 102.0, 10.0))
        .collect();
    let a = DrawItem::Text {
        time: (base + 10 * 3600) as f64,
        price: 101.0,
        text: "A".into(),
        color: None,
        font_size: None,
        extras: Map::new(),
    };
    let b = DrawItem::Text {
        time: (base + 25 * 3600) as f64,
        price: 103.0,
        text: "B".into(),
        color: None,
        font_size: None,
        extras: Map::new(),
    };
    let c = DrawItem::Text {
        time: (base + 260 * 3600) as f64,
        price: 104.0,
        text: "C".into(),
        color: None,
        font_size: None,
        extras: Map::new(),
    };
    let refs = [&a, &b, &c];
    let waves = plan_viewport_waves(&refs, &candles, 3600, None, 100.0);
    assert_eq!(waves.len(), 2, "nearby A+B share wave 1; far C gets wave 2");
    assert_eq!(waves[0].indices, vec![0, 1]);
    assert_eq!(waves[1].indices, vec![2]);
}

#[test]
fn plot_clamping_never_returns_coordinates_outside_pane() {
    let p = clamp_point_in_plot(-500.0, 9999.0, 100.0, 50.0, 600.0, 400.0, 12.0).unwrap();
    assert!(p.0 >= 112.0 && p.0 <= 688.0);
    assert!(p.1 >= 62.0 && p.1 <= 438.0);
    assert!(clamp_point_in_plot(f64::NAN, 100.0, 0.0, 0.0, 500.0, 300.0, 8.0).is_none());
}

#[test]
fn stamp_exact_preserves_mcp_anchors_and_coalesce_merges_batch_mutations() {
    let candles = synthetic_structure_candles();
    let t1 = candles[4].time.value() as f64;
    let t2 = candles[12].time.value() as f64;
    let item = DrawItem::Zone {
        from_time: t1,
        to_time: Some(t2),
        extend_right: false,
        top: 112.345,
        bottom: 104.678,
        label: Some("OB H1".into()),
        color: Some("#2962ff".into()),
        opacity: Some(0.2),
        extend_bars: None,
        font_size: None,
        extras: Map::new(),
    };
    let target = build_zoni_drawing("zoni-target".into(), &item, &candles, 3600, 0.01, None)
        .expect("target");
    // Simulated pixel-rounded drawing created by Board::press/release.
    let created = Drawing::read(&json!({
        "id": "board-live-42",
        "type": "rectangle",
        "time": t1 + 123.0,
        "price": 112.5,
        "time2": t2 - 99.0,
        "price2": 104.5,
    }))
    .unwrap();
    let stamped = stamp_exact_zoni_drawing(&created, &target);
    assert_eq!(stamped.id(), "board-live-42");
    assert!((stamped.number("time").unwrap() - t1).abs() < 1e-6);
    assert!((stamped.number("price").unwrap() - 112.345).abs() < 1e-6);
    assert!((stamped.number("price2").unwrap() - 104.678).abs() < 1e-6);
    assert!(is_zoni_drawing(&stamped));

    // Multiple mutations for the same drawing collapse into one.
    let m1 = Mutation {
        id: "board-live-42".into(),
        before: None,
        after: Some(created.clone()),
    };
    let m2 = Mutation {
        id: "board-live-42".into(),
        before: Some(created),
        after: Some(stamped.clone()),
    };
    let collapsed = coalesce_mutations(vec![m1, m2]);
    assert_eq!(collapsed.len(), 1);
    assert!(collapsed[0].before.is_none());
    assert_eq!(collapsed[0].after.as_ref().unwrap(), &stamped);
}

#[test]
fn zoni_defaults_font_9_extend_15_pdh_trendline_and_alignments() {
    let candles = synthetic_structure_candles();
    let t0 = candles[4].time.value() as f64;
    let t1 = candles[10].time.value() as f64;

    // 1. PDH level defaults to horizontal trendline + extendFromCurrent 15 + right-aligned 7px.
    let pdh = DrawItem::Level {
        price: 120.0,
        from_time: Some(t0),
        label: Some("PDH".into()),
        color: None,
        style: None,
        extend_bars: None,
        font_size: None,
        extras: Map::new(),
    };
    assert_eq!(pdh.tool_id(), "trendline");
    let pdh_d = build_zoni_drawing("z-pdh".into(), &pdh, &candles, 3600, 0.01, None).unwrap();
    assert_eq!(pdh_d.value()["type"], "trendline");
    assert_eq!(pdh_d.current_bar_extension(), (true, 15));
    assert_eq!(pdh_d.font_size(), 8.0);
    assert_eq!(pdh_d.word("textAlign"), Some("right"));
    assert_eq!(pdh_d.number("price"), pdh_d.number("price2"));

    // 2. Level with extend_bars: Some(0) disables extension and uses plain horizontal.
    let plain = DrawItem::Level {
        price: 115.0,
        from_time: None,
        label: Some("Flat".into()),
        color: None,
        style: None,
        extend_bars: Some(0),
        font_size: None,
        extras: Map::new(),
    };
    assert_eq!(plain.tool_id(), "horizontal");
    let plain_d = build_zoni_drawing("z-flat".into(), &plain, &candles, 3600, 0.01, None).unwrap();
    assert_eq!(plain_d.value()["type"], "horizontal");
    assert_eq!(plain_d.font_size(), 8.0);

    // 3. Box/Zone defaults to 8px, extend 15, right-aligned, vertically centered inside.
    let zone = DrawItem::Zone {
        from_time: t0,
        to_time: Some(t1),
        extend_right: false,
        top: 110.0,
        bottom: 105.0,
        label: Some("Supply OB".into()),
        color: None,
        opacity: None,
        extend_bars: None,
        font_size: None,
        extras: Map::new(),
    };
    let zone_d = build_zoni_drawing("z-box".into(), &zone, &candles, 3600, 0.01, None).unwrap();
    assert_eq!(zone_d.current_bar_extension(), (true, 15));
    assert_eq!(zone_d.font_size(), 8.0);
    assert_eq!(zone_d.word("textAlign"), Some("right"));
    assert_eq!(
        zone_d.value()["rectangleSettings"]["textPlacement"],
        "inside"
    );
    assert_eq!(
        zone_d.value()["rectangleSettings"]["textVertical"],
        "middle"
    );

    // 4. Text tool defaults to 8px.
    let txt = DrawItem::Text {
        time: t1,
        price: 112.0,
        text: "Chú thích tiếng Việt".into(),
        color: None,
        font_size: None,
        extras: Map::new(),
    };
    let txt_d = build_zoni_drawing("z-txt".into(), &txt, &candles, 3600, 0.01, None).unwrap();
    assert_eq!(txt_d.font_size(), 8.0);
    assert_eq!(txt_d.word("text"), Some("Chú thích tiếng Việt"));
}

#[test]
fn five_parallel_draw_batches_preserve_all_items_and_labels() {
    let candles = synthetic_structure_candles();
    let t0 = candles[4].time.value() as f64;
    let t1 = candles[12].time.value() as f64;
    let batches: Vec<(String, Vec<DrawItem>)> = (0..5)
        .map(|i| {
            let item = DrawItem::Zone {
                from_time: t0,
                to_time: Some(t1),
                extend_right: false,
                top: 110.0 + i as f64,
                bottom: 105.0 + i as f64,
                label: Some(format!("Zone #{i}")),
                color: Some("#f23645".into()),
                opacity: None,
                extend_bars: None,
                font_size: None,
                extras: Map::new(),
            };
            (format!("mcp:{}", 200 + i), vec![item])
        })
        .collect();
    let (ids, merged) = merge_draw_batches(batches);
    assert_eq!(ids.len(), 5);
    assert_eq!(merged.len(), 5);
    for (i, item) in merged.iter().enumerate() {
        let expected = format!("Zone #{i}");
        assert_eq!(item.label_text(), Some(expected.as_str()));
        assert_eq!(item.custom_color(), Some("#f23645"));
        let d = build_zoni_drawing(format!("z-{i}"), item, &candles, 3600, 0.01, None).unwrap();
        assert_eq!(d.word("text"), Some(expected.as_str()));
    }
}

#[test]
fn positions_never_extend_from_the_current_bar() {
    let plan = DrawItem::Position {
        side: "long".into(),
        entry: 100.0,
        stop: 95.0,
        target: 110.0,
        from_time: 1_000.0,
        to_time: None,
        extend_bars: Some(15),
        font_size: None,
        extras: Map::new(),
    };
    assert_eq!(plan.wants_extend_bars(), None);
}

#[test]
fn rays_run_on_unless_told_to_stop() {
    let ray = |extend_bars| DrawItem::Tool {
        tool: "ray".into(),
        points: vec![(1_000.0, 1.0), (2_000.0, 2.0)],
        text: None,
        color: None,
        extend_bars,
        font_size: None,
        extras: Map::new(),
    };
    assert_eq!(ray(None).wants_extend_bars(), None);
    assert_eq!(ray(Some(20)).wants_extend_bars(), Some(20));
}

#[test]
fn expanded_options_apply_fib_level_colors_text_align_and_timeframe_visibility() {
    let candles = synthetic_structure_candles();
    let t0 = candles[4].time.value() as f64;
    let t1 = candles[12].time.value() as f64;
    let mut extras = Map::new();
    extras.insert("lineStyle".into(), json!("dashed"));
    extras.insert("width".into(), json!(2.0));
    extras.insert("textColor".into(), json!("#f59e0b"));
    extras.insert("textAlign".into(), json!("center"));
    extras.insert("textPosition".into(), json!("above"));
    extras.insert("visibleTimeframes".into(), json!(["15m", "1h"]));
    extras.insert(
        "fibLevels".into(),
        json!([
            {"value": 0.0, "color": "#787b86"},
            {"value": 0.618, "color": "#f59e0b", "lineStyle": "dashed", "width": 2.0},
            {"value": 1.0, "color": "#22c55e"}
        ]),
    );
    let item = DrawItem::Fib {
        t1,
        p1: 112.0,
        t2: t0,
        p2: 102.0,
        levels: None,
        color: Some("#2962ff".into()),
        extend_bars: Some(0),
        font_size: Some(11.0),
        extras,
    };
    let d = build_zoni_drawing("z-fib".into(), &item, &candles, 3600, 0.01, None).unwrap();
    assert_eq!(d.word("lineStyle"), Some("dashed"));
    assert_eq!(d.number("width"), Some(2.0));
    assert_eq!(d.word("textColor"), Some("#f59e0b"));
    assert_eq!(d.word("textAlign"), Some("center"));
    assert_eq!(d.word("textPosition"), Some("above"));
    assert!(d.is_on("15m"));
    assert!(d.is_on("1h"));
    assert!(!d.is_on("1d"));
    let val = d.value();
    let levels = val["fibSettings"]["levels"].as_array().unwrap();
    assert_eq!(levels.len(), 3);
    assert_eq!(levels[1]["value"], json!(0.618));
    assert_eq!(levels[1]["color"], json!("#f59e0b"));
    assert_eq!(levels[1]["colorMode"], json!("custom"));
}

#[test]
fn position_draw_and_update_support_partial_targets_and_be_target() {
    let candles = synthetic_structure_candles();
    let t0 = candles[10].time.value() as f64;
    let t1 = candles[20].time.value() as f64;
    let mut extras = Map::new();
    extras.insert("textColor".into(), json!("#ffffff"));
    extras.insert("textPosition".into(), json!("left"));
    extras.insert(
        "be_target".into(),
        json!({
            "price": 106.0,
            "label": "BE",
            "color": "#f59e0b",
            "width": 1.5,
            "style": "dashed",
            "textColor": "#f59e0b",
            "textPosition": "right"
        }),
    );
    extras.insert(
        "targets".into(),
        json!([
            {
                "price": 104.0,
                "percent": 40.0,
                "label": "TP1",
                "color": "#00bcd4",
                "width": 1.0,
                "style": "solid",
                "textColor": "#00bcd4",
                "textPosition": "right"
            },
            {
                "price": 101.0,
                "percent": 35.0,
                "label": "TP2",
                "color": "#22c55e",
                "width": 2.0,
                "style": "dotted",
                "textColor": "#22c55e",
                "textPosition": "center"
            }
        ]),
    );
    let item = DrawItem::Position {
        side: "short".into(),
        entry: 108.0,
        stop: 112.0,
        target: 98.0,
        from_time: t0,
        to_time: Some(t1),
        extend_bars: None,
        font_size: Some(10.0),
        extras,
    };
    crate::analysis_checks::check_draw_item(&item).unwrap();
    let d = build_zoni_drawing("z-pos".into(), &item, &candles, 3600, 0.01, None).unwrap();
    let be = zt_core::drawings::position_levels::be_target(&d).unwrap();
    assert!(be.enabled);
    assert!((be.price - 106.0).abs() < 1e-9);
    assert_eq!(be.label, "BE");
    let tps = zt_core::drawings::position_levels::targets(&d);
    assert_eq!(tps.len(), 2);
    assert_eq!(tps[0].percent, Some(40.0));
    assert_eq!(tps[1].text_position, "center");
    assert_eq!(d.word("positionSettings/textPosition"), Some("left"));

    // Updating be_target through update_zoni_drawing succeeds.
    let mut patch = Map::new();
    patch.insert("be_target".into(), json!(105.5));
    let m = update_zoni_drawing(&d, &patch).unwrap();
    let updated = m.after.unwrap();
    assert!(
        (zt_core::drawings::position_levels::be_target(&updated)
            .unwrap()
            .price
            - 105.5)
            .abs()
            < 1e-9
    );
}

#[test]
fn a_gap_price_entered_reports_how_much_is_filled_and_the_touches() {
    // Bullish gap 26787..27240 (bars 0 and 2), then price comes back down to 27091, leaves,
    // and the forming bar dips in again.
    const T: i64 = 1_700_000_000;
    let candles = vec![
        bar(T, 26700.0, 26787.0, 26650.0, 26760.0, 1.0),
        bar(T + 60, 26760.0, 27300.0, 26750.0, 27280.0, 1.0),
        bar(T + 120, 27280.0, 27500.0, 27240.0, 27450.0, 1.0),
        bar(T + 180, 27450.0, 27460.0, 27091.0, 27300.0, 1.0),
        bar(T + 240, 27300.0, 27400.0, 27250.0, 27380.0, 1.0),
    ];
    let live = bar(T + 300, 27380.0, 27390.0, 27150.0, 27200.0, 1.0);
    let ms = market_structure_with_live(&candles, Some(&live), 1, 1);
    let gap = ms
        .fvgs
        .iter()
        .find(|g| g.direction == "bullish" && g.bottom == 26787.0)
        .expect("the gap is still partly open");
    assert_eq!(gap.zone.touches, 2);
    assert_eq!(gap.zone.last_touch, Some(T + 300));
    assert_eq!(gap.zone.remaining_top, 27091.0);
    let expected = (27240.0 - 27091.0) / (27240.0 - 26787.0) * 100.0;
    assert!((gap.zone.filled_pct - expected).abs() < 1e-9);
    assert!(ms.includes_forming_bar);

    // Without the forming bar, only the first return counts.
    let closed = market_structure(&candles, 1, 1);
    let gap = closed
        .fvgs
        .iter()
        .find(|g| g.bottom == 26787.0)
        .expect("gap");
    assert_eq!(gap.zone.touches, 1);
}
