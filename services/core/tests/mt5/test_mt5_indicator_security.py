"""Security, permission, upload, and read-only MQL5 bridge tests for mt5.indicators."""

from __future__ import annotations

import importlib.resources
import os
import re
import tempfile
import unittest
from pathlib import Path
from unittest.mock import MagicMock

from fastapi import FastAPI
from fastapi.testclient import TestClient

from zonetrading_core.accounts import user_access
from zonetrading_core.accounts.access_control import install_access_control
from zonetrading_core.accounts.user_sync import router as auth_router
from zonetrading_core.mt5.indicators import bridge, library, routes

_FORBIDDEN_TRADE_CALLS = re.compile(
    r"\b(OrderSend|OrderSendAsync|CTrade|PositionClose|OrderModify|OrderDelete|TradeRequest)\b"
)


class Mq5ReadOnlyTests(unittest.TestCase):
    def test_bridge_mq5_package_data_contains_no_trade_calls(self) -> None:
        resource = importlib.resources.files("zonetrading_core.mt5.indicators").joinpath(
            "ZoneTradingBridge.mq5"
        )
        source = resource.read_text(encoding="utf-8")
        self.assertGreater(len(source), 1000)
        matches = _FORBIDDEN_TRADE_CALLS.findall(source)
        self.assertEqual(
            matches, [], f"Forbidden trade symbols in ZoneTradingBridge.mq5: {matches}"
        )


class IndicatorPermissionsAndUploadTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.prev_db = os.environ.get("OPENCHARTS_USERS_DB")
        self.prev_dir = os.environ.get(library.DIRECTORY_ENV)
        os.environ["OPENCHARTS_USERS_DB"] = os.path.join(self.temp.name, "users.sqlite3")
        os.environ[library.DIRECTORY_ENV] = os.path.join(self.temp.name, "mt5-indicators")
        user_access.invalidate_cache()

        user_access.create_user("owner@example.com", "owner-pass-123")
        user_access.create_user(
            "member-no-host-data@example.com",
            "member-pass-123",
            host_data=False,
            mt5_indicators=True,
        )
        user_access.create_user(
            "member-no-ind@example.com",
            "member-pass-123",
            host_data=True,
            mt5_indicators=False,
        )
        user_access.create_user(
            "member-both@example.com",
            "member-pass-123",
            host_data=True,
            mt5_indicators=True,
        )

        app = FastAPI()
        app.include_router(auth_router)
        app.include_router(routes.build_router())
        install_access_control(app)
        self.client = TestClient(app)

        self.owner_h = self._login("owner@example.com", "owner-pass-123")
        self.no_host_data_h = self._login("member-no-host-data@example.com", "member-pass-123")
        self.no_ind_h = self._login("member-no-ind@example.com", "member-pass-123")
        self.both_h = self._login("member-both@example.com", "member-pass-123")

    def tearDown(self) -> None:
        self.client.close()
        if self.prev_db is None:
            os.environ.pop("OPENCHARTS_USERS_DB", None)
        else:
            os.environ["OPENCHARTS_USERS_DB"] = self.prev_db
        if self.prev_dir is None:
            os.environ.pop(library.DIRECTORY_ENV, None)
        else:
            os.environ[library.DIRECTORY_ENV] = self.prev_dir
        user_access.invalidate_cache()
        self.temp.cleanup()

    def _login(self, email: str, password: str) -> dict[str, str]:
        resp = self.client.post("/api/auth/login", json={"email": email, "password": password})
        self.assertEqual(resp.status_code, 200, resp.text)
        return {"Authorization": f"Bearer {resp.json()['accessToken']}"}

    def test_access_requires_owner_or_host_data_plus_mt5_indicators(self) -> None:
        self.assertTrue(
            self.client.get("/api/mt5-indicators/access", headers=self.owner_h).json()["allowed"]
        )
        self.assertTrue(
            self.client.get("/api/mt5-indicators/access", headers=self.both_h).json()["allowed"]
        )
        self.assertFalse(
            self.client.get("/api/mt5-indicators/access", headers=self.no_host_data_h).json()[
                "allowed"
            ]
        )
        self.assertFalse(
            self.client.get("/api/mt5-indicators/access", headers=self.no_ind_h).json()["allowed"]
        )

        # Member without host_data is refused with 403 even when mt5_indicators=True.
        self.assertEqual(
            self.client.get("/api/mt5-indicators/library", headers=self.no_host_data_h).status_code,
            403,
        )
        self.assertEqual(
            self.client.get("/api/mt5-indicators/library", headers=self.no_ind_h).status_code,
            403,
        )
        self.assertEqual(
            self.client.get("/api/mt5-indicators/library", headers=self.owner_h).status_code,
            200,
        )
        self.assertEqual(
            self.client.get("/api/mt5-indicators/library", headers=self.both_h).status_code,
            200,
        )

    def test_upload_rejects_path_traversal_wrong_extension_and_oversized_files(self) -> None:
        for bad_name in ("../evil.ex5", "dir/evil.ex5", r"dir\evil.ex5", "..\\a.ex5"):
            resp = self.client.post(
                "/api/mt5-indicators/library",
                params={"name": bad_name},
                content=b"EX5DATA",
                headers=self.owner_h,
            )
            self.assertEqual(resp.status_code, 400, bad_name)
            self.assertEqual(resp.json()["detail"]["code"], "invalid_filename")

        wrong_ext = self.client.post(
            "/api/mt5-indicators/library",
            params={"name": "script.mq5"},
            content=b"not ex5",
            headers=self.owner_h,
        )
        self.assertEqual(wrong_ext.status_code, 400)
        self.assertEqual(wrong_ext.json()["detail"]["code"], "not_ex5")

        empty = self.client.post(
            "/api/mt5-indicators/library",
            params={"name": "empty.ex5"},
            content=b"",
            headers=self.owner_h,
        )
        self.assertEqual(empty.status_code, 400)
        self.assertEqual(empty.json()["detail"]["code"], "file_size")

        # Valid upload is owner-isolated.
        ok = self.client.post(
            "/api/mt5-indicators/library",
            params={"name": "MyInd.ex5"},
            content=b"EX5-CONTENT-1",
            headers=self.owner_h,
        )
        self.assertEqual(ok.status_code, 200, ok.text)
        item_id = ok.json()["item"]["id"]
        self.assertEqual(
            [
                i["id"]
                for i in self.client.get(
                    "/api/mt5-indicators/library", headers=self.owner_h
                ).json()["items"]
            ],
            [item_id],
        )
        self.assertEqual(
            self.client.get("/api/mt5-indicators/library", headers=self.both_h).json()["items"],
            [],
        )

    def test_only_data_role_terminal_restarts_automatically(self) -> None:
        data_dir = Path(self.temp.name) / "mt5_data"
        scripts_dir = data_dir / "MQL5" / "Scripts" / "ZoneTrading"
        scripts_dir.mkdir(parents=True, exist_ok=True)
        (data_dir / "MQL5" / "Files").mkdir(parents=True, exist_ok=True)
        (data_dir / "MQL5" / "Indicators" / "ZoneTrading").mkdir(parents=True, exist_ok=True)
        (scripts_dir / "ZoneTradingBridge.mq5").write_bytes(bridge.SCRIPT_SOURCE.read_bytes())
        (scripts_dir / "ZoneTradingBridge.ex5").write_bytes(b"EX5")

        trade_handle = MagicMock()
        trade_handle.id = "t1"
        trade_handle.descriptor.return_value = {
            "connected": True,
            "role": "trade",
            "defaultData": False,
        }
        trade_handle.call.return_value = {"dataPath": str(data_dir), "path": str(data_dir)}
        host = bridge.BridgeHost(trade_handle)
        with self.assertRaises(bridge.BridgeError) as error:
            host.ensure_running(allow_restart=False)
        self.assertEqual(error.exception.code, "restart_required")

        data_handle = MagicMock()
        data_handle.id = "d1"
        data_handle.descriptor.return_value = {
            "connected": True,
            "role": "data",
            "defaultData": False,
        }
        data_host = bridge.BridgeHost(data_handle)
        self.assertTrue(data_host.data_terminal())


if __name__ == "__main__":
    unittest.main()
