"""Unit tests for SourceTickPoller (app.py snapshot_market_ticks test defers to 9g)."""

from __future__ import annotations

import asyncio
import threading
import unittest
from unittest.mock import patch

from zonetrading_core.market.market_poll import SourceTickPoller


class MarketPollTests(unittest.IsolatedAsyncioTestCase):
    async def test_slow_terminal_does_not_block_other_source_or_queue_on_churn(self):
        release = threading.Event()
        entered = threading.Event()
        calls = []

        def snapshot(symbols):
            calls.append(symbols)
            if "slow:A" in symbols:
                entered.set()
                release.wait(3)
            return {symbol: {"symbol": symbol} for symbol in symbols}

        poller = SourceTickPoller(lambda s: s.split(":")[0], snapshot, "test")
        active = {"slow:A", "fast:B"}
        try:
            self.assertEqual(poller.poll(active, active), {})
            await asyncio.wait_for(asyncio.to_thread(entered.wait), 1)
            await asyncio.wait_for(poller.reads["fast"].task, 1)
            self.assertEqual(poller.poll(active, set()), {"fast:B": {"symbol": "fast:B"}})
            for _ in range(100):
                poller.poll({"slow:C", "fast:B"}, {"slow:C"})
            self.assertEqual(sum("slow:A" in call for call in calls), 1)
            self.assertEqual(sum("slow:C" in call for call in calls), 0)
            release.set()
            await poller.reads["slow"].task
            result = poller.poll({"slow:C", "fast:B"}, set())
            self.assertNotIn("slow:A", result)
            self.assertEqual(len(poller.reads), 2)
            poller.poll(set(), set())
            self.assertEqual(poller.reads, {})
        finally:
            release.set()
            await poller.close()

    async def test_error_backoff_is_per_source_and_survives_non_due_passes(self):
        def snapshot(symbols):
            if "bad:A" in symbols:
                raise RuntimeError("offline")
            return {symbol: {"symbol": symbol} for symbol in symbols}

        poller = SourceTickPoller(lambda s: s.split(":")[0], snapshot, "test")
        active = {"bad:A", "ok:B"}
        try:
            with patch("zonetrading_core.market.market_poll.monotonic", return_value=100):
                poller.poll(active, active)
                await asyncio.gather(
                    *(state.task for state in poller.reads.values()),
                    return_exceptions=True,
                )
                self.assertIn("ok:B", poller.poll(active, set()))
                # SourceTickPoller caps tick-poll retry cooldown at 2.0 s.
                self.assertEqual(poller.reads["bad"].retry_at, 102.0)
                poller.poll(active, active)
                self.assertIsNone(poller.reads["bad"].task)
                self.assertIsNotNone(poller.reads["ok"].task)
            with patch("zonetrading_core.market.market_poll.monotonic", return_value=103):
                poller.poll(active, {"bad:A"})
                self.assertIsNotNone(poller.reads["bad"].task)
        finally:
            await poller.close()
