"""Unit tests for the self-hosted US stocks provider (mocked Yahoo Finance HTTP)."""

from __future__ import annotations

import io
import json
import unittest
from urllib.error import HTTPError

from zonetrading_core.market.data.provider import (
    ProviderUnavailable,
    SymbolNotFound,
    UnsupportedTimeframe,
)
from zonetrading_core.market.data.us_provider import UsStockProvider


class _FakeResp(io.BytesIO):
    def __enter__(self):
        return self

    def __exit__(self, *_args):
        self.close()


def _chart_payload(timestamps, opens, highs, lows, closes, volumes, regular_price=None):
    return json.dumps(
        {
            "chart": {
                "result": [
                    {
                        "meta": {"regularMarketPrice": regular_price},
                        "timestamp": timestamps,
                        "indicators": {
                            "quote": [
                                {
                                    "open": opens,
                                    "high": highs,
                                    "low": lows,
                                    "close": closes,
                                    "volume": volumes,
                                }
                            ]
                        },
                    }
                ],
                "error": None,
            }
        }
    ).encode("utf-8")


class UsStockProviderTests(unittest.TestCase):
    def test_capabilities_are_bar_only_and_non_tradable(self) -> None:
        provider = UsStockProvider()
        caps = provider.capabilities()
        self.assertTrue(caps.has_volume)
        self.assertEqual(caps.volume_kind, "real")
        self.assertFalse(caps.has_bid_ask)
        self.assertFalse(caps.has_depth)
        self.assertFalse(caps.has_footprint)
        self.assertFalse(caps.trading_supported)

    def test_list_symbols_returns_qualified_us_stock_ids(self) -> None:
        provider = UsStockProvider()
        symbols = provider.list_symbols()
        self.assertGreaterEqual(len(symbols), 150)
        by_code = {item["code"]: item for item in symbols}
        self.assertIn("AAPL", by_code)
        self.assertEqual(by_code["AAPL"]["id"], "us-stock:AAPL")
        self.assertEqual(by_code["AAPL"]["source"], "us-stock")
        self.assertFalse(by_code["AAPL"]["tradable"])

    def test_get_candles_parses_ohlcv_and_resamples_4h(self) -> None:
        body = _chart_payload(
            timestamps=[1700000000, 1700003600, 1700007200, 1700010800],
            opens=[100.0, 102.0, 101.0, 103.0],
            highs=[105.0, 106.0, 104.0, 108.0],
            lows=[99.0, 101.0, 98.0, 102.0],
            closes=[102.0, 101.0, 103.0, 107.0],
            volumes=[10.0, 20.0, 30.0, 40.0],
        )
        seen_urls: list[str] = []

        def fake_open(req, _timeout):
            seen_urls.append(req.full_url)
            return _FakeResp(body)

        provider = UsStockProvider(urlopen=fake_open)
        result = provider.get_candles("us-stock:AAPL", "4h", limit=10)
        self.assertEqual(result["symbol"], "AAPL")
        self.assertEqual(result["timeframe"], "4h")
        self.assertTrue(any("query1.finance.yahoo.com" in u for u in seen_urls))
        candles = result["candles"]
        self.assertGreaterEqual(len(candles), 1)
        self.assertEqual(candles[-1]["close"], 107.0)

    def test_falls_back_from_query1_to_query2_on_error(self) -> None:
        body = _chart_payload([1700000000], [150.0], [152.0], [149.0], [151.5], [1000.0], 151.5)
        hosts: list[str] = []

        def fake_open(req, _timeout):
            hosts.append(req.host)
            if "query1" in req.host:
                raise OSError("temporary failure")
            return _FakeResp(body)

        provider = UsStockProvider(urlopen=fake_open)
        tick = provider.get_tick("NVDA")
        self.assertEqual(hosts, ["query1.finance.yahoo.com", "query2.finance.yahoo.com"])
        self.assertEqual(tick["last"], 151.5)

    def test_404_raises_symbol_not_found_and_429_rate_limits(self) -> None:
        def raise_404(req, _timeout):
            raise HTTPError(req.full_url, 404, "Not Found", {}, None)

        provider_404 = UsStockProvider(urlopen=raise_404)
        with self.assertRaises(SymbolNotFound):
            provider_404.get_candles("NOPE", "1d")

        def raise_429(req, _timeout):
            raise HTTPError(req.full_url, 429, "Too Many Requests", {}, None)

        provider_429 = UsStockProvider(urlopen=raise_429, clock=lambda: 1000.0)
        with self.assertRaises(ProviderUnavailable):
            provider_429.get_candles("AAPL", "1d")

    def test_unsupported_timeframe_raises(self) -> None:
        provider = UsStockProvider()
        with self.assertRaises(UnsupportedTimeframe):
            provider.get_candles("AAPL", "1s")


if __name__ == "__main__":
    unittest.main()
