"""Root-cause regression tests for the v1.0.0 P1 & P2 security/reliability audit findings.

Covers:
1. Backup ZIP never contains JWT signing secret or active refresh tokens; restore rotates JWT
   secret and invalidates previously valid access/refresh sessions.
2. Two separate LiveTrading instances sharing the same SQLite DB race on the same requestId:
   atomic BEGIN IMMEDIATE claim ensures EXACTLY ONE broker order_send.
3. PRAGMA synchronous=FULL on _orders_db() + reopen durability of PENDING_SEND.
4. MCP token masking in DEBUG logs (/mcp/<token> and ztm_* redacted).
5. Refresh token family rotation: concurrent retry within grace is idempotent (no new session
   minted); replay after child use or after grace revokes the entire token family.
6. App package _request_address rejects spoofed Host and X-Forwarded-Host headers.
8. End-to-end Connector POST timeout (NoAnswer -> 504 trade_result_unknown -> never resend).
"""

from __future__ import annotations

import concurrent.futures
import logging
import os
import sqlite3
import tempfile
import threading
import time
import unittest
import zipfile
from contextlib import closing
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

from fastapi import FastAPI, HTTPException
from fastapi.testclient import TestClient
from starlette.requests import Request

from zonetrading_core.accounts import user_sync
from zonetrading_core.app.log_setup import MaskingFormatter, mask_secrets
from zonetrading_core.connector import routes as connector_routes
from zonetrading_core.desktop import app_packages, data_tools
from zonetrading_core.market.priority_lock import PriorityLock
from zonetrading_core.trading.live import live_trading as lt


class _FakeMt5Shared:
    TRADE_ACTION_DEAL = 1
    TRADE_ACTION_PENDING = 5
    TRADE_ACTION_SLTP = 6
    TRADE_ACTION_MODIFY = 7
    TRADE_ACTION_REMOVE = 8
    ORDER_TYPE_BUY = 0
    ORDER_TYPE_SELL = 1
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
        self._guard = threading.Lock()
        self.send_calls = 0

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
        with self._guard:
            self.send_calls += 1
        time.sleep(0.05)
        return SimpleNamespace(
            retcode=self.TRADE_RETCODE_DONE,
            order=91001,
            deal=91002,
            volume=0.2,
            price=2600.2,
            comment="Done",
        )

    def positions_get(self, **_kwargs):
        return ()

    def orders_get(self, **_kwargs):
        return ()

    def last_error(self):
        return (0, "OK")


class AuditP1P2Tests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.db_path = Path(self.tmp.name) / "users.sqlite3"
        self.env_patch = patch.dict(os.environ, {"OPENCHARTS_USERS_DB": str(self.db_path)})
        self.env_patch.start()
        self.be_patch = patch.object(
            lt.LiveTrading,
            "_break_even_storage_path",
            return_value=Path(self.tmp.name) / "triggers.json",
        )
        self.be_patch.start()
        lt.close_orders_db()

    def tearDown(self) -> None:
        lt.close_orders_db()
        self.be_patch.stop()
        self.env_patch.stop()
        self.tmp.cleanup()

    # -- P1 #1: Backup strips JWT secret & sessions; restore rotates secret ----
    def test_backup_excludes_jwt_secret_and_restore_invalidates_old_sessions(self):
        conn = user_sync._connect()
        try:
            old_secret = user_sync._jwt_secret(conn)
            user_id = "u-backup-1"
            conn.execute(
                "INSERT INTO users(id, email, password_hash, password_salt, created_at) "
                "VALUES(?, ?, ?, ?, ?)",
                (user_id, "owner@example.test", b"h" * 32, b"s" * 16, "2026-12-29T00:00:00Z"),
            )
            row = conn.execute("SELECT * FROM users WHERE id=?", (user_id,)).fetchone()
            session = user_sync._issue_session(conn, row)
            conn.commit()
        finally:
            conn.close()

        backup_zip = Path(self.tmp.name) / "backups" / "test.zip"
        config_path = Path(self.tmp.name) / "config.json"
        config_path.write_text("{}", encoding="utf-8")
        data_tools.create_backup(Path(self.tmp.name), config_path, backup_zip)

        # Raw backup archive and extracted SQLite bytes must NEVER contain the live JWT secret.
        with zipfile.ZipFile(backup_zip) as zf:
            db_bytes = zf.read("db/users.sqlite3")
            self.assertNotIn(old_secret, db_bytes)
            extracted = Path(self.tmp.name) / "inspect.sqlite3"
            extracted.write_bytes(db_bytes)
            with closing(sqlite3.connect(extracted)) as check_db:
                self.assertEqual(
                    check_db.execute("SELECT COUNT(*) FROM app_secrets").fetchone()[0], 0
                )
                self.assertEqual(
                    check_db.execute("SELECT COUNT(*) FROM refresh_tokens").fetchone()[0], 0
                )

        # Restore rotates JWT secret and invalidates both old accessToken and old refreshToken.
        data_tools.restore_backup(
            backup_zip,
            Path(self.tmp.name),
            config_path,
            Path(self.tmp.name) / "safety",
            stop_server=lambda: None,
            start_server=lambda: None,
        )
        conn2 = user_sync._connect()
        try:
            new_secret = user_sync._jwt_secret(conn2)
            self.assertNotEqual(new_secret, old_secret)
        finally:
            conn2.close()

        with self.assertRaises(HTTPException) as auth_err:
            user_sync._current_user(f"Bearer {session['accessToken']}")
        self.assertEqual(auth_err.exception.status_code, 401)
        with self.assertRaises(HTTPException) as ref_err:
            user_sync.refresh(user_sync.RefreshInput(refreshToken=session["refreshToken"]))
        self.assertEqual(ref_err.exception.status_code, 401)

    # -- P1 #2: Atomic cross-instance idempotency claim ------------------------
    def test_two_separate_live_trading_instances_only_send_once_concurrently(self):
        shared_mt5 = _FakeMt5Shared()
        broker_a = lt.LiveTrading(
            shared_mt5,
            PriorityLock(),
            lambda: None,
            lambda s: s,
            lambda _a: {},
            lambda _p: {},
            lambda _t: "",
        )
        broker_b = lt.LiveTrading(
            shared_mt5,
            PriorityLock(),
            lambda: None,
            lambda s: s,
            lambda _a: {},
            lambda _p: {},
            lambda _t: "",
        )
        req = lt.TradeInput(
            requestId="req-cross-inst-1",
            login=1001,
            server="Demo-Server",
            action="place",
            symbol="XAUUSD",
            side="BUY",
            kind="MARKET",
            quantity=0.2,
        )
        barrier = threading.Barrier(2)

        def call(broker):
            barrier.wait()
            return broker.execute(req)

        with patch(
            "zonetrading_core.trading.live.live_trading_bulk.send", return_value=(False, None)
        ):
            with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
                f1 = pool.submit(call, broker_a)
                f2 = pool.submit(call, broker_b)
                outcomes = []
                for f in (f1, f2):
                    try:
                        outcomes.append(("ok", f.result()))
                    except HTTPException as exc:
                        outcomes.append(("err", exc.status_code))

        # Across BOTH separate LiveTrading instances, order_send MUST execute exactly once!
        self.assertEqual(shared_mt5.send_calls, 1)
        self.assertTrue(any(kind == "ok" for kind, _ in outcomes))

    # -- P1 #3: PRAGMA synchronous=FULL + reopen durability --------------------
    def test_orders_db_uses_synchronous_full_and_persists_pending_send_across_reopen(self):
        with lt._orders_db() as db:
            sync_mode = db.execute("PRAGMA synchronous").fetchone()[0]
            self.assertEqual(sync_mode, 2)  # 2 == FULL

        claimed, existing = lt._claim_idempotency(
            request_id="req-durable-001",
            login=1001,
            server="Demo-Server",
            signature='{"action":"place"}',
        )
        self.assertTrue(claimed)
        self.assertIsNone(existing)

        # Simulate process restart / reopen DB from scratch.
        lt.close_orders_db()
        loaded = lt._load_idempotency("req-durable-001")
        self.assertIsNotNone(loaded)
        self.assertEqual(loaded["status"], "PENDING_SEND")

    # -- P2 #4: MCP token redaction in DEBUG logs ------------------------------
    def test_mcp_token_is_redacted_in_debug_access_logs(self):
        secret_tok = "ztm_SuperSecretMcpToken987654321"
        line = f'INFO: 127.0.0.1:51234 - "POST /mcp/{secret_tok} HTTP/1.1" 200 OK'
        masked = mask_secrets(line)
        self.assertNotIn(secret_tok, masked)
        self.assertIn("/mcp/***", masked)
        self.assertNotIn(secret_tok, mask_secrets(f"connected token={secret_tok}"))

        fmt = MaskingFormatter("%(levelname)s %(message)s")
        record = logging.LogRecord(
            "uvicorn.access", logging.DEBUG, __file__, 1, "POST /mcp/%s", (secret_tok,), None
        )
        formatted = fmt.format(record)
        self.assertNotIn(secret_tok, formatted)

    # -- P1 (Follow-up): Cross-process SQLite refresh rotation & family isolation --
    def test_refresh_token_family_cross_process_race_grace_expiry_and_isolation(self):
        import json
        import subprocess
        import sys

        conn = user_sync._connect()
        try:
            conn.execute(
                "INSERT INTO users(id, email, password_hash, password_salt, created_at) "
                "VALUES(?, ?, ?, ?, ?)",
                ("u-ref-1", "ref@example.test", b"h" * 32, b"s" * 16, "2026-12-29T00:00:00Z"),
            )
            row = conn.execute("SELECT * FROM users WHERE id='u-ref-1'").fetchone()
            s0 = user_sync._issue_session(conn, row)
            # Second independent login session (separate token family) MUST stay valid!
            other_session = user_sync._issue_session(conn, row)
            conn.commit()
        finally:
            conn.close()

        # 1) Two SEPARATE OS processes concurrently refreshing the exact same T0.
        worker = (
            "import json, os, sys; "
            "from zonetrading_core.accounts import user_sync; "
            "res = user_sync.refresh(user_sync.RefreshInput(refreshToken=sys.argv[1])); "
            "print(json.dumps(res['refreshToken']))"
        )
        env = {**os.environ, "OPENCHARTS_USERS_DB": str(self.db_path)}
        p1 = subprocess.Popen(  # noqa: S603 - test spawns current python interpreter
            [sys.executable, "-c", worker, s0["refreshToken"]],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            env=env,
        )
        p2 = subprocess.Popen(  # noqa: S603 - test spawns current python interpreter
            [sys.executable, "-c", worker, s0["refreshToken"]],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            env=env,
        )
        out1, err1 = p1.communicate(timeout=15)
        out2, err2 = p2.communicate(timeout=15)
        self.assertEqual(p1.returncode, 0, err1)
        self.assertEqual(p2.returncode, 0, err2)
        t1_a = json.loads(out1.strip())
        t1_b = json.loads(out2.strip())
        # Both OS processes MUST receive the exact same child token T1 (no duplicate mint!).
        self.assertEqual(t1_a, t1_b)
        self.assertNotEqual(t1_a, s0["refreshToken"])

        # 2) Rotate T1 -> T2 (now T1 is used).
        s2 = user_sync.refresh(user_sync.RefreshInput(refreshToken=t1_a))
        self.assertNotEqual(s2["refreshToken"], t1_a)

        # 3) Replay T0 AFTER child T1 was used -> reuse detected, family F1 revoked (T2 dies!),
        #    while independent session family F2 remains 100% VALID!
        with self.assertRaises(HTTPException) as err_replay:
            user_sync.refresh(user_sync.RefreshInput(refreshToken=s0["refreshToken"]))
        self.assertEqual(err_replay.exception.status_code, 401)
        with self.assertRaises(HTTPException) as err_t2:
            user_sync.refresh(user_sync.RefreshInput(refreshToken=s2["refreshToken"]))
        self.assertEqual(err_t2.exception.status_code, 401)

        # 4) Independent family F2 is untouched and refreshes cleanly, then test replay after grace.
        f2_next = user_sync.refresh(
            user_sync.RefreshInput(refreshToken=other_session["refreshToken"])
        )
        self.assertNotEqual(f2_next["refreshToken"], other_session["refreshToken"])
        # Force grace expiration on other_session's rotated parent token.
        conn2 = user_sync._connect()
        try:
            old_hash = user_sync.hashlib.sha256(other_session["refreshToken"].encode()).hexdigest()
            conn2.execute(
                "UPDATE refresh_tokens SET used_at=?, expires_at=? WHERE token_hash=?",
                (int(time.time()) - 120, int(time.time()) - 60, old_hash),
            )
            conn2.commit()
        finally:
            conn2.close()
        with self.assertRaises(HTTPException) as err_exp:
            user_sync.refresh(user_sync.RefreshInput(refreshToken=other_session["refreshToken"]))
        self.assertEqual(err_exp.exception.status_code, 401)
        # Family F2 was revoked by post-grace replay, so f2_next is also invalidated.
        with self.assertRaises(HTTPException) as err_f2_revoked:
            user_sync.refresh(user_sync.RefreshInput(refreshToken=f2_next["refreshToken"]))
        self.assertEqual(err_f2_revoked.exception.status_code, 401)

    # -- P2 #6: Reject spoofed Host / X-Forwarded-Host in app_packages ---------
    def test_app_packages_rejects_spoofed_host_and_forwarded_host(self):
        def _req(headers: list[tuple[bytes, bytes]], client=("127.0.0.1", 50000)) -> Request:
            scope = {
                "type": "http",
                "method": "GET",
                "scheme": "http",
                "server": ("127.0.0.1", 3000),
                "client": client,
                "path": "/api/apps/windows",
                "query_string": b"",
                "headers": headers,
            }
            return Request(scope)

        with patch.dict(os.environ, {}, clear=False):
            os.environ.pop(app_packages.PUBLIC_URL_ENV, None)
            with patch(
                "zonetrading_core.desktop.share_origins.active_share_origin",
                return_value="https://legit.example.com",
            ):
                # Spoofed X-Forwarded-Host from loopback proxy must be rejected (400).
                spoof_fwd = _req(
                    [
                        (b"host", b"127.0.0.1:3000"),
                        (b"x-forwarded-proto", b"https"),
                        (b"x-forwarded-host", b"evil.attacker.com"),
                    ]
                )
                with self.assertRaises(HTTPException) as err_fwd:
                    app_packages._request_address(spoof_fwd)
                self.assertEqual(err_fwd.exception.status_code, 400)

                # Legitimate tunnel host in X-Forwarded-Host is allowed.
                good_fwd = _req(
                    [
                        (b"host", b"127.0.0.1:3000"),
                        (b"x-forwarded-proto", b"https"),
                        (b"x-forwarded-host", b"legit.example.com"),
                    ]
                )
                self.assertEqual(
                    app_packages._request_address(good_fwd), "https://legit.example.com"
                )

            # Without active tunnel, arbitrary Host header must be rejected (400).
            with patch(
                "zonetrading_core.desktop.share_origins.active_share_origin", return_value=""
            ):
                spoof_host = _req([(b"host", b"evil.attacker.com")], client=("203.0.113.5", 443))
                with self.assertRaises(HTTPException) as err_host:
                    app_packages._request_address(spoof_host)
                self.assertEqual(err_host.exception.status_code, 400)

    # -- P2 #8: End-to-end Connector POST timeout -> 504 never resend ----------
    def test_connector_post_timeout_returns_504_trade_result_unknown_and_never_resends(self):
        app = FastAPI()
        app.include_router(connector_routes.router)
        sent_messages: list[dict] = []

        async def fake_ask(_cid, _uid, message, _timeout):
            sent_messages.append(message)
            raise connector_routes.NoAnswer("timed out")

        with (
            patch.object(connector_routes, "_user_id", side_effect=lambda _auth: "u-conn-1"),
            patch.object(connector_routes.store, "owned", return_value=[{"id": "conn-1"}]),
            patch.object(connector_routes, "check_origin", return_value=None),
            patch.object(connector_routes.hub, "ask", side_effect=fake_ask),
        ):
            client = TestClient(app)
            resp = client.post(
                "/api/connector/conn-1/mt5/trade",
                headers={"Authorization": "Bearer test"},
                json={"requestId": "req-timeout-e2e-1", "action": "place"},
            )
        self.assertEqual(resp.status_code, 504)
        self.assertEqual(resp.json()["detail"]["code"], "trade_result_unknown")
        # Sent to connector EXACTLY once — never auto-retried!
        self.assertEqual(len(sent_messages), 1)
