"""Unit tests for chart_assistant_analysis prompt guide and screening."""

from __future__ import annotations

import unittest

from zonetrading_core.assistant.chart_assistant_analysis import (
    ANALYSIS_GUIDE,
    candle_index,
)


class ChartAssistantAnalysisTests(unittest.TestCase):
    def test_analysis_guide_and_candle_index(self) -> None:
        self.assertTrue(ANALYSIS_GUIDE)
        idx = candle_index([{"time": 1000, "open": 10.0, "high": 12.0, "low": 9.0, "close": 11.0}])
        self.assertIn(1000, idx["times"])
        self.assertEqual(idx["high"], 12.0)
        self.assertEqual(idx["low"], 9.0)


if __name__ == "__main__":
    unittest.main()
