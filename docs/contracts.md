# Contracts

A contract is any shape that crosses a process: app to server (REST, WebSocket), server to
connector, server to MCP clients, and documents stored by the server (workspaces, drawings,
settings). Contracts are types in `zt-protocol` and the server's matching models.

Rules:

1. A field is added as optional; readers ignore fields they do not know.
2. Removing or changing the meaning of a field is a new version of the type, with both read
   during a transition.
3. Stored documents carry a version and are upgraded on read, never rewritten in place without
   a revision.
4. Every contract change is written in the type's doc comment and in CHANGELOG.md.
5. `services/core/src/zonetrading_core/connector/rules.py` and
   `services/connector/src/zonetrading_connector/rules.py` are mirrored copies so the
   connector package never imports `zonetrading_core`. Any change to relay allowlists or
   framing must update both files together (enforced by `test_rules_parity.py`).

## Shared contract fixtures

Real server response samples live in `crates/zt-protocol/fixtures/*.json` (generated from
`create_app()` with a temporary SQLite database and synthetic `example.com` data; no real
emails or tokens):

- **Server side**: `services/core/tests/contracts/test_fixtures.py` calls each route and
  asserts the response has the exact same key set and JSON value types at every level.
- **Rust side**: `crates/zt-protocol/tests/fixtures.rs` deserializes every fixture into its
  `zt-protocol` type, re-serializes it, and asserts no JSON keys are lost.
- **Updating fixtures** after an intentional contract change:

```powershell
# Windows PowerShell
$env:ZT_UPDATE_FIXTURES = "1"
.\.venv\Scripts\pytest -q services/core/tests/contracts/test_fixtures.py
Remove-Item Env:ZT_UPDATE_FIXTURES
cargo test -q -p zt-protocol
```

```bash
# Linux / macOS
ZT_UPDATE_FIXTURES=1 pytest -q services/core/tests/contracts/test_fixtures.py
cargo test -q -p zt-protocol
```
