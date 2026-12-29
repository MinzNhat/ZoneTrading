//! Verifies that every shared contract fixture in `fixtures/*.json` deserializes into its
//! `zt-protocol` type and round-trips without dropping any JSON keys.

use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::PathBuf;

use zt_protocol::{
    apps::AppsAvailability,
    auth::{AuthConfig, AuthSession, AuthUser},
    connector::ConnectorListResponse,
    market::{CandlesResponse, MarketSource, MarketSymbol},
    mcp::AiLinkResponse,
    profile::{ChartSettingsResponse, DrawingsResponse, PaperBookResponse, PreferencesResponse},
    trading::{DealRecord, TradingState},
    workspaces::DocumentRecord,
};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

fn assert_no_keys_lost(original: &Value, roundtripped: &Value, path: &str) {
    match (original, roundtripped) {
        (Value::Object(orig), Value::Object(rt)) => {
            for (k, v) in orig {
                let child_path = format!("{path}.{k}");
                let rt_val = rt
                    .get(k)
                    .unwrap_or_else(|| panic!("Missing key {child_path} after round-trip"));
                assert_no_keys_lost(v, rt_val, &child_path);
            }
        }
        (Value::Array(orig), Value::Array(rt)) => {
            assert_eq!(orig.len(), rt.len(), "Array length mismatch at {path}");
            for (idx, (o, r)) in orig.iter().zip(rt.iter()).enumerate() {
                assert_no_keys_lost(o, r, &format!("{path}[{idx}]"));
            }
        }
        _ => {}
    }
}

fn check_fixture<T: DeserializeOwned + Serialize>(name: &str) {
    let path = fixtures_dir().join(format!("{name}.json"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("Failed to read fixture {}: {e}", path.display()));
    let original: Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("Invalid JSON in {}: {e}", path.display()));
    let typed: T = serde_json::from_value(original.clone())
        .unwrap_or_else(|e| panic!("Failed to deserialize {name} into protocol type: {e}"));
    let roundtripped = serde_json::to_value(&typed)
        .unwrap_or_else(|e| panic!("Failed to re-serialize {name}: {e}"));
    assert_no_keys_lost(&original, &roundtripped, name);
}

#[test]
fn all_shared_contract_fixtures_roundtrip_without_key_loss() {
    let checked = [
        "auth_config",
        "auth_login",
        "auth_me",
        "workspaces_put",
        "workspaces_list",
        "profile_preferences",
        "profile_chart_settings",
        "profile_drawings",
        "profile_paper",
        "market_sources",
        "market_symbols",
        "market_candles",
        "trading_state",
        "trading_history",
        "connector_list",
        "apps",
        "ai_link",
    ];

    check_fixture::<AuthConfig>("auth_config");
    check_fixture::<AuthSession>("auth_login");
    check_fixture::<AuthUser>("auth_me");
    check_fixture::<DocumentRecord>("workspaces_put");
    check_fixture::<Vec<DocumentRecord>>("workspaces_list");
    check_fixture::<PreferencesResponse>("profile_preferences");
    check_fixture::<ChartSettingsResponse>("profile_chart_settings");
    check_fixture::<DrawingsResponse>("profile_drawings");
    check_fixture::<PaperBookResponse>("profile_paper");
    check_fixture::<Vec<MarketSource>>("market_sources");
    check_fixture::<Vec<MarketSymbol>>("market_symbols");
    check_fixture::<CandlesResponse>("market_candles");
    check_fixture::<TradingState>("trading_state");
    check_fixture::<Vec<DealRecord>>("trading_history");
    check_fixture::<ConnectorListResponse>("connector_list");
    check_fixture::<AppsAvailability>("apps");
    check_fixture::<AiLinkResponse>("ai_link");

    // Ensure every fixture file on disk is covered by this test.
    let expected: BTreeSet<String> = checked.iter().map(|s| format!("{s}.json")).collect();
    let on_disk: BTreeSet<String> = std::fs::read_dir(fixtures_dir())
        .expect("fixtures dir must exist")
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| name.ends_with(".json"))
        .collect();
    assert_eq!(on_disk, expected, "Every fixture file must be tested");
}
