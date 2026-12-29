"""FastAPI application package for self-hosted ZoneTrading Core."""

from __future__ import annotations

import argparse
from collections.abc import Sequence
from typing import Any


def create_app(*args: Any, **kwargs: Any) -> Any:
    """Create and wire the self-hosted ZoneTrading Core FastAPI application."""
    from zonetrading_core.app.app import create_app as _create_app

    return _create_app(*args, **kwargs)


def main(argv: Sequence[str] | None = None) -> int:
    """CLI entrypoint for ``zonetrading-core``."""
    from zonetrading_core.app import log_setup, runtime_config

    resolved = runtime_config.load()
    parser = argparse.ArgumentParser(
        prog="zonetrading-core",
        description="Run the self-hosted ZoneTrading Core server.",
    )
    parser.add_argument("--host", default=resolved.host, help="Bind host (default from config).")
    parser.add_argument(
        "--port", type=int, default=resolved.port, help="Bind port (default from config)."
    )
    parser.add_argument(
        "--log-level",
        default=resolved.log_level,
        help="Uvicorn log level (default from config).",
    )
    args = parser.parse_args(list(argv) if argv is not None else None)

    runtime_config.apply_environment(resolved)
    log_setup.configure_logging(resolved.log_dir, level=args.log_level)

    import uvicorn

    uvicorn.run(
        "zonetrading_core.app.app:app",
        host=args.host,
        port=args.port,
        log_level=str(args.log_level).lower(),
    )
    return 0


__all__ = ["create_app", "main"]
