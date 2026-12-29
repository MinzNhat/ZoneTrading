# Architecture

ZoneTrading is a layered Rust workspace plus two Python services. The layers exist so that the
rules of charts, drawings, Pine and trading can be tested without a screen, a network or a
clock, and so that each platform adds only what is different about it.

## Layers

```
                 zt-app (screens + adapters)          zt-admin (launcher)
                  |      |        |                       |
          zt-assistant   |      zt-ui (Makepad)  <--------+
                  |      |
            zt-application  (use cases, ports)
             /     |     \        \
      zt-pine  zt-studies  zt-protocol  zt-quant
             \     |     /          /
                 zt-core (pure types and rules)
```

| Crate | Holds | May use |
|---|---|---|
| `zt-core` | Symbols, timeframes, candles, series, drawings, layouts, orders and their rules | nothing of ours |
| `zt-pine` | Pine Script engine | core |
| `zt-studies` | Native indicators and market studies | core, pine |
| `zt-quant` | Strategies, signals, backtests | core, studies |
| `zt-protocol` | Messages between processes and the MCP tool list | core |
| `zt-application` | Use cases, stores with revisions, ports | core, protocol, pine, studies, quant |
| `zt-assistant` | Zoni's tools, command parsing, drawing checks | core, protocol, studies, application |
| `zt-ui` | Design tokens and Makepad widgets | Makepad |
| `zt-app` | Screens by feature and platform adapters | everything above |
| `zt-admin` | Self-host launcher and personal builds | protocol, application, ui |

`scripts/check_layers.py` holds the same table and fails CI when a crate reaches past it.

## Rules

1. **Pure below the application.** `zt-core`, `zt-pine`, `zt-studies` and `zt-quant` never
   read files, sockets, environment variables or the clock, and never touch Makepad. Time and
   data are arguments.
2. **Ports and adapters.** `zt-application` declares what it needs from outside as traits
   (`Clock`, `MarketData`, `Broker`, `Store`, …). `zt-app` implements them per platform; tests
   implement them in memory. A use case never names an adapter.
3. **Screens draw, use cases decide.** A feature module in `zt-app` turns events into calls on
   use cases and state into widgets. A rule found in a screen moves down a layer.
4. **One feature, one folder.** `zt-app/src/features/<feature>/` holds that feature's widgets,
   its controller and its words. No feature reaches into another's internals; they talk through
   use cases or typed actions.
5. **No god objects.** The app shell routes events to feature controllers and owns nothing a
   feature could own. A file past about 800 lines is split by responsibility.
6. **Contracts are types.** Anything that crosses a process is a type in `zt-protocol` with a
   versioned name. Changing one is a contract change and is written in its doc comment.
7. **The assistant cannot trade.** `zt-assistant` has no path to the `Broker` port. Zoni plans;
   the app applies plans through the same use cases a person's clicks use.
8. **Errors are values.** Library crates return `Result` with their own error types
   (`thiserror`); `unwrap` and `expect` are kept to tests and proven invariants.
9. **No unsafe code** in domain or application crates (`zt-core`, `zt-pine`, `zt-studies`,
   `zt-quant`, `zt-protocol`, `zt-application`, `zt-assistant`). `unsafe` is strictly limited to
   narrow OS FFI adapters (such as the Windows system tray and screen eyedropper).

## Services

- `services/core`: the self-host server (Python). Accounts, documents with revisions, market
  data, the relay to each user's connector, and the MCP endpoint. It enforces the personal
  hosting policy ([ADR 0002](adr/0002-personal-hosting.md)).
- `services/connector`: runs beside MT5 on the user's computer, with the ZoneTrading EA.

## Makepad

Makepad is fetched at the revision in `third_party/makepad/sdk.json` and patched by
`scripts/setup_sdk.py` ([ADR 0003](adr/0003-makepad-sdk.md)). Only `zt-ui`, `zt-app` and
`zt-admin` see it, and `zt-app` reaches it through `zt-ui`'s re-export.
