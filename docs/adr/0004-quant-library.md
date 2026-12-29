# ADR 0004: The quant library sits on the same core as the chart

Status: accepted, 2026-12-26

## Decision

`zt-quant` depends only on `zt-core` and `zt-studies`. A strategy sees the same `Bar`s the chart
draws and computes indicators with the same functions Pine and the chart use, so a backtest and
the chart never disagree about a number. It has no I/O: data comes in as slices, results go out
as values.

Python research reaches it through a later `bindings/python` crate (PyO3, maturin) that wraps
`zt-quant`; it is outside `crates/` so the app never links Python. Live execution of a strategy
goes through `zt-application`'s `Broker` port, never from `zt-quant` directly.

## Order of work

1. Measure order latency through the connector and EA (baseline before optimising).
2. Grow `zt-quant`: costs and slippage models, sizing, metrics (drawdown, Sharpe), walk-forward.
3. Python bindings and notebooks.
4. Running a strategy live through the `Broker` port with risk limits.
