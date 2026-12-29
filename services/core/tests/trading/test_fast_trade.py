"""Unit tests for zonetrading_core.trading.live.fast_trade."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from zonetrading_core.trading.live import fast_trade


class FastTradeBridgeTests(unittest.TestCase):
    def test_source_points_to_ea_file(self) -> None:
        self.assertTrue(fast_trade.SOURCE.is_file(), f"Missing {fast_trade.SOURCE}")
        self.assertEqual(fast_trade.SOURCE.name, "ZoneTradingFast.mq5")

    def test_source_path_uses_bundle_dir_when_frozen(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            bundle = Path(tmp)
            ea = bundle / "ea" / "ZoneTradingFast.mq5"
            ea.parent.mkdir(parents=True, exist_ok=True)
            ea.write_text("// stub\n", encoding="utf-8")
            with (
                patch("zonetrading_core.desktop.environment.is_frozen", return_value=True),
                patch("zonetrading_core.desktop.environment.bundle_dir", return_value=bundle),
            ):
                self.assertEqual(fast_trade.source_path(), ea)

    def test_beating_checks_version_and_trade_flag(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            beat = fast_trade.folder(root) / "heartbeat.txt"
            beat.parent.mkdir(parents=True, exist_ok=True)

            beat.write_text("version=2\ntrade=0\n", encoding="ascii")
            self.assertEqual(fast_trade.beating(root), 0)
            self.assertFalse(fast_trade.alive(root, 2))

            beat.write_text("version=2\ntrade=1\n", encoding="ascii")
            self.assertEqual(fast_trade.beating(root), 2)
            self.assertTrue(fast_trade.alive(root, 2))
            self.assertFalse(fast_trade.alive(root, 3))

    def test_request_line_and_parse_results(self) -> None:
        line = fast_trade.request_line(
            {"action": 1, "symbol": "XAUUSD", "volume": 0.1, "comment": "a|b\nc"}
        )
        self.assertTrue(line.startswith("send|"))
        self.assertNotIn("\n", line)
        self.assertIn("comment=a b c", line)

        parsed = fast_trade.parse_results(
            ["#0=10009|order=42|deal=99|volume=0.1|price=2500.5|comment=ok"]
        )
        self.assertEqual(len(parsed), 1)
        self.assertEqual(parsed[0].retcode, 10009)
        self.assertEqual(parsed[0].order, 42)
        self.assertEqual(parsed[0].deal, 99)


if __name__ == "__main__":
    unittest.main()
