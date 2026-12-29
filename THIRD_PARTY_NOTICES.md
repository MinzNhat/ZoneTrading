# Third-party notices

| Component | Use | License |
|---|---|---|
| [Makepad](https://github.com/makepad/makepad) | UI framework, fetched at the revision in `third_party/makepad/sdk.json`; ZoneTrading's changes are the patches in `third_party/makepad/patches` | MIT OR Apache-2.0 |
| [serde](https://serde.rs), serde_json | Rust serialization | MIT OR Apache-2.0 |
| [FastAPI](https://fastapi.tiangolo.com) | Self-hosted Core HTTP/WebSocket API | MIT |
| [Uvicorn](https://www.uvicorn.org) | ASGI server for Core | BSD-3-Clause |
| [Pydantic](https://docs.pydantic.dev) | Schema validation in Core | MIT |
| [NumPy](https://numpy.org) | Market data &amp; array operations in Core | BSD-3-Clause |
| [websockets](https://websockets.readthedocs.io) | Connector &amp; market stream transport | BSD-3-Clause |
| [certifi](https://github.com/certifi/python-certifi) | Mozilla CA root certificate bundle | MPL-2.0 |

Every Rust dependency's license is checked in CI by `cargo deny` against the allow list in
`deny.toml`. The Pine Script engine is written from the public Pine Script manuals and contains
no third-party engine code.
