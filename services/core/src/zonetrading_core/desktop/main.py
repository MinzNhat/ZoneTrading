"""Entry point: ``ZoneTradingServer.exe [--headless] [--port N] [--data-dir DIR]``."""

from __future__ import annotations

import argparse
import logging
import signal
import sys
import threading

from zonetrading_core.desktop import APP_NAME, __version__
from zonetrading_core.desktop.environment import (
    configure_desktop_mt5,
    ensure_standard_streams,
    register_web_mime_types,
    wine_version,
)

logger = logging.getLogger("zonetrading_core")


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(prog="ZoneTradingServer", description=APP_NAME)
    parser.add_argument("--headless", action="store_true", help="run without a window")
    parser.add_argument(
        "--service", action="store_true", help="run for the admin app, without a window"
    )
    parser.add_argument("--port", type=int, help="port for this run (not saved)")
    parser.add_argument("--host", help="bind address for this run (not saved)")
    parser.add_argument("--data-dir", help="data directory (default %%APPDATA%%/ZoneTrading)")
    parser.add_argument("--frontend-dir", help="frontend build directory override")
    parser.add_argument(
        "--reuse-tunnel-file",
        help="reuse an existing tunnel while its old launcher stays open",
    )
    parser.add_argument("--version", action="version", version=f"{APP_NAME} {__version__}")
    parser.add_argument("--open-chart", action="store_true", help="open the chart window on start")
    # Internal: a restart waits for the previous copy to release its lock.
    parser.add_argument("--restarted", action="store_true", help=argparse.SUPPRESS)
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    ensure_standard_streams()
    raw_args = sys.argv[1:] if argv is None else argv
    from zonetrading_core.mt5.manager.protocol import WORKER_FLAG
    from zonetrading_core.mt5.manager.setup.registry_cleanup import HELPER_FLAG

    if HELPER_FLAG in raw_args:
        # Elevated one-shot: re-verify and delete one stale uninstall key.
        from zonetrading_core.mt5.manager.setup.registry_cleanup import helper_main

        return helper_main(raw_args)

    if WORKER_FLAG in raw_args:
        # MT5 worker subprocess: no window, server, lock or config writes.
        from zonetrading_core.mt5.manager.worker import run_worker

        return run_worker(raw_args)
    register_web_mime_types()
    args = parse_args(raw_args)
    borrowed = None
    if args.reuse_tunnel_file:
        import json
        from pathlib import Path

        from zonetrading_core.desktop.server import port_available
        from zonetrading_core.desktop.tunnel_session import (
            PersistentTunnelController,
            same_process,
        )

        borrowed = json.loads(Path(args.reuse_tunnel_file).read_text(encoding="utf-8-sig"))
        PersistentTunnelController._validate(borrowed)
        if not same_process(borrowed) or not same_process(borrowed.get("parent", {})):
            raise ValueError("The original tunnel/launcher is no longer running")
        if args.port and args.port != borrowed["port"]:
            raise ValueError("Existing tunnel requires its original port")
        if not port_available("127.0.0.1", borrowed["port"]):
            raise ValueError("Stop only the old server first; leave its launcher and Share running")
        args.port = borrowed["port"]

    from zonetrading_core.app.log_setup import configure_logging
    from zonetrading_core.desktop.settings import load_settings

    if args.service:
        from zonetrading_core.desktop.service import prepare_data

        prepare_data(args.data_dir)
    settings = load_settings(args.data_dir, args.port, args.host, args.frontend_dir)
    runtime = settings.runtime
    log_buffer = configure_logging(runtime.logs_dir, runtime.log_level, console=args.headless)
    if settings.frontend_warning:
        logger.warning(settings.frontend_warning)

    from zonetrading_core.app import runtime_config

    runtime_config.apply_environment(runtime)
    # The desktop manages explicit instances. A missing legacy mt5Path is not
    # permission to launch a terminal from Program Files (or to keep retrying it).
    configure_desktop_mt5(runtime.mt5_path)
    from zonetrading_core.desktop.app_settings import apply_startup_environment
    from zonetrading_core.mt5.manager.secret_store import SecretStore

    apply_startup_environment(
        settings.raw, SecretStore(runtime.data_dir or settings.config_path.parent)
    )
    logger.info(
        "%s %s; data=%s; frontend=%s; wine=%s",
        APP_NAME,
        __version__,
        runtime.data_dir,
        runtime.frontend_dir or "(Core default)",
        wine_version() or "no",
    )

    from zonetrading_core.desktop.server import ServerController

    controller = ServerController(runtime.host, runtime.port, runtime.log_level)
    from zonetrading_core.mt5.manager.service import Mt5Service

    mt5_service = Mt5Service(settings.config_path, runtime.data_dir or settings.config_path.parent)
    try:
        if args.headless:
            mt5_service.manager.start_autostart(interactive=False)
            from zonetrading_core.desktop.data_tools import BackupScheduler

            BackupScheduler(settings, runtime.data_dir or settings.config_path.parent).start()
            return run_headless(controller)

        from zonetrading_core.accounts.desktop_users import UserService
        from zonetrading_core.desktop.share import ShareService
        from zonetrading_core.desktop.tunnel_session import PersistentTunnelController

        users_service = UserService(settings.config_path, mt5_service.instances)
        from zonetrading_core.desktop.data_tools import BackupScheduler

        share_service = ShareService(
            PersistentTunnelController(
                (runtime.data_dir or settings.config_path.parent) / "tunnel",
                borrowed=borrowed,
            ),
            controller,
            settings,
        )
        backup_scheduler = BackupScheduler(
            settings, runtime.data_dir or settings.config_path.parent
        )
        try:
            if args.service:
                from zonetrading_core.desktop.service import run_service

                return run_service(
                    settings,
                    controller,
                    log_buffer,
                    mt5_service,
                    users_service,
                    share_service,
                    backup_scheduler,
                )
            return run_headless(controller)
        finally:
            share_service.shutdown()
            backup_scheduler.stop()
    finally:
        mt5_service.shutdown()


def run_headless(controller) -> int:
    from zonetrading_core.desktop.server import ServerState

    stop = threading.Event()
    for name in ("SIGINT", "SIGTERM", "SIGBREAK"):
        if hasattr(signal, name):
            signal.signal(getattr(signal, name), lambda *_: stop.set())
    controller.start()
    status = controller.wait_until_settled()
    if status.state != ServerState.RUNNING:
        logger.error(
            "Could not start: %s%s",
            status.reason,
            f" (free port: {status.suggested_port})" if status.suggested_port else "",
        )
        return 2
    print(f"{APP_NAME} running at {controller.url}", flush=True)
    while not stop.wait(0.5):
        if controller.status.state != ServerState.RUNNING:
            break
    controller.stop()
    return 0 if controller.status.state == ServerState.STOPPED else 1


if __name__ == "__main__":
    sys.exit(main())
