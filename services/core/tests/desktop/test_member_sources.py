"""Tests for user-managed built-in data sources (VN Stocks) in Member Connector."""

from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace

from zonetrading_core.desktop.member import Member, SourceCore


class _FakeController:
    def __init__(self, state: str = "stopped") -> None:
        self.url = "http://127.0.0.1:3030"
        self.status = SimpleNamespace(state=SimpleNamespace(value=state))


class _FakeMt5:
    def instances(self):
        return []

    def subscribe(self, _cb):
        pass


class MemberDataSourcesTests(unittest.IsolatedAsyncioTestCase):
    async def test_source_core_routes_reads_strips_prefix_and_blocks_trades(self):
        calls: list[tuple[str, str, bytes]] = []

        class _FakeMember:
            def ask_core(self, method: str, target: str, body: bytes) -> tuple[int, bytes]:
                calls.append((method, target, body))
                return 200, b'[{"id":"vn-stock:FPT","code":"FPT","source":"vn-stock"}]'

        core = SourceCore(_FakeMember(), "vn-stock", "VN Stocks")  # type: ignore[arg-type]

        status, body = await core.ask("GET", "market/symbols", [], b"")
        self.assertEqual(status, 200)
        self.assertEqual(calls[-1][1], "/api/market/symbols?source=vn-stock")
        self.assertEqual(json.loads(body)[0]["id"], "FPT")

        status, _ = await core.ask("GET", "market/candles/FPT", [("timeframe", "1d")], b"")
        self.assertEqual(status, 200)
        self.assertEqual(calls[-1][1], "/api/market/candles/vn-stock:FPT?timeframe=1d")

        status, state_body = await core.ask("GET", "mt5/state", [], b"")
        self.assertEqual(status, 200)
        self.assertFalse(json.loads(state_body)["account"]["tradingAllowed"])

        status, _ = await core.ask("POST", "mt5/trade", [], b"{}")
        self.assertEqual(status, 501)

    def test_member_lists_vn_stock_off_by_default_and_toggles_cleanly(self):
        with tempfile.TemporaryDirectory() as tmp:
            member = Member(Path(tmp), _FakeController(), _FakeMt5(), "https://host.example")
            info = member.to_json()
            self.assertEqual(len(info["sources"]), 1)
            self.assertEqual(info["sources"][0]["id"], "source:vn-stock")
            self.assertFalse(info["sources"][0]["on"])
            self.assertEqual(info["sources"][0]["state"], "off")

            member.share("source:vn-stock", True)
            info_on = member.to_json()
            self.assertTrue(info_on["sources"][0]["on"])

            member.share("source:vn-stock", False)
            info_off = member.to_json()
            self.assertFalse(info_off["sources"][0]["on"])
            self.assertFalse(info_off["sources"][0]["autoStart"])

            # Enabling autoStart makes the source turn on automatically on next Connector launch.
            member.set_source_autostart("source:vn-stock", True)
            restarted = Member(Path(tmp), _FakeController(), _FakeMt5(), "https://host.example")
            self.assertTrue(restarted.to_json()["sources"][0]["autoStart"])
            self.assertTrue(restarted.to_json()["sources"][0]["on"])

            # Disabling autoStart keeps it off on next Connector launch.
            restarted.set_source_autostart("source:vn-stock", False)
            restarted2 = Member(Path(tmp), _FakeController(), _FakeMt5(), "https://host.example")
            self.assertFalse(restarted2.to_json()["sources"][0]["autoStart"])
            self.assertFalse(restarted2.to_json()["sources"][0]["on"])
