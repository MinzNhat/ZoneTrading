"""Revisioned per-account device paper book sync (`/api/profile/paper`).

Each signed-in account may store its device paper-trading book on the self-hosted
server so all devices see the same book. Writes are guarded by an optimistic
revision: a stale revision returns HTTP 409 Conflict with the server's current
revision and document, never silently overwriting newer edits.
"""

from __future__ import annotations

import json
from datetime import UTC, datetime
from typing import Any

from fastapi import APIRouter, Depends
from fastapi.responses import JSONResponse
from pydantic import BaseModel, ConfigDict, Field

from zonetrading_core.accounts.user_sync import _current_user
from zonetrading_core.documents.workspace_storage import connection

router = APIRouter(tags=["profile"])

MAX_BOOK_BYTES = 2_000_000


class PaperBookDocument(BaseModel):
    model_config = ConfigDict(extra="forbid")
    book: str = Field(max_length=MAX_BOOK_BYTES)


class PaperBookWrite(BaseModel):
    model_config = ConfigDict(extra="forbid")
    revision: int = Field(ge=0)
    document: PaperBookDocument


def _ensure_table(db: Any) -> None:
    db.execute("""CREATE TABLE IF NOT EXISTS profile_paper_books (
            user_id TEXT PRIMARY KEY,
            revision INTEGER NOT NULL,
            payload TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )""")


def _read_row(db: Any, user_id: str) -> dict[str, Any]:
    _ensure_table(db)
    row = db.execute(
        "SELECT revision, payload, updated_at FROM profile_paper_books WHERE user_id=?",
        (user_id,),
    ).fetchone()
    if row is None:
        return {"revision": 0, "document": {}}
    return {
        "revision": int(row["revision"]),
        "document": json.loads(row["payload"]),
        "updatedAt": str(row["updated_at"]),
    }


@router.get("/paper")
def read_paper_book(user: dict[str, Any] = Depends(_current_user)) -> dict[str, Any]:
    with connection() as db:
        return _read_row(db, user["id"])


@router.put("/paper")
def save_paper_book(
    body: PaperBookWrite,
    user: dict[str, Any] = Depends(_current_user),
) -> Any:
    user_id = user["id"]
    with connection() as db:
        _ensure_table(db)
        # Two devices saving at once must not both read the same revision.
        db.execute("BEGIN IMMEDIATE")
        current = _read_row(db, user_id)
        if body.revision != current["revision"]:
            return JSONResponse(status_code=409, content=current)
        next_revision = current["revision"] + 1
        now = datetime.now(UTC).isoformat()
        document = {"book": body.document.book}
        db.execute(
            """INSERT INTO profile_paper_books(user_id, revision, payload, updated_at)
               VALUES(?, ?, ?, ?)
               ON CONFLICT(user_id) DO UPDATE SET
                   revision=excluded.revision,
                   payload=excluded.payload,
                   updated_at=excluded.updated_at""",
            (user_id, next_revision, json.dumps(document), now),
        )
        return {
            "revision": next_revision,
            "document": document,
            "updatedAt": now,
        }
