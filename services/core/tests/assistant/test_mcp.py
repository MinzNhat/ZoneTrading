"""Tests for self-hosted MCP bridge (`/api/ai/link`, `/ws/ai`, `/mcp/{token}`)."""

from __future__ import annotations

import asyncio
import json
import os
import tempfile
import unittest

from fastapi import FastAPI, WebSocketDisconnect
from fastapi.testclient import TestClient

from zonetrading_core.accounts import user_access
from zonetrading_core.accounts.access_control import install_access_control
from zonetrading_core.accounts.user_sync import router as auth_router
from zonetrading_core.assistant.mcp import (
    MOST_CALL,
    McpHub,
    SqliteLinks,
    build_mcp_router,
    is_forbidden_tool,
    valid_link,
)


class SelfHostedMcpTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.prev_db = os.environ.get("OPENCHARTS_USERS_DB")
        os.environ["OPENCHARTS_USERS_DB"] = os.path.join(self.temp.name, "users.sqlite3")
        user_access.invalidate_cache()

        user_access.create_user("owner@example.com", "owner-pass-123")
        user_access.create_user("member@example.com", "member-pass-123")

        self.hub = McpHub(call_timeout=5.0, reconnect_wait=0.05)
        router, _ = build_mcp_router(self.hub)
        app = FastAPI()
        app.include_router(auth_router)
        app.include_router(router)
        install_access_control(app)
        self.client = TestClient(app)

        self.owner_token = self._login("owner@example.com", "owner-pass-123")
        self.member_token = self._login("member@example.com", "member-pass-123")
        self.owner_h = {"Authorization": f"Bearer {self.owner_token}"}
        self.member_h = {"Authorization": f"Bearer {self.member_token}"}

    def tearDown(self) -> None:
        self.client.close()
        if self.prev_db is None:
            os.environ.pop("OPENCHARTS_USERS_DB", None)
        else:
            os.environ["OPENCHARTS_USERS_DB"] = self.prev_db
        user_access.invalidate_cache()
        self.temp.cleanup()

    def _login(self, email: str, password: str) -> str:
        resp = self.client.post("/api/auth/login", json={"email": email, "password": password})
        self.assertEqual(resp.status_code, 200, resp.text)
        return resp.json()["accessToken"]

    def test_link_lifecycle_initialize_headers_and_errors(self) -> None:
        # Unauthenticated link request is refused.
        self.assertEqual(self.client.post("/api/ai/link").status_code, 401)

        created = self.client.post("/api/ai/link", headers=self.owner_h)
        self.assertEqual(created.status_code, 200)
        self.assertEqual(created.headers.get("cache-control"), "no-store")
        link = created.json()["link"]
        self.assertTrue(valid_link(link))
        # Plaintext link is never stored as a key in the hub.
        self.assertNotIn(link, self.hub._by_digest)

        # Invalid format and unknown valid-format token return identical 404.
        bad = self.client.post("/mcp/not-a-valid-token", json={"id": 1, "method": "ping"})
        unknown = self.client.post(f"/mcp/ztm_{'A' * 43}", json={"id": 1, "method": "ping"})
        self.assertEqual(bad.status_code, 404)
        self.assertEqual(unknown.status_code, 404)
        self.assertEqual(bad.json(), unknown.json())

        # GET -> 405 with Allow: POST, DELETE.
        get_resp = self.client.get(f"/mcp/{link}")
        self.assertEqual(get_resp.status_code, 405)
        self.assertEqual(get_resp.headers.get("allow"), "POST, DELETE")

        # Notification without id -> 202.
        notif = self.client.post(f"/mcp/{link}", json={"method": "notifications/initialized"})
        self.assertEqual(notif.status_code, 202)

        # Oversized body -> 413.
        huge = self.client.post(
            f"/mcp/{link}",
            content=b"x" * (MOST_CALL + 10),
            headers={"content-type": "application/json"},
        )
        self.assertEqual(huge.status_code, 413)

        # initialize, ping, resources/list, prompts/list, and security headers.
        init = self.client.post(
            f"/mcp/{link}",
            json={"id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}},
        )
        self.assertEqual(init.status_code, 200)
        self.assertEqual(init.headers.get("cache-control"), "no-store")
        self.assertEqual(init.headers.get("x-robots-tag"), "noindex, nofollow")
        self.assertEqual(init.json()["result"]["protocolVersion"], "2025-03-26")

        self.assertEqual(
            self.client.post(f"/mcp/{link}", json={"id": 2, "method": "resources/list"}).json()[
                "result"
            ],
            {"resources": []},
        )
        self.assertEqual(
            self.client.post(f"/mcp/{link}", json={"id": 3, "method": "prompts/list"}).json()[
                "result"
            ],
            {"prompts": []},
        )

        # App not connected -> clear error on tools/call.
        offline = self.client.post(
            f"/mcp/{link}",
            json={"id": 4, "method": "tools/call", "params": {"name": "get_state"}},
        )
        self.assertEqual(offline.status_code, 200)
        self.assertTrue(offline.json()["result"]["isError"])
        self.assertIn("not connected", offline.json()["result"]["content"][0]["text"])

        # Creating a second link revokes the first.
        second = self.client.post("/api/ai/link", headers=self.owner_h).json()["link"]
        self.assertNotEqual(second, link)
        self.assertEqual(
            self.client.post(f"/mcp/{link}", json={"id": 5, "method": "ping"}).status_code,
            404,
        )

        # Revoking via DELETE invalidates the second link.
        self.assertEqual(
            self.client.delete(f"/api/ai/link/{second}", headers=self.owner_h).status_code,
            204,
        )
        self.assertEqual(
            self.client.post(f"/mcp/{second}", json={"id": 6, "method": "ping"}).status_code,
            404,
        )

    def test_other_user_cannot_connect_ws_to_owners_link(self) -> None:
        link = self.client.post("/api/ai/link", headers=self.owner_h).json()["link"]
        with self.assertRaises(WebSocketDisconnect):
            with self.client.websocket_connect(
                f"/ws/ai?access_token={self.member_token}&link={link}"
            ) as bad_ws:
                bad_ws.receive_text()

    def test_a_link_survives_a_restart_and_dies_with_a_locked_account(self) -> None:
        store = SqliteLinks()
        first = McpHub(store=store)
        owner = user_access.access_for_email("owner@example.com")
        assert owner is not None
        link = asyncio.run(first.create_link(owner.user_id))

        restarted = McpHub(store=store)
        slot = restarted.lookup(link)
        self.assertIsNotNone(slot)
        assert slot is not None
        self.assertEqual(slot.user_id, owner.user_id)

        user_access.set_locked(owner.user_id, True)
        self.assertIsNone(restarted.lookup(link))
        self.assertIsNone(McpHub(store=store).lookup(link))

    def test_a_revoked_link_stays_revoked_after_a_restart(self) -> None:
        store = SqliteLinks()
        member = user_access.access_for_email("member@example.com")
        assert member is not None
        hub = McpHub(store=store)
        link = asyncio.run(hub.create_link(member.user_id))
        asyncio.run(hub.revoke_user(member.user_id))
        self.assertIsNone(McpHub(store=store).lookup(link))


class ForbiddenToolTests(unittest.TestCase):
    def test_zoni_tools_pass_and_order_tools_do_not(self) -> None:
        for name in ("set_quick_trade_bar", "close_guide", "open_guide", "drawing_tools", "draw"):
            with self.subTest(name=name):
                self.assertFalse(is_forbidden_tool(name))
        for name in (
            "place_order",
            "close_position",
            "cancel_orders",
            "modify-order",
            "buy",
            "sell_market",
            "closeAll positions".replace("All", "_all"),
        ):
            with self.subTest(name=name):
                self.assertTrue(is_forbidden_tool(name))


class McpHubAsyncTests(unittest.IsolatedAsyncioTestCase):
    async def test_ws_tools_list_call_images_and_forbidden_tools(self) -> None:
        hub = McpHub(call_timeout=2.0)
        link = await hub.create_link("user-1")
        slot = hub.lookup(link)
        self.assertIsNotNone(slot)
        assert slot is not None

        incoming: asyncio.Queue[str] = asyncio.Queue()

        class _FakeWs:
            def __init__(self) -> None:
                self.accepted = False
                self.closed_code: int | None = None

            async def accept(self) -> None:
                self.accepted = True

            async def receive_text(self) -> str:
                msg = await incoming.get()
                if msg == "__CLOSE__":
                    raise WebSocketDisconnect(1000)
                return msg

            async def send_text(self, text: str) -> None:
                req = json.loads(text)
                call_id = req["call"]
                await incoming.put(
                    json.dumps(
                        {
                            "image_part": call_id,
                            "index": 0,
                            "media": "image/png",
                            "data": "iVBORw",
                        }
                    )
                )
                await incoming.put(
                    json.dumps(
                        {
                            "image_part": call_id,
                            "index": 0,
                            "media": "image/png",
                            "data": "0KGgo=",
                        }
                    )
                )
                await incoming.put(
                    json.dumps(
                        {
                            "answer": call_id,
                            "text": "XAUUSD 15m",
                            "error": False,
                        }
                    )
                )

            async def close(self, code: int = 1000) -> None:
                self.closed_code = code
                if self.accepted:
                    await incoming.put("__CLOSE__")

        # Another user is refused with 4403.
        other_ws = _FakeWs()
        await hub.attach(link, "user-2", other_ws)  # type: ignore[arg-type]
        self.assertFalse(other_ws.accepted)
        self.assertEqual(other_ws.closed_code, 4403)

        # Owner attaches, registers tools (including a forbidden trading tool).
        ws = _FakeWs()
        attach_task = asyncio.create_task(hub.attach(link, "user-1", ws))  # type: ignore[arg-type]
        await incoming.put(
            json.dumps(
                {
                    "tools": [
                        {
                            "name": "get_state",
                            "description": "Read chart state",
                            "inputSchema": {"type": "object"},
                        },
                        {
                            "name": "place_order",
                            "description": "Must be stripped",
                            "inputSchema": {"type": "object"},
                        },
                    ]
                }
            )
        )
        await asyncio.sleep(0.02)
        self.assertEqual([t["name"] for t in slot.tools], ["get_state"])

        # Forbidden tool call is blocked without forwarding.
        blocked = await hub.call_tool(slot, "close_position", {})
        self.assertTrue(blocked["isError"])

        # A tool the app did not announce is not forwarded.
        unknown = await hub.call_tool(slot, "set_theme", {})
        self.assertTrue(unknown["isError"])

        # Allowed tool call returns text + image content.
        result = await hub.call_tool(slot, "get_state", {})
        self.assertFalse(result["isError"])
        self.assertEqual(result["content"][0], {"type": "text", "text": "XAUUSD 15m"})
        self.assertEqual(
            result["content"][1],
            {"type": "image", "data": "iVBORw0KGgo=", "mimeType": "image/png"},
        )

        await hub.revoke_user("user-1")
        await attach_task
        self.assertIsNone(hub.lookup(link))

    async def test_a_call_waits_for_the_app_to_reconnect(self) -> None:
        hub = McpHub(call_timeout=2.0, reconnect_wait=2.0)
        link = await hub.create_link("user-1")
        slot = hub.lookup(link)
        assert slot is not None
        incoming: asyncio.Queue[str] = asyncio.Queue()

        class _FakeWs:
            async def accept(self) -> None:
                pass

            async def receive_text(self) -> str:
                msg = await incoming.get()
                if msg == "__CLOSE__":
                    raise WebSocketDisconnect(1000)
                return msg

            async def send_text(self, text: str) -> None:
                call_id = json.loads(text)["call"]
                await incoming.put(json.dumps({"answer": call_id, "text": "ok", "error": False}))

            async def close(self, code: int = 1000) -> None:
                await incoming.put("__CLOSE__")

        # The call starts while no app is connected; the app comes back a moment later.
        call = asyncio.create_task(hub.call_tool(slot, "get_state", {}))
        await asyncio.sleep(0.1)
        attach = asyncio.create_task(hub.attach(link, "user-1", _FakeWs()))  # type: ignore[arg-type]
        await incoming.put(
            json.dumps({"tools": [{"name": "get_state", "inputSchema": {"type": "object"}}]})
        )
        result = await call
        self.assertFalse(result["isError"])
        self.assertEqual(result["content"][0]["text"], "ok")

        # With no app at all, the call still ends with app_disconnected after the wait.
        await hub.revoke_user("user-1")
        await attach
        quick = McpHub(call_timeout=1.0, reconnect_wait=0.05)
        other = quick.lookup(await quick.create_link("user-2"))
        assert other is not None
        gone = await quick.call_tool(other, "get_state", {})
        self.assertIn("app_disconnected", gone["content"][0]["text"])


if __name__ == "__main__":
    unittest.main()
