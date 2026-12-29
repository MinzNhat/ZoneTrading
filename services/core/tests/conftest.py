"""Shared pytest fixtures for zonetrading_core tests.

Blocks all outbound network connections so tests can never touch real networks
or brokers; loopback sockets (127.0.0.1 / ::1) remain allowed because Windows
asyncio creates a loopback socketpair for its event loop.
"""

from __future__ import annotations

import socket
from pathlib import Path

import pytest

from zonetrading_core.accounts import user_access

_LOOPBACK_HOSTS = frozenset({"127.0.0.1", "::1", "localhost"})


@pytest.fixture(autouse=True)
def _isolate_users_db(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    """Keep every test off the default on-disk users SQLite database."""
    monkeypatch.setenv("OPENCHARTS_USERS_DB", str(tmp_path / "users.sqlite3"))
    user_access.invalidate_cache()


@pytest.fixture(autouse=True)
def _block_outbound_sockets(monkeypatch: pytest.MonkeyPatch) -> None:
    real_connect = socket.socket.connect

    def guarded_connect(self: socket.socket, address: object) -> None:
        host = address[0] if isinstance(address, tuple) and address else None
        if host not in _LOOPBACK_HOSTS:
            raise AssertionError(f"Outbound socket.connect blocked in tests: {address!r}")
        real_connect(self, address)

    monkeypatch.setattr(socket.socket, "connect", guarded_connect)
