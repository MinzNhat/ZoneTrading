"""Security and RPC contract tests for zonetrading_core.desktop.host_rpc and host_api."""

from __future__ import annotations

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace

from zonetrading_core.accounts.desktop_users import UserService
from zonetrading_core.desktop.host_api import HostApi
from zonetrading_core.desktop.host_rpc import HostRpcServer, RpcError, call


class HostRpcSecurityTests(unittest.TestCase):
    def test_loopback_rpc_enforces_token_and_maps_errors(self) -> None:
        def ok_handler(params: dict) -> dict:
            return {"echo": params.get("value")}

        def fail_handler(_params: dict) -> None:
            raise RpcError("custom.error.code", detail="bad")

        server = HostRpcServer({"echo": ok_handler, "fail": fail_handler})
        server.start()
        try:
            self.assertGreater(server.port, 0)
            denied = call((server.port, "wrong-token"), "echo", {"value": 1})
            self.assertEqual(denied, {"ok": False, "error": "host.error.denied"})

            unknown = call((server.port, server.token), "nope", {})
            self.assertEqual(unknown, {"ok": False, "error": "host.error.unknown"})

            good = call((server.port, server.token), "echo", {"value": "hi"})
            self.assertEqual(good, {"ok": True, "result": {"echo": "hi"}})

            err = call((server.port, server.token), "fail", {})
            self.assertEqual(
                err, {"ok": False, "error": "custom.error.code", "values": {"detail": "bad"}}
            )
        finally:
            server.stop()

    def test_host_api_users_rpc_exposes_and_updates_host_data(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            config_path = Path(tmp) / "config.json"
            users_service = UserService(config_path)
            window = SimpleNamespace(
                context=SimpleNamespace(
                    users=users_service,
                    mt5=None,
                    share=None,
                    controller=SimpleNamespace(url="http://127.0.0.1:3000", host="127.0.0.1"),
                    settings=SimpleNamespace(
                        config_path=config_path,
                        launcher={},
                        runtime=SimpleNamespace(data_dir=Path(tmp)),
                        raw={},
                    ),
                    translate=None,
                )
            )
            api = HostApi(window)
            api.rpc_user_create(
                {
                    "email": "owner@example.com",
                    "displayName": "Owner",
                    "password": "Password123!",
                    "confirm": "Password123!",
                    "enabled": True,
                    "live": True,
                }
            )
            api.rpc_user_create(
                {
                    "email": "member@example.com",
                    "displayName": "Member",
                    "password": "Password123!",
                    "confirm": "Password123!",
                    "enabled": True,
                    "live": False,
                    "hostData": False,
                }
            )
            listed = api.rpc_users({})
            by_email = {u["email"]: u for u in listed["users"]}
            self.assertFalse(by_email["member@example.com"]["hostData"])

            api.rpc_user_update(
                {
                    "id": by_email["member@example.com"]["id"],
                    "displayName": "Member",
                    "enabled": True,
                    "live": False,
                    "hostData": True,
                    "sources": ["default"],
                    "dataSource": "default",
                }
            )
            listed_after = api.rpc_users({})
            by_email_after = {u["email"]: u for u in listed_after["users"]}
            self.assertTrue(by_email_after["member@example.com"]["hostData"])

    def test_desktop_module_cli_help_runs_from_source(self) -> None:
        done = subprocess.run(  # noqa: S603
            [sys.executable, "-m", "zonetrading_core.desktop", "--help"],
            capture_output=True,
            text=True,
            timeout=15,
            check=False,
        )
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("--service", done.stdout)
        self.assertIn("--data-dir", done.stdout)


if __name__ == "__main__":
    unittest.main()
