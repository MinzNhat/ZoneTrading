"""Closing or cancelling many tickets in one request (the app's "close profitable",
"cancel stop orders"...), through the fast-close EA when it runs, else one by one.

Also turns the EA on: that restarts the terminal, so the app asks the user first; and
sends single requests through it (``send``), so quick orders do not wait on each other.
"""

from __future__ import annotations

import time
from pathlib import Path

from fastapi import HTTPException

from zonetrading_core.trading.live import fast_trade

# MT5 retcodes that mean the ticket is gone: done, placed, partly done, or closed already.
_GONE = {10008, 10009, 10010, 10036}


def _paths(trading) -> tuple[str, str]:
    cached = getattr(trading, "_fast_paths", None)
    if cached:
        return cached
    info = trading.mt5.terminal_info()
    install = str(getattr(info, "path", "") or "")
    data = str(getattr(info, "data_path", "") or "")
    if data:
        trading._fast_paths = (install, data)
    return install, data


def fast_ready(trading) -> bool:
    """Whether the current EA runs: an older one still closes in bulk, but the app asks
    to restart MT5 with the new one, which also sends single orders."""

    try:
        return fast_trade.alive(_paths(trading)[1], fast_trade.FAST_VERSION)
    except Exception:
        return False


def send(trading, request: dict) -> tuple[bool, object]:
    """Sends one checked MT5 request through the EA; called holding ``trading.lock``.

    Returns ``(True, result)`` when the EA took it (result None: no answer in time, so
    unknown), or ``(False, None)`` when the caller must send it itself. The lock is let
    go while the broker answers, so other orders go out meanwhile instead of queueing.
    """

    try:
        data = _paths(trading)[1]
    except Exception:
        return False, None
    if not fast_trade.alive(data, 2):
        return False, None
    name = fast_trade.submit(data, [fast_trade.request_line(request)])
    if name is None:
        return False, None
    trading.lock.release()
    try:
        lines = fast_trade.collect(data, name)
    finally:
        trading.lock.acquire()
    if lines is None:
        return False, None
    if lines == fast_trade.LATE:
        return True, None
    results = fast_trade.parse_results(lines)
    return True, (results[0] if results else None)


def _check_account(trading, body) -> None:
    from zonetrading_core.trading.live.live_trading import _trade_mode_label, trading_block_reason

    trading.ensure()
    account = trading.mt5.account_info()
    if account is None or int(account.login) != body.login or str(account.server) != body.server:
        raise HTTPException(409, "MT5 account changed. Refresh the account before trading.")
    mode = _trade_mode_label(account)
    if body.expectedTradeMode is not None and mode is not None and body.expectedTradeMode != mode:
        raise HTTPException(
            409,
            f"MT5 account trade mode changed (expected {body.expectedTradeMode}, "
            f"got {mode}). Review again.",
        )
    blocked = trading_block_reason(account, trading.mt5.terminal_info())
    if blocked is not None:
        raise HTTPException(403, blocked)


def _one_by_one(trading, body, kind: str, tickets: list[int]) -> list[dict]:
    from zonetrading_core.trading.live.live_trading import TradeInput

    results = []
    for at, ticket in enumerate(tickets):
        single = TradeInput(
            requestId=f"{body.requestId[:64]}-{at}",
            login=body.login,
            server=body.server,
            action=kind,
            ticket=ticket,
            expectedTradeMode=body.expectedTradeMode,
        )
        try:
            payload = trading.execute(single)
            results.append(
                {"ticket": ticket, "ok": True, "retcode": int(payload.get("retcode") or 0)}
            )
        except HTTPException as error:
            results.append({"ticket": ticket, "ok": False, "message": str(error.detail)})
    return results


def sweep(trading, body) -> dict:
    tickets = list(dict.fromkeys(int(one) for one in (body.tickets or []) if int(one) > 0))
    if not tickets:
        raise HTTPException(400, "No tickets to close.")
    kind = "cancel" if body.cancel else "close"
    with trading.lock:
        _check_account(trading, body)
        data = _paths(trading)[1]
        codes = None
        if fast_trade.alive(data):
            # Held while the EA works, so single requests do not cut into the batch.
            codes = fast_trade.run(data, [(kind, one) for one in tickets])
    if codes is not None:
        results = [
            {"ticket": one, "ok": codes.get(one, 0) in _GONE, "retcode": codes.get(one, 0)}
            for one in tickets
        ]
    else:
        results = _one_by_one(trading, body, kind, tickets)
    trading.cached = None
    return {
        "requestId": body.requestId,
        "retcode": 0,
        "fast": codes is not None,
        "results": results,
    }


def enable(trading, body) -> dict:
    """Installs the EA and restarts the terminal with it (and with the indicator
    bridge when that was running)."""

    handle = getattr(trading, "_handle", None)
    if handle is None:
        raise HTTPException(409, "Fast close needs a terminal that this Core manages.")
    with trading.lock:
        _check_account(trading, body)
        install, data = _paths(trading)
    if fast_trade.alive(data, fast_trade.FAST_VERSION):
        return {"requestId": body.requestId, "retcode": 0, "fast": True}
    try:
        fast_trade.deploy(install, data)
    except Exception as error:
        raise HTTPException(500, f"The fast-close EA could not be installed: {error}") from error
    from zonetrading_core.mt5.indicators.bridge import HEARTBEAT_STALE, SCRIPT

    beat = Path(data) / "MQL5" / "Files" / "ZoneTradingBridge" / "heartbeat.txt"
    try:
        bridge_on = time.time() - beat.stat().st_mtime < HEARTBEAT_STALE
    except OSError:
        bridge_on = False
    handle.call(
        "bridge_start",
        {"script": SCRIPT if bridge_on else "", "expert": fast_trade.EXPERT},
        timeout=150,
    )
    # Inside the connector's 45-second answer time.
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        if fast_trade.alive(data, fast_trade.FAST_VERSION):
            break
        time.sleep(0.25)
    trading.cached = None
    return {
        "requestId": body.requestId,
        "retcode": 0,
        "fast": fast_trade.alive(data, fast_trade.FAST_VERSION),
    }
