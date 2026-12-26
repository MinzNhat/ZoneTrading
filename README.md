<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/logo-dark-app.png">
    <img src="assets/brand/logo-light-app.png" alt="ZoneTrading" height="56">
  </picture>
</p>

<p align="center">
  An open-source chart and trading app written in Rust, for Windows, Android and the web.<br>
  Your own MT5, a Pine Script engine of its own, and Zoni, an assistant that works the chart for you.
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <img alt="Rust 1.100+" src="https://img.shields.io/badge/rust-1.100%2B-orange">
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-Windows%20%7C%20Android%20%7C%20Web-informational">
  <img alt="Status: migrating" src="https://img.shields.io/badge/status-migrating-yellow">
</p>

<p align="center"><a href="README.vi.md">Tiếng Việt</a></p>

<p align="center">
  <img src="docs/images/landing.webp" alt="ZoneTrading: free charts on Windows, Android and the web" width="100%">
</p>

---

> **Status.** This repository is the new home of ZoneTrading. The app works today in its
> previous repository and is being moved here crate by crate; see
> [docs/migration/plan.md](docs/migration/plan.md) for what has moved and what has not.

## Features

- **Charts.** 24 timeframes, up to 16 charts per workspace, each with its own symbol, timeframe,
  indicators and drawings. Candle replay with a date picker. 62 drawing tools.
- **One code base, three platforms.** Windows, Android and the browser (WebAssembly) share every
  line of the app. Workspaces, drawings, settings and paper trades follow the account.
- **Your own MT5.** The connector runs beside MT5 on your computer and links it to your server.
  Your phone or browser then trades on that account. Your MT5 login never leaves your computer.
- **Fast execution.** Orders go to an EA inside MT5 that sends them asynchronously, with an
  automatic fallback when the EA is not ready. Close all, winners, losers or pending orders in
  one click; drag stop loss and take profit on the chart.
- **Pine Script.** A clean-room engine for Pine v4 to v6: plots, floating tables, lines, labels,
  boxes, polylines, strategies and the app's own Position tool. An editor with folding,
  formatting, runtime errors and bilingual reference docs.
- **Zoni.** An assistant with its own cursor. It opens settings, switches symbols and
  timeframes, builds workspaces, writes Pine and draws analysis with the app's real tools,
  through your own AI key or any MCP client. It never places orders.
- **Order flow.** Footprint and liquidity heatmap from real MT5 market depth.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/images/smc.webp" alt="Smart money study with order blocks, fair value gaps, BOS and CHoCH"><br><sub>Market structure, order blocks and fair value gaps, written in Pine</sub></td>
    <td width="50%"><img src="docs/images/footprint.webp" alt="Footprint chart with bid and ask volume per price"><br><sub>Footprint from real MT5 market depth</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/pine.webp" alt="Pine editor with code folding and a compiled script"><br><sub>Pine editor: folding, formatting, bilingual reference</sub></td>
    <td><img src="docs/images/replay.webp" alt="Replay across three charts of the same symbol"><br><sub>Replay across several charts at once</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/search.webp" alt="Symbol search with sources and market tags"><br><sub>Symbol search (Ctrl K) across sources</sub></td>
    <td><img src="docs/images/settings.webp" alt="Chart settings dialog"><br><sub>Chart settings</sub></td>
  </tr>
</table>

## Numbers

| | |
|---|---|
| Rust in the app, core library, UI and launcher | ~138,000 lines |
| Unit tests (previous repository) | 377 |
| Chart with 30,000 candles | 16.7 ms per frame (60 fps), ~0.25 ms to draw |
| UI framework | [Makepad](https://github.com/makepad/makepad), GPU rendered |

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

## Self-hosting

A self-hosted server is personal: the owner and up to five invited members. There is no public
sign-up. See [docs/self-hosting.md](docs/self-hosting.md) and
[docs/adr/0002-personal-hosting.md](docs/adr/0002-personal-hosting.md).

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) and the
[code of conduct](CODE_OF_CONDUCT.md). Report security problems privately as described in
[SECURITY.md](SECURITY.md).

## License

ZoneTrading is free software under the [GNU Affero General Public License v3.0](LICENSE). If you
run a modified version for others over a network, you must offer them its source.

The ZoneTrading name, logo and the Zoni character are not licensed under the AGPL; see
[NOTICE](NOTICE).

## Disclaimer

ZoneTrading is a tool. It is not investment advice, and Zoni's analysis is for learning only.
Trading carries risk; test on a demo account first.
