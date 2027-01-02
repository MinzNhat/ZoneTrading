"""Unit and security tests for zonetrading-connector (config, rules, mocked agent)."""

from __future__ import annotations

import json
import logging
import unittest
from typing import Any
from unittest.mock import patch

from zonetrading_connector import rules
from zonetrading_connector.agent import Agent, PairingError, pair, tls_for
from zonetrading_connector.config import CodeError, clean_server, split_code


class ConfigTests(unittest.TestCase):
    def test_clean_server_allows_https_and_local_http_only(self) -> None:
        self.assertEqual(clean_server("chart.example.com"), "https://chart.example.com")
        self.assertEqual(clean_server("https://chart.example.com/"), "https://chart.example.com")
        self.assertEqual(clean_server("http://127.0.0.1:3000"), "http://127.0.0.1:3000")
        self.assertEqual(clean_server("http://localhost:3000"), "http://localhost:3000")
        self.assertEqual(clean_server("http://192.168.1.10:3000"), "http://192.168.1.10:3000")

        with self.assertRaises(CodeError):
            clean_server("http://chart.example.com")
        with self.assertRaises(CodeError):
            clean_server("file:///etc/passwd")
        with self.assertRaises(CodeError):
            clean_server("https://user:pass@chart.example.com")

    def test_split_code(self) -> None:
        server, code = split_code("https://chart.example.com/#ABCD-1234")
        self.assertEqual(server, "https://chart.example.com")
        self.assertEqual(code, "ABCD-1234")
        with self.assertRaises(CodeError):
            split_code("https://chart.example.com/#bad")

    def test_tls_context_enables_verification(self) -> None:
        ctx = tls_for("https://chart.example.com")
        self.assertIsNotNone(ctx)
        assert ctx is not None
        self.assertTrue(ctx.check_hostname)
        self.assertNotEqual(ctx.verify_mode, 0)
        self.assertIsNone(tls_for("http://127.0.0.1:3000"))


class _FakeCore:
    def __init__(self) -> None:
        self.calls: list[tuple[str, str]] = []

    async def ask(self, method: str, path: str, _query: Any, _body: bytes) -> tuple[int, bytes]:
        self.calls.append((method, path))
        if path == "mt5/state":
            return 200, json.dumps({"account": {"login": 1, "server": "Demo"}}).encode()
        return 200, b'{"ok":true}'


class _FakeSocket:
    def __init__(self) -> None:
        self.sent: list[Any] = []

    async def send(self, payload: Any) -> None:
        self.sent.append(payload)


class AgentTests(unittest.IsolatedAsyncioTestCase):
    async def test_allowed_path_is_forwarded_and_forbidden_path_rejected(self) -> None:
        core = _FakeCore()
        sock = _FakeSocket()
        agent = Agent("https://chart.example.com", "secret-token-xyz", core, lambda *_: None)

        # Allowed path
        await agent._answer(
            sock,
            json.dumps({"id": 1, "method": "GET", "path": "mt5/state", "query": []}),
        )
        self.assertEqual(len(sock.sent), 1)
        req_id, status, body = rules.unpack_answer(sock.sent[0])
        self.assertEqual((req_id, status), (1, 200))
        self.assertIn(b'"login": 1', body)

        # Forbidden path (admin/auth/etc.) must be rejected with 403 and never touch core
        await agent._answer(
            sock,
            json.dumps({"id": 2, "method": "POST", "path": "auth/login", "query": []}),
        )
        self.assertEqual(len(sock.sent), 2)
        req_id2, status2, body2 = rules.unpack_answer(sock.sent[1])
        self.assertEqual((req_id2, status2), (2, 403))
        self.assertIn(b"not_relayed", body2)
        self.assertEqual(core.calls, [("GET", "mt5/state")])

    async def test_slow_tick_history_never_holds_prices_or_reads_back(self) -> None:
        import asyncio

        release = asyncio.Event()

        class _SlowFootprints:
            async def ask(self, _method: str, path: str, *_rest: Any) -> tuple[int, bytes]:
                if path.startswith("mt5/footprint/"):
                    await release.wait()
                return 200, b'{"ok":true}'

        agent = Agent("https://chart.example.com", "tok", _SlowFootprints(), lambda *_: None)
        stuck = [
            asyncio.create_task(agent._ask("GET", f"mt5/footprint/XAUUSD{n}", [], b""))
            for n in range(8)
        ]
        await asyncio.sleep(0)
        # Prices pushed to the apps and ordinary chart reads still answer at once.
        price = await asyncio.wait_for(
            agent._ask("GET", "market/tick/XAUUSD", [], b"", push=True), 1
        )
        candles = await asyncio.wait_for(agent._ask("GET", "market/candles/XAUUSD", [], b""), 1)
        self.assertEqual((price[0], candles[0]), (200, 200))
        release.set()
        await asyncio.gather(*stuck)

    async def test_a_lists_prices_are_pushed_more_slowly_than_a_charts(self) -> None:
        import asyncio

        from zonetrading_connector import agent as agent_module

        class _Moving:
            def __init__(self) -> None:
                self.seen = 0

            async def ask(self, _method: str, path: str, *_rest: Any) -> tuple[int, bytes]:
                self.seen += 1
                return 200, json.dumps({"path": path, "n": self.seen}).encode()

        agent = Agent("https://chart.example.com", "tok", _Moving(), lambda *_: None)
        sock = _FakeSocket()
        watch = {"watch": {"ticks": ["XAUUSD"], "slow": ["XAUUSD", "EURUSD"], "state": False}}
        with (
            patch.object(agent_module, "PUSH_SECONDS", 0.01),
            patch.object(agent_module, "SLOW_SECONDS", 0.1),
        ):
            agent._watched(sock, json.dumps(watch))
            # A symbol a chart follows is not also a slow one.
            self.assertEqual(agent._watch["slow"], ["EURUSD"])
            await asyncio.sleep(0.5)
            agent._stop_pushing()
        pushed = [json.loads(one)["symbol"] for one in sock.sent if '"tick"' in one]
        fast, slow = pushed.count("XAUUSD"), pushed.count("EURUSD")
        self.assertGreaterEqual(slow, 1)
        self.assertGreater(fast, slow * 3)

    async def test_oversized_answer_returns_413(self) -> None:
        class _HugeCore:
            async def ask(self, *_args: Any) -> tuple[int, bytes]:
                return 200, b"x" * (rules.MAX_ANSWER + 10)

        sock = _FakeSocket()
        agent = Agent("https://chart.example.com", "secret-token-xyz", _HugeCore(), lambda *_: None)
        await agent._answer(
            sock,
            json.dumps({"id": 3, "method": "GET", "path": "mt5/state", "query": []}),
        )
        req_id, status, body = rules.unpack_answer(sock.sent[0])
        self.assertEqual((req_id, status), (3, 413))
        self.assertIn(b"answer_too_large", body)

    async def test_token_never_logged_on_failure(self) -> None:
        token = "super-secret-connector-token-999"

        class _BoomCore:
            async def ask(self, *_args: Any) -> tuple[int, bytes]:
                raise RuntimeError("boom")

        sock = _FakeSocket()
        agent = Agent("https://chart.example.com", token, _BoomCore(), lambda *_: None)
        with self.assertLogs("connector", level=logging.WARNING) as captured:
            await agent._answer(
                sock,
                json.dumps({"id": 4, "method": "GET", "path": "mt5/state", "query": []}),
            )
        joined = "\n".join(captured.output)
        self.assertNotIn(token, joined)

    def test_pair_maps_network_error_to_pairing_error(self) -> None:
        with (
            patch("zonetrading_connector.agent.open_url", side_effect=OSError("down")),
            self.assertRaises(PairingError) as ctx,
        ):
            pair("https://chart.example.com", "ABCD-1234", "MyPC")
        self.assertEqual(ctx.exception.code, "server_unreachable")

    def test_agent_and_pair_reject_insecure_or_non_http_server(self) -> None:
        with self.assertRaises(CodeError):
            Agent("http://chart.example.com", "tok", _FakeCore(), lambda *_: None)
        with self.assertRaises(CodeError):
            Agent("file:///etc/passwd", "tok", _FakeCore(), lambda *_: None)
        with self.assertRaises(PairingError) as ctx:
            pair("http://chart.example.com", "ABCD-1234", "MyPC")
        self.assertEqual(ctx.exception.code, "server_not_secure")
        with self.assertRaises(PairingError) as ctx2:
            pair("file:///etc/passwd", "ABCD-1234", "MyPC")
        self.assertEqual(ctx2.exception.code, "code_unreadable")


if __name__ == "__main__":
    unittest.main()
