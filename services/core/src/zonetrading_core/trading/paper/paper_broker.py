"""Persistent paper execution. This module never imports or sends broker orders."""

from copy import deepcopy
from datetime import UTC, datetime
from math import isfinite

from fastapi import HTTPException


def now_iso():
    return datetime.now(UTC).isoformat()


def new_book():
    return {
        "version": 1,
        "balance": 100000.0,
        "nextTicket": 1,
        "positions": [],
        "orders": [],
        "history": [],
        "receipts": {},
    }


def validate_quote(value):
    if not value or any(
        not isinstance(value.get(key), (int, float)) or not isfinite(value[key]) or value[key] <= 0
        for key in ("bid", "ask")
    ):
        raise HTTPException(503, "A current market quote is required for paper execution.")
    if value["ask"] < value["bid"]:
        raise HTTPException(503, "Market spread is invalid.")
    return value


def validate_volume(quantity, instrument, available=None):
    minimum = float(instrument.get("minLot", 0.01))
    step = float(instrument.get("lotStep", 0.01))
    maximum = float(instrument.get("maxLot", 1000))
    if not quantity or quantity < minimum - 1e-8 or quantity > maximum + 1e-8:
        raise HTTPException(422, "Quantity is outside the instrument lot limits.")
    if abs(quantity / step - round(quantity / step)) > 1e-6:
        raise HTTPException(422, "Quantity must match the instrument lot step.")
    if available is not None and quantity > available + 1e-8:
        raise HTTPException(422, "Quantity exceeds the remaining position.")


def validate_brackets(side, entry, stop, target):
    sign = 1 if side in {"BUY", "LONG"} else -1
    if stop and (stop - entry) * sign >= 0:
        raise HTTPException(422, "Stop loss must be on the loss side of entry.")
    if target and (target - entry) * sign <= 0:
        raise HTTPException(422, "Take profit must be on the profit side of entry.")


def validate_pending(side, kind, entry, quote):
    reference = quote["ask"] if side == "BUY" else quote["bid"]
    distance = (entry - reference) * (1 if side == "BUY" else -1)
    if (kind == "LIMIT" and distance >= 0) or (kind == "STOP" and distance <= 0):
        raise HTTPException(422, "Pending entry is on the wrong side of the market.")


def validate_be_trigger(side, entry, trigger):
    if trigger and (trigger - entry) * (1 if side in {"BUY", "LONG"} else -1) <= 0:
        raise HTTPException(
            422, "Break-even trigger must be beyond entry in the profitable direction."
        )


def validate_partial_targets(targets, side, entry, quantity, instrument):
    result = []
    ids = set()
    for item in targets or []:
        level = item.model_dump() if hasattr(item, "model_dump") else dict(item)
        if level["id"] in ids:
            raise HTTPException(422, "Partial target IDs must be unique.")
        ids.add(level["id"])
        validate_volume(level["quantity"], instrument)
        validate_brackets(side, entry, None, level["price"])
        result.append({**level, "status": "active"})
    if sum(level["quantity"] for level in result) > quantity + 1e-8:
        raise HTTPException(422, "Partial targets exceed position quantity.")
    return result


def next_ticket(book):
    ticket = str(book["nextTicket"])
    book["nextTicket"] += 1
    return ticket


def position_from_order(order, price, instrument):
    return {
        "id": order["id"],
        "accountId": "1",
        "symbolName": order["symbolName"],
        "side": "LONG" if order["side"] == "BUY" else "SHORT",
        "quantity": order["quantity"],
        "entryPrice": price,
        "currentPrice": price,
        "stopLoss": order.get("stopLoss"),
        "takeProfit": order.get("takeProfit"),
        "partialTakeProfits": deepcopy(order.get("partialTakeProfits", [])),
        "breakEvenTrigger": order.get("breakEvenTrigger"),
        "contractSize": instrument.get("valuePerPrice", 1),
        "instrument": instrument,
        "unrealizedPnl": 0,
        "margin": 0,
        "openedAt": now_iso(),
        "swap": 0,
        "comment": order.get("comment"),
    }


def paper_comment(group):
    """Grid/cluster tags use the same "g:<group>" comment marker as live MT5."""
    return f"Paper trade g:{group}" if group else "Paper trade"


def close_position(book, position, quantity, price):
    sign = 1 if position["side"] == "LONG" else -1
    pnl = (
        (price - position["entryPrice"])
        * sign
        * quantity
        * position["instrument"].get("valuePerPrice", 1)
    )
    book["balance"] += pnl
    book["history"].insert(
        0,
        {
            "id": next_ticket(book),
            "symbolName": position["symbolName"],
            "side": position["side"],
            "quantity": quantity,
            "entryPrice": position["entryPrice"],
            "exitPrice": price,
            "realizedPnl": pnl,
            "commission": 0,
            "swap": 0,
            "openedAt": position["openedAt"],
            "closedAt": now_iso(),
            "isPartialClose": quantity < position["quantity"] - 1e-8,
        },
    )
    position["quantity"] = round(position["quantity"] - quantity, 8)
    if position["quantity"] <= 1e-8:
        book["positions"].remove(position)
    else:
        remaining = position["quantity"]
        for target in position.get("partialTakeProfits", []):
            if target["status"] == "active":
                target["quantity"] = min(target["quantity"], remaining)
                remaining -= target["quantity"]
                if target["quantity"] <= 1e-8:
                    target["status"] = "cancelled"
    book["history"] = book["history"][:10000]


def mark_book(book, quotes):
    for order in list(book["orders"]):
        quote = quotes.get(order["symbolName"])
        if not quote:
            continue
        entry = quote["ask"] if order["side"] == "BUY" else quote["bid"]
        sign = 1 if order["side"] == "BUY" else -1
        reached = (entry - order["price"]) * sign
        if (order["type"] == "LIMIT" and reached <= 0) or (
            order["type"] == "STOP" and reached >= 0
        ):
            book["orders"].remove(order)
            book["positions"].append(position_from_order(order, entry, order["instrument"]))
    for position in list(book["positions"]):
        quote = quotes.get(position["symbolName"])
        if not quote:
            continue
        sign = 1 if position["side"] == "LONG" else -1
        price = quote["bid"] if sign == 1 else quote["ask"]
        position["currentPrice"] = price
        trigger = position.get("breakEvenTrigger")
        if trigger and (price - trigger) * sign >= 0:
            current = position.get("stopLoss")
            position["stopLoss"] = (
                max(current or 0, position["entryPrice"])
                if sign == 1
                else min(current or float("inf"), position["entryPrice"])
            )
            position["breakEvenTrigger"] = None
            position["breakEvenTriggerStatus"] = "done"
        stop, target = position.get("stopLoss"), position.get("takeProfit")
        if (stop and (price - stop) * sign <= 0) or (target and (price - target) * sign >= 0):
            close_position(book, position, position["quantity"], price)
            continue
        for target in sorted(
            position.get("partialTakeProfits", []),
            key=lambda item: item["price"] * sign,
        ):
            if target["status"] == "active" and (price - target["price"]) * sign >= 0:
                target["status"] = "done"
                close_position(book, position, min(position["quantity"], target["quantity"]), price)
                if position not in book["positions"]:
                    break
        if position in book["positions"]:
            position["unrealizedPnl"] = (
                (price - position["entryPrice"])
                * sign
                * position["quantity"]
                * position["instrument"].get("valuePerPrice", 1)
            )


def execute_paper(book, body, quote, instrument):
    previous = book["receipts"].get(body.requestId)
    fingerprint = body.model_dump_json()
    if previous:
        if previous["fingerprint"] != fingerprint:
            raise HTTPException(409, "This request ID was already used for another order.")
        return previous["result"]
    if body.server != "ZoneTrading Paper" or body.login != 1:
        raise HTTPException(409, "Trading account changed. Review the order again.")
    quote = validate_quote(quote)
    price, quantity, ticket = 0, body.quantity or 0, str(body.ticket or "")
    if body.action == "place":
        if not body.symbol or not body.side:
            raise HTTPException(422, "Choose an instrument and order side.")
        validate_volume(quantity, instrument)
        price = quote["ask"] if body.side == "BUY" else quote["bid"]
        entry = price if body.kind == "MARKET" else body.price
        if not entry:
            raise HTTPException(422, "Pending orders require an entry price.")
        if body.kind != "MARKET":
            validate_pending(body.side, body.kind, entry, quote)
        validate_brackets(body.side, entry, body.stopLoss, body.takeProfit)
        validate_be_trigger(body.side, entry, body.breakEvenTrigger)
        targets = validate_partial_targets(body.targets, body.side, entry, quantity, instrument)
        ticket = next_ticket(book)
        order = {
            "id": ticket,
            "accountId": "1",
            "symbolName": body.symbol,
            "side": body.side,
            "type": body.kind,
            "quantity": quantity,
            "price": entry,
            "stopPrice": entry if body.kind == "STOP" else None,
            "stopLoss": body.stopLoss,
            "takeProfit": body.takeProfit,
            "partialTakeProfits": targets,
            "breakEvenTrigger": body.breakEvenTrigger,
            "status": "PENDING",
            "filledQuantity": 0,
            "avgFillPrice": None,
            "comment": paper_comment(getattr(body, "group", None)),
            "createdAt": now_iso(),
            "updatedAt": now_iso(),
            "instrument": instrument,
        }
        if body.kind == "MARKET":
            book["positions"].append(position_from_order(order, price, instrument))
        else:
            book["orders"].append(order)
    else:
        position = next((item for item in book["positions"] if item["id"] == ticket), None)
        order = next((item for item in book["orders"] if item["id"] == ticket), None)
        item = order if body.action in {"cancel", "modify-order"} else position or order
        if not item:
            raise HTTPException(404, "Paper position or order no longer exists.")
        instrument = item["instrument"]
        if body.action == "close":
            if not position:
                raise HTTPException(422, "Only open positions can be closed.")
            quantity = body.quantity or position["quantity"]
            validate_volume(quantity, instrument, position["quantity"])
            price = quote["bid"] if position["side"] == "LONG" else quote["ask"]
            close_position(book, position, quantity, price)
        elif body.action == "cancel":
            book["orders"].remove(item)
        elif body.action in {"modify-order", "modify-position"}:
            if (body.action == "modify-position" and not position) or (
                body.action == "modify-order" and not order
            ):
                raise HTTPException(422, "Choose the matching position or pending order.")
            stop = body.stopLoss if "stopLoss" in body.model_fields_set else item.get("stopLoss")
            target = (
                body.takeProfit if "takeProfit" in body.model_fields_set else item.get("takeProfit")
            )
            entry = body.price or item.get("entryPrice", item.get("price"))
            if order:
                validate_pending(item["side"], item["type"], entry, quote)
            reference = entry if order else quote["bid"] if item["side"] == "LONG" else quote["ask"]
            validate_brackets(item["side"], reference, stop, target)
            item.update({"stopLoss": stop or None, "takeProfit": target or None})
            if order and body.price:
                item["price"] = body.price
                item["stopPrice"] = body.price if item["type"] == "STOP" else None
            if body.targets is not None:
                item["partialTakeProfits"] = validate_partial_targets(
                    body.targets, item["side"], entry, item["quantity"], instrument
                )
        elif body.action == "set-targets":
            item["partialTakeProfits"] = validate_partial_targets(
                body.targets,
                item["side"],
                item.get("entryPrice", item.get("price")),
                item["quantity"],
                instrument,
            )
        elif body.action == "set-be-trigger":
            validate_be_trigger(
                item["side"],
                item.get("entryPrice", item.get("price")),
                body.breakEvenTrigger,
            )
            item["breakEvenTrigger"] = body.breakEvenTrigger
            item["breakEvenTriggerStatus"] = "active" if body.breakEvenTrigger else "disabled"
    result = {
        "order": ticket,
        "deal": ticket,
        "volume": quantity,
        "price": price,
        "retcode": 10009,
        "comment": "Paper execution",
        "mode": "paper",
    }
    book["receipts"][body.requestId] = {"fingerprint": fingerprint, "result": result}
    while len(book["receipts"]) > 1000:
        del book["receipts"][next(iter(book["receipts"]))]
    return result
