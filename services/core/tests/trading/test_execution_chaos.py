"""Chaos & failure-mode tests for MT5 live execution, reconciliation, and connector relay.

Covers the core execution safety invariants:
1. Uncertain `order_send` (`None`) persists `unknown` and NEVER retries a duplicate order.
2. Partial fills during uncertain sends reconcile cleanly to `TRADE_RETCODE_DONE_PARTIAL`.
3. Retry of an `unknown` request ID reconciles against broker positions/deal history without
   calling `order_send` again.
4. Connector timeout (`NoAnswer`) mid-POST returns 504 `trade_result_unknown` and never resends.
"""

from __future__ import annotations

import os
import sqlite3
import tempfile
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

from fastapi import HTTPException

from zonetrading_core.market.priority_lock import PriorityLock
from zonetrading_core.trading.live import live_trading as lt


class _FakeMt5:
    TRADE_ACTION_DEAL = 1
    TRADE_ACTION_PENDING = 5
    TRADE_ACTION_SLTP = 6
    TRADE_ACTION_MODIFY = 7
    TRADE_ACTION_REMOVE = 8
    ORDER_TYPE_BUY = 0
    ORDER_TYPE_SELL = 1
    ORDER_TYPE_BUY_LIMIT = 2
    ORDER_TYPE_SELL_LIMIT = 3
    ORDER_TYPE_BUY_STOP = 4
    ORDER_TYPE_SELL_STOP = 5
    POSITION_TYPE_BUY = 0
    POSITION_TYPE_SELL = 1
    ORDER_TIME_GTC = 0
    ORDER_FILLING_FOK = 0
    ORDER_FILLING_IOC = 1
    ORDER_FILLING_RETURN = 2
    SYMBOL_TRADE_EXECUTION_MARKET = 2
    TRADE_RETCODE_DONE = 10009
    TRADE_RETCODE_DONE_PARTIAL = 10010
    TRADE_RETCODE_PLACED = 10008
    TRADE_RETCODE_NO_CHANGES = 10025

    def __init__(self) -> None:
        self.send_calls = 0
        self.send_result = None
        self.positions: list[SimpleNamespace] = []
        self.orders: list[SimpleNamespace] = []
        self.deals: list[SimpleNamespace] = []

    def account_info(self):
        return SimpleNamespace(
            login=1001,
            server="Demo-Server",
            trade_allowed=True,
            trade_expert=True,
            trade_mode=0,
            balance=10000.0,
            equity=10000.0,
            currency="USD",
        )

    def terminal_info(self):
        return SimpleNamespace(trade_allowed=True, tradeapi_disabled=False)

    def symbol_info(self, _symbol):
        return SimpleNamespace(
            visible=True,
            digits=2,
            point=0.01,
            volume_min=0.01,
            volume_max=100.0,
            volume_step=0.01,
            filling_mode=3,
            trade_exemode=0,
            trade_stops_level=0,
            trade_freeze_level=0,
        )

    def symbol_info_tick(self, _symbol):
        return SimpleNamespace(bid=2600.0, ask=2600.2, time_msc=int(time.time() * 1000))

    def order_check(self, _req):
        return SimpleNamespace(retcode=0, comment="ok")

    def order_send(self, _req):
        self.send_calls += 1
        return self.send_result

    def positions_get(self, **_kwargs):
        return tuple(self.positions)

    def orders_get(self, **_kwargs):
        return tuple(self.orders)

    def history_deals_get(self, _start, _end):
        return tuple(self.deals)

    def last_error(self):
        return (-1, "timeout")


def _make_broker(mt5: _FakeMt5) -> lt.LiveTrading:
    return lt.LiveTrading(
        mt5,
        PriorityLock(),
        lambda: None,
        lambda s: s,
        lambda _a: {},
        lambda _p: {},
        lambda _t: "",
    )


def _place_input(request_id: str, quantity: float = 1.0) -> lt.TradeInput:
    return lt.TradeInput(
        requestId=request_id,
        login=1001,
        server="Demo-Server",
        action="place",
        symbol="XAUUSD",
        side="BUY",
        kind="MARKET",
        quantity=quantity,
    )


class ExecutionChaosTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.be_patch = patch.object(
            lt.LiveTrading,
            "_break_even_storage_path",
            return_value=Path(self.tmp.name) / "triggers.json",
        )
        self.be_patch.start()
        self.env_patch = patch.dict(
            os.environ,
            {"OPENCHARTS_USERS_DB": str(Path(self.tmp.name) / "users.sqlite3")},
        )
        self.env_patch.start()
        lt.close_orders_db()

    def tearDown(self) -> None:
        lt.close_orders_db()
        self.env_patch.stop()
        self.be_patch.stop()
        self.tmp.cleanup()

    def test_uncertain_send_never_duplicates_on_retry_and_reconciles_when_filled_later(self):
        mt5 = _FakeMt5()
        broker = _make_broker(mt5)
        body = _place_input("req-chaos-001", quantity=1.0)

        with patch(
            "zonetrading_core.trading.live.live_trading_bulk.send", return_value=(False, None)
        ):
            # 1) Broker returns None -> 502 unknown, persisted in idempotency table.
            with self.assertRaises(HTTPException) as err1:
                broker.execute(body)
            self.assertEqual(err1.exception.status_code, 502)
            self.assertEqual(mt5.send_calls, 1)

            # 2) Immediate retry with same requestId MUST NOT call order_send a second time.
            with self.assertRaises(HTTPException) as err2:
                broker.execute(body)
            self.assertEqual(err2.exception.status_code, 502)
            self.assertEqual(mt5.send_calls, 1)

            # 3) Broker actually filled the order slightly later -> retry reconciles read-only!
            mt5.positions.append(
                SimpleNamespace(
                    ticket=777001,
                    symbol="XAUUSD",
                    type=mt5.POSITION_TYPE_BUY,
                    comment=lt._request_comment_tag("req-chaos-001"),
                    magic=2601029,
                    volume=1.0,
                    price_open=2600.2,
                    time=time.time(),
                )
            )
            reconciled = broker.execute(body)
            self.assertEqual(mt5.send_calls, 1)
            self.assertEqual(reconciled["order"], "777001")
            self.assertEqual(reconciled["retcode"], mt5.TRADE_RETCODE_DONE)

    def test_uncertain_send_reconciles_partial_fill_and_closed_deal_history(self):
        mt5 = _FakeMt5()
        broker = _make_broker(mt5)

        # Case A: partial fill (0.4 of 1.0 lot) appears in positions after None return.
        body_a = _place_input("req-partial-001", quantity=1.0)
        mt5.positions.append(
            SimpleNamespace(
                ticket=888001,
                symbol="XAUUSD",
                type=mt5.POSITION_TYPE_BUY,
                comment=lt._request_comment_tag("req-partial-001"),
                magic=2601029,
                volume=0.4,
                price_open=2600.2,
                time=time.time(),
            )
        )
        with patch(
            "zonetrading_core.trading.live.live_trading_bulk.send", return_value=(False, None)
        ):
            res_a = broker.execute(body_a)
        self.assertEqual(res_a["retcode"], mt5.TRADE_RETCODE_DONE_PARTIAL)
        self.assertAlmostEqual(res_a["volume"], 0.4)
        self.assertEqual(res_a["order"], "888001")

        # Case B: order filled and instantly closed -> found in broker deal history.
        mt5.positions.clear()
        body_b = _place_input("req-deal-hist-002", quantity=0.5)
        mt5.deals.append(
            SimpleNamespace(
                ticket=999002,
                order=999001,
                position_id=999001,
                symbol="XAUUSD",
                type=mt5.ORDER_TYPE_BUY,
                comment=lt._request_comment_tag("req-deal-hist-002"),
                magic=2601029,
                volume=0.5,
                price=2600.2,
                time=time.time(),
            )
        )
        with patch(
            "zonetrading_core.trading.live.live_trading_bulk.send", return_value=(False, None)
        ):
            res_b = broker.execute(body_b)
        self.assertEqual(res_b["retcode"], mt5.TRADE_RETCODE_DONE)
        self.assertEqual(res_b["deal"], "999002")
        self.assertEqual(res_b["order"], "999001")

    def test_reused_request_id_with_different_payload_returns_409(self):
        mt5 = _FakeMt5()
        broker = _make_broker(mt5)
        with patch(
            "zonetrading_core.trading.live.live_trading_bulk.send", return_value=(False, None)
        ):
            with self.assertRaises(HTTPException):
                broker.execute(_place_input("req-conflict-1", quantity=0.5))
            with self.assertRaises(HTTPException) as conflict:
                broker.execute(_place_input("req-conflict-1", quantity=1.5))
            self.assertEqual(conflict.exception.status_code, 409)
            self.assertEqual(mt5.send_calls, 1)

    def test_idempotency_read_failure_fails_closed_without_calling_order_send(self):
        mt5 = _FakeMt5()
        broker = _make_broker(mt5)
        with (
            patch(
                "zonetrading_core.trading.live.live_trading._orders_db",
                side_effect=sqlite3.OperationalError("database is locked"),
            ),
            patch(
                "zonetrading_core.trading.live.live_trading_bulk.send", return_value=(False, None)
            ),
        ):
            with self.assertRaises(HTTPException) as err:
                broker.execute(_place_input("req-db-read-fail"))
            self.assertEqual(err.exception.status_code, 503)
            self.assertEqual(mt5.send_calls, 0)

    def test_idempotency_pending_write_failure_fails_closed_without_calling_order_send(self):
        mt5 = _FakeMt5()
        broker = _make_broker(mt5)
        real_orders_db = lt._orders_db
        calls = {"n": 0}

        def fail_on_second_call():
            calls["n"] += 1
            if calls["n"] >= 2:
                raise sqlite3.OperationalError("database or disk is full")
            return real_orders_db()

        with (
            patch(
                "zonetrading_core.trading.live.live_trading._orders_db",
                side_effect=fail_on_second_call,
            ),
            patch(
                "zonetrading_core.trading.live.live_trading_bulk.send", return_value=(False, None)
            ),
        ):
            with self.assertRaises(HTTPException) as err:
                broker.execute(_place_input("req-db-write-fail"))
            self.assertEqual(err.exception.status_code, 503)
            self.assertEqual(mt5.send_calls, 0)

    def test_reconciliation_never_confuses_two_same_symbol_volume_group_orders(self):
        mt5 = _FakeMt5()
        broker = _make_broker(mt5)
        req_a = lt.TradeInput(
            requestId="req-order-A",
            login=1001,
            server="Demo-Server",
            action="place",
            symbol="XAUUSD",
            side="BUY",
            kind="MARKET",
            quantity=0.1,
            group="G1",
        )
        req_b = lt.TradeInput(
            requestId="req-order-B",
            login=1001,
            server="Demo-Server",
            action="place",
            symbol="XAUUSD",
            side="BUY",
            kind="MARKET",
            quantity=0.1,
            group="G1",
        )
        with patch(
            "zonetrading_core.trading.live.live_trading_bulk.send", return_value=(False, None)
        ):
            # 1) Request A times out (order_send returns None) -> 502 unknown.
            with self.assertRaises(HTTPException) as err_a:
                broker.execute(req_a)
            self.assertEqual(err_a.exception.status_code, 502)

            # 2) Request B (same symbol, volume, side, group!) fills normally on broker.
            mt5.send_result = SimpleNamespace(
                retcode=mt5.TRADE_RETCODE_DONE,
                order=2002,
                deal=2003,
                volume=0.1,
                price=2600.2,
                comment="Done",
            )
            res_b = broker.execute(req_b)
            self.assertEqual(res_b["order"], "2002")
            mt5.positions.append(
                SimpleNamespace(
                    ticket=2002,
                    symbol="XAUUSD",
                    type=mt5.POSITION_TYPE_BUY,
                    comment=lt._request_comment_tag("req-order-B", "G1"),
                    magic=2601029,
                    volume=0.1,
                    price_open=2600.2,
                    time=time.time(),
                )
            )

            # 3) Retry Request A MUST NOT mis-reconcile to Request B's position!
            mt5.send_result = None
            with self.assertRaises(HTTPException) as err_a2:
                broker.execute(req_a)
            self.assertEqual(err_a2.exception.status_code, 502)
            self.assertEqual(mt5.send_calls, 2)  # 1 for A + 1 for B; never retried A!

    def test_reconciliation_rejects_ambiguous_multiple_candidates(self):
        mt5 = _FakeMt5()
        broker = _make_broker(mt5)
        tag = lt._request_comment_tag("req-ambig-1")
        for ticket in (3001, 3002):
            mt5.positions.append(
                SimpleNamespace(
                    ticket=ticket,
                    symbol="XAUUSD",
                    type=mt5.POSITION_TYPE_BUY,
                    comment=tag,
                    magic=2601029,
                    volume=1.0,
                    price_open=2600.2,
                    time=time.time(),
                )
            )
        with patch(
            "zonetrading_core.trading.live.live_trading_bulk.send", return_value=(False, None)
        ):
            with self.assertRaises(HTTPException) as err:
                broker.execute(_place_input("req-ambig-1", quantity=1.0))
            self.assertEqual(err.exception.status_code, 502)

    def test_duplicate_concurrent_request_only_sends_once(self):
        import concurrent.futures

        mt5 = _FakeMt5()

        def slow_send(_req):
            mt5.send_calls += 1
            time.sleep(0.05)
            return SimpleNamespace(
                retcode=mt5.TRADE_RETCODE_DONE,
                order=4001,
                deal=4002,
                volume=0.5,
                price=2600.2,
                comment="Done",
            )

        mt5.order_send = slow_send
        broker = _make_broker(mt5)
        req = _place_input("req-concurrent-1", quantity=0.5)
        with patch(
            "zonetrading_core.trading.live.live_trading_bulk.send", return_value=(False, None)
        ):
            with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
                f1 = pool.submit(broker.execute, req)
                f2 = pool.submit(broker.execute, req)
                r1, r2 = f1.result(), f2.result()
        self.assertEqual(mt5.send_calls, 1)
        self.assertEqual(r1["order"], "4001")
        self.assertEqual(r2["order"], "4001")

    def test_core_restart_mid_order_reconciles_from_sqlite_without_resending(self):
        mt5 = _FakeMt5()
        broker1 = _make_broker(mt5)
        req = _place_input("req-restart-001", quantity=0.5)

        with patch(
            "zonetrading_core.trading.live.live_trading_bulk.send", return_value=(False, None)
        ):
            with self.assertRaises(HTTPException) as err:
                broker1.execute(req)
            self.assertEqual(err.exception.status_code, 502)
            self.assertEqual(mt5.send_calls, 1)

            # Simulate Core restart: brand-new LiveTrading instance (empty in-memory results),
            # and broker meanwhile filled the order.
            broker2 = _make_broker(mt5)
            mt5.positions.append(
                SimpleNamespace(
                    ticket=5001,
                    symbol="XAUUSD",
                    type=mt5.POSITION_TYPE_BUY,
                    comment=lt._request_comment_tag("req-restart-001"),
                    magic=2601029,
                    volume=0.5,
                    price_open=2600.2,
                    time=time.time(),
                )
            )
            reconciled = broker2.execute(req)
        self.assertEqual(mt5.send_calls, 1)
        self.assertEqual(reconciled["order"], "5001")
        self.assertEqual(reconciled["retcode"], mt5.TRADE_RETCODE_DONE)

    def test_account_switch_during_pending_request_never_reconciles_wrong_account(self):
        mt5 = _FakeMt5()
        broker = _make_broker(mt5)
        req = _place_input("req-acct-switch", quantity=0.5)
        with patch(
            "zonetrading_core.trading.live.live_trading_bulk.send", return_value=(False, None)
        ):
            with self.assertRaises(HTTPException) as err1:
                broker.execute(req)
            self.assertEqual(err1.exception.status_code, 502)

            mt5.account_info = lambda: SimpleNamespace(
                login=2002,
                server="Demo-Server",
                trade_allowed=True,
                trade_expert=True,
                trade_mode=0,
            )
            mt5.positions.append(
                SimpleNamespace(
                    ticket=6001,
                    symbol="XAUUSD",
                    type=mt5.POSITION_TYPE_BUY,
                    comment=lt._request_comment_tag("req-acct-switch"),
                    magic=2601029,
                    volume=0.5,
                    price_open=2600.2,
                    time=time.time(),
                )
            )
            with self.assertRaises(HTTPException) as err2:
                broker.execute(req)
            self.assertEqual(err2.exception.status_code, 502)
            self.assertEqual(mt5.send_calls, 1)

    def test_multi_broker_ny_close_dst_clock_profile(self):
        from datetime import UTC, datetime

        from zonetrading_core.market.broker_clock import BrokerClock

        for identity in ("Pepperstone Group Limited Pepperstone-Demo", "FTMO Global FTMO-Server"):
            clock = BrokerClock("auto")
            summer_utc = datetime(2026, 7, 15, 12, 0, tzinfo=UTC).timestamp()
            clock.observe(summer_utc + 10800, summer_utc, identity)
            self.assertEqual(clock.mode, "ny-close")
            winter_utc = datetime(2026, 1, 15, 12, 0, tzinfo=UTC).timestamp()
            self.assertEqual(clock.offset(winter_utc), 7200)
            self.assertEqual(clock.offset(summer_utc), 10800)

    def test_connector_post_timeout_returns_504_and_retry_never_duplicates_mt5_order(self):
        """End-to-end: Connector relays POST -> Core executes once -> response lost (NoAnswer)
        -> Connector route returns 504 trade_result_unknown -> retry with same requestId
        replays stored result and NEVER calls mt5.order_send a second time."""
        import json

        from fastapi import FastAPI
        from fastapi.testclient import TestClient

        from zonetrading_core.connector import routes as connector_routes

        mt5 = _FakeMt5()
        mt5.send_result = SimpleNamespace(
            retcode=mt5.TRADE_RETCODE_DONE,
            order=71001,
            deal=71002,
            volume=0.25,
            price=2600.2,
            comment="Done",
        )
        broker = _make_broker(mt5)

        app = FastAPI()
        app.include_router(connector_routes.router)
        relay_attempts = {"n": 0}

        async def fake_relay_ask(_cid, _uid, message, _timeout):
            relay_attempts["n"] += 1
            body = lt.TradeInput.model_validate_json(message["body"])
            with patch(
                "zonetrading_core.trading.live.live_trading_bulk.send",
                return_value=(False, None),
            ):
                result = broker.execute(body)
            if relay_attempts["n"] == 1:
                # Response lost on the wire after Core already executed on MT5!
                raise connector_routes.NoAnswer("connector dropped before reply")
            return 200, json.dumps(result).encode("utf-8")

        payload = {
            "requestId": "req-conn-timeout-e2e-1",
            "login": 1001,
            "server": "Demo-Server",
            "action": "place",
            "symbol": "XAUUSD",
            "side": "BUY",
            "kind": "MARKET",
            "quantity": 0.25,
        }
        with (
            patch.object(connector_routes, "_user_id", side_effect=lambda _auth: "u-chaos-1"),
            patch.object(connector_routes.store, "owned", return_value=[{"id": "conn-1"}]),
            patch.object(connector_routes, "check_origin", return_value=None),
            patch.object(connector_routes.hub, "ask", side_effect=fake_relay_ask),
        ):
            client = TestClient(app)
            # 1) First POST: Core executes on MT5, response is lost -> 504 trade_result_unknown.
            r1 = client.post(
                "/api/connector/conn-1/mt5/trade",
                headers={"Authorization": "Bearer test"},
                json=payload,
            )
            self.assertEqual(r1.status_code, 504)
            self.assertEqual(r1.json()["detail"]["code"], "trade_result_unknown")
            self.assertEqual(mt5.send_calls, 1)

            # 2) Simulate Core restart (empty in-memory results) + client retry with same requestId.
            broker = _make_broker(mt5)
            r2 = client.post(
                "/api/connector/conn-1/mt5/trade",
                headers={"Authorization": "Bearer test"},
                json=payload,
            )
            self.assertEqual(r2.status_code, 200)
            self.assertEqual(r2.json()["order"], "71001")
            # MT5 order_send was called EXACTLY ONCE across timeout + Core restart + retry!
            self.assertEqual(mt5.send_calls, 1)
