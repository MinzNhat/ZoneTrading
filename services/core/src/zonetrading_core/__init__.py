"""ZoneTrading's self-host server.

One person runs it for themselves and the few people they invite: accounts, workspaces and
drawings, market data, the relay to each user's MT5 connector, and the MCP endpoint through
which an AI client drives the user's own app. See docs/adr/0002-personal-hosting.md.

Migration: from `frontend/core/BE` and `frontend/core/desktop/zonetrading_server`.
"""
