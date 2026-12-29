"""ZoneTrading Connector: links a user's own MT5 to their ZoneTrading account."""

from __future__ import annotations

import argparse
from collections.abc import Sequence

VERSION = "0.1.0"


def main(argv: Sequence[str] | None = None) -> int:
    """CLI entrypoint for ``zonetrading-connector``."""
    parser = argparse.ArgumentParser(
        prog="zonetrading-connector",
        description="ZoneTrading Connector helper.",
    )
    parser.add_argument("--version", action="version", version=f"zonetrading-connector {VERSION}")
    parser.parse_args(list(argv) if argv is not None else None)
    return 0


__all__ = ["VERSION", "main"]
