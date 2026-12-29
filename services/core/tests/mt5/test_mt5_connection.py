"""Unit tests for BackgroundConnection and default MT5 connection toggles."""

from __future__ import annotations

import os
import threading
import unittest
from types import SimpleNamespace
from unittest.mock import patch

from zonetrading_core.market.data.mt5_provider import Mt5Provider
from zonetrading_core.mt5.connection import (
    DEFAULT_ENABLED_ENV,
    DESKTOP_ENV,
    BackgroundConnection,
    default_enabled,
)


class DefaultConnectionTests(unittest.TestCase):
    def test_unconfigured_default_reports_disabled_without_touching_terminal(self) -> None:
        with patch.dict(os.environ, {DEFAULT_ENABLED_ENV: "false", DESKTOP_ENV: "1"}):
            self.assertFalse(default_enabled())
            self.assertFalse(Mt5Provider(SimpleNamespace()).available())

    def test_background_connection_runs_slow_initialize_without_blocking_callers(self) -> None:
        entered, release, finished = (threading.Event() for _ in range(3))
        threads: list[int] = []
        calls = 0

        def initialize() -> None:
            nonlocal calls
            calls += 1
            threads.append(threading.get_ident())
            entered.set()
            release.wait(3)
            raise RuntimeError("fake timeout")

        connector = BackgroundConnection()
        original_run = connector._run

        def run(action):
            try:
                original_run(action)
            finally:
                finished.set()

        with patch.object(connector, "_run", run):
            try:
                connector.request(initialize)
                self.assertTrue(entered.wait(2))
                for _ in range(5):
                    connector.request(initialize)
                self.assertEqual(calls, 1)
                self.assertNotEqual(threads, [threading.get_ident()])
            finally:
                release.set()
                self.assertTrue(finished.wait(3))
            # After failure, cooldown prevents hammering the terminal.
            connector.request(initialize)
            self.assertEqual(calls, 1)


if __name__ == "__main__":
    unittest.main()
