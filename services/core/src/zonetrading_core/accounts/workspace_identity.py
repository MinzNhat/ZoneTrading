"""Guests own server workspaces through an opaque HttpOnly cookie; accounts use JWTs."""

import hashlib
import os
import secrets
from dataclasses import dataclass
from datetime import UTC, datetime
from urllib.parse import urlparse
from uuid import uuid4

from fastapi import Header, HTTPException, Request, Response

from zonetrading_core.accounts.user_sync import _current_user


def _workspace_connection():
    from zonetrading_core.documents.workspace_storage import connection

    return connection()


COOKIE = "zonetrading_workspace_session"


@dataclass(frozen=True)
class WorkspaceOwner:
    id: str
    authenticated: bool


def workspace_owner(
    request: Request,
    response: Response,
    authorization: str | None = Header(default=None),
):
    if authorization:
        user = _current_user(authorization)
        return WorkspaceOwner(f"user:{user['id']}", True)
    origin = request.headers.get("origin")
    allowed = set(filter(None, os.getenv("ZONETRADING_ALLOWED_ORIGINS", "").split(",")))
    if (
        request.method not in {"GET", "HEAD"}
        and origin
        and urlparse(origin).hostname not in {"localhost", "127.0.0.1", request.url.hostname}
        and origin not in allowed
    ):
        raise HTTPException(403, "Origin is not allowed")
    token = request.cookies.get(COOKIE)
    with _workspace_connection() as db:
        row = (
            db.execute(
                "SELECT id FROM guest_workspace_sessions WHERE token_hash=?",
                (hashlib.sha256(token.encode()).hexdigest(),),
            ).fetchone()
            if token
            else None
        )
        if row:
            return WorkspaceOwner(f"guest:{row['id']}", False)
        token = secrets.token_urlsafe(32)
        identity = str(uuid4())
        db.execute(
            "INSERT INTO guest_workspace_sessions(id,token_hash,created_at) VALUES(?,?,?)",
            (
                identity,
                hashlib.sha256(token.encode()).hexdigest(),
                datetime.now(UTC).isoformat(),
            ),
        )
    forwarded_proto = request.headers.get("x-forwarded-proto", "").split(",", 1)[0].strip().lower()
    response.set_cookie(
        COOKIE,
        token,
        max_age=365 * 86400,
        httponly=True,
        secure=request.url.scheme == "https" or forwarded_proto == "https",
        samesite="lax",
        path="/api",
    )
    return WorkspaceOwner(f"guest:{identity}", False)
