//! Verifies that `zt-application` decodes the shared `zt-protocol` contract fixtures.

use std::path::PathBuf;
use zt_application::{
    auth::{Policy, Session},
    drawings::{Place, Shelf, Step},
    workspaces::Record,
};

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("zt-protocol")
        .join("fixtures")
        .join(format!("{name}.json"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("Failed to read {}: {e}", path.display()))
}

#[test]
fn decodes_shared_auth_workspace_and_drawings_fixtures() {
    let policy = Policy::decode(&fixture("auth_config")).expect("auth_config must decode");
    assert!(!policy.registration_enabled);
    assert!(policy.password_sign_in);
    assert!(!policy.google);
    assert!(!policy.email_codes);
    assert!(!policy.account_tools);
    assert!(policy.has_feature("mcp"));
    assert!(policy.has_feature("paperSync"));

    // Legacy Cloud server omitting `features` keeps its boolean flags intact.
    let cloud = Policy::decode(
        br#"{"registrationEnabled":true,"google":true,"emailCodes":true,"accountTools":true}"#,
    )
    .expect("cloud config");
    assert!(cloud.features.is_empty());
    assert!(cloud.google);
    assert!(cloud.email_codes);
    assert!(cloud.account_tools);
    assert!(cloud.password_sign_in);

    let session = Session::decode(&fixture("auth_login")).expect("auth_login must decode");
    assert_eq!(session.account().email, "owner@example.com");

    let one = Record::decode_workspace(&fixture("workspaces_put")).expect("workspaces_put");
    assert_eq!(one.key, "ws-1");
    assert_eq!(one.revision, 1);

    let list = Record::decode_workspaces(&fixture("workspaces_list")).expect("workspaces_list");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].key, "ws-1");

    let mut shelf = Shelf::new(Place::new("XAUUSD"));
    assert_eq!(shelf.next(false), Some(Step::Load));
    assert!(shelf.answer(&fixture("profile_drawings"), false));
}
