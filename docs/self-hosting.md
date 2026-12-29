# Self-hosting

A self-hosted ZoneTrading server is for you and up to five people you invite
([ADR 0002](adr/0002-personal-hosting.md)).

## Quick Start (No coding required — Windows)

If you just want to run ZoneTrading on Windows without touching Python or a terminal:

1. **Main PC (Host):** Download and install **`ZoneTradingAdmin-Setup-<version>.exe`** from
   [GitHub Releases](https://github.com/MinzNhat/ZoneTrading/releases/latest).
   - Open **ZoneTrading Admin** and complete the setup wizard to create your owner account.
   - Add your MT5 terminal in the **MT5** tab (optional — Binance & VN Stocks work out of the box).
   - Click **Open Web app** to start charting, or go to **Share** to enable a Cloudflare link /
     custom domain so you can open ZoneTrading from any browser or phone.
   - Go to **Apps** to generate a ready-to-install **Android APK** pre-configured for your server.
2. **Additional MT5 PC (Optional):** If you or an invited member have MT5 on another Windows PC,
   install **`ZoneTradingConnector-Setup.exe`** on that PC, open **Accounts & MT5** inside
   ZoneTrading to copy a connection code, and paste it into Connector.

> **Platform notes:** Windows 10/11 and Web are officially supported with pre-built installers.
> Android APK requires a Windows PC running ZoneTrading Admin to package and host the connection.
> Linux and macOS users can run the Python Core server and build `zt-app` from source (without
> Windows MT5).

## What you run

| Part | Where | What it does |
|---|---|---|
| ZoneTrading Admin (`zt-admin`) | your computer | starts the server, shows its state, makes app builds for this host |
| Server (`services/core`) | your computer or a small VPS | accounts, workspaces, drawings, paper trading, relay to connectors, MCP |
| Connector (`services/connector`) | each user's computer with MT5 | links that user's MT5 to the server |
| App (`zt-app`) | Windows, Android, browser | the chart |

## Install and run the server

Requires Python 3.11+.

```bash
python -m venv .venv
# Linux / macOS:
source .venv/bin/activate
# Windows PowerShell:
.\.venv\Scripts\Activate.ps1

pip install -e services/core
```

Start the server using the installed CLI entrypoint (or `uvicorn` directly):

```bash
zonetrading-core --host 127.0.0.1 --port 3000
# or:
uvicorn zonetrading_core.app.app:app --host 127.0.0.1 --port 3000
```

To also serve the built Web app at `/app/`, point `ZONETRADING_FRONTEND_DIST` at the web
bundle directory (or place it in the default data directory).

## Run from source

You can run ZoneTrading Admin (`zt-admin`) directly against the Python server from source by
setting `ZT_ADMIN_CORE` (`program|arg1|arg2...`):

```powershell
# Windows PowerShell (from the repository root)
$env:ZT_ADMIN_CORE = "$PWD\.venv\Scripts\python.exe|-m|zonetrading_core.desktop"
cargo run -p zt-admin
```

```bash
# Linux / macOS (from the repository root)
ZT_ADMIN_CORE="$PWD/.venv/bin/python|-m|zonetrading_core.desktop" cargo run -p zt-admin
```

Admin launches the server with `--service --data-dir <dir>` and communicates over a
per-run loopback RPC channel (`ZONETRADING_HOST_RPC`).

## Configuration

Settings are loaded from `<dataDir>/config.json` and may be overridden by environment
variables:

| Environment variable | Purpose | Default |
|---|---|---|
| `ZONETRADING_DATA_DIR` | Data directory (`config.json`, SQLite DB, logs, backups) | package directory |
| `ZONETRADING_HOST` | Bind address (`127.0.0.1` or `0.0.0.0` for LAN) | `127.0.0.1` |
| `ZONETRADING_PORT` | HTTP/WebSocket port | `3000` |
| `ZONETRADING_LOG_LEVEL` | `DEBUG`, `INFO`, `WARNING`, `ERROR` | `INFO` |
| `ZONETRADING_FRONTEND_DIST` | Directory containing the Web app (`index.html`) | none |
| `ZONETRADING_MARKET_PROVIDERS` | Optional comma-separated extra providers (e.g. `vn-stock`) | empty |
| `ZONETRADING_GUEST_ACCESS` | Allow unauthenticated read-only guest access (`true`/`false`) | `true` |

## Members and permissions

- The **owner** is the first account created on the host.
- Public sign-up is permanently disabled (`registrationEnabled: false`). The owner adds or
  invites members from Admin, up to the hard-coded cap of **5 members** (`HostPolicy`).
- **Read this host's MT5 data** (`hostData`): off by default for every member. The owner can
  toggle it per member in Admin → Users to let a member read quotes/candles from the host's
  MT5 terminal.
- **No host trading for members**: members can **never** place, modify, or close orders on
  the host's MT5 terminal. Each member trades only on their own MT5 through
  `services/connector`.

## Data sources

- **Binance** candles, ticks, and depth are fetched directly by each client app, never proxied
  through the server.
- **Vietnamese stocks (`vn-stock`)** are bar-only and served when enabled in
  `ZONETRADING_MARKET_PROVIDERS`.
- **Documents** (workspaces, templates, symbol drawings, chart/profile settings) live in the
  server's SQLite database with optimistic revision checks.

## MCP (Zoni) on self-hosted servers

Self-hosted servers include the same read/chart-control MCP bridge as the cloud worker:

- `POST /api/ai/link` — mints a per-user MCP link URL (`/mcp/<token>`, one active link per
  user; only the SHA-256 hash of the token is stored).
- `DELETE /api/ai/link` — revokes the active link.
- `WS /ws/ai` — connects the chart app to the server's MCP hub.
- `POST /mcp/<token>` — Streamable HTTP JSON-RPC endpoint for MCP clients
  (`2025-06-18`, `2025-03-26`, `2024-11-05`).

Order/trade execution tools (`order`, `trade`, `position`, `close`, `cancel`) are blocked at
the hub and never exposed over MCP.
