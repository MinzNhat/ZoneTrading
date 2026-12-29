"""Unit tests for chart_assistant_pine guide loading and intent matching."""

from __future__ import annotations

import unittest

from zonetrading_core.assistant.chart_assistant_pine import (
    PINE_GUIDE_COMPACT,
    PINE_GUIDE_TEXT,
    pine_guide,
    wants_pine,
)


class ChartAssistantPineTests(unittest.TestCase):
    def test_pine_guide_loads_from_package_data(self) -> None:
        self.assertTrue(PINE_GUIDE_TEXT)
        self.assertTrue(PINE_GUIDE_COMPACT)
        pine_msg = [{"role": "user", "content": "Write a Pine v6 indicator for EMA cross"}]
        plain_msg = [{"role": "user", "content": "What is the current trend on XAUUSD?"}]
        self.assertTrue(wants_pine({}, pine_msg))
        self.assertFalse(wants_pine({}, plain_msg))
        self.assertIn(PINE_GUIDE_TEXT, pine_guide({}, pine_msg))
        self.assertEqual(pine_guide({}, plain_msg), "")


if __name__ == "__main__":
    unittest.main()
