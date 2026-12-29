"""Account-scoped paper/live routing with default-deny broker access."""

import json
import time
from contextlib import contextmanager
from typing import Literal

from fastapi import APIRouter, Depends, Header, HTTPException
from pydantic import BaseModel, Field

from zonetrading_core.accounts.access_control import require_trade_target
from zonetrading_core.accounts.trading_access import has_live_access, require_live_access
from zonetrading_core.accounts.user_sync import _current_user
from zonetrading_core.accounts.workspace_identity import WorkspaceOwner, workspace_owner
from zonetrading_core.documents.workspace_storage import connection
from zonetrading_core.market.data.guard import require_tradable_source
from zonetrading_core.market.data.registry import active_registry
from zonetrading_core.trading.live.live_trading import TradeInput, check_origin
from zonetrading_core.trading.paper.paper_broker import (
    execute_paper,
    mark_book,
    new_book,
    validate_quote,
)

router = APIRouter(prefix="/trading", tags=["trading"])


@contextmanager
def trading_connection():
    with connection() as db:
        db.executescript("""
            CREATE TABLE IF NOT EXISTS paper_trading_accounts (
                owner_id TEXT PRIMARY KEY, payload TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS trading_modes (
                owner_id TEXT PRIMARY KEY, mode TEXT NOT NULL
            );
        """)
        yield db


def live_allowed(authorization):
    return bool(authorization and has_live_access(_current_user(authorization)["email"]))


def require_live_default(authorization):
    """Live on the default terminal: live access plus its ``default`` grant."""

    user = require_live_access(authorization)
    require_trade_target(authorization, "default")
    return user


def current_mode(owner_id, allowed):
    with trading_connection() as db:
        row = db.execute("SELECT mode FROM trading_modes WHERE owner_id=?", (owner_id,)).fetchone()
        return "live" if row and row["mode"] == "live" and allowed else "paper"


def market_provider():
    from zonetrading_core.market.managed_market import market_read

    @market_read
    def read(symbol):
        # Paper quotes currently come from MT5 only; other sources are refused
        # before any terminal access.
        if active_registry().is_external(symbol):
            require_tradable_source(symbol, "live")
        from zonetrading_core.app.app import _mt5_lock, ensure_connection, mt5, resolve_symbol

        with _mt5_lock.foreground():
            ensure_connection()
            actual = resolve_symbol(symbol)
            info = mt5.symbol_info(actual)
            tick = mt5.symbol_info_tick(actual)
            if not info or not tick or time.time() * 1000 - tick.time_msc > 30000:
                raise HTTPException(503, "A fresh market quote is unavailable.")
            quote = validate_quote({"bid": float(tick.bid), "ask": float(tick.ask)})
            return quote, {
                "minLot": float(info.volume_min),
                "lotStep": float(info.volume_step),
                "maxLot": float(info.volume_max),
                "tickSize": float(info.trade_tick_size or info.point),
                "valuePerPrice": (
                    float(info.trade_tick_value / info.trade_tick_size)
                    if info.trade_tick_size and info.trade_tick_value
                    else float(info.trade_contract_size)
                ),
            }

    return read


def live_provider():
    from zonetrading_core.app.app import live_trading

    return live_trading


def read_book(db, owner_id):
    row = db.execute(
        "SELECT payload FROM paper_trading_accounts WHERE owner_id=?", (owner_id,)
    ).fetchone()
    return json.loads(row["payload"]) if row else new_book()


def write_book(db, owner_id, book):
    db.execute(
        "INSERT INTO paper_trading_accounts(owner_id,payload) VALUES(?,?) "
        "ON CONFLICT(owner_id) DO UPDATE SET payload=excluded.payload",
        (owner_id, json.dumps(book, allow_nan=False)),
    )


def refresh_book(book, market):
    symbols = {item["symbolName"] for item in book["positions"] + book["orders"]}
    quotes = {}
    for symbol in symbols:
        try:
            quote, _ = market(symbol)
            quotes[symbol] = validate_quote(quote)
        except HTTPException:
            pass
    mark_book(book, quotes)


def paper_snapshot(book, allowed=False):
    floating = sum(item["unrealizedPnl"] for item in book["positions"])
    return {
        "eventType": "TradingSnapshot",
        "asOf": int(time.time() * 1000),
        "mode": "paper",
        "liveAllowed": allowed,
        "account": {
            "login": 1,
            "server": "ZoneTrading Paper",
            "company": "ZoneTrading",
            "brokerLogoUrl": None,
            "tradeMode": 0,
            "currency": "USD",
            "balance": book["balance"],
            "equity": book["balance"] + floating,
            "margin": 0,
            "freeMargin": book["balance"] + floating,
            "tradingAllowed": True,
        },
        "positions": [
            {
                **item,
                "partialTakeProfits": [
                    target
                    for target in item.get("partialTakeProfits", [])
                    if target.get("status", "active") not in ("done", "cancelled", "triggered")
                    and target.get("quantity", 0) > 0
                ],
            }
            for item in book["positions"]
        ],
        "orders": book["orders"],
    }


@router.get("/session")
def session(
    owner: WorkspaceOwner = Depends(workspace_owner),
    authorization: str | None = Header(default=None),
):
    allowed = live_allowed(authorization)
    return {"mode": current_mode(owner.id, allowed), "liveAllowed": allowed}


class ModeInput(BaseModel):
    mode: Literal["paper", "live"]


@router.put("/session")
def change_mode(
    body: ModeInput,
    owner: WorkspaceOwner = Depends(workspace_owner),
    authorization: str | None = Header(default=None),
    origin: str | None = Header(default=None),
):
    if isinstance(origin, str):
        check_origin(origin)
    allowed = live_allowed(authorization)
    if body.mode == "live":
        require_live_access(authorization)
    with trading_connection() as db:
        db.execute(
            "INSERT INTO trading_modes(owner_id,mode) VALUES(?,?) "
            "ON CONFLICT(owner_id) DO UPDATE SET mode=excluded.mode",
            (owner.id, body.mode),
        )
    return {"mode": body.mode, "liveAllowed": allowed}


@router.get("/state")
def state(
    owner: WorkspaceOwner = Depends(workspace_owner),
    authorization: str | None = Header(default=None),
    market=Depends(market_provider),
):
    allowed = live_allowed(authorization)
    if current_mode(owner.id, allowed) == "live":
        from zonetrading_core.mt5.instances import account_trade_target, authorized_live_target

        target = account_trade_target(authorization)
        if target != "default":
            return {
                **authorized_live_target(target, authorization).snapshot(),
                "mode": "live",
                "liveAllowed": True,
                "instanceId": target,
            }
        require_live_default(authorization)
        return {**live_provider().snapshot(), "mode": "live", "liveAllowed": True}
    with trading_connection() as db:
        db.execute("BEGIN IMMEDIATE")
        book = read_book(db, owner.id)
        refresh_book(book, market)
        write_book(db, owner.id, book)
        return paper_snapshot(book, allowed)


@router.post("/trade")
def trade(
    body: TradeInput,
    owner: WorkspaceOwner = Depends(workspace_owner),
    authorization: str | None = Header(default=None),
    market=Depends(market_provider),
    origin: str | None = Header(default=None),
):
    if isinstance(origin, str):
        check_origin(origin)
    allowed = live_allowed(authorization)
    mode = current_mode(owner.id, allowed)
    # Authoritative source guard: never route an order for a read-only source.
    require_tradable_source(body.symbol, mode)
    if mode == "live":
        require_live_default(authorization)
        return live_provider().execute(body)
    with trading_connection() as db:
        db.execute("BEGIN IMMEDIATE")
        book = read_book(db, owner.id)
        receipt = book["receipts"].get(body.requestId)
        if receipt:
            if receipt["fingerprint"] != body.model_dump_json():
                raise HTTPException(409, "Request ID already used for another order.")
            return receipt["result"]
        if body.login != 1 or body.server != "ZoneTrading Paper":
            raise HTTPException(409, "Trading account changed. Review the order again.")
        item = next(
            (item for item in book["positions"] + book["orders"] if item["id"] == str(body.ticket)),
            None,
        )
        symbol = body.symbol if body.action == "place" else item["symbolName"] if item else None
        if not symbol:
            raise HTTPException(404, "Choose a valid paper instrument or ticket.")
        quote, instrument = market(symbol)
        refresh_book(book, market)
        result = execute_paper(book, body, quote, instrument)
        mark_book(book, {symbol: quote})
        write_book(db, owner.id, book)
        return result


class PaperResetInput(BaseModel):
    balance: float = Field(default=100_000.0, ge=100, le=100_000_000, allow_inf_nan=False)


@router.post("/paper/reset")
def reset_paper(
    body: PaperResetInput,
    owner: WorkspaceOwner = Depends(workspace_owner),
    authorization: str | None = Header(default=None),
):
    """Start the paper account over: new balance, no positions, orders or history.

    The ticket counter continues so a ticket number is never reused.
    """
    allowed = live_allowed(authorization)
    with trading_connection() as db:
        db.execute("BEGIN IMMEDIATE")
        previous = read_book(db, owner.id)
        book = new_book()
        book["balance"] = round(float(body.balance), 2)
        book["nextTicket"] = max(int(previous.get("nextTicket", 1)), 1)
        write_book(db, owner.id, book)
        return paper_snapshot(book, allowed)


@router.get("/history")
def history(
    owner: WorkspaceOwner = Depends(workspace_owner),
    authorization: str | None = Header(default=None),
):
    if current_mode(owner.id, live_allowed(authorization)) == "live":
        from zonetrading_core.mt5.instances import account_trade_target, instance_history

        target = account_trade_target(authorization)
        if target != "default":
            return instance_history(target, authorization)
        require_live_default(authorization)
        from zonetrading_core.app.app import broker_history

        return broker_history(100)
    with trading_connection() as db:
        return read_book(db, owner.id)["history"]


# App-managed MT5 instances (desktop launcher); no routes act without handles.
from zonetrading_core.mt5.instances import build_router as _build_instances_router  # noqa: E402

router.include_router(
    _build_instances_router(
        live_allowed=live_allowed,
        current_mode=current_mode,
        paper_state=state,
        paper_trade=trade,
        market_provider=market_provider,
    )
)

# Direct trading, symbol mapping and the account summary (desktop instances).
from zonetrading_core.trading.copy.router import build_router as _build_trading_router  # noqa: E402

router.include_router(
    _build_trading_router(
        live_allowed=live_allowed,
        current_mode=current_mode,
        paper_trade=trade,
        market_provider=market_provider,
    )
)

# Prop-firm account levels: per-account rules and read-only deal metrics.
from zonetrading_core.trading.challenge_levels import (  # noqa: E402
    build_router as _build_challenge_router,
)

router.include_router(_build_challenge_router())
