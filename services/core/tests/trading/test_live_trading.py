import json
import os
import tempfile
import time
import unittest
from pathlib import Path
from types import SimpleNamespace as NS
from unittest.mock import Mock, patch

from fastapi import HTTPException

from zonetrading_core.market.priority_lock import PriorityLock
from zonetrading_core.trading.copy.fake_broker import CONSTANTS as constants
from zonetrading_core.trading.live.live_trading import LiveTrading, TradeInput, check_origin


class LiveTradingTests(unittest.TestCase):
    def setUp(self):
        state_dir = tempfile.TemporaryDirectory()
        self.addCleanup(state_dir.cleanup)
        patcher = patch.object(
            LiveTrading,
            "_break_even_storage_path",
            return_value=Path(state_dir.name) / "triggers.json",
        )
        patcher.start()
        self.addCleanup(patcher.stop)
        db_env = patch.dict(
            os.environ, {"OPENCHARTS_USERS_DB": str(Path(state_dir.name) / "users.sqlite3")}
        )
        db_env.start()
        self.addCleanup(db_env.stop)
        from zonetrading_core.trading.live.live_trading import close_orders_db

        self.addCleanup(close_orders_db)
        # Constants only. All terminal functions are mocks; tests cannot trade.
        self.mt5 = NS(
            **{
                name: getattr(constants, name)
                for name in dir(constants)
                if name.startswith(("TRADE_", "ORDER_", "POSITION_", "SYMBOL_TRADE_"))
            }
        )
        self.account = NS(login=123, server="Test", trade_allowed=True, trade_expert=True)
        self.info = NS(
            volume_min=0.01,
            volume_max=100,
            volume_step=0.01,
            trade_tick_size=0.01,
            point=0.01,
            trade_stops_level=0,
            filling_mode=3,
            trade_exemode=constants.SYMBOL_TRADE_EXECUTION_MARKET,
        )
        self.position = NS(
            ticket=99,
            symbol="XAUUSD",
            volume=1.0,
            type=constants.POSITION_TYPE_BUY,
            sl=90.0,
            tp=120.0,
            price_open=95.0,
            time=int(time.time()),
            time_msc=int(time.time() * 1000),
        )
        self.order = NS(
            ticket=77,
            symbol="XAUUSD",
            volume_current=1.0,
            type=constants.ORDER_TYPE_BUY_LIMIT,
            price_open=95.0,
            sl=90.0,
            tp=120.0,
            type_time=0,
            time_expiration=0,
            time_setup=int(time.time()),
        )
        self.mt5.account_info = Mock(return_value=self.account)
        self.mt5.terminal_info = Mock(return_value=NS(trade_allowed=True, tradeapi_disabled=False))
        self.mt5.symbol_info = Mock(return_value=self.info)
        self.mt5.symbol_info_tick = Mock(
            return_value=NS(bid=100.0, ask=100.1, time_msc=int(time.time() * 1000))
        )
        self.mt5.positions_get = Mock(return_value=(self.position,))
        self.mt5.orders_get = Mock(return_value=(self.order,))
        self.mt5.positions_get.side_effect = lambda ticket=None: tuple(
            row for row in (self.position,) if ticket is None or row.ticket == ticket
        )
        self.mt5.orders_get.side_effect = lambda ticket=None: tuple(
            row for row in (self.order,) if ticket is None or row.ticket == ticket
        )
        self.mt5.order_check = Mock(return_value=NS(retcode=0, comment="OK"))
        self.mt5.order_send = Mock(
            return_value=NS(
                retcode=constants.TRADE_RETCODE_DONE,
                order=77,
                deal=88,
                volume=0.5,
                price=100.1,
                comment="Done",
            )
        )
        self.mt5.last_error = Mock(return_value=(0, "OK"))
        self.trading = LiveTrading(
            self.mt5,
            PriorityLock(),
            lambda: None,
            lambda s: s,
            lambda info: {"login": info.login, "server": info.server},
            lambda rows: [{"id": str(p.ticket)} for p in rows],
            lambda stamp: str(stamp),
        )

    def body(self, **changes):
        return TradeInput(
            **{
                "requestId": "unique-request-1",
                "login": 123,
                "server": "Test",
                "action": "place",
                "symbol": "XAUUSD",
                "side": "BUY",
                "quantity": 0.5,
                **changes,
            }
        )

    def request(self):
        return self.mt5.order_send.call_args.args[0]

    def test_market_send_is_account_bound_checked_once_and_idempotent(self):
        body = self.body(stopLoss=90, takeProfit=120)
        first = self.trading.execute(body)
        self.assertEqual(first, self.trading.execute(body))
        self.mt5.order_check.assert_called_once()
        self.mt5.order_send.assert_called_once()
        self.assertEqual(self.request()["type_filling"], constants.ORDER_FILLING_FOK)
        self.assertNotIn("price", self.request())
        self.assertEqual(self.request()["type"], constants.ORDER_TYPE_BUY)

    def test_an_order_takes_the_terminal_at_the_front_of_the_queue(self):
        # Price reads take the terminal in the foreground; an order must not wait behind them.
        lock = self.trading.lock
        priorities = []
        real = lock.acquire

        def spy(priority=1, timeout=None):
            priorities.append(priority)
            return real(priority, timeout)

        with patch.object(lock, "acquire", side_effect=spy):
            self.trading.execute(self.body())
        self.assertEqual(priorities[0], 0)

    def test_pending_limit_uses_requested_price_and_return(self):
        self.trading.execute(self.body(kind="LIMIT", price=95, stopLoss=90, takeProfit=110))
        self.assertEqual(self.request()["action"], constants.TRADE_ACTION_PENDING)
        self.assertEqual(self.request()["price"], 95)
        self.assertEqual(self.request()["type_filling"], constants.ORDER_FILLING_RETURN)

    def test_account_switch_and_permissions_never_reach_order_send(self):
        for changes in ({"login": 999}, {"server": "Another server"}):
            with self.assertRaises(HTTPException):
                self.trading.execute(self.body(**changes))
        self.account.trade_allowed = False
        with self.assertRaises(HTTPException):
            self.trading.execute(self.body())
        self.mt5.order_send.assert_not_called()

    def test_invalid_volume_brackets_and_pending_direction_do_not_send(self):
        for changes in (
            {"quantity": 0.015},
            {"stopLoss": 101},
            {"takeProfit": 99},
            {"kind": "LIMIT", "price": 101},
            {"kind": "STOP", "price": 99},
        ):
            with self.assertRaises(HTTPException):
                self.trading.execute(self.body(**changes))
        self.mt5.order_send.assert_not_called()

    def test_partial_close_reverses_side_and_preserves_position_ticket(self):
        self.trading.execute(self.body(action="close", ticket=99, quantity=0.25))
        self.assertEqual(self.request()["position"], 99)
        self.assertEqual(self.request()["type"], constants.ORDER_TYPE_SELL)
        self.assertEqual(self.request()["volume"], 0.25)

    def test_overclose_and_invalid_remainder_are_rejected(self):
        self.info.volume_min = 0.1
        for quantity in (1.01, 0.95):
            with self.assertRaises(HTTPException):
                self.trading.execute(self.body(action="close", ticket=99, quantity=quantity))
        self.mt5.order_send.assert_not_called()

    def test_modify_sl_preserves_existing_tp(self):
        self.trading.execute(self.body(action="modify-position", ticket=99, stopLoss=98))
        self.assertEqual(self.request()["action"], constants.TRADE_ACTION_SLTP)
        self.assertEqual(self.request()["sl"], 98)
        self.assertEqual(self.request()["tp"], 120)

    def test_prices_between_ticks_are_rounded_to_the_broker_tick(self):
        # A chart on another source has three decimals where the broker's tick is 0.01.
        self.trading.execute(
            self.body(action="modify-position", ticket=99, stopLoss=98.127, takeProfit=121.333)
        )
        self.assertAlmostEqual(self.request()["sl"], 98.13)
        self.assertAlmostEqual(self.request()["tp"], 121.33)

    def test_modify_position_continues_when_check_reports_no_changes(self):
        self.mt5.order_check.return_value = NS(
            retcode=constants.TRADE_RETCODE_NO_CHANGES, comment="No changes"
        )
        result = self.trading.execute(self.body(action="modify-position", ticket=99, stopLoss=98))
        self.assertEqual(self.request()["action"], constants.TRADE_ACTION_SLTP)
        self.assertEqual(self.request()["sl"], 98)
        self.mt5.order_send.assert_called_once()
        self.assertEqual(result["retcode"], constants.TRADE_RETCODE_DONE)

    def test_modify_pending_order_continues_when_check_reports_no_changes(self):
        self.mt5.order_check.return_value = NS(
            retcode=constants.TRADE_RETCODE_NO_CHANGES, comment="No changes"
        )
        self.trading.execute(self.body(action="modify-order", ticket=77, takeProfit=121))
        self.assertEqual(self.request()["action"], constants.TRADE_ACTION_MODIFY)
        self.assertEqual(self.request()["tp"], 121)
        self.mt5.order_send.assert_called_once()

    def test_cancel_uses_order_ticket(self):
        self.trading.execute(self.body(action="cancel", ticket=77))
        self.assertEqual(self.request()["action"], constants.TRADE_ACTION_REMOVE)
        self.assertEqual(self.request()["order"], 77)

    def test_uncertain_result_cannot_be_resent_with_same_id(self):
        self.mt5.order_send.return_value = None
        for _ in range(2):
            with self.assertRaises(HTTPException) as error:
                self.trading.execute(self.body())
            self.assertEqual(error.exception.status_code, 502)
        self.mt5.order_send.assert_called_once()

    def test_terminal_exception_is_also_an_uncertain_result_and_is_not_resent(self):
        self.mt5.order_send.side_effect = RuntimeError("Connection lost after send")
        for _ in range(2):
            with self.assertRaises(HTTPException):
                self.trading.execute(self.body())
        self.mt5.order_send.assert_called_once()

    def test_omitted_bracket_and_explicit_remove_are_different_requests(self):
        self.trading.execute(self.body(action="modify-position", ticket=99, stopLoss=98))
        with self.assertRaises(HTTPException) as error:
            self.trading.execute(
                self.body(action="modify-position", ticket=99, stopLoss=98, takeProfit=None)
            )
        self.assertEqual(error.exception.status_code, 409)
        self.mt5.order_send.assert_called_once()

    def test_reusing_an_id_for_different_lots_is_rejected(self):
        self.trading.execute(self.body())
        with self.assertRaises(HTTPException) as error:
            self.trading.execute(self.body(quantity=0.6))
        self.assertEqual(error.exception.status_code, 409)
        self.mt5.order_send.assert_called_once()

    def test_broker_check_rejection_does_not_send(self):
        self.mt5.order_check.return_value = NS(retcode=10019, comment="No money")
        with self.assertRaises(HTTPException):
            self.trading.execute(self.body())
        self.mt5.order_send.assert_not_called()

    def test_snapshot_reuses_short_cache_and_never_treats_failed_position_read_as_flat(self):
        first = self.trading.snapshot()
        self.assertEqual(first, self.trading.snapshot())
        self.mt5.account_info.assert_called_once()
        self.trading.cached_at = 0
        self.mt5.positions_get.side_effect = None
        self.mt5.positions_get.return_value = None
        with self.assertRaises(HTTPException):
            self.trading.snapshot()

    def test_snapshot_leaves_break_even_trigger_unset_by_default(self):
        snapshot = self.trading.snapshot()
        self.assertNotIn("breakEvenTrigger", snapshot["positions"][0])
        self.assertNotIn("breakEvenTrigger", snapshot["orders"][0])

    def test_legacy_automatic_trigger_state_is_not_loaded(self):
        path = self.trading._break_even_storage_path()
        path.write_text(
            json.dumps(
                [
                    {
                        "login": 123,
                        "server": "Test",
                        "ticket": 99,
                        "symbol": "XAUUSD",
                        "side": "BUY",
                        "entry": 95,
                        "quantity": 1,
                        "created": int(time.time()),
                        "price": 100,
                        "status": "active",
                    }
                ]
            ),
            encoding="utf-8",
        )
        self.assertEqual(
            LiveTrading(
                self.mt5,
                PriorityLock(),
                lambda: None,
                lambda s: s,
                lambda info: {"login": info.login, "server": info.server},
                lambda rows: [{"id": str(p.ticket)} for p in rows],
                lambda stamp: str(stamp),
            ).break_even_triggers,
            {},
        )

    def test_break_even_trigger_is_saved_without_sending_an_order(self):
        result = self.trading.execute(
            self.body(action="set-be-trigger", ticket=99, breakEvenTrigger=101)
        )
        self.assertEqual(result["comment"], "BE trigger saved.")
        self.assertEqual(self.trading.break_even_triggers[(123, "Test", 99)]["price"], 101)
        self.mt5.order_send.assert_not_called()
        self.assertTrue(self.trading._break_even_storage_path().exists())

    def test_break_even_trigger_must_be_on_profitable_side_of_entry(self):
        with self.assertRaises(HTTPException) as error:
            self.trading.execute(self.body(action="set-be-trigger", ticket=99, breakEvenTrigger=94))
        self.assertEqual(error.exception.status_code, 400)
        self.mt5.order_send.assert_not_called()

    def test_pending_order_trigger_moves_to_position_after_fill(self):
        result = self.trading.execute(
            self.body(action="set-be-trigger", ticket=77, breakEvenTrigger=101)
        )
        self.assertEqual(result["comment"], "BE trigger saved.")
        pending_key = (123, "Test", 77)
        position = NS(
            ticket=100,
            symbol="XAUUSD",
            volume=1.0,
            type=constants.POSITION_TYPE_BUY,
            sl=90.0,
            tp=120.0,
            price_open=95.0,
            time=int(time.time()) + 1,
        )
        self.trading._promote_pending_break_even_triggers((123, "Test"), (position,), ())
        self.assertNotIn(pending_key, self.trading.break_even_triggers)
        self.assertEqual(self.trading.break_even_triggers[(123, "Test", 100)]["price"], 101)

    def test_crossed_break_even_trigger_modifies_stop_to_entry_without_closing(self):
        self.trading.execute(self.body(action="set-be-trigger", ticket=99, breakEvenTrigger=99))
        self.trading.check_targets()
        self.mt5.order_send.assert_called_once()
        self.assertEqual(self.request()["action"], constants.TRADE_ACTION_SLTP)
        self.assertEqual(self.request()["sl"], 95.0)
        self.assertEqual(self.trading.break_even_triggers[(123, "Test", 99)]["status"], "done")

    def test_cross_origin_trade_requests_are_rejected(self):
        for origin in (
            "https://evil.example",
            "https://127.0.0.1.evil.example",
            "http://100.63.255.255:5173",
            "http://[fd7a:115c:a1e1::1]:5173",
            "http://mydevice.ts.net.attacker.example:5173",
        ):
            with self.assertRaises(HTTPException):
                check_origin(origin)
        check_origin("http://127.0.0.1:5185")
        check_origin("http://100.78.158.42:5173")
        check_origin("http://[fd7a:115c:a1e0::42]:5173")
        check_origin("http://opencharts.my-tailnet.ts.net:5173")

    def test_exact_configured_origin_is_allowed_without_allowing_subdomains(self):
        with patch.dict(os.environ, {"OPENCHARTS_ALLOWED_ORIGINS": "https://charts.example.com"}):
            check_origin("https://charts.example.com")
            with self.assertRaises(HTTPException):
                check_origin("https://charts.example.com.attacker.example")

    def test_expected_trade_mode_mismatch_rejected_and_audit_logged(self):
        self.mt5.account_info.return_value.trade_mode = 2  # REAL
        with self.assertRaises(HTTPException) as error:
            self.trading.execute(
                self.body(
                    requestId="req-demo-vs-real",
                    action="place",
                    symbol="XAUUSD",
                    side="BUY",
                    kind="MARKET",
                    quantity=0.1,
                    expectedTradeMode="DEMO",
                )
            )
        self.assertEqual(error.exception.status_code, 409)
        self.mt5.order_send.assert_not_called()

        with tempfile.TemporaryDirectory() as tmp:
            db_path = str(Path(tmp) / "ws.sqlite3")
            with patch.dict(os.environ, {"OPENCHARTS_USERS_DB": db_path}):
                result = self.trading.execute(
                    self.body(
                        requestId="req-real-audit-1",
                        action="place",
                        symbol="XAUUSD",
                        side="BUY",
                        kind="MARKET",
                        quantity=0.1,
                        expectedTradeMode="REAL",
                    )
                )
                self.assertEqual(result["requestId"], "req-real-audit-1")
                from zonetrading_core.documents.workspace_storage import connection as ws_conn

                with ws_conn() as db:
                    rows = db.execute(
                        "SELECT request_id, trade_mode, status, ticket "
                        "FROM order_audit_log WHERE request_id=?",
                        ("req-real-audit-1",),
                    ).fetchall()
                self.assertEqual(len(rows), 1)
                self.assertEqual(rows[0]["trade_mode"], "REAL")
                self.assertEqual(rows[0]["status"], "ok")
                from zonetrading_core.trading.live.live_trading import close_orders_db

                close_orders_db()

    def test_idempotency_persists_across_live_trading_restarts(self):
        first = self.trading.execute(self.body(requestId="req-persist-restart-1"))
        self.assertEqual(self.mt5.order_send.call_count, 1)
        # Simulate Core restart / worker recycle (empty in-memory self.results)
        restarted = LiveTrading(
            self.mt5,
            PriorityLock(),
            lambda: None,
            lambda s: s,
            lambda info: {"login": info.login, "server": info.server},
            lambda rows: [{"id": str(p.ticket)} for p in rows],
            lambda stamp: str(stamp),
        )
        second = restarted.execute(self.body(requestId="req-persist-restart-1"))
        self.assertEqual(first, second)
        self.assertEqual(self.mt5.order_send.call_count, 1)
        with self.assertRaises(HTTPException) as err:
            restarted.execute(self.body(requestId="req-persist-restart-1", quantity=0.25))
        self.assertEqual(err.exception.status_code, 409)

    def test_uncertain_order_send_reconciles_matching_live_position(self):
        from zonetrading_core.trading.live.live_trading import _request_comment_tag

        req_id = "req-timeout-reconcile-1"
        filled_pos = NS(
            ticket=555,
            symbol="XAUUSD",
            volume=0.5,
            type=constants.POSITION_TYPE_BUY,
            sl=0.0,
            tp=0.0,
            price_open=100.1,
            time=int(time.time()),
            time_msc=int(time.time() * 1000),
            magic=2601029,
            comment=_request_comment_tag(req_id),
        )
        self.mt5.order_send.side_effect = TimeoutError("ipc_timeout")
        self.mt5.positions_get.side_effect = lambda ticket=None, symbol=None: (filled_pos,)
        result = self.trading.execute(self.body(requestId=req_id))
        self.assertEqual(result["order"], "555")
        self.assertEqual(result["comment"], "Reconciled after uncertain send")

    def test_pending_limit_partial_tp_preserved_when_price_touches_before_fill_then_transfers(
        self,
    ):
        # Pending BUY LIMIT ticket=77 at 95.0, SL 90.0, TP 120.0, vol 1.0.
        # Current quote bid=100, ask=100.2 -> price is ALREADY above partial TP 98.0!
        res = self.trading.execute(
            self.body(
                requestId="req-pending-tp-set-1",
                action="set-targets",
                ticket=77,
                targets=[{"id": "tp-1", "price": 98.0, "quantity": 0.4}],
            )
        )
        self.assertEqual(res["comment"], "Partial TP saved; bridge must stay running.")
        pending_key = (123, "Test", 77)
        self.assertIn(pending_key, self.trading.pending_targets)
        self.assertEqual(
            self.trading.pending_targets[pending_key]["targets"][0]["status"], "active"
        )
        self.assertTrue(self.trading.pending_targets[pending_key]["targets"][0].get("requestId"))

        # Even if price touches/exceeds 98.0 while ticket=77 is still pending (unfilled),
        # and even if another unrelated position (ticket=99) exists on the same symbol,
        # check_targets() and _snapshot() MUST NOT fire, transfer, or delete the pending TP!
        self.trading.pending_targets[pending_key]["created"] = time.time() - 200_000
        self.trading.check_targets()
        self.mt5.order_send.assert_not_called()
        self.assertIn(pending_key, self.trading.pending_targets)
        self.assertNotIn((123, "Test", 99), self.trading.targets)

        snap = self.trading._snapshot()
        self.assertIn(pending_key, self.trading.pending_targets)
        order_row = next(o for o in snap["orders"] if o["id"] == "77")
        self.assertEqual(len(order_row["partialTakeProfits"]), 1)
        self.assertNotIn("requestId", order_row["partialTakeProfits"][0])

        # Core restart preserves pending partial TP from partial_targets.json.
        restarted = LiveTrading(
            self.mt5,
            PriorityLock(),
            lambda: None,
            lambda s: s,
            lambda info: {"login": info.login, "server": info.server},
            lambda rows: [{"id": str(p.ticket)} for p in rows],
            lambda stamp: str(stamp),
        )
        self.assertIn(pending_key, restarted.pending_targets)

        # Now the Limit order fills into a Hedging position with the SAME ticket=77!
        filled_pos = NS(
            ticket=77,
            symbol="XAUUSD",
            volume=1.0,
            type=constants.POSITION_TYPE_BUY,
            sl=90.0,
            tp=120.0,
            price_open=95.0,
            time=int(time.time()),
        )
        self.mt5.orders_get.side_effect = lambda ticket=None: ()
        self.mt5.positions_get.side_effect = lambda ticket=None, symbol=None: (
            (filled_pos,) if ticket in (None, 77) else ()
        )
        # First check_targets promotes pending_targets -> targets and executes TP1 (bid=100 >= 98)!
        restarted.check_targets()
        self.assertNotIn(pending_key, restarted.pending_targets)
        self.mt5.order_send.assert_called_once()
        self.assertEqual(self.request()["position"], 77)
        self.assertEqual(self.request()["volume"], 0.4)

    def test_pending_stop_place_with_partial_tp_transfers_on_netting_fill_and_clears_on_cancel(
        self,
    ):
        # Place a BUY STOP at 105.0 with TP1 at 108.0 and final TP at 115.0.
        self.mt5.order_send.return_value = NS(
            retcode=constants.TRADE_RETCODE_DONE,
            order=88,
            deal=0,
            volume=1.0,
            price=105.0,
            comment="ok",
        )
        self.trading.execute(
            self.body(
                requestId="req-place-stop-tp-1",
                action="place",
                kind="STOP",
                side="BUY",
                price=105.0,
                stopLoss=102.0,
                takeProfit=115.0,
                quantity=1.0,
                targets=[{"id": "tp-1", "price": 108.0, "quantity": 0.5}],
            )
        )
        stop_key = (123, "Test", 88)
        self.assertIn(stop_key, self.trading.pending_targets)

        # Clearing targets on pending order via set-targets=[] removes it cleanly.
        stop_order = NS(
            ticket=88,
            symbol="XAUUSD",
            volume_current=1.0,
            type=constants.ORDER_TYPE_BUY_STOP,
            price_open=105.0,
            sl=102.0,
            tp=115.0,
            time_setup=int(time.time()),
        )
        self.mt5.orders_get.side_effect = lambda ticket=None: (
            (stop_order,) if ticket in (None, 88) else ()
        )
        self.trading.execute(
            self.body(
                requestId="req-clear-stop-tp-1",
                action="set-targets",
                ticket=88,
                targets=[],
            )
        )
        self.assertNotIn(stop_key, self.trading.pending_targets)

        # Re-add TP1 at 108.0 and simulate Netting fill (new position ticket=205).
        self.trading.execute(
            self.body(
                requestId="req-readd-stop-tp-1",
                action="set-targets",
                ticket=88,
                targets=[{"id": "tp-1", "price": 108.0, "quantity": 0.5}],
            )
        )
        netting_pos = NS(
            ticket=205,
            symbol="XAUUSD",
            volume=1.0,
            type=constants.POSITION_TYPE_BUY,
            sl=102.0,
            tp=115.0,
            price_open=105.0,
            time=int(time.time()) + 1,
        )
        self.trading._promote_pending_targets((123, "Test"), (netting_pos,), ())
        self.assertNotIn(stop_key, self.trading.pending_targets)
        self.assertIn((123, "Test", 205), self.trading.targets)
        self.assertEqual(self.trading.targets[(123, "Test", 205)][0]["price"], 108.0)


if __name__ == "__main__":
    unittest.main()
