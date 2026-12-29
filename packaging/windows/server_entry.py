"""PyInstaller entry point for the packaged ZoneTradingServer executable."""

from __future__ import annotations

import sys

from zonetrading_core.desktop.main import main

if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
