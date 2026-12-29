"""Tests enforcing ADR 0002 section 4: host MT5 data stays with the owner only."""

from __future__ import annotations

import json
import os
import sys
import tempfile
import types
import unittest
from pathlib import Path
from unittest.mock import MagicMock, patch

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
from zonetrading_core.market.flow import liquidity_heatmap, market_depth
from zonetrading_core.market.routes import build_market_router


class _StubProvider:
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
        return {"symbol": code, "bid": 2650.0, "ask": 2650.2}

    def snapshot_ticks(self, codes):
        return {}

    def health(self):
        return {"ok": True}


class OwnerMt5IsolationTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.prev_db = os.environ.get("OPENCHARTS_USERS_DB")
        self.prev_guest = os.environ.get("ZONETRADING_GUEST_ACCESS")
        os.environ["OPENCHARTS_USERS_DB"] = os.path.join(self.temp.name, "users.sqlite3")
        os.environ["ZONETRADING_GUEST_ACCESS"] = "1"
        user_access.invalidate_cache()

        user_access.create_user(
            "owner@example.com",
            "owner-pass-123",
            data_source="default",
            data_sources=("default", "a"),
        )
        # The member has MT5 sources recorded, but reads them only once the owner allows it.
        user_access.create_user(
            "member@example.com",
            "member-pass-123",
            data_source="default",
            data_sources=("default", "a"),
        )

        registry = MarketDataRegistry()
        registry.register(_StubProvider("mt5", "MetaTrader 5"))
        registry.register(_StubProvider("mt5-a", "Owner Broker A"))
        registry.register(_StubProvider("vn-stock", "VN Stocks"))

        store = liquidity_heatmap.LiquidityStore(Path(self.temp.name) / "liq.sqlite3")
        self.liq_service = liquidity_heatmap.LiquidityService(
            store,
            liquidity_heatmap.LiquidityRecorder(store, lambda _s: ("native", {"levels": []})),
            lambda _s: "native",
        )

        app = FastAPI()
        app.include_router(auth_router)
        app.include_router(build_market_router(registry))
        app.include_router(market_depth.router)
        app.include_router(liquidity_heatmap.router)
        app.dependency_overrides[market_depth.depth_reader] = lambda: (
            lambda symbol: {"symbol": symbol, "levels": [], "available": True}
        )
        app.dependency_overrides[liquidity_heatmap.liquidity_service] = lambda: self.liq_service
        install_access_control(app)
        self.client = TestClient(app)

        self.owner_headers = self._login("owner@example.com", "owner-pass-123")
        self.member_headers = self._login("member@example.com", "member-pass-123")

    def tearDown(self) -> None:
        self.liq_service.recorder.stop()
        thread = self.liq_service.recorder._thread
        if thread is not None:
            thread.join(timeout=2.0)
        self.client.close()
        if self.prev_db is None:
            os.environ.pop("OPENCHARTS_USERS_DB", None)
        else:
            os.environ["OPENCHARTS_USERS_DB"] = self.prev_db
        if self.prev_guest is None:
            os.environ.pop("ZONETRADING_GUEST_ACCESS", None)
        else:
            os.environ["ZONETRADING_GUEST_ACCESS"] = self.prev_guest
        user_access.invalidate_cache()
        self.temp.cleanup()

    def _login(self, email: str, password: str) -> dict[str, str]:
        resp = self.client.post("/api/auth/login", json={"email": email, "password": password})
        self.assertEqual(resp.status_code, 200, resp.text)
        return {"Authorization": f"Bearer {resp.json()['accessToken']}"}

    def test_owner_reads_host_mt5_candles_tick_footprint_depth_and_liquidity(self) -> None:
        sources = [
            s["id"]
            for s in self.client.get("/api/market/sources", headers=self.owner_headers).json()
        ]
        self.assertIn("mt5", sources)
        self.assertIn("mt5-a", sources)

        self.assertEqual(
            self.client.get(
                "/api/market/candles/XAUUSD?timeframe=1m", headers=self.owner_headers
            ).status_code,
            200,
        )
        self.assertEqual(
            self.client.get(
                "/api/market/candles/mt5-a:XAUUSD?timeframe=1m", headers=self.owner_headers
            ).status_code,
            200,
        )
        self.assertEqual(
            self.client.get("/api/market/tick/XAUUSD", headers=self.owner_headers).status_code,
            200,
        )
        self.assertEqual(
            self.client.get("/mt5/depth/XAUUSD", headers=self.owner_headers).status_code,
            200,
        )
        self.assertEqual(
            self.client.get(
                "/mt5/liquidity/XAUUSD?from=1000&to=61000&step=0.5",
                headers=self.owner_headers,
            ).status_code,
            200,
        )

        fake_app_pkg = types.ModuleType("zonetrading_core.app")
        fake_bridge = types.ModuleType("zonetrading_core.app.app")
        fake_bridge.footprint = MagicMock(  # type: ignore[attr-defined]
            return_value={"symbol": "XAUUSD", "from": 1000, "to": 61000, "step": 0.5, "rows": []}
        )
        fake_app_pkg.app = fake_bridge  # type: ignore[attr-defined]
        with patch.dict(
            sys.modules,
            {
                "zonetrading_core.app": fake_app_pkg,
                "zonetrading_core.app.app": fake_bridge,
            },
        ):
            fp = self.client.get(
                "/api/market/footprint/XAUUSD?from=1000&to=61000&step=0.5",
                headers=self.owner_headers,
            )
        self.assertEqual(fp.status_code, 200)

    def test_member_is_refused_host_mt5_data_but_can_read_non_mt5_sources(self) -> None:
        sources = [
            s["id"]
            for s in self.client.get("/api/market/sources", headers=self.member_headers).json()
        ]
        self.assertNotIn("mt5", sources)
        self.assertNotIn("mt5-a", sources)
        self.assertIn("vn-stock", sources)

        for path in (
            "/api/market/candles/XAUUSD?timeframe=1m",
            "/api/market/candles/mt5-a:XAUUSD?timeframe=1m",
            "/api/market/tick/XAUUSD",
            "/api/market/footprint/XAUUSD?from=1000&to=61000&step=0.5",
            "/mt5/depth/XAUUSD",
            "/mt5/liquidity/XAUUSD?from=1000&to=61000&step=0.5",
        ):
            with self.subTest(path=path):
                resp = self.client.get(path, headers=self.member_headers)
                self.assertEqual(resp.status_code, 403, resp.text)
                self.assertEqual(
                    resp.json()["detail"]["code"], access_control.DATA_SOURCE_NOT_GRANTED
                )

        # Public non-MT5 source (VN stocks) remains readable by members.
        vn = self.client.get(
            "/api/market/candles/vn-stock:VCB?timeframe=1m", headers=self.member_headers
        )
        self.assertEqual(vn.status_code, 200)

        # Market websocket subscription filter strips host MT5 symbols for members.
        member_principal = principal_for(self.member_headers["Authorization"])
        filtered = json.loads(
            _filter_subscription(
                json.dumps({"chartSymbols": ["XAUUSD", "mt5-a:XAUUSD", "vn-stock:VCB"]}),
                member_principal,
            )
        )
        self.assertEqual(filtered["chartSymbols"], ["vn-stock:VCB"])

    def test_member_the_owner_allows_reads_the_granted_host_mt5_sources(self) -> None:
        user_access.set_host_data_access("member@example.com", True)
        sources = [
            s["id"]
            for s in self.client.get("/api/market/sources", headers=self.member_headers).json()
        ]
        self.assertIn("mt5", sources)
        self.assertIn("mt5-a", sources)
        for path in (
            "/api/market/candles/XAUUSD?timeframe=1m",
            "/api/market/candles/mt5-a:XAUUSD?timeframe=1m",
        ):
            with self.subTest(path=path):
                resp = self.client.get(path, headers=self.member_headers)
                self.assertEqual(resp.status_code, 200, resp.text)

        user_access.set_host_data_access("member@example.com", False)
        resp = self.client.get(
            "/api/market/candles/XAUUSD?timeframe=1m", headers=self.member_headers
        )
        self.assertEqual(resp.status_code, 403, resp.text)

    def test_a_new_member_starts_without_host_mt5_data(self) -> None:
        user = user_access.create_user(
            "new@example.com", "new-pass-12345", data_sources=("default", "a")
        )
        self.assertFalse(user.host_data)
        self.assertFalse(user.payload()["hostData"])


if __name__ == "__main__":
    unittest.main()
