"""Market-route access control tests ported from BE/test_access_control.py.

Note: Tests requiring full app.py / mt5_instances / trading_sessions / WS sockets
defer to Phase 9d/9e/9g.
"""

from __future__ import annotations

import json
import os
import tempfile
import unittest

from fastapi import FastAPI
from fastapi.testclient import TestClient

from zonetrading_core.accounts import access_control, user_access
from zonetrading_core.accounts.access_control import (
    _filter_subscription,
    install_access_control,
    principal_for,
)
from zonetrading_core.accounts.user_sync import router as auth_router
from zonetrading_core.market.data.provider import Capabilities
from zonetrading_core.market.data.registry import MarketDataRegistry
from zonetrading_core.market.routes import build_market_router


class _FakeProvider:
    def __init__(self, provider_id: str, label: str) -> None:
        self.id = provider_id
        self.label = label

    def capabilities(self) -> Capabilities:
        return Capabilities(trading_supported=self.id.startswith("mt5"))

    def available(self) -> bool:
        return True

    def list_symbols(self):
        return [{"name": "XAUUSD", "code": "XAUUSD", "tradable": self.id.startswith("mt5")}]

    def get_candles(self, code, timeframe, **_options):
        return {"symbol": code, "timeframe": timeframe, "candles": []}

    def get_tick(self, code):
        return {"symbol": code, "bid": 2500.0, "ask": 2500.2}

    def snapshot_ticks(self, codes):
        return {}

    def health(self):
        return {"ok": True}


class MarketAccessControlTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.prev_db = os.environ.get("OPENCHARTS_USERS_DB")
        self.prev_guest = os.environ.get("ZONETRADING_GUEST_ACCESS")
        self.prev_guest_src = os.environ.get("ZONETRADING_GUEST_DATA_SOURCE")
        os.environ["OPENCHARTS_USERS_DB"] = os.path.join(self.temp.name, "users.sqlite3")
        os.environ["ZONETRADING_GUEST_ACCESS"] = "1"
        os.environ["ZONETRADING_GUEST_DATA_SOURCE"] = "default"
        user_access.invalidate_cache()

        registry = MarketDataRegistry()
        registry.register(_FakeProvider("mt5", "MetaTrader 5"))
        registry.register(_FakeProvider("mt5-a", "Broker A"))
        registry.register(_FakeProvider("mt5-b", "Broker B"))
        registry.register(_FakeProvider("vn-stock", "VN Stocks"))

        app = FastAPI()
        app.include_router(auth_router)
        app.include_router(build_market_router(registry))
        install_access_control(app)
        self.client = TestClient(app)

    def tearDown(self) -> None:
        self.client.close()
        for key, prev in (
            ("OPENCHARTS_USERS_DB", self.prev_db),
            ("ZONETRADING_GUEST_ACCESS", self.prev_guest),
            ("ZONETRADING_GUEST_DATA_SOURCE", self.prev_guest_src),
        ):
            if prev is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = prev
        user_access.invalidate_cache()
        self.temp.cleanup()

    def _login_headers(self, email: str, password: str) -> dict[str, str]:
        resp = self.client.post("/api/auth/login", json={"email": email, "password": password})
        self.assertEqual(resp.status_code, 200, resp.text)
        return {"Authorization": f"Bearer {resp.json()['accessToken']}"}

    def test_locked_user_cannot_login_and_sessions_are_revoked(self) -> None:
        owner = user_access.create_user("owner@example.com", "strong-password")
        headers = self._login_headers("owner@example.com", "strong-password")
        self.assertEqual(self.client.get("/api/auth/access", headers=headers).status_code, 200)

        user_access.set_locked(owner.user_id, True)
        self.assertEqual(self.client.get("/api/auth/access", headers=headers).status_code, 401)
        locked_login = self.client.post(
            "/api/auth/login",
            json={"email": "owner@example.com", "password": "strong-password"},
        )
        self.assertEqual(locked_login.status_code, 403)
        self.assertEqual(locked_login.json()["detail"]["code"], access_control.ACCOUNT_LOCKED)

    def test_password_reset_revokes_existing_tokens(self) -> None:
        owner = user_access.create_user("owner@example.com", "strong-password")
        headers = self._login_headers("owner@example.com", "strong-password")
        user_access.reset_password(owner.user_id, "newer-password")
        resp = self.client.get("/api/auth/access", headers=headers)
        self.assertEqual(resp.status_code, 401)
        self.assertEqual(resp.json()["detail"]["code"], access_control.SESSION_REVOKED)

    def test_guest_access_disabled_requires_sign_in(self) -> None:
        os.environ["ZONETRADING_GUEST_ACCESS"] = "0"
        resp = self.client.get("/api/market/sources")
        self.assertEqual(resp.status_code, 401)
        self.assertEqual(resp.json()["detail"]["code"], access_control.GUEST_ACCESS_DISABLED)

    def test_ungranted_mt5_instance_is_hidden_and_refused(self) -> None:
        user_access.create_user(
            "owner@example.com",
            "strong-password",
            data_source="a",
            data_sources=("a",),
        )
        headers = self._login_headers("owner@example.com", "strong-password")
        sources = self.client.get("/api/market/sources", headers=headers).json()
        source_ids = [item["id"] for item in sources]
        self.assertIn("mt5-a", source_ids)
        self.assertNotIn("mt5-b", source_ids)

        allowed = self.client.get("/api/market/candles/mt5-a:XAUUSD?timeframe=1m", headers=headers)
        self.assertEqual(allowed.status_code, 200)

        denied = self.client.get("/api/market/candles/mt5-b:XAUUSD?timeframe=1m", headers=headers)
        self.assertEqual(denied.status_code, 403)
        self.assertEqual(denied.json()["detail"]["code"], access_control.DATA_SOURCE_NOT_GRANTED)

        principal = principal_for(headers["Authorization"])
        filtered = json.loads(
            _filter_subscription(
                json.dumps({"chartSymbols": ["mt5-a:XAUUSD", "mt5-b:XAUUSD", "vn-stock:VCB"]}),
                principal,
            )
        )
        self.assertEqual(filtered["chartSymbols"], ["mt5-a:XAUUSD", "vn-stock:VCB"])


if __name__ == "__main__":
    unittest.main()
