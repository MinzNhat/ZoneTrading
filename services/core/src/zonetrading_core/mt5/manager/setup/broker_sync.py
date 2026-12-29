"""Best-effort MT5 broker server discovery and boot-popup handling on Windows.

A fresh MetaQuotes generic MT5 installation:
1. Opens a modal *Open an Account* wizard because its encrypted
   ``Config/servers.dat`` has no third-party broker IP records yet.
2. Often pops up *Welcome to LiveUpdate* during first launch.

While either modal dialog is open, ``MetaTrader5.initialize()`` can stall until
IPC timeout. This module uses properly typed 64-bit Win32 messages (no remote
process memory injection) against the exact MT5 process(es) running ``path`` to:
- dismiss *Welcome to LiveUpdate* ("Later" / ``WM_CLOSE``);
- type the broker query (resolved from ``server`` via ``brokers.json``, compact
  form first such as ``ICMarkets``) into *Open an Account*'s search Edit using
  synchronous ``WM_CHAR``, trigger *Find your company*, wait until MT5 finishes
  searching (button re-enables) and populates the company list (which persists
  all matching brokers' servers directly into ``Config/servers.dat``), then
  close the wizard cleanly.

Passwords are never touched, logged or written to disk.
"""

from __future__ import annotations

import ctypes
import logging
import os
import re
import subprocess
import threading
import time
from collections.abc import Callable
from ctypes import wintypes
from pathlib import Path
from typing import Any

from zonetrading_core.mt5.manager.setup import brokers
from zonetrading_core.mt5.manager.win import algo_trading, terminal_windows

logger = logging.getLogger("zonetrading_core")

WM_CLOSE = 0x0010
WM_SETTEXT = 0x000C
WM_KEYDOWN = 0x0100
WM_KEYUP = 0x0101
WM_CHAR = 0x0102
WM_COMMAND = 0x0111
BM_CLICK = 0x00F5
VK_RETURN = 0x0D
IDCANCEL = 2

LVM_GETITEMCOUNT = 0x1004
MF_BYPOSITION = 0x00000400

# Standard MT5 Open an Account wizard control IDs (fallback to class/label match).
ID_SEARCH_EDIT = 10814
ID_FIND_BUTTON = 10815
ID_COMPANY_LIST = 10729

WNDENUMPROC = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

_DRIVE_LOCK = threading.Lock()
_BUNDLED_CATALOG: brokers.BrokerCatalog | None = None


def _bundled_catalog() -> brokers.BrokerCatalog:
    global _BUNDLED_CATALOG
    if _BUNDLED_CATALOG is None:
        _BUNDLED_CATALOG = brokers.BrokerCatalog.build(brokers.load_bundled())
    return _BUNDLED_CATALOG


def _user32() -> Any:
    api = ctypes.WinDLL("user32", use_last_error=True)
    api.EnumWindows.argtypes = [WNDENUMPROC, wintypes.LPARAM]
    api.EnumWindows.restype = wintypes.BOOL
    api.EnumChildWindows.argtypes = [wintypes.HWND, WNDENUMPROC, wintypes.LPARAM]
    api.EnumChildWindows.restype = wintypes.BOOL
    api.IsWindowVisible.argtypes = [wintypes.HWND]
    api.IsWindowVisible.restype = wintypes.BOOL
    api.IsWindowEnabled.argtypes = [wintypes.HWND]
    api.IsWindowEnabled.restype = wintypes.BOOL
    api.GetDlgCtrlID.argtypes = [wintypes.HWND]
    api.GetDlgCtrlID.restype = ctypes.c_int
    api.GetParent.argtypes = [wintypes.HWND]
    api.GetParent.restype = wintypes.HWND
    api.GetWindowThreadProcessId.argtypes = [
        wintypes.HWND,
        ctypes.POINTER(wintypes.DWORD),
    ]
    api.GetWindowThreadProcessId.restype = wintypes.DWORD
    api.GetWindowTextLengthW.argtypes = [wintypes.HWND]
    api.GetWindowTextLengthW.restype = ctypes.c_int
    api.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
    api.GetWindowTextW.restype = ctypes.c_int
    api.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
    api.GetClassNameW.restype = ctypes.c_int
    api.PostMessageW.argtypes = [
        wintypes.HWND,
        wintypes.UINT,
        wintypes.WPARAM,
        wintypes.LPARAM,
    ]
    api.PostMessageW.restype = wintypes.BOOL
    api.SendMessageW.argtypes = [
        wintypes.HWND,
        wintypes.UINT,
        wintypes.WPARAM,
        wintypes.LPARAM,
    ]
    api.SendMessageW.restype = ctypes.c_ssize_t
    api.GetMenu.argtypes = [wintypes.HWND]
    api.GetMenu.restype = wintypes.HMENU
    api.GetSubMenu.argtypes = [wintypes.HMENU, ctypes.c_int]
    api.GetSubMenu.restype = wintypes.HMENU
    api.GetMenuItemCount.argtypes = [wintypes.HMENU]
    api.GetMenuItemCount.restype = ctypes.c_int
    api.GetMenuStringW.argtypes = [
        wintypes.HMENU,
        wintypes.UINT,
        wintypes.LPWSTR,
        ctypes.c_int,
        wintypes.UINT,
    ]
    api.GetMenuStringW.restype = ctypes.c_int
    api.GetMenuItemID.argtypes = [wintypes.HMENU, ctypes.c_int]
    api.GetMenuItemID.restype = wintypes.UINT
    return api


def search_queries(server: str, broker: str = "") -> list[str]:
    """Candidate company search queries for MT5's 'Find your company' box.

    MT5 searches by broker/company name (often matching best without spaces,
    e.g. ``ICMarkets`` rather than ``ICMarketsSC-Demo``). Resolve the broker
    from ``brokers.json`` first, then fall back to prefixes of ``server``.
    """
    clean = (server or "").strip()
    broker_clean = (broker or "").strip()
    if not clean and not broker_clean:
        return []

    candidates: list[str] = []
    seen: set[str] = set()

    def add(value: str) -> None:
        text = value.strip()
        if not text:
            return
        key = text.lower()
        if key not in seen:
            seen.add(key)
            candidates.append(text)

    if broker_clean:
        add(re.sub(r"\s+", "", broker_clean))
        add(broker_clean)

    if clean:
        matched = _bundled_catalog().broker_for_server(clean)
        if matched is not None:
            add(re.sub(r"\s+", "", matched.name))
            add(matched.name)
        head = clean.split("-", 1)[0].strip()
        add(head)
        # Split CamelCase like "ICMarketsSC" -> "IC Markets SC"
        spaced = re.sub(r"([a-z])([A-Z])", r"\1 \2", head)
        spaced = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1 \2", spaced).strip()
        add(spaced)
        add(clean)

    return candidates


def _window_text(user32: Any, hwnd: int) -> str:
    length = int(user32.GetWindowTextLengthW(hwnd))
    if length <= 0:
        return ""
    buf = ctypes.create_unicode_buffer(length + 1)
    user32.GetWindowTextW(hwnd, buf, length + 1)
    return buf.value


def _class_name(user32: Any, hwnd: int) -> str:
    buf = ctypes.create_unicode_buffer(128)
    user32.GetClassNameW(hwnd, buf, 128)
    return buf.value


def _enum_children(user32: Any, parent: int) -> list[int]:
    found: list[int] = []

    @WNDENUMPROC
    def visit(hwnd: int, _lparam: int) -> bool:
        found.append(int(hwnd))
        return True

    user32.EnumChildWindows(parent, visit, 0)
    return found


def _pid_windows(user32: Any, pids: set[int]) -> list[tuple[int, str]]:
    found: list[tuple[int, str]] = []

    @WNDENUMPROC
    def visit(hwnd: int, _lparam: int) -> bool:
        if not user32.IsWindowVisible(hwnd):
            return True
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if int(pid.value) in pids:
            title = _window_text(user32, hwnd)
            if title:
                found.append((int(hwnd), title))
        return True

    user32.EnumWindows(visit, 0)
    return found


def _click_button(user32: Any, button_hwnd: int) -> None:
    ctrl_id = int(user32.GetDlgCtrlID(button_hwnd))
    parent = int(user32.GetParent(button_hwnd))
    if parent and ctrl_id > 0:
        user32.PostMessageW(parent, WM_COMMAND, ctrl_id, button_hwnd)
    else:
        user32.PostMessageW(button_hwnd, BM_CLICK, 0, 0)


def _dismiss_live_update(user32: Any, pids: set[int]) -> bool:
    dismissed = False
    for hwnd, title in _pid_windows(user32, pids):
        if "liveupdate" not in title.lower():
            continue
        clicked = False
        for child in _enum_children(user32, hwnd):
            if _class_name(user32, child).lower() == "button":
                label = _window_text(user32, child).replace("&", "").strip().lower()
                if label in ("later", "cancel", "no", "sau", "hủy"):
                    _click_button(user32, child)
                    clicked = True
                    break
        if not clicked:
            user32.PostMessageW(hwnd, WM_CLOSE, 0, 0)
        logger.info("Dismissed MT5 LiveUpdate dialog (clicked_later=%s)", clicked)
        dismissed = True
    return dismissed


def _find_open_account_dialog(user32: Any, pids: set[int]) -> int | None:
    for hwnd, title in _pid_windows(user32, pids):
        lower = title.lower()
        if "open an account" in lower or "mở tài khoản" in lower:
            return hwnd
    return None


def _open_account_via_menu(user32: Any, main_hwnd: int) -> bool:
    menu = user32.GetMenu(main_hwnd)
    if not menu:
        return False
    file_menu = user32.GetSubMenu(menu, 0)
    if not file_menu:
        return False
    count = int(user32.GetMenuItemCount(file_menu))
    buf = ctypes.create_unicode_buffer(256)
    for index in range(max(0, count)):
        user32.GetMenuStringW(file_menu, index, buf, 256, MF_BYPOSITION)
        text = buf.value.replace("&", "").split("\t", 1)[0].strip().lower()
        if "open an account" in text or "mở tài khoản" in text:
            cmd_id = int(user32.GetMenuItemID(file_menu, index))
            if cmd_id and cmd_id != 0xFFFFFFFF:
                user32.PostMessageW(main_hwnd, WM_COMMAND, cmd_id, 0)
                return True
    return False


def _locate_page1_controls(user32: Any, dialog: int) -> tuple[int | None, int | None, int | None]:
    """Return (edit_hwnd, find_btn, listview_hwnd) inside Open an Account."""
    edit_hwnd = None
    find_btn = None
    listview_hwnd = None
    for child in _enum_children(user32, dialog):
        ctrl_id = int(user32.GetDlgCtrlID(child))
        cls = _class_name(user32, child).lower()
        if ctrl_id == ID_SEARCH_EDIT or (cls == "edit" and edit_hwnd is None):
            edit_hwnd = child
        elif ctrl_id == ID_COMPANY_LIST or (cls == "syslistview32" and listview_hwnd is None):
            listview_hwnd = child
        elif ctrl_id == ID_FIND_BUTTON:
            find_btn = child
        elif cls == "button" and find_btn is None:
            label = _window_text(user32, child).replace("&", "").strip().lower()
            if "find" in label or "tìm" in label:
                find_btn = child
    return edit_hwnd, find_btn, listview_hwnd


def _type_query(user32: Any, edit_hwnd: int, text: str) -> None:
    """Clear the search Edit and type ``text`` synchronously via WM_CHAR.

    MT5's placeholder Edit ignores WM_SETTEXT for search state, while async
    PostMessageW(WM_CHAR) can drop characters. Synchronous SendMessageW clears
    and types every character reliably without stealing window focus.
    """
    empty = ctypes.create_unicode_buffer("")
    user32.SendMessageW(edit_hwnd, WM_SETTEXT, 0, ctypes.addressof(empty))
    for ch in text:
        user32.SendMessageW(edit_hwnd, WM_CHAR, ord(ch), 0)


def _close_dialog(user32: Any, dialog: int) -> None:
    user32.PostMessageW(dialog, WM_COMMAND, IDCANCEL, 0)
    user32.PostMessageW(dialog, WM_CLOSE, 0, 0)


def _drive_open_account(
    user32: Any,
    pids: set[int],
    dialog: int,
    server: str,
    *,
    broker: str = "",
    search_timeout: float = 45.0,
    sleep: Callable[[float], None] = time.sleep,
) -> bool:
    with _DRIVE_LOCK:
        edit_hwnd, find_btn, listview_hwnd = _locate_page1_controls(user32, dialog)
        if not edit_hwnd or not listview_hwnd:
            _close_dialog(user32, dialog)
            return False

        queries = search_queries(server, broker=broker)
        found_company = False

        for query in queries:
            before = int(user32.SendMessageW(listview_hwnd, LVM_GETITEMCOUNT, 0, 0))
            _type_query(user32, edit_hwnd, query)
            sleep(0.15)
            if find_btn:
                _click_button(user32, find_btn)
            else:
                user32.PostMessageW(edit_hwnd, WM_KEYDOWN, VK_RETURN, 0)
                user32.PostMessageW(edit_hwnd, WM_KEYUP, VK_RETURN, 0)

            # Wait for search to start (Find button disables) and finish
            # (Find button re-enables) while dismissing any LiveUpdate popup.
            started_at = time.monotonic()
            saw_disabled = False
            after = before
            while time.monotonic() - started_at < search_timeout:
                sleep(0.4)
                _dismiss_live_update(user32, pids)
                find_enabled = bool(user32.IsWindowEnabled(find_btn)) if find_btn else True
                if not find_enabled:
                    saw_disabled = True
                    continue
                after = int(user32.SendMessageW(listview_hwnd, LVM_GETITEMCOUNT, 0, 0))
                if after > before or saw_disabled or (time.monotonic() - started_at) >= 3.0:
                    break

            if after > before or after >= 2:
                found_company = True
                logger.info(
                    "MT5 broker discovery query=%r succeeded (companies %d -> %d)",
                    query,
                    before,
                    after,
                )
                break

        _close_dialog(user32, dialog)
        sleep(0.4)
        logger.info(
            "MT5 broker discovery for server=%s: found_company=%s",
            server,
            found_company,
        )
        return found_company


def is_terminal_running(path: str) -> bool:
    if os.name != "nt":
        return False
    return bool(terminal_windows.exact_pids(path))


def server_known_locally(path: str, server: str) -> bool:
    """True when this terminal folder already has a ``Bases/<server>`` directory."""
    clean = (server or "").strip()
    if not path or not clean:
        return True
    folder = Path(path).parent
    bases = folder / "Bases"
    try:
        for entry in os.scandir(bases):
            if entry.is_dir() and entry.name.lower() == clean.lower():
                return True
    except OSError:
        pass
    last = brokers.common_ini_server(folder)
    return bool(last and last.lower() == clean.lower())


def prepare_terminal_for_login(
    path: str,
    server: str,
    *,
    portable: bool = False,
    broker: str = "",
    boot_timeout: float = 20.0,
    search_timeout: float = 45.0,
    sleep: Callable[[float], None] = time.sleep,
) -> bool:
    """Boot a fresh terminal (outside MetaTrader5.initialize's GIL lock), dismiss
    LiveUpdate, and run *Find your company* so ``servers.dat`` knows ``server``.
    """
    if os.name != "nt" or not path or not search_queries(server, broker=broker):
        return False
    exe = Path(path)
    try:
        if exe.suffix.lower() != ".exe" or not exe.is_file() or exe.stat().st_size < 1024:
            return False
    except OSError:
        return False

    launched = False
    if not is_terminal_running(path):
        args = [path, "/portable"] if portable else [path]
        try:
            subprocess.Popen(  # noqa: S603  local terminal64.exe launch
                args, cwd=str(Path(path).parent)
            )
            launched = True
        except OSError as error:
            logger.warning("Failed to launch MT5 for broker discovery: %s", error)
            return False

    user32 = _user32()
    deadline = time.monotonic() + boot_timeout
    dialog = None
    saw_main = False
    while time.monotonic() < deadline:
        pids = terminal_windows.exact_pids(path)
        if pids:
            _dismiss_live_update(user32, pids)
            dialog = _find_open_account_dialog(user32, pids)
            if dialog is not None:
                break
            if _pid_windows(user32, pids):
                saw_main = True
                # Give Open an Account a moment to pop up after the main window.
                sleep(1.5)
                _dismiss_live_update(user32, pids)
                dialog = _find_open_account_dialog(user32, pids)
                break
        sleep(0.5)

    found = False
    if dialog is not None:
        pids = terminal_windows.exact_pids(path)
        found = _drive_open_account(
            user32,
            pids,
            dialog,
            server,
            broker=broker,
            search_timeout=search_timeout,
            sleep=sleep,
        )
    elif saw_main:
        found = ensure_broker_known(
            path, server, broker=broker, search_timeout=search_timeout, sleep=sleep
        )

    if launched and found:
        # Close our bootstrap terminal gracefully so MT5 flushes servers.dat
        # and MetaTrader5.initialize() can launch it cleanly with login params.
        pids = terminal_windows.exact_pids(path)
        for hwnd, _title in _pid_windows(user32, pids):
            user32.PostMessageW(hwnd, WM_CLOSE, 0, 0)
        close_deadline = time.monotonic() + 8.0
        while time.monotonic() < close_deadline:
            if not terminal_windows.exact_pids(path):
                break
            sleep(0.25)

    return found


def start_boot_watcher(path: str, server: str | None = None, broker: str = "") -> threading.Event:
    """Watch a booting MT5 terminal: dismiss LiveUpdate and complete Open an Account."""
    stop = threading.Event()
    if os.name != "nt" or not path:
        return stop

    def watch() -> None:
        user32 = _user32()
        drove_account = False
        while not stop.wait(1.0):
            try:
                pids = terminal_windows.exact_pids(path)
                if not pids:
                    continue
                _dismiss_live_update(user32, pids)
                if server and not drove_account:
                    dialog = _find_open_account_dialog(user32, pids)
                    if dialog is not None:
                        drove_account = True
                        _drive_open_account(user32, pids, dialog, server, broker=broker)
            except Exception as error:
                logger.debug("MT5 boot watcher step skipped: %s", error)

    threading.Thread(target=watch, name="mt5-boot-watch", daemon=True).start()
    return stop


def ensure_broker_known(
    path: str,
    server: str,
    *,
    broker: str = "",
    search_timeout: float = 45.0,
    sleep: Callable[[float], None] = time.sleep,
) -> bool:
    """Trigger MT5's 'Find your company' once so MT5 downloads the broker's servers."""
    if os.name != "nt":
        return False
    if not search_queries(server, broker=broker):
        return False
    pids = terminal_windows.exact_pids(path)
    if not pids:
        return False

    user32 = _user32()
    _dismiss_live_update(user32, pids)

    dialog = _find_open_account_dialog(user32, pids)
    if dialog is None:
        try:
            main_hwnd, _ = algo_trading.main_window(path)
        except algo_trading.AlgoTradingError:
            return False
        if not _open_account_via_menu(user32, main_hwnd):
            return False
        for _ in range(16):
            sleep(0.25)
            _dismiss_live_update(user32, pids)
            dialog = _find_open_account_dialog(user32, pids)
            if dialog is not None:
                break
    if dialog is None:
        return False

    return _drive_open_account(
        user32,
        pids,
        dialog,
        server,
        broker=broker,
        search_timeout=search_timeout,
        sleep=sleep,
    )
