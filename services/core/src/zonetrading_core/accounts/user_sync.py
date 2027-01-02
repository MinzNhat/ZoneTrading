"""Local user accounts and per-user chart persistence."""

import base64
import hashlib
import hmac
import json
import os
import secrets
import sqlite3
import threading
import time
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from fastapi import APIRouter, Depends, Header, HTTPException, Request
from pydantic import BaseModel, Field

from zonetrading_core.accounts.client_address import client_ip
from zonetrading_core.accounts.host_policy import SignUpRefused

router = APIRouter(prefix="/api")
ACCESS_TTL = 30 * 60
REFRESH_TTL = 30 * 24 * 60 * 60
REFRESH_GRACE = 60
PASSWORD_ITERATIONS = 310_000
MAX_DOCUMENT_BYTES = 5 * 1024 * 1024
LOGIN_MAX_FAILURES = 8
LOGIN_WINDOW_SECONDS = 15 * 60
_LOGIN_BUCKET_CAP = 4096
_login_failures_lock = threading.Lock()
_login_failures: dict[str, list[float]] = {}
_database_init_lock = threading.Lock()
_initialized_databases: set[str] = set()


def _client_ip(request: Request | None) -> str:
    return client_ip(request)


def _login_rate_limited(keys: tuple[str, ...]) -> bool:
    now = time.monotonic()
    cutoff = now - LOGIN_WINDOW_SECONDS
    with _login_failures_lock:
        for key in keys:
            recent = [t for t in _login_failures.get(key, ()) if t > cutoff]
            if recent:
                _login_failures[key] = recent
            else:
                _login_failures.pop(key, None)
            if len(recent) >= LOGIN_MAX_FAILURES:
                return True
    return False


def _record_login_failure(keys: tuple[str, ...]) -> None:
    now = time.monotonic()
    cutoff = now - LOGIN_WINDOW_SECONDS
    with _login_failures_lock:
        if len(_login_failures) >= _LOGIN_BUCKET_CAP:
            _prune_login_failures(cutoff)
        for key in keys:
            recent = [t for t in _login_failures.get(key, ()) if t > cutoff]
            recent.append(now)
            _login_failures[key] = recent


def _prune_login_failures(cutoff: float) -> None:
    """Make room without forgetting who is being locked out right now.

    Clearing everything would let a flood of made-up addresses reset the lock on
    an account under attack, so only finished windows go, then the keys with the
    fewest failures (a flood has one each; a locked account has many).
    """
    for key in [key for key, times in _login_failures.items() if times[-1] <= cutoff]:
        del _login_failures[key]
    if len(_login_failures) >= _LOGIN_BUCKET_CAP:
        fewest = sorted(
            _login_failures,
            key=lambda key: (len(_login_failures[key]), _login_failures[key][-1]),
        )
        for key in fewest[: len(fewest) - _LOGIN_BUCKET_CAP // 2]:
            del _login_failures[key]


def _clear_login_failures(key: str) -> None:
    with _login_failures_lock:
        _login_failures.pop(key, None)


def reset_login_rate_limits() -> None:
    with _login_failures_lock:
        _login_failures.clear()


def _database_path() -> Path:
    return Path(
        os.getenv("OPENCHARTS_USERS_DB", Path(__file__).with_name("opencharts-users.sqlite3"))
    )


def _connect() -> sqlite3.Connection:
    path = _database_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    connection = sqlite3.connect(str(path), timeout=10)
    connection.row_factory = sqlite3.Row
    connection.execute("PRAGMA foreign_keys=ON")
    connection.execute("PRAGMA busy_timeout=10000")
    path_key = str(path.resolve())
    if path_key not in _initialized_databases:
        with _database_init_lock:
            if path_key not in _initialized_databases:
                connection.execute("PRAGMA journal_mode=WAL")
                connection.executescript("""
                    CREATE TABLE IF NOT EXISTS users (
                        id TEXT PRIMARY KEY,
                        email TEXT NOT NULL UNIQUE COLLATE NOCASE,
                        password_hash BLOB NOT NULL,
                        password_salt BLOB NOT NULL,
                        created_at TEXT NOT NULL
                    );
                    CREATE TABLE IF NOT EXISTS refresh_tokens (
                        token_hash TEXT PRIMARY KEY,
                        user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                        expires_at INTEGER NOT NULL,
                        family_id TEXT,
                        used_at INTEGER,
                        replaced_by_hash TEXT,
                        grace_token_enc BLOB
                    );
                    CREATE TABLE IF NOT EXISTS user_documents (
                        user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                        kind TEXT NOT NULL,
                        document_key TEXT NOT NULL,
                        payload TEXT NOT NULL,
                        updated_at TEXT NOT NULL,
                        PRIMARY KEY (user_id, kind, document_key)
                    );
                    CREATE TABLE IF NOT EXISTS app_secrets (
                        name TEXT PRIMARY KEY,
                        value BLOB NOT NULL
                    );
                    """)
                existing_rt_cols = {
                    row["name"]
                    for row in connection.execute("PRAGMA table_info(refresh_tokens)").fetchall()
                }
                for col, col_type in (
                    ("family_id", "TEXT"),
                    ("used_at", "INTEGER"),
                    ("replaced_by_hash", "TEXT"),
                    ("grace_token_enc", "BLOB"),
                ):
                    if col not in existing_rt_cols:
                        connection.execute(
                            f"ALTER TABLE refresh_tokens ADD COLUMN {col} {col_type}"
                        )
                if not connection.execute(
                    "SELECT 1 FROM app_secrets WHERE name='jwt_secret'"
                ).fetchone():
                    connection.execute(
                        "INSERT INTO app_secrets(name, value) VALUES('jwt_secret', ?)",
                        (secrets.token_bytes(32),),
                    )
                connection.commit()
                _initialized_databases.add(path_key)
    return connection


def _b64(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode("ascii")


def _jwt_secret(connection: sqlite3.Connection) -> bytes:
    row = connection.execute("SELECT value FROM app_secrets WHERE name='jwt_secret'").fetchone()
    if row is None:
        fresh = secrets.token_bytes(32)
        connection.execute(
            "INSERT OR IGNORE INTO app_secrets(name, value) VALUES('jwt_secret', ?)",
            (fresh,),
        )
        connection.commit()
        row = connection.execute("SELECT value FROM app_secrets WHERE name='jwt_secret'").fetchone()
    return bytes(row["value"])


def _issue_access_token(connection: sqlite3.Connection, user_id: str) -> str:
    header = _b64(b'{"alg":"HS256","typ":"JWT"}')
    payload = _b64(
        json.dumps(
            {"sub": user_id, "exp": int(time.time()) + ACCESS_TTL}, separators=(",", ":")
        ).encode()
    )
    unsigned = f"{header}.{payload}"
    signature = hmac.new(_jwt_secret(connection), unsigned.encode(), hashlib.sha256).digest()
    return f"{unsigned}.{_b64(signature)}"


def _user_payload(row: sqlite3.Row) -> dict[str, Any]:
    return {
        "id": row["id"],
        "email": row["email"],
        "firstName": None,
        "lastName": None,
        "roles": ["trader"],
        "status": "ACTIVE",
        "createdAt": row["created_at"],
    }


def _grace_cipher_keys(jwt_secret: bytes) -> tuple[bytes, bytes]:
    enc_key = hmac.new(jwt_secret, b"zt-refresh-grace-enc-v1", hashlib.sha256).digest()
    mac_key = hmac.new(jwt_secret, b"zt-refresh-grace-mac-v1", hashlib.sha256).digest()
    return enc_key, mac_key


def _grace_keystream(enc_key: bytes, nonce: bytes, length: int) -> bytes:
    out = bytearray()
    counter = 0
    while len(out) < length:
        out.extend(hmac.new(enc_key, nonce + counter.to_bytes(4, "big"), hashlib.sha256).digest())
        counter += 1
    return bytes(out[:length])


def _seal_grace_token(jwt_secret: bytes, token: str) -> bytes:
    """Encrypt a rotated child refresh token for cross-process idempotent grace retries."""
    enc_key, mac_key = _grace_cipher_keys(jwt_secret)
    nonce = secrets.token_bytes(16)
    plain = token.encode("utf-8")
    stream = _grace_keystream(enc_key, nonce, len(plain))
    ct = bytes(a ^ b for a, b in zip(plain, stream, strict=True))
    tag = hmac.new(mac_key, nonce + ct, hashlib.sha256).digest()
    return nonce + ct + tag


def _open_grace_token(jwt_secret: bytes, blob: bytes | None) -> str | None:
    if not blob or len(blob) <= 48:
        return None
    enc_key, mac_key = _grace_cipher_keys(jwt_secret)
    nonce, ct, tag = blob[:16], blob[16:-32], blob[-32:]
    expected = hmac.new(mac_key, nonce + ct, hashlib.sha256).digest()
    if not hmac.compare_digest(tag, expected):
        return None
    stream = _grace_keystream(enc_key, nonce, len(ct))
    try:
        return bytes(a ^ b for a, b in zip(ct, stream, strict=True)).decode("utf-8")
    except UnicodeDecodeError:
        return None


def _issue_session(
    connection: sqlite3.Connection,
    user: sqlite3.Row,
    *,
    family_id: str | None = None,
) -> dict[str, Any]:
    refresh = secrets.token_urlsafe(48)
    fam = family_id or secrets.token_hex(16)
    connection.execute(
        """INSERT INTO refresh_tokens(
            token_hash, user_id, expires_at, family_id, used_at, replaced_by_hash, grace_token_enc
        ) VALUES(?, ?, ?, ?, NULL, NULL, NULL)""",
        (
            hashlib.sha256(refresh.encode()).hexdigest(),
            user["id"],
            int(time.time()) + REFRESH_TTL,
            fam,
        ),
    )
    return {
        "accessToken": _issue_access_token(connection, user["id"]),
        "refreshToken": refresh,
        "user": _user_payload(user),
    }


def _current_user(authorization: str | None = Header(default=None)) -> sqlite3.Row:
    if not authorization or not authorization.startswith("Bearer "):
        raise HTTPException(status_code=401, detail="Authentication required.")
    token = authorization[7:]
    connection = _connect()
    try:
        header, payload, signature = token.split(".")
        expected = _b64(
            hmac.new(
                _jwt_secret(connection), f"{header}.{payload}".encode(), hashlib.sha256
            ).digest()
        )
        if not hmac.compare_digest(signature, expected):
            raise ValueError("Invalid signature")
        decoded = json.loads(base64.urlsafe_b64decode(payload + "=" * (-len(payload) % 4)))
        if not isinstance(decoded.get("sub"), str) or int(decoded["exp"]) <= int(time.time()):
            raise ValueError("Expired token")
        user = connection.execute("SELECT * FROM users WHERE id=?", (decoded["sub"],)).fetchone()
        if user is None:
            raise ValueError("Unknown user")
        return user
    except (ValueError, KeyError, TypeError, json.JSONDecodeError, sqlite3.Error) as err:
        raise HTTPException(status_code=401, detail="Invalid or expired session.") from err
    finally:
        connection.close()


class LoginInput(BaseModel):
    email: str = Field(min_length=3, max_length=254, pattern=r"^[^\s@]+@[^\s@]+\.[^\s@]+$")
    password: str = Field(min_length=1, max_length=256)


class RefreshInput(BaseModel):
    refreshToken: str = Field(min_length=32, max_length=256)


def _valid_payload(value: Any) -> str:
    payload = json.dumps(value, separators=(",", ":"), ensure_ascii=False)
    if len(payload.encode("utf-8")) > MAX_DOCUMENT_BYTES:
        raise HTTPException(status_code=413, detail="Saved chart data exceeds the 5 MB limit.")
    return payload


def _read_doc(connection: sqlite3.Connection, user_id: str, kind: str, key: str = "") -> Any:
    row = connection.execute(
        "SELECT payload FROM user_documents WHERE user_id=? AND kind=? AND document_key=?",
        (user_id, kind, key),
    ).fetchone()
    return json.loads(row["payload"]) if row else None


def _write_doc(
    connection: sqlite3.Connection, user_id: str, kind: str, key: str, value: Any
) -> None:
    connection.execute(
        """
        INSERT INTO user_documents(user_id, kind, document_key, payload, updated_at)
        VALUES(?, ?, ?, ?, ?)
        ON CONFLICT(user_id, kind, document_key)
        DO UPDATE SET payload=excluded.payload, updated_at=excluded.updated_at
        """,
        (user_id, kind, key, _valid_payload(value), datetime.now(UTC).isoformat()),
    )


def _read_state(connection: sqlite3.Connection, user_id: str) -> dict[str, Any]:
    docs = connection.execute(
        "SELECT kind, document_key, payload FROM user_documents WHERE user_id=?",
        (user_id,),
    ).fetchall()
    result: dict[str, Any] = {"drawings": {}, "preferences": {}, "chartTemplates": []}
    for doc in docs:
        value = json.loads(doc["payload"])
        if doc["kind"] == "drawings":
            result["drawings"][doc["document_key"]] = value
        elif doc["kind"] == "preferences":
            result["preferences"] = value
        elif doc["kind"] == "chart-templates":
            result["chartTemplates"] = value
    return result


@router.post("/auth/login")
def login(body: LoginInput, request: Request = None):  # type: ignore[assignment]
    from zonetrading_core.accounts.user_access import current_host_policy

    email = str(body.email).strip().lower()
    rate_keys = (f"ip:{_client_ip(request)}", f"email:{email}")
    if _login_rate_limited(rate_keys):
        raise HTTPException(
            status_code=429,
            detail="Too many failed sign-in attempts. Try again later.",
            headers={"Retry-After": "600"},
        )
    connection = _connect()
    try:
        # Only the owner and members hold rows, so an address the policy refuses has no account.
        # It gets the same answer as a wrong password, so nobody can learn who has an account.
        policy = current_host_policy(connection)
        try:
            if policy is None:
                raise SignUpRefused("this server is personal")
            policy.admit(email)
            user = connection.execute("SELECT * FROM users WHERE email=?", (email,)).fetchone()
        except SignUpRefused:
            user = None
        candidate = hashlib.pbkdf2_hmac(
            "sha256",
            body.password.encode(),
            bytes(user["password_salt"]) if user else bytes(16),
            PASSWORD_ITERATIONS,
        )
        if user is None or not hmac.compare_digest(candidate, bytes(user["password_hash"])):
            _record_login_failure(rate_keys)
            raise HTTPException(status_code=401, detail="Email or password is incorrect.")
        _clear_login_failures(f"email:{email}")
        result = _issue_session(connection, user)
        connection.commit()
        return result
    finally:
        connection.close()


@router.post("/auth/refresh")
def refresh(body: RefreshInput):
    token_hash = hashlib.sha256(body.refreshToken.encode()).hexdigest()
    connection = _connect()
    try:
        # Serialize the entire read -> rotate -> issue child flow across ALL processes
        # sharing this SQLite database via BEGIN IMMEDIATE.
        connection.isolation_level = None
        connection.execute("BEGIN IMMEDIATE")
        try:
            now = int(time.time())
            row = connection.execute(
                """SELECT user_id, expires_at, family_id, used_at, replaced_by_hash, grace_token_enc
                FROM refresh_tokens WHERE token_hash=?""",
                (token_hash,),
            ).fetchone()
            if row is None:
                connection.execute("ROLLBACK")
                raise HTTPException(
                    status_code=401, detail="Refresh session is invalid or expired."
                )
            family_id = row["family_id"]
            used_at = row["used_at"]
            replaced_by_hash = row["replaced_by_hash"]

            def _revoke_family() -> None:
                if family_id:
                    connection.execute("DELETE FROM refresh_tokens WHERE family_id=?", (family_id,))
                else:
                    connection.execute(
                        "DELETE FROM refresh_tokens WHERE token_hash=?", (token_hash,)
                    )
                connection.execute("COMMIT")

            if used_at is not None:
                # Replayed rotated token: idempotent across processes ONLY within REFRESH_GRACE
                # while the child token has NOT been used yet. Any replay after child use or
                # after grace expiration revokes the entire token family (reuse detection).
                within_grace = now <= int(used_at) + REFRESH_GRACE and now < int(row["expires_at"])
                child_used = True
                if replaced_by_hash:
                    child = connection.execute(
                        "SELECT used_at, expires_at FROM refresh_tokens WHERE token_hash=?",
                        (replaced_by_hash,),
                    ).fetchone()
                    child_used = (
                        child is None
                        or child["used_at"] is not None
                        or int(child["expires_at"]) <= now
                    )
                if within_grace and not child_used:
                    user = connection.execute(
                        "SELECT * FROM users WHERE id=?", (row["user_id"],)
                    ).fetchone()
                    replayed_child = _open_grace_token(
                        _jwt_secret(connection),
                        bytes(row["grace_token_enc"]) if row["grace_token_enc"] else None,
                    )
                    if user is not None and replayed_child is not None:
                        result = {
                            "accessToken": _issue_access_token(connection, user["id"]),
                            "refreshToken": replayed_child,
                            "user": _user_payload(user),
                        }
                        connection.execute("COMMIT")
                        return result
                _revoke_family()
                raise HTTPException(
                    status_code=401, detail="Refresh session is invalid or expired."
                )

            if int(row["expires_at"]) <= now:
                connection.execute("ROLLBACK")
                raise HTTPException(
                    status_code=401, detail="Refresh session is invalid or expired."
                )

            user = connection.execute(
                "SELECT * FROM users WHERE id=?", (row["user_id"],)
            ).fetchone()
            if user is None:
                connection.execute("ROLLBACK")
                raise HTTPException(
                    status_code=401, detail="Refresh session is invalid or expired."
                )

            fam = family_id or secrets.token_hex(16)
            result = _issue_session(connection, user, family_id=fam)
            child_hash = hashlib.sha256(result["refreshToken"].encode()).hexdigest()
            sealed = _seal_grace_token(_jwt_secret(connection), result["refreshToken"])
            connection.execute(
                """UPDATE refresh_tokens
                SET expires_at=MIN(expires_at, ?), family_id=?, used_at=?,
                    replaced_by_hash=?, grace_token_enc=?
                WHERE token_hash=?""",
                (now + REFRESH_GRACE, fam, now, child_hash, sealed, token_hash),
            )
            connection.execute("COMMIT")
            return result
        except HTTPException:
            raise
        except Exception:
            if connection.in_transaction:
                connection.execute("ROLLBACK")
            raise
    finally:
        connection.close()


@router.post("/auth/logout")
def logout(body: RefreshInput | None = None):
    if body is not None:
        connection = _connect()
        try:
            connection.execute(
                "DELETE FROM refresh_tokens WHERE token_hash=?",
                (hashlib.sha256(body.refreshToken.encode()).hexdigest(),),
            )
            connection.commit()
        finally:
            connection.close()
    return {"success": True}


@router.get("/auth/me")
def me(user: sqlite3.Row = Depends(_current_user)):
    return _user_payload(user)


@router.get("/auth/preferences")
def get_preferences(user: sqlite3.Row = Depends(_current_user)):
    connection = _connect()
    try:
        return _read_doc(connection, user["id"], "preferences") or {}
    finally:
        connection.close()


@router.patch("/auth/preferences")
def patch_preferences(patch: dict[str, Any], user: sqlite3.Row = Depends(_current_user)):
    connection = _connect()
    try:
        current = _read_doc(connection, user["id"], "preferences") or {}
        current.update(patch)
        _write_doc(connection, user["id"], "preferences", "", current)
        connection.commit()
        return current
    finally:
        connection.close()


@router.get("/sync/state")
def get_sync_state(user: sqlite3.Row = Depends(_current_user)):
    connection = _connect()
    try:
        return _read_state(connection, user["id"])
    finally:
        connection.close()


@router.put("/sync/state")
def migrate_sync_state(state: dict[str, Any], user: sqlite3.Row = Depends(_current_user)):
    drawings = state.get("drawings", {})
    preferences = state.get("preferences", {})
    templates = state.get("chartTemplates", [])
    if (
        not isinstance(drawings, dict)
        or not isinstance(preferences, dict)
        or not isinstance(templates, list)
    ):
        raise HTTPException(status_code=400, detail="Invalid saved chart data.")
    connection = _connect()
    try:
        for symbol, local in drawings.items():
            if not isinstance(symbol, str) or not isinstance(local, list):
                raise HTTPException(status_code=400, detail="Invalid drawing document.")
            server = _read_doc(connection, user["id"], "drawings", symbol) or []
            merged = {
                drawing.get("id"): drawing
                for drawing in server
                if isinstance(drawing, dict) and isinstance(drawing.get("id"), str)
            }
            merged.update(
                {
                    drawing.get("id"): drawing
                    for drawing in local
                    if isinstance(drawing, dict) and isinstance(drawing.get("id"), str)
                }
            )
            _write_doc(connection, user["id"], "drawings", symbol, list(merged.values()))
        current_prefs = _read_doc(connection, user["id"], "preferences") or {}
        current_prefs.update(preferences)
        _write_doc(connection, user["id"], "preferences", "", current_prefs)
        server_templates = _read_doc(connection, user["id"], "chart-templates") or []
        by_name = {
            item["name"]: item
            for item in server_templates
            if isinstance(item, dict) and isinstance(item.get("name"), str)
        }
        by_name.update(
            {
                item["name"]: item
                for item in templates
                if isinstance(item, dict) and isinstance(item.get("name"), str)
            }
        )
        _write_doc(connection, user["id"], "chart-templates", "", list(by_name.values()))
        connection.commit()
        return _read_state(connection, user["id"])
    finally:
        connection.close()


@router.get("/sync/drawings/{symbol}")
def get_drawings(symbol: str, user: sqlite3.Row = Depends(_current_user)):
    connection = _connect()
    try:
        return _read_doc(connection, user["id"], "drawings", symbol) or []
    finally:
        connection.close()


@router.put("/sync/drawings/{symbol}")
def save_drawings(symbol: str, drawings: list[Any], user: sqlite3.Row = Depends(_current_user)):
    if len(drawings) > 20_000:
        raise HTTPException(status_code=413, detail="Too many drawings in one symbol.")
    connection = _connect()
    try:
        _write_doc(connection, user["id"], "drawings", symbol, drawings)
        connection.commit()
        return {"saved": True}
    finally:
        connection.close()


@router.delete("/sync/drawings/{symbol}")
def clear_drawings(symbol: str, user: sqlite3.Row = Depends(_current_user)):
    connection = _connect()
    try:
        connection.execute(
            "DELETE FROM user_documents WHERE user_id=? AND kind='drawings' AND document_key=?",
            (user["id"], symbol),
        )
        connection.commit()
        return {"cleared": True}
    finally:
        connection.close()


class DrawingChanges(BaseModel):
    upsert: list[dict[str, Any]] = Field(default_factory=list)
    remove: list[str] = Field(default_factory=list)
    clear: bool = False


@router.patch("/sync/drawings/{symbol}")
def update_drawings(
    symbol: str, changes: DrawingChanges, user: sqlite3.Row = Depends(_current_user)
):
    """Apply one client's changes without replacing other saved drawings."""
    if len(changes.upsert) > 20_000 or len(changes.remove) > 20_000:
        raise HTTPException(status_code=413, detail="Too many drawing changes.")
    if any(
        not isinstance(drawing.get("id"), str) or not drawing["id"] for drawing in changes.upsert
    ):
        raise HTTPException(status_code=400, detail="Each drawing must have an ID.")
    connection = _connect()
    try:
        # Serialize read/modify/write across tabs, devices and server workers.
        connection.execute("BEGIN IMMEDIATE")
        previous = (
            [] if changes.clear else (_read_doc(connection, user["id"], "drawings", symbol) or [])
        )
        removed = set(changes.remove)
        drawings = {
            drawing["id"]: drawing
            for drawing in previous
            if isinstance(drawing, dict)
            and isinstance(drawing.get("id"), str)
            and drawing["id"] not in removed
        }
        for drawing in changes.upsert:
            drawings[drawing["id"]] = drawing
        if len(drawings) > 20_000:
            raise HTTPException(status_code=413, detail="Too many drawings in one symbol.")
        _write_doc(connection, user["id"], "drawings", symbol, list(drawings.values()))
        connection.commit()
        return {"saved": True}
    finally:
        connection.close()


@router.get("/sync/chart-templates")
def get_chart_templates(user: sqlite3.Row = Depends(_current_user)):
    connection = _connect()
    try:
        return _read_doc(connection, user["id"], "chart-templates") or []
    finally:
        connection.close()


class AnalysisViewport(BaseModel):
    start: float
    end: float


class DrawingAnalysisInput(BaseModel):
    name: str = Field(min_length=1, max_length=100)
    timeframe: str = Field(min_length=1, max_length=10)
    drawings: list[dict[str, Any]]
    createdAt: datetime | None = None
    viewport: AnalysisViewport | None = None


def _analysis_key(symbol: str, analysis_id: str) -> str:
    return json.dumps([symbol, analysis_id], ensure_ascii=False)


@router.get("/sync/drawing-analyses/{symbol}")
def list_drawing_analyses(symbol: str, user: sqlite3.Row = Depends(_current_user)):
    connection = _connect()
    try:
        # Metadata is separate, so browsing history never reads every drawing.
        rows = connection.execute(
            "SELECT payload FROM user_documents WHERE user_id=? AND kind='drawing-analysis-meta'",
            (user["id"],),
        ).fetchall()
        items = [json.loads(row["payload"]) for row in rows]
        return sorted(
            (item for item in items if item.get("symbol") == symbol),
            key=lambda item: item.get("updatedAt", item["createdAt"]),
            reverse=True,
        )
    finally:
        connection.close()


@router.get("/sync/drawing-analyses/{symbol}/{analysis_id}")
def get_drawing_analysis(symbol: str, analysis_id: str, user: sqlite3.Row = Depends(_current_user)):
    connection = _connect()
    try:
        saved = _read_doc(
            connection, user["id"], "drawing-analysis", _analysis_key(symbol, analysis_id)
        )
        if saved is None:
            raise HTTPException(status_code=404, detail="Saved analysis not found.")
        return saved
    finally:
        connection.close()


@router.put("/sync/drawing-analyses/{symbol}/{analysis_id}")
def save_drawing_analysis(
    symbol: str,
    analysis_id: str,
    body: DrawingAnalysisInput,
    user: sqlite3.Row = Depends(_current_user),
):
    name = body.name.strip()
    if (
        not name
        or len(body.drawings) > 20_000
        or any(not isinstance(d.get("id"), str) or not d["id"] for d in body.drawings)
    ):
        raise HTTPException(status_code=400, detail="Invalid saved analysis.")
    connection = _connect()
    try:
        connection.execute("BEGIN IMMEDIATE")
        key = _analysis_key(symbol, analysis_id)
        previous = _read_doc(connection, user["id"], "drawing-analysis-meta", key)
        created = (
            previous["createdAt"] if previous else (body.createdAt or datetime.now(UTC)).isoformat()
        )
        meta = {
            "id": analysis_id,
            "symbol": symbol,
            "name": name,
            "timeframe": body.timeframe,
            "createdAt": created,
            "updatedAt": datetime.now(UTC).isoformat(),
            "drawingCount": len(body.drawings),
        }
        saved = {
            **meta,
            "drawings": body.drawings,
            "viewport": body.viewport.model_dump() if body.viewport else None,
        }
        _write_doc(connection, user["id"], "drawing-analysis", key, saved)
        _write_doc(connection, user["id"], "drawing-analysis-meta", key, meta)
        connection.commit()
        return meta
    finally:
        connection.close()


@router.delete("/sync/drawing-analyses/{symbol}/{analysis_id}")
def delete_drawing_analysis(
    symbol: str, analysis_id: str, user: sqlite3.Row = Depends(_current_user)
):
    connection = _connect()
    try:
        connection.execute(
            "DELETE FROM user_documents WHERE user_id=? AND document_key=? "
            "AND kind IN ('drawing-analysis', 'drawing-analysis-meta')",
            (user["id"], _analysis_key(symbol, analysis_id)),
        )
        connection.commit()
        return {"deleted": True}
    finally:
        connection.close()


@router.put("/sync/chart-templates")
def save_chart_templates(templates: list[Any], user: sqlite3.Row = Depends(_current_user)):
    connection = _connect()
    try:
        _write_doc(connection, user["id"], "chart-templates", "", templates)
        connection.commit()
        return templates
    finally:
        connection.close()
