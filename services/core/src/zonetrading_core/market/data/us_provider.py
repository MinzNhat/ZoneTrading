"""Read-only US stock market data (self-hosted personal use only).

Calls Yahoo Finance's public chart endpoint (``query1`` with ``query2`` mirror
fallback) directly from the user's self-hosted machine using the provider-local
HTTPS opener. Never trades, never fabricates data, and is never mounted on the
shared Cloudflare deployment.
"""

from __future__ import annotations

import json
import re
import threading
import time
from collections.abc import Callable
from datetime import UTC, datetime
from typing import Any
from urllib.error import HTTPError
from urllib.parse import urlencode
from urllib.request import Request

from zonetrading_core.market.data.ohlc_bridge import normalize_candles
from zonetrading_core.market.data.provider import (
    Capabilities,
    ProviderUnavailable,
    SymbolNotFound,
    UnsupportedTimeframe,
)

TIMEOUT_SECONDS = 10
TICK_CACHE_SECONDS = 5.0
_HOSTS = ("query1.finance.yahoo.com", "query2.finance.yahoo.com")
_UA = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
)
_CODE = re.compile(r"^[A-Z0-9][A-Z0-9.-]{0,11}$")
LOGO_URL = "https://www.google.com/s2/favicons?domain=finance.yahoo.com&sz=64"
_MINUTE = 60
_HOUR = 3600
_DAY = 86_400
_WEEK = 7 * _DAY

# Chart timeframe -> (Yahoo interval, target seconds, default range).
_TIMEFRAMES: dict[str, tuple[str, int, str]] = {
    "1m": ("1m", _MINUTE, "7d"),
    "2m": ("2m", 2 * _MINUTE, "60d"),
    "5m": ("5m", 5 * _MINUTE, "60d"),
    "15m": ("15m", 15 * _MINUTE, "60d"),
    "30m": ("30m", 30 * _MINUTE, "60d"),
    "1h": ("60m", _HOUR, "730d"),
    "4h": ("60m", 4 * _HOUR, "730d"),
    "1d": ("1d", _DAY, "10y"),
    "1w": ("1wk", _WEEK, "max"),
}


def _default_urlopen(request: Request, timeout: float) -> Any:
    from zonetrading_core.assistant.chart_assistant_transport import provider_urlopen

    return provider_urlopen(request, timeout)


def _iso(seconds: int) -> str:
    return datetime.fromtimestamp(seconds, tz=UTC).isoformat().replace("+00:00", "Z")


def _resample(
    bars: list[tuple[int, float, float, float, float, float]], bucket_size: int
) -> list[tuple[int, float, float, float, float, float]]:
    out: list[tuple[int, float, float, float, float, float]] = []
    for ts, op, hi, lo, cl, vol in bars:
        bucket = ts // bucket_size * bucket_size
        if out and out[-1][0] == bucket:
            prev = out[-1]
            out[-1] = (
                bucket,
                prev[1],
                max(prev[2], hi),
                min(prev[3], lo),
                cl,
                prev[5] + vol,
            )
        else:
            out.append((bucket, op, hi, lo, cl, vol))
    return out


class UsStockProvider:
    id = "us-stock"
    label = "US Stocks"

    def __init__(
        self,
        *,
        enabled: bool = True,
        urlopen: Callable[[Request, float], Any] | None = None,
        clock: Callable[[], float] = time.time,
    ) -> None:
        self._enabled = enabled
        self._urlopen = urlopen or _default_urlopen
        self._clock = clock
        self._lock = threading.Lock()
        self._ticks: dict[str, tuple[float, dict[str, Any]]] = {}
        self._last_error: str | None = None
        self._blocked_until: float = 0.0

    def timeframes(self) -> frozenset[str]:
        return frozenset(_TIMEFRAMES)

    def capabilities(self) -> Capabilities:
        return Capabilities(
            has_volume=True,
            volume_kind="real",
            has_bid_ask=False,
            has_ticks=False,
            has_depth=False,
            has_footprint=False,
            trading_supported=False,
            paper_supported=False,
            timeframes=self.timeframes(),
        )

    def available(self) -> bool:
        return self._enabled

    def _code(self, raw: str) -> str:
        code = raw.strip().upper()
        if ":" in code:
            code = code.rsplit(":", 1)[-1]
        if not _CODE.fullmatch(code):
            raise SymbolNotFound(f"Unknown {self.label} symbol: {raw!r}.")
        return code

    def _fetch_chart(self, code: str, params: dict[str, Any]) -> dict[str, Any]:
        if not self._enabled:
            raise ProviderUnavailable(f"{self.label} is disabled.")
        now = self._clock()
        if now < self._blocked_until:
            raise ProviderUnavailable(f"{self.label} rate limit reached.", code="rate_limited")
        last_exc: Exception | None = None
        for host in _HOSTS:
            url = f"https://{host}/v8/finance/chart/{code}?{urlencode(params)}"
            req = Request(url, headers={"Accept": "application/json", "User-Agent": _UA})
            try:
                with self._urlopen(req, TIMEOUT_SECONDS) as response:
                    payload = json.loads(response.read().decode("utf-8"))
                self._last_error = None
                return payload
            except HTTPError as error:
                self._last_error = f"HTTP{error.code}"
                if error.code == 404:
                    raise SymbolNotFound(f"Unknown {self.label} symbol: {code}.") from error
                if error.code == 429:
                    self._blocked_until = self._clock() + 30.0
                    last_exc = ProviderUnavailable(
                        f"{self.label} rate limit reached.", code="rate_limited"
                    )
                    continue
                last_exc = ProviderUnavailable(f"{self.label} is unavailable.")
            except Exception as error:  # noqa: BLE001
                self._last_error = type(error).__name__
                last_exc = ProviderUnavailable(f"{self.label} is unavailable.")
        if isinstance(last_exc, ProviderUnavailable):
            raise last_exc
        raise ProviderUnavailable(f"{self.label} is unavailable.")

    def _parse_bars(
        self, payload: dict[str, Any]
    ) -> tuple[list[tuple[int, float, float, float, float, float]], float | None]:
        chart = payload.get("chart") or {}
        if chart.get("error"):
            err_code = str((chart["error"] or {}).get("code") or "")
            if "Not Found" in err_code or "not found" in err_code.lower():
                raise SymbolNotFound(f"Unknown {self.label} symbol.")
            raise ProviderUnavailable(f"{self.label} returned an error.")
        results = chart.get("result") or []
        if not results:
            return [], None
        result = results[0]
        meta = result.get("meta") or {}
        regular_price = meta.get("regularMarketPrice")
        timestamps = result.get("timestamp") or []
        quote = ((result.get("indicators") or {}).get("quote") or [{}])[0]
        opens = quote.get("open") or []
        highs = quote.get("high") or []
        lows = quote.get("low") or []
        closes = quote.get("close") or []
        volumes = quote.get("volume") or []
        bars: list[tuple[int, float, float, float, float, float]] = []
        for idx, ts in enumerate(timestamps):
            if ts is None:
                continue
            op = opens[idx] if idx < len(opens) else None
            hi = highs[idx] if idx < len(highs) else None
            lo = lows[idx] if idx < len(lows) else None
            cl = closes[idx] if idx < len(closes) else None
            if None in (op, hi, lo, cl):
                continue
            vol = volumes[idx] if idx < len(volumes) and volumes[idx] is not None else 0.0
            bars.append((int(ts), float(op), float(hi), float(lo), float(cl), float(vol)))
        price = float(regular_price) if regular_price is not None else None
        return bars, price

    def list_symbols(self) -> list[dict[str, Any]]:
        if not self._enabled:
            return []
        from zonetrading_core.market.routes import _US_FALLBACK_SYMBOLS

        return [
            {
                "id": f"{self.id}:{sym}",
                "code": sym,
                "name": sym,
                "description": f"{sym} ({sector})",
                "category": "Stocks",
                "market": "stock",
                "source": self.id,
                "digits": 2,
                "tradable": False,
                "logoUrl": LOGO_URL,
            }
            for sym, sector in _US_FALLBACK_SYMBOLS
        ]

    def get_candles(
        self,
        code: str,
        timeframe: str = "1d",
        *,
        limit: int = 100,
        from_ms: int | None = None,
        to_ms: int | None = None,
        strict: bool = False,
    ) -> dict[str, Any]:
        normalized = self._code(code)
        tf = timeframe.strip().lower()
        spec = _TIMEFRAMES.get(tf)
        if spec is None:
            raise UnsupportedTimeframe(f"Unsupported {self.label} timeframe: {timeframe}.")
        interval, step_secs, default_range = spec
        params: dict[str, Any] = {"interval": interval, "includePrePost": "false"}
        if from_ms is not None and to_ms is not None and to_ms > from_ms:
            params["period1"] = max(0, int(from_ms // 1000))
            params["period2"] = int(to_ms // 1000) + step_secs
        else:
            params["range"] = default_range
        payload = self._fetch_chart(normalized, params)
        bars, _ = self._parse_bars(payload)
        if tf == "4h" and bars:
            bars = _resample(bars, 4 * _HOUR)
        raw_candles = [
            {
                "time": ts,
                "open": op,
                "high": hi,
                "low": lo,
                "close": cl,
                "volume": vol,
            }
            for ts, op, hi, lo, cl, vol in bars
        ]
        if strict and from_ms is not None and to_ms is not None:
            raw_candles = [c for c in raw_candles if from_ms <= c["time"] * 1000 < to_ms]
        elif limit > 0 and len(raw_candles) > limit:
            raw_candles = raw_candles[-limit:]
        candles = normalize_candles(raw_candles, source=self.id, timeframe=tf)
        return {"symbol": normalized, "timeframe": tf, "candles": candles}

    def _cached_tick(self, code: str) -> dict[str, Any]:
        now = self._clock()
        with self._lock:
            cached = self._ticks.get(code)
            if cached and now - cached[0] < TICK_CACHE_SECONDS:
                return cached[1]
        payload = self._fetch_chart(code, {"interval": "1m", "range": "1d"})
        bars, regular_price = self._parse_bars(payload)
        if bars:
            ts, *_rest, close, _vol = bars[-1]
            value = {"last": regular_price or close, "occurredAt": ts * 1000}
        elif regular_price is not None:
            value = {"last": regular_price, "occurredAt": int(now * 1000)}
        else:
            raise ProviderUnavailable(f"{self.label} has no recent quote for {code}.")
        with self._lock:
            self._ticks[code] = (now, value)
            while len(self._ticks) > 256:
                self._ticks.pop(next(iter(self._ticks)))
        return value

    def get_tick(self, code: str) -> dict[str, Any]:
        normalized = self._code(code)
        value = self._cached_tick(normalized)
        seconds = value["occurredAt"] // 1000
        return {
            "symbol": normalized,
            "bid": value["last"],
            "ask": value["last"],
            "last": value["last"],
            "time": seconds,
            "timeMsc": value["occurredAt"],
            "timestamp": _iso(seconds),
            "timeSchemaVersion": 2,
        }

    def snapshot_ticks(self, codes: set[str]) -> dict[str, dict[str, Any]]:
        result = {}
        last_unavailable: ProviderUnavailable | None = None
        for code in codes:
            try:
                value = self._cached_tick(self._code(code))
            except ProviderUnavailable as error:
                last_unavailable = error
                continue
            except SymbolNotFound:
                continue
            result[code] = {
                "bid": value["last"],
                "ask": value["last"],
                "occurredAt": value["occurredAt"],
            }
        if codes and not result and last_unavailable is not None:
            raise last_unavailable
        return result

    def health(self) -> dict[str, Any]:
        if not self._enabled:
            return {"ok": False, "status": "unavailable", "reason": "disabled"}
        return {
            "ok": self._last_error is None,
            "status": "available" if self._last_error is None else "degraded",
            "lastError": self._last_error,
        }
