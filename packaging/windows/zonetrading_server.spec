# PyInstaller spec for ZoneTrading Server (onedir, windowed).
# -*- mode: python ; coding: utf-8 -*-

import importlib.util
import os
import sys
from pathlib import Path

from PyInstaller.utils.hooks import collect_data_files, collect_submodules

WINDOWS_DIR = Path(SPECPATH).resolve()
REPO_ROOT = WINDOWS_DIR.parents[1]
CORE_SRC = REPO_ROOT / "services" / "core" / "src"
CONNECTOR_SRC = REPO_ROOT / "services" / "connector" / "src"
EA_SOURCE = REPO_ROOT / "services" / "connector" / "ea" / "ZoneTradingFast.mq5"
ASSETS_DIR = WINDOWS_DIR / "assets"
ENTRY = WINDOWS_DIR / "server_entry.py"


def _pkg_modules(package: str) -> list[str]:
    return [
        name
        for name in collect_submodules(package)
        if ".tests" not in name
        and not name.endswith(".tests")
        and not name.rsplit(".", 1)[-1].startswith("test_")
    ]


core_pkg = CORE_SRC / "zonetrading_core"
datas: list[tuple[str, str]] = [
    (
        str(core_pkg / "desktop" / "i18n" / "en.json"),
        "zonetrading_core/desktop/i18n",
    ),
    (
        str(core_pkg / "desktop" / "i18n" / "vi.json"),
        "zonetrading_core/desktop/i18n",
    ),
    (
        str(core_pkg / "documents" / "chart_settings_fields.json"),
        "zonetrading_core/documents",
    ),
    (
        str(core_pkg / "mt5" / "indicators" / "ZoneTradingBridge.mq5"),
        "zonetrading_core/mt5/indicators",
    ),
    (
        str(core_pkg / "mt5" / "manager" / "setup" / "brokers.json"),
        "zonetrading_core/mt5/manager/setup",
    ),
    (
        str(core_pkg / "assistant" / "chart_assistant_pine_guide.json"),
        "zonetrading_core/assistant",
    ),
    (str(EA_SOURCE), "ea"),
    (str(ASSETS_DIR / "zonetrading.ico"), "assets"),
    (str(ASSETS_DIR / "zonetrading.png"), "assets"),
    (str(ASSETS_DIR / "zonetrading-32.png"), "assets"),
]

datas += collect_data_files("tzdata")
datas += collect_data_files("certifi")

frontend = os.environ.get("ZONETRADING_FRONTEND_BUILD", "").strip()
if frontend and (Path(frontend) / "index.html").is_file():
    datas.append((frontend, "frontend"))

cloudflared = os.environ.get("ZONETRADING_CLOUDFLARED_BIN", "").strip()
if cloudflared and Path(cloudflared).is_file():
    datas.append((cloudflared, "cloudflared"))
else:
    print("WARNING: building without cloudflared.exe (Share tab will report it missing)")

icon = ASSETS_DIR / "zonetrading.ico"
if not icon.is_file():
    raise SystemExit(f"App icon missing: {icon}")

if sys.platform == "win32" and importlib.util.find_spec("MetaTrader5") is None:
    raise SystemExit(
        "MetaTrader5 package is required to freeze ZoneTradingServer on Windows "
        "(install it or enable include-system-site-packages in .venv)."
    )

hidden = (
    _pkg_modules("zonetrading_core")
    + _pkg_modules("zonetrading_connector")
    + collect_submodules("uvicorn")
    + collect_submodules("websockets")
    + ["MetaTrader5", "pystray._win32", "PIL._tkinter_finder", "certifi"]
)

a = Analysis(
    [str(ENTRY)],
    pathex=[str(CORE_SRC), str(CONNECTOR_SRC)],
    binaries=[],
    datas=datas,
    hiddenimports=hidden,
    excludes=["pytest", "black", "ruff", "matplotlib", "IPython"],
    noarchive=False,
)
pyz = PYZ(a.pure)
exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="ZoneTradingServer",
    console=False,
    icon=str(icon),
    debug=False,
    upx=False,
)
coll = COLLECT(exe, a.binaries, a.datas, name="ZoneTradingServer", upx=False)
