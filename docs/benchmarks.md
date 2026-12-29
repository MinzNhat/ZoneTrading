# Benchmarks & Cross-Platform Verification

All numbers below are **real, reproducible measurements** from `ZoneTrading v1.0.0` built in
`--release` mode, with no synthetic caching tricks.

## Reference Hardware

- **CPU**: 12th Gen Intel Core i5-12400F (6 cores / 12 threads)
- **RAM**: 31.8 GB
- **OS**: Windows 10 (10.0.19045)
- **Rust**: `1.100.1` (`--release`, `opt-level = 3`, `lto = "thin"`)

## Reproducible 7-Dimension Release Benchmark Suite

Run this exact suite on your own machine:

```sh
cargo run --release -p zt-studies --example bench_suite
```

| Workload | Cold / Full Run | Live Tick / Throughput | Notes |
|---|---:|---:|---|
| **1 Chart** (4,000 bars, Heavy MTF Pine) | **31.11 ms** | **2.17 ms** / tick | Fits well inside Web's `12 ms` frame budget |
| **4 Charts** (4 × 4,000 bars, Heavy MTF Pine) | **119.99 ms** (30.00/p) | **8.30 ms** all panes | Sequential single-thread upper bound |
| **8 Charts** (8 × 4,000 bars, Heavy MTF Pine) | **271.69 ms** (33.96/p) | **16.53 ms** all panes | Sequential single-thread upper bound |
| **16 Charts** (16 × 4,000 bars, Heavy MTF Pine) | **611.60 ms** (38.22/p) | **30.72 ms** all panes | Sequential single-thread upper bound |
| **20 Simultaneous Indicators** (4,000 bars, 35 plots) | **1.39 ms** | — | Native built-in indicator suite (`zt-studies`) |
| **Heavy MTF Pine (4,000 bars — Web cap)** | **29.86 ms** | **2.15 ms** avg (**2.77 ms** p99) | `3× EMA + RSI + ATR + MACD + request.security("D")` |
| **Heavy MTF Pine (20,000 bars — Native cap)** | **154.15 ms** | **9.10 ms** avg (**13.52 ms** p99) | Runs off-UI-thread on native worker thread |
| **Footprint (50,000 rows) + Heatmap (600 diffs × 400 levels)** | **0.86 ms** (FP) / **16.52 ms** (HM) | 80 imbalances / 600 snapshots | Production `footprint::group_rows` + `LiquidityHeatmap::apply_diff` |
| **High-Speed Replay (500 steps @ 2,000 bars, live Pine)** | **13.07 ms** total | **0.026 ms/bar** (**38,241 bars/s**) | Incremental `Session::update` per stepped bar |
| **WS Reconnect + 300-bar Gap Backfill** | **0.352 ms** | — | Merging/deduping 300-bar refresh into 30,000 bars |
| **Sustained Continuous Run (3.00 s Pine + Heatmap)** | **4,201 cycles** | **1,400.2 cycles/s** | Process RSS: **12.4 → 18.0 MB** (bounded, no leak) |

## Cross-Platform CI & Smoke Test Matrix (`.github/workflows/platform-smoke.yml`)

| Platform | Automated CI Coverage | Runtime Guards |
|---|---|---|
| **Windows 10 / 11** | Native `cargo build --release -p zt-app -p zt-admin`, `cargo test --workspace`, `bench_suite`, Python Core + MT5 execution chaos & connection tests | Worker thread (`20,000` bar Pine cap, `1.0s` live throttle), ~16.7 ms GPU frame (60 fps) |
| **Web (WASM + WebGL2)** | `cargo makepad wasm build -p zt-app --release` (`22.21 MB` raw `.wasm`) + **Headless Chromium (Playwright) smoke test** (HTTP 200, COOP/COEP headers, `<canvas>` mount, 0 uncaught JS/WASM errors) | Single-threaded with **`12 ms` frame budget**, `4,000` bar cap, `1.5s` live throttle |
| **Android (ARM64 APK)** | `cargo check -p zt-app --target aarch64-linux-android` in CI; signed APK built via `packaging/build_release.py` | Worker thread (`20,000` bar cap, `1.0s` live throttle); physical mid-range device telemetry planned for v1.1 |
