"""Finish the page Makepad generates: our title, icons and description, no white or grey
flash, and the ZoneTrading animated logo loading screen.

The generated page takes its colours from a style sheet that arrives later, so the browser
shows white first. The ground is written into the page itself, before anything else. It is the
dark one for everybody: the chosen colour mode is only known once the app runs.
"""

from __future__ import annotations

import base64
import json
import re
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
OSS_ROOT = HERE.parents[1]
GROUND = "#111113"
LOADER_GROUND = "#080808"
# The landing page's launch ends on its dark candle (INK in its launch/constants.js).
LAUNCH_GROUND = "#0b0d10"
MARK = "zonetrading-page"
APP_RESOURCES = OSS_ROOT / "crates" / "zt-app" / "resources"
ICONS = APP_RESOURCES / "web"
CELLS_FILE = OSS_ROOT / "crates" / "zt-ui" / "src" / "components" / "loader_cells.bin"
LOADER_JS = HERE / "loader.js"
DESCRIPTION = "ZoneTrading: charts, drawings and indicators for MT5, Binance and Vietnamese markets."


def give_icons(folder: Path) -> str:
    """Copies the icons beside the page, with the manifest that installs it; returns their links."""
    for icon in ICONS.glob("icon-*.png"):
        shutil.copy2(icon, folder / icon.name)
    shutil.copy2(APP_RESOURCES / "logo-light.png", folder / "logo-ink.png")
    shutil.copy2(APP_RESOURCES / "logo-dark.png", folder / "logo-white.png")
    manifest = {
        "name": "ZoneTrading",
        "short_name": "ZoneTrading",
        "description": DESCRIPTION,
        "start_url": ".",
        "display": "standalone",
        "background_color": GROUND,
        "theme_color": GROUND,
        "icons": [
            {"src": "icon-192.png", "sizes": "192x192", "type": "image/png"},
            {"src": "icon-256.png", "sizes": "256x256", "type": "image/png"},
        ],
    }
    text = json.dumps(manifest, indent=2) + "\n"
    (folder / "manifest.webmanifest").write_text(text, encoding="utf-8", newline="\n")
    return f"""<meta name='description' content='{DESCRIPTION}'>
        <meta name='application-name' content='ZoneTrading'>
        <link rel='icon' type='image/png' href='logo-ink.png'>
        <link rel='icon' type='image/png' href='logo-ink.png' media='(prefers-color-scheme: light)'>
        <link rel='icon' type='image/png' href='logo-white.png' media='(prefers-color-scheme: dark)'>
        <link rel='apple-touch-icon' href='icon-192.png'>
        <link rel='manifest' href='manifest.webmanifest'>"""


def finish_dir(folder: Path) -> None:
    page = folder / "index.html"
    text = page.read_text(encoding="utf-8")
    if MARK in text:
        return
    programs = list(folder.glob("*.wasm"))
    named = [one for one in programs if one.name in text]
    if len(named) != 1:
        sys.exit(f"Expected one program in the page, found {len(named)}.")
    cells = CELLS_FILE.read_bytes()
    loader = LOADER_JS.read_text(encoding="utf-8")
    loader = loader.replace("%CELLS%", base64.b64encode(cells).decode())
    loader = loader.replace("%SIZE%", str(named[0].stat().st_size))
    icons = give_icons(folder)
    style = f"""{icons}
        <meta name='color-scheme' content='dark'>
        <meta name='theme-color' content='{GROUND}'>
        <style id='{MARK}'>
            html, body, canvas.full_canvas {{ background: {GROUND} !important; outline: none; }}
            .canvas_loader {{ background: {LOADER_GROUND} !important; }}
            .canvas_loader > div {{ display: none; }}
            #zt-loader {{
                position: fixed; inset: 0; z-index: 10000; background: {LOADER_GROUND};
                transition: opacity 440ms ease; touch-action: none;
                display: flex; flex-direction: column; gap: 20px;
                align-items: center; justify-content: center;
                color: #fcfcfc; font: 14px system-ui, sans-serif; text-align: center;
            }}
            #zt-loader canvas {{ position: absolute; inset: 0; width: 100%; height: 100%; }}
            #zt-loader[data-leaving] {{ opacity: 0; pointer-events: none; }}
            #zt-loader[data-plain] {{ background: {LAUNCH_GROUND}; }}
            #zt-loader[data-plain] canvas {{ display: none; }}
            #zt-loader button {{
                border: 0; border-radius: 6px; padding: 9px 18px; cursor: pointer;
                background: #006fee; color: #fff; font: inherit;
            }}
        </style>"""
    text, heads = re.subn(r"<head>", lambda _: f"<head>\n        {style}", text, count=1)
    text, titles = re.subn(r"<title>.*?</title>", "<title>ZoneTrading</title>", text, count=1)
    script = f"<script>\n{loader}</script>\n    </body>"
    text, bodies = re.subn(r"</body>", lambda _: script, text, count=1)
    if [heads, titles, bodies] != [1, 1, 1] or "canvas_loader" not in text:
        sys.exit("The generated page has changed; update finish_web_page.py.")
    page.write_text(text, encoding="utf-8", newline="\n")


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit("Usage: python finish_web_page.py <web-build-folder>")
    finish_dir(Path(sys.argv[1]).resolve())


if __name__ == "__main__":
    main()
