"""Tests for symbol id parsing/formatting and MarketDataRegistry."""

from __future__ import annotations

import unittest

from zonetrading_core.market.data.provider import Capabilities, ProviderUnavailable
from zonetrading_core.market.data.registry import (
    MarketDataRegistry,
    build_registry,
    configured_provider_ids,
)
from zonetrading_core.market.data.symbols import format_symbol_id, parse_symbol_id


class FakeMt5:
    id = "mt5"
    label = "MetaTrader 5"

    def capabilities(self):
        return Capabilities(trading_supported=True, paper_supported=True)

    def available(self):
        return True


class SymbolIdTests(unittest.TestCase):
    def test_bare_ids_and_unregistered_prefixes_stay_mt5(self):
        self.assertEqual(parse_symbol_id("XAUUSD", {"binance"}), ("mt5", "XAUUSD"))
        self.assertEqual(parse_symbol_id("US30.cash"), ("mt5", "US30.cash"))
        self.assertEqual(parse_symbol_id("vn:VNM", {"binance"}), ("mt5", "vn:VNM"))
        self.assertEqual(parse_symbol_id("mt5:XAUUSD", {"mt5"}), ("mt5", "mt5:XAUUSD"))
        self.assertEqual(
            parse_symbol_id("Binance:BTCUSDT", {"binance"}),
            ("mt5", "Binance:BTCUSDT"),
        )

    def test_registered_prefix_round_trips(self):
        registered = {"binance", "vn"}
        for source, code in (("binance", "BTCUSDT"), ("vn", "VNM"), ("mt5", "XAUUSD")):
            with self.subTest(source=source):
                raw = format_symbol_id(source, code)
                self.assertEqual(parse_symbol_id(raw, registered), (source, code))
        self.assertEqual(format_symbol_id("mt5", "XAUUSD"), "XAUUSD")
        self.assertEqual(format_symbol_id("binance", "BTCUSDT"), "binance:BTCUSDT")
        with self.assertRaises(ValueError):
            format_symbol_id("Bad Source", "X")


class RegistryTests(unittest.TestCase):
    def test_default_configuration_is_mt5_only(self):
        self.assertEqual(configured_provider_ids(""), ["mt5"])
        self.assertEqual(configured_provider_ids(" MT5 , vn-stock,vn-stock"), ["mt5", "vn-stock"])
        registry = build_registry(FakeMt5(), {}, "mt5")
        self.assertEqual([item.id for item in registry.providers()], ["mt5"])
        self.assertFalse(registry.is_external("vn-stock:VCB"))

    def test_unknown_ids_are_ignored_and_failed_providers_are_listed_unavailable(self):
        def broken():
            raise RuntimeError("no network")

        registry = build_registry(FakeMt5(), {"vn": ("Vietnam equities", broken)}, "mt5,vn,unknown")
        self.assertEqual([item.id for item in registry.providers()], ["mt5", "vn"])
        payload = registry.source_payload(registry.get("vn"))
        self.assertEqual(payload["status"], "unavailable")
        self.assertFalse(payload["capabilities"]["tradingSupported"])
        with self.assertRaises(ProviderUnavailable):
            registry.get("vn").get_candles(
                "VNM", "1m", limit=1, from_ms=None, to_ms=None, strict=False
            )
        self.assertEqual(registry.parse("vn:VNM"), ("vn", "VNM"))

    def test_register_rejects_invalid_ids(self):
        provider = FakeMt5()
        provider.id = "Bad Id"
        with self.assertRaises(ValueError):
            MarketDataRegistry().register(provider)


if __name__ == "__main__":
    unittest.main()
