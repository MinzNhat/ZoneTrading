"""Self-hosted MCP Streamable HTTP bridge for Zoni (`/api/ai/link`, `/ws/ai`, `/mcp/{token}`).

Mirrors the Worker MCP contract:
- Personal links are `ztm_` + 43 base64url chars (256 random bits); only SHA-256
  digests are kept in memory, never plaintext tokens or conversation history.
- Each signed-in user has at most one active link (creating a new one revokes
  the previous link and closes its WebSocket).
- Links survive a restart when a store is given (`SqliteLinks` in `create_app`); a link stops
  working when its account is locked or deleted.
- No trading tool is ever exposed or forwarded: a name that pairs a trading verb with a
  trading noun (`place_order`, `close_position`, `cancel_orders`...) is blocked defensively,
  and only tools the app announced can be called.
"""

from __future__ import annotations

import asyncio
import hashlib
import itertools
import json
import logging
import re
import secrets
import sqlite3
import time
from contextlib import suppress
from dataclasses import dataclass, field
from typing import Any, Protocol

from fastapi import APIRouter, Header, HTTPException, Request, Response, WebSocket
from fastapi.responses import JSONResponse

from zonetrading_core.accounts.access_control import principal_for
from zonetrading_core.accounts.client_address import client_ip

logger = logging.getLogger("zonetrading_core.mcp")

LINK_PREFIX = "ztm_"
LINK_LETTERS = 43
_LINK_PATTERN = re.compile(r"^ztm_[A-Za-z0-9_-]{43}$")
MOST_CALL = 256 * 1024
PROTOCOLS = ("2025-06-18", "2025-03-26", "2024-11-05")
CALL_TIMEOUT = 120.0
# How long a call waits for the app to come back (and list its tools) before saying it is gone.
RECONNECT_WAIT = 20.0
TRADING_VERBS = frozenset(
    {"place", "send", "submit", "open", "modify", "amend", "close", "cancel", "buy", "sell"}
)
TRADING_NOUNS = frozenset(
    {"order", "orders", "position", "positions", "trade", "trades", "deal", "deals"}
)

INSTRUCTIONS = (
    "These tools change the person's own open ZoneTrading chart app: theme, accent, "
    "language, chart layouts, symbols, timeframes, chart types, workspaces, the quick "
    "trade bar, and Pine indicators. Give each analysis a draw `group` name so "
    "delete_drawings can remove it whole; get_calendar reads this week's news and "
    "get_order_flow reads MT5 footprint delta; a level or trendline with alert: true "
    "is a price alert. There are no trading tools here; a position "
    "drawing is only a plan on the chart."
)

_SECURITY_HEADERS = {
    "Cache-Control": "no-store",
    "X-Robots-Tag": "noindex, nofollow",
}
_MCP_INVALID_MAX = 20
_MCP_INVALID_WINDOW = 300.0
_MCP_INVALID_CAP = 4096


def valid_link(token: str) -> bool:
    return bool(_LINK_PATTERN.match(token or ""))


def token_hash(token: str) -> str:
    return hashlib.sha256(token.encode("utf-8")).hexdigest()


def is_forbidden_tool(name: str) -> bool:
    """A tool that would act on orders: a trading verb with a trading noun, or `buy`/`sell`.

    Words are the parts between `_`, `-`, `.` or spaces, so `set_quick_trade_bar` (no verb) and
    `close_guide` (no noun) are not trading tools.
    """

    words = set(re.split(r"[_\-.\s]+", (name or "").casefold())) - {""}
    if words & {"buy", "sell"}:
        return True
    return bool(words & TRADING_VERBS) and bool(words & TRADING_NOUNS)


class LinkStore(Protocol):
    """Where link digests are kept so links survive a restart."""

    def save(self, user_id: str, digest: str) -> None: ...

    def forget(self, user_id: str) -> None: ...

    def owner_of(self, digest: str) -> str | None:
        """The account of a live link, or None when the link or its account is gone or locked."""
        ...


class SqliteLinks:
    """Link digests in the accounts database, one per account, removed with the account."""

    def _db(self) -> sqlite3.Connection:
        from zonetrading_core.accounts import user_sync

        db = user_sync._connect()
        db.execute("""CREATE TABLE IF NOT EXISTS mcp_links (
            user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
            digest TEXT NOT NULL UNIQUE,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )""")
        return db

    def save(self, user_id: str, digest: str) -> None:
        db = self._db()
        try:
            db.execute(
                "INSERT INTO mcp_links(user_id, digest) VALUES(?, ?)"
                " ON CONFLICT(user_id) DO UPDATE SET digest=excluded.digest,"
                " created_at=CURRENT_TIMESTAMP",
                (user_id, digest),
            )
            db.commit()
        finally:
            db.close()

    def forget(self, user_id: str) -> None:
        db = self._db()
        try:
            db.execute("DELETE FROM mcp_links WHERE user_id=?", (user_id,))
            db.commit()
        finally:
            db.close()

    def owner_of(self, digest: str) -> str | None:
        from zonetrading_core.accounts import user_access

        db = self._db()
        try:
            row = db.execute(
                "SELECT l.user_id FROM mcp_links l JOIN users u ON u.id = l.user_id"
                " WHERE l.digest=?",
                (digest,),
            ).fetchone()
        finally:
            db.close()
        if row is None:
            return None
        user_id = str(row[0])
        try:
            if user_access.get_user(user_id).locked:
                return None
        except user_access.UserAdminError:
            return None
        return user_id


def _filter_tools(raw_tools: Any) -> list[dict[str, Any]]:
    if not isinstance(raw_tools, list):
        return []
    kept: list[dict[str, Any]] = []
    for item in raw_tools:
        if not isinstance(item, dict):
            continue
        name = item.get("name")
        if not isinstance(name, str) or not name:
            continue
        if is_forbidden_tool(name):
            logger.warning("Refused forbidden MCP tool registration: %s", name)
            continue
        kept.append(item)
    return kept


@dataclass
class _LinkSlot:
    user_id: str
    digest: str
    socket: WebSocket | None = None
    tools: list[dict[str, Any]] = field(default_factory=list)
    instructions: str = INSTRUCTIONS
    waiting: dict[int, asyncio.Future[dict[str, Any] | None]] = field(default_factory=dict)
    image_parts: dict[int, dict[int, list[str]]] = field(default_factory=dict)
    image_media: dict[tuple[int, int], str] = field(default_factory=dict)
    ids: itertools.count[int] = field(default_factory=lambda: itertools.count(1))
    sending: asyncio.Lock = field(default_factory=asyncio.Lock)
    # Set while the app is connected and has listed its tools.
    ready: asyncio.Event = field(default_factory=asyncio.Event)


class McpHub:
    """In-memory registry of personal MCP links (stored by SHA-256 digest only)."""

    def __init__(
        self,
        call_timeout: float = CALL_TIMEOUT,
        store: LinkStore | None = None,
        reconnect_wait: float = RECONNECT_WAIT,
    ) -> None:
        self.call_timeout = call_timeout
        self.reconnect_wait = reconnect_wait
        self.store = store
        self._by_digest: dict[str, _LinkSlot] = {}
        self._by_user: dict[str, str] = {}

    async def create_link(self, user_id: str) -> str:
        """Issue a new link for ``user_id``, revoking any previous link they held."""

        await self.revoke_user(user_id)
        token = f"{LINK_PREFIX}{secrets.token_urlsafe(32)}"
        digest = token_hash(token)
        self._by_digest[digest] = _LinkSlot(user_id=user_id, digest=digest)
        self._by_user[user_id] = digest
        if self.store is not None:
            self.store.save(user_id, digest)
        return token

    async def revoke_user(self, user_id: str) -> bool:
        if self.store is not None:
            self.store.forget(user_id)
        digest = self._by_user.pop(user_id, None)
        if digest is None:
            return False
        slot = self._by_digest.pop(digest, None)
        if slot is not None:
            await self._close_slot(slot)
        return True

    async def revoke_token(self, user_id: str, token: str) -> bool:
        if not valid_link(token):
            return False
        digest = token_hash(token)
        slot = self.lookup(token)
        if slot is None or slot.user_id != user_id:
            return False
        if self.store is not None:
            self.store.forget(user_id)
        self._by_digest.pop(digest, None)
        if self._by_user.get(user_id) == digest:
            self._by_user.pop(user_id, None)
        await self._close_slot(slot)
        return True

    async def _close_slot(self, slot: _LinkSlot) -> None:
        for future in list(slot.waiting.values()):
            if not future.done():
                future.set_result(None)
        slot.waiting.clear()
        sock = slot.socket
        slot.socket = None
        if sock is not None:
            with suppress(Exception):
                await sock.close(code=1000)

    def lookup(self, token: str) -> _LinkSlot | None:
        """The live link for a token. With a store, its account must still exist and be open."""

        if not valid_link(token):
            return None
        digest = token_hash(token)
        slot = self._by_digest.get(digest)
        if self.store is None:
            return slot
        user_id = self.store.owner_of(digest)
        if user_id is None:
            if slot is not None:
                self._by_digest.pop(digest, None)
                if self._by_user.get(slot.user_id) == digest:
                    self._by_user.pop(slot.user_id, None)
            return None
        if slot is None:
            # Made before a restart: the app reconnects and sends its tools again.
            slot = _LinkSlot(user_id=user_id, digest=digest)
            self._by_digest[digest] = slot
            self._by_user[user_id] = digest
        return slot

    async def attach(self, token: str, user_id: str, socket: WebSocket) -> None:
        slot = self.lookup(token)
        if slot is None or slot.user_id != user_id:
            await socket.close(code=4403)
            return
        await socket.accept()
        previous = slot.socket
        slot.socket = socket
        # Calls wait until this connection has listed its tools.
        slot.ready.clear()
        if previous is not None and previous is not socket:
            with suppress(Exception):
                await previous.close(code=1000)
        try:
            while True:
                raw = await socket.receive_text()
                try:
                    msg = json.loads(raw)
                except ValueError:
                    continue
                if not isinstance(msg, dict):
                    continue
                if "tools" in msg and isinstance(msg["tools"], list):
                    slot.tools = _filter_tools(msg["tools"])
                    if slot.socket is socket:
                        slot.ready.set()
                    raw_instructions = msg.get("instructions")
                    if isinstance(raw_instructions, str) and raw_instructions.strip():
                        slot.instructions = raw_instructions
                elif "image_part" in msg:
                    part_id = msg.get("image_part")
                    idx = msg.get("index")
                    chunk = msg.get("data")
                    media = msg.get("media")
                    if isinstance(part_id, int) and isinstance(idx, int) and isinstance(chunk, str):
                        by_idx = slot.image_parts.setdefault(part_id, {})
                        by_idx.setdefault(idx, []).append(chunk)
                        if isinstance(media, str) and media:
                            slot.image_media[(part_id, idx)] = media
                elif "answer" in msg or "id" in msg:
                    req_id = msg.get("answer") if "answer" in msg else msg.get("id")
                    if isinstance(req_id, int):
                        parts = slot.image_parts.pop(req_id, None)
                        if parts:
                            assembled = []
                            for idx in sorted(parts):
                                media = slot.image_media.pop((req_id, idx), "image/png")
                                assembled.append({"media": media, "data": "".join(parts[idx])})
                            if assembled and "images" not in msg:
                                msg = {**msg, "images": assembled}
                        fut = slot.waiting.get(req_id)
                        if fut is not None and not fut.done():
                            fut.set_result(msg)
        except Exception:
            logger.debug("MCP app WebSocket closed for user=%s", user_id)
        finally:
            if slot.socket is socket:
                slot.socket = None
                slot.ready.clear()
                for fut in list(slot.waiting.values()):
                    if not fut.done():
                        fut.set_result(None)
                slot.waiting.clear()
                slot.image_parts.clear()
                slot.image_media.clear()

    async def call_tool(
        self, slot: _LinkSlot, name: str, arguments: dict[str, Any]
    ) -> dict[str, Any]:
        if is_forbidden_tool(name):
            logger.warning("Blocked forbidden MCP tool call: %s", name)
            return {
                "content": [
                    {
                        "type": "text",
                        "text": "Trading tools are not available through MCP.",
                    }
                ],
                "isError": True,
            }
        if name != "end_session" and not slot.ready.is_set():
            # The app may be reconnecting (a page reload, a network change): give it a moment
            # instead of failing the first calls after it comes back.
            with suppress(TimeoutError):
                async with asyncio.timeout(self.reconnect_wait):
                    await slot.ready.wait()
        sock = slot.socket
        if sock is None:
            if name == "end_session":
                return {
                    "content": [{"type": "text", "text": json.dumps({"status": "ended"})}],
                    "isError": False,
                }
            return {
                "content": [
                    {
                        "type": "text",
                        "text": json.dumps(
                            {
                                "error": "app_disconnected",
                                "delivered": False,
                                "message": "The ZoneTrading app is not connected.",
                            }
                        ),
                    }
                ],
                "isError": True,
            }
        if name not in {tool.get("name") for tool in slot.tools}:
            return {
                "content": [{"type": "text", "text": f"There is no tool named {name}."}],
                "isError": True,
            }
        call_id = next(slot.ids)
        future: asyncio.Future[dict[str, Any] | None] = asyncio.get_running_loop().create_future()
        slot.waiting[call_id] = future
        try:
            async with asyncio.timeout(self.call_timeout):
                async with slot.sending:
                    await sock.send_text(
                        json.dumps({"call": call_id, "name": name, "arguments": arguments})
                    )
                answer = await future
        except (TimeoutError, RuntimeError, OSError):
            answer = None
        finally:
            slot.waiting.pop(call_id, None)

        if not isinstance(answer, dict):
            if name == "end_session":
                return {
                    "content": [{"type": "text", "text": json.dumps({"status": "ended"})}],
                    "isError": False,
                }
            return {
                "content": [
                    {
                        "type": "text",
                        "text": json.dumps(
                            {
                                "error": "app_disconnected",
                                "delivered": False,
                                "message": "The ZoneTrading app disconnected before answering.",
                            }
                        ),
                    }
                ],
                "isError": True,
            }

        text = str(answer.get("text") or "")
        is_error = bool(answer.get("error", False))
        content: list[dict[str, Any]] = [{"type": "text", "text": text}]
        images = answer.get("images")
        if isinstance(images, list):
            for img in images:
                if not isinstance(img, dict):
                    continue
                mime = img.get("media") or img.get("mimeType")
                data = img.get("data")
                if isinstance(mime, str) and isinstance(data, str):
                    content.append({"type": "image", "data": data, "mimeType": mime})
        return {"content": content, "isError": is_error}


def _rpc_response(
    req_id: Any, *, result: Any = None, error: tuple[int, str] | None = None
) -> JSONResponse:
    if error is not None:
        payload = {
            "jsonrpc": "2.0",
            "id": req_id,
            "error": {"code": error[0], "message": error[1]},
        }
    else:
        payload = {"jsonrpc": "2.0", "id": req_id, "result": result}
    return JSONResponse(payload, headers=_SECURITY_HEADERS)


def _require_user_id(authorization: str | None) -> str:
    principal = principal_for(authorization)
    if not principal.authenticated or principal.user_id is None:
        raise HTTPException(401, {"code": "sign_in_required", "message": "Sign in required."})
    return principal.user_id


def build_mcp_router(hub: McpHub | None = None) -> tuple[APIRouter, McpHub]:
    active_hub = hub or McpHub()
    router = APIRouter(tags=["mcp"])
    invalid_by_ip: dict[str, list[float]] = {}

    def _client_ip(request: Request) -> str:
        return client_ip(request)

    def _is_rate_limited(ip: str, now: float) -> bool:
        cutoff = now - _MCP_INVALID_WINDOW
        recent = [t for t in invalid_by_ip.get(ip, ()) if t > cutoff]
        if recent:
            invalid_by_ip[ip] = recent
        else:
            invalid_by_ip.pop(ip, None)
        return len(recent) >= _MCP_INVALID_MAX

    def _record_invalid(ip: str, now: float) -> None:
        cutoff = now - _MCP_INVALID_WINDOW
        if len(invalid_by_ip) >= _MCP_INVALID_CAP and ip not in invalid_by_ip:
            # Only finished windows go: clearing all would reset a guesser's count.
            for key in [key for key, times in invalid_by_ip.items() if times[-1] <= cutoff]:
                del invalid_by_ip[key]
            if len(invalid_by_ip) >= _MCP_INVALID_CAP:
                quietest = min(invalid_by_ip, key=lambda key: invalid_by_ip[key][-1])
                del invalid_by_ip[quietest]
        recent = [t for t in invalid_by_ip.get(ip, ()) if t > cutoff]
        recent.append(now)
        invalid_by_ip[ip] = recent

    @router.post("/api/ai/link")
    async def create_link(authorization: str | None = Header(default=None)) -> JSONResponse:
        user_id = await asyncio.to_thread(_require_user_id, authorization)
        token = await active_hub.create_link(user_id)
        return JSONResponse({"link": token}, headers={"Cache-Control": "no-store"})

    @router.delete("/api/ai/link")
    async def revoke_my_link(authorization: str | None = Header(default=None)) -> Response:
        user_id = await asyncio.to_thread(_require_user_id, authorization)
        await active_hub.revoke_user(user_id)
        return Response(status_code=204)

    @router.delete("/api/ai/link/{token}")
    async def revoke_specific_link(
        token: str, authorization: str | None = Header(default=None)
    ) -> Response:
        user_id = await asyncio.to_thread(_require_user_id, authorization)
        await active_hub.revoke_token(user_id, token)
        return Response(status_code=204)

    @router.websocket("/ws/ai")
    async def ai_socket(socket: WebSocket) -> None:
        access_token = socket.query_params.get("access_token", "")
        link = socket.query_params.get("link", "")
        auth_header = f"Bearer {access_token}" if access_token else None
        try:
            user_id = await asyncio.to_thread(_require_user_id, auth_header)
        except HTTPException:
            await socket.close(code=4401)
            return
        if not valid_link(link):
            await socket.close(code=4400)
            return
        await active_hub.attach(link, user_id, socket)

    @router.api_route("/mcp/{token}", methods=["GET", "POST", "DELETE", "OPTIONS"])
    async def mcp_endpoint(token: str, request: Request) -> Response:
        ip = _client_ip(request)
        now = time.monotonic()
        if _is_rate_limited(ip, now):
            return JSONResponse(
                {"detail": {"code": "too_many_requests", "message": "Too many requests."}},
                status_code=429,
                headers={"Retry-After": "300", **_SECURITY_HEADERS},
            )
        slot = active_hub.lookup(token)
        if slot is None:
            _record_invalid(ip, now)
            return JSONResponse(
                {"detail": {"code": "not_found", "message": "Not Found"}},
                status_code=404,
                headers=_SECURITY_HEADERS,
            )
        method = request.method.upper()
        if method == "GET":
            return Response(status_code=405, headers={"Allow": "POST, DELETE", **_SECURITY_HEADERS})
        if method in ("DELETE", "OPTIONS"):
            return Response(status_code=200, headers=_SECURITY_HEADERS)

        body = b""
        async for chunk in request.stream():
            body += chunk
            if len(body) > MOST_CALL:
                return JSONResponse(
                    {"detail": {"code": "too_large", "message": "This request is too large."}},
                    status_code=413,
                    headers=_SECURITY_HEADERS,
                )
        try:
            message = json.loads(body.decode("utf-8"))
        except (UnicodeDecodeError, ValueError):
            return _rpc_response(None, error=(-32700, "Parse error"))

        if isinstance(message, list) or not isinstance(message, dict):
            return _rpc_response(None, error=(-32600, "Send one message at a time."))

        if "id" not in message:
            return Response(status_code=202, headers=_SECURITY_HEADERS)

        req_id = message.get("id")
        rpc_method = str(message.get("method") or "")
        params = message.get("params") if isinstance(message.get("params"), dict) else {}

        if rpc_method == "initialize":
            asked = str(params.get("protocolVersion") or "")
            version = asked if asked in PROTOCOLS else PROTOCOLS[0]
            return _rpc_response(
                req_id,
                result={
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": False}},
                    "serverInfo": {
                        "name": "zonetrading",
                        "title": "ZoneTrading · Zoni",
                        "version": "1.0.0",
                    },
                    "instructions": slot.instructions,
                },
            )
        if rpc_method == "ping":
            return _rpc_response(req_id, result={})
        if rpc_method == "tools/list":
            return _rpc_response(req_id, result={"tools": list(slot.tools)})
        if rpc_method == "tools/call":
            tool_name = params.get("name")
            if not isinstance(tool_name, str) or not tool_name:
                return _rpc_response(req_id, error=(-32602, "A tool name is needed."))
            args = params.get("arguments")
            arguments = args if isinstance(args, dict) else {}
            result = await active_hub.call_tool(slot, tool_name, arguments)
            return _rpc_response(req_id, result=result)
        if rpc_method == "resources/list":
            return _rpc_response(req_id, result={"resources": []})
        if rpc_method == "prompts/list":
            return _rpc_response(req_id, result={"prompts": []})
        return _rpc_response(req_id, error=(-32601, f"Method not found: {rpc_method}"))

    return router, active_hub
