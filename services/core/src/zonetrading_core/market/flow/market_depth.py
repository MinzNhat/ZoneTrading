"""Read broker depth without fabricating order-book volumes."""

import threading
import time
from contextlib import suppress
from math import isfinite

from fastapi import APIRouter, Depends

from zonetrading_core.accounts.access_control import (
    Principal,
    market_principal,
    require_data_source,
)
from zonetrading_core.market.data.symbols import MT5_SOURCE
from zonetrading_core.market.managed_market import market_read

router = APIRouter(prefix="/mt5", tags=["market"])
_book_lock = threading.Lock()
_book_subscribed: dict[str, float] = {}
_BOOK_TTL_SECS = 30.0


def serialize_depth(items):
    levels = []
    for item in items or ():
        price = float(item.price)
        volume = float(getattr(item, "volume_dbl", item.volume))
        if item.type not in {1, 2} or not isfinite(price) or not isfinite(volume):
            continue
        if price <= 0 or volume <= 0:
            continue
        levels.append(
            {
                "price": price,
                "volume": volume,
                "side": "ask" if item.type == 1 else "bid",
            }
        )
    return sorted(levels, key=lambda level: -level["price"])


@market_read
def read_depth(symbol: str):
    from zonetrading_core.app.app import _mt5_lock, ensure_connection, mt5, resolve_symbol

    now = time.monotonic()
    with _mt5_lock.background():
        ensure_connection()
        actual = resolve_symbol(symbol)
        with _book_lock:
            stale = [
                s for s, ts in _book_subscribed.items() if now - ts > _BOOK_TTL_SECS and s != actual
            ]
            for s in stale:
                _book_subscribed.pop(s, None)
                with suppress(Exception):
                    mt5.market_book_release(s)
            fresh = actual not in _book_subscribed
            if fresh:
                if not mt5.market_book_add(actual):
                    return {"symbol": actual, "levels": [], "available": False}
            _book_subscribed[actual] = now
        levels = serialize_depth(mt5.market_book_get(actual))
        if not levels and fresh:
            time.sleep(0.15)
            levels = serialize_depth(mt5.market_book_get(actual))
        return {"symbol": actual, "levels": levels, "available": bool(levels)}


def depth_reader():
    return read_depth


@router.get("/depth/{symbol:path}")
def market_depth(
    symbol: str,
    reader=Depends(depth_reader),
    principal: Principal = Depends(market_principal),
):
    require_data_source(principal, MT5_SOURCE)
    return reader(symbol)
