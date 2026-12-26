# Changelog

All notable changes are written here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- The layered workspace: `zt-core`, `zt-pine`, `zt-studies`, `zt-quant`, `zt-protocol`,
  `zt-application`, `zt-assistant`, `zt-ui`, `zt-app`, `zt-admin`, with the layer check.
- The self-host server and connector packages, and the personal hosting policy.
- Makepad SDK setup at a pinned revision with ZoneTrading's 29 patches.
- Phase 1 pure domain moved into `zt-core`: `time`, `market` (`types`, `symbol_match`,
  `connections`), `series`, `layout` (`arrangement`, `document`, `viewport`, `setting_rows`,
  `shortcuts`, `quick_ring`), `drawings`, `trading` (`orders`, `trading_panels`,
  `replay_steps`) with 114 unit tests passing.
