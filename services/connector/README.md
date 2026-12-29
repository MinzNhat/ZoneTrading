# ZoneTrading Connector

Links the MT5 accounts on a user's own Windows PC to their account on a ZoneTrading host.

The program users see is the admin app's own window and Core, started in member mode
(`ZONETRADING_MEMBER=1`, see `zonetrading_core.desktop.member`): it manages any number of
MT5 accounts, each for prices, trading, or both, and gives each its own connection.

## Package layout

- `zonetrading_connector/agent.py` — maintains the outbound WebSocket connection to the host,
  forwards allowed requests to the local Core, and pushes watched quotes/account state.
- `zonetrading_connector/config.py` — validates server URLs and pairing codes. Plain HTTP is
  accepted only for `localhost`, loopback, or private LAN addresses; remote hosts require
  HTTPS/WSS with `certifi` TLS verification.
- `zonetrading_connector/rules.py` — standalone copy of the request allowlist and framing
  rules (kept identical to `zonetrading_core.connector.rules` by a parity test; the connector
  never imports `zonetrading_core`).
- `ea/` — MQL5 source of `ZoneTradingFast.mq5` for asynchronous order execution.

## Reliability and deployment

- An order is never retried automatically: if no answer arrives, the app is told the result
  is unknown.
- Behind a reverse proxy, set `ZONETRADING_PUBLIC_URL` on the host to the public address and
  forward WebSocket upgrades on `/ws/connector`.
