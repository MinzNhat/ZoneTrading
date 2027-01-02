"""Keeps the connection to the server and answers what comes through it."""

from __future__ import annotations

import asyncio
import http.client
import json
import logging
import socket
import ssl
import urllib.error
import urllib.request
from collections.abc import Callable
from typing import Any

import certifi
from websockets.asyncio.client import connect
from websockets.exceptions import ConnectionClosed, InvalidStatus, WebSocketException

from zonetrading_connector import VERSION, rules
from zonetrading_connector.config import CodeError, clean_server

logger = logging.getLogger("connector")
STATUS_SECONDS = 4
WAITS = (1, 2, 5, 10, 20)
AT_ONCE = 6
# Orders get their own places: six chart reads in flight must not hold a trade back, and
# quick presses go out together (MT5's fast EA sends them side by side).
TRADES_AT_ONCE = 24
# Footprints and replay ticks read MT5's tick history, which can take seconds far back: they
# get places of their own, so chart reads never wait behind them.
TICK_READS_AT_ONCE = 2
# The prices and the account pushed to the apps, and the sign of life, never wait behind any
# read: apps take a connector that stops speaking as gone.
PUSHES_AT_ONCE = 2
ACCOUNT = ("login", "server", "company", "currency", "tradeMode", "tradingAllowed")
# While an app watches (a host that relays sockets says what), prices and the account are
# read here this often and sent only when they changed, with a sign of life when nothing
# does. A host that never says what is watched (Core) never gets a push.
PUSH_SECONDS = 1.0
# A large answer goes in parts of this size, so prices and orders pass between them,
# to hosts that say they take parts.
PART_BYTES = 64 * 1024
PART_MARK = b"\x01"
ALIVE_SECONDS = 20.0
# Prices of a list's rows (not a chart's) are pushed only this often: each push costs a
# shared host's quota.
SLOW_SECONDS = 5.0
# Symbols an app may have watched at once.
MOST_WATCHED = 32
Report = Callable[[str, dict[str, Any] | None], None]


class PairingError(Exception):
    """``code`` says why: a wrong code, too many connections, no server."""

    def __init__(self, code: str) -> None:
        super().__init__(code)
        self.code = code


def tls_for(server: str) -> ssl.SSLContext | None:
    if not server.startswith("https://"):
        return None
    return ssl.create_default_context(cafile=certifi.where())


# Seconds one address may take to answer before the next is tried.
ADDRESS_SECONDS = 4


def _connect_ipv4_first(host: str, port: int, timeout: float | None) -> socket.socket:
    """IPv4 addresses first, then IPv6: a network that cannot reach IPv6 waited the
    whole timeout on each of a host's IPv6 addresses before trying IPv4."""

    found = socket.getaddrinfo(host, port, type=socket.SOCK_STREAM)
    found.sort(key=lambda one: one[0] != socket.AF_INET)
    problem: OSError = OSError(f"no address for {host}")
    for family, kind, proto, _name, address in found:
        sock = socket.socket(family, kind, proto)
        try:
            sock.settimeout(min(timeout or ADDRESS_SECONDS, ADDRESS_SECONDS))
            sock.connect(address)
            sock.settimeout(timeout)
            return sock
        except OSError as error:
            problem = error
            sock.close()
    raise problem


class _Http(http.client.HTTPConnection):
    def connect(self) -> None:
        self.sock = _connect_ipv4_first(self.host, self.port, self.timeout)


class _Https(http.client.HTTPSConnection):
    def connect(self) -> None:
        sock = _connect_ipv4_first(self.host, self.port, self.timeout)
        # The host name stays the TLS name: certificates are checked as before.
        self.sock = self._context.wrap_socket(sock, server_hostname=self.host)


class _HttpHandler(urllib.request.HTTPHandler):
    def http_open(self, req: Any) -> Any:
        return self.do_open(_Http, req)


class _HttpsHandler(urllib.request.HTTPSHandler):
    def https_open(self, req: Any) -> Any:
        return self.do_open(_Https, req, context=self._context)


def open_url(request: urllib.request.Request, timeout: float, server: str) -> Any:
    """``urlopen`` for the host, IPv4 first."""

    cleaned = clean_server(server)
    context = tls_for(cleaned) or ssl.create_default_context()
    opener = urllib.request.build_opener(_HttpHandler(), _HttpsHandler(context=context))
    return opener.open(request, timeout=timeout)


def pair(server: str, code: str, name: str, computer: bool = False) -> str:
    """Trades a connection code for this PC's own token."""

    try:
        cleaned = clean_server(server)
    except CodeError as error:
        raise PairingError(str(error)) from error
    request = urllib.request.Request(  # noqa: S310 - validated by clean_server above
        f"{cleaned}/api/connector/claim",
        json.dumps({"code": code, "name": name[:60] or "MT5", "computer": computer}).encode(),
        {"Content-Type": "application/json", "User-Agent": "ZoneTradingConnector"},
    )
    try:
        with open_url(request, 20, cleaned) as got:
            return str(json.loads(got.read(4096))["token"])
    except urllib.error.HTTPError as error:
        try:
            reason = str(json.loads(error.read(4096))["detail"]["code"])
        except (ValueError, KeyError, TypeError):
            reason = "server_unreachable"
        raise PairingError(reason) from error
    except (OSError, ValueError, KeyError, TypeError) as error:
        raise PairingError("server_unreachable") from error


class Agent:
    """``report(state, status)`` hears ``connecting``, ``online``, ``refused`` (tried
    again), ``removed`` and ``replaced`` (both final)."""

    def __init__(
        self,
        server: str,
        token: str,
        core: Any,
        report: Report,
        role: Callable[[], str] = lambda: "both",
    ) -> None:
        cleaned = clean_server(server)
        self._url = cleaned.replace("http", "ws", 1) + rules.SOCKET
        self._tls = tls_for(cleaned)
        self._token = token
        self._core = core
        self._report = report
        self._role = role
        self._slots = asyncio.Semaphore(AT_ONCE)
        self._trade_slots = asyncio.Semaphore(TRADES_AT_ONCE)
        self._tick_slots = asyncio.Semaphore(TICK_READS_AT_ONCE)
        self._push_slots = asyncio.Semaphore(PUSHES_AT_ONCE)
        self._failures = 0
        self._watch: dict[str, Any] = {"ticks": [], "slow": [], "state": False}
        self._pushing: asyncio.Task[None] | None = None
        # The host takes large answers in parts; orders and prices go ahead of them.
        self._parts_ok = False
        self._urgent = 0

    async def run(self) -> None:
        """Returns only when the server ended this connection for good."""

        options = {"ssl": self._tls} if self._tls else {}
        while True:
            state = "connecting"
            try:
                async with connect(
                    self._url,
                    additional_headers={rules.TOKEN_HEADER: self._token},
                    max_size=rules.MAX_REQUEST * 4,
                    open_timeout=20,
                    # IPv4 a quarter second after IPv6 when that does not answer.
                    happy_eyeballs_delay=0.25,
                    **options,
                ) as socket:
                    await self._serve(socket)
            except ConnectionClosed as error:
                code = error.rcvd.code if error.rcvd else None
                if code in (rules.REMOVED, rules.REPLACED):
                    self._report("removed" if code == rules.REMOVED else "replaced", None)
                    return
            except InvalidStatus as error:
                # A proxy can refuse too, so this is not taken as final.
                if error.response.status_code in (401, 403):
                    state = "refused"
            except (OSError, TimeoutError, WebSocketException) as error:
                logger.info("Not connected: %s", type(error).__name__)
            self._report(state, None)
            await asyncio.sleep(WAITS[min(self._failures, len(WAITS) - 1)])
            self._failures += 1

    async def _serve(self, socket: Any) -> None:
        tasks: set[asyncio.Task[None]] = set()
        # Only a host that says so takes parts.
        self._parts_ok = False
        telling = asyncio.create_task(self._tell_status(socket))
        try:
            while True:
                text = await socket.recv()
                if isinstance(text, str) and text.startswith('{"watch"'):
                    self._watched(socket, text)
                    continue
                task = asyncio.create_task(self._answer(socket, text))
                tasks.add(task)
                task.add_done_callback(tasks.discard)
        finally:
            telling.cancel()
            self._stop_pushing()
            # An order that has started must finish and be recorded.
            if tasks:
                await asyncio.wait(tasks, timeout=60)

    async def _answer(self, socket: Any, text: Any) -> None:
        try:
            message = json.loads(text)
            request_id, method = int(message["id"]), str(message["method"])
            path, body = str(message["path"]), str(message.get("body") or "")
            query = rules.clean_query(message.get("query") or [])
        except (ValueError, KeyError, TypeError):
            return
        if rules.allowed(method, path):
            status, answer = await self._ask(method, path, query, body.encode())
        else:
            status, answer = _refusal(403, "not_relayed")
        frame = b""
        urgent = path == "mt5/trade"
        if len(answer) <= rules.MAX_ANSWER:
            frame = await asyncio.to_thread(rules.pack_answer, request_id, status, answer)
        if not frame or len(frame) > rules.MAX_FRAME:
            frame = rules.pack_answer(request_id, *_refusal(413, "answer_too_large"))
        try:
            if len(frame) <= PART_BYTES or urgent or not self._parts_ok:
                await self._send_now(socket, frame)
            else:
                await self._send_parts(socket, request_id, frame)
        except ConnectionClosed:
            pass

    async def _send_now(self, socket: Any, message: Any) -> None:
        """Prices, the account, orders and small answers: ahead of any parts."""

        self._urgent += 1
        try:
            await socket.send(message)
        finally:
            self._urgent -= 1

    async def _send_parts(self, socket: Any, request_id: int, frame: bytes) -> None:
        count = -(-len(frame) // PART_BYTES)
        for part in range(count):
            # Whatever is urgent goes first.
            while self._urgent:
                await asyncio.sleep(0.002)
            head = json.dumps({"id": request_id, "part": part, "of": count})
            share = frame[part * PART_BYTES : (part + 1) * PART_BYTES]
            await socket.send(PART_MARK + head.encode() + b"\n" + share)
            await asyncio.sleep(0)

    def _watched(self, socket: Any, text: str) -> None:
        """What the apps watch now: symbols' prices and the account."""

        try:
            watch = json.loads(text)["watch"]
            ticks = [str(one) for one in watch.get("ticks") or []][:MOST_WATCHED]
            slow = [str(one) for one in watch.get("slow") or []]
            slow = [one for one in slow if one not in ticks]
            slow = slow[: MOST_WATCHED - len(ticks)]
            state = watch.get("state") is True
            self._parts_ok = watch.get("parts") is True
        except (ValueError, KeyError, TypeError, AttributeError):
            return

        def allowed(names: list[str]) -> list[str]:
            return [one for one in names if rules.allowed("GET", f"market/tick/{one}")]

        self._watch = {"ticks": allowed(ticks), "slow": allowed(slow), "state": state}
        if not self._watch["ticks"] and not self._watch["slow"] and not state:
            self._stop_pushing()
        elif self._pushing is None or self._pushing.done():
            self._pushing = asyncio.create_task(self._push(socket))

    def _stop_pushing(self) -> None:
        if self._pushing is not None:
            self._pushing.cancel()
            self._pushing = None

    async def _push(self, socket: Any) -> None:
        sent: dict[str, bytes] = {}
        quiet = 0.0
        slow_in = 0.0
        try:
            while True:
                spoke = False
                wanted = [("tick", one) for one in self._watch["ticks"]]
                slow_in -= PUSH_SECONDS
                if slow_in <= 0.0:
                    slow_in = SLOW_SECONDS
                    wanted.extend(("tick", one) for one in self._watch["slow"])
                if self._watch["state"]:
                    wanted.append(("state", ""))
                for kind, symbol in wanted:
                    path = f"market/tick/{symbol}" if kind == "tick" else "mt5/state"
                    code, answer = await self._ask("GET", path, [], b"", push=True)
                    key = f"{kind}:{symbol}"
                    if code != 200 or sent.get(key) == answer:
                        continue
                    try:
                        data = json.loads(answer)
                    except ValueError:
                        continue
                    sent[key] = answer
                    message = {"push": kind, "data": data}
                    if kind == "tick":
                        message["symbol"] = symbol
                    await self._send_now(socket, json.dumps(message, separators=(",", ":")))
                    spoke = True
                quiet = 0.0 if spoke else quiet + PUSH_SECONDS
                if quiet >= ALIVE_SECONDS:
                    quiet = 0.0
                    await self._send_now(socket, '{"push":"alive"}')
                await asyncio.sleep(PUSH_SECONDS)
        except ConnectionClosed:
            return

    async def _ask(self, method, path, query, body, push=False) -> tuple[int, bytes]:
        try:
            async with self._slots_for(path, push):
                return await self._core.ask(method, path, query, body)
        except Exception as error:
            logger.warning("Request failed: %s", type(error).__name__)
            return _refusal(500, "connector_failed")

    def _slots_for(self, path: str, push: bool) -> asyncio.Semaphore:
        if push:
            return self._push_slots
        if path == "mt5/trade":
            return self._trade_slots
        if path.startswith(("mt5/footprint/", "mt5/replay-tick")):
            return self._tick_slots
        return self._slots

    async def _tell_status(self, socket: Any) -> None:
        previous = None
        while True:
            status = await self._status()
            if status != previous:
                previous = status
                try:
                    await self._send_now(socket, json.dumps(status))
                except ConnectionClosed:
                    return
                self._failures = 0
                self._report("online", rules.clean_status(status))
            await asyncio.sleep(STATUS_SECONDS)

    async def _status(self) -> dict[str, Any]:
        code, answer = await self._ask("GET", "mt5/state", [], b"")
        try:
            values = json.loads(answer)
            if code == 200:
                account = {key: values["account"].get(key) for key in ACCOUNT}
                return {"version": VERSION, "role": self._role(), "account": account}
            reason = values["detail"]
            if isinstance(reason, dict):
                reason = reason.get("message") or reason.get("code")
        except (ValueError, KeyError, TypeError, AttributeError):
            reason = None
        problem = str(reason or "MT5 is not available")
        return {"version": VERSION, "role": self._role(), "problem": problem}


def _refusal(status: int, code: str) -> tuple[int, bytes]:
    return status, json.dumps({"detail": {"code": code, "message": code}}).encode()
