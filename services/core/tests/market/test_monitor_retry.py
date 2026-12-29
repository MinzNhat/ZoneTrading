"""Unit tests for MonitorRetry backoff (LiveTrading watch loop tests defer to 9d)."""

from __future__ import annotations

import unittest
from unittest.mock import patch

from fastapi import HTTPException

from zonetrading_core.market.monitor_retry import MonitorRetry


class MonitorRetryTests(unittest.TestCase):
    def test_backoff_and_transition_logging(self):
        retry = MonitorRetry()
        error = HTTPException(503, {"code": "not_configured"})
        with patch("zonetrading_core.market.monitor_retry.logger") as logger:
            self.assertEqual([retry.fail(error) for _ in range(6)], [5, 10, 30, 60, 60, 60])
            logger.warning.assert_called_once()
            logger.exception.assert_not_called()
            retry.success()
            self.assertEqual(retry.fail(error), 5)
            self.assertEqual(logger.warning.call_count, 2)


if __name__ == "__main__":
    unittest.main()
