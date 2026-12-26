# Self-hosting

A self-hosted ZoneTrading server is for you and up to five people you invite
([ADR 0002](adr/0002-personal-hosting.md)).

## What you run

| Part | Where | What it does |
|---|---|---|
| ZoneTrading Admin (`zt-admin`) | your computer | starts the server, shows its state, makes app builds for this host |
| Server (`services/core`) | your computer or a small VPS | accounts, workspaces, drawings, paper trading, relay to connectors, MCP |
| Connector (`services/connector`) | each user's computer with MT5 | links that user's MT5 to the server |
| App (`zt-app`) | Windows, Android, browser | the chart |

## Members

The owner is set when the server is first started. The owner invites members by email from
Admin; an invited address signs in once and becomes a member. There is no public sign-up, and
the cap of five members is fixed in the code.

## Data

- Binance data is fetched by each app directly.
- MT5 data and orders of a user go through that user's connector only.
- Documents (workspaces, drawings, settings) live in the server's database, with revisions.

The step-by-step guide is written when phase 9 of the migration lands.
