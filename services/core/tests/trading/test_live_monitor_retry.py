"""LiveTrading watch-targets monitor retry tests (ported from BE/test_monitor_retry.py)."""

from __future__ import annotations

import asyncio
import os
import unittest
from unittest.mock import Mock, patch

from fastapi import HTTPException

from zonetrading_core.trading.live.live_trading import LiveTrading


class LiveMonitorRetryTests(unittest.TestCase):
    def _monitor(self, *, pending: bool, enabled: bool = True):
        trading = object.__new__(LiveTrading)
        trading.targets = {"fake": []} if pending else {}
        trading.pending_targets, trading.break_even_triggers = {}, {}
        trading.check_targets = Mock(side_effect=HTTPException(503, "fake offline"))
        delays = []

        async def wait(awaitable, timeout):
            awaitable.close()
            delays.append(timeout)
            if len(delays) == 4:
                raise asyncio.CancelledError()
            raise TimeoutError()

        async def run():
            with self.assertRaises(asyncio.CancelledError):
                await trading.watch_targets()

        with (
            patch.dict(os.environ, {"ZONETRADING_DEFAULT_MT5_ENABLED": str(enabled).lower()}),
            patch("zonetrading_core.trading.live.live_trading.asyncio.wait_for", wait),
            patch("zonetrading_core.market.monitor_retry.logger") as logger,
        ):
            asyncio.run(run())
        return trading, delays, logger

    def test_watch_loop_waits_instead_of_spinning_or_repeating_tracebacks(self):
        trading, delays, logger = self._monitor(pending=True)
        self.assertEqual(delays, [5, 10, 30, 60])
        self.assertEqual(trading.check_targets.call_count, 4)
        logger.warning.assert_called_once()
        logger.exception.assert_not_called()

    def test_idle_and_unconfigured_monitor_never_touches_a_terminal(self):
        for pending, enabled in ((False, True), (True, False)):
            trading, _, _ = self._monitor(pending=pending, enabled=enabled)
            trading.check_targets.assert_not_called()


if __name__ == "__main__":
    unittest.main()
