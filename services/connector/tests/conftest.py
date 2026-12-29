"""Test configuration for zonetrading-connector: blocks real outbound network connections."""

from __future__ import annotations

import socket

import pytest

_ORIG_CONNECT = socket.socket.connect


@pytest.fixture(autouse=True)
def _block_external_network(monkeypatch: pytest.MonkeyPatch) -> None:
    def _guarded_connect(self: socket.socket, address: object) -> None:
        host = address[0] if isinstance(address, tuple) and address else ""
        if host not in ("127.0.0.1", "::1", "localhost"):
            raise RuntimeError(f"Outbound network blocked in tests: {address!r}")
        return _ORIG_CONNECT(self, address)

    monkeypatch.setattr(socket.socket, "connect", _guarded_connect)
