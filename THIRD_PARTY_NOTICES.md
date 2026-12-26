# Third-party notices

| Component | Use | License |
|---|---|---|
| [Makepad](https://github.com/makepad/makepad) | UI framework, fetched at the revision in `third_party/makepad/sdk.json`; ZoneTrading's changes are the patches in `third_party/makepad/patches` | MIT OR Apache-2.0 |
| [serde](https://serde.rs), serde_json | Serialization | MIT OR Apache-2.0 |

Every Rust dependency's license is checked in CI by `cargo deny` against the allow list in
`deny.toml`. The Pine Script engine is written from the public Pine Script manuals and contains
no third-party engine code.
