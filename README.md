<p align="center">
  <img src="assets/brand/zonetrading-icon.png" alt="ZoneTrading" height="88">
</p>

<h1 align="center">ZoneTrading</h1>

<p align="center">
  <strong>Open-source charting &amp; trading terminal built in Rust for Windows, Android, and Web.</strong><br>
  Your own MT5, a clean-room Pine Script engine, and Zoni - an AI assistant that works the chart for you.
</p>

<p align="center">
  <strong>English</strong> &nbsp;·&nbsp;
  <a href="README.vi.md">Tiếng Việt</a> &nbsp;·&nbsp;
  <a href="https://github.com/MinzNhat/ZoneTrading/releases/latest">Download Latest</a> &nbsp;·&nbsp;
  <a href="https://zonetrading.zone-trading.workers.dev">Live Demo</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <img alt="Windows 10 | 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Android ARM64" src="https://img.shields.io/badge/Android-ARM64-3DDC84?style=flat-square&logo=android&logoColor=white">
  <img alt="WebAssembly" src="https://img.shields.io/badge/Web-WebAssembly-654FF0?style=flat-square&logo=webassembly&logoColor=white">
  <img alt="Rust 1.100+" src="https://img.shields.io/badge/Rust-1.100%2B-DEA584?style=flat-square&logo=rust&logoColor=black">
  <img alt="UI: Makepad" src="https://img.shields.io/badge/UI-Makepad-0EA5E9?style=flat-square">
  <a href="LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/License-AGPL--3.0-2563EB?style=flat-square"></a>
  <a href="https://github.com/MinzNhat/ZoneTrading/releases/latest"><img alt="Latest Release" src="https://img.shields.io/github/v/release/MinzNhat/ZoneTrading?label=Release&color=10B981&style=flat-square"></a>
</p>

<p align="center">
  <img src="docs/images/landing.webp" alt="ZoneTrading: free charts on Windows, Android and the web" width="100%">
</p>

---

> **ZoneTrading** - everything ZoneTrading does is built from this repository: the chart
> app, Admin launcher, self-hosted server and MT5 connector. Download the Windows Admin installer
> from [Releases](https://github.com/MinzNhat/ZoneTrading/releases/latest) or build from source
> below.

## Features

- **Multi-chart terminal.** 24 timeframes, up to 16 charts per workspace, each with its own
  symbol, timeframe, indicators and drawings. Synchronized candle replay with a date picker and
  62 drawing tools.
- **Order flow &amp; Liquidity.** Bookmap-style GPU-interpolated **Liquidity Heatmap**,
  **Footprint** (Bid x Ask, Delta, POC, Imbalances, hover window for both MT5 depth and direct
  Binance Spot/Futures), **Volume Bubbles**, and live DOM.
- **Market Map.** Interactive **Treemap** and **Voronoi** market maps across Crypto Spot,
  Crypto Futures, US Stocks, and Vietnamese Stocks - click any tile to jump straight to its chart.
- **Multi-Market News Terminal.** Dedicated live news route combining breaking crypto, macro,
  equities and Vietnam feeds alongside an interactive Economic Calendar, plus smart pair-matched
  calendar markers directly on each chart.
- **Pine Script.** A clean-room engine for Pine v4 to v6: plots, floating tables, lines, labels,
  boxes, polylines, strategies and the app's own Position tool. An editor with folding,
  formatting, runtime error diagnostics (with one-click copy) and bilingual reference docs.
- **Zoni AI &amp; MCP.** An assistant with its own animated cursor. It opens settings, switches
  symbols and timeframes, builds workspaces, writes Pine and draws analysis with the app's real
  tools, through your own AI key or any MCP client (Claude, Cursor, Antigravity). It never places
  orders.
- **Your own MT5 &amp; Fast execution.** The connector runs beside MT5 on your Windows PC and
  links it to your server so your phone or browser can trade on that account. Your MT5 login
  never leaves your computer. Orders route through an asynchronous MQL5 EA with automatic
  fallback, one-click close groups, and draggable SL/TP on the chart.

## Platform Support

| Platform | Support Level | Notes |
|---|---|---|
| **Windows 10 / 11** | Official (recommended) | Pre-built installers (`ZoneTradingAdmin-Setup.exe` &amp; `ZoneTradingConnector-Setup.exe`), native GPU chart app, full MT5 integration. |
| **Web (Browser)** | Official | Runs via WebAssembly + WebGL2 on desktop and mobile browsers, served from your Windows host or cloud deployment. |
| **Android (APK)** | Supported (via Windows host) | Mobile chart &amp; trading client. Requires a **Windows PC running ZoneTrading Admin** to build/serve the APK and host your connection. |
| **Linux &amp; macOS** | Community / self-build | The Rust chart client (`zt-app`) and Python server (`services/core`, without Windows MT5) can be compiled from source; users build and maintain their own binaries. |

## Quick Start (Non-Tech Users)

No coding or terminal is required on Windows:

1. Download **`ZoneTradingAdmin-Setup-<version>.exe`** from
   [GitHub Releases](https://github.com/MinzNhat/ZoneTrading/releases/latest) and run the
   installer.
2. Open **ZoneTrading Admin**, follow the short setup wizard to create your owner account, and
   link your local MT5 terminal (or use Binance / VN Stocks directly without MT5).
3. Click **Open Web app** to start charting immediately, or open the **Share** / **Apps** tab in
   Admin to generate a link or Android APK for your phone.

> Want to link MT5 from a **second Windows PC** (for yourself or an invited member)? Install
> **`ZoneTradingConnector-Setup.exe`** on that PC and paste the connection code from
> **Accounts &amp; MT5** inside ZoneTrading. See [docs/self-hosting.md](docs/self-hosting.md) for
> the full guide.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/images/heatmap.webp" alt="Liquidity heatmap of resting orders behind BTCUSDT candles"><br><sub>Liquidity heatmap with the live order book beside the price axis (sample depth shown)</sub></td>
    <td width="50%"><img src="docs/images/footprint.webp" alt="Footprint chart with bid and ask volume per price"><br><sub>Footprint from real MT5 market depth</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/smc.webp" alt="Smart money study with order blocks, fair value gaps, BOS and CHoCH"><br><sub>Market structure, order blocks and fair value gaps, written in Pine</sub></td>
    <td><img src="docs/images/pine.webp" alt="Pine editor with code folding and a compiled script"><br><sub>Pine editor: folding, formatting, bilingual reference</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/replay.webp" alt="Replay across three charts of the same symbol"><br><sub>Replay across several charts at once</sub></td>
    <td><img src="docs/images/search.webp" alt="Symbol search with sources and market tags"><br><sub>Symbol search (Ctrl K) across sources</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/market-map-treemap.webp" alt="Live Crypto Futures Market Map Treemap"><br><sub>Market Map: live Crypto, US &amp; VN Stocks Treemap</sub></td>
    <td><img src="docs/images/market-map-voronoi.webp" alt="US Stocks Voronoi Market Map"><br><sub>Market Map: interactive Voronoi view</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/news-terminal.webp" alt="Market news laid out like a front page, with the economic calendar"><br><sub>Market news front page &amp; economic calendar</sub></td>
    <td><img src="docs/images/zoni-multi-agent.webp" alt="Multi-chart XAUUSD with Zoni multi-agent chart analysis"><br><sub>Multi-chart workspace with Zoni AI drawings</sub></td>
  </tr>
</table>

## Numbers &amp; Benchmarks

Measured on Intel Core i5-12400F / 32 GB RAM / Windows 10 (`--release`, reproducible via
`cargo run --release -p zt-studies --example bench_suite`):

| Metric | Measured Result |
|---|---|
| Rust codebase (`crates/*`) | ~162,000 lines |
| Automated tests (Rust + Python Core &amp; Connector, incl. fail-closed MT5 chaos &amp; Pine golden tests) | 865 passing |
| Chart render (30,000 candles, Windows GPU) | 16.7 ms/frame (60 fps), ~0.25 ms draw |
| Multi-chart Heavy MTF Pine (1 / 4 / 8 / 16 panes x 4,000 bars) | 30.6 / 121.8 / 306.6 / 489.5 ms cold (2.3 / 8.2 / 16.0 / 30.4 ms live tick) |
| 20 simultaneous native indicators (4,000 bars, 35 plots) | 1.48 ms |
| Heavy MTF Pine (20,000 bars, background worker thread) | 150.49 ms cold / 9.43 ms live tick avg |
| Footprint (50,000 rows) + Heatmap (600 depth diffs) | 0.86 ms (FP) / 16.01 ms (HM) |
| High-speed Replay (500 bars @ 2,000b, live Pine) | 0.023 ms/bar (43,436 bars/s) |
| Watchlist bid/ask, Binance rows on screen (pushed over one socket) | all priced in ~2 s (was ~6 s) |
| Order to the MT5 terminal while prices are read | sent at the front of the queue (waited up to 8 reads / 250 ms) |
| WASM bundle (`zt-app`, release) &amp; CI Smoke | 22.54 MB raw + automated Windows/Web/Android smoke workflow |
| UI framework | [Makepad](https://github.com/makepad/makepad), GPU rendered |

Engineering &amp; verification docs:
[Execution Safety](docs/execution-safety.md) ·
[Pine Compatibility](docs/pine-compatibility.md) ·
[Market Data](docs/market-data.md) ·
[Benchmarks](docs/benchmarks.md) ·
[MCP Setup](docs/mcp.md)

## Architecture

The workspace is layered so that rules never depend on screens or networks:

```
crates/
  zt-core         market, time, series, drawings, layouts, trading: pure types and rules
  zt-pine         Pine Script engine                      (core)
  zt-studies      native indicators and market studies    (core)
  zt-quant        strategies and backtests                (core, studies)
  zt-protocol     messages between processes and MCP      (core)
  zt-application  use cases and ports (traits)            (core, protocol, pine, studies, quant)
  zt-assistant    Zoni's tools and checks                 (core, protocol, application)
  zt-ui           design system on Makepad
  zt-app          screens and platform adapters: the app
  zt-admin        self-host launcher
services/
  core            self-host server (Python): accounts, documents, MT5 relay, MCP
  connector       runs beside MT5 (Python) and its EA (MQL5)
```

The allowed dependencies are checked in CI by [scripts/check_layers.py](scripts/check_layers.py).
Read [docs/architecture.md](docs/architecture.md) before contributing.

## Getting started

Requirements: Rust 1.100 or newer (`rust-toolchain.toml` installs the right one), Git,
Python 3.11 or newer.

```sh
git clone https://github.com/MinzNhat/ZoneTrading.git
cd ZoneTrading
python scripts/setup_sdk.py        # fetches Makepad at the pinned revision and patches it
cargo check --workspace
cargo test --workspace
python scripts/check_layers.py
```

The services have their own `pyproject.toml`:

```sh
cd services/core
python -m pip install -e ".[dev]"
python -m pytest
```

## Build from source

On Windows, install:

- **Rust** 1.100+ (`rust-toolchain.toml`) and `cargo-makepad`:
  ```powershell
  python scripts/setup_sdk.py
  cargo install --path third_party/makepad/sdk/tools/cargo_makepad --locked
  ```
- **Python** 3.11+ with a virtual environment:
  ```powershell
  python -m venv .venv
  .\.venv\Scripts\pip install -e "services/core[dev]" -e "services/connector[dev]"
  ```
- **Inno Setup 6** (only needed to build Windows installers).

Run ZoneTrading Admin directly against the Python server from source:

```powershell
$env:ZT_ADMIN_CORE = "$PWD\.venv\Scripts\python.exe|-m|zonetrading_core.desktop"
$env:ZT_ADMIN_PARTS = "$PWD\target\release-pack\ZoneTrading Admin"   # optional: web/apps folder
$env:ZT_ADMIN_DATA  = "$PWD\data\admin"                             # optional: custom data dir
cargo run -p zt-admin
```

Build the Windows installers (`ZoneTradingAdmin-Setup-<version>.exe` and
`ZoneTradingSetup.exe`):

```powershell
.\.venv\Scripts\pip install pyinstaller pefile pillow pystray
.\.venv\Scripts\python packaging/build_release.py --skip apk
```

See [packaging/README.md](packaging/README.md) for Android APK signing, `cloudflared`, and
skip flags.

## Self-hosting

A self-hosted server is personal: the owner and up to five invited members. There is no public
sign-up. See [docs/self-hosting.md](docs/self-hosting.md) and
[docs/adr/0002-personal-hosting.md](docs/adr/0002-personal-hosting.md).

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) and the
[code of conduct](CODE_OF_CONDUCT.md). Report security problems privately as described in
[SECURITY.md](SECURITY.md).

## Support

- **Bugs and feature requests**: [GitHub Issues](https://github.com/MinzNhat/ZoneTrading/issues)
- **Security problems**: report privately, see [SECURITY.md](SECURITY.md)
- **Try it**: [zonetrading.zone-trading.workers.dev](https://zonetrading.zone-trading.workers.dev)

## License

ZoneTrading is free software under the [GNU Affero General Public License v3.0](LICENSE). If you
run a modified version for others over a network, you must offer them its source.

The ZoneTrading name, logo and the Zoni character are not licensed under the AGPL; see
[NOTICE](NOTICE).

## Disclaimer

ZoneTrading is a tool. It is not investment advice, and Zoni's analysis is for learning only.
Trading carries risk; test on a demo account first.

---

<div align="center">
  <p>Made with care by MinzNhat</p>
  <p>
    <a href="https://github.com/MinzNhat/ZoneTrading">Star us on GitHub</a> •
    <a href="https://zonetrading.zone-trading.workers.dev">Visit Website</a>
  </p>
</div>
