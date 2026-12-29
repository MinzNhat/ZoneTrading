# ZoneTrading Fast Trade EA

MQL5 source of the Expert Advisor (`ZoneTradingFast.mq5`) used for asynchronous order
execution (`OrderSendAsync`) in MetaTrader 5.

## What it does

- Receives already-validated order, close, and cancel requests written by ZoneTrading Core
  to `MQL5\Files\ZoneTradingFast\cmd\*.txt`.
- Sends requests with `OrderSendAsync` so batches and rapid clicks do not block each other.
- Writes results to `MQL5\Files\ZoneTradingFast\out\*.txt` and a 1-second heartbeat to
  `MQL5\Files\ZoneTradingFast\heartbeat.txt`.
- Never decides to trade by itself and never places orders on startup (`OnInit`).

## Install

1. Copy `ZoneTradingFast.mq5` into your MT5 data folder under
   `MQL5\Experts\ZoneTrading\ZoneTradingFast.mq5` (or let ZoneTrading Core's fast-trade
   deployment copy and compile it via `MetaEditor64.exe`).
2. Compile with MetaEditor (`F7`) to produce `ZoneTradingFast.ex5`.
3. Attach `ZoneTrading\ZoneTradingFast` to a chart in MetaTrader 5.

## Enable AutoTrading

- Turn on **Algo Trading** in the MT5 toolbar and enable **Allow Algo Trading** in the EA's
  Common properties.
- When Algo Trading is off, the EA reports `trade=0` in `heartbeat.txt` and Core falls back
  to the normal MetaTrader 5 Python path.

## Uninstall

1. Remove `ZoneTradingFast` from the MT5 chart (it deletes `heartbeat.txt` in `OnDeinit`).
2. Delete `MQL5\Experts\ZoneTrading\ZoneTradingFast.mq5` and `.ex5`, and optionally remove
   `MQL5\Files\ZoneTradingFast\`.

Only `.mq5` sources are committed here; compiled `.ex5` binaries are built by MetaEditor
during packaging and are not committed.
