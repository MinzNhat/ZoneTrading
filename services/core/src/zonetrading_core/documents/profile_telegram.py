"""An account's Telegram alerts: its own bot token and chat, kept by this host.

The app sends line alerts to Telegram itself; the host only keeps the two values so every
device of the account has them. A guest keeps them on its own device instead. The token is
returned only to its owner and never written to logs.
"""

from __future__ import annotations

import re

from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, ConfigDict, Field

from zonetrading_core.accounts.user_sync import _connect, _current_user, _read_doc, _write_doc

router = APIRouter(tags=["profile"])

KIND = "telegram"
_TOKEN = re.compile(r"^\d{3,15}:[A-Za-z0-9_-]{20,80}$")
_CHAT = re.compile(r"^(-?\d{1,20}|@[A-Za-z][A-Za-z0-9_]{3,64})$")


class TelegramWrite(BaseModel):
    model_config = ConfigDict(extra="forbid")
    token: str = Field(min_length=1, max_length=120)
    chat: str = Field(min_length=1, max_length=80)


def _read(db, user_id: str) -> dict:
    found = _read_doc(db, user_id, KIND)
    if not isinstance(found, dict):
        return {}
    token, chat = found.get("token"), found.get("chat")
    if isinstance(token, str) and isinstance(chat, str) and token and chat:
        return {"token": token, "chat": chat}
    return {}


@router.get("/telegram")
def read_telegram(user=Depends(_current_user)):
    db = _connect()
    try:
        return _read(db, user["id"])
    finally:
        db.close()


@router.put("/telegram")
def write_telegram(body: TelegramWrite, user=Depends(_current_user)):
    token, chat = body.token.strip(), body.chat.strip()
    if not _TOKEN.match(token):
        raise HTTPException(400, "That does not look like a Telegram bot token.")
    if not _CHAT.match(chat):
        raise HTTPException(400, "A chat ID is a number (or @channel name).")
    db = _connect()
    try:
        _write_doc(db, user["id"], KIND, "", {"token": token, "chat": chat})
        db.commit()
    finally:
        db.close()
    return {"token": token, "chat": chat}


@router.delete("/telegram")
def delete_telegram(user=Depends(_current_user)):
    db = _connect()
    try:
        db.execute(
            "DELETE FROM user_documents WHERE user_id=? AND kind=? AND document_key=''",
            (user["id"], KIND),
        )
        db.commit()
    finally:
        db.close()
    return {}
