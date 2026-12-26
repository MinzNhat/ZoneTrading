# ADR 0003: Makepad pinned and patched, never vendored

Status: accepted, 2026-12-26

## Decision

`third_party/makepad/sdk.json` pins the Makepad revision and lists ZoneTrading's patches in
order. `scripts/setup_sdk.py` fetches that revision into `third_party/makepad/sdk/` (ignored by
git) and applies them; `--check` verifies they are all applied. The root workspace excludes
`third_party` so the SDK keeps its own workspace.

Rules for patches:

- A change to Makepad is a patch file listed in `sdk.json`, never an edit only on one computer.
- Every patch applies in order to a clean SDK, and each one also reverse-applies on its own
  against the fully patched tree. CI checks both.
- A patch that could go upstream is offered upstream; the patch stays until a pinned revision
  contains it.
