"""Tests enforcing ADR 0002 section 4 trading permissions on host MT5 & connectors."""

from __future__ import annotations

import os
import tempfile
import unittest
from unittest.mock import AsyncMock, MagicMock, patch

from fastapi import FastAPI
from fastapi.testclient import TestClient

from zonetrading_core.accounts import user_access
from zonetrading_core.accounts.access_control import install_access_control
from zonetrading_core.accounts.user_sync import router as auth_router
from zonetrading_core.connector import routes as connector_routes
from zonetrading_core.connector import store as connector_store
from zonetrading_core.trading import trading_sessions


class TradingPermissionsTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.prev_db = os.environ.get("OPENCHARTS_USERS_DB")
        self.prev_ws = os.environ.get("ZONETRADING_WORKSPACES_DB")
        self.prev_guest = os.environ.get("ZONETRADING_GUEST_ACCESS")
        os.environ["OPENCHARTS_USERS_DB"] = os.path.join(self.temp.name, "users.sqlite3")
        os.environ["ZONETRADING_WORKSPACES_DB"] = os.path.join(self.temp.name, "ws.sqlite3")
        os.environ["ZONETRADING_GUEST_ACCESS"] = "1"
        user_access.invalidate_cache()

        self.owner = user_access.create_user(
            "owner@example.com",
            "owner-pass-123",
            live_trading=True,
            trade_instances=("default", "a"),
            data_source="default",
            data_sources=("default", "a"),
        )
        # Member is given host_data=True AND even a live_trading/trade_instances row:
        # ADR 0002 still forbids trading on the host's MT5 terminals.
        self.member = user_access.create_user(
            "member@example.com",
            "member-pass-123",
            live_trading=True,
            host_data=True,
            trade_instances=("default", "a"),
            data_source="default",
            data_sources=("default", "a"),
        )

        self.owner_conn_id, _ = connector_store.add(self.owner.user_id, "Owner MT5", "mt5")
        self.member_conn_id, _ = connector_store.add(self.member.user_id, "Member MT5", "mt5")

        app = FastAPI()
        app.include_router(auth_router)
        app.include_router(trading_sessions.router, prefix="/api")
        app.include_router(connector_routes.router)
        install_access_control(app)
        self.client = TestClient(app)

        self.owner_headers = self._login("owner@example.com", "owner-pass-123")
        self.member_headers = self._login("member@example.com", "member-pass-123")

    def tearDown(self) -> None:
        self.client.close()
        for key, prev in (
            ("OPENCHARTS_USERS_DB", self.prev_db),
            ("ZONETRADING_WORKSPACES_DB", self.prev_ws),
            ("ZONETRADING_GUEST_ACCESS", self.prev_guest),
        ):
            if prev is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = prev
        user_access.invalidate_cache()
        self.temp.cleanup()

    def _login(self, email: str, password: str) -> dict[str, str]:
        resp = self.client.post("/api/auth/login", json={"email": email, "password": password})
        self.assertEqual(resp.status_code, 200, resp.text)
        return {"Authorization": f"Bearer {resp.json()['accessToken']}"}

    def test_member_even_with_host_data_cannot_trade_on_host_mt5(self) -> None:
        # Access payload never advertises host liveTrading or tradeInstances for a member.
        access = self.client.get("/api/auth/access", headers=self.member_headers).json()
        self.assertFalse(access["liveTrading"])
        self.assertEqual(access["tradeInstances"], [])
        self.assertTrue(access["mt5Data"])

        # Switching to live mode on the host terminal is refused with 403.
        switch = self.client.put(
            "/api/trading/session",
            json={"mode": "live"},
            headers=self.member_headers,
        )
        self.assertEqual(switch.status_code, 403, switch.text)

        # Direct host copy-order route is also refused for members.
        direct_resp = self.client.post(
            "/api/trading/copy/orders",
            json={
                "requestId": "req-member-001",
                "action": "place",
                "symbol": "XAUUSD",
                "side": "BUY",
                "orderType": "MARKET",
                "quantity": 0.01,
                "targets": [{"instanceId": "a"}],
            },
            headers=self.member_headers,
        )
        self.assertEqual(direct_resp.status_code, 403, direct_resp.text)

    def test_owner_can_trade_on_host_mt5_with_mocked_broker(self) -> None:
        switch = self.client.put(
            "/api/trading/session",
            json={"mode": "live"},
            headers=self.owner_headers,
        )
        self.assertEqual(switch.status_code, 200, switch.text)
        self.assertEqual(switch.json()["mode"], "live")

        fake_live = MagicMock()
        fake_live.execute.return_value = {"status": "ok", "ticket": 999}
        with patch.object(trading_sessions, "live_provider", return_value=fake_live):
            placed = self.client.post(
                "/api/trading/trade",
                json={
                    "requestId": "req-owner-001",
                    "action": "place",
                    "symbol": "XAUUSD",
                    "side": "BUY",
                    "orderType": "MARKET",
                    "quantity": 0.01,
                    "login": 12345,
                    "server": "Demo-Server",
                },
                headers=self.owner_headers,
            )
        self.assertEqual(placed.status_code, 200, placed.text)
        self.assertEqual(placed.json()["ticket"], 999)
        fake_live.execute.assert_called_once()

    def test_member_trades_through_own_connector_but_other_users_connector_is_403(self) -> None:
        mock_ask = AsyncMock(return_value=(200, b'{"status":"ok","ticket":42}'))
        order = {
            "requestId": "req-conn-001",
            "action": "place",
            "symbol": "XAUUSD",
            "side": "buy",
            "orderType": "market",
            "volume": 0.01,
        }
        with patch.object(connector_routes.hub, "ask", mock_ask):
            own = self.client.post(
                f"/api/connector/{self.member_conn_id}/mt5/trade",
                json=order,
                headers=self.member_headers,
            )
            self.assertEqual(own.status_code, 200, own.text)
            self.assertEqual(own.json()["ticket"], 42)
            mock_ask.assert_awaited_once()

            other = self.client.post(
                f"/api/connector/{self.owner_conn_id}/mt5/trade",
                json=order,
                headers=self.member_headers,
            )
            self.assertEqual(other.status_code, 403, other.text)
            self.assertEqual(other.json()["detail"]["code"], "connector_not_owned")

            unauth = self.client.post(
                f"/api/connector/{self.member_conn_id}/mt5/trade",
                json=order,
            )
            self.assertEqual(unauth.status_code, 401, unauth.text)


if __name__ == "__main__":
    unittest.main()
