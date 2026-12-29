"""Unit tests for tick/trade footprint aggregation (app.py route tests defer to 9g)."""

from __future__ import annotations

import unittest

from zonetrading_core.market.flow.footprint import aggregate_footprint


def tick(ms, bid=10, ask=10.2, last=0, volume=0, flags=2, volume_real=0):
    return {
        "time_msc": ms,
        "bid": bid,
        "ask": ask,
        "last": last,
        "volume": volume,
        "flags": flags,
        "volume_real": volume_real,
    }


class FootprintTests(unittest.TestCase):
    def test_quotes_are_tick_counts_with_warmup_and_exact_cutoff(self):
        result = aggregate_footprint(
            [
                tick(900),
                tick(1000, 10.1, 10.3),
                tick(1100),
                tick(1200),
                tick(2000, 99, 100),
            ],
            0.1,
            1000,
            2000,
        )
        self.assertEqual(result["source"], "quote-ticks")
        self.assertEqual(result["count"], 3)
        self.assertEqual(
            result["rows"],
            [
                {"price": 10, "sell": 2, "buy": 0, "neutral": 0},
                {"price": 10.1, "sell": 0, "buy": 1, "neutral": 0},
            ],
        )

    def test_true_trades_use_real_volume_and_do_not_count_retained_last_values(self):
        result = aggregate_footprint(
            [
                tick(1000, last=10.2, volume=1, flags=32, volume_real=1.5),
                tick(1100, last=10, volume=2, flags=64),
                tick(1200, last=10, volume=2, flags=2),
                tick(1300, last=10.1, volume=1, flags=96),
            ],
            0.1,
            1000,
            2000,
        )
        self.assertEqual(result["source"], "trades")
        self.assertEqual(result["count"], 3)
        self.assertEqual(sum(row["buy"] for row in result["rows"]), 1.5)
        self.assertEqual(sum(row["sell"] for row in result["rows"]), 2)
        self.assertEqual(sum(row["neutral"] for row in result["rows"]), 1)

    def test_unclassified_ticks_are_neutral_and_nonfinite_quotes_are_ignored(self):
        result = aggregate_footprint(
            [
                tick(1000),
                tick(1100, float("nan")),
                tick(1200, 0),
                tick(1300, 10.1, 10.3),
            ],
            0.1,
            1000,
            2000,
        )
        self.assertEqual(sum(row["neutral"] for row in result["rows"]), 1)
        self.assertEqual(sum(row["buy"] for row in result["rows"]), 1)
        self.assertEqual(result["count"], 2)
        self.assertEqual(aggregate_footprint([], 0.01, 1000, 2000)["source"], "empty")

    def test_trade_tick_rule_in_spread_and_grouping_preserve_totals(self):
        rows = [
            tick(900, last=10.11, volume=1, flags=8),
            tick(1000, last=10.12, volume=1, flags=8),
            tick(1100, last=10.13, volume=1, flags=8),
            tick(1200, last=10.11, volume=1, flags=8),
        ]
        result = aggregate_footprint(rows, 1, 1000, 2000)
        self.assertEqual(result["rows"], [{"price": 10, "sell": 1, "buy": 2, "neutral": 0}])


if __name__ == "__main__":
    unittest.main()
