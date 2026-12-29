"""Unit tests for symbol mapping rules, storage, auto-suggest, and price difference.

Note: MappingRouteTests / DataSourceTests (which use CopyCase/FakeBroker/mt5_instances)
defer to Phase 9d/9e.
"""

from __future__ import annotations

import os
import tempfile
import unittest
from unittest.mock import patch

from fastapi import HTTPException

from zonetrading_core.market import symbol_mapping


class RuleTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        env = patch.dict(os.environ, {"OPENCHARTS_USERS_DB": os.path.join(directory.name, "u.db")})
        env.start()
        self.addCleanup(env.stop)

    def test_precedence_user_pair_then_instance_then_affix(self):
        instance = {"pairs": {"XAUUSD": "GOLD"}, "prefix": "", "suffix": "m"}
        user = {"pairs": {"btcusd": "BTCUSD.x"}, "prefix": "", "suffix": ""}
        apply = symbol_mapping.apply_rules
        self.assertEqual(apply("BTCUSD", instance, user), ("BTCUSD.x", "user-pair"))
        self.assertEqual(apply("xauusd", instance, user), ("GOLD", "pair"))
        self.assertEqual(apply("EURUSD", instance, user), ("EURUSDm", "affix"))
        self.assertEqual(
            apply("EURUSD", instance, {"pairs": {}, "prefix": "#", "suffix": ""}),
            ("#EURUSD", "user-affix"),
        )
        self.assertEqual(apply("EURUSD", symbol_mapping.empty_rules()), ("EURUSD", "identity"))

    def test_storage_is_per_instance_and_user(self):
        symbol_mapping.save_rules("ex", {"suffix": "m"})
        symbol_mapping.save_rules("ex", {"pairs": {"US30": "DJ30m"}}, "user-1")
        self.assertEqual(symbol_mapping.load_rules("ex")["suffix"], "m")
        self.assertEqual(symbol_mapping.load_rules("ex", "user-1")["pairs"], {"US30": "DJ30m"})
        self.assertEqual(symbol_mapping.load_rules("ex", "user-2"), symbol_mapping.empty_rules())
        with self.assertRaises(HTTPException) as error:
            symbol_mapping.save_rules("ex", {"pairs": {"A": "B", "a": "C"}})
        self.assertEqual(error.exception.detail["code"], "invalid_symbol_mapping")
        with self.assertRaises(HTTPException):
            symbol_mapping.save_rules("ex", {"suffix": "bad suffix with spaces"})

    def test_suggest_is_case_insensitive_and_never_picks_ambiguous(self):
        names = ["BTCUSDm", "ETHUSD.pro", "ETHUSDc", "EURUSD", "XAUUSD.r", "USDJPYfoo"]
        self.assertEqual(symbol_mapping.suggest("btcusd", names)["status"], "unique")
        self.assertEqual(symbol_mapping.suggest("btcusd", names)["symbol"], "BTCUSDm")
        ambiguous = symbol_mapping.suggest("ETHUSD", names)
        self.assertEqual(ambiguous["status"], "ambiguous")
        self.assertIsNone(ambiguous["symbol"])
        self.assertEqual(len(ambiguous["candidates"]), 2)
        self.assertEqual(symbol_mapping.suggest("eurusd", names)["status"], "exact")
        self.assertEqual(symbol_mapping.suggest("USDJPY", names)["status"], "none")

    def test_suggest_accepts_separated_broker_affixes(self):
        names = ["XAUUSD.prop", "XAUUSDT", "fx.EURUSD", "GBPUSD-ecn2"]
        gold = symbol_mapping.suggest("XAUUSD", names)
        self.assertEqual(gold["status"], "unique")
        self.assertEqual(gold["symbol"], "XAUUSD.prop")
        self.assertEqual(gold["candidates"][0]["suffix"], ".prop")
        self.assertEqual(symbol_mapping.suggest("EURUSD", names)["symbol"], "fx.EURUSD")
        self.assertEqual(symbol_mapping.suggest("GBPUSD", names)["symbol"], "GBPUSD-ecn2")

    def test_price_difference(self):
        result = symbol_mapping.price_difference(
            {"bid": 100.0, "ask": 100.2}, {"bid": 100.5, "ask": 100.9}
        )
        self.assertAlmostEqual(result["offset"], 0.6)
        self.assertAlmostEqual(result["spreadDifference"], 0.2)
        self.assertTrue(result["warning"])
        self.assertFalse(symbol_mapping.price_difference(None, {"bid": 1, "ask": 1})["available"])


if __name__ == "__main__":
    unittest.main()
