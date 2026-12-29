"""Static security and protocol checks for services/connector/ea/ZoneTradingFast.mq5."""

from __future__ import annotations

import re
import unittest
from pathlib import Path


class FastTradeEaSourceTests(unittest.TestCase):
    def test_mq5_source_declares_version_and_never_trades_on_init(self) -> None:
        ea_path = Path(__file__).resolve().parents[1] / "ea" / "ZoneTradingFast.mq5"
        self.assertTrue(ea_path.is_file(), f"Missing {ea_path}")
        source = ea_path.read_text(encoding="utf-8")
        self.assertIn("#define FAST_VERSION  2", source)
        self.assertIn("TERMINAL_TRADE_ALLOWED", source)

        on_init = re.search(r"int\s+OnInit\s*\(\s*\)\s*\{(.*?)\}", source, re.DOTALL)
        self.assertIsNotNone(on_init)
        assert on_init is not None
        body = on_init.group(1)
        self.assertNotIn("OrderSend", body)
        self.assertNotIn("OrderSendAsync", body)


if __name__ == "__main__":
    unittest.main()
