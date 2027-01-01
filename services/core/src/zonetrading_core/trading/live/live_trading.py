"""MT5 execution and a separate, bounded-rate account stream."""

import asyncio
import hashlib
import ipaddress
import json
import logging
import os
import sqlite3
import threading
import time
from collections import OrderedDict
from contextlib import contextmanager, suppress
from datetime import UTC, datetime
from math import isfinite
from typing import Literal
from urllib.parse import urlsplit
from uuid import uuid4

from fastapi import Depends, Header, HTTPException, Request, WebSocket
from pydantic import BaseModel, Field

from zonetrading_core.accounts.trading_access import require_live_access
from zonetrading_core.accounts.user_sync import _connect as _users_connect
from zonetrading_core.trading.live.live_targets import (
    fit_targets,
    normalize_targets,
    validate_pending_targets,
    validate_targets,
)

try:
    from zonetrading_core.app import runtime_config
except ImportError:
    runtime_config = None  # type: ignore[assignment]

try:
    from zonetrading_core.desktop.share_origins import is_active_share_origin
except ImportError:

    def is_active_share_origin(_origin: str) -> bool:
        return False


_TRADE_MODE_NAMES = {0: "DEMO", 1: "CONTEST", 2: "REAL"}


def _trade_mode_label(account) -> str | None:
    raw = getattr(account, "trade_mode", None)
    if isinstance(raw, int):
        return _TRADE_MODE_NAMES.get(raw)
    if isinstance(raw, str) and raw.upper() in ("DEMO", "CONTEST", "REAL"):
        return raw.upper()
    return None


_orders_lock = threading.Lock()
_orders_connection: tuple[str, sqlite3.Connection] | None = None


@contextmanager
def _orders_db():
    """The order audit and idempotency tables, through one kept connection: every order
    writes here while it holds the terminal, and opening (and above all closing, which
    checkpoints the WAL) a connection each time cost about 30 ms an order."""

    global _orders_connection
    from zonetrading_core.accounts.user_sync import _database_path

    key = str(_database_path())
    with _orders_lock:
        if _orders_connection is None or _orders_connection[0] != key:
            db = _users_connect()
            db.close()  # makes the file and its WAL mode once
            db = sqlite3.connect(key, timeout=10, check_same_thread=False, isolation_level=None)
            db.row_factory = sqlite3.Row
            db.execute("PRAGMA busy_timeout=10000")
            # FULL durability: pre-send PENDING_SEND must survive OS crash/power loss.
            db.execute("PRAGMA synchronous=FULL")
            _init_idempotency_table(db)
            db.execute(_AUDIT_TABLE)
            if _orders_connection is not None:
                _orders_connection[1].close()
            _orders_connection = (key, db)
        db = _orders_connection[1]
        try:
            yield db
            if db.in_transaction:
                db.commit()
        except Exception:
            if db.in_transaction:
                db.rollback()
            raise


def close_orders_db() -> None:
    """Lets go of the kept order connection (tests that remove their database)."""

    global _orders_connection
    with _orders_lock:
        if _orders_connection is not None:
            _orders_connection[1].close()
            _orders_connection = None


_AUDIT_TABLE = """CREATE TABLE IF NOT EXISTS order_audit_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    request_id TEXT NOT NULL,
    login INTEGER NOT NULL,
    server TEXT NOT NULL,
    trade_mode TEXT,
    action TEXT NOT NULL,
    symbol TEXT,
    side TEXT,
    quantity REAL,
    price REAL,
    status TEXT NOT NULL,
    retcode INTEGER,
    ticket TEXT,
    latency_ms INTEGER NOT NULL,
    detail TEXT,
    created_at REAL NOT NULL
)"""


def _record_order_audit(
    *,
    request_id: str,
    login: int,
    server: str,
    trade_mode: str | None,
    action: str,
    symbol: str | None,
    side: str | None,
    quantity: float | None,
    price: float | None,
    status: str,
    retcode: int | None,
    ticket: str | None,
    latency_ms: int,
    detail: str | None = None,
) -> None:
    try:
        with _orders_db() as db:
            db.execute(
                """INSERT INTO order_audit_log(
                    request_id, login, server, trade_mode, action, symbol, side,
                    quantity, price, status, retcode, ticket, latency_ms, detail, created_at
                ) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)""",
                (
                    request_id,
                    login,
                    server,
                    trade_mode,
                    action,
                    symbol,
                    side,
                    quantity,
                    price,
                    status,
                    retcode,
                    ticket,
                    latency_ms,
                    detail,
                    time.time(),
                ),
            )
    except Exception:
        logger.exception("Failed to write order_audit_log for request %s", request_id)


def _request_comment_tag(request_id: str, group: str | None = None) -> str:
    digest = hashlib.sha256(request_id.encode("utf-8")).hexdigest()
    if group:
        # group is <= 8 chars, so "ZoneT g:<8> r:<8>" is <= 27 chars (MT5 limit: 31).
        return f"ZoneT g:{group} r:{digest[:8]}"
    return f"ZoneT r:{digest[:12]}"


def _init_idempotency_table(db) -> None:
    db.execute("""CREATE TABLE IF NOT EXISTS live_order_idempotency (
            request_id TEXT PRIMARY KEY,
            login INTEGER NOT NULL,
            server TEXT NOT NULL,
            signature TEXT NOT NULL,
            status TEXT NOT NULL,
            status_code INTEGER,
            payload_json TEXT,
            error_detail TEXT,
            updated_at REAL NOT NULL
        )""")


def _load_idempotency(request_id: str) -> dict | None:
    try:
        with _orders_db() as db:
            row = db.execute(
                """SELECT request_id, login, server, signature,
                status, status_code, payload_json, error_detail, updated_at
                FROM live_order_idempotency WHERE request_id=?""",
                (request_id,),
            ).fetchone()
            return dict(row) if row is not None else None
    except Exception as error:
        logger.exception("Failed to read live_order_idempotency for %s", request_id)
        raise HTTPException(
            503, "Order idempotency store unavailable; refusing to send order."
        ) from error


def _claim_idempotency(
    *,
    request_id: str,
    login: int,
    server: str,
    signature: str,
) -> tuple[bool, dict | None]:
    """Atomically reserve ``request_id`` across all LiveTrading instances via BEGIN IMMEDIATE.

    Returns ``(True, None)`` only for the single winner that inserted ``PENDING_SEND``.
    All other callers receive ``(False, existing_row)`` and must never call ``order_send``.
    Fail-closed (503) on any SQLite/I/O error.
    """
    try:
        with _orders_db() as db:
            db.execute("BEGIN IMMEDIATE")
            try:
                cursor = db.execute(
                    """INSERT OR IGNORE INTO live_order_idempotency(
                        request_id, login, server, signature, status, status_code,
                        payload_json, error_detail, updated_at
                    ) VALUES(?,?,?,?,?,?,?,?,?)""",
                    (
                        request_id,
                        login,
                        server,
                        signature,
                        "PENDING_SEND",
                        502,
                        None,
                        "MT5 result unknown; check positions before retrying.",
                        time.time(),
                    ),
                )
                if cursor.rowcount == 1:
                    db.execute("COMMIT")
                    return True, None
                row = db.execute(
                    """SELECT request_id, login, server, signature,
                    status, status_code, payload_json, error_detail, updated_at
                    FROM live_order_idempotency WHERE request_id=?""",
                    (request_id,),
                ).fetchone()
                db.execute("COMMIT")
                return False, dict(row) if row is not None else None
            except Exception:
                with suppress(Exception):
                    db.execute("ROLLBACK")
                raise
    except HTTPException:
        raise
    except Exception as error:
        logger.exception("Failed to atomically claim live_order_idempotency for %s", request_id)
        raise HTTPException(
            503, "Order idempotency store unavailable; order was not sent."
        ) from error


def _save_idempotency(
    *,
    request_id: str,
    login: int,
    server: str,
    signature: str,
    status: str,
    status_code: int | None = None,
    payload: dict | None = None,
    error_detail: str | None = None,
    strict: bool = True,
) -> None:
    try:
        with _orders_db() as db:
            db.execute("BEGIN IMMEDIATE")
            try:
                db.execute(
                    """INSERT INTO live_order_idempotency(
                        request_id, login, server, signature, status, status_code,
                        payload_json, error_detail, updated_at
                    ) VALUES(?,?,?,?,?,?,?,?,?)
                    ON CONFLICT(request_id) DO UPDATE SET
                        status=excluded.status,
                        status_code=excluded.status_code,
                        payload_json=excluded.payload_json,
                        error_detail=excluded.error_detail,
                        updated_at=excluded.updated_at""",
                    (
                        request_id,
                        login,
                        server,
                        signature,
                        status,
                        status_code,
                        json.dumps(payload) if payload is not None else None,
                        error_detail,
                        time.time(),
                    ),
                )
                db.execute("COMMIT")
            except Exception:
                with suppress(Exception):
                    db.execute("ROLLBACK")
                raise
    except Exception as error:
        logger.exception("Failed to write live_order_idempotency for %s", request_id)
        if strict:
            raise HTTPException(
                503, "Order idempotency store unavailable; order was not sent."
            ) from error


def _side_matches_position(m, pos, side: str | None) -> bool:
    if side is None or not hasattr(pos, "type"):
        return True
    expected = (
        getattr(m, "POSITION_TYPE_BUY", 0) if side == "BUY" else getattr(m, "POSITION_TYPE_SELL", 1)
    )
    return int(pos.type) == int(expected)


def _side_matches_pending(m, order, side: str | None, kind: str | None) -> bool:
    if side is None or not hasattr(order, "type"):
        return True
    otype = int(order.type)
    if kind == "LIMIT":
        expected = (
            getattr(m, "ORDER_TYPE_BUY_LIMIT", 2)
            if side == "BUY"
            else getattr(m, "ORDER_TYPE_SELL_LIMIT", 3)
        )
        return otype == int(expected)
    if kind == "STOP":
        expected = (
            getattr(m, "ORDER_TYPE_BUY_STOP", 4)
            if side == "BUY"
            else getattr(m, "ORDER_TYPE_SELL_STOP", 5)
        )
        return otype == int(expected)
    allowed = (
        (getattr(m, "ORDER_TYPE_BUY_LIMIT", 2), getattr(m, "ORDER_TYPE_BUY_STOP", 4))
        if side == "BUY"
        else (getattr(m, "ORDER_TYPE_SELL_LIMIT", 3), getattr(m, "ORDER_TYPE_SELL_STOP", 5))
    )
    return otype in {int(v) for v in allowed}


def _side_matches_deal(m, deal, side: str | None) -> bool:
    if side is None or not hasattr(deal, "type"):
        return True
    expected = (
        getattr(m, "ORDER_TYPE_BUY", 0) if side == "BUY" else getattr(m, "ORDER_TYPE_SELL", 1)
    )
    return int(deal.type) == int(expected)


def _reconcile_uncertain_place(
    m, symbol: str, comment: str, body, send_epoch: float
) -> dict | None:
    """After an uncertain order_send, check MT5 for a unique matching order, position, or deal.

    Matches exact per-request comment tag, symbol, magic, side/type, volume (`0 < vol <= req`),
    and timestamp. Refuses to reconcile (returns None) if multiple candidates match.
    """
    requested = float(body.quantity or 0)
    pos_matches: list[dict] = []
    try:
        positions = m.positions_get(symbol=symbol) or ()
    except Exception:
        try:
            positions = m.positions_get() or ()
        except Exception:
            positions = ()
    for pos in positions:
        vol = float(getattr(pos, "volume", 0))
        if (
            getattr(pos, "symbol", None) == symbol
            and getattr(pos, "comment", "") == comment
            and int(getattr(pos, "magic", 2601029)) == 2601029
            and _side_matches_position(m, pos, body.side)
            and vol > 0
            and (requested <= 0 or vol <= requested + 1e-6)
            and float(getattr(pos, "time", 0)) >= send_epoch - 5
        ):
            is_partial = requested > 0 and vol < requested - 1e-6
            retcode = int(
                getattr(m, "TRADE_RETCODE_DONE_PARTIAL", 10010)
                if is_partial
                else getattr(m, "TRADE_RETCODE_DONE", 10009)
            )
            pos_matches.append(
                {
                    "requestId": body.requestId,
                    "retcode": retcode,
                    "order": str(getattr(pos, "ticket", "0")),
                    "deal": "0",
                    "volume": vol,
                    "price": float(getattr(pos, "price_open", body.price or 0)),
                    "comment": (
                        "Reconciled partial fill after uncertain send"
                        if is_partial
                        else "Reconciled after uncertain send"
                    ),
                }
            )
    if len(pos_matches) == 1:
        return pos_matches[0]
    if len(pos_matches) > 1:
        logger.warning(
            "Ambiguous reconciliation for %s: %d matching positions",
            body.requestId,
            len(pos_matches),
        )
        return None

    order_matches: list[dict] = []
    try:
        orders = m.orders_get(symbol=symbol) or ()
    except Exception:
        try:
            orders = m.orders_get() or ()
        except Exception:
            orders = ()
    for order in orders:
        vol = float(getattr(order, "volume_current", 0))
        if (
            getattr(order, "symbol", None) == symbol
            and getattr(order, "comment", "") == comment
            and int(getattr(order, "magic", 2601029)) == 2601029
            and _side_matches_pending(m, order, body.side, body.kind)
            and vol > 0
            and (requested <= 0 or vol <= requested + 1e-6)
            and float(getattr(order, "time_setup", 0)) >= send_epoch - 5
        ):
            order_matches.append(
                {
                    "requestId": body.requestId,
                    "retcode": int(getattr(m, "TRADE_RETCODE_PLACED", 10008)),
                    "order": str(getattr(order, "ticket", "0")),
                    "deal": "0",
                    "volume": vol,
                    "price": float(getattr(order, "price_open", body.price or 0)),
                    "comment": "Reconciled after uncertain send",
                }
            )
    if len(order_matches) == 1:
        return order_matches[0]
    if len(order_matches) > 1:
        logger.warning(
            "Ambiguous reconciliation for %s: %d matching pending orders",
            body.requestId,
            len(order_matches),
        )
        return None

    history_deals = getattr(m, "history_deals_get", None)
    if callable(history_deals):
        deal_matches: list[dict] = []
        try:
            start = datetime.fromtimestamp(max(0.0, send_epoch - 60), tz=UTC)
            end = datetime.fromtimestamp(time.time() + 60, tz=UTC)
            deals = history_deals(start, end) or ()
        except Exception:
            deals = ()
        for deal in deals:
            vol = float(getattr(deal, "volume", 0))
            if (
                getattr(deal, "symbol", None) == symbol
                and getattr(deal, "comment", "") == comment
                and int(getattr(deal, "magic", 2601029)) == 2601029
                and _side_matches_deal(m, deal, body.side)
                and vol > 0
                and (requested <= 0 or vol <= requested + 1e-6)
                and float(getattr(deal, "time", 0)) >= send_epoch - 5
            ):
                is_partial = requested > 0 and vol < requested - 1e-6
                retcode = int(
                    getattr(m, "TRADE_RETCODE_DONE_PARTIAL", 10010)
                    if is_partial
                    else getattr(m, "TRADE_RETCODE_DONE", 10009)
                )
                deal_matches.append(
                    {
                        "requestId": body.requestId,
                        "retcode": retcode,
                        "order": str(getattr(deal, "order", getattr(deal, "position_id", "0"))),
                        "deal": str(getattr(deal, "ticket", "0")),
                        "volume": vol,
                        "price": float(getattr(deal, "price", body.price or 0)),
                        "comment": "Reconciled from broker deal history",
                    }
                )
        if len(deal_matches) == 1:
            return deal_matches[0]
        if len(deal_matches) > 1:
            logger.warning(
                "Ambiguous reconciliation for %s: %d matching deals",
                body.requestId,
                len(deal_matches),
            )
            return None
    return None


logger = logging.getLogger("MT5_Bridge")
TAILSCALE_NETWORKS = (
    ipaddress.ip_network("100.64.0.0/10"),
    ipaddress.ip_network("fd7a:115c:a1e0::/48"),
)


def trading_block_reason(account, terminal):
    """Why this MT5 account cannot trade through the Python API, or None."""
    if not getattr(account, "trade_allowed", False):
        return "Trading is disabled for this MT5 account."
    if not getattr(account, "trade_expert", False):
        return "Algorithmic trading is disabled for this account."
    if not getattr(terminal, "trade_allowed", False):
        return "Enable Algo Trading in the MT5 terminal."
    if getattr(terminal, "tradeapi_disabled", True):
        return "Allow external Python trading in MT5: Tools → Options → Expert Advisors."
    return None


class PartialTargetInput(BaseModel):
    id: str = Field(min_length=1, max_length=80)
    price: float = Field(gt=0, allow_inf_nan=False)
    quantity: float = Field(gt=0, allow_inf_nan=False)


class TradeInput(BaseModel):
    requestId: str = Field(min_length=8, max_length=80)
    login: int = Field(gt=0)
    server: str = Field(min_length=1, max_length=160)
    action: Literal[
        "place",
        "close",
        "modify-position",
        "modify-order",
        "cancel",
        "set-targets",
        "set-be-trigger",
        "sweep",
        "enable-fast",
    ]
    symbol: str | None = Field(default=None, max_length=80)
    tradeSymbol: str | None = Field(default=None, min_length=1, max_length=64)
    side: Literal["BUY", "SELL"] | None = None
    kind: Literal["MARKET", "LIMIT", "STOP"] = "MARKET"
    ticket: int | None = Field(default=None, gt=0)
    quantity: float | None = Field(default=None, gt=0, allow_inf_nan=False)
    price: float | None = Field(default=None, gt=0, allow_inf_nan=False)
    stopLoss: float | None = Field(default=None, ge=0, allow_inf_nan=False)
    takeProfit: float | None = Field(default=None, ge=0, allow_inf_nan=False)
    targets: list[PartialTargetInput] | None = Field(default=None, max_length=8)
    breakEvenTrigger: float | None = Field(default=None, gt=0, allow_inf_nan=False)
    # Optional grid/cluster tag; stored in the MT5 comment as "ZoneT g:<group>" (<= 31 chars).
    group: str | None = Field(default=None, pattern=r"^[A-Za-z0-9]{1,8}$")
    expectedTradeMode: Literal["DEMO", "CONTEST", "REAL"] | None = None
    # "sweep": many positions closed (or pending orders cancelled, with cancel) together.
    tickets: list[int] | None = Field(default=None, max_length=200)
    cancel: bool = False


def check_origin(origin):
    if not origin:
        return
    if is_active_share_origin(origin):
        return
    configured_origins = {
        value.strip().rstrip("/").lower()
        for name in ("OPENCHARTS_ALLOWED_ORIGINS", "ZONETRADING_ALLOWED_ORIGINS")
        for value in os.getenv(name, "").split(",")
        if value.strip()
    }
    if origin.rstrip("/").lower() in configured_origins:
        return
    hostname = (urlsplit(origin).hostname or "").lower()
    if hostname in ("localhost", "127.0.0.1", "::1"):
        return
    try:
        address = ipaddress.ip_address(hostname or "")
    except ValueError:
        address = None
    if hostname.endswith(".ts.net"):
        return
    if address is None or not any(address in network for network in TAILSCALE_NETWORKS):
        raise HTTPException(
            403,
            "Trading requests must originate from the local terminal UI, "
            "Tailscale, or this server's active Share URL.",
        )


class LiveTrading:
    def __init__(self, mt5, lock, ensure, resolve, account_payload, position_payload, iso):
        self.mt5, self.lock, self.ensure, self.resolve = mt5, lock, ensure, resolve
        self.account_payload, self.position_payload, self.iso = (
            account_payload,
            position_payload,
            iso,
        )
        self.cached = None
        self.cached_at = 0
        self.results = OrderedDict()
        self.targets, self.pending_targets = self._load_partial_targets()
        self.break_even_triggers = self._load_break_even_triggers()

    @staticmethod
    def _break_even_storage_path():
        return runtime_config.breakeven_triggers_path()

    def _partial_targets_storage_path(self):
        return self._break_even_storage_path().with_name("partial_targets.json")

    def _load_partial_targets(self):
        try:
            path = self._partial_targets_storage_path()
            raw = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
        except Exception:
            logger.exception("Could not load saved partial TP targets")
            return {}, {}
        if not isinstance(raw, dict):
            return {}, {}
        targets = {}
        for entry in raw.get("targets", []):
            if not isinstance(entry, dict):
                continue
            try:
                key = (int(entry["login"]), str(entry["server"]), int(entry["ticket"]))
                levels = normalize_targets(entry.get("levels", []))
                if levels:
                    targets[key] = levels
            except (KeyError, TypeError, ValueError):
                continue
        pending = {}
        for entry in raw.get("pending", []):
            if not isinstance(entry, dict):
                continue
            try:
                key = (int(entry["login"]), str(entry["server"]), int(entry["ticket"]))
                levels = normalize_targets(entry.get("targets", []))
                if levels:
                    pending[key] = {
                        "symbol": str(entry["symbol"]),
                        "position_type": int(entry["position_type"]),
                        "volume": float(entry["volume"]),
                        "targets": levels,
                        "created": float(entry.get("created", time.time())),
                    }
            except (KeyError, TypeError, ValueError):
                continue
        return targets, pending

    def _save_partial_targets(self):
        try:
            path = self._partial_targets_storage_path()
            temp_path = path.with_suffix(".json.tmp")
            payload = {
                "targets": [
                    {"login": k[0], "server": k[1], "ticket": k[2], "levels": v}
                    for k, v in self.targets.items()
                    if v
                ],
                "pending": [
                    {"login": k[0], "server": k[1], "ticket": k[2], **v}
                    for k, v in self.pending_targets.items()
                    if v.get("targets")
                ],
            }
            temp_path.write_text(json.dumps(payload, separators=(",", ":")), encoding="utf-8")
            os.replace(temp_path, path)
        except Exception:
            logger.exception("Could not save partial TP targets")

    def _load_break_even_triggers(self):
        path = self._break_even_storage_path()
        try:
            entries = json.loads(path.read_text(encoding="utf-8")) if path.exists() else []
        except (OSError, json.JSONDecodeError):
            logger.exception("Could not load saved break-even trigger lines from %s", path)
            return {}
        triggers = {}
        if not isinstance(entries, list):
            raise ValueError(f"Invalid break-even trigger data in {path}")
        for entry in entries:
            if not isinstance(entry, dict):
                continue
            if entry.get("origin") != "user":
                continue
            try:
                key = (int(entry["login"]), str(entry["server"]), int(entry["ticket"]))
                price = entry.get("price")
                if price is not None and (
                    not isinstance(price, (int, float)) or not isfinite(price) or price <= 0
                ):
                    continue
                triggers[key] = {
                    "price": float(price) if price is not None else None,
                    "symbol": str(entry["symbol"]),
                    "side": str(entry["side"]),
                    "entry": float(entry["entry"]),
                    "quantity": float(entry["quantity"]),
                    "created": float(entry["created"]),
                    "status": (
                        "retry"
                        if entry.get("status") == "executing"
                        else entry.get("status", "active")
                    ),
                    "retryAfter": float(entry.get("retryAfter", 0)),
                    "error": entry.get("error"),
                }
            except (KeyError, TypeError, ValueError):
                logger.warning("Ignoring malformed saved break-even trigger entry.")
        return triggers

    def _save_break_even_triggers(self):
        path = self._break_even_storage_path()
        temp_path = path.with_suffix(".json.tmp")
        entries = [
            {"login": key[0], "server": key[1], "ticket": key[2], "origin": "user", **value}
            for key, value in self.break_even_triggers.items()
        ]
        try:
            temp_path.write_text(json.dumps(entries, separators=(",", ":")), encoding="utf-8")
            os.replace(temp_path, path)
        except OSError:
            logger.exception("Could not save break-even trigger lines to %s", path)
            raise

    def _promote_pending_break_even_triggers(self, prefix, position_rows, order_rows):
        pending_tickets = {int(order.ticket) for order in order_rows}
        changed = False
        for key, trigger in list(self.break_even_triggers.items()):
            if (
                key[:2] != prefix
                or key[2] in pending_tickets
                or trigger["status"] not in ("active", "retry")
            ):
                continue
            if any(int(position.ticket) == key[2] for position in position_rows):
                continue
            sign = 1 if trigger["side"] == "BUY" else -1
            candidates = [
                position
                for position in position_rows
                if (*prefix, int(position.ticket)) not in self.break_even_triggers
                and position.symbol == trigger["symbol"]
                and (1 if position.type == self.mt5.POSITION_TYPE_BUY else -1) == sign
                and float(position.volume) <= trigger["quantity"] + 1e-8
                and float(position.time) >= trigger["created"] - 2
            ]
            match = min(
                candidates,
                key=lambda position: abs(float(position.time) - trigger["created"]),
                default=None,
            )
            if match is not None:
                new_key = (*prefix, int(match.ticket))
                self.break_even_triggers[new_key] = {
                    **trigger,
                    "side": "BUY" if sign == 1 else "SELL",
                    "entry": float(match.price_open),
                    "quantity": float(match.volume),
                }
                self.break_even_triggers.pop(key, None)
                changed = True
        if changed:
            self._save_break_even_triggers()

    def _decorate_break_even(self, account, position_rows, positions, order_rows, orders):
        prefix = (int(account.login), str(account.server))
        self._promote_pending_break_even_triggers(prefix, position_rows, order_rows)
        active = set()
        changed = False
        for row, payload in zip(position_rows, positions, strict=True):
            key = (*prefix, int(row.ticket))
            active.add(key)
            trigger = self.break_even_triggers.get(key)
            if trigger is None:
                continue
            payload["breakEvenTrigger"] = trigger["price"]
            payload["breakEvenTriggerStatus"] = trigger["status"]
            payload["breakEvenTriggerError"] = trigger.get("error")
        for row, payload in zip(order_rows, orders, strict=True):
            key = (*prefix, int(row.ticket))
            active.add(key)
            trigger = self.break_even_triggers.get(key)
            if trigger is None:
                continue
            payload["breakEvenTrigger"] = trigger["price"]
            payload["breakEvenTriggerStatus"] = trigger["status"]
            payload["breakEvenTriggerError"] = trigger.get("error")
        for key in list(self.break_even_triggers):
            if key[:2] == prefix and key not in active:
                self.break_even_triggers.pop(key, None)
                changed = True
        if changed:
            self._save_break_even_triggers()
        return positions, orders

    def _promote_pending_targets(self, prefix, position_rows, order_rows):
        """Promote pending Limit/Stop partial TPs only after the order fills into a position.

        While the pending order is still open in ``order_rows``, its partial TPs are NEVER
        triggered, migrated, or deleted even if market price touches a TP level before fill.
        """
        pending_tickets = {int(order.ticket) for order in order_rows}
        pos_by_ticket = {int(pos.ticket): pos for pos in position_rows}
        changed = False
        for key, plan in list(self.pending_targets.items()):
            if key[:2] != prefix:
                continue
            # Pending order is still active/unfilled on MT5: preserve its partial TP config.
            if key[2] in pending_tickets:
                continue
            # Pending order disappeared from order_rows: either filled or cancelled/expired.
            match = pos_by_ticket.get(key[2])
            if match is None:
                candidates = [
                    pos
                    for pos in position_rows
                    if (*prefix, int(pos.ticket)) not in self.targets
                    and pos.symbol == plan["symbol"]
                    and int(pos.type) == int(plan["position_type"])
                    and float(pos.time) >= float(plan["created"]) - 2
                ]
                exact_vol = [
                    pos
                    for pos in candidates
                    if abs(float(pos.volume) - float(plan["volume"])) <= 1e-8
                ]
                pool = exact_vol or candidates
                match = min(
                    pool,
                    key=lambda pos: abs(float(pos.time) - float(plan["created"])),
                    default=None,
                )
            if match is not None:
                levels = normalize_targets(plan.get("targets", []))
                info = self.mt5.symbol_info(match.symbol)
                if info and levels:
                    levels = fit_targets(levels, float(match.volume), info, match.type)
                if levels:
                    self.targets[(*prefix, int(match.ticket))] = levels
                self.pending_targets.pop(key, None)
                changed = True
            else:
                # Pending order was cancelled or expired without filling.
                self.pending_targets.pop(key, None)
                changed = True
        if changed:
            self._save_partial_targets()
        return changed

    def _decorate_targets(self, account, positions, rows, order_rows=None):
        prefix = (int(account.login), str(account.server))
        existing = {int(row.ticket): row for row in rows}
        if order_rows is None:
            order_rows = self.mt5.orders_get() or ()
        self._promote_pending_targets(prefix, rows, order_rows)
        changed = False
        for key in list(self.targets):
            if key[:2] != prefix:
                continue
            position = existing.get(key[2])
            if position is None:
                self.targets.pop(key, None)
                changed = True
            elif not any(target["status"] == "executing" for target in self.targets[key]):
                info = self.mt5.symbol_info(position.symbol)
                if info:
                    fitted = fit_targets(
                        self.targets[key], float(position.volume), info, position.type
                    )
                    if fitted != self.targets[key]:
                        self.targets[key] = fitted
                        changed = True
        if changed:
            self._save_partial_targets()
        for position in positions:
            levels = self.targets.get((*prefix, int(position["id"])), [])
            position["partialTakeProfits"] = [
                {key: value for key, value in target.items() if key != "requestId"}
                for target in levels
            ]
        return positions

    def orders(self, prefix=None, rows=None):
        rows = self.mt5.orders_get() if rows is None else rows
        if rows is None:
            raise HTTPException(503, "MT5 pending orders unavailable.")
        if prefix is None:
            account = self.mt5.account_info()
            prefix = (int(account.login), str(account.server)) if account is not None else None
        kinds = {
            2: ("BUY", "LIMIT"),
            3: ("SELL", "LIMIT"),
            4: ("BUY", "STOP"),
            5: ("SELL", "STOP"),
            6: ("BUY", "STOP_LIMIT"),
            7: ("SELL", "STOP_LIMIT"),
        }
        return [
            {
                "id": str(row.ticket),
                "symbolName": row.symbol,
                "side": kinds.get(row.type, ("BUY", "UNKNOWN"))[0],
                "type": kinds.get(row.type, ("BUY", "UNKNOWN"))[1],
                "status": "PENDING",
                "quantity": float(row.volume_current),
                "price": float(row.price_open),
                "stopPrice": float(row.price_open) if row.type in (4, 5, 6, 7) else None,
                "stopLoss": float(row.sl) or None,
                "takeProfit": float(row.tp) or None,
                "comment": str(getattr(row, "comment", "") or "") or None,
                "partialTakeProfits": [
                    {key: value for key, value in target.items() if key != "requestId"}
                    for target in (
                        self.pending_targets.get((*prefix, int(row.ticket)), {}).get("targets", [])
                        if prefix
                        else []
                    )
                ],
                "createdAt": self.iso(row.time_setup),
            }
            for row in rows
        ]

    def _snapshot(self):
        info = self.mt5.account_info()
        rows = self.mt5.positions_get()
        if info is None or rows is None:
            raise HTTPException(503, "MT5 account / positions unavailable.")
        account = self.account_payload(info)
        terminal = self.mt5.terminal_info()
        account["tradingDisabledReason"] = trading_block_reason(info, terminal)
        account["tradingAllowed"] = account["tradingDisabledReason"] is None
        from zonetrading_core.trading.live.live_trading_bulk import fast_ready

        # Whether many tickets close at once (the fast-close EA runs) or one by one.
        account["fastTrade"] = fast_ready(self)
        order_rows = self.mt5.orders_get()
        if order_rows is None:
            raise HTTPException(503, "MT5 pending orders unavailable.")
        positions = self._decorate_targets(info, self.position_payload(rows), rows, order_rows)
        orders = self.orders((int(info.login), str(info.server)), order_rows)
        positions, orders = self._decorate_break_even(info, rows, positions, order_rows, orders)
        return {
            "eventType": "TradingSnapshot",
            "asOf": int(time.time() * 1000),
            "account": account,
            "positions": positions,
            "orders": orders,
        }

    def snapshot(self):
        if self.cached is not None and time.monotonic() - self.cached_at < 0.3:
            return self.cached
        with self.lock.background():
            self.ensure()
            self.cached = self._snapshot()
            self.cached_at = time.monotonic()
            return self.cached

    def _quantity(self, quantity, info):
        if (
            quantity is None
            or not isfinite(quantity)
            or not info.volume_min - 1e-9 <= quantity <= info.volume_max + 1e-9
            or abs(quantity / info.volume_step - round(quantity / info.volume_step)) > 1e-6
        ):
            raise HTTPException(
                400,
                f"Volume must be {info.volume_min}–{info.volume_max} lots "
                f"in steps of {info.volume_step}.",
            )

    def _price(self, price, info):
        step = info.trade_tick_size or info.point
        if (
            price is None
            or not isfinite(price)
            or price <= 0
            or abs(price / step - round(price / step)) > 1e-5
        ):
            raise HTTPException(400, f"Price must be positive and follow tick size {step}.")

    def _brackets(self, request, reference, buy, info):
        sign = 1 if buy else -1
        distance = getattr(info, "trade_stops_level", 0) * info.point
        for field, direction in (("sl", -1), ("tp", 1)):
            value = request.get(field, 0)
            if not value:
                continue
            self._price(value, info)
            if (value - reference) * sign * direction <= 0 or abs(
                value - reference
            ) < distance - 1e-9:
                raise HTTPException(
                    400,
                    f"{field.upper()} is on the wrong side or within "
                    "the broker's minimum stop distance.",
                )

    @staticmethod
    def _snap_prices(body, info):
        """Prices on the broker's own tick. A chart from another source (OANDA's gold has
        three decimals, IC Markets' two) or a dragged line gives prices between ticks; the
        nearest tick is what MT5 takes, so they are rounded instead of refused."""
        step = getattr(info, "trade_tick_size", 0) or getattr(info, "point", 0)
        if not step or step <= 0:
            return
        digits = max(0, int(getattr(info, "digits", 8) or 0))

        def snap(value):
            if value is None or not isfinite(value) or value <= 0:
                return value
            return round(round(value / step) * step, digits)

        for name in ("price", "stopLoss", "takeProfit", "breakEvenTrigger"):
            if name in body.model_fields_set and getattr(body, name, None) is not None:
                setattr(body, name, snap(getattr(body, name)))
        for target in getattr(body, "targets", None) or []:
            if getattr(target, "price", None) is not None:
                target.price = snap(target.price)

    @staticmethod
    def _live_quote(m, symbol):
        """The symbol and its current tick, adding it to Market Watch first when it is
        hidden there: MT5 sends no prices for a symbol that is not in Market Watch."""
        info, quote = m.symbol_info(symbol), m.symbol_info_tick(symbol)
        hidden = not getattr(info, "visible", True) or quote is None or quote.bid <= 0
        select = getattr(m, "symbol_select", None)
        if info is not None and hidden and select is not None:
            if select(symbol, True):
                for _ in range(20):
                    quote = m.symbol_info_tick(symbol)
                    if quote is not None and quote.bid > 0:
                        break
                    time.sleep(0.05)
                info = m.symbol_info(symbol)
        return info, quote

    def _order_lock(self):
        """The terminal's lock at the front of the queue, where the lock has one."""

        foreground = getattr(self.lock, "foreground", None)
        return foreground() if callable(foreground) else self.lock

    def execute(self, body: TradeInput):
        if body.action in ("sweep", "enable-fast"):
            from zonetrading_core.trading.live import live_trading_bulk

            if body.action == "sweep":
                return live_trading_bulk.sweep(self, body)
            return live_trading_bulk.enable(self, body)
        signature = json.dumps(body.model_dump(exclude_unset=True), sort_keys=True)
        # Serialize all account checks and sends. A repeated request ID can
        # never execute twice, including after an uncertain broker response.
        # Foreground, as the price reads are: at the normal priority an order waited behind
        # up to eight of them (or a quarter second) before it reached the terminal.
        with self._order_lock():
            previous = self.results.get(body.requestId)
            if previous:
                if previous[0] != signature:
                    raise HTTPException(409, "Request ID was already used for a different trade.")
                if isinstance(previous[1], HTTPException):
                    if not (previous[1].status_code == 502 and body.action == "place"):
                        raise previous[1]
                else:
                    return previous[1]
            persisted = _load_idempotency(body.requestId)
            if persisted is not None:
                if (
                    persisted["signature"] != signature
                    or int(persisted["login"]) != body.login
                    or str(persisted["server"]) != body.server
                ):
                    raise HTTPException(409, "Request ID was already used for a different trade.")
                if persisted["status"] == "ok" and persisted["payload_json"]:
                    payload = json.loads(persisted["payload_json"])
                    self.results[body.requestId] = (signature, payload)
                    return payload
                if persisted["status"] in ("unknown", "PENDING_SEND") and body.action == "place":
                    with suppress(Exception):
                        self.ensure()
                        acct = self.mt5.account_info()
                        if (
                            acct is not None
                            and int(acct.login) == body.login
                            and str(acct.server) == body.server
                            and body.symbol
                        ):
                            comment_tag = _request_comment_tag(body.requestId, body.group)
                            reconciled = _reconcile_uncertain_place(
                                self.mt5,
                                body.symbol,
                                comment_tag,
                                body,
                                float(persisted.get("updated_at") or time.time()) - 60.0,
                            )
                            if reconciled is not None:
                                _save_idempotency(
                                    request_id=body.requestId,
                                    login=body.login,
                                    server=body.server,
                                    signature=signature,
                                    status="ok",
                                    status_code=200,
                                    payload=reconciled,
                                    strict=False,
                                )
                                self.results[body.requestId] = (signature, reconciled)
                                return reconciled
                status_code = int(persisted["status_code"] or 502)
                detail = (
                    persisted["error_detail"]
                    or "MT5 result unknown; check positions before retrying."
                )
                err = HTTPException(status_code, detail)
                self.results[body.requestId] = (signature, err)
                raise err
            self.ensure()
            account = self.mt5.account_info()
            if (
                account is None
                or int(account.login) != body.login
                or str(account.server) != body.server
            ):
                raise HTTPException(409, "MT5 account changed. Refresh the account before trading.")
            actual_trade_mode = _trade_mode_label(account)
            if (
                body.expectedTradeMode is not None
                and actual_trade_mode is not None
                and body.expectedTradeMode != actual_trade_mode
            ):
                raise HTTPException(
                    409,
                    f"MT5 account trade mode changed (expected {body.expectedTradeMode}, "
                    f"got {actual_trade_mode}). Review the order again.",
                )
            terminal = self.mt5.terminal_info()
            blocked = trading_block_reason(account, terminal)
            if blocked is not None:
                # Name the exact cause: a broker-side block (trade_expert) cannot be
                # fixed in the terminal, unlike the Algo Trading / Python API switches.
                raise HTTPException(403, blocked)
            m = self.mt5
            original = None
            found_in_orders = False
            if body.action in ("close", "modify-position", "set-targets", "set-be-trigger"):
                rows = m.positions_get(ticket=body.ticket) if body.ticket else ()
                if not rows and body.action in ("set-targets", "set-be-trigger"):
                    rows = m.orders_get(ticket=body.ticket) if body.ticket else ()
                    found_in_orders = bool(rows)
                if not rows:
                    raise HTTPException(404, "Position or pending order no longer exists.")
                original = rows[0]
            elif body.action in ("cancel", "modify-order"):
                rows = m.orders_get(ticket=body.ticket) if body.ticket else ()
                if not rows:
                    raise HTTPException(404, "Pending order no longer exists.")
                original = rows[0]
            symbol = original.symbol if original else self.resolve(body.symbol or "")
            info, quote = self._live_quote(m, symbol)
            if info is None or quote is None or quote.bid <= 0 or quote.ask < quote.bid:
                raise HTTPException(503, "Current MT5 Bid/Ask unavailable.")
            self._snap_prices(body, info)
            if body.action == "set-be-trigger":
                pending = bool(m.orders_get(ticket=body.ticket))
                is_buy = original.type in (
                    m.ORDER_TYPE_BUY,
                    m.ORDER_TYPE_BUY_LIMIT,
                    m.ORDER_TYPE_BUY_STOP,
                    getattr(m, "ORDER_TYPE_BUY_STOP_LIMIT", -1),
                )
                side = "BUY" if is_buy else "SELL"
                entry = float(original.price_open)
                key = (body.login, body.server, int(original.ticket))
                if body.breakEvenTrigger is None:
                    self.break_even_triggers[key] = {
                        "price": None,
                        "symbol": symbol,
                        "side": side,
                        "entry": entry,
                        "quantity": float(original.volume_current if pending else original.volume),
                        "created": float(original.time_setup if pending else original.time),
                        "status": "disabled",
                        "retryAfter": 0,
                    }
                else:
                    self._price(body.breakEvenTrigger, info)
                    sign = 1 if is_buy else -1
                    if (body.breakEvenTrigger - entry) * sign <= 0:
                        raise HTTPException(
                            400, "BE trigger must be beyond the entry in the profitable direction."
                        )
                    self.break_even_triggers[key] = {
                        "price": float(body.breakEvenTrigger),
                        "symbol": symbol,
                        "side": side,
                        "entry": entry,
                        "quantity": float(original.volume_current if pending else original.volume),
                        "created": float(original.time_setup if pending else original.time),
                        "status": "active",
                        "retryAfter": 0,
                    }
                self._save_break_even_triggers()
                self.cached = None
                payload = {
                    "requestId": body.requestId,
                    "retcode": 0,
                    "order": str(original.ticket),
                    "deal": "0",
                    "volume": 0,
                    "price": body.breakEvenTrigger or 0,
                    "comment": "BE trigger saved.",
                }
                self.results[body.requestId] = (signature, payload)
                while len(self.results) > 512:
                    self.results.popitem(last=False)
                return payload
            is_pending_target = (
                body.action == "set-targets" and original is not None and found_in_orders
            )
            target_key = (
                (body.login, body.server, int(original.ticket))
                if original
                and body.action in ("close", "modify-position", "set-targets")
                and not is_pending_target
                else None
            )
            planned = None
            if body.targets is not None:
                if body.action not in ("place", "modify-position", "modify-order", "set-targets"):
                    raise HTTPException(400, "Partial TP is not supported for this action.")
                if body.action == "modify-position" and target_key is None:
                    raise HTTPException(400, "Partial TP belongs to an open position.")
                if body.action == "set-targets" and target_key is None and not is_pending_target:
                    raise HTTPException(400, "Partial TP belongs to an open position or order.")
                if target_key and any(
                    target["status"] == "executing" for target in self.targets.get(target_key, [])
                ):
                    raise HTTPException(409, "A TP is executing. Wait for the position update.")
                final_tp = (
                    (body.takeProfit or 0.0)
                    if body.action == "place"
                    else (
                        (body.takeProfit or 0.0)
                        if "takeProfit" in body.model_fields_set
                        else float(original.tp)
                    )
                )
                if body.action in ("modify-position", "set-targets") and not is_pending_target:
                    planned = validate_targets(body.targets, original, info, quote, final_tp)
                elif is_pending_target or body.action == "modify-order":
                    side_sign = 1 if original.type in (2, 4, 6) else -1
                    entry_px = (
                        float(body.price)
                        if body.action == "modify-order" and body.price
                        else float(original.price_open)
                    )
                    planned = validate_pending_targets(
                        body.targets,
                        side_sign,
                        entry_px,
                        float(original.volume_current),
                        info,
                        final_tp,
                    )
                elif body.action == "place":
                    if body.side is None:
                        raise HTTPException(400, "Choose Buy or Sell.")
                    side_sign = 1 if body.side == "BUY" else -1
                    entry_px = (
                        (quote.bid if side_sign == 1 else quote.ask)
                        if body.kind == "MARKET"
                        else float(body.price or 0.0)
                    )
                    planned = validate_pending_targets(
                        body.targets,
                        side_sign,
                        entry_px,
                        float(body.quantity or 0.0),
                        info,
                        final_tp,
                    )
            if body.action == "set-targets":
                if is_pending_target:
                    pending_key = (body.login, body.server, int(original.ticket))
                    if planned:
                        self.pending_targets[pending_key] = {
                            "symbol": original.symbol,
                            "position_type": (
                                m.POSITION_TYPE_BUY
                                if original.type in (2, 4, 6)
                                else m.POSITION_TYPE_SELL
                            ),
                            "volume": float(original.volume_current),
                            "targets": planned,
                            "created": time.time(),
                        }
                    else:
                        self.pending_targets.pop(pending_key, None)
                else:
                    if planned:
                        self.targets[target_key] = planned
                    else:
                        self.targets.pop(target_key, None)
                self._save_partial_targets()
                self.cached = None
                payload = {
                    "requestId": body.requestId,
                    "retcode": 0,
                    "order": str(original.ticket),
                    "deal": "0",
                    "volume": 0,
                    "price": 0,
                    "comment": "Partial TP saved; bridge must stay running.",
                }
                self.results[body.requestId] = (signature, payload)
                while len(self.results) > 512:
                    self.results.popitem(last=False)
                return payload
            comment_tag = (
                _request_comment_tag(body.requestId, body.group)
                if body.action == "place"
                else "ZoneT"
            )
            request = {"symbol": symbol, "magic": 2601029, "comment": comment_tag, "deviation": 20}
            if body.action == "place":
                if body.side is None:
                    raise HTTPException(400, "Choose Buy or Sell.")
                self._quantity(body.quantity, info)
                buy = body.side == "BUY"
                request.update(
                    volume=body.quantity, sl=body.stopLoss or 0.0, tp=body.takeProfit or 0.0
                )
                if body.kind == "MARKET":
                    request.update(
                        action=m.TRADE_ACTION_DEAL,
                        type=m.ORDER_TYPE_BUY if buy else m.ORDER_TYPE_SELL,
                    )
                    reference = quote.bid if buy else quote.ask
                else:
                    self._price(body.price, info)
                    reference = body.price
                    current = quote.ask if buy else quote.bid
                    direction = (1 if buy else -1) * (1 if body.kind == "STOP" else -1)
                    if (reference - current) * direction <= 0:
                        raise HTTPException(
                            400, "Pending entry is on the wrong side of current Bid/Ask."
                        )
                    request.update(
                        action=m.TRADE_ACTION_PENDING,
                        type=(
                            (m.ORDER_TYPE_BUY_LIMIT if buy else m.ORDER_TYPE_SELL_LIMIT)
                            if body.kind == "LIMIT"
                            else (m.ORDER_TYPE_BUY_STOP if buy else m.ORDER_TYPE_SELL_STOP)
                        ),
                        price=reference,
                        type_time=m.ORDER_TIME_GTC,
                        type_filling=m.ORDER_FILLING_RETURN,
                    )
                self._brackets(request, reference, buy, info)
            elif body.action == "close":
                quantity = body.quantity if body.quantity is not None else float(original.volume)
                self._quantity(quantity, info)
                remaining = round(original.volume - quantity, 8)
                if remaining < -1e-9:
                    raise HTTPException(400, "Close volume exceeds the position.")
                if remaining > 1e-9:
                    self._quantity(remaining, info)
                request.update(
                    action=m.TRADE_ACTION_DEAL,
                    position=int(original.ticket),
                    volume=quantity,
                    type=(
                        m.ORDER_TYPE_SELL
                        if original.type == m.POSITION_TYPE_BUY
                        else m.ORDER_TYPE_BUY
                    ),
                )
            elif body.action == "cancel":
                request.update(action=m.TRADE_ACTION_REMOVE, order=int(original.ticket))
            else:
                request.update(
                    sl=(
                        (body.stopLoss or 0.0)
                        if "stopLoss" in body.model_fields_set
                        else float(original.sl)
                    ),
                    tp=(
                        (body.takeProfit or 0.0)
                        if "takeProfit" in body.model_fields_set
                        else float(original.tp)
                    ),
                )
                if body.action == "modify-position":
                    buy = original.type == m.POSITION_TYPE_BUY
                    request.update(action=m.TRADE_ACTION_SLTP, position=int(original.ticket))
                    self._brackets(request, quote.bid if buy else quote.ask, buy, info)
                else:
                    if original.type not in (2, 3, 4, 5):
                        raise HTTPException(400, "Modify this pending order type in MT5.")
                    request.update(
                        action=m.TRADE_ACTION_MODIFY,
                        order=int(original.ticket),
                        price=body.price if body.price is not None else float(original.price_open),
                        type_time=int(original.type_time),
                        expiration=int(original.time_expiration),
                    )
                    self._price(request["price"], info)
                    self._brackets(request, request["price"], original.type in (2, 4, 6), info)
            if request["action"] == m.TRADE_ACTION_DEAL:
                if time.time() * 1000 - int(quote.time_msc) > 15000:
                    raise HTTPException(409, "MT5 quote is stale. Wait for a fresh quote.")
                request["price"] = float(
                    quote.ask if request["type"] == m.ORDER_TYPE_BUY else quote.bid
                )
                filling = int(info.filling_mode)
                request["type_filling"] = (
                    m.ORDER_FILLING_FOK
                    if filling & 1
                    else m.ORDER_FILLING_IOC if filling & 2 else m.ORDER_FILLING_RETURN
                )
                if int(info.trade_exemode) == m.SYMBOL_TRADE_EXECUTION_MARKET:
                    request.pop("price", None)
                    if request["type_filling"] == m.ORDER_FILLING_RETURN:
                        raise HTTPException(400, "Broker has no supported market filling policy.")
            checked = m.order_check(request)
            no_changes = (
                request["action"] in (m.TRADE_ACTION_SLTP, m.TRADE_ACTION_MODIFY)
                and checked is not None
                and checked.retcode == m.TRADE_RETCODE_NO_CHANGES
            )
            if checked is None or (checked.retcode != 0 and not no_changes):
                raise HTTPException(
                    400, f"MT5 check rejected: {getattr(checked, 'comment', m.last_error())}"
                )
            claimed, existing = _claim_idempotency(
                request_id=body.requestId,
                login=body.login,
                server=body.server,
                signature=signature,
            )
            if not claimed:
                if existing is not None and (
                    existing["signature"] != signature
                    or int(existing["login"]) != body.login
                    or str(existing["server"]) != body.server
                ):
                    raise HTTPException(409, "Request ID was already used for a different trade.")
                if existing is not None and existing["status"] == "ok" and existing["payload_json"]:
                    payload = json.loads(existing["payload_json"])
                    self.results[body.requestId] = (signature, payload)
                    return payload
                status_code = int((existing or {}).get("status_code") or 502)
                detail = (existing or {}).get(
                    "error_detail"
                ) or "MT5 result unknown; check positions before retrying."
                err = HTTPException(status_code, detail)
                self.results[body.requestId] = (signature, err)
                raise err
            send_epoch = time.time()
            send_started = time.monotonic()
            from zonetrading_core.trading.live import live_trading_bulk

            # The fast EA first: it lets go of the terminal while the broker answers.
            sent, result = live_trading_bulk.send(self, request)
            if not sent:
                try:
                    result = m.order_send(request)
                except Exception:
                    result = None
            latency_ms = int((time.monotonic() - send_started) * 1000)
            self.cached = None
            success = (m.TRADE_RETCODE_DONE, m.TRADE_RETCODE_DONE_PARTIAL, m.TRADE_RETCODE_PLACED)
            if request["action"] in (m.TRADE_ACTION_SLTP, m.TRADE_ACTION_MODIFY):
                success = (*success, m.TRADE_RETCODE_NO_CHANGES)
            reconciled_payload = None
            if result is None and body.action == "place":
                reconciled_payload = _reconcile_uncertain_place(
                    m, symbol, comment_tag, body, send_epoch
                )
            if reconciled_payload is None and (result is None or result.retcode not in success):
                _record_order_audit(
                    request_id=body.requestId,
                    login=body.login,
                    server=body.server,
                    trade_mode=actual_trade_mode,
                    action=body.action,
                    symbol=symbol,
                    side=body.side,
                    quantity=body.quantity,
                    price=body.price,
                    status="unknown" if result is None else "rejected",
                    retcode=None if result is None else int(result.retcode),
                    ticket=None,
                    latency_ms=latency_ms,
                    detail=(
                        "result_unknown" if result is None else str(getattr(result, "comment", ""))
                    ),
                )
                error = HTTPException(
                    502 if result is None else 400,
                    (
                        "MT5 result unknown; check positions before retrying."
                        if result is None
                        else f"MT5 rejected ({result.retcode}): {result.comment}"
                    ),
                )
                _save_idempotency(
                    request_id=body.requestId,
                    login=body.login,
                    server=body.server,
                    signature=signature,
                    status="unknown" if result is None else "rejected",
                    status_code=error.status_code,
                    error_detail=str(error.detail),
                    strict=False,
                )
                self.results[body.requestId] = (signature, error)
                while len(self.results) > 512:
                    self.results.popitem(last=False)
                raise error
            if reconciled_payload is not None:
                payload = reconciled_payload
            else:
                payload = {
                    "requestId": body.requestId,
                    "retcode": int(result.retcode),
                    "order": str(result.order),
                    "deal": str(result.deal),
                    "volume": float(result.volume),
                    "price": float(result.price),
                    "comment": str(result.comment),
                }
            _record_order_audit(
                request_id=body.requestId,
                login=body.login,
                server=body.server,
                trade_mode=actual_trade_mode,
                action=body.action,
                symbol=symbol,
                side=body.side,
                quantity=float(payload["volume"]),
                price=float(payload["price"]),
                status="ok",
                retcode=int(payload["retcode"]),
                ticket=str(payload["order"]),
                latency_ms=latency_ms,
                detail=str(payload["comment"]),
            )
            _save_idempotency(
                request_id=body.requestId,
                login=body.login,
                server=body.server,
                signature=signature,
                status="ok",
                status_code=200,
                payload=payload,
                strict=False,
            )
            if planned is not None and target_key is not None:
                if planned:
                    self.targets[target_key] = planned
                else:
                    self.targets.pop(target_key, None)
                self._save_partial_targets()
            if body.action == "modify-order" and body.targets is not None:
                pending_key = (body.login, body.server, int(original.ticket))
                if planned:
                    self.pending_targets[pending_key] = {
                        "symbol": original.symbol,
                        "position_type": (
                            m.POSITION_TYPE_BUY
                            if original.type in (2, 4, 6)
                            else m.POSITION_TYPE_SELL
                        ),
                        "volume": float(original.volume_current),
                        "targets": planned,
                        "created": time.time(),
                    }
                else:
                    self.pending_targets.pop(pending_key, None)
                self._save_partial_targets()
            if body.action == "place" and planned:
                try:
                    order_ticket = int(payload["order"])
                    if body.kind == "MARKET":
                        self.targets[(body.login, body.server, order_ticket)] = planned
                    else:
                        self.pending_targets[(body.login, body.server, order_ticket)] = {
                            "symbol": symbol,
                            "position_type": (
                                m.POSITION_TYPE_BUY if body.side == "BUY" else m.POSITION_TYPE_SELL
                            ),
                            "volume": float(body.quantity or 0),
                            "targets": planned,
                            "created": time.time(),
                        }
                    self._save_partial_targets()
                except (KeyError, TypeError, ValueError):
                    logger.exception("Could not retain partial TP state for order %s", payload)
            if body.action == "cancel":
                if (
                    self.pending_targets.pop((body.login, body.server, int(original.ticket)), None)
                    is not None
                ):
                    self._save_partial_targets()
            self.results[body.requestId] = (signature, payload)
            while len(self.results) > 512:
                self.results.popitem(last=False)
            return payload

    def check_targets(self):
        if not (self.targets or self.pending_targets or self.break_even_triggers):
            return
        jobs = []
        break_even_jobs = []
        with self.lock.background():
            self.ensure()
            account = self.mt5.account_info()
            if account is None:
                return
            prefix = (int(account.login), str(account.server))
            position_rows = self.mt5.positions_get()
            order_rows = self.mt5.orders_get()
            if position_rows is None or order_rows is None:
                return
            self._promote_pending_break_even_triggers(prefix, position_rows, order_rows)
            if self._promote_pending_targets(prefix, position_rows, order_rows):
                self.cached = None
            changed = False
            for position in position_rows:
                key = (*prefix, int(position.ticket))
                trigger = self.break_even_triggers.get(key)
                if trigger is None:
                    continue
                if (
                    trigger["status"] not in ("active", "retry")
                    or trigger["price"] is None
                    or time.time() < trigger["retryAfter"]
                ):
                    continue
                quote = self.mt5.symbol_info_tick(position.symbol)
                if quote is None or time.time() * 1000 - int(quote.time_msc) > 15000:
                    continue
                sign = 1 if position.type == self.mt5.POSITION_TYPE_BUY else -1
                exit_price = quote.bid if sign == 1 else quote.ask
                if (exit_price - trigger["price"]) * sign >= 0:
                    trigger["status"] = "executing"
                    break_even_jobs.append((key, trigger, float(position.price_open)))
                    changed = True
            if changed:
                self._save_break_even_triggers()
            for key, levels in list(self.targets.items()):
                if key[:2] != prefix:
                    continue
                rows = self.mt5.positions_get(ticket=key[2])
                if rows is None:
                    continue
                if not rows:
                    self.targets.pop(key, None)
                    self.cached = None
                    continue
                position = rows[0]
                quote = self.mt5.symbol_info_tick(position.symbol)
                if quote is None or time.time() * 1000 - int(quote.time_msc) > 15000:
                    continue
                sign = 1 if position.type == self.mt5.POSITION_TYPE_BUY else -1
                exit_price = quote.bid if sign == 1 else quote.ask
                for target in sorted(levels, key=lambda target: target["price"] * sign):
                    if target["status"] == "active" and (exit_price - target["price"]) * sign >= 0:
                        target["status"] = "executing"
                        jobs.append((key, target))
                        self.cached = None
        for key, trigger, entry in break_even_jobs:
            try:
                self.execute(
                    TradeInput(
                        requestId=f"be-{uuid4().hex}",
                        login=key[0],
                        server=key[1],
                        action="modify-position",
                        ticket=key[2],
                        stopLoss=entry,
                    )
                )
                with self.lock.background():
                    trigger["status"] = "done"
                    trigger["price"] = None
                    trigger["retryAfter"] = 0
                    trigger.pop("error", None)
                    self._save_break_even_triggers()
                    self.cached = None
            except Exception as error:
                with self.lock.background():
                    trigger["status"] = "retry"
                    trigger["retryAfter"] = time.time() + 1
                    trigger["error"] = getattr(error, "detail", str(error))
                    self._save_break_even_triggers()
                    self.cached = None
        for key, target in jobs:
            try:
                result = self.execute(
                    TradeInput(
                        requestId=target["requestId"],
                        login=key[0],
                        server=key[1],
                        action="close",
                        ticket=key[2],
                        quantity=target["quantity"],
                    )
                )
                with self.lock.background():
                    if result["retcode"] == self.mt5.TRADE_RETCODE_DONE_PARTIAL:
                        target["status"] = "error"
                        target["error"] = (
                            "Broker partially filled this target. Review MT5 before resuming."
                        )
                    else:
                        remaining_levels = [
                            level
                            for level in self.targets.get(key, [])
                            if level["id"] != target["id"]
                        ]
                        if remaining_levels:
                            self.targets[key] = remaining_levels
                        else:
                            self.targets.pop(key, None)
                    self._save_partial_targets()
                    self.cached = None
            except Exception as error:
                with self.lock.background():
                    target["status"] = "error"
                    target["error"] = getattr(error, "detail", str(error))
                    self.cached = None

    async def watch_targets(self):
        from zonetrading_core.market.monitor_retry import MonitorRetry
        from zonetrading_core.mt5.connection import default_enabled
        from zonetrading_core.mt5.instances import handles, on_handles_changed

        retry = MonitorRetry()
        loop, changed = asyncio.get_running_loop(), asyncio.Event()

        def configuration():
            return (
                default_enabled(),
                tuple(
                    (h.id, h.descriptor().get("connected"), h.descriptor().get("role"))
                    for h in handles()
                ),
            )

        signaled = [configuration()]

        def signal():
            current = configuration()
            if current != signaled[0] and not loop.is_closed():
                signaled[0] = current
                loop.call_soon_threadsafe(changed.set)

        unsubscribe = on_handles_changed(signal)
        previous = None
        try:
            while True:
                changed.clear()
                signature = configuration()
                if signature != previous:
                    retry.success()
                    previous = signature
                delay = 1.0
                if self.targets or self.pending_targets or self.break_even_triggers:
                    try:
                        if not default_enabled():
                            raise HTTPException(503, {"code": "default_not_configured"})
                        await asyncio.to_thread(self.check_targets)
                        retry.success()
                        delay = 0.1
                    except asyncio.CancelledError:
                        raise
                    except Exception as error:
                        delay = retry.fail(error)
                try:
                    await asyncio.wait_for(changed.wait(), timeout=delay)
                except TimeoutError:
                    pass
        finally:
            unsubscribe()


def mount_live_trading(app, trading):
    from zonetrading_core.accounts.workspace_identity import workspace_owner
    from zonetrading_core.trading.trading_sessions import current_mode, market_provider
    from zonetrading_core.trading.trading_sessions import state as routed_state
    from zonetrading_core.trading.trading_sessions import trade as routed_trade

    @app.get("/api/mt5/state")
    def state(
        owner=Depends(workspace_owner),
        authorization: str | None = Header(default=None),
        market=Depends(market_provider),
    ):
        return routed_state(owner, authorization, market)

    @app.get("/api/mt5/orders")
    def orders(
        owner=Depends(workspace_owner),
        authorization: str | None = Header(default=None),
        market=Depends(market_provider),
    ):
        return routed_state(owner, authorization, market)["orders"]

    @app.post("/api/mt5/trade")
    def trade(
        body: TradeInput,
        request: Request,
        owner=Depends(workspace_owner),
        authorization: str | None = Header(default=None),
        market=Depends(market_provider),
    ):
        check_origin(request.headers.get("origin"))
        return routed_trade(body, owner, authorization, market)

    @app.websocket("/ws/mt5/account")
    async def account_stream(socket: WebSocket):
        try:
            check_origin(socket.headers.get("origin"))
            user = require_live_access(socket.headers.get("authorization"))
            if current_mode(f"user:{user['id']}", True) != "live":
                raise HTTPException(
                    403, "Select live trading before opening a broker account stream."
                )
        except HTTPException:
            await socket.close(code=1008)
            return
        await socket.accept()
        previous = None
        heartbeat = 0
        try:
            while True:
                user = require_live_access(socket.headers.get("authorization"))
                if current_mode(f"user:{user['id']}", True) != "live":
                    raise HTTPException(403, "Trading mode changed.")
                payload = await asyncio.to_thread(trading.snapshot)
                signature = json.dumps(
                    {key: value for key, value in payload.items() if key != "asOf"},
                    separators=(",", ":"),
                )
                if signature != previous:
                    await asyncio.wait_for(socket.send_json(payload), timeout=2)
                    previous, heartbeat = signature, time.monotonic()
                elif time.monotonic() - heartbeat >= 5:
                    await asyncio.wait_for(
                        socket.send_json({"eventType": "TradingHeartbeat"}), timeout=2
                    )
                    heartbeat = time.monotonic()
                await asyncio.sleep(0.5)
        except asyncio.CancelledError:
            raise
        except Exception:
            with suppress(Exception):
                await socket.close()
