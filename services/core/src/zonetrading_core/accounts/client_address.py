"""The address a request came from, for per-address limits."""

from __future__ import annotations

from fastapi import Request

# cloudflared runs on this machine, so only a request from here can carry the
# visitor's address in Cloudflare's header; anyone else could write any address
# there and pass every per-address limit.
_LOOPBACK = frozenset({"127.0.0.1", "::1", "localhost"})


def client_ip(request: Request | None) -> str:
    if request is None:
        return "unknown"
    peer = request.client.host if request.client else "unknown"
    if peer in _LOOPBACK or peer.startswith("127."):
        forwarded = request.headers.get("cf-connecting-ip", "").strip()
        if forwarded:
            return forwarded
    return peer
