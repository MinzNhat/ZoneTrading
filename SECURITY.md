# Security policy

ZoneTrading handles trading accounts, so security reports are taken seriously.

## Reporting

Do not open a public issue. Use GitHub's private vulnerability reporting ("Report a
vulnerability" in the Security tab). Include what you found, how to reproduce it and what it
lets an attacker do. You will get an answer within seven days.

## Scope

- The app, the self-host server, the connector and the EA in this repository.
- Out of scope: the hosted service, third-party brokers and exchanges, and attacks that need a
  user's unlocked computer.

## Principles the code keeps

- MT5 logins never leave the user's computer; the connector does not send them anywhere.
- AI provider keys stay in memory on the device and are never stored on a server or in logs.
- The assistant has no path to placing orders.
- Sessions are short-lived bearer tokens; documents carry revisions and conflicts are never
  silently overwritten.
