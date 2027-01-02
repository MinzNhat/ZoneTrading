# Benchmarks & Cross-Platform Verification

All numbers below are **real, reproducible measurements** from `ZoneTrading v1.2.0` built in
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
| **1 Chart** (4,000 bars, Heavy MTF Pine) | **30.62 ms** | **2.34 ms** / tick | Fits well inside Web's `12 ms` frame budget |
| **4 Charts** (4 × 4,000 bars, Heavy MTF Pine) | **121.80 ms** (30.45/p) | **8.19 ms** all panes | Sequential single-thread upper bound |
| **8 Charts** (8 × 4,000 bars, Heavy MTF Pine) | **306.58 ms** (38.32/p) | **15.95 ms** all panes | Sequential single-thread upper bound |
| **16 Charts** (16 × 4,000 bars, Heavy MTF Pine) | **489.54 ms** (30.60/p) | **30.39 ms** all panes | Sequential single-thread upper bound |
| **20 Simultaneous Indicators** (4,000 bars, 35 plots) | **1.48 ms** | — | Native built-in indicator suite (`zt-studies`) |
| **Heavy MTF Pine (4,000 bars — Web cap)** | **29.54 ms** | **2.01 ms** avg (**2.85 ms** p99) | `3× EMA + RSI + ATR + MACD + request.security("D")` |
| **Heavy MTF Pine (20,000 bars — Native cap)** | **150.49 ms** | **9.43 ms** avg (**11.95 ms** p99) | Runs off-UI-thread on native worker thread |
| **Footprint (50,000 rows) + Heatmap (600 diffs × 400 levels)** | **0.86 ms** (FP) / **16.01 ms** (HM) | 80 imbalances / 600 snapshots | Production `footprint::group_rows` + `LiquidityHeatmap::apply_diff` |
| **High-Speed Replay (500 steps @ 2,000 bars, live Pine)** | **11.51 ms** total | **0.023 ms/bar** (**43,436 bars/s**) | Incremental `Session::update` per stepped bar |
| **WS Reconnect + 300-bar Gap Backfill** | **0.363 ms** | — | Merging/deduping 300-bar refresh into 30,000 bars |
| **Sustained Continuous Run (3.00 s Pine + Heatmap)** | **4,074 cycles** | **1,357.5 cycles/s** | Process RSS: **12.4 → 21.3 MB** (bounded, no leak) |

## Cross-Platform CI & Smoke Test Matrix (`.github/workflows/platform-smoke.yml`)

| Platform | Automated CI Coverage | Runtime Guards |
|---|---|---|
| **Windows 10 / 11** | Native `cargo build --release -p zt-app -p zt-admin`, `cargo test --workspace`, `bench_suite`, Python Core + MT5 execution chaos & connection tests | Worker thread (`20,000` bar Pine cap, `1.0s` live throttle), ~16.7 ms GPU frame (60 fps) |
| **Web (WASM + WebGL2)** | `cargo makepad wasm build -p zt-app --release` (`22.54 MB` raw `.wasm`) + **Headless Chromium (Playwright) smoke test** (HTTP 200, COOP/COEP headers, `<canvas>` mount, 0 uncaught JS/WASM errors) | Single-threaded with **`12 ms` frame budget**, `4,000` bar cap, `1.5s` live throttle |
| **Android (ARM64 APK)** | `cargo check -p zt-app --target aarch64-linux-android` in CI; signed APK built via `packaging/build_release.py` | Worker thread (`20,000` bar cap, `1.0s` live throttle); physical mid-range device telemetry planned for v1.1 |
