"""Server-side tests for connector rules, store, hub, and HTTP relay routes.

End-to-end pairing with the desktop connector client (``connector.agent``) moves in Phase 10.
"""

from __future__ import annotations

import asyncio
import json
import os
import tempfile
import unittest
from unittest.mock import AsyncMock, patch

from fastapi import FastAPI
from fastapi.testclient import TestClient

from zonetrading_core.accounts import user_access
from zonetrading_core.accounts.access_control import install_access_control
from zonetrading_core.accounts.user_sync import router as auth_router
from zonetrading_core.connector import routes, rules
from zonetrading_core.connector.hub import ConnectorOffline, Hub


class RulesTests(unittest.TestCase):
    def test_only_known_paths_pass(self) -> None:
        for path in ("market/symbols", "market/candles/US30.cash", "mt5/state"):
            self.assertTrue(rules.allowed("GET", path), path)
        self.assertTrue(rules.allowed("POST", "mt5/trade"))
        for method, path in (
            ("GET", "mt5/trade"),
            ("POST", "market/symbols"),
            ("GET", "auth/me"),
            ("GET", "market/candles/../../auth/me"),
            ("GET", "market/candles/binance:BTCUSDT"),
            ("GET", "market/candles/a/b"),
            ("DELETE", "mt5/state"),
            ("GET", "trading/state"),
            ("GET", "mt5/state\n"),
        ):
            self.assertFalse(rules.allowed(method, path), path)

    def test_an_answer_cannot_grow_without_limit(self) -> None:
        with patch.object(rules, "MAX_ANSWER", 1000):
            with self.assertRaises(ValueError):
                rules.unpack_answer(rules.pack_answer(1, 200, b"0" * 5000))
        self.assertEqual(rules.unpack_answer(rules.pack_answer(1, 200, b"{}")), (1, 200, b"{}"))
        for frame in (b"", b"{}\nx", b"[]\nx", b'{"id":true,"status":200}\nx'):
            with self.assertRaises(ValueError):
                rules.unpack_answer(frame)


class ConnectorRoutesAndStoreTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.prev_db = os.environ.get("OPENCHARTS_USERS_DB")
        os.environ["OPENCHARTS_USERS_DB"] = os.path.join(self.temp.name, "users.sqlite3")
        user_access.invalidate_cache()

        self.owner = user_access.create_user("owner@example.com", "owner-pass-123")
        self.member = user_access.create_user("member@example.com", "member-pass-123")

        app = FastAPI()
        app.include_router(auth_router)
        app.include_router(routes.router)
        install_access_control(app)
        self.client = TestClient(app)

        self.owner_headers = self._login("owner@example.com", "owner-pass-123")
        self.member_headers = self._login("member@example.com", "member-pass-123")

    def tearDown(self) -> None:
        self.client.close()
        if self.prev_db is None:
            os.environ.pop("OPENCHARTS_USERS_DB", None)
        else:
            os.environ["OPENCHARTS_USERS_DB"] = self.prev_db
        user_access.invalidate_cache()
        self.temp.cleanup()

    def _login(self, email: str, password: str) -> dict[str, str]:
        resp = self.client.post("/api/auth/login", json={"email": email, "password": password})
        self.assertEqual(resp.status_code, 200, resp.text)
        return {"Authorization": f"Bearer {resp.json()['accessToken']}"}

    def test_pairing_claim_list_and_remove_lifecycle(self) -> None:
        pair = self.client.post("/api/connector/pairing", headers=self.member_headers)
        self.assertEqual(pair.status_code, 200, pair.text)
        code = pair.json()["code"].rsplit("#", 1)[-1]

        claimed = self.client.post(
            "/api/connector/claim",
            json={"code": code, "name": "My PC", "computer": True},
        )
        self.assertEqual(claimed.status_code, 200, claimed.text)
        pc_id = claimed.json()["id"]
        pc_token = claimed.json()["token"]
        self.assertTrue(pc_token.startswith(rules.TOKEN_PREFIX))

        added = self.client.post(
            "/api/connector/accounts",
            json={"name": "IC Demo"},
            headers={"x-connector-token": pc_token},
        )
        self.assertEqual(added.status_code, 200, added.text)
        mt5_id = added.json()["id"]

        listed = self.client.get("/api/connector", headers=self.member_headers)
        self.assertEqual(listed.status_code, 200)
        ids = {row["id"] for row in listed.json()["connectors"]}
        self.assertEqual(ids, {mt5_id})
        self.assertTrue(pc_id)

        # Another user cannot delete or relay through this connector.
        self.assertEqual(
            self.client.delete(f"/api/connector/{mt5_id}", headers=self.owner_headers).status_code,
            404,
        )
        self.assertEqual(
            self.client.get(
                f"/api/connector/{mt5_id}/mt5/state", headers=self.owner_headers
            ).status_code,
            403,
        )

        # Owner of the connector gets 503 when offline and 200 when mocked online.
        self.assertEqual(
            self.client.get(
                f"/api/connector/{mt5_id}/mt5/state", headers=self.member_headers
            ).status_code,
            503,
        )
        with patch.object(routes.hub, "ask", AsyncMock(return_value=(200, b'{"positions":[]}'))):
            ok = self.client.get(f"/api/connector/{mt5_id}/mt5/state", headers=self.member_headers)
            self.assertEqual(ok.status_code, 200)
            self.assertEqual(ok.json(), {"positions": []})

        removed = self.client.delete(f"/api/connector/{mt5_id}", headers=self.member_headers)
        self.assertEqual(removed.status_code, 204)

    def test_orphaned_pc_entries_do_not_block_new_computer_link(self) -> None:
        from zonetrading_core.connector import store

        # Fill up MAX_COMPUTERS with empty PCs (invisible in Accounts & MT5).
        pcs = [store.add(self.member.user_id, f"PC-{i}", "pc") for i in range(store.MAX_COMPUTERS)]
        self.assertTrue(all(p is not None for p in pcs))
        # Linking another PC prunes the oldest orphaned PC instead of returning None.
        extra = store.add(self.member.user_id, "PC-new", "pc")
        self.assertIsNotNone(extra)

        # If every PC has an active MT5 child, the limit still applies until one is removed.
        fresh_user = user_access.create_user("full@example.com", "full-pass-123")
        children: list[str] = []
        for i in range(store.MAX_COMPUTERS):
            pc = store.add(fresh_user.user_id, f"Busy-{i}", "pc")
            assert pc is not None
            child = store.add(fresh_user.user_id, f"MT5-{i}", "mt5", pc[0])
            assert child is not None
            children.append(child[0])
        self.assertIsNone(store.add(fresh_user.user_id, "Busy-extra", "pc"))
        # Removing one visible MT5 account frees its PC on the next link.
        self.assertTrue(store.remove(fresh_user.user_id, children[0]))
        self.assertIsNotNone(store.add(fresh_user.user_id, "Busy-extra", "pc"))


class HubTests(unittest.IsolatedAsyncioTestCase):
    async def test_hub_ask_offline_and_round_trip(self) -> None:
        hub = Hub()
        with self.assertRaises(ConnectorOffline):
            await hub.ask("missing", "u1", {"method": "GET", "path": "mt5/state"}, 1.0)

        sent: list[dict] = []
        queue: asyncio.Queue[dict] = asyncio.Queue()

        class _FakeSocket:
            async def accept(self) -> None:
                return None

            async def send_text(self, text: str) -> None:
                msg = json.loads(text)
                sent.append(msg)
                frame = rules.pack_answer(msg["id"], 200, b'{"ok":true}')
                await queue.put({"type": "websocket.receive", "bytes": frame})

            async def receive(self) -> dict:
                return await queue.get()

            async def close(self, code: int = 1000) -> None:
                await queue.put({"type": "websocket.disconnect", "code": code})

        sock = _FakeSocket()
        serve_task = asyncio.create_task(hub.serve("c1", "u1", sock))  # type: ignore[arg-type]
        await asyncio.sleep(0.01)
        try:
            status, body = await hub.ask("c1", "u1", {"method": "GET", "path": "mt5/state"}, 2.0)
            self.assertEqual(status, 200)
            self.assertEqual(body, b'{"ok":true}')
            # Different user cannot reach c1 through Hub either.
            with self.assertRaises(ConnectorOffline):
                await hub.ask("c1", "u2", {"method": "GET", "path": "mt5/state"}, 1.0)
        finally:
            await hub.close("c1")
            await serve_task


if __name__ == "__main__":
    unittest.main()
