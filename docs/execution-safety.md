# MT5 Execution Safety & Risk Management

Live order routing in ZoneTrading is designed around one non-negotiable rule:
**never send a duplicate order when the broker outcome is unknown.**

## Safety Invariants

1. **Atomic, Fail-Closed, Full-Durability Idempotency (`services/core/.../trading/live/live_trading.py`)**
   - Every trade request carries a client-generated `requestId` and payload `signature`.
   - `_orders_db()` enforces `PRAGMA synchronous=FULL` (WAL mode) so committed `PENDING_SEND`
     reservations survive power loss / OS crashes.
   - `_claim_idempotency` atomically reserves `requestId` across all `LiveTrading` instances and
     processes using `BEGIN IMMEDIATE` + `INSERT OR IGNORE`: only the single winner that claims
     `PENDING_SEND` may invoke `order_send`.
   - Both `_load_idempotency` and `_claim_idempotency` are strictly **fail-closed**: if SQLite
     is locked, full, or returns any I/O error, Core raises `503 Service Unavailable` and
     **never calls `order_send`**.
   - Reusing a `requestId` with a different payload, `login`, or `server` is rejected with
     `409 Conflict`.

## Live Demo & MetaEditor Verification (v1.0.0)

- **Fast EA (`services/connector/ea/ZoneTradingFast.mq5`)**: compiled with real `MetaEditor64.exe`
  (`0 errors, 0 warnings`, `.ex5` generated cleanly).
- **Live IC Markets Demo (`ICMarketsSC-Demo`, Hedging)**: verified end-to-end pending `BUY LIMIT`
  (unique `ZoneT r:<hash>` broker comment + idempotent replay + cancel) and market `BUY`
  (unique broker comment + idempotent replay + close) with zero duplicate orders.
2. **Collision-Free Reconciliation (`_request_comment_tag` + `_reconcile_uncertain_place`)**
   - Every live `place` order carries `magic = 2601029` and a unique per-request correlation tag
     in the MT5 comment (`ZoneT r:<sha256(requestId)[:12]>` or `ZoneT g:<group> r:<sha256[:8]>`,
     always `<= 31` chars).
   - If `mt5.order_send` returns `None` (timeout / terminal disconnect) or raises, Core performs
     a **read-only reconciliation** matching **exact per-request comment**, symbol, magic,
     **side/order type**, volume (`0 < volume <= requested`), and timestamp across:
     - `positions_get` (full fills and partial fills → `TRADE_RETCODE_DONE_PARTIAL`),
     - `orders_get` (pending LIMIT/STOP orders), and
     - `history_deals_get` (orders filled and immediately closed).
   - **Ambiguity rejection**: if more than one broker candidate matches, reconciliation refuses
     to guess and returns `None` (`502`). Two identical orders with different `requestId`s (same
     symbol, volume, side, and group) can never cross-match.
   - Retrying an `unknown` or `PENDING_SEND` `requestId` runs read-only reconciliation only — it
     **never** calls `order_send` a second time.
3. **Connector Disconnect / Timeout Mid-Order (`services/core/.../connector/routes.py`)**
   - Relayed `POST` trade calls never auto-retry on `NoAnswer`. The server immediately returns
     `504 trade_result_unknown` and prompts the trader to verify broker positions.
4. **Partial Fills & Risk Guards**
   - `TRADE_RETCODE_DONE_PARTIAL` is accepted as an executed fill on open orders and explicitly
     surfaced on partial-TP targets so remaining exposure is never silently dropped.
   - Stale quotes (`> 15s`), account login/server changes, and demo/real `expectedTradeMode`
     mismatches are rejected with `409` before `order_send`.
   - Zoni AI and MCP have no access to the `Broker` port or any order-execution endpoint.

## Running the Execution Chaos Test Suite

```sh
cd services/core
pytest tests/trading/test_execution_chaos.py tests/trading/test_live_trading.py tests/trading/test_fast_trade.py
```
