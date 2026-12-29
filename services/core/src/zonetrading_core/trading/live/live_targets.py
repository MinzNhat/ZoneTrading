"""Validated position targets. All access is serialized by the owner's MT5 lock."""

from math import isfinite
from uuid import uuid4

from fastapi import HTTPException


def validate_targets(levels, position, info, quote, final_tp):
    sign = 1 if position.type == 0 else -1
    reference = quote.bid if sign == 1 else quote.ask
    remaining = float(position.volume)
    ids = set()
    result = []
    for target in sorted(levels, key=lambda t: t.price * sign):
        if target.id in ids:
            raise HTTPException(400, "Each TP needs a unique ID.")
        ids.add(target.id)
        price, quantity = target.price, target.quantity
        step = info.trade_tick_size or info.point
        if (
            not isfinite(price)
            or price <= 0
            or (price - reference) * sign <= 0
            or abs(price / step - round(price / step)) > 1e-5
        ):
            raise HTTPException(
                400, "Partial TP price must follow tick size and be beyond current Bid/Ask."
            )
        if final_tp and (price - final_tp) * sign >= 0:
            raise HTTPException(400, "Partial TP must be before the broker's final TP.")
        if (
            not isfinite(quantity)
            or quantity < info.volume_min - 1e-9
            or abs(quantity / info.volume_step - round(quantity / info.volume_step)) > 1e-6
        ):
            raise HTTPException(
                400, "Partial TP lots must follow the broker's minimum and lot step."
            )
        remaining = round(remaining - quantity, 8)
        if remaining < -1e-9 or 1e-9 < remaining < info.volume_min - 1e-9:
            raise HTTPException(
                400, "TP allocation exceeds available lots or leaves less than the broker minimum."
            )
        result.append(
            {
                "id": target.id,
                "price": price,
                "quantity": quantity,
                "status": "active",
                "requestId": f"tp-{uuid4()}",
            }
        )
    return result


def validate_pending_targets(levels, side_sign, entry_price, volume, info, final_tp):
    """Validate partial TP levels for a pending Limit/Stop order against its entry price."""
    sign = 1 if side_sign >= 0 else -1
    remaining = float(volume)
    ids = set()
    result = []
    for target in sorted(levels, key=lambda t: t.price * sign):
        if target.id in ids:
            raise HTTPException(400, "Each TP needs a unique ID.")
        ids.add(target.id)
        price, quantity = target.price, target.quantity
        step = info.trade_tick_size or info.point
        if (
            not isfinite(price)
            or price <= 0
            or (price - entry_price) * sign <= 0
            or abs(price / step - round(price / step)) > 1e-5
        ):
            raise HTTPException(
                400, "Partial TP price must follow tick size and be on the profit side of entry."
            )
        if final_tp and (price - final_tp) * sign >= 0:
            raise HTTPException(400, "Partial TP must be before the broker's final TP.")
        if (
            not isfinite(quantity)
            or quantity < info.volume_min - 1e-9
            or abs(quantity / info.volume_step - round(quantity / info.volume_step)) > 1e-6
        ):
            raise HTTPException(
                400, "Partial TP lots must follow the broker's minimum and lot step."
            )
        remaining = round(remaining - quantity, 8)
        if remaining < -1e-9 or 1e-9 < remaining < info.volume_min - 1e-9:
            raise HTTPException(
                400, "TP allocation exceeds available lots or leaves less than the broker minimum."
            )
        result.append(
            {
                "id": target.id,
                "price": price,
                "quantity": quantity,
                "status": "active",
                "requestId": f"tp-{uuid4()}",
            }
        )
    return result


def normalize_targets(levels):
    """Ensure every stored partial TP entry has active status and a unique requestId."""
    result = []
    for target in levels or []:
        if not isinstance(target, dict):
            continue
        status = target.get("status", "active")
        if status == "executing":
            status = "error"
        result.append(
            {
                "id": str(target["id"]),
                "price": float(target["price"]),
                "quantity": float(target["quantity"]),
                "status": status,
                "requestId": str(target.get("requestId") or f"tp-{uuid4()}"),
                **({"error": target["error"]} if target.get("error") else {}),
            }
        )
    return result


def fit_targets(levels, quantity, info, side):
    remaining = quantity
    result = []
    for target in sorted(levels, key=lambda t: t["price"] * (1 if side == 0 else -1)):
        if remaining < info.volume_min - 1e-9:
            break
        lots = round(min(target["quantity"], remaining), 8)
        if lots < info.volume_min - 1e-9:
            continue
        if 1e-9 < remaining - lots < info.volume_min - 1e-9:
            lots = remaining
        result.append({**target, "quantity": lots})
        remaining = round(remaining - lots, 8)
    return result
