"""Market symbol id grammar.

A symbol id is either a bare MT5 broker name (``XAUUSD``, ``US30.cash``,
``EURUSD#``) or ``<provider>:<code>`` where ``<provider>`` is a registered,
non-MT5 provider id. Only registered prefixes are parsed, so a broker name that
happens to contain ``:`` stays an MT5 symbol. MT5 ids are always formatted bare,
which keeps every saved workspace, drawing, template and watchlist valid.
"""

from __future__ import annotations

import re
from collections.abc import Collection

MT5_SOURCE = "mt5"
_PREFIXED = re.compile(r"^([a-z][a-z0-9-]{1,23}):(.+)$")
_PROVIDER_ID = re.compile(r"^[a-z][a-z0-9-]{1,23}$")


def valid_provider_id(value: str) -> bool:
    return bool(_PROVIDER_ID.match(value))


def parse_symbol_id(raw: str, registered: Collection[str] = ()) -> tuple[str, str]:
    """Return ``(provider_id, code)``; bare or unregistered prefixes are MT5."""

    match = _PREFIXED.match(raw)
    if match and match.group(1) != MT5_SOURCE and match.group(1) in registered:
        return match.group(1), match.group(2)
    return MT5_SOURCE, raw


def format_symbol_id(provider_id: str, code: str) -> str:
    if provider_id == MT5_SOURCE:
        return code
    if not valid_provider_id(provider_id):
        raise ValueError(f"Invalid market provider id: {provider_id!r}")
    return f"{provider_id}:{code}"
