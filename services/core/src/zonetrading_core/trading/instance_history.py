"""Read-only worker history with the existing Core closed-trade envelope."""

from datetime import UTC, datetime, timedelta


def read_instance_history(mt5, limit: int = 100):
    if not 1 <= limit <= 1000:
        raise ValueError("History limit must be between 1 and 1000")
    end = datetime.now(UTC)
    rows = mt5.history_deals_get(end - timedelta(days=365), end)
    if rows is None:
        raise RuntimeError("MT5 history unavailable")
    closed = [
        row
        for row in rows
        if row.entry in (mt5.DEAL_ENTRY_OUT, mt5.DEAL_ENTRY_OUT_BY, mt5.DEAL_ENTRY_INOUT)
    ]
    closed.sort(key=lambda row: row.time, reverse=True)
    # The opening deal of each position supplies the entry price and time, so
    # charts can draw MT5-style entry/exit arrows joined by a line.
    openings = {}
    for row in sorted(rows, key=lambda row: row.time):
        if row.entry == getattr(mt5, "DEAL_ENTRY_IN", 0):
            openings.setdefault(getattr(row, "position_id", None), row)

    def timestamp(seconds):
        return datetime.fromtimestamp(seconds, UTC).isoformat().replace("+00:00", "Z")

    def opening(row):
        position = getattr(row, "position_id", None)
        return openings.get(position, row) if position else row

    return [
        {
            "id": str(row.ticket),
            "symbolName": str(row.symbol),
            "side": "LONG" if row.type == mt5.DEAL_TYPE_SELL else "SHORT",
            "quantity": float(row.volume),
            "entryPrice": float(opening(row).price),
            "exitPrice": float(row.price),
            "commission": float(row.commission),
            "realizedPnl": float(row.profit),
            "openedAt": timestamp(opening(row).time),
            "closedAt": timestamp(row.time),
        }
        for row in closed[:limit]
    ]
