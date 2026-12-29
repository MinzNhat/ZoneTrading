"""Authoritative server-side execution guard for market data sources.

Paper and live order flows call this before touching a book or a broker. Real
orders are only ever routed to MT5; read-only sources are rejected with
409 ``source_not_tradable``.
"""

from __future__ import annotations

from typing import Literal

from fastapi import HTTPException

from zonetrading_core.market.data.registry import MarketDataRegistry, active_registry
from zonetrading_core.market.data.symbols import MT5_SOURCE

SOURCE_NOT_TRADABLE = "source_not_tradable"


def require_tradable_source(
    symbol: str | None,
    mode: Literal["paper", "live"],
    registry: MarketDataRegistry | None = None,
) -> None:
    if not symbol:
        return
    registry = registry or active_registry()
    source, _code = registry.parse(symbol)
    provider = registry.get(source)
    if source == MT5_SOURCE:
        # Bare ids are MT5; an app without a mounted registry keeps legacy behaviour.
        allowed = provider is None or (
            provider.capabilities().trading_supported
            if mode == "live"
            else provider.capabilities().paper_supported
        )
    elif mode == "live":
        allowed = False
    else:
        allowed = provider is not None and provider.capabilities().paper_supported
    if not allowed:
        raise HTTPException(
            409,
            {
                "code": SOURCE_NOT_TRADABLE,
                "message": "Trading is not available for this data source.",
                "source": source,
            },
        )
