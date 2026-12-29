# Packaging and Releases

Scripts, PyInstaller spec, Inno Setup installers, and icons for building distributable
ZoneTrading packages.

## What `packaging/build_release.py` produces

Under `target/release-pack` (or `--out <dir>`):

```
ZoneTradingAdmin-Setup-<version>.exe    Windows Admin installer (Inno Setup 6)
ZoneTrading Admin/
  zt-admin.exe, resources/              ZoneTrading Admin (Rust/Makepad)
  core/ZoneTradingServer.exe            ZoneTrading Core (PyInstaller onedir)
  web/                                  WebAssembly app served at /app/
  apps/windows/ZoneTradingSetup.exe     Trade app + ZoneTrading Connector installer
  apps/android/ZoneTrading.apk          Signed Android APK (when not skipped)
  apps/build.json                       Build IDs for windows, android, web
```

The Connector is the same `zt-admin` binary renamed to `zonetrading-connector.exe`
(`Product::current()` in `crates/zt-admin/src/product.rs` switches mode by executable name),
bundled together with `ZoneTradingServer` in `connector\core`.

## Prerequisites (Windows)

- Rust toolchain (`rust-toolchain.toml`, `wasm32-unknown-unknown` target)
- `cargo-makepad`: `cargo install --path third_party/makepad/sdk/tools/cargo_makepad --locked`
- Python 3.11+ with `services/core`, `services/connector`, `pyinstaller`, `pefile`, `pillow`,
  `pystray` installed
- Inno Setup 6 (`ISCC.exe`)
- Optional: `cloudflared.exe` (for the Share tab)
- Optional (for Android APK): Android SDK + release keystore

## Usage

```powershell
# Full Windows + Web build (skipping Android APK)
python packaging/build_release.py --skip apk

# Include cloudflared.exe and custom output folder
python packaging/build_release.py --skip apk --cloudflared C:\tools\cloudflared.exe --out target\release-pack

# Reuse earlier Rust/Web builds and only repack Core + installers
python packaging/build_release.py --skip rust,web,apk
```

Supported flags:

| Flag | Default | Description |
|---|---|---|
| `--skip` | *(empty)* | Comma-separated stages to skip/reuse: `rust,web,apk,core,app` |
| `--version` | `Cargo.toml` workspace version | Installer version |
| `--cloudflared` | *(empty)* | Path to `cloudflared.exe` to bundle under `cloudflared/` |
| `--iscc` | `%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe` | Path to Inno Setup 6 compiler |
| `--out` | `target/release-pack` | Staging and output directory |

## Environment variables

| Variable | Purpose |
|---|---|
| `ZT_BUILD_ID` | Shared build ID embedded into apps and written to `apps/build.json` (default: UTC timestamp) |
| `ZT_ANDROID_SDK` | Path to Android SDK root (required unless `--skip apk`) |
| `ZT_SIGNING_DIR` | Directory containing `release.properties` and the PKCS12 keystore (required unless `--skip apk`) |
| `ZT_APK_KEYSTORE_PASS` | Overrides `password` in `release.properties`; passed to `apksigner` via `env:ZT_KS_PASS` only |
| `ZONETRADING_CLOUDFLARED_BIN` | Passed automatically by `build_release.py` to `zonetrading_server.spec` |

## Android signing keys (NEVER commit)

Keep signing material **outside** the repository (or in an ignored local `signing/` folder)
and point `ZT_SIGNING_DIR` at it. Never commit `.p12`, `.jks`, `.keystore`, or
`release.properties`.

Example `release.properties`:

```properties
keystore=zonetrading-release.p12
alias=zonetrading
password=replace-or-set-ZT_APK_KEYSTORE_PASS
```

Because signing keys are never stored on GitHub, `.github/workflows/release.yml` builds with
`--skip apk`; release APKs are built and signed on the maintainer's own machine.
