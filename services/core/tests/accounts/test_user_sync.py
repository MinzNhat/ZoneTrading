import contextlib
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

from fastapi import HTTPException

from zonetrading_core.accounts.user_access import create_user
from zonetrading_core.accounts.user_sync import (
    REFRESH_GRACE,
    AnalysisViewport,
    DrawingAnalysisInput,
    DrawingChanges,
    LoginInput,
    RefreshInput,
    _current_user,
    clear_drawings,
    delete_drawing_analysis,
    get_drawing_analysis,
    get_drawings,
    get_sync_state,
    list_drawing_analyses,
    login,
    logout,
    migrate_sync_state,
    refresh,
    save_drawing_analysis,
    save_drawings,
    update_drawings,
)


def _register(email: str, password: str):
    create_user(email, password)
    return login(LoginInput(email=email, password=password))


class UserSyncTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.previous_database = os.environ.get("OPENCHARTS_USERS_DB")
        os.environ["OPENCHARTS_USERS_DB"] = str(Path(self.temp.name) / "users.sqlite3")

    def tearDown(self):
        if self.previous_database is None:
            os.environ.pop("OPENCHARTS_USERS_DB", None)
        else:
            os.environ["OPENCHARTS_USERS_DB"] = self.previous_database
        self.temp.cleanup()

    def test_registration_login_and_password_rejection(self):
        first = _register(email="Trader@example.com", password="a-strong-password")
        signed_in = login(LoginInput(email="trader@example.com", password="a-strong-password"))
        self.assertEqual(first["user"]["id"], signed_in["user"]["id"])
        self.assertNotEqual(first["refreshToken"], signed_in["refreshToken"])
        with self.assertRaises(HTTPException) as error:
            login(LoginInput(email="trader@example.com", password="wrong-password"))
        self.assertEqual(error.exception.status_code, 401)

    def test_refresh_tokens_rotate_and_logout_revokes_the_current_token(self):
        auth = _register(email="rotate@example.com", password="rotate-this-password")
        rotated = refresh(RefreshInput(refreshToken=auth["refreshToken"]))
        # A used token stays valid for REFRESH_GRACE seconds (concurrent/aborted
        # refreshes over slow tunnels), then expires.
        refresh(RefreshInput(refreshToken=auth["refreshToken"]))
        later = time.time() + REFRESH_GRACE + 1
        with mock.patch("zonetrading_core.accounts.user_sync.time.time", return_value=later):
            with self.assertRaises(HTTPException):
                refresh(RefreshInput(refreshToken=auth["refreshToken"]))
        logout(RefreshInput(refreshToken=rotated["refreshToken"]))
        with self.assertRaises(HTTPException):
            refresh(RefreshInput(refreshToken=rotated["refreshToken"]))

    def test_drawings_and_migrated_templates_are_isolated_per_user(self):
        first = _register(email="first@example.com", password="first-strong-password")
        second = _register(email="second@example.com", password="second-strong-password")
        first_user = _current_user(f"Bearer {first['accessToken']}")
        second_user = _current_user(f"Bearer {second['accessToken']}")
        local = {
            "drawings": {"XAUUSD": [{"id": "drawing-1", "type": "trendline"}]},
            "preferences": {"drawingTemplates": '[{"name":"Trend"}]'},
            "chartTemplates": [{"id": "chart-1", "name": "Scalp"}],
        }
        migrated = migrate_sync_state(local, first_user)
        self.assertEqual(migrated["drawings"]["XAUUSD"][0]["id"], "drawing-1")
        self.assertEqual(migrated["chartTemplates"][0]["name"], "Scalp")
        save_drawings("EURUSD", [{"id": "drawing-2"}], first_user)
        self.assertEqual(get_drawings("EURUSD", first_user), [{"id": "drawing-2"}])
        self.assertEqual(
            get_sync_state(second_user), {"drawings": {}, "preferences": {}, "chartTemplates": []}
        )

    def test_migration_merges_local_data_without_discarding_server_entries(self):
        auth = _register(email="merge@example.com", password="another-strong-password")
        user = _current_user(f"Bearer {auth['accessToken']}")
        migrate_sync_state(
            {
                "drawings": {"XAUUSD": [{"id": "existing"}]},
                "preferences": {"keep": "server"},
                "chartTemplates": [{"id": "template-1", "name": "Existing"}],
            },
            user,
        )
        result = migrate_sync_state(
            {
                "drawings": {"XAUUSD": [{"id": "local"}]},
                "preferences": {"new": "local"},
                "chartTemplates": [{"id": "template-2", "name": "Imported"}],
            },
            user,
        )
        self.assertEqual(
            {item["id"] for item in result["drawings"]["XAUUSD"]}, {"existing", "local"}
        )
        self.assertEqual(result["preferences"], {"keep": "server", "new": "local"})
        self.assertEqual(
            {item["name"] for item in result["chartTemplates"]}, {"Existing", "Imported"}
        )

    def test_drawing_changes_keep_symbols_accounts_and_unrelated_objects_separate(self):
        auth = _register(email="drawings@example.com", password="drawing-password")
        user = _current_user(f"Bearer {auth['accessToken']}")
        other_auth = _register(
            email="private@example.com",
            password="another-password",
        )
        other = _current_user(f"Bearer {other_auth['accessToken']}")
        wave = {
            "id": "wave",
            "type": "path",
            "elliottPattern": "impulse",
            "pathPoints": [{"time": 100, "price": 50}],
            "visibleTimeframes": ["5m"],
            "textOffsetX": 12,
        }
        update_drawings("XAUUSD", DrawingChanges(upsert=[wave, {"id": "line", "price": 100}]), user)
        update_drawings("EURUSD", DrawingChanges(upsert=[{"id": "eur"}]), user)
        update_drawings("XAUUSD", DrawingChanges(upsert=[{"id": "line", "price": 120}]), user)
        self.assertEqual(get_drawings("XAUUSD", user), [wave, {"id": "line", "price": 120}])
        self.assertEqual(get_drawings("EURUSD", user), [{"id": "eur"}])
        self.assertEqual(get_drawings("XAUUSD", other), [])
        update_drawings("XAUUSD", DrawingChanges(remove=["wave"]), user)
        self.assertEqual(get_drawings("XAUUSD", user), [{"id": "line", "price": 120}])
        update_drawings("XAUUSD", DrawingChanges(clear=True, upsert=[wave]), user)
        self.assertEqual(get_drawings("XAUUSD", user), [wave])
        with self.assertRaises(HTTPException):
            update_drawings("XAUUSD", DrawingChanges(upsert=[{"type": "trendline"}]), user)
        self.assertEqual(get_drawings("XAUUSD", user), [wave])

    def test_concurrent_incremental_saves_do_not_replace_other_drawings(self):
        from concurrent.futures import ThreadPoolExecutor

        auth = _register(email="parallel@example.com", password="parallel-password")
        user = _current_user(f"Bearer {auth['accessToken']}")

        def save(index):
            update_drawings(
                "XAUUSD", DrawingChanges(upsert=[{"id": str(index), "price": index}]), user
            )

        with ThreadPoolExecutor(max_workers=4) as pool:
            list(pool.map(save, range(100)))
        self.assertEqual(len(get_drawings("XAUUSD", user)), 100)

    def test_overwrite_analysis_preserves_identity_and_keeps_working_drawings(self):
        auth = _register(email="overwrite@example.com", password="analysis-password")
        user = _current_user(f"Bearer {auth['accessToken']}")
        save_drawings("XAUUSD", [{"id": "working"}], user)
        original = save_drawing_analysis(
            "XAUUSD",
            "plan-a",
            DrawingAnalysisInput(name="Original", timeframe="5m", drawings=[{"id": "old"}]),
            user,
        )
        updated = save_drawing_analysis(
            "XAUUSD",
            "plan-a",
            DrawingAnalysisInput(
                name="Revised", timeframe="1h", drawings=[{"id": "edited", "price": 120}]
            ),
            user,
        )
        self.assertEqual(updated["id"], original["id"])
        self.assertEqual(updated["createdAt"], original["createdAt"])
        self.assertGreaterEqual(updated["updatedAt"], original["updatedAt"])
        self.assertEqual(list_drawing_analyses("XAUUSD", user), [updated])
        self.assertEqual(
            get_drawing_analysis("XAUUSD", "plan-a", user)["drawings"],
            [{"id": "edited", "price": 120}],
        )
        self.assertEqual(get_drawings("XAUUSD", user), [{"id": "working"}])
        save_drawing_analysis(
            "XAUUSD",
            "plan-a",
            DrawingAnalysisInput(name="Cleared", timeframe="1h", drawings=[]),
            user,
        )
        self.assertEqual(get_drawing_analysis("XAUUSD", "plan-a", user)["drawings"], [])

    def test_named_analyses_survive_clearing_the_workspace_and_remain_private(self):
        auth = _register(email="analysis@example.com", password="analysis-password")
        user = _current_user(f"Bearer {auth['accessToken']}")
        other_auth = _register(email="other-analysis@example.com", password="analysis-password")
        other = _current_user(f"Bearer {other_auth['accessToken']}")
        drawings = [
            {
                "id": "wave",
                "type": "path",
                "pathPoints": [{"time": 100, "price": 50}],
                "visibleTimeframes": ["5m"],
            }
        ]
        save_drawings("XAUUSD", drawings, user)
        meta = save_drawing_analysis(
            "XAUUSD",
            "first",
            DrawingAnalysisInput(
                name="London plan",
                timeframe="5m",
                drawings=drawings,
                viewport=AnalysisViewport(start=100, end=200),
            ),
            user,
        )
        clear_drawings("XAUUSD", user)
        save_drawings("XAUUSD", [{"id": "new-analysis"}], user)
        self.assertNotIn("drawings", meta)
        self.assertEqual(list_drawing_analyses("XAUUSD", user), [meta])
        self.assertEqual(list_drawing_analyses("EURUSD", user), [])
        self.assertEqual(list_drawing_analyses("XAUUSD", other), [])
        saved = get_drawing_analysis("XAUUSD", "first", user)
        self.assertEqual(saved["drawings"], drawings)
        self.assertEqual(saved["viewport"], {"start": 100, "end": 200})
        with self.assertRaises(HTTPException):
            get_drawing_analysis("XAUUSD", "first", other)
        delete_drawing_analysis("XAUUSD", "first", other)
        self.assertEqual(get_drawing_analysis("XAUUSD", "first", user)["drawings"], drawings)
        delete_drawing_analysis("XAUUSD", "first", user)
        self.assertEqual(list_drawing_analyses("XAUUSD", user), [])
        self.assertEqual(get_drawings("XAUUSD", user), [{"id": "new-analysis"}])


_MP_REFRESH_SCRIPT = """
import json, os, sys, time
from fastapi import HTTPException
from zonetrading_core.accounts.user_sync import RefreshInput, refresh

token = sys.argv[1]
start_at = float(sys.argv[2])
if start_at > 0:
    while time.time() < start_at:
        time.sleep(0.005)
try:
    result = refresh(RefreshInput(refreshToken=token))
    print(json.dumps({"status": 200, "refreshToken": result["refreshToken"]}))
except HTTPException as exc:
    print(json.dumps({"status": exc.status_code, "detail": str(exc.detail)}))
"""


class MultiProcessRefreshTokenTests(unittest.TestCase):
    """True multi-process SQLite concurrency and replay tests for refresh tokens."""

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.db_path = str(Path(self.temp.name) / "users.sqlite3")
        self.previous_database = os.environ.get("OPENCHARTS_USERS_DB")
        os.environ["OPENCHARTS_USERS_DB"] = self.db_path

    def tearDown(self):
        if self.previous_database is None:
            os.environ.pop("OPENCHARTS_USERS_DB", None)
        else:
            os.environ["OPENCHARTS_USERS_DB"] = self.previous_database
        self.temp.cleanup()

    def _spawn_refresh(self, token: str, start_at: float = 0.0) -> subprocess.Popen[str]:
        env = os.environ.copy()
        env["OPENCHARTS_USERS_DB"] = self.db_path
        return subprocess.Popen(  # noqa: S603
            [sys.executable, "-c", _MP_REFRESH_SCRIPT, token, str(start_at)],
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )

    def _collect_refresh(self, proc: subprocess.Popen[str]) -> dict:
        stdout, stderr = proc.communicate(timeout=30)
        self.assertEqual(proc.returncode, 0, msg=f"Subprocess failed: {stderr}")
        return json.loads(stdout.strip().splitlines()[-1])

    def _refresh_in_subprocess(self, token: str) -> dict:
        return self._collect_refresh(self._spawn_refresh(token))

    def _token_row_count(self) -> int:
        with contextlib.closing(sqlite3.connect(self.db_path)) as conn:
            return conn.execute("SELECT COUNT(*) FROM refresh_tokens").fetchone()[0]

    def test_concurrent_refresh_same_parent_across_two_processes(self):
        auth = _register("mp-race@example.com", "strong-password-123")
        parent = auth["refreshToken"]
        self.assertEqual(self._token_row_count(), 1)

        barrier = time.time() + 0.35
        proc_a = self._spawn_refresh(parent, start_at=barrier)
        proc_b = self._spawn_refresh(parent, start_at=barrier)
        res_a = self._collect_refresh(proc_a)
        res_b = self._collect_refresh(proc_b)

        self.assertEqual(res_a["status"], 200)
        self.assertEqual(res_b["status"], 200)
        self.assertEqual(res_a["refreshToken"], res_b["refreshToken"])
        self.assertNotEqual(res_a["refreshToken"], parent)
        # Exactly 1 parent + 1 child minted across both OS processes.
        self.assertEqual(self._token_row_count(), 2)

    def test_grace_retry_from_second_process_returns_same_child(self):
        auth = _register("mp-grace@example.com", "strong-password-123")
        parent = auth["refreshToken"]

        first = self._refresh_in_subprocess(parent)
        second = self._refresh_in_subprocess(parent)

        self.assertEqual(first["status"], 200)
        self.assertEqual(second["status"], 200)
        self.assertEqual(first["refreshToken"], second["refreshToken"])
        self.assertEqual(self._token_row_count(), 2)

    def test_parent_replay_after_child_used_in_other_process_revokes_family(self):
        auth = _register("mp-reuse@example.com", "strong-password-123")
        parent = auth["refreshToken"]

        # Process A rotates parent -> child.
        child_res = self._refresh_in_subprocess(parent)
        self.assertEqual(child_res["status"], 200)
        child = child_res["refreshToken"]

        # Process B uses child -> grandchild.
        grandchild_res = self._refresh_in_subprocess(child)
        self.assertEqual(grandchild_res["status"], 200)
        grandchild = grandchild_res["refreshToken"]

        # Process A replays already-superseded parent -> 401 and full family revoked.
        replay = self._refresh_in_subprocess(parent)
        self.assertEqual(replay["status"], 401)

        # Grandchild in the same family must now be rejected.
        after_revoke = self._refresh_in_subprocess(grandchild)
        self.assertEqual(after_revoke["status"], 401)

    def test_replay_after_grace_expiration_in_other_process_revokes_family(self):
        auth = _register("mp-expired@example.com", "strong-password-123")
        parent = auth["refreshToken"]

        child_res = self._refresh_in_subprocess(parent)
        self.assertEqual(child_res["status"], 200)
        child = child_res["refreshToken"]

        # Age parent's used_at past REFRESH_GRACE directly in SQLite.
        expired_ts = time.time() - REFRESH_GRACE - 10
        with contextlib.closing(sqlite3.connect(self.db_path)) as conn:
            conn.execute(
                "UPDATE refresh_tokens SET used_at = ? WHERE used_at IS NOT NULL",
                (expired_ts,),
            )
            conn.commit()

        # Replaying parent from another process after grace expiration revokes the family.
        replay = self._refresh_in_subprocess(parent)
        self.assertEqual(replay["status"], 401)

        # Child token in that revoked family must no longer work.
        child_attempt = self._refresh_in_subprocess(child)
        self.assertEqual(child_attempt["status"], 401)

    def test_family_revocation_preserves_independent_valid_session(self):
        session_a = _register("mp-family@example.com", "strong-password-123")
        session_b = login(LoginInput(email="mp-family@example.com", password="strong-password-123"))

        parent_a = session_a["refreshToken"]
        parent_b = session_b["refreshToken"]

        # Rotate and trigger reuse revocation on Family A.
        child_a = self._refresh_in_subprocess(parent_a)["refreshToken"]
        grandchild_a = self._refresh_in_subprocess(child_a)["refreshToken"]
        self.assertEqual(self._refresh_in_subprocess(parent_a)["status"], 401)
        self.assertEqual(self._refresh_in_subprocess(grandchild_a)["status"], 401)

        # Independent Family B remains completely valid from another process.
        child_b = self._refresh_in_subprocess(parent_b)
        self.assertEqual(child_b["status"], 200)
        self.assertNotEqual(child_b["refreshToken"], parent_b)


if __name__ == "__main__":
    unittest.main()
