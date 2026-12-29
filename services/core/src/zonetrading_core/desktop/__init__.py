"""ZoneTrading Server desktop launcher.

Runs ZoneTrading Core (``zonetrading_core.app.app``) in-process and serves the bundled
frontend build. Server control lives in :mod:`.server`; UI code lives in :mod:`.ui`.
"""

from importlib.metadata import PackageNotFoundError, version

try:
    __version__ = version("zonetrading-core")
except PackageNotFoundError:
    __version__ = "1.0.0"

APP_NAME = "ZoneTrading Server"
