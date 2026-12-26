# MCP

ZoneTrading offers Zoni's tools over the Model Context Protocol, so any MCP client (Claude,
ChatGPT and others) can drive the user's own app: change the workspace and settings, read
candles across timeframes, draw analysis with the app's tools and write Pine Script.

- The tool list is a `zt-protocol::mcp::ToolSpec` list built by `zt-assistant`.
- The server relays calls to the user's open app over its WebSocket; the app performs them with
  Zoni's cursor, through the same use cases a person's clicks use.
- A link is personal (`/mcp/<token>`), can be revoked, and reaches only its owner's app.
- No tool places, changes or closes orders.

The self-hosted server offers the same tools as the hosted service.
