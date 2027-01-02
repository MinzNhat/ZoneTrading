use super::{
    chat::{models_request, read_models, request, Item},
    tools::{grid_blocks, parse, specs},
    Command, Conversation, Failure, Layout, Provider,
};
use serde_json::{json, Value};

fn body(request: &super::Request) -> Value {
    serde_json::from_slice(&request.body).unwrap()
}

#[test]
fn tools_parse_and_check_their_inputs() {
    assert_eq!(
        parse("set_theme", &json!({"theme": "light"})),
        Ok(Command::Theme { light: true })
    );
    assert_eq!(
        parse("set_accent", &json!({"colour": "#22c55e"})),
        Ok(Command::Accent(Some(0x22c55e)))
    );
    assert_eq!(
        parse("set_accent", &json!({"colour": "default"})),
        Ok(Command::Accent(None))
    );
    assert!(parse("set_accent", &json!({"colour": "green"})).is_err());
    assert_eq!(
        parse("set_layout", &json!({"columns": 4, "rows": 4})),
        Ok(Command::Layout(Layout::Grid {
            columns: 4,
            rows: 4
        }))
    );
    assert!(parse("set_layout", &json!({"columns": 5, "rows": 4})).is_err());
    assert!(parse("set_layout", &json!({"columns": 16, "rows": 1})).is_ok());
    let wide = json!({"charts": [
        {"x": 0, "y": 0, "wide": 12, "tall": 4},
        {"x": 0, "y": 4, "wide": 16, "tall": 12},
        {"x": 12, "y": 0, "wide": 4, "tall": 4}
    ]});
    assert!(matches!(
        parse("set_layout", &wide),
        Ok(Command::Layout(Layout::Blocks(blocks))) if blocks.len() == 3
    ));
    let overlap = json!({"charts": [
        {"x": 0, "y": 0, "wide": 8, "tall": 8},
        {"x": 4, "y": 4, "wide": 8, "tall": 8}
    ]});
    assert!(parse("set_layout", &overlap).is_err());
    let outside = json!({"charts": [{"x": 10, "y": 0, "wide": 8, "tall": 4}]});
    assert!(parse("set_layout", &outside).is_err());
    assert!(parse("set_layout", &json!({})).is_err());
    let Ok(Command::Timeframe { chart, timeframe }) =
        parse("set_timeframe", &json!({"timeframe": "H4", "chart": 2}))
    else {
        panic!("timeframe");
    };
    assert_eq!((chart, timeframe.as_str()), (Some(1), "4h"));
    assert!(parse("set_timeframe", &json!({"timeframe": "4h", "chart": 0})).is_err());
    assert!(matches!(
        parse("zoom_chart", &json!({"chart": 2, "zoom": false})),
        Ok(Command::ZoomChart {
            chart: Some(1),
            on: false
        })
    ));
    assert!(matches!(
        parse("zoom_chart", &json!({})),
        Ok(Command::ZoomChart {
            chart: None,
            on: true
        })
    ));
    assert!(parse("zoom_chart", &json!({"zoom": "yes"})).is_err());
    assert!(parse("place_order", &json!({})).is_err());
    assert!(parse("write_pine", &json!({"source": "  "})).is_err());
    assert!(parse("get_state", &json!({})).unwrap().is_read_only());
    assert!(!parse("duplicate_workspace", &json!({}))
        .unwrap()
        .is_read_only());
    // Every tool the providers are told about can be read back.
    for tool in specs() {
        let sample = match tool.name {
            "set_theme" => json!({"theme": "dark"}),
            "set_accent" => json!({"colour": "default"}),
            "set_interface_size" => json!({"size": "125"}),
            "set_language" => json!({"language": "vi"}),
            "set_layout" => json!({"preset": "4"}),
            "focus_chart" => json!({"chart": 1}),
            "set_timeframe" => json!({"timeframe": "1h"}),
            "set_chart_type" => json!({"type": "line"}),
            "set_symbol" | "rename_workspace" | "select_workspace" => {
                json!({"symbol": "BTCUSDT", "name": "A"})
            }
            "set_quick_trade_bar" => json!({"place": "top"}),
            "write_pine" => json!({"source": "//@version=6\nindicator(\"x\")"}),
            "set_chart_setting" => json!({"key": "trade.lineStyle", "value": "solid"}),
            "set_time_zone" => json!({"zone": "UTC"}),
            "set_favourite_timeframes" => json!({"add": ["1h"]}),
            "add_indicator" => json!({"indicator": "ema"}),
            "set_indicator_inputs" => json!({"indicator": "EMA", "inputs": {"period": 9}}),
            "remove_indicator" => json!({"indicator": "EMA"}),
            "open_guide" => json!({"guide": "app"}),
            "delete_workspace" => json!({"name": "Zoni TEST 1"}),
            "draw" => json!({
                "items": [{"kind": "level", "price": 2650.0, "label": "Key"}]
            }),
            "update_drawing" => json!({"id": "zoni-1", "label": "Updated"}),
            "delete_drawings" => json!({"ids": "zoni_all"}),
            "focus_area" => json!({"from_time": 1_700_000_000.0, "to_time": 1_700_050_000.0}),
            _ => json!({}),
        };
        let command =
            parse(tool.name, &sample).unwrap_or_else(|why| panic!("{}: {why}", tool.name));
        assert!(!command.describe(true).is_empty() && !command.describe(false).is_empty());
    }
}

#[test]
fn a_grid_fills_the_board_and_keeps_charts_by_number() {
    let blocks = grid_blocks(4, 4, 3);
    assert_eq!(blocks.len(), 16);
    let area: usize = blocks
        .iter()
        .map(|(block, _)| block.wide * block.tall)
        .sum();
    assert_eq!(area, 16 * 16);
    assert_eq!(blocks[2].1, Some(2));
    assert_eq!(blocks[3].1, None);
}

#[test]
fn claude_requests_and_replies_round_trip() {
    let mut chat = Conversation::default();
    chat.ask("Bố cục 4 chart");
    let request = request(
        Provider::Claude,
        "k",
        "claude-opus-5-6",
        "sys",
        &chat,
        &specs(),
    );
    assert_eq!(request.url, "https://api.anthropic.com/v1/messages");
    assert!(request.headers.iter().any(|(name, value)| *name
        == "anthropic-dangerous-direct-browser-access"
        && value == "true"));
    let sent = body(&request);
    assert_eq!(sent["fallbacks"], "default");
    assert_eq!(sent["output_config"]["effort"], "medium");
    assert_eq!(sent["messages"][0]["content"][0]["text"], "Bố cục 4 chart");
    let answer = json!({
        "stop_reason": "tool_use",
        "content": [
            {"type": "thinking", "thinking": "", "signature": "sig"},
            {"type": "text", "text": "Mình đổi nhé."},
            {"type": "tool_use", "id": "toolu_1", "name": "set_layout", "input": {"preset": "4"}}
        ]
    });
    let reply = chat
        .take(Provider::Claude, 200, answer.to_string().as_bytes())
        .unwrap();
    assert_eq!(reply.text, "Mình đổi nhé.");
    assert_eq!(reply.calls[0].1, "set_layout");
    assert!(chat.waiting_calls());
    chat.answer(vec![(
        "toolu_1".into(),
        "set_layout".into(),
        "done".into(),
        false,
    )]);
    let again = body(&super::chat::request(
        Provider::Claude,
        "k",
        "claude-opus-5-6",
        "sys",
        &chat,
        &specs(),
    ));
    // The thinking block goes back unchanged, the result follows in a user turn.
    assert_eq!(again["messages"][1]["content"][0]["signature"], "sig");
    assert_eq!(again["messages"][2]["content"][0]["type"], "tool_result");
    // Older models get neither effort nor fallbacks.
    let old = body(&super::chat::request(
        Provider::Claude,
        "k",
        "claude-haiku-4-5",
        "sys",
        &chat,
        &specs(),
    ));
    assert!(old.get("fallbacks").is_none() && old.get("output_config").is_none());
}

#[test]
fn openai_and_gemini_shapes() {
    let mut chat = Conversation::default();
    chat.ask("light theme");
    let answer = json!({"choices": [{"message": {"content": null, "tool_calls": [
        {"id": "c1", "type": "function", "function": {"name": "set_theme", "arguments": "{\"theme\":\"light\"}"}}
    ]}}]});
    let reply = chat
        .take(Provider::OpenAi, 200, answer.to_string().as_bytes())
        .unwrap();
    assert_eq!(reply.calls[0].2["theme"], "light");
    chat.answer(vec![(
        "c1".into(),
        "set_theme".into(),
        "done".into(),
        false,
    )]);
    let sent = body(&request(
        Provider::OpenAi,
        "k",
        "gpt-x",
        "sys",
        &chat,
        &specs(),
    ));
    assert_eq!(sent["messages"][0]["role"], "system");
    assert_eq!(
        sent["messages"][2]["tool_calls"][0]["function"]["name"],
        "set_theme"
    );
    assert_eq!(sent["messages"][3]["role"], "tool");

    let mut chat = Conversation::default();
    chat.ask("dark");
    let answer = json!({"candidates": [{"content": {"role": "model", "parts": [
        {"functionCall": {"name": "set_theme", "args": {"theme": "dark"}}, "thoughtSignature": "abc"}
    ]}}]});
    let reply = chat
        .take(Provider::Gemini, 200, answer.to_string().as_bytes())
        .unwrap();
    assert_eq!(reply.calls.len(), 1);
    chat.answer(vec![(
        reply.calls[0].0.clone(),
        "set_theme".into(),
        "done".into(),
        false,
    )]);
    let request = request(Provider::Gemini, "k", "gemini-x", "sys", &chat, &specs());
    assert!(request.url.ends_with("/models/gemini-x:generateContent"));
    let sent = body(&request);
    assert_eq!(sent["contents"][1]["parts"][0]["thoughtSignature"], "abc");
    assert_eq!(
        sent["contents"][2]["parts"][0]["functionResponse"]["name"],
        "set_theme"
    );
}

#[test]
fn failures_never_carry_the_providers_message() {
    let mut chat = Conversation::default();
    let refused = json!({"error": {"type": "authentication_error", "message": "bad key sk-123"}});
    assert_eq!(
        chat.take(Provider::Claude, 401, refused.to_string().as_bytes()),
        Err(Failure::Key)
    );
    let odd = json!({"error": {"type": "invalid_request_error", "message": "secret"}});
    assert_eq!(
        chat.take(Provider::Claude, 400, odd.to_string().as_bytes()),
        Err(Failure::Other(400, "invalid_request_error".into()))
    );
    assert_eq!(
        chat.take(
            Provider::Claude,
            200,
            b"{\"stop_reason\":\"refusal\",\"content\":[]}"
        ),
        Err(Failure::Refused)
    );
    assert!(chat.turns.is_empty());
    chat.ask("x");
    chat.drop_unanswered();
    assert!(chat.turns.is_empty());
    assert!(matches!(Item::Text("a".into()), Item::Text(_)));
}

#[test]
fn model_lists_put_the_best_first() {
    let claude = json!({"data": [{"id": "claude-haiku-5-5"}, {"id": "claude-opus-5-6"}]});
    let list = read_models(Provider::Claude, 200, claude.to_string().as_bytes()).unwrap();
    assert_eq!(list[0], "claude-opus-5-6");
    let openai = json!({"data": [
        {"id": "gpt-old", "created": 1}, {"id": "gpt-new", "created": 9}, {"id": "gpt-x-tts", "created": 10}
    ]});
    let list = read_models(Provider::OpenAi, 200, openai.to_string().as_bytes()).unwrap();
    assert_eq!(list, vec!["gpt-new", "gpt-old"]);
    let gemini = json!({"models": [
        {"name": "models/gemini-flash", "supportedGenerationMethods": ["generateContent"]},
        {"name": "models/gemini-pro", "supportedGenerationMethods": ["generateContent"]},
        {"name": "models/embedding-1", "supportedGenerationMethods": ["embedContent"]}
    ]});
    let list = read_models(Provider::Gemini, 200, gemini.to_string().as_bytes()).unwrap();
    assert_eq!(list, vec!["gemini-pro", "gemini-flash"]);
    assert!(models_request(Provider::Gemini, "k")
        .url
        .contains("pageSize"));
}

#[test]
fn pictures_go_to_each_provider() {
    use super::chat::{base64, image_media};
    assert_eq!(base64(b"Man"), "TWFu");
    assert_eq!(base64(b"Ma"), "TWE=");
    assert_eq!(base64(b"M"), "TQ==");
    assert_eq!(image_media(&[0x89, b'P', b'N', b'G', 0]), Some("image/png"));
    assert_eq!(image_media(b"hello"), None);
    let mut conv = Conversation::default();
    conv.ask_with("like this", vec![("image/png".into(), "AAAA".into())]);
    let claude = request(Provider::Claude, "k", "claude-opus-5-6", "s", &conv, &[]);
    let claude = body(&claude);
    let content = &claude["messages"][0]["content"];
    assert_eq!(content[0]["type"], "image");
    assert_eq!(content[0]["source"]["media_type"], "image/png");
    assert_eq!(content[1]["text"], "like this");
    let openai = request(Provider::OpenAi, "k", "gpt-5", "s", &conv, &[]);
    let openai = body(&openai);
    let user = openai["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["role"] == "user")
        .unwrap()
        .clone();
    assert_eq!(
        user["content"][0]["image_url"]["url"],
        "data:image/png;base64,AAAA"
    );
    let gemini = request(Provider::Gemini, "k", "gemini-3-pro", "s", &conv, &[]);
    let gemini = body(&gemini);
    assert_eq!(
        gemini["contents"][0]["parts"][0]["inlineData"]["mimeType"],
        "image/png"
    );
}

#[test]
fn chart_settings_are_checked_against_their_keys() {
    use super::tools::SettingLayer;
    use zt_application::chart_settings::Key;
    assert_eq!(
        parse(
            "set_chart_setting",
            &json!({"key": "trade.lineStyle", "value": "dashed"})
        ),
        Ok(Command::ChartSetting {
            chart: None,
            layer: SettingLayer::All,
            key: Key::TradeLevelStyle,
            value: Some(json!("dashed")),
        })
    );
    // A word the field does not take, and a layer it may not live on.
    assert!(parse(
        "set_chart_setting",
        &json!({"key": "trade.lineStyle", "value": "wavy"})
    )
    .is_err());
    let narrow = json!({"key": "trade.lineWidth", "value": 1, "scope": "symbol"});
    assert!(parse("set_chart_setting", &narrow).is_err());
    // "40" stands for 40; a number out of range is refused; null resets.
    let typed = json!({"key": "news.lineOpacity", "value": "40", "scope": "symbol", "chart": 2});
    assert_eq!(
        parse("set_chart_setting", &typed),
        Ok(Command::ChartSetting {
            chart: Some(1),
            layer: SettingLayer::Symbol,
            key: Key::NewsLineOpacity,
            value: Some(json!(40)),
        })
    );
    assert!(parse(
        "set_chart_setting",
        &json!({"key": "news.lineOpacity", "value": 5})
    )
    .is_err());
    let reset = parse(
        "set_chart_setting",
        &json!({"key": "news.lineOpacity", "value": null}),
    );
    assert!(matches!(
        reset,
        Ok(Command::ChartSetting { value: None, .. })
    ));
    assert!(parse("set_chart_setting", &json!({"key": "made.up", "value": 1})).is_err());
}

#[test]
fn zones_timeframes_indicators_and_guides_parse() {
    use super::tools::Guide;
    use zt_core::market::Timeframe;
    assert_eq!(
        parse("set_time_zone", &json!({"zone": "UTC+7"})),
        Ok(Command::TimeZone("UTC+7".into()))
    );
    assert!(parse("set_time_zone", &json!({"zone": "Asia/Ho_Chi_Minh"})).is_ok());
    assert!(parse("set_time_zone", &json!({"zone": "Mars/Base"})).is_err());
    use super::tools::favourites_after;
    use zt_core::market::BarTimeframes;
    let frame = |name: &str| Timeframe::parse(name).unwrap();
    let frames = parse(
        "set_favourite_timeframes",
        &json!({"add": ["2h", "2h"], "remove": ["1s"]}),
    );
    assert_eq!(
        frames,
        Ok(Command::FavouriteTimeframes {
            add: vec![frame("2h")],
            remove: vec![frame("1s")],
            only: None,
        })
    );
    // Adding one keeps every favourite already there.
    let usual = BarTimeframes::default();
    let after = favourites_after(usual, &[frame("2h")], &[], None);
    assert!(after.has(frame("2h")) && after.has(frame("5m")) && after.has(frame("1w")));
    let after = favourites_after(usual, &[], &[frame("5m")], None);
    assert!(!after.has(frame("5m")) && after.has(frame("15m")));
    let only = [frame("2h"), frame("1d")];
    let after = favourites_after(usual, &[], &[], Some(&only));
    assert_eq!(after.text(), "2h,1d");
    assert!(parse("set_favourite_timeframes", &json!({"add": ["7x"]})).is_err());
    assert!(parse("set_favourite_timeframes", &json!({})).is_err());
    // By id, short id or name; inputs fit what each takes.
    let added = parse(
        "add_indicator",
        &json!({"indicator": "rsi", "inputs": {"period": "21"}}),
    );
    assert_eq!(
        added,
        Ok(Command::AddIndicator {
            chart: None,
            definition: "builtin.rsi",
            inputs: vec![("period".into(), json!(21))],
        })
    );
    let wrong = json!({"indicator": "builtin.rsi", "inputs": {"length": 9}});
    assert!(parse("add_indicator", &wrong)
        .unwrap_err()
        .contains("period"));
    assert!(parse("add_indicator", &json!({"indicator": "made up"})).is_err());
    assert!(parse(
        "set_indicator_inputs",
        &json!({"indicator": "RSI", "inputs": {}})
    )
    .is_err());
    assert_eq!(
        parse("open_guide", &json!({"guide": "pine_editor"})),
        Ok(Command::OpenGuide(Guide::PineEditor))
    );
    assert!(parse("get_chart_settings", &json!({}))
        .unwrap()
        .is_read_only());
    // Every new tool is offered to the model.
    let names: Vec<&str> = specs().iter().map(|one| one.name).collect();
    for name in [
        "get_chart_settings",
        "set_chart_setting",
        "set_time_zone",
        "set_favourite_timeframes",
        "add_indicator",
        "set_indicator_inputs",
        "remove_indicator",
        "open_guide",
    ] {
        assert!(names.contains(&name), "{name}");
    }
}

#[test]
fn an_analysis_group_is_kept_and_deleted_together() {
    let drawn = parse(
        "draw",
        &json!({ "group": " xau-h1 ", "items": [{ "kind": "level", "price": 2650.0 }] }),
    )
    .unwrap();
    assert!(matches!(drawn, Command::Draw { group: Some(ref g), .. } if g == "xau-h1"));
    let gone = parse("delete_drawings", &json!({ "group": "xau-h1" })).unwrap();
    assert!(matches!(
        gone,
        Command::DeleteDrawings { target: crate::DeleteTarget::Group(ref g), .. } if g == "xau-h1"
    ));
    assert!(parse("delete_drawings", &json!({})).is_err());
}

#[test]
fn calendar_and_order_flow_reads_need_no_confirmation() {
    let calendar = parse(
        "get_calendar",
        &json!({ "currencies": ["usd"], "min_impact": "high" }),
    )
    .unwrap();
    assert!(calendar.is_read_only());
    assert!(matches!(
        calendar,
        Command::GetCalendar { ref currencies, ref min_impact }
            if currencies == &["USD".to_string()] && min_impact == "High"
    ));
    assert!(parse("get_candles", &json!({ "before": -5 })).is_err());
    assert!(parse("get_candles", &json!({ "before": "soon" })).is_err());
    assert!(parse("get_candles", &json!({ "before": 1_767_225_600 })).is_ok());
    let flow = parse("get_order_flow", &json!({ "count": 30 })).unwrap();
    assert!(flow.is_read_only());
}
