# Market Data Correctness & Consistency

ZoneTrading consumes live and historical market data from two primary feed families —
**self-hosted MetaTrader 5 terminals** (via local Python Core or user Connectors) and
**direct client-side Binance Spot/Futures** (plus keyless Vietnamese stocks `vn-stock`).

## Guarantees & Architecture

1. **UTC Normalization & Broker Clock (`services/core/.../market/broker_clock.py`)**
   - MT5 broker server timestamps (typically UTC+2 / UTC+3 with US DST shifts) are normalized to
     canonical UTC epoch seconds (`UtcSeconds`) before reaching charts, indicators, or Pine.
   - Higher-timeframe alignment in `request.security` respects broker bar boundaries rather than
     forcing 00:00 UTC cuts on MT5 feeds.
   - Note: Daily (`1d`) and `4h` candles close at **17:00 America/New_York** on most MT5 forex/CFD
     brokers vs **00:00 UTC** on Binance. This reflects the underlying venues, not a clock bug.
2. **Symbol Mapping (`services/core/.../market/symbol_mapping.py`)**
   - Broker-specific prefixes/suffixes and aliases (e.g. `XAUUSD.m`, `GOLD`, `USTEC`) map
     deterministically to canonical symbols so account drawings, order tickets, and chart feeds
     stay consistent across brokers.
3. **Reconnect & Missing-Candle Gap Backfill (`crates/zt-app/src/adapters/market_stream.rs`, `features/market/mod.rs`)**
   - WebSocket streams monitor liveness (`QUIET_SECONDS = 10s`), auto-reconnect on drop/resume,
     and run a parallel HTTP tick backup (`1.5s`) while reconnecting.
   - When a tick arrives after a gap (`Outcome::Gap`), the chart automatically triggers a tail
     `Ask::Refresh` (backfilling up to `300` candles). If the disconnect exceeded 300 bars
     (`!reaches`), it automatically escalates to a full `Ask::Latest` history reload.
   - A background tail refresh every `30s` also reconciles any silently dropped ticks.
4. **Replay Isolation (`services/core/.../market/flow/replay_ticks.py`)**
   - Replay mode enforces a strict cursor boundary across candles, ticks, Footprint, Liquidity
     Heatmap depth snapshots, and indicators — incomplete future candles and post-cursor ticks
     are never leaked into indicators or watch panels.
5. **Self-Hosted Public Stock Feeds (`vn-stock`, `us-stock`)**
   - Read-only bar-only stock providers (`vn-stock` via DNSE/VNDirect/SSI and `us-stock` via
     Yahoo Finance / CNBC fallback) run **strictly on the user's own self-hosted machine for
     personal use** and are never mounted or redistributed by the shared demo deployment.
   - Neither provider supports trading, order books, Footprint, or DOM.
