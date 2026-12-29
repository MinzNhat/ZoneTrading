"""Tests for OHLC normalization/merging and MetaTrader5 import isolation.

Note: Mt5LockIsolationTests (testing ``mt5.instances``) defers to Phase 9e.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import unittest
from types import SimpleNamespace
from unittest.mock import patch

from zonetrading_core.market.data.mt5_provider import Mt5Provider
from zonetrading_core.market.data.ohlc_bridge import (
    detect_candle_gaps,
    merge_backfill_candles,
    normalize_candles,
)
from zonetrading_core.market.data.vn_provider import VnStockProvider


class _FakeHttpResponse:
    def __init__(self, payload: object, headers: dict[str, str] | None = None) -> None:
        self._body = json.dumps(payload).encode("utf-8")
        self.headers = headers or {}

    def read(self) -> bytes:
        return self._body

    def __enter__(self) -> _FakeHttpResponse:
        return self

    def __exit__(self, *_args: object) -> None:
        return None


class Mt5ImportIsolationTests(unittest.TestCase):
    def test_no_metatrader5_imported_at_module_import(self) -> None:
        # Run in a fresh subprocess so earlier tests in the same pytest process
        # cannot pollute sys.modules with a real or mocked MetaTrader5 entry.
        code = (
            "import sys; "
            "import zonetrading_core.market; "
            "import zonetrading_core.market.data.mt5_provider; "
            "import zonetrading_core.market.data.ohlc_bridge; "
            "import zonetrading_core.market.data.vn_provider; "
            "assert 'MetaTrader5' not in sys.modules, 'MetaTrader5 was imported'"
        )
        result = subprocess.run(  # noqa: S603  fixed python -c import check
            [sys.executable, "-c", code],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)


class OhlcBridgeTests(unittest.TestCase):
    def test_normalize_candles_sorts_dedupes_and_enforces_ohlc_invariants(self) -> None:
        raw = [
            {
                "time": 1_700_000_120_000,
                "open": 100.0,
                "high": 99.0,  # inverted high/low
                "low": 105.0,
                "close": 98.0,
                "volume": -5.0,
            },
            {
                "time": 1_700_000_060,
                "open": 99.0,
                "high": 100.0,
                "low": 98.5,
                "close": 99.2,
                "volume": 3.0,
                "closed": False,
            },
            {
                "time": 1_700_000_060_000,
                "open": 99.0,
                "high": 101.0,
                "low": 98.5,
                "close": 100.5,
                "volume": 10.0,
                "closed": True,
            },
            {
                "time": 1_700_000_000,
                "open": 95.0,
                "high": 99.5,
                "low": 94.0,
                "close": 99.0,
                "volume": 7.0,
            },
        ]

        with patch.dict(os.environ, {"ZONETRADING_SDK_ENABLED": "1"}):
            out = normalize_candles(raw, source="mt5", timeframe="1m")
        self.assertEqual(
            [bar["time"] for bar in out], [1_700_000_000, 1_700_000_060, 1_700_000_120]
        )
        self.assertEqual(out[1]["close"], 100.5)
        self.assertEqual(out[1]["volume"], 10.0)
        self.assertEqual(out[2]["high"], 105.0)
        self.assertEqual(out[2]["low"], 98.0)
        self.assertEqual(out[2]["volume"], 0.0)
        self.assertIn("timestamp", out[0])
        self.assertTrue(out[0]["timestamp"].endswith("+00:00"))

    def test_merge_backfill_candles_fills_reconnect_gap_with_zero_duplicates(self) -> None:
        base = 1_700_000_000
        existing = [
            {"time": base, "open": 10, "high": 11, "low": 9, "close": 10.5, "volume": 1},
            {
                "time": base + 180,
                "open": 12,
                "high": 12.5,
                "low": 11.8,
                "close": 12.1,
                "volume": 2,
                "closed": False,
            },
        ]
        with patch.dict(os.environ, {"ZONETRADING_SDK_ENABLED": "1"}):
            gaps_before = detect_candle_gaps(existing, timeframe="1m", source="mt5")
            self.assertEqual(len(gaps_before), 1)
            self.assertEqual(gaps_before[0]["missingBars"], 2)

            incoming = [
                {"time": base * 1000, "open": 10, "high": 11, "low": 9, "close": 10.5, "volume": 1},
                {
                    "time": (base + 60) * 1000,
                    "open": 10.5,
                    "high": 11.5,
                    "low": 10.2,
                    "close": 11.2,
                    "volume": 3,
                },
                {
                    "time": (base + 120) * 1000,
                    "open": 11.2,
                    "high": 12.2,
                    "low": 11.0,
                    "close": 12.0,
                    "volume": 4,
                },
                {
                    "time": (base + 180) * 1000,
                    "open": 12,
                    "high": 13.0,
                    "low": 11.8,
                    "close": 12.9,
                    "volume": 9,
                    "closed": True,
                },
            ]

            merged = merge_backfill_candles(existing, incoming, source="mt5", timeframe="1m")
            self.assertEqual(
                [bar["time"] for bar in merged],
                [base, base + 60, base + 120, base + 180],
            )
            self.assertEqual(merged[-1]["close"], 12.9)
            self.assertEqual(merged[-1]["volume"], 9.0)
            self.assertEqual(detect_candle_gaps(merged, timeframe="1m", source="mt5"), [])

    def test_sdk_disabled_fallback_bypasses_normalization(self) -> None:
        raw = [
            {"time": 200, "open": 2, "high": 3, "low": 1, "close": 2.5, "volume": 5},
            {"time": 100, "open": 1, "high": 2, "low": 0.5, "close": 1.5, "volume": 4},
        ]
        incoming = [
            {"time": 200, "open": 2, "high": 4, "low": 1, "close": 3.5, "volume": 9},
            {"time": 300, "open": 3.5, "high": 4, "low": 3, "close": 3.8, "volume": 6},
        ]

        with patch.dict(os.environ, {"ZONETRADING_SDK_ENABLED": "0"}):
            unchanged = normalize_candles(raw, source="mt5", timeframe="1m")
            self.assertEqual(unchanged, raw)

            merged = merge_backfill_candles(raw, incoming, source="mt5", timeframe="1m")
            self.assertEqual([b["time"] for b in merged], [100, 200, 300])
            self.assertEqual(merged[1]["close"], 3.5)

            self.assertEqual(detect_candle_gaps(merged, timeframe="1m", source="mt5"), [])


class ProviderBridgeIntegrationTests(unittest.TestCase):
    def test_mt5_provider_normalizes_candles_and_preserves_schema(self) -> None:
        fake_bridge = SimpleNamespace(
            candles=lambda code, tf, limit, f_ms, t_ms, strict: {
                "symbol": code,
                "timeframe": tf,
                "candles": [
                    {
                        "time": 1_700_000_060_000,
                        "timestamp": "2023-11-14T22:14:20+00:00",
                        "open": 1.1,
                        "high": 1.2,
                        "low": 1.0,
                        "close": 1.15,
                        "volume": 50.0,
                    },
                    {
                        "time": 1_700_000_000,
                        "timestamp": "2023-11-14T22:13:20+00:00",
                        "open": 1.0,
                        "high": 1.12,
                        "low": 0.99,
                        "close": 1.1,
                        "volume": 40.0,
                    },
                    {
                        "time": 1_700_000_060,
                        "timestamp": "2023-11-14T22:14:20+00:00",
                        "open": 1.1,
                        "high": 1.25,
                        "low": 1.0,
                        "close": 1.2,
                        "volume": 65.0,
                    },
                ],
            }
        )
        provider = Mt5Provider(fake_bridge)  # type: ignore[arg-type]
        with patch.dict(os.environ, {"ZONETRADING_SDK_ENABLED": "1"}):
            payload = provider.get_candles(
                "EURUSD", "1m", limit=10, from_ms=None, to_ms=None, strict=False
            )
        self.assertEqual(payload["symbol"], "EURUSD")
        self.assertEqual(payload["timeframe"], "1m")
        self.assertEqual([c["time"] for c in payload["candles"]], [1_700_000_000, 1_700_000_060])
        self.assertEqual(payload["candles"][1]["close"], 1.2)

    def test_vn_provider_preserves_schema_with_normalization_enabled_and_disabled(self) -> None:
        vn_payload = {
            "t": [1_700_000_060, 1_700_000_000],
            "o": [25.5, 25.0],
            "h": [26.2, 26.0],
            "l": [25.1, 24.8],
            "c": [26.0, 25.5],
            "v": [1200, 1000],
        }
        vn = VnStockProvider(
            urlopen=lambda _req, _timeout: _FakeHttpResponse(vn_payload),
            clock=lambda: 1_700_000_500.0,
        )
        vn._kinds["VCB"] = "stock"

        for enabled in ("1", "0"):
            with patch.dict(os.environ, {"ZONETRADING_SDK_ENABLED": enabled}):
                v_out = vn.get_candles(
                    "VCB", "1m", limit=10, from_ms=None, to_ms=None, strict=False
                )
                self.assertEqual(set(v_out.keys()), {"symbol", "timeframe", "candles"})
                self.assertEqual(len(v_out["candles"]), 2)
                if enabled == "1":
                    self.assertEqual(
                        [c["time"] for c in v_out["candles"]],
                        [1_700_000_000, 1_700_000_060],
                    )


if __name__ == "__main__":
    unittest.main()
