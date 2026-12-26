# Instructions for coding agents

These rules apply to every automated agent working in this repository (Claude, Antigravity and
others). Human contributors follow the same rules through CONTRIBUTING.md.

## Always

- Read docs/architecture.md and docs/migration/plan.md before changing code.
- Respect the layers. `python scripts/check_layers.py` must pass. Never add a dependency that
  the table in that script does not allow; propose the change instead.
- During migration, move code verbatim first and tidy in separate commits. Never change
  behaviour while moving.
- Run before finishing: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo test --workspace`, `python scripts/check_layers.py`, and the Python checks of
  any service you touched.
- Keep tests: tests move with their code and must pass unchanged. A bug fix comes with a test.
- Update docs/migration/inventory.md and CHANGELOG.md in the same change.
- Split a file that passes about 800 lines by responsibility.

## Never

- Commit secrets, signing keys, `.env` files, databases or build outputs.
- Edit the fetched SDK under `third_party/makepad/sdk` without adding a patch file to
  `third_party/makepad/patches` and listing it in `sdk.json`.
- Give the assistant (`zt-assistant`) any path to placing, changing or closing orders.
- Add public sign-up or raise `MAX_MEMBERS` in the self-host server (ADR 0002).
- Copy third-party Pine engine code; the engine is written from the public manuals.
- Add shadows or glow to the UI.
- Place real trades while testing. Use demo accounts only.

## When unsure

Stop and write down the question with the options you see. Do not guess about contracts,
layers or anything that touches money.
