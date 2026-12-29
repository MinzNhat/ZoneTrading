# ADR 0002: Self-hosting is personal

Status: accepted, 2026-12-26; item 4 amended 2026-12-27

## Context

ZoneTrading is open source so people can run it for themselves. Running it as a public service
for others raises costs, abuse and legal exposure (redistributing broker data, handling other
people's accounts) that the project does not want to carry or encourage.

## Decision

1. **License.** The code is AGPL-3.0-only: anyone who runs a modified server for others must
   publish its source.
2. **No public sign-up.** The self-host server admits its owner and the addresses the owner
   invites. There is no registration endpoint in this repository.
3. **A fixed cap.** At most five members besides the owner (`MAX_MEMBERS` in
   `services/core/src/zonetrading_core/accounts/host_policy.py`). It is a constant of the build, not a
   setting.
4. **Each user's own MT5 by default.** Members trade and read MT5 data through their own
   connector. The owner may let a member read the host's MT5 data, one member at a time
   (`host_data` in `accounts/user_access.py`, off for every new member); a member can never
   trade on the host's terminals. Public exchange data (Binance) is fetched by each client
   directly, never through the server.
5. **Personal builds.** `zt-admin` makes app builds that open on this host, for the owner and
   members.
6. **The name and characters stay ours.** Forks use their own name, logo and mascot (NOTICE).

The multi-user hosted service runs from a separate private code base and is not part of this
repository. MCP is complete here: a self-hosted server offers the same MCP tools.

## Consequences

Raising the cap or adding sign-up means changing and rebuilding the code, and the AGPL then
requires publishing that change to its users.
