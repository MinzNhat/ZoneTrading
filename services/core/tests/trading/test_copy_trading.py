"""Unit tests for copy-trading direct order execution and retirement migration.

Note: Full CopyCase multi-instance HTTP tests using BE/test_access_control.build_app
(which mounts app.py) defer to Phase 9g.
"""

from __future__ import annotations

import json
import os
import tempfile
import unittest
from pathlib import Path

from zonetrading_core.accounts import user_sync
from zonetrading_core.trading.copy import store
from zonetrading_core.trading.copy.execution import LegResult, leg_from_call
from zonetrading_core.trading.copy.router import build_router


class DirectOrderExecutionTests(unittest.TestCase):
    def test_unexpected_result_logs_traceback_and_remains_unknown(self) -> None:
        def fail():
            raise AttributeError("missing result field")

        with self.assertLogs("MT5_Bridge", level="ERROR") as captured:
            result = leg_from_call(
                LegResult(
                    instanceId="ft",
                    status="pending",
                    requestId="direct-order.ft",
                ),
                fail,
            )

        self.assertEqual(result.status, "unknown")
        self.assertEqual(result.code, "result_unknown")
        self.assertEqual(result.message, "AttributeError")
        self.assertIn("Traceback", "\n".join(captured.output))
        self.assertIn("AttributeError: missing result field", "\n".join(captured.output))


class CopyTradingRetirementTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp_dir = tempfile.TemporaryDirectory()
        self.previous_database = os.environ.get("OPENCHARTS_USERS_DB")
        os.environ["OPENCHARTS_USERS_DB"] = str(Path(self.temp_dir.name) / "users.sqlite3")

    def tearDown(self) -> None:
        if self.previous_database is None:
            os.environ.pop("OPENCHARTS_USERS_DB", None)
        else:
            os.environ["OPENCHARTS_USERS_DB"] = self.previous_database
        self.temp_dir.cleanup()

    def _create_legacy_tables(self) -> None:
        connection = user_sync._connect()
        connection.executescript("""
            CREATE TABLE copy_groups (id TEXT PRIMARY KEY);
            CREATE TABLE copy_links (id TEXT PRIMARY KEY);
            CREATE TABLE copy_events (id INTEGER PRIMARY KEY);
            CREATE TABLE copy_follower_state (id TEXT PRIMARY KEY);
            CREATE TABLE copy_orders (
                group_id TEXT NOT NULL,
                request_id TEXT NOT NULL,
                owner_id TEXT NOT NULL,
                fingerprint TEXT NOT NULL,
                payload TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            """)
        direct_record = {
            "requestId": "direct-123456",
            "mode": "paper",
            "symbol": "mt5-demo:XAUUSD",
            "legs": [],
        }
        connection.executemany(
            """
            INSERT INTO copy_orders
                (group_id, request_id, owner_id, fingerprint, payload, created_at)
            VALUES (?, ?, ?, ?, ?, ?)
            """,
            [
                (
                    "direct-owner",
                    "direct-123456",
                    "user-1",
                    "fingerprint-1",
                    json.dumps(direct_record),
                    "2026-01-01T00:00:00Z",
                ),
                (
                    "group-123456",
                    "group-order",
                    "user-1",
                    "fingerprint-2",
                    "{}",
                    "2026-01-01T00:00:00Z",
                ),
            ],
        )
        connection.commit()
        connection.close()

    def test_migrates_direct_orders_and_drops_only_legacy_copy_tables(self) -> None:
        self._create_legacy_tables()

        with store.connection() as connection:
            row = connection.execute("""
                SELECT owner_id, request_id, fingerprint, payload, created_at
                FROM direct_orders
                """).fetchone()
            remaining = {
                item["name"]
                for item in connection.execute("SELECT name FROM sqlite_master WHERE type='table'")
            }

        self.assertEqual(row["owner_id"], "user-1")
        self.assertEqual(row["request_id"], "direct-123456")
        self.assertEqual(row["fingerprint"], "fingerprint-1")
        self.assertEqual(json.loads(row["payload"])["symbol"], "mt5-demo:XAUUSD")
        self.assertEqual(row["created_at"], "2026-01-01T00:00:00Z")
        self.assertFalse(
            {
                "copy_groups",
                "copy_links",
                "copy_events",
                "copy_follower_state",
                "copy_orders",
            }
            & remaining
        )

        with store.connection() as connection:
            self.assertEqual(
                connection.execute("SELECT COUNT(*) FROM direct_orders").fetchone()[0],
                1,
            )

    def test_unrecognized_order_schema_is_not_dropped(self) -> None:
        connection = user_sync._connect()
        connection.execute("CREATE TABLE copy_orders (unexpected TEXT)")
        connection.commit()
        connection.close()

        with self.assertRaisesRegex(RuntimeError, "schema is not recognized"):
            store.initialize()

        connection = user_sync._connect()
        self.assertIsNotNone(
            connection.execute(
                "SELECT 1 FROM sqlite_master WHERE type='table' AND name='copy_orders'"
            ).fetchone()
        )
        connection.close()

    def test_router_exposes_direct_orders_without_copy_group_routes(self) -> None:
        router = build_router(
            live_allowed=lambda _authorization: False,
            current_mode=lambda _owner_id, _allowed: "paper",
            paper_trade=lambda *_args: {},
            market_provider=lambda: None,
        )
        paths = {route.path for route in router.routes}

        self.assertIn("/copy/orders", paths)
        self.assertIn("/copy/routes", paths)


if __name__ == "__main__":
    unittest.main()
