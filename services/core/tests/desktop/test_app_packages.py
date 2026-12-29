import io
import os
import struct
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

from fastapi import HTTPException, Request

from zonetrading_core.desktop import app_packages


def signed_zip() -> bytes:
    plain = io.BytesIO()
    with zipfile.ZipFile(plain, "w") as pack:
        pack.writestr("AndroidManifest.xml", "app")
    data = plain.getvalue()
    end = data.rfind(b"PK\x05\x06")
    start = struct.unpack_from("<I", data, end + 16)[0]
    pair = struct.pack("<QI", 4 + 9, 0x7109871A) + b"signature"
    size = struct.pack("<Q", len(pair) + 24)
    block = size + pair + size + app_packages.APK_MAGIC
    tail = bytearray(data[start:])
    struct.pack_into("<I", tail, end - start + 16, start + len(block))
    return data[:start] + block + bytes(tail)


class AppPackagesTest(unittest.TestCase):
    def test_android_requires_a_remote_origin(self):
        for address in (
            "http://127.0.0.1:3020",
            "https://127.5.6.7",
            "http://localhost:3020",
            "https://LOCALHOST.",
            "https://one.localhost",
            "http://[::1]:3020",
            "https://[::ffff:127.0.0.1]",
            "http://0.0.0.0:3020",
            "http://8.8.8.8",
            "http://host.example",
            "https://user:password@host.example",
            "http://[bad",
        ):
            with self.subTest(address=address), self.assertRaises(app_packages.PackageError):
                app_packages.android_address(address)
        for address in (
            "http://192.168.1.2:3020",
            "http://10.0.0.2:3020",
            "http://172.16.0.2:3020",
            "http://[fd00::2]:3020",
            "https://host.example",
        ):
            self.assertEqual(app_packages.android_address(address), address)

    def test_android_download_uses_public_or_lan_and_refuses_loopback(self):
        request = Request(
            {
                "type": "http",
                "scheme": "http",
                "server": ("127.0.0.1", 3020),
                "path": "/api/apps/android",
                "root_path": "",
                "headers": [],
            }
        )
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "android"
            root.mkdir()
            (root / "ZoneTrading.apk").write_bytes(signed_zip())
            with mock.patch.dict(
                os.environ,
                {app_packages.TEMPLATES_ENV: folder, app_packages.PUBLIC_URL_ENV: ""},
            ):
                with self.assertRaises(HTTPException) as failure:
                    app_packages.download("android", request)
                self.assertEqual(failure.exception.status_code, 409)
                for address in ("https://host.example", "http://192.168.1.2:3020"):
                    with mock.patch.dict(os.environ, {app_packages.PUBLIC_URL_ENV: address}):
                        reply = app_packages.download("android", request)
                    self.assertIn(address.encode(), reply.body)
                    self.assertNotIn(b"127.0.0.1", reply.body)
                with self.assertRaises(app_packages.PackageError):
                    app_packages.make("android", "http://localhost:3020")

    def test_apk_keeps_signature_and_files(self):
        apk = signed_zip()
        once = app_packages.note_in_apk(apk, b"https://one.example")
        twice = app_packages.note_in_apk(once, b"https://two.example")
        self.assertIn(b"signature", twice)
        self.assertIn(b"https://two.example", twice)
        self.assertNotIn(b"https://one.example", twice)
        with zipfile.ZipFile(io.BytesIO(twice)) as pack:
            self.assertEqual(pack.read("AndroidManifest.xml"), b"app")

    def test_unsigned_apk_is_refused(self):
        plain = io.BytesIO()
        with zipfile.ZipFile(plain, "w") as pack:
            pack.writestr("a", "b")
        with self.assertRaises(app_packages.PackageError):
            app_packages.note_in_apk(plain.getvalue(), b"x")

    def test_setup_names_the_host_and_the_part(self):
        with tempfile.TemporaryDirectory() as folder:
            app = Path(folder) / "windows"
            app.mkdir()
            (app / "ZoneTradingSetup.exe").write_bytes(b"setup")
            with mock.patch.dict(os.environ, {app_packages.TEMPLATES_ENV: folder}):
                self.assertEqual(
                    app_packages.available(),
                    {"windows": True, "connector": True, "android": False},
                )
                content = app_packages.make("windows", "https://host.example/x")
                small = app_packages.make("connector", "https://host.example/x")
                with self.assertRaises(app_packages.PackageError):
                    app_packages.make("android", "https://host.example")
        self.assertTrue(content.startswith(b"setup") and len(content) == 5 + 512 + 12)
        self.assertIn(b"https://host.example\napp\n", content)
        self.assertIn(b"https://host.example\nconnector\n", small)
        again = app_packages.note_in_setup(content, "https://b.example", "app")
        self.assertEqual(len(again), len(content))


if __name__ == "__main__":
    unittest.main()
