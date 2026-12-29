"""Unit tests for replay tick serialization and adjacency (app.py route tests defer to 9g)."""

from __future__ import annotations

import unittest

from zonetrading_core.market.flow.replay_ticks import adjacent_tick, serialize_ticks


def row(time_ms, bid=100):
    return {"time_msc": time_ms, "bid": bid, "ask": bid + 1, "last": 0, "volume": 0}


class ReplayTicksTests(unittest.TestCase):
    def test_retains_ticks_at_same_millisecond_and_excludes_end(self):
        ticks = serialize_ticks([row(1000), row(1000, 102), row(1001), row(1002)], 1000, 1002)
        self.assertEqual(
            [(t["timeMs"], t["sequence"]) for t in ticks],
            [(1000, 0), (1000, 1), (1001, 0)],
        )
        self.assertEqual(adjacent_tick(ticks, 1000, 1, 0)["bid"], 102)
        self.assertEqual(adjacent_tick(ticks, 1000, -1, 1)["bid"], 100)
        self.assertEqual(adjacent_tick(ticks, 1000, 1, None)["timeMs"], 1001)

    def test_empty_sessions_and_invalid_quotes_are_not_synthesized(self):
        self.assertEqual(serialize_ticks([row(1000, 0)], 0, 2000), [])
        self.assertIsNone(adjacent_tick([], 1000, 1, None))


if __name__ == "__main__":
    unittest.main()
