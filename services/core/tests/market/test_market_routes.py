"""Route tests for build_market_router and tradable-source guard."""

from __future__ import annotations

import unittest

from fastapi import FastAPI, HTTPException
from fastapi.testclient import TestClient

from zonetrading_core.market.data.guard import require_tradable_source
from zonetrading_core.market.data.provider import Capabilities, ProviderUnavailable
from zonetrading_core.market.data.registry import MarketDataRegistry
from zonetrading_core.market.routes import build_market_router


class _FakeMt5:
    id = "mt5"
    label = "MetaTrader 5"

    def __init__(self, *, fail_symbols: bool = False) -> None:
        self._fail_symbols = fail_symbols

    def capabilities(self) -> Capabilities:
        return Capabilities(
            has_volume=True,
            volume_kind="tick",
            has_bid_ask=True,
            has_ticks=True,
            has_depth=True,
            has_footprint=True,
            trading_supported=True,
            paper_supported=True,
            timeframes=frozenset({"1m", "4h"}),
        )

    def available(self) -> bool:
        return not self._fail_symbols

    def list_symbols(self):
        if self._fail_symbols:
            raise ProviderUnavailable("MT5 initialize failed")
        return [{"name": "XAUUSD", "code": "XAUUSD", "tradable": True}]

    def get_candles(self, code, timeframe, **_options):
        return {"symbol": code, "timeframe": timeframe, "candles": []}

    def get_tick(self, code):
        return {"symbol": code, "bid": 2500.0, "ask": 2500.2}

    def snapshot_ticks(self, codes):
        return {code: {"bid": 2500.0, "ask": 2500.2, "occurredAt": 5_000} for code in codes}

    def health(self):
        return {"ok": True}


class _FakeExternal:
    id = "fixture"
    label = "Fixture source"

    def capabilities(self) -> Capabilities:
        return Capabilities(volume_kind="real", timeframes=frozenset({"1m"}))

    def available(self) -> bool:
        return True

    def list_symbols(self):
        return [{"name": "DEMO", "code": "DEMO", "tradable": False}]

    def get_candles(self, code, timeframe, **_options):
        return {"symbol": code, "timeframe": timeframe, "candles": []}

    def get_tick(self, code):
        return {"symbol": code, "bid": 1.0, "ask": 1.1}

    def snapshot_ticks(self, codes):
        return {code: {"bid": 1.0, "ask": 1.1, "occurredAt": 5_000} for code in codes}

    def health(self):
        return {"ok": True}


class _DisabledExternal(_FakeExternal):
    id = "disabled-src"
    label = "Disabled source"

    def available(self) -> bool:
        return False

    def list_symbols(self):
        raise ProviderUnavailable("Source disabled")

    def get_candles(self, code, timeframe, **_options):
        raise ProviderUnavailable("Source disabled")


class MarketRoutesTests(unittest.TestCase):
    def test_sources_list_mt5_with_execution_capabilities(self) -> None:
        registry = MarketDataRegistry()
        registry.register(_FakeMt5())
        app = FastAPI()
        app.include_router(build_market_router(registry))
        with TestClient(app) as client:
            sources = client.get("/api/market/sources").json()
        mt5 = next(item for item in sources if item["id"] == "mt5")
        self.assertEqual(mt5["status"], "available")
        self.assertTrue(mt5["capabilities"]["tradingSupported"])
        self.assertIn("4h", mt5["capabilities"]["timeframes"])

    def test_external_symbols_are_prefixed_and_a_failing_source_does_not_hide_others(self) -> None:
        registry = MarketDataRegistry()
        registry.register(_FakeMt5(fail_symbols=True))
        registry.register(_FakeExternal())
        registry.register(_DisabledExternal())
        app = FastAPI()
        app.include_router(build_market_router(registry))
        with TestClient(app) as client:
            rows = client.get("/api/market/symbols").json()
            self.assertEqual(rows[0]["id"], "fixture:DEMO")
            self.assertEqual(rows[0]["source"], "fixture")
            only_mt5 = client.get("/api/market/symbols?source=mt5")
            self.assertEqual(only_mt5.status_code, 503)
            disabled = client.get("/api/market/candles/disabled-src:DEMO?timeframe=1m")
            self.assertEqual(disabled.status_code, 503)
            self.assertEqual(disabled.json()["detail"]["code"], "source_unavailable")
            tick = client.get("/api/market/tick/fixture:DEMO").json()
            self.assertEqual(tick["symbol"], "fixture:DEMO")
            self.assertEqual(tick["source"], "fixture")

    def test_tradable_source_guard_blocks_external_sources(self) -> None:
        registry = MarketDataRegistry()
        registry.register(_FakeMt5())
        registry.register(_FakeExternal())
        require_tradable_source("XAUUSD", "live", registry=registry)
        with self.assertRaises(HTTPException) as error:
            require_tradable_source("fixture:DEMO", "live", registry=registry)
        self.assertEqual(error.exception.status_code, 409)


if __name__ == "__main__":
    unittest.main()
