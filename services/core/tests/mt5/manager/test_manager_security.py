"""Cross-platform security tests for zonetrading_core.mt5.manager (Phase 9f)."""

from __future__ import annotations

import importlib.resources
import io
import json
import logging
import tempfile
import unittest
from pathlib import Path
from urllib.request import Request

from zonetrading_core.mt5.manager import protocol
from zonetrading_core.mt5.manager.config_store import Mt5Instance
from zonetrading_core.mt5.manager.secret_store import SecretError, SecretStore
from zonetrading_core.mt5.manager.setup import brokers, installer, registry_cleanup, uninstaller


class SecretStoreSecurityTests(unittest.TestCase):
    def test_keyfile_encrypt_decrypt_tamper_and_no_plaintext_leak(self) -> None:
        secret_pw = "SuperSecretBrokerPass!99"
        with tempfile.TemporaryDirectory() as tmp:
            store = SecretStore(Path(tmp), use_dpapi=False)
            with self.assertLogs("zonetrading_core", level=logging.DEBUG) as logs:
                logging.getLogger("zonetrading_core").debug("encrypting")
                token = store.encrypt(secret_pw)
            self.assertNotIn(secret_pw, token)
            self.assertNotIn(secret_pw, "\n".join(logs.output))
            self.assertEqual(store.decrypt(token), secret_pw)

            # Tampered ciphertext is rejected via HMAC check.
            bad_token = token[:-4] + ("AAAA" if not token.endswith("AAAA") else "BBBB")
            with self.assertRaises(SecretError):
                store.decrypt(bad_token)

            inst = Mt5Instance(
                id="inst1",
                name="My Demo",
                terminalPath=str(Path(tmp) / "terminal64.exe"),
                login=12345,
                server="Demo-Server",
                role="data",
                passwordSecret=token,
            )
            self.assertNotIn(secret_pw, repr(inst))
            self.assertNotIn(secret_pw, json.dumps(inst.to_json()))


class InstallerAndBrokersSecurityTests(unittest.TestCase):
    def test_brokers_json_is_readable_as_package_data(self) -> None:
        raw = importlib.resources.files("zonetrading_core.mt5.manager.setup").joinpath(
            "brokers.json"
        )
        data = json.loads(raw.read_text(encoding="utf-8"))
        self.assertIsInstance(data, (list, dict))
        self.assertTrue(data)
        self.assertTrue(brokers.BUNDLED_PATH.is_file())

    def test_installer_requires_https_and_blocks_http_redirect(self) -> None:
        for bad_url in (
            "http://example.com/mt5setup.exe",
            "file:///C:/Windows/System32/cmd.exe",
            "ftp://example.com/mt5setup.exe",
        ):
            with self.assertRaises(installer.InstallerError):
                installer.validate_url(bad_url)

        redirect = installer._HTTPSRedirect()
        req = Request("https://example.com/mt5setup.exe")
        with self.assertRaises(installer.InstallerError):
            redirect.redirect_request(req, None, 302, "Found", {}, "http://example.com/down.exe")

    def test_installer_rejects_non_mz_and_writes_inside_app_dir(self) -> None:
        class _FakeResp(io.BytesIO):
            headers = {"Content-Length": "16"}

            def __enter__(self):
                return self

            def __exit__(self, *_args):
                return False

        with tempfile.TemporaryDirectory() as tmp:
            app_dir = Path(tmp) / "app"
            with self.assertRaises(installer.InstallerError) as err:
                installer.download(
                    "https://download.terminal.free/cdn/web/metaquotes.ltd/mt5/mt5setup.exe",
                    app_dir,
                    progress=lambda _d, _t: None,
                    opener=lambda _r, timeout=0: _FakeResp(b"NOT_A_PE_BINARY!"),
                )
            self.assertEqual(err.exception.key, "mt5.install.error.format")

            path = installer.download(
                "https://download.terminal.free/cdn/web/metaquotes.ltd/mt5/mt5setup.exe",
                app_dir,
                progress=lambda _d, _t: None,
                opener=lambda _r, timeout=0: _FakeResp(b"MZ" + b"\x00" * 14),
            )
            self.assertTrue(path.is_file())
            self.assertTrue(path.resolve().is_relative_to(app_dir.resolve()))


class ProtocolAndCleanupSecurityTests(unittest.TestCase):
    def test_protocol_oversized_reply_becomes_error_response(self) -> None:
        sent: list[bytes] = []

        class _FakeConn:
            def send_bytes(self, data: bytes) -> None:
                sent.append(data)

            def recv_bytes(self, _limit: int) -> bytes:
                return sent[-1]

        conn = _FakeConn()
        protocol.send_reply(conn, {"id": 7, "ok": True, "result": "ok"})
        self.assertEqual(protocol.receive(conn), {"id": 7, "ok": True, "result": "ok"})

        old_max = protocol.MAX_MESSAGE
        protocol.MAX_MESSAGE = 64
        try:
            protocol.send_reply(conn, {"id": 8, "ok": True, "result": "x" * 200})
            decoded = json.loads(sent[-1].decode("utf-8"))
            self.assertFalse(decoded["ok"])
            self.assertEqual(decoded["error"]["code"], "result_too_large")
        finally:
            protocol.MAX_MESSAGE = old_max

    def test_uninstaller_refuses_foreign_terminal_and_registry_refuses_foreign_key(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            foreign = Path(tmp) / "SomeForeignMT5"
            foreign.mkdir()
            exe = foreign / "terminal64.exe"
            exe.write_bytes(b"MZ")
            managed = Path(tmp) / "managed"
            managed.mkdir()
            # Foreign folder without MetaTrader markers is refused by validate_target.
            ctx = uninstaller.SafetyContext(
                allowed_parents=(uninstaller.normalize(managed),),
                forbidden=(),
                data_root=uninstaller.normalize(managed),
            )
            with self.assertRaises(uninstaller.UnsafePath):
                uninstaller.validate_target(foreign, "program", ctx)

        with self.assertRaises(registry_cleanup.CleanupRefused):
            registry_cleanup.parse_key(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run\Evil")


if __name__ == "__main__":
    unittest.main()
