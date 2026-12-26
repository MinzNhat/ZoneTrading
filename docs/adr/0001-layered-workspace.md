# ADR 0001: A layered workspace with ports and adapters

Status: accepted, 2026-12-26

## Context

The previous repository grew four crates: `foundation` (domain and application mixed),
`ui`, `app` and `admin`. `app/src/app` alone holds about 12,000 lines in one `App` type that
routes every event, and some features keep rules next to their widgets. That made changes slow
and tests partial.

## Decision

Split by layer (see docs/architecture.md): pure crates at the bottom, use cases with ports in
the middle, Makepad screens and platform adapters at the top. A script checks the allowed
dependencies in CI. The app shell becomes a router to feature controllers.

## Consequences

- Rules can be tested without Makepad; most of the existing 377 tests move unchanged.
- A new platform or data source is a new adapter, not a change to use cases.
- Migration is gradual: code moves into a crate verbatim first, then is tidied in its own
  commits (docs/migration/plan.md).
