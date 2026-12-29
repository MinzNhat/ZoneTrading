use super::*;
use crate::host::Reply;
use zt_ui::components::Cell;

fn console() -> Console {
    let mut console = Console::default();
    let strings = json!({ "strings": {
        "mt5.status.connected": "Connected",
        "data.backup.done": "Saved to {path}",
        "mt5.select": "Choose one",
    }});
    say(&mut console, "i18n", json!({}), Ok(strings));
    console
}

fn say(console: &mut Console, method: &'static str, params: Value, reply: Reply) -> Vec<Effect> {
    console.answer(Answer {
        method,
        params,
        reply,
    })
}

fn account() -> Value {
    json!({ "available": true, "items": [{
        "instance": {"id": "a1", "name": "Demo", "role": "both", "login": 5, "server": "S",
            "terminalPath": "C:\\mt5\\terminal64.exe", "askPassword": false},
        "status": "connected", "connected": true, "ping": 261.6, "algo": true,
        "python": false, "account": {"login": 5, "company": "Broker"}, "errorText": ""}]})
}

fn presses(blocks: &[Block]) -> Vec<&Press> {
    let all = blocks.iter().filter_map(|block| match block {
        Block::Buttons(_, presses) | Block::Card(_, presses) => Some(presses),
        _ => None,
    });
    all.flatten().collect()
}

#[test]
fn accounts_show_their_state_and_need_a_choice() {
    let mut console = console();
    assert_eq!(
        console.open(Page::Mt5),
        [Effect::Ask("mt5_list", json!({}))]
    );
    say(&mut console, "mt5_list", json!({}), Ok(account()));
    let blocks = console.blocks();
    let row = blocks.iter().find_map(|block| match block {
        Block::Row { key, cells, .. } => Some((key.clone(), cells.clone())),
        _ => None,
    });
    let (key, cells) = row.unwrap();
    assert_eq!(cells[3], Cell("Connected · 262 ms".into(), Tone::Positive));
    assert_eq!(cells[2].0, "Broker / 5");
    let stop = |blocks: &[Block]| {
        let presses = presses(blocks);
        let stop = presses.iter().find(|press| press.key == "mt5.stop");
        stop.unwrap().enabled
    };
    assert!(!stop(&blocks));
    console.press(&key);
    assert!(stop(&console.blocks()));
    let asked = console.press("mt5.stop");
    assert_eq!(asked, [Effect::Ask("mt5_stop", json!({ "id": "a1" }))]);
}

#[test]
fn editing_sends_what_was_typed() {
    let mut console = console();
    console.open(Page::Mt5);
    say(&mut console, "mt5_list", json!({}), Ok(account()));
    console.press("mark|a1");
    console.press("mt5.edit");
    assert_eq!(console.step(), Some(Step::Mt5Edit));
    console.typed_in("mt5.name", json!("Main"));
    console.typed_in("mt5.password", json!("secret"));
    let [Effect::Ask("mt5_save", params)] = &console.press("mt5.save")[..] else {
        panic!("not saved");
    };
    assert_eq!(params["instance"]["name"], "Main");
    assert_eq!(params["instance"]["login"], 5);
    assert_eq!(params["password"], "secret");
    say(
        &mut console,
        "mt5_save",
        json!({}),
        Ok(json!({ "job": "j" })),
    );
    assert_eq!(
        console.poll(),
        Some(Effect::Ask("job", json!({ "id": "j" })))
    );
    let done = json!({ "state": "done", "result": {"id": "a1"} });
    say(&mut console, "job", json!({ "id": "j" }), Ok(done));
    assert_eq!((console.step(), console.poll()), (None, None));
    assert_eq!(console.typed("mt5.password"), "");
}

#[test]
fn broker_search_keeps_exact_names_and_server_selection_independent() {
    let mut console = console();
    say(&mut console, "mt5_new", json!({}), Ok(json!({})));
    let partial = console.typed_in("mt5.brokerQuery", json!("oand"));
    let [Effect::Ask("brokers", partial_params)] = &partial[..] else {
        panic!("not searched");
    };
    let exact = console.typed_in("mt5.brokerQuery", json!("OANDA"));
    let [Effect::Ask("brokers", params)] = &exact[..] else {
        panic!("not searched");
    };
    let result = json!({ "names": ["OANDA"], "broker": "OANDA",
        "servers": [{"name": "OANDA-Demo-1"}, {"name": "OANDA-Live-1"}] });
    say(&mut console, "brokers", params.clone(), Ok(result));
    assert!(
        console
            .panel()
            .unwrap()
            .body
            .iter()
            .any(|block| matches!(block,
        Block::SearchSelect { options, .. } if options.iter().any(|press| press.label == "OANDA")))
    );
    // An old response must not replace the exact result or the selected broker's servers.
    say(
        &mut console,
        "brokers",
        partial_params.clone(),
        Ok(json!({ "names": ["Other"] })),
    );
    assert_eq!(console.get("brokers")["names"], json!(["OANDA"]));
    let effects = console.press("mt5.broker|OANDA");
    let [Effect::Ask("brokers", params)] = &effects[..] else {
        panic!("no servers requested");
    };
    say(
        &mut console,
        "brokers",
        params.clone(),
        Ok(json!({"names": ["OANDA"],
        "broker": "OANDA", "servers": [{"name": "OANDA-Demo-1"}, {"name": "OANDA-Live-1"}] })),
    );
    console.press("pick|mt5.server|OANDA-Live-1");
    console.typed_in("mt5.login", json!(" 123456 "));
    console.typed_in("mt5.password", json!(" fixture Päss 🔒 "));
    console.typed_in("mt5.terminalPath", json!("C:\\Broker MT5\\terminal64.exe"));
    let [Effect::Ask("mt5_test", params)] = &console.press("mt5.try")[..] else {
        panic!("not tested");
    };
    assert_eq!(params["instance"]["server"], "OANDA-Live-1");
    assert_eq!(params["instance"]["login"], 123456);
    assert_eq!(
        params["instance"]["terminalPath"],
        "C:\\Broker MT5\\terminal64.exe"
    );
    assert_eq!(params["password"], " fixture Päss 🔒 ");
}

#[test]
fn mt5_picker_loads_once_and_prefills_after_discovery() {
    for product in [Product::Admin, Product::Connector] {
        let mut console = console();
        console.product = product;
        let new = json!({ "terminalPath": "", "role": "data" });
        let scan = [
            Effect::Ask(
                "brokers",
                json!({ "query": "", "broker": "", "server": "" }),
            ),
            Effect::Ask("installations", json!({})),
        ];
        assert_eq!(
            say(&mut console, "mt5_new", json!({}), Ok(new.clone())),
            scan
        );
        say(
            &mut console,
            "installations",
            json!({}),
            Ok(json!({ "job": "scan" })),
        );
        let found = json!([
            {"name": "Broker", "path": "C:\\Broker MT5\\"},
            {"name": "Removed", "path": "C:\\Gone", "stale": true},
            {"name": "Missing", "path": "C:\\Missing", "missing": true},
            {"name": "Data only", "path": ""}
        ]);
        let done = json!({ "state": "done", "result": found });
        say(&mut console, "job", json!({ "id": "scan" }), Ok(done));
        let path = "C:\\Broker MT5\\terminal64.exe";
        assert_eq!(console.typed("mt5.terminalPath"), path);
        let panel = console.panel().unwrap();
        let options = panel
            .body
            .iter()
            .find_map(|block| match block {
                Block::Select(_, options) => Some(options),
                _ => None,
            })
            .unwrap();
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].label, "Broker — C:\\Broker MT5");
        assert!(options[0].active);
        console.press("back");
        assert_eq!(
            say(&mut console, "mt5_new", json!({}), Ok(new)),
            [Effect::Ask(
                "brokers",
                json!({ "query": "", "broker": "", "server": "" })
            )]
        );
        assert_eq!(console.typed("mt5.terminalPath"), path);
    }
}

#[test]
fn mt5_picker_selects_any_terminal_and_keeps_manual_paths() {
    let mut console = console();
    let found: Vec<Value> = (0..15)
        .map(|i| json!({ "name": format!("Broker {i}"), "path": format!("C:\\MT5 {i}") }))
        .collect();
    say(&mut console, "installations", json!({}), Ok(json!(found)));
    let new = json!({ "terminalPath": "" });
    assert_eq!(
        say(&mut console, "mt5_new", json!({}), Ok(new)),
        [Effect::Ask(
            "brokers",
            json!({ "query": "", "broker": "", "server": "" })
        )]
    );
    assert_eq!(console.typed("mt5.terminalPath"), "");
    let panel = console.panel().unwrap();
    let options = panel
        .body
        .iter()
        .find_map(|block| match block {
            Block::Select(_, options) => Some(options),
            _ => None,
        })
        .unwrap();
    assert_eq!(options.len(), 15);
    console.press(&options[14].key);
    assert_eq!(
        console.typed("mt5.terminalPath"),
        "C:\\MT5 14\\terminal64.exe"
    );
    let custom = "D:\\Custom\\terminal64.exe";
    console.typed_in("mt5.terminalPath", json!(custom));
    assert_eq!(console.typed("mt5.pick"), custom);
    assert_eq!(
        console.press("mt5.browse"),
        [Effect::PickFile("mt5.terminalPath".into(), "exe")]
    );
    let [Effect::Ask("mt5_save", params)] = &console.press("mt5.save")[..] else {
        panic!("not saved");
    };
    assert_eq!(params["instance"]["terminalPath"], custom);
    say(
        &mut console,
        "installations",
        json!({}),
        Ok(json!([found[0]])),
    );
    assert_eq!(console.typed("mt5.terminalPath"), custom);
}

#[test]
fn mt5_picker_empty_results_keep_browse_and_closed_forms_untouched() {
    let mut console = console();
    say(
        &mut console,
        "mt5_new",
        json!({}),
        Ok(json!({ "terminalPath": "" })),
    );
    say(&mut console, "installations", json!({}), Ok(json!([])));
    let panel = console.panel().unwrap();
    assert!(!panel
        .body
        .iter()
        .any(|block| matches!(block, Block::Select(_, options)
            if options.iter().any(|press| press.key.starts_with("pick|mt5.pick|")))));
    assert!(panel.body.iter().any(|block| matches!(block,
        Block::Field { key, side: Some(press), .. }
            if key == "mt5.terminalPath" && press.key == "mt5.browse"
    )));
    console.press("back");
    let found = json!([{ "name": "Broker", "path": "C:\\MT5" }]);
    say(&mut console, "installations", json!({}), Ok(found));
    assert_eq!(console.step(), None);
    assert_eq!(console.typed("mt5.terminalPath"), "");
}

#[test]
fn results_and_problems_become_notices() {
    let mut console = console();
    console.open(Page::Data);
    say(
        &mut console,
        "backup_now",
        json!({}),
        Ok(json!({ "job": "b" })),
    );
    let result = json!({ "key": "data.backup.done", "values": {"path": "D:\\b.zip"} });
    let done = json!({ "state": "done", "result": result });
    say(&mut console, "job", json!({ "id": "b" }), Ok(done));
    let notice = console.notice().unwrap();
    assert_eq!(notice, &("Saved to D:\\b.zip".to_string(), Tone::Positive));
    let problem = Err(Problem::new("mt5.select"));
    say(&mut console, "mt5_stop", json!({}), problem);
    assert_eq!(console.notice().unwrap().0, "Choose one");
}

const FORMS: [&str; 9] = [
    "member.open",
    "member.open_code",
    "user.new",
    "user.policy_open",
    "domain.open",
    "data.schedule_open",
    "data.export_open",
    "set.open",
    "install.open",
];

#[test]
fn every_page_can_be_drawn_before_core_answers() {
    for product in [Product::Admin, Product::Connector] {
        let mut console = console();
        console.product = product;
        for page in Page::of(product) {
            console.open(*page);
            check(&console.blocks());
            let steps = console.guide();
            assert!(steps.len() > 2);
            assert!(steps.iter().all(|step| !step.text.is_empty()));
            assert!(console.panel().is_none());
            // Every form is a panel over the page, with a title.
            for key in FORMS {
                console.press(key);
                if let Some(panel) = console.panel() {
                    assert!(!panel.title.is_empty(), "{key}");
                    check(&panel.body);
                    assert!(!console.blocks().is_empty());
                }
                console.press("back");
            }
        }
    }
    fn check(blocks: &[Block]) {
        assert!(!blocks.is_empty());
        // The sheet draws at most twelve buttons of a line.
        for block in blocks {
            if let Block::Buttons(_, presses) | Block::Card(_, presses) = block {
                assert!(presses.len() <= 12);
            }
        }
    }
}

#[test]
fn saving_a_domain_turns_it_on() {
    let mut console = console();
    console.open(Page::Share);
    console.press("pick|domain.mode|direct");
    console.typed_in("domain.address", json!("chart.example.com"));
    let [Effect::Ask("domain_save", params)] = &console.press("domain.save")[..] else {
        panic!("not saved");
    };
    assert_eq!(params["mode"], "direct");
    let next = say(&mut console, "domain_save", json!({}), Ok(json!({})));
    assert_eq!(next[0], Effect::Ask("domain_start", json!({})));
}

#[test]
fn pictures_are_decoded() {
    assert_eq!(png_of("data:image/png;base64,iVBORw0="), b"\x89PNG\r");
    assert!(png_of("nothing").is_empty());
}

#[test]
fn apps_are_made_without_a_public_address() {
    let mut console = console();
    console.open(Page::Apps);
    let apps = |on: bool| {
        json!({ "address": "", "local": "http://127.0.0.1:1", "lan": "http://192.168.1.2:1",
            "lanOn": on, "apps": {"windows": "1 MB", "android": null} })
    };
    say(&mut console, "apps", json!({}), Ok(apps(false)));
    let asked = console.press("app.make|all");
    let [Effect::Confirm { yes, .. }] = &asked[..] else {
        panic!("the network is opened without asking");
    };
    let make = Effect::Ask("app_make", json!({ "platform": "all", "place": "lan" }));
    let lan = Effect::Ask("lan_enable", json!({}));
    assert_eq!(console.press(yes), [lan, make.clone()]);
    say(&mut console, "apps", json!({}), Ok(apps(true)));
    assert_eq!(console.press("app.make|all"), [make]);
}

#[test]
fn host_data_toggle_is_member_only_and_hides_host_trading() {
    let mut console = console();
    console.open(Page::Users);
    let users_payload = json!({
        "available": true,
        "passwordMin": 8,
        "host": "u-owner",
        "users": [
            {
                "id": "u-owner",
                "email": "owner@example.com",
                "displayName": "Owner",
                "enabled": true,
                "live": true,
                "mt5Indicators": false,
                "hostData": false,
                "trade": ["default"],
                "dataSource": "default",
                "sources": ["default"],
            },
            {
                "id": "u-member",
                "email": "member@example.com",
                "displayName": "Member",
                "enabled": true,
                "live": false,
                "mt5Indicators": false,
                "hostData": false,
                "trade": [],
                "dataSource": "default",
                "sources": ["default"],
            }
        ],
        "choices": {
            "trade": [{"id": "default", "name": "default", "role": "both"}],
            "data": [{"id": "default", "name": "default", "role": "both"}],
            "guest": [{"id": "none", "name": "none", "role": "both"}],
        },
        "policy": {"registration": false, "guest": false, "guestSource": "none"},
    });
    say(&mut console, "users", json!({}), Ok(users_payload));

    let has_switch = |panel_body: &[Block], target: &str| {
        panel_body
            .iter()
            .any(|b| matches!(b, Block::Switch { key, .. } if key == target))
    };

    // Owner edit: shows live trading, never shows hostData toggle.
    console.press("mark|u-owner");
    console.press("user.edit");
    let owner_panel = console.panel().unwrap();
    assert!(has_switch(&owner_panel.body, "user.live"));
    assert!(!has_switch(&owner_panel.body, "user.hostData"));
    console.press("back");

    // Member edit: shows hostData toggle (default off), never shows host trading.
    console.press("mark|u-member");
    console.press("user.edit");
    let member_panel = console.panel().unwrap();
    assert!(has_switch(&member_panel.body, "user.hostData"));
    assert!(!has_switch(&member_panel.body, "user.live"));
    assert!(!console.on("user.hostData"));

    // Toggling hostData on sends hostData: true in user_update.
    console.typed_in("user.hostData", json!(true));
    let [Effect::Ask("user_update", params)] = &console.press("user.save")[..] else {
        panic!("expected user_update");
    };
    assert_eq!(params["hostData"], json!(true));
}

#[test]
fn the_console_words_come_with_the_app_in_both_languages() {
    let mut console = Console::default();
    say(
        &mut console,
        "set_language",
        json!({}),
        Ok(json!({ "strings": {} })),
    );
    assert!(console.ready());
    assert_ne!(console.t("mt5.button.add"), "mt5.button.add");
    let english = dictionary(Language::En);
    let vietnamese = dictionary(Language::Vi);
    assert_eq!(english.len(), vietnamese.len());
    assert_eq!(english["mt5.button.add"], "Add");
    assert_eq!(vietnamese["mt5.button.add"], "Thêm");
}
