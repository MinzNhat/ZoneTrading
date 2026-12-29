# MCP

ZoneTrading offers Zoni's tools over the Model Context Protocol (Streamable HTTP JSON-RPC), so
any MCP client (Claude Desktop, Cursor, Antigravity, ChatGPT and others) can drive the user's
own open chart app: switch workspaces, symbols and timeframes, toggle chart types (Footprint,
Bubble, Heatmap), read candles across timeframes, draw full technical analysis with the app's
real tools, and write/apply Pine Script.

## How it works

- The tool list is a `zt-protocol::mcp::ToolSpec` list built by `zt-assistant`.
- The server relays calls to the user's open app over its WebSocket; the app performs them with
  Zoni's animated cursor, through the same use cases a person's clicks use.
- Each link is personal (`/mcp/<token>`), stored only as a SHA-256 hash, can be revoked at any
  time, and reaches only its owner's open app.
- **No order execution:** tools that place, modify, or close orders are never exposed over MCP.

The self-hosted server offers the exact same MCP tools as the hosted service.

## Connect your MCP client

1. Open ZoneTrading and go to the **Zoni AI** panel -> **MCP** tab (or press **Connect MCP**).
2. Click **Create link** to generate your personal endpoint URL:
   `https://<your-host>/mcp/ztm_...`
3. Paste it into your MCP client configuration:

### Claude Desktop / Cursor / Windsurf (`mcpServers`)

```json
{
  "mcpServers": {
    "zonetrading": {
      "url": "https://<your-host>/mcp/ztm_YOUR_TOKEN"
    }
  }
}
```

### Localhost (when running ZoneTrading Admin on the same PC)

```json
{
  "mcpServers": {
    "zonetrading": {
      "url": "http://127.0.0.1:3000/mcp/ztm_YOUR_TOKEN"
    }
  }
}
```

> Keep your `/mcp/ztm_...` URL private. If you ever share it by mistake, click **Revoke** in
> ZoneTrading to immediately invalidate it and generate a fresh one.
