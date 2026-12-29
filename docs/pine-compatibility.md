# Pine Script Compatibility (v4 - v6)

ZoneTrading runs a **project-owned clean-room Pine Script engine** (`crates/zt-pine`), written
from the public Pine Script v4 - v6 language manuals without any third-party engine code.

This document states clearly what matches TradingView behavior bar-for-bar and where known
differences remain.

## Verified Behavioral Parity (`crates/zt-pine/tests/golden_tv.rs` & unit tests)

| Area | Status | Verification |
|---|---|---|
| Core TA (`ta.sma`, `ta.ema`, `ta.rma`, `ta.rsi`, `ta.macd`, `ta.atr`, `ta.bb`, `ta.crossover`, `ta.crossunder`, ...) | **Supported** | Wilder RMA/EMA SMA-seeded math verified against TradingView formulas. |
| `request.security` & `request.security_lower_tf` | **Supported** | `barmerge.lookahead_off` (no repaint), `barmerge.lookahead_on`, `barmerge.gaps_on`, `barmerge.gaps_off`, and broker-aligned HTF bar boundaries (non-midnight UTC 4h/D1). |
| Realtime forming bar (`Session::update`) | **Supported** | Incremental re-evaluation of the forming bar without mutating historical bar state; `barstate.islast` / `barstate.isconfirmed` / `barstate.isrealtime`. |
| Drawing primitives (`plot`, `hline`, `fill`, `line`, `label`, `box`, `polyline`, `table`) | **Supported** | Rendered natively on the GPU chart; `table` renders as draggable floating panels. |
| Strategy backtest (`strategy.entry`, `strategy.exit`, `strategy.close`, `process_orders_on_close`, pyramiding, commission, trailing stops) | **Supported** | Market fill at next open (or bar close with `process_orders_on_close = true`), limit/stop fills, SL/TP exits, closed trades & equity stats. |
| Pine v4 legacy (`study`, bare `sma`/`ema`/`security`, ...) | **Supported** | Transpiled/normalized cleanly by `source/legacy.rs`. |
| Pine v6 (`matrix.*`, `map.*`, UDT `type`, `method`, `table.new`) | **Supported** | Verified in `golden_tv.rs` and `zt-pine` unit suite (80+ tests). |

## Known Limitations vs TradingView

- **`calc_on_every_tick`**: Not yet implemented. Live forming-bar re-runs are throttled (`1.0s` on native desktop/Android, `1.5s` on WebAssembly) to protect frame rate.
- **`varip` intrabar persistence**: Parsed cleanly so scripts do not error, but full tick-by-tick intrabar persistence across sub-bar ticks is not yet implemented.
- **Broker Emulator Bar Magnifier**: `strategy` backtests evaluate bar OHLC without TradingView's lower-timeframe intrabar Broker Emulator magnifier.
- **Bar History Caps**: Scripts evaluate over the most recent `20,000` bars on native (Windows/Android) and `4,000` bars on WebAssembly (single-threaded, `12 ms` per-frame budget).

## Running the Pine Verification Suite

```sh
cargo test -p zt-pine
```
