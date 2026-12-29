"""Regression tests for Round-3 Core security hardening."""

from __future__ import annotations

import io
import json
import sqlite3
import tempfile
import unittest
import zipfile
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import AsyncMock, MagicMock, patch

from fastapi import Response, WebSocketDisconnect
from starlette.requests import Request

from zonetrading_core.accounts import workspace_identity
from zonetrading_core.app import app as bridge
from zonetrading_core.desktop import data_tools
from zonetrading_core.market import routes as market_routes
from zonetrading_core.mt5.manager.config_store import Mt5Instance
from zonetrading_core.mt5.manager.service import Mt5Service


class _DummyWs:
    def __init__(self, *, headers=None, hostname="127.0.0.1", messages=None):
        self.headers = headers or {}
        self.url = SimpleNamespace(hostname=hostname)
        self.accept = AsyncMock()
        self.send_json = AsyncMock()
        self.close = AsyncMock()
        self.receive_text = AsyncMock(side_effect=messages or [WebSocketDisconnect()])


class SecurityHardeningTests(unittest.IsolatedAsyncioTestCase):
    def test_guest_cookie_marks_secure_when_forwarded_https(self):
        db = sqlite3.connect(":memory:")
        db.row_factory = sqlite3.Row
        db.execute(
            "CREATE TABLE guest_workspace_sessions ("
            "id TEXT PRIMARY KEY, token_hash TEXT, created_at TEXT)"
        )
        try:
            with patch.object(workspace_identity, "_workspace_connection", return_value=db):
                scope = {
                    "type": "http",
                    "method": "GET",
                    "scheme": "http",
                    "path": "/api/workspaces",
                    "query_string": b"",
                    "headers": [
                        (b"host", b"127.0.0.1:3030"),
                        (b"x-forwarded-proto", b"https, http"),
                    ],
                }
                request = Request(scope)
                response = Response()
                owner = workspace_identity.workspace_owner(request, response, None)
                self.assertFalse(owner.authenticated)
                cookie_header = response.headers.get("set-cookie", "")
                self.assertIn("Secure", cookie_header)
                self.assertIn("HttpOnly", cookie_header)
        finally:
            db.close()

    def test_logo_fetch_rejects_disallowed_host(self):
        market_routes._LOGO_CACHE.clear()
        with patch(
            "zonetrading_core.assistant.chart_assistant_transport.provider_urlopen"
        ) as mocked:
            result = market_routes._fetch_logo_bytes("https://evil.example/logo.png")
            self.assertIsNone(result)
            mocked.assert_not_called()

    def test_logo_fetch_rejects_oversized_image(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest("Pillow is not installed")
        market_routes._LOGO_CACHE.clear()
        buf = io.BytesIO()
        Image.new("RGB", (2048, 2048), color=(0, 0, 0)).save(buf, format="PNG")
        payload = buf.getvalue()

        class _FakeResp:
            def __enter__(self):
                return self

            def __exit__(self, *_args):
                return False

            def read(self, _limit):
                return payload

        url = "https://assets.coincap.io/assets/icons/btc@2x.png"
        with patch(
            "zonetrading_core.assistant.chart_assistant_transport.provider_urlopen",
            return_value=_FakeResp(),
        ):
            self.assertIsNone(market_routes._fetch_logo_bytes(url))

    async def test_market_ws_rejects_cross_site_origin(self):
        socket = _DummyWs(
            headers={"origin": "https://evil.example"},
            hostname="my-host.example",
        )
        await bridge.mt5_socket(socket)
        socket.accept.assert_not_awaited()
        socket.close.assert_awaited_once_with(code=4403)

    async def test_market_ws_allows_same_host_and_caps_message_size(self):
        huge = json.dumps({"chartSymbols": ["X" * (70 * 1024)]})
        socket = _DummyWs(
            headers={"origin": "https://my-host.example"},
            hostname="my-host.example",
            messages=[huge],
        )
        await bridge.mt5_socket(socket)
        socket.accept.assert_awaited_once()
        self.assertEqual(socket.close.await_args_list[0].kwargs, {"code": 1009})

    def test_read_backup_rejects_oversized_manifest_and_zip_bomb(self):
        with tempfile.TemporaryDirectory() as tmp:
            big_manifest = Path(tmp) / "big_manifest.zip"
            with zipfile.ZipFile(big_manifest, "w", compression=zipfile.ZIP_DEFLATED) as zf:
                zf.writestr("manifest.json", " " * 2048)
            with patch.object(data_tools, "MAX_BACKUP_MANIFEST_BYTES", 512):
                with self.assertRaises(data_tools.DataError) as err:
                    data_tools.read_backup(big_manifest)
                self.assertEqual(err.exception.key, "data.error.unsafe_entry")

            bomb = Path(tmp) / "bomb.zip"
            manifest = {
                "format": data_tools.BACKUP_FORMAT,
                "formatVersion": data_tools.FORMAT_VERSION,
                "files": [{"path": "db/huge.db", "sha256": "0" * 64}],
            }
            with zipfile.ZipFile(bomb, "w", compression=zipfile.ZIP_DEFLATED) as zf:
                zf.writestr("manifest.json", json.dumps(manifest))
                zf.writestr("db/huge.db", b"A" * 8192)
            with patch.object(data_tools, "MAX_BACKUP_UNCOMPRESSED_BYTES", 2048):
                with self.assertRaises(data_tools.DataError) as err:
                    data_tools.read_backup(bomb)
                self.assertEqual(err.exception.key, "data.error.unsafe_entry")

    def test_mt5_service_password_compare_trims_and_uses_constant_time(self):
        instance = Mt5Instance(
            id="inst-1",
            name="Demo",
            terminalPath="C:/MT5/terminal64.exe",
            login=12345,
            server="Broker-Demo",
            role="data",
        )
        handle = SimpleNamespace(
            instance=instance,
            state=SimpleNamespace(connected=True),
            refresh_status=MagicMock(return_value={"connected": True}),
        )
        svc = Mt5Service.__new__(Mt5Service)
        svc.manager = SimpleNamespace(get=lambda _id: handle)
        svc.password_for = lambda _inst: "secret-pass"

        with patch(
            "zonetrading_core.mt5.manager.service.check_credentials",
            return_value={"ok": True, "checked": True},
        ) as check_mock:
            # Matching password with surrounding whitespace reuses connected handle.
            res = svc.test(instance, "  secret-pass \n")
            self.assertEqual(res, {"ok": True, "status": {"connected": True}})
            check_mock.assert_not_called()

            # Different password falls through to check_credentials with trimmed value.
            res2 = svc.test(instance, "  other-pass  ")
            self.assertEqual(res2, {"ok": True, "checked": True})
            check_mock.assert_called_once_with(instance, "other-pass")

    def test_desktop_translator_localizes_keys_and_matches_admin_dictionaries(self):
        from zonetrading_core.desktop.host_api import Translator, mt5_error_text

        t_en = Translator("en")
        t_vi = Translator("vi")
        ok_en = t_en(
            "mt5.test.ok",
            company="Exness",
            login=12345,
            server="Exness-Demo",
            balance=1000,
            currency="USD",
        )
        ok_vi = t_vi(
            "mt5.test.ok",
            company="Exness",
            login=12345,
            server="Exness-Demo",
            balance=1000,
            currency="USD",
        )
        self.assertIn("Connected:", ok_en)
        self.assertIn("12345@Exness-Demo", ok_en)
        self.assertIn("Kết nối thành công:", ok_vi)
        self.assertNotEqual(ok_en, "mt5.test.ok")
        self.assertNotEqual(ok_vi, "mt5.test.ok")

        err_vi = mt5_error_text(t_vi, "auth_failed")
        self.assertNotIn("mt5.error.", err_vi)
        self.assertNotIn("mt5.hint.", err_vi)

        # Ensure bundled Core i18n JSON stays byte-identical to zt-admin resources.
        repo_root = Path(__file__).resolve().parents[4]
        admin_i18n = repo_root / "crates" / "zt-admin" / "resources" / "i18n"
        core_i18n = (
            repo_root / "services" / "core" / "src" / "zonetrading_core" / "desktop" / "i18n"
        )
        if admin_i18n.is_dir():
            for name in ("en.json", "vi.json"):
                self.assertEqual(
                    (core_i18n / name).read_text(encoding="utf-8"),
                    (admin_i18n / name).read_text(encoding="utf-8"),
                )
