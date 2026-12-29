"""Price-level order flow from executed trades, or explicitly labelled quote ticks."""

from math import isfinite
from typing import Any

try:
    import numpy as _np
except Exception:  # pragma: no cover
    _np = None


def _number(row: Any, key: str) -> float:
    try:
        value = float(row[key])
        return value if isfinite(value) else 0.0
    except (KeyError, IndexError, ValueError, TypeError):
        return 0.0


def _trade(row: Any) -> bool:
    return (
        _number(row, "last") > 0
        and max(_number(row, "volume_real"), _number(row, "volume")) > 0
        and int(_number(row, "flags")) & (8 | 16 | 32 | 64) != 0
    )


def _aggregate_numpy(rows: Any, step: float, from_ms: int, to_ms: int) -> dict[str, Any] | None:
    if _np is None or not isinstance(rows, _np.ndarray):
        return None
    names = rows.dtype.names
    if not names or "time_msc" not in names or "bid" not in names:
        return None
    if rows.size == 0:
        return {
            "from": from_ms,
            "to": to_ms,
            "step": step,
            "source": "empty",
            "count": 0,
            "rows": [],
        }

    stamps = rows["time_msc"].astype(_np.int64, copy=False)
    valid_time = stamps < to_ms
    if not _np.any(valid_time):
        return {
            "from": from_ms,
            "to": to_ms,
            "step": step,
            "source": "empty",
            "count": 0,
            "rows": [],
        }

    stamps = stamps[valid_time]
    sub = rows[valid_time]
    bid = _np.nan_to_num(
        sub["bid"].astype(_np.float64, copy=False), nan=0.0, posinf=0.0, neginf=0.0
    )
    ask = (
        _np.nan_to_num(sub["ask"].astype(_np.float64, copy=False), nan=0.0, posinf=0.0, neginf=0.0)
        if "ask" in names
        else _np.zeros_like(bid)
    )
    last = (
        _np.nan_to_num(sub["last"].astype(_np.float64, copy=False), nan=0.0, posinf=0.0, neginf=0.0)
        if "last" in names
        else _np.zeros_like(bid)
    )
    vol_real = (
        _np.nan_to_num(
            sub["volume_real"].astype(_np.float64, copy=False), nan=0.0, posinf=0.0, neginf=0.0
        )
        if "volume_real" in names
        else _np.zeros_like(bid)
    )
    vol_int = (
        _np.nan_to_num(
            sub["volume"].astype(_np.float64, copy=False), nan=0.0, posinf=0.0, neginf=0.0
        )
        if "volume" in names
        else _np.zeros_like(bid)
    )
    flags = (
        sub["flags"].astype(_np.int64, copy=False)
        if "flags" in names
        else _np.zeros(stamps.shape, dtype=_np.int64)
    )

    vol = _np.where(vol_real > 0.0, vol_real, vol_int)
    trade_mask = (
        (last > 0.0) & (_np.maximum(vol_real, vol_int) > 0.0) & ((flags & (8 | 16 | 32 | 64)) != 0)
    )
    in_range = stamps >= from_ms
    trades = bool(_np.any(in_range & trade_mask))

    if trades:
        keep = trade_mask
        if not _np.any(keep):
            return {
                "from": from_ms,
                "to": to_ms,
                "step": step,
                "source": "trades",
                "count": 0,
                "rows": [],
            }
        stamps = stamps[keep]
        bid = bid[keep]
        ask = ask[keep]
        price = last[keep]
        weight = vol[keep]
        flags_side = flags[keep] & (32 | 64)
        ref = price
        # Tick rule fallback: propagate last non-zero direction across equal prices.
        diff = _np.empty_like(ref)
        diff[0] = 0.0
        diff[1:] = ref[1:] - ref[:-1]
        tick_dir = _np.where(diff > 0.0, 1, _np.where(diff < 0.0, -1, 0))
        nz = tick_dir != 0
        if _np.any(nz):
            idx = _np.where(nz, _np.arange(tick_dir.size), 0)
            _np.maximum.accumulate(idx, out=idx)
            tick_dir = tick_dir[idx]
        quote_side = _np.where(
            (ask > 0.0) & (price >= ask),
            1,
            _np.where((bid > 0.0) & (price <= bid), -1, tick_dir),
        )
        side = _np.where(
            flags_side == 32,
            1,
            _np.where(flags_side == 64, -1, _np.where(flags_side != 0, 0, quote_side)),
        )
    else:
        keep = bid > 0.0
        if not _np.any(keep):
            return {
                "from": from_ms,
                "to": to_ms,
                "step": step,
                "source": "empty",
                "count": 0,
                "rows": [],
            }
        stamps = stamps[keep]
        bid = bid[keep]
        ask = ask[keep]
        price = bid
        weight = _np.ones_like(price)
        ref = _np.where(ask >= bid, (bid + ask) * 0.5, bid)
        diff = _np.empty_like(ref)
        diff[0] = 0.0
        diff[1:] = ref[1:] - ref[:-1]
        side = _np.where(diff > 0.0, 1, _np.where(diff < 0.0, -1, 0))
        nz = side != 0
        if _np.any(nz):
            idx = _np.where(nz, _np.arange(side.size), 0)
            _np.maximum.accumulate(idx, out=idx)
            side = side[idx]

    in_range = stamps >= from_ms
    if not _np.any(in_range):
        return {
            "from": from_ms,
            "to": to_ms,
            "step": step,
            "source": "trades" if trades else "empty",
            "count": 0,
            "rows": [],
        }

    price = price[in_range]
    weight = weight[in_range]
    side = side[in_range]
    count = int(price.size)

    indices = _np.floor(price / step + 0.5).astype(_np.int64)
    uniq, inv = _np.unique(indices, return_inverse=True)
    buy_w = _np.bincount(inv, weights=_np.where(side > 0, weight, 0.0), minlength=uniq.size)
    sell_w = _np.bincount(inv, weights=_np.where(side < 0, weight, 0.0), minlength=uniq.size)
    neut_w = _np.bincount(inv, weights=_np.where(side == 0, weight, 0.0), minlength=uniq.size)

    out_rows = [
        {"price": round(int(u) * step, 10), "sell": float(s), "buy": float(b), "neutral": float(n)}
        for u, s, b, n in zip(
            uniq.tolist(), sell_w.tolist(), buy_w.tolist(), neut_w.tolist(), strict=True
        )
    ]
    return {
        "from": from_ms,
        "to": to_ms,
        "step": step,
        "source": "trades" if trades else "quote-ticks" if count else "empty",
        "count": count,
        "rows": out_rows,
    }


def aggregate_footprint(rows: Any, step: float, from_ms: int, to_ms: int) -> dict[str, Any]:
    if not isfinite(step) or step <= 0:
        raise ValueError("Price step must be positive")
    fast = _aggregate_numpy(rows, step, from_ms, to_ms)
    if fast is not None:
        return fast
    # A quote may retain last/volume from an earlier trade. Its flags must
    # actually identify a trade event before counting executed volume again.
    trades = any(from_ms <= int(row["time_msc"]) < to_ms and _trade(row) for row in rows)
    levels: dict[int, list[float]] = {}
    previous_price = 0.0
    previous_side = 0
    count = 0
    for row in rows:
        stamp = int(row["time_msc"])
        if stamp >= to_ms:
            continue
        bid, ask = _number(row, "bid"), _number(row, "ask")
        if trades:
            if not _trade(row):
                continue
            price = _number(row, "last")
            weight = _number(row, "volume_real") or _number(row, "volume")
            flags = int(_number(row, "flags"))
            flags_side = flags & (32 | 64)
            if flags_side:
                side = 1 if flags_side == 32 else -1 if flags_side == 64 else 0
            elif ask > 0 and price >= ask:
                side = 1
            elif bid > 0 and price <= bid:
                side = -1
            else:
                side = (
                    (
                        1
                        if price > previous_price
                        else -1 if price < previous_price else previous_side
                    )
                    if previous_price
                    else 0
                )
            reference = price
        else:
            if bid <= 0:
                continue
            price, weight = bid, 1.0
            reference = (bid + ask) / 2 if ask >= bid else bid
            side = (
                (
                    1
                    if reference > previous_price
                    else -1 if reference < previous_price else previous_side
                )
                if previous_price
                else 0
            )
        previous_price, previous_side = reference, side
        # Pre-range quotes only seed the tick rule; never enter the profile.
        if stamp < from_ms:
            continue
        index = int(price / step + 0.5)
        cell = levels.setdefault(index, [0.0, 0.0, 0.0])
        cell[1 if side > 0 else 0 if side < 0 else 2] += weight
        count += 1
    return {
        "from": from_ms,
        "to": to_ms,
        "step": step,
        "source": "trades" if trades else "quote-ticks" if count else "empty",
        "count": count,
        "rows": [
            {"price": round(index * step, 10), "sell": cell[0], "buy": cell[1], "neutral": cell[2]}
            for index, cell in sorted(levels.items())
        ],
    }
