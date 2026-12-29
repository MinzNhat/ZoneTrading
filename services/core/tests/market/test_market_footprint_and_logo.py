"""Tests for /api/market/logo public route and /api/market/footprint routing."""

from __future__ import annotations

import sys
import types
import unittest
from unittest.mock import MagicMock, patch

from fastapi import FastAPI
from fastapi.testclient import TestClient

from zonetrading_core.accounts import access_control
from zonetrading_core.market.data.registry import MarketDataRegistry
from zonetrading_core.market.routes import build_market_router


class MarketFootprintAndLogoTests(unittest.TestCase):
    def test_logo_route_is_public_when_guest_access_disabled(self) -> None:
        self.assertIn(("GET", "/api/market/logo"), access_control.PUBLIC_ROUTES)

    def test_mt5_footprint_routes_to_bridge_app_for_bare_and_instance_symbols(self) -> None:
        registry = MarketDataRegistry()
        provider = MagicMock()
        provider.id = "mt5-wrk1"
        provider.kind = "mt5"
        registry.register(provider)

        app = FastAPI()
        app.include_router(build_market_router(registry))
        client = TestClient(app)

        sample = {
            "symbol": "XAUUSD",
            "from": 1000,
            "to": 61000,
            "step": 0.5,
            "source": "quote_ticks",
            "count": 10,
            "rows": [{"price": 2650.0, "buy": 6.0, "sell": 4.0, "neutral": 0.0}],
        }
        fake_app_pkg = types.ModuleType("zonetrading_core.app")
        fake_bridge = types.ModuleType("zonetrading_core.app.app")
        fp_mock = MagicMock(return_value=sample)
        fake_bridge.footprint = fp_mock  # type: ignore[attr-defined]
        fake_app_pkg.app = fake_bridge  # type: ignore[attr-defined]

        with (
            patch.dict(
                sys.modules,
                {
                    "zonetrading_core.app": fake_app_pkg,
                    "zonetrading_core.app.app": fake_bridge,
                },
            ),
            patch("zonetrading_core.market.routes.require_data_source", return_value=None),
        ):
            bare = client.get("/api/market/footprint/XAUUSD?from=1000&to=61000&step=0.5")
            self.assertEqual(bare.status_code, 200)
            self.assertEqual(bare.json()["symbol"], "XAUUSD")
            self.assertEqual(len(bare.json()["rows"]), 1)
            self.assertEqual(fp_mock.call_count, 1)

            scoped = client.get(
                "/api/market/footprint/mt5-wrk1%3AXAUUSD?from=1000&to=61000&step=0.5"
            )
            self.assertEqual(scoped.status_code, 200)
            self.assertEqual(scoped.json()["symbol"], "mt5-wrk1:XAUUSD")
            self.assertEqual(len(scoped.json()["rows"]), 1)
            self.assertEqual(fp_mock.call_count, 2)


if __name__ == "__main__":
    unittest.main()
