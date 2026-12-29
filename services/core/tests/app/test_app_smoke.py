"""Startup smoke tests for the self-hosted ZoneTrading Core FastAPI app."""

from __future__ import annotations

import os
import unittest
from unittest.mock import patch

from fastapi.testclient import TestClient

from zonetrading_core.app import app as core_app
from zonetrading_core.app.app import create_app


class AppSmokeTests(unittest.TestCase):
    def test_create_app_lifespan_auth_config_and_sources(self) -> None:
        with patch.dict(
            os.environ,
            {
                "ZONETRADING_REGISTRATION": "disabled",
                "ZONETRADING_GUEST_ACCESS": "true",
                "ZONETRADING_MARKET_PROVIDERS": "vn-stock",
            },
            clear=False,
        ):
            application = create_app()
            with TestClient(application) as client:
                cfg = client.get("/api/auth/config")
                self.assertEqual(cfg.status_code, 200)
                body = cfg.json()
                self.assertFalse(body["registrationEnabled"])

                sources = client.get("/api/market/sources")
                self.assertEqual(sources.status_code, 200)
                ids = {item["id"] for item in sources.json()}
                self.assertIn("vn-stock", ids)
                self.assertNotIn("binance", ids)
                self.assertNotIn("binance-futures", ids)

                # /app redirects to /app/
                redir = client.get("/app", follow_redirects=False)
                self.assertEqual(redir.status_code, 308)
                self.assertEqual(redir.headers["location"], "/app/")

                # Unknown API path is 404, never SPA fallback
                missing = client.get("/api/does-not-exist-route")
                self.assertEqual(missing.status_code, 404)

    def test_mocked_vn_stock_candles_route(self) -> None:
        fake_candles = [
            {
                "time": 1700000000,
                "timestamp": "2023-11-14T22:13:20+00:00",
                "open": 70.0,
                "high": 71.0,
                "low": 69.5,
                "close": 70.5,
                "volume": 1200.0,
            }
        ]
        with (
            patch.dict(
                os.environ,
                {
                    "ZONETRADING_GUEST_ACCESS": "true",
                    "ZONETRADING_MARKET_PROVIDERS": "vn-stock",
                },
                clear=False,
            ),
            patch(
                "zonetrading_core.market.data.vn_provider.VnStockProvider.get_candles",
                return_value={"symbol": "VNM", "timeframe": "1d", "candles": fake_candles},
            ),
        ):
            application = create_app()
            with TestClient(application) as client:
                resp = client.get("/api/market/candles/vn-stock:VNM?timeframe=1d&limit=1")
                self.assertEqual(resp.status_code, 200)
                data = resp.json()
                self.assertEqual(data["symbol"], "vn-stock:VNM")
                self.assertEqual(len(data["candles"]), 1)

    def test_broker_logo_url_and_poll_clamp(self) -> None:
        self.assertIn(
            "icmarkets.com", core_app.broker_logo_url("IC Markets", "ICMarkets-Live") or ""
        )
        self.assertIsNone(core_app.broker_logo_url("Unknown Broker", "Demo"))
        self.assertEqual(core_app.normalize_chart_poll_ms(1), core_app.MIN_CHART_POLL_MS)
        self.assertEqual(core_app.normalize_chart_poll_ms(99999), core_app.MAX_CHART_POLL_MS)
        self.assertEqual(core_app.normalize_chart_poll_ms(True), core_app.DEFAULT_CHART_POLL_MS)


if __name__ == "__main__":
    unittest.main()
