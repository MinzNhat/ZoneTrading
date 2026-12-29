"""Unit tests for sub-minute candle aggregation (app.py route/cache tests defer to 9g)."""

from __future__ import annotations

import unittest

from zonetrading_core.market.flow.second_candles import aggregate_tick_candles


def tick(ms, bid):
    return {"time_msc": ms, "bid": bid}


class SecondCandlesTests(unittest.TestCase):
    def test_aggregates_real_ticks_at_exact_boundaries_without_filling_gaps(self):
        result = aggregate_tick_candles(
            [
                tick(1000, 10),
                tick(1000, 12),
                tick(29999, 9),
                tick(30000, 11),
                tick(60000, 0),
                tick(60001, float("nan")),
                tick(90000, 13),
                tick(120000, 99),
            ],
            30,
            0,
            120000,
        )
        self.assertEqual(
            result,
            [
                {"time": 0, "open": 10, "high": 12, "low": 9, "close": 9, "volume": 3},
                {"time": 30, "open": 11, "high": 11, "low": 11, "close": 11, "volume": 1},
                {"time": 90, "open": 13, "high": 13, "low": 13, "close": 13, "volume": 1},
            ],
        )

    def test_all_second_intervals_align_to_epoch(self):
        for seconds in (1, 5, 15, 30):
            bars = aggregate_tick_candles([tick(65001, 10), tick(65999, 11)], seconds, 65000, 66000)
            self.assertEqual(bars[0]["time"], 65 // seconds * seconds)
            self.assertEqual(bars[0]["close"], 11)
        self.assertEqual(aggregate_tick_candles([], 30, 0, 60000), [])


if __name__ == "__main__":
    unittest.main()
