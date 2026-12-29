"""Canonical OHLC normalization, backfill merging, and gap diagnostics.

Self-contained replacement for the legacy ``zonetrading_sdk.ohlc.OhlcMerger``
bridge: normalizes timestamps to UTC epoch seconds, sorts ascending, deduplicates
timestamps, merges reconnect backfills, and detects missing bar intervals.

When ``ZONETRADING_SDK_ENABLED=0``, all helpers fall back cleanly to raw/basic
behavior so legacy routes and tests remain unaffected.
"""

from __future__ import annotations

import math
import os
import re
from collections.abc import Sequence
from dataclasses import dataclass
from datetime import UTC, datetime
from typing import Any

_TF_PATTERN = re.compile(r"^(\d+)([smhdw])$")
_UNIT_SECONDS = {"s": 1, "m": 60, "h": 3600, "d": 86400, "w": 604800}
_BASE_KEYS = frozenset({"time", "timestamp", "open", "high", "low", "close", "volume"})


@dataclass(frozen=True)
class CanonicalBar:
    """Normalized OHLC bar in UTC epoch seconds."""

    time_sec: int
    open: float
    high: float
    low: float
    close: float
    volume: float
    source: str
    timeframe: str
    closed: bool = True


def _normalization_enabled() -> bool:
    raw = os.getenv("ZONETRADING_SDK_ENABLED", "1").strip().lower()
    return raw not in {"0", "false", "off", "no"}


def _iso(seconds: int) -> str:
    return datetime.fromtimestamp(seconds, tz=UTC).isoformat()


def _normalize_timestamp(raw_ts: int | float) -> int:
    value = float(raw_ts)
    if not math.isfinite(value):
        raise ValueError("Non-finite timestamp")
    abs_val = abs(value)
    if abs_val >= 1e17:  # nanoseconds
        return int(value // 1_000_000_000)
    if abs_val >= 1e14:  # microseconds
        return int(value // 1_000_000)
    if abs_val >= 1e11:  # milliseconds
        return int(value // 1_000)
    return int(value)


def _parse_step_seconds(timeframe: str) -> int | None:
    match = _TF_PATTERN.match(str(timeframe).strip().lower())
    if not match:
        return None
    count = int(match.group(1))
    unit = _UNIT_SECONDS.get(match.group(2))
    return count * unit if unit and count > 0 else None


def _extract_raw_timestamp(candle: dict[str, Any]) -> int | float | None:
    for key in ("time", "timeSec", "timeMs"):
        value = candle.get(key)
        if value is not None and not isinstance(value, bool) and isinstance(value, (int, float)):
            return value
    return None


def _candle_to_canonical(
    candle: dict[str, Any],
    *,
    source: str,
    timeframe: str,
) -> tuple[CanonicalBar, dict[str, Any]] | None:
    if not isinstance(candle, dict):
        return None
    raw_ts = _extract_raw_timestamp(candle)
    if raw_ts is None:
        return None
    try:
        time_sec = _normalize_timestamp(raw_ts)
        o = float(candle["open"])
        h = float(candle["high"])
        low = float(candle["low"])
        c = float(candle["close"])
        v = float(candle.get("volume", 0.0) or 0.0)
    except (KeyError, TypeError, ValueError):
        return None
    if not all(math.isfinite(val) for val in (o, h, low, c, v)):
        return None

    bar = CanonicalBar(
        time_sec=time_sec,
        open=o,
        high=max(o, h, low, c),
        low=min(o, h, low, c),
        close=c,
        volume=max(0.0, v),
        source=source,
        timeframe=str(timeframe).strip().lower(),
        closed=bool(candle.get("closed", True)),
    )
    extra = {
        k: val
        for k, val in candle.items()
        if k not in _BASE_KEYS and k not in ("timeSec", "timeMs")
    }
    return bar, extra


def _canonical_to_candle(bar: CanonicalBar, extra: dict[str, Any] | None = None) -> dict[str, Any]:
    out: dict[str, Any] = {}
    if extra:
        out.update(extra)
    out["time"] = int(bar.time_sec)
    out["timestamp"] = _iso(int(bar.time_sec))
    out["open"] = float(bar.open)
    out["high"] = float(bar.high)
    out["low"] = float(bar.low)
    out["close"] = float(bar.close)
    out["volume"] = float(bar.volume)
    if "closed" in out:
        out["closed"] = bool(bar.closed)
    return out


def _convert_sequence(
    candles: Sequence[dict[str, Any]],
    *,
    source: str,
    timeframe: str,
) -> tuple[list[CanonicalBar], dict[int, dict[str, Any]]]:
    bars: list[CanonicalBar] = []
    extras: dict[int, dict[str, Any]] = {}
    for item in candles:
        converted = _candle_to_canonical(item, source=source, timeframe=timeframe)
        if converted is None:
            continue
        bar, extra = converted
        bars.append(bar)
        if extra:
            extras[bar.time_sec] = extra
    return bars, extras


def _merge_bars(
    existing: Sequence[CanonicalBar],
    incoming: Sequence[CanonicalBar],
) -> list[CanonicalBar]:
    by_time: dict[int, CanonicalBar] = {}
    for bar in existing:
        by_time[bar.time_sec] = bar
    for bar in incoming:
        prev = by_time.get(bar.time_sec)
        if prev is None or bar.closed or not prev.closed:
            by_time[bar.time_sec] = bar
    return [by_time[ts] for ts in sorted(by_time)]


def normalize_candles(
    candles: Sequence[dict[str, Any]],
    *,
    source: str,
    timeframe: str,
) -> list[dict[str, Any]]:
    """Normalize provider candles to UTC epoch seconds, sorted ascending & deduplicated.

    When ``ZONETRADING_SDK_ENABLED=0``, returns ``list(candles)`` unchanged.
    """

    if not _normalization_enabled():
        return list(candles)
    if not candles:
        return []

    bars, extras = _convert_sequence(candles, source=source, timeframe=timeframe)
    if not bars:
        return []
    merged = _merge_bars([], bars)
    return [_canonical_to_candle(bar, extras.get(bar.time_sec)) for bar in merged]


def merge_backfill_candles(
    existing: Sequence[dict[str, Any]],
    incoming: Sequence[dict[str, Any]],
    *,
    source: str,
    timeframe: str,
) -> list[dict[str, Any]]:
    """Merge existing and incoming backfill candles with zero duplicates."""

    if not _normalization_enabled():
        by_time: dict[int, dict[str, Any]] = {}
        for item in existing:
            if isinstance(item, dict) and "time" in item:
                by_time[int(item["time"])] = dict(item)
        for item in incoming:
            if isinstance(item, dict) and "time" in item:
                by_time[int(item["time"])] = dict(item)
        return [by_time[ts] for ts in sorted(by_time)]

    existing_bars, existing_extras = _convert_sequence(existing, source=source, timeframe=timeframe)
    incoming_bars, incoming_extras = _convert_sequence(incoming, source=source, timeframe=timeframe)
    if not existing_bars and not incoming_bars:
        return []

    merged = _merge_bars(existing_bars, incoming_bars)
    merged_extras = {**existing_extras, **incoming_extras}
    return [_canonical_to_candle(bar, merged_extras.get(bar.time_sec)) for bar in merged]


def detect_candle_gaps(
    candles: Sequence[dict[str, Any]],
    *,
    timeframe: str,
    source: str = "",
) -> list[dict[str, Any]]:
    """Detect missing bar intervals based on the timeframe step."""

    if not _normalization_enabled() or len(candles) < 2:
        return []

    bars, _ = _convert_sequence(candles, source=source, timeframe=timeframe)
    if len(bars) < 2:
        return []

    step = _parse_step_seconds(timeframe)
    if step is None:
        return []
    ordered = sorted({b.time_sec for b in bars})
    gaps: list[dict[str, Any]] = []
    for idx in range(len(ordered) - 1):
        diff = ordered[idx + 1] - ordered[idx]
        if diff > step:
            missing = (diff // step) - 1
            if missing > 0:
                gaps.append(
                    {
                        "fromSec": ordered[idx] + step,
                        "toSec": ordered[idx] + step * (missing + 1),
                        "missingBars": missing,
                    }
                )
    return gaps


detect_gaps = detect_candle_gaps

__all__ = [
    "CanonicalBar",
    "normalize_candles",
    "merge_backfill_candles",
    "detect_candle_gaps",
    "detect_gaps",
]
