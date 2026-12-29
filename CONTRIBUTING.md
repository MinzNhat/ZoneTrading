# Contributing

Thank you for helping. This page says how to get a change merged.

## Before you start

- Read [docs/architecture.md](docs/architecture.md). Most review comments are about layers.
- For anything larger than a fix, open an issue first so the approach can be agreed.
- Moving code and changing code go in separate pull requests.

## Set up

```sh
python scripts/setup_sdk.py
cargo test --workspace
```

## Checks (CI runs the same)

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python scripts/check_layers.py
python scripts/setup_sdk.py --check
cd services/core && python -m pytest && python -m ruff check . && python -m black --check .
```

## Code

- Rust: rustfmt defaults with 100 columns; no `unsafe` outside narrow OS FFI adapters; library
  crates return `Result` with their own error types; no `unwrap` outside tests.
- Python: Black and Ruff with 100 columns, type hints on public functions.
- Names say what a thing is in the trader's words (`stop_loss`, not `sl_val`).
- Comments say why, not what. Public items have doc comments.
- User-facing text exists in English and Vietnamese, kept in separate dictionaries.
- UI: no shadows or glow; thin flat borders. Use the widgets in `zt-ui`.
- A change to Makepad is a patch in `third_party/makepad/patches` listed in `sdk.json`.

## Commits and pull requests

- One logical change per commit, written in the imperative ("Add …", "Fix …").
- A pull request says what changed, why, and how it was tested, and updates `CHANGELOG.md`.
- Tests come with behaviour changes. A fixed bug gets a test that failed before.

## License of contributions

By contributing you agree that your contribution is licensed under the AGPL-3.0-only, the
project's license, and that you grant the project maintainer the rights described in
[CLA.md](CLA.md) (including the right to relicense contributions for hosted services,
commercial distributions, and private plugins).
