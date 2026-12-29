"""Per-terminal MT5 lock isolation tests (ported from BE/test_mt5_ohlc_isolation.py)."""

from __future__ import annotations

import json
import subprocess
import sys
import threading
import time
import unittest

from zonetrading_core.market.data.vn_provider import VnStockProvider
from zonetrading_core.mt5 import instances as mt5_instances


class _FakeHttpResponse:
    def __init__(self, payload: object, headers: dict[str, str] | None = None) -> None:
        self._body = json.dumps(payload).encode("utf-8")
        self.headers = headers or {}

    def read(self) -> bytes:
        return self._body

    def __enter__(self) -> _FakeHttpResponse:
        return self

    def __exit__(self, *_args: object) -> None:
        return None


class _FakeHandle:
    def __init__(self, instance_id: str, *, role: str = "both", connected: bool = True) -> None:
        self.id = instance_id
        self.role = role
        self.connected = connected
        self.calls: list[tuple[str, dict | None]] = []

    def descriptor(self) -> dict[str, object]:
        return {
            "id": self.id,
            "name": f"Terminal {self.id}",
            "role": self.role,
            "status": "connected" if self.connected else "offline",
            "connected": self.connected,
            "account": None,
        }

    def call(
        self,
        method: str,
        params: dict | None = None,
        timeout: float | None = None,
    ) -> object:
        self.calls.append((method, params))
        if method == "tick":
            return {"symbol": (params or {}).get("symbol", "XAUUSD"), "bid": 2500.0, "ask": 2500.2}
        if method == "mt5":
            return {"login": 12345, "server": "Demo-Server", "balance": 10000.0}
        if method == "candles":
            return {
                "symbol": (params or {}).get("symbol", "XAUUSD"),
                "timeframe": (params or {}).get("label", "1m"),
                "candles": [
                    {
                        "time": 1_700_000_060,
                        "timestamp": "2023-11-14T22:14:20+00:00",
                        "open": 2500.0,
                        "high": 2501.0,
                        "low": 2499.0,
                        "close": 2500.5,
                        "volume": 10.0,
                    }
                ],
            }
        return []


class Mt5LockIsolationTests(unittest.TestCase):
    def tearDown(self) -> None:
        for instance_id in ("terma", "termb", "a", "b"):
            mt5_instances.unregister_handle(instance_id)
            mt5_instances.release_terminal_lock(instance_id)

    def test_no_metatrader5_imported_at_module_import(self) -> None:
        code = (
            "import sys; "
            "import zonetrading_core.mt5; "
            "import zonetrading_core.mt5.connection; "
            "import zonetrading_core.mt5.instances; "
            "import zonetrading_core.mt5.indicators; "
            "assert 'MetaTrader5' not in sys.modules, 'MetaTrader5 was imported'"
        )
        result = subprocess.run(  # noqa: S603  fixed python -c import check
            [sys.executable, "-c", code],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_terminal_lock_registry_allocates_distinct_locks_and_releases(self) -> None:
        registry = mt5_instances.TerminalLockRegistry()
        lock_a = registry.get("a")
        lock_a_again = registry.get("a")
        lock_b = registry.get("b")

        self.assertIs(lock_a, lock_a_again)
        self.assertIsNot(lock_a, lock_b)

        registry.release("a")
        lock_a_fresh = registry.get("a")
        self.assertIsNot(lock_a, lock_a_fresh)

    def test_instance_provider_and_remote_mt5_share_own_lock_and_release_on_unregister(
        self,
    ) -> None:
        handle_a = _FakeHandle("terma")
        handle_b = _FakeHandle("termb")
        mt5_instances.register_handle(handle_a)
        mt5_instances.register_handle(handle_b)

        provider_a = mt5_instances.Mt5InstanceProvider(handle_a)
        remote_a = mt5_instances.RemoteMt5(handle_a)
        provider_b = mt5_instances.Mt5InstanceProvider(handle_b)
        remote_b = mt5_instances.RemoteMt5(handle_b)

        self.assertIs(provider_a.lock, mt5_instances.get_terminal_lock("terma"))
        self.assertIs(remote_a.lock, provider_a.lock)
        self.assertIs(provider_b.lock, mt5_instances.get_terminal_lock("termb"))
        self.assertIs(remote_b.lock, provider_b.lock)
        self.assertIsNot(provider_a.lock, provider_b.lock)

        old_lock_a = provider_a.lock
        mt5_instances.unregister_handle("terma")
        self.assertIsNot(mt5_instances.get_terminal_lock("terma"), old_lock_a)

    def test_hung_terminal_a_does_not_block_terminal_b_or_vn_stock(self) -> None:
        handle_a = _FakeHandle("a")
        handle_b = _FakeHandle("b")
        mt5_instances.register_handle(handle_a)
        mt5_instances.register_handle(handle_b)

        provider_b = mt5_instances.Mt5InstanceProvider(handle_b)
        remote_b = mt5_instances.RemoteMt5(handle_b)

        vn_payload = {
            "t": [1_700_000_000, 1_700_000_060],
            "o": [25.0, 25.5],
            "h": [26.0, 26.2],
            "l": [24.8, 25.1],
            "c": [25.5, 26.0],
            "v": [1000, 1200],
        }
        vn = VnStockProvider(
            urlopen=lambda _req, _timeout: _FakeHttpResponse(vn_payload),
            clock=lambda: 1_700_000_500.0,
        )
        vn._kinds["FPT"] = "stock"

        lock_a = mt5_instances.get_terminal_lock("a")
        acquired = threading.Event()
        hold_seconds = 0.4

        def hold_terminal_a() -> None:
            with lock_a:
                acquired.set()
                time.sleep(hold_seconds)

        holder = threading.Thread(target=hold_terminal_a, daemon=True)
        holder.start()
        self.assertTrue(acquired.wait(timeout=1.0), "Holder failed to acquire terminal A lock")

        t0 = time.monotonic()
        with mt5_instances.get_terminal_lock("b"):
            pass
        tick_b = provider_b.get_tick("EURUSD")
        acct_b = remote_b.account_info()
        vn_res = vn.get_candles("FPT", "1m", limit=10, from_ms=None, to_ms=None, strict=False)
        elapsed = time.monotonic() - t0

        self.assertEqual(tick_b["symbol"], "EURUSD")
        self.assertEqual(acct_b.login, 12345)
        self.assertEqual(len(vn_res["candles"]), 2)
        self.assertLess(
            elapsed,
            0.1,
            f"Terminal B / VN-Stock blocked behind hung terminal A ({elapsed:.3f}s)",
        )

        t_a = time.monotonic()
        with mt5_instances.get_terminal_lock("a"):
            waited_a = time.monotonic() - t_a
        self.assertGreaterEqual(waited_a, 0.15)
        holder.join(timeout=2.0)


if __name__ == "__main__":
    unittest.main()
