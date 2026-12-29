"""Fast trading through the ZoneTradingFast EA.

MetaTrader 5's Python API sends one blocking request at a time (about half a second
each at the broker), so closing eight positions took four seconds and twenty quick
Buy clicks waited on each other. The EA, attached to the terminal, sends requests with
``OrderSendAsync``: a batch at once, and several commands in flight together. Core
writes ``MQL5/Files/ZoneTradingFast/cmd/<name>.txt`` and reads ``out/<name>.txt``.

Core still decides and checks every request (account, symbol, volume, prices, risk);
the EA only sends what Core wrote. When the EA is not running, callers use the
ordinary MetaTrader 5 Python path instead.
"""

from __future__ import annotations

import logging
import os
import threading
import time
from pathlib import Path

logger = logging.getLogger(__name__)


def source_path() -> Path:
    """Locate ``ZoneTradingFast.mq5`` in env, frozen PyInstaller bundle, or source tree."""
    env = os.environ.get("ZONETRADING_FAST_EA_SOURCE")
    if env:
        return Path(env)
    from zonetrading_core.desktop.environment import bundle_dir, is_frozen

    if is_frozen():
        for candidate in (
            bundle_dir() / "ea" / "ZoneTradingFast.mq5",
            bundle_dir() / "ZoneTradingFast.mq5",
        ):
            if candidate.is_file():
                return candidate
    repo_ea = Path(__file__).resolve().parents[5] / "connector" / "ea" / "ZoneTradingFast.mq5"
    if repo_ea.is_file():
        return repo_ea
    return Path(__file__).with_name("ZoneTradingFast.mq5")


SOURCE = source_path()
EXPERT = "ZoneTrading\\ZoneTradingFast"
# 1 closes and cancels; 2 also sends Core's whole requests.
FAST_VERSION = 2
# The EA writes its heartbeat every second.
STALE = 3.0
ANSWER_WAIT = 10.0
MOST = 200

_counter = 0
_counter_lock = threading.Lock()


def folder(data_path: str | Path) -> Path:
    return Path(data_path) / "MQL5" / "Files" / "ZoneTradingFast"


def expert_path(data_path: str | Path) -> Path:
    return Path(data_path) / "MQL5" / "Experts" / "ZoneTrading" / "ZoneTradingFast.ex5"


def beating(data_path: str | Path | None) -> int:
    """The version of an EA that beat recently and can trade (Algo Trading on), or 0."""

    if not data_path:
        return 0
    beat = folder(data_path) / "heartbeat.txt"
    try:
        if time.time() - beat.stat().st_mtime > STALE:
            return 0
        text = beat.read_text("ascii", "replace")
    except OSError:
        return 0
    fields = dict(line.split("=", 1) for line in text.splitlines() if "=" in line)
    if fields.get("trade", "1") == "0":
        return 0
    try:
        return int(fields.get("version", "0"))
    except ValueError:
        return 0


def alive(data_path: str | Path | None, version: int = 1) -> bool:
    """Whether a running EA of at least this version can trade."""

    return beating(data_path) >= version


def deploy(install_path: str | Path, data_path: str | Path) -> None:
    """Copies the EA source into the terminal and compiles it when it changed."""

    from zonetrading_core.mt5.indicators.bridge import compile_script

    target = Path(data_path) / "MQL5" / "Experts" / "ZoneTrading"
    target.mkdir(parents=True, exist_ok=True)
    src = source_path()
    source = target / src.name
    wanted = src.read_bytes()
    current = source.read_bytes() if source.exists() else b""
    if current == wanted and source.with_suffix(".ex5").exists():
        return
    source.write_bytes(wanted)
    source.with_suffix(".ex5").unlink(missing_ok=True)
    metaeditor = Path(install_path) / "MetaEditor64.exe"
    if not metaeditor.exists():
        raise OSError("MetaEditor64.exe is missing from the terminal folder.")
    compile_script(metaeditor, source)
    for name in ("cmd", "out"):
        (folder(data_path) / name).mkdir(parents=True, exist_ok=True)


def _name() -> str:
    global _counter
    with _counter_lock:
        _counter += 1
        return f"{time.time_ns():020d}-{os.getpid()}-{_counter:06d}"


def submit(data_path: str | Path, lines: list[str]) -> str | None:
    """Hands a command to the EA; its name, or None when it could not be written."""

    root = folder(data_path)
    name = _name()
    try:
        (root / "cmd").mkdir(parents=True, exist_ok=True)
        (root / "out").mkdir(parents=True, exist_ok=True)
        temp = root / "cmd" / f"{name}.tmp"
        temp.write_text(
            "".join(f"{line}\n" for line in lines[:MOST]), encoding="ascii", errors="replace"
        )
        os.replace(temp, root / "cmd" / f"{name}.txt")
    except OSError:
        logger.exception("Fast trade: could not write the command")
        return None
    return name


LATE = "late"


def collect(data_path: str | Path, name: str, wait: float = ANSWER_WAIT) -> list[str] | str | None:
    """The answer lines of a command; None when the EA never took it (withdrawn, so it
    never runs late), or ``LATE`` when it took it but gave no answer in time."""

    root = folder(data_path)
    answer = root / "out" / f"{name}.txt"
    deadline = time.monotonic() + wait
    pause = 0.002
    while time.monotonic() < deadline:
        try:
            text = answer.read_text("ascii", "replace")
        except OSError:
            time.sleep(pause)
            pause = min(pause * 1.5, 0.01)
            continue
        answer.unlink(missing_ok=True)
        return text.splitlines()
    try:
        (root / "cmd" / f"{name}.txt").unlink()
        return None
    except FileNotFoundError:
        return LATE


def run(
    data_path: str | Path, items: list[tuple[str, int]], wait: float = ANSWER_WAIT
) -> dict[int, int] | None:
    """Sends ``("close" | "cancel", ticket)`` items as one batch.

    Returns each ticket's MT5 retcode (0 = no answer in time), or None when the batch
    could not be handed to the EA at all, so the caller can fall back.
    """

    if not items:
        return {}
    name = submit(data_path, [f"{kind}={int(ticket)}" for kind, ticket in items])
    if name is None:
        return None
    lines = collect(data_path, name, wait)
    if lines is None:
        return None
    if lines == LATE:
        return {int(ticket): 0 for _, ticket in items}
    codes: dict[int, int] = {}
    for line in lines:
        ticket, _, code = line.partition("=")
        try:
            codes[int(ticket)] = int(code)
        except ValueError:
            continue
    return codes


def request_line(request: dict) -> str:
    """One MT5 request, as the EA reads it."""

    parts = ["send"]
    for key, value in request.items():
        if value is None:
            continue
        if isinstance(value, float):
            text = repr(value)
        else:
            text = str(value)
        parts.append(f"{key}={text.replace('|', ' ').replace(chr(10), ' ')}")
    return "|".join(parts)


class Result:
    """An MT5 OrderSendResult as the EA reported it."""

    def __init__(self, line: str):
        head, *fields = line.split("|")
        self.retcode = int(head.partition("=")[2] or 0)
        values = dict(field.split("=", 1) for field in fields if "=" in field)
        self.order = int(values.get("order") or 0)
        self.deal = int(values.get("deal") or 0)
        self.volume = float(values.get("volume") or 0)
        self.price = float(values.get("price") or 0)
        self.comment = values.get("comment", "")


def parse_results(lines: list[str]) -> list[Result]:
    return [Result(line) for line in lines if line.startswith("#")]
