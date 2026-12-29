"""Build ZoneTrading release packages (Admin Setup, user Setup, Web, and optional signed APK).

Produces a self-contained Admin stage folder and Inno Setup installer:

    zt-admin.exe, resources/            ZoneTrading Admin (Rust/Makepad)
    core/ZoneTradingServer.exe          ZoneTrading Core (PyInstaller onedir)
    web/                                WebAssembly app served at /app/
    apps/windows/ZoneTradingSetup.exe   Trade app + ZoneTrading Connector installer
    apps/android/ZoneTrading.apk        Signed Android APK (when not skipped)
    apps/build.json                     Build IDs for windows, android, and web

Example:

    python packaging/build_release.py --skip apk --cloudflared C:\\path\\cloudflared.exe
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import tomllib
from datetime import UTC, datetime
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
PACKAGING = REPO_ROOT / "packaging"
WINDOWS = PACKAGING / "windows"
ASSETS = WINDOWS / "assets"
ICON = ASSETS / "zonetrading.ico"
TARGET = REPO_ROOT / "target"
DEFAULT_OUT = TARGET / "release-pack"
DEFAULT_ISCC = Path(os.getenv("LOCALAPPDATA", "")) / "Programs" / "Inno Setup 6" / "ISCC.exe"

ANDROID_PACKAGE = "com.zonetrading.app"
ANDROID_LABEL = "ZoneTrading"
ANDROID_ABI = "aarch64"


def workspace_version() -> str:
    """Read `[workspace.package].version` from the root Cargo.toml."""
    data = tomllib.loads((REPO_ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    return str(data["workspace"]["package"]["version"])


def build_id() -> str:
    """Stable build identifier shared by every artifact produced in this run."""
    existing = os.getenv("ZT_BUILD_ID", "").strip()
    if existing:
        return existing
    stamp = datetime.now(UTC).strftime("%Y%m%d%H%M%S")
    os.environ["ZT_BUILD_ID"] = stamp
    return stamp


def run(*command: object, cwd: Path = REPO_ROOT, **variables: str) -> None:
    """Run a child command with extra environment variables, failing fast on error."""
    argv = [str(part) for part in command]
    print(">", *argv, flush=True)
    subprocess.run(  # noqa: S603
        argv,
        cwd=cwd,
        env={**os.environ, **variables},
        check=True,
    )


def mark_built(out: Path, platform: str, stamp: str) -> None:
    out.mkdir(parents=True, exist_ok=True)
    (out / f"build-{platform}.txt").write_text(stamp, encoding="utf-8")


def read_built(out: Path, platform: str) -> str:
    try:
        return (out / f"build-{platform}.txt").read_text(encoding="utf-8").strip()
    except OSError:
        return ""


def copy(source: Path, target: Path) -> None:
    if not source.exists():
        raise SystemExit(f"Missing required build artifact: {source}")
    target.parent.mkdir(parents=True, exist_ok=True)
    if source.is_dir():
        shutil.copytree(source, target, dirs_exist_ok=True)
    else:
        shutil.copy2(source, target)


def release_key() -> tuple[Path, str, str]:
    """Read APK signing metadata from ``ZT_SIGNING_DIR/release.properties``.

    ``ZT_APK_KEYSTORE_PASS`` overrides the password stored in the properties file.
    """
    signing_env = os.getenv("ZT_SIGNING_DIR", "").strip()
    if not signing_env:
        raise SystemExit(
            "ZT_SIGNING_DIR is not set. Point it at the folder containing release.properties "
            "and your PKCS12 keystore, or pass --skip apk."
        )
    signing_dir = Path(signing_env).resolve()
    props_file = signing_dir / "release.properties"
    if not props_file.is_file():
        raise SystemExit(f"Missing signing properties: {props_file} (or pass --skip apk)")
    values: dict[str, str] = {}
    for line in props_file.read_text(encoding="utf-8").splitlines():
        if "=" in line and not line.lstrip().startswith("#"):
            key, value = line.split("=", 1)
            values[key.strip()] = value.strip()
    keystore_name = values.get("keystore", "")
    alias = values.get("alias", "")
    password = os.getenv("ZT_APK_KEYSTORE_PASS") or values.get("password", "")
    if not keystore_name or not alias or not password:
        raise SystemExit(
            "release.properties must define keystore, alias, and password "
            "(or set ZT_APK_KEYSTORE_PASS)."
        )
    keystore = signing_dir / keystore_name
    if not keystore.is_file():
        raise SystemExit(f"Keystore file not found: {keystore}")
    return keystore, alias, password


def android_sdk_dir() -> Path:
    sdk_env = os.getenv("ZT_ANDROID_SDK", "").strip()
    if not sdk_env:
        raise SystemExit(
            "ZT_ANDROID_SDK is not set. Point it at your Android SDK directory, "
            "or pass --skip apk."
        )
    sdk = Path(sdk_env).resolve()
    if not sdk.is_dir():
        raise SystemExit(f"Android SDK directory not found: {sdk}")
    return sdk


def sign_apk(apk: Path, sdk: Path) -> None:
    """Re-sign the APK with the release key via apksigner (password via env:ZT_KS_PASS only)."""
    java = sdk / "openjdk" / "bin" / ("java.exe" if os.name == "nt" else "java")
    if not java.is_file():
        java = Path("java")
    signers = list((sdk / "build-tools").glob("*/lib/apksigner.jar"))
    if not signers:
        raise SystemExit(f"apksigner.jar not found under {sdk / 'build-tools'}")
    signer = max(signers)
    keystore, alias, password = release_key()
    common = ["-jar", signer]
    run(
        java,
        *common,
        "sign",
        "--ks",
        keystore,
        "--ks-type",
        "PKCS12",
        "--ks-key-alias",
        alias,
        "--ks-pass",
        "env:ZT_KS_PASS",
        "--key-pass",
        "env:ZT_KS_PASS",
        apk,
        ZT_KS_PASS=password,
    )
    run(java, *common, "verify", apk)


def build_desktop_bundles() -> None:
    """Build standalone Windows bundles for zt-app and zt-admin via cargo-makepad."""
    env = {
        "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS": "-C target-feature=+crt-static",
        "MAKEPAD_APP_ICON_32": str(ASSETS / "zonetrading-32.png"),
        "MAKEPAD_APP_ICON_256": str(ASSETS / "zonetrading.png"),
        "MAKEPAD_SHADER_COMPILE_SCREEN": "off",
    }
    run(
        "cargo",
        "makepad",
        "desktop",
        "bundle",
        "--name=ZoneTrading",
        "-p",
        "zt-app",
        "--release",
        **env,
    )
    run(
        "cargo",
        "makepad",
        "desktop",
        "bundle",
        "--name=ZoneTrading Admin",
        "-p",
        "zt-admin",
        "--release",
        **env,
    )


def build_web() -> None:
    """Build the WebAssembly frontend for zt-app."""
    run(
        "cargo",
        "makepad",
        "wasm",
        "build",
        "-p",
        "zt-app",
        "--release",
        MAKEPAD_SHADER_COMPILE_SCREEN="off",
    )


def build_apk() -> Path:
    """Build and sign the aarch64 Android APK for zt-app."""
    sdk = android_sdk_dir()
    release_key()  # Fail fast before a long Android build if signing config is missing.
    sdk_arg = "--sdk-path=" + str(sdk).replace("\\", "/")
    run(
        "cargo",
        "makepad",
        "android",
        sdk_arg,
        f"--abi={ANDROID_ABI}",
        f"--package-name={ANDROID_PACKAGE}",
        f"--app-label={ANDROID_LABEL}",
        "build",
        "-p",
        "zt-app",
        "--release",
        RUSTC_BOOTSTRAP="1",
        MAKEPAD_SHADER_COMPILE_SCREEN="off",
    )
    apk = TARGET / "android" / "makepad-android-apk" / "zt_app" / "apk" / "zone_trading.apk"
    if not apk.is_file():
        apk = TARGET / "makepad-android-apk" / "zt_app" / "apk" / "zone_trading.apk"
    if not apk.is_file():
        raise SystemExit(f"Expected APK was not produced: {apk}")
    sign_apk(apk, sdk)
    return apk


def freeze_core(out: Path, cloudflared: str) -> Path:
    """Freeze ZoneTradingServer with PyInstaller using packaging/windows/zonetrading_server.spec."""
    page = out / "page"
    page.mkdir(parents=True, exist_ok=True)
    (page / "index.html").write_text(
        "<!doctype html><title>ZoneTrading</title>\n", encoding="utf-8"
    )
    dist = out / "core"
    work = out / "work" / "zonetrading_server"
    spec = WINDOWS / "zonetrading_server.spec"
    run(
        sys.executable,
        "-m",
        "PyInstaller",
        "--noconfirm",
        "--distpath",
        dist,
        "--workpath",
        work,
        spec,
        ZONETRADING_FRONTEND_BUILD=str(page),
        ZONETRADING_CLOUDFLARED_BIN=cloudflared,
    )
    return dist / "ZoneTradingServer"


def check_alone(program: Path) -> None:
    """Fail if the Windows PE imports vcruntime/msvcp DLLs missing on a clean machine."""
    import pefile

    image = pefile.PE(str(program), fast_load=True)
    image.parse_data_directories(directories=[1])
    names = [entry.dll.decode().lower() for entry in image.DIRECTORY_ENTRY_IMPORT]
    image.close()
    missing = [name for name in names if name.startswith(("vcruntime", "msvcp"))]
    if missing:
        raise SystemExit(f"{program.name} depends on {', '.join(missing)}")


def give_icon(program: Path, out: Path) -> None:
    """Embed the ZoneTrading icon into a Windows executable."""
    from PyInstaller import config
    from PyInstaller.utils.win32.icon import CopyIcons

    config.CONF.setdefault("workpath", str(out / "work"))
    CopyIcons(str(program), str(ICON))


def finish_exe(program: Path, out: Path) -> None:
    check_alone(program)
    give_icon(program, out)


def compile_setup(
    iscc: str, script_name: str, output: Path, version: str, **values: object
) -> None:
    values |= {"AppVersion": version, "OutputDir": output, "Icon": ICON}
    defines = [f"/D{name}={value}" for name, value in values.items()]
    run(iscc, "/Qp", *defines, WINDOWS / script_name)


def pack_app_setup(
    bundles: Path, core: Path, setup: Path, out: Path, iscc: str, version: str
) -> None:
    """Build ZoneTradingSetup.exe (trade app + renamed Connector + Core)."""
    parts = out / "app"
    shutil.rmtree(parts, ignore_errors=True)
    copy(bundles / "ZoneTrading", parts / "app")
    finish_exe(parts / "app" / "zonetrading.exe", out)

    copy(bundles / "ZoneTrading Admin", parts / "connector")
    connector = parts / "connector" / "zonetrading-connector.exe"
    (parts / "connector" / "zt-admin.exe").rename(connector)
    finish_exe(connector, out)

    compile_setup(iscc, "app.iss", setup.parent, version, SourceDir=parts, CoreDir=core)


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        prog="build_release.py",
        description="Build ZoneTrading Windows/Web/Android release artifacts.",
    )
    parser.add_argument(
        "--skip",
        default="",
        help="Comma-separated stages to reuse/skip: rust,web,apk,core,app",
    )
    parser.add_argument(
        "--version",
        default=workspace_version(),
        help="Installer version (default: workspace version from Cargo.toml)",
    )
    parser.add_argument(
        "--cloudflared",
        default="",
        help="Path to cloudflared.exe to bundle into ZoneTradingServer",
    )
    parser.add_argument(
        "--iscc",
        default=str(DEFAULT_ISCC),
        help="Path to Inno Setup 6 compiler (ISCC.exe)",
    )
    parser.add_argument(
        "--out",
        default=str(DEFAULT_OUT),
        help="Output directory (default: target/release-pack)",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    options = parse_args(argv)
    skip = {part.strip() for part in options.skip.split(",") if part.strip()}
    out = Path(options.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    stamp = build_id()

    if "rust" not in skip:
        build_desktop_bundles()
        mark_built(out, "windows", stamp)
    if "web" not in skip:
        build_web()
        mark_built(out, "web", stamp)

    apk = TARGET / "android" / "makepad-android-apk" / "zt_app" / "apk" / "zone_trading.apk"
    if not apk.is_file():
        apk = TARGET / "makepad-android-apk" / "zt_app" / "apk" / "zone_trading.apk"
    if "apk" not in skip:
        apk = build_apk()
        mark_built(out, "android", stamp)

    core = out / "core" / "ZoneTradingServer"
    if "core" not in skip:
        core = freeze_core(out, options.cloudflared)

    bundles = TARGET / "makepad-bundle" / "bundles" / "release"
    setup = out / "setup" / "ZoneTradingSetup.exe"
    if "app" not in skip:
        pack_app_setup(bundles, core, setup, out, options.iscc, options.version)

    stage = out / "ZoneTrading Admin"
    shutil.rmtree(stage, ignore_errors=True)
    if stage.exists():
        raise SystemExit(f"Stage folder is in use; close the running program first: {stage}")

    copy(bundles / "ZoneTrading Admin", stage)
    finish_exe(stage / "zt-admin.exe", out)
    # Place ZoneTradingServer.exe directly under <Admin>/core/ to match crates/zt-admin/src/host.rs.
    copy(core, stage / "core")
    copy(TARGET / "makepad-wasm-app" / "release" / "zt-app", stage / "web")
    run(sys.executable, PACKAGING / "web" / "finish_web_page.py", stage / "web")
    copy(setup, stage / "apps" / "windows" / setup.name)
    if apk.is_file():
        copy(apk, stage / "apps" / "android" / "ZoneTrading.apk")

    identity = {name: read_built(out, name) for name in ("windows", "android", "web")}
    (stage / "apps" / "build.json").write_text(json.dumps(identity), encoding="utf-8")

    compile_setup(options.iscc, "admin.iss", out, options.version, SourceDir=stage)
    print(f"Ready: {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
