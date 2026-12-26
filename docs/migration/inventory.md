# Inventory

Every module of the previous repository and where it goes. Status: `todo`, `moved` (verbatim,
green), `tidied` (refactored after the move), `dropped` (with the reason).

## `frontend/foundation`

| From | Lines | Into | Status |
|---|---:|---|---|
| `domain/clock.rs`, `session.rs`, `time_zone.rs` | 574 | `zt-core::time` | moved |
| `domain/market.rs`, `symbols.rs`, `symbol_match.rs`, `connections.rs` | 1,303 | `zt-core::market` | moved (except `symbols.rs`: blocked on `application::direct_feed`) |
| `domain/series.rs`, `live_candle.rs` | 304 | `zt-core::series` | moved |
| `domain/drawings/` | 12,161 | `zt-core::drawings` | moved |
| `domain/layout.rs`, `arrangement.rs`, `chart_settings.rs`, `setting_rows.rs`, `viewport.rs` | 2,724 | `zt-core::layout` | moved (except `chart_settings.rs`: blocked on `indicators::studies::bubbles::Rules`) |
| `domain/trading.rs`, `order_planning.rs`, `trading_panels.rs`, `device_paper.rs` | 1,743 | `zt-core::trading` | moved (except `order_planning.rs`, `device_paper.rs`: blocked on `symbols.rs`) |
| `domain/replay_steps.rs`, `replay_trading.rs` | 996 | `zt-core::trading` (replay) | moved (except `replay_trading.rs`: blocked on `order_planning.rs`) |
| `domain/shortcuts.rs`, `quick_ring.rs` | 782 | `zt-core::layout` (input maps) | moved |
| `domain/pine/` | 16,520 | `zt-pine` | todo |
| `domain/indicators/`, `footprint.rs` | 7,888 | `zt-studies` | todo |
| `domain/analysis.rs`, `analysis_checks.rs`, `analysis_tools.rs` | 2,707 | `zt-assistant` | todo |
| `domain/pdf/` | 573 | `zt-application::export` | todo |
| `application/auth.rs`, `workspaces.rs`, `drawings.rs` | 1,773 | `zt-application` | todo |
| `application/candle_page.rs`, `direct_feed.rs`, `sample_market.rs` | 698 | `zt-application::market` | todo |
| `application/assistant/` | 2,883 | `zt-assistant` | todo |
| `runtime/` | 492 | `zt-application::runtime` | todo |
| `bin/resource_probe.rs` | 43 | `zt-app` (dev tool) | todo |

## `frontend/ui`, `frontend/app`, `frontend/admin`

| From | Lines | Into | Status |
|---|---:|---|---|
| `ui/src` | 9,344 | `zt-ui` | todo |
| `app/src/infrastructure` | 2,148 | `zt-app::adapters` | todo |
| `app/src/ui` | 5,433 | `zt-app::shell` | todo |
| `app/src/app.rs`, `app/src/app/` | 12,250 | `zt-app::shell` + feature controllers | todo |
| `app/src/features/chart` | 8,889 | `zt-app::features::chart` | todo |
| `app/src/features/trading` | 6,586 | `zt-app::features::trading` | todo |
| `app/src/features/drawings` | 4,008 | `zt-app::features::drawings` | todo |
| `app/src/features/assistant` | 3,474 | `zt-app::features::assistant` | todo |
| `app/src/features/pine_editor` | 2,601 | `zt-app::features::pine_editor` | todo |
| `app/src/features/chart_panes` | 2,237 | `zt-app::features::chart_panes` | todo |
| `app/src/features/navbar` | 2,191 | `zt-app::features::navbar` | todo |
| `app/src/features/chart_settings` | 2,115 | `zt-app::features::chart_settings` | todo |
| `app/src/features/connections` | 1,589 | `zt-app::features::connections` | todo |
| `app/src/features/settings_dialog` | 1,494 | `zt-app::features::settings_dialog` | todo |
| `app/src/features/workspaces` | 1,436 | `zt-app::features::workspaces` | todo |
| `app/src/features/market` | 1,425 | `zt-app::features::market` | todo |
| `app/src/features/auth` | 1,193 | `zt-app::features::auth` | todo |
| `app/src/features/symbol_search` | 1,041 | `zt-app::features::symbol_search` | todo |
| `app/src/features/quick_ring` | 974 | `zt-app::features::quick_ring` | todo |
| other features (account_tools, alerts, appearance_sync, chart_controls, console, hub, indicators, paper_sync, replay, self_check, shortcuts, telegram, updates) | 4,859 | `zt-app::features::*` | todo |
| `admin/src` | 5,257 | `zt-admin` | todo |

## `frontend/core` (Python)

| From | Into | Status |
|---|---|---|
| `BE/` (routes, market data, trading, assistant relay) | `services/core` | todo |
| `desktop/zonetrading_server` | `services/core` | todo |
| `BE/fast_trade` (EA) | `services/connector/ea` | todo |
| `connector/` | `services/connector` | todo |
| `desktop/launcher.py`, installer | dropped: replaced by `zt-admin` | todo |

## Other

| From | Into | Status |
|---|---|---|
| `patches/`, `makepad-sdk.json` | `third_party/makepad` | moved (29 patches) |
| `scripts/*.iss`, `build_admin.py` | `packaging/` | todo |
| `signing/` | never committed here; CI secrets | dropped |
