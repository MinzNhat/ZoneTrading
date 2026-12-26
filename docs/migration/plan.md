# Migration plan

The app lives in the previous repository (`ZoneTradingAppRust`, folder `frontend/`) and moves
here one crate at a time. The previous repository keeps working until the last phase; nothing
is deleted there during the move.

## How every step is done

1. **Move verbatim.** Copy the files into their new crate with `git`-friendly paths. Change only
   what the move forces: `use` paths, crate names, `pub` visibility. Commit: `move: <what>`.
2. **Make it green.** `cargo check`, `cargo clippy -- -D warnings`, `cargo test`,
   `python scripts/check_layers.py`. The tests move with their code and must pass unchanged.
3. **Tidy in separate commits.** Split large files, replace `unwrap`, add error types, move a
   rule found in a screen down a layer. Commit: `tidy: <what>`. Never mix moving and changing.
4. **Update the inventory.** Mark the row in [inventory.md](inventory.md) and add a line to
   `CHANGELOG.md`.

A step is one pull request. A pull request that breaks a layer rule or drops a test is not
merged.

## Phases

| Phase | What | From (previous repo) | Into | Size |
|---|---|---|---|---|
| 0 | Skeleton, CI, SDK setup, docs | | everything | done |
| 1 | Pure domain | `foundation/src/domain` (not pine, indicators, analysis, pdf) | `zt-core` | ~21k lines |
| 2 | Pine engine | `foundation/src/domain/pine` | `zt-pine` | ~16.5k |
| 3 | Indicators and studies | `foundation/src/domain/indicators`, `footprint.rs` | `zt-studies` | ~7.9k |
| 4 | Contracts and use cases | `foundation/src/application` (not assistant), `runtime`, `pdf` | `zt-protocol`, `zt-application` | ~3.6k |
| 5 | Zoni | `foundation/src/application/assistant`, `domain/analysis*.rs` | `zt-assistant` | ~5.6k |
| 6 | Design system | `ui/src` | `zt-ui` | ~9.3k |
| 7 | App | `app/src` | `zt-app` | ~70k |
| 8 | Launcher | `admin/src` | `zt-admin` | ~5.3k |
| 9 | Server | `core/BE`, `core/desktop/zonetrading_server` | `services/core` | Python |
| 10 | Connector and EA | `core/connector`, `core/BE/fast_trade` | `services/connector` | Python, MQL5 |
| 11 | Packaging and releases | `scripts/*.iss`, Android signing, web page | `packaging/`, CI | |
| 12 | Quant | new | `zt-quant`, `bindings/python` | ADR 0004 |

### Phase 7 in detail (the largest debt)

`app/src/app.rs` and `app/src/app/*.rs` (about 12,000 lines) form one `App` that routes every
event and holds most state. It moves in this order:

1. Move `app/src/ui` and `app/src/infrastructure` (adapters) first; adapters implement the
   ports from phase 4.
2. Move each `app/src/features/<feature>` as a folder, smallest first.
3. Replace `App`'s per-feature fields and handlers with one controller per feature that owns
   its state and handles its events. The shell keeps only routing, layout and the event loop.
4. Rules found in controllers move to `zt-application` or `zt-core` with tests.

### Phase 9 in detail

- Keep the HTTP and WebSocket contracts the app uses (they become `zt-protocol` types).
- Add the MCP endpoint (the same tools as the hosted service) so a self-hosted server is
  complete.
- Replace any public registration with `host_policy.HostPolicy` (ADR 0002).
- Remove features that only made sense for the hosted service.

## What is not moved

- The multi-user hosted service (Cloudflare Worker, admin console, public sign-up): it stays
  in its private repository.
- Secrets, signing keys, local databases and build outputs.
- The old TypeScript web app and its tests.
