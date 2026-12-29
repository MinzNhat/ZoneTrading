"""Windows and phone apps that already know this host.

The apps are built once. A copy for one host only adds its address: behind the Setup
program's own content, which Setup reads and writes beside the installed app
(``frontend/scripts/app.iss``), and as one extra entry in the APK's signing block, the place
Android leaves for such notes, so the signature stays valid.

The connector is the same Setup program, told to install the connector alone.
"""

from __future__ import annotations

import ipaddress
import os
import struct
import sys
import threading
from pathlib import Path
from urllib.parse import urlsplit

from fastapi import APIRouter, HTTPException, Request, Response

TEMPLATES_ENV = "ZONETRADING_APP_TEMPLATES"
PUBLIC_URL_ENV = "ZONETRADING_PUBLIC_URL"
SETUP_MARK = b"ZTHOSTNOTE01"  # Setup looks for it at its very end
SETUP_NOTE = 512  # bytes before the mark, filled with spaces
APK_NOTE = 0x5A544853  # "ZTHS"; the Android app looks for the same number
APK_MAGIC = b"APK Sig Block 42"
NAMES = {
    "windows": "ZoneTrading-Setup.exe",
    "connector": "ZoneTrading-Connector-Setup.exe",
    "android": "ZoneTrading.apk",
}
TYPES = {
    "windows": "application/octet-stream",
    "connector": "application/octet-stream",
    "android": "application/vnd.android.package-archive",
}

router = APIRouter(prefix="/api/apps", tags=["apps"])
_made: dict[str, tuple[tuple[str, int], bytes]] = {}
_making = threading.Lock()


class PackageError(RuntimeError):
    """The app to copy is missing or not what it should be."""


def templates() -> Path:
    chosen = os.getenv(TEMPLATES_ENV, "").strip()
    if chosen:
        return Path(chosen)
    if getattr(sys, "frozen", False):
        return Path(sys.executable).resolve().parent.parent / "apps"
    return Path(__file__).resolve().parents[2] / "frontend" / "target" / "apps"


def template(platform: str) -> Path | None:
    root = templates()
    path = {
        "windows": root / "windows" / "ZoneTradingSetup.exe",
        "connector": root / "windows" / "ZoneTradingSetup.exe",
        "android": root / "android" / "ZoneTrading.apk",
    }.get(platform)
    return path if path is not None and path.is_file() else None


def available() -> dict[str, bool]:
    return {name: template(name) is not None for name in NAMES}


def clean_address(address: str) -> str:
    try:
        parts = urlsplit(address.strip())
        port = parts.port
    except ValueError as error:
        raise PackageError("bad_address") from error
    if (
        parts.scheme not in ("http", "https")
        or not parts.hostname
        or parts.username is not None
        or parts.password is not None
        or any(char.isspace() for char in parts.netloc)
        or (port is not None and port == 0)
    ):
        raise PackageError("bad_address")
    return f"{parts.scheme}://{parts.netloc}"


def android_address(address: str) -> str:
    """A phone needs the host's public or LAN address, never the phone's loopback."""

    address = clean_address(address)
    parts = urlsplit(address)
    host = parts.hostname.rstrip(".").lower()
    if host == "localhost" or host.endswith(".localhost"):
        raise PackageError("bad_address")
    try:
        ip = ipaddress.ip_address(host)
    except ValueError:
        if parts.scheme != "https":
            raise PackageError("bad_address") from None
        return address
    if isinstance(ip, ipaddress.IPv6Address) and ip.ipv4_mapped:
        ip = ip.ipv4_mapped
    if ip.is_loopback or ip.is_unspecified or ip.is_multicast or ip.is_link_local:
        raise PackageError("bad_address")
    private_lan = (
        any(
            ip in network
            for network in (
                ipaddress.ip_network("10.0.0.0/8"),
                ipaddress.ip_network("172.16.0.0/12"),
                ipaddress.ip_network("192.168.0.0/16"),
            )
        )
        if isinstance(ip, ipaddress.IPv4Address)
        else ip in ipaddress.ip_network("fc00::/7")
    )
    if parts.scheme == "http" and not private_lan:
        raise PackageError("bad_address")
    return address


def note_in_setup(program: bytes, address: str, part: str) -> bytes:
    """``program`` with the host's address and what to install ("app" or "connector")."""

    note = f"{address}\n{part}\n".encode("ascii")
    if len(note) > SETUP_NOTE:
        raise PackageError("bad_address")
    if program.endswith(SETUP_MARK):
        program = program[: -len(SETUP_MARK) - SETUP_NOTE]
    return program + note.ljust(SETUP_NOTE) + SETUP_MARK


def note_in_apk(apk: bytes, note: bytes) -> bytes:
    """``apk`` with ``note`` in its signing block (one note, the last one wins)."""

    end = apk.rfind(b"PK\x05\x06")
    if end < 0:
        raise PackageError("not_an_apk")
    directory = struct.unpack_from("<I", apk, end + 16)[0]
    if apk[directory - 16 : directory] != APK_MAGIC:
        raise PackageError("not_signed")
    size = struct.unpack_from("<Q", apk, directory - 24)[0]
    start = directory - size - 8
    if start < 0 or struct.unpack_from("<Q", apk, start)[0] != size:
        raise PackageError("not_signed")
    kept, at, stop = b"", start + 8, directory - 24
    while at < stop:
        length, kind = struct.unpack_from("<QI", apk, at)
        if length < 4 or at + 8 + length > stop:
            raise PackageError("not_signed")
        if kind != APK_NOTE:
            kept += apk[at : at + 8 + length]
        at += 8 + length
    pairs = kept + struct.pack("<QI", len(note) + 4, APK_NOTE) + note
    size = struct.pack("<Q", len(pairs) + 24)
    block = size + pairs + size + APK_MAGIC
    tail = bytearray(apk[directory:])
    struct.pack_into("<I", tail, end - directory + 16, start + len(block))
    return apk[:start] + block + bytes(tail)


def make(platform: str, address: str) -> bytes:
    """The app for ``platform`` that opens this address. The last copy is kept."""

    source = template(platform)
    if source is None:
        raise PackageError("missing")
    address = clean_address(address)
    if platform == "android":
        address = android_address(address)
    key = (address, source.stat().st_mtime_ns)
    with _making:
        kept = _made.get(platform)
        if kept is None or kept[0] != key:
            content = source.read_bytes()
            if platform == "android":
                content = note_in_apk(content, address.encode())
            else:
                part = "app" if platform == "windows" else "connector"
                content = note_in_setup(content, address, part)
            kept = _made[platform] = (key, content)
        return kept[1]


@router.get("")
def apps() -> dict[str, bool]:
    return available()


@router.get("/build")
def build() -> dict[str, str]:
    """The identity of each app this host hands out, so a running app sees a newer one."""

    import json

    try:
        found = json.loads((templates() / "build.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    if not isinstance(found, dict):
        return {}
    return {str(key): str(value) for key, value in found.items() if isinstance(value, str)}


TRUSTED_PROXIES_ENV = "ZONETRADING_TRUSTED_PROXIES"


def _is_trusted_proxy(client_host: str) -> bool:
    if not client_host:
        return False
    if client_host in {"127.0.0.1", "::1", "localhost"}:
        return True
    configured = {
        item.strip() for item in os.getenv(TRUSTED_PROXIES_ENV, "").split(",") if item.strip()
    }
    return client_host in configured


def _host_allowed(raw_host: str, trusted_hosts: set[str]) -> bool:
    parsed = urlsplit(f"http://{raw_host}")
    hostname = (parsed.hostname or "").strip().lower()
    if not hostname or parsed.username or parsed.password or parsed.path:
        return False
    if hostname in trusted_hosts or hostname == "localhost":
        return True
    try:
        ip = ipaddress.ip_address(hostname)
        return ip.is_loopback or ip.is_private
    except ValueError:
        return False


def _request_address(request: Request) -> str:
    env_url = os.getenv(PUBLIC_URL_ENV, "").strip()
    if env_url:
        return env_url
    from zonetrading_core.desktop.share_origins import active_share_origin

    tunnel = active_share_origin()
    trusted_hosts: set[str] = set()
    if tunnel:
        tunnel_host = (urlsplit(tunnel).hostname or "").strip().lower()
        if tunnel_host:
            trusted_hosts.add(tunnel_host)

    client_host = request.client.host if request.client else ""
    if _is_trusted_proxy(client_host):
        proto = (request.headers.get("x-forwarded-proto") or "").split(",", 1)[0].strip().lower()
        fwd_host = (request.headers.get("x-forwarded-host") or "").split(",", 1)[0].strip()
        if proto == "https" and fwd_host:
            if not _host_allowed(fwd_host, trusted_hosts):
                raise HTTPException(
                    400, {"code": "untrusted_host", "message": "Untrusted forwarded host header."}
                )
            return f"https://{fwd_host}"

    if tunnel:
        return tunnel

    base = str(request.base_url)
    base_host = (urlsplit(base).netloc or "").strip()
    if not _host_allowed(base_host, trusted_hosts):
        raise HTTPException(400, {"code": "untrusted_host", "message": "Untrusted host header."})
    return base


@router.get("/{platform}")
def download(platform: str, request: Request) -> Response:
    address = _request_address(request)
    try:
        if platform == "android":
            android_address(address)
    except PackageError as error:
        raise HTTPException(
            409,
            {
                "code": "app_host_address",
                "message": (
                    "Choose the host's public HTTPS or LAN address" " before downloading Android."
                ),
            },
        ) from error
    try:
        content = make(platform, address)
    except PackageError as error:
        raise HTTPException(
            404, {"code": "app_missing", "message": "This host has no such app yet."}
        ) from error
    return Response(
        content,
        media_type=TYPES[platform],
        headers={
            "Content-Disposition": f'attachment; filename="{NAMES[platform]}"',
            "Cache-Control": "no-store",
        },
    )
