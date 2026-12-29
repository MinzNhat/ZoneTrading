"""The launcher's operations plus what only the admin app offers: the host's own domain
and the apps made for this host."""

from __future__ import annotations

import functools
import re
import subprocess
import time
from pathlib import Path
from typing import Any

from zonetrading_core.desktop import app_packages
from zonetrading_core.desktop.host_api import HostApi, Job, _flag, _text, human_size, message
from zonetrading_core.desktop.host_rpc import RpcError

ROUTE = re.compile(r"^\s*0\.0\.0\.0\s+0\.0\.0\.0\s+([\d.]+)\s+([\d.]+)\s+(\d+)", re.M)
LAN_SECONDS = 15


def routed_address(table: str) -> str:
    """The address on the best way out through a router. A VPN has no router there."""

    routes = [(int(metric), own) for _router, own, metric in ROUTE.findall(table)]
    return min(routes)[1] if routes else ""


@functools.lru_cache(maxsize=1)
def _lan_address(_moment: int) -> str:
    try:
        done = subprocess.run(
            ["route", "print", "-4", "0.0.0.0"],  # noqa: S607, S104
            capture_output=True,
            text=True,
            errors="replace",
            timeout=5,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
    except (OSError, subprocess.SubprocessError):
        return ""
    return routed_address(done.stdout)


def lan_address() -> str:
    """This PC's address in its own network, for phones and PCs beside it."""

    return _lan_address(int(time.monotonic() / LAN_SECONDS))


class AdminApi(HostApi):
    def __init__(self, window: Any, domain: Any, member: Any = None) -> None:
        super().__init__(window)
        self.domain = domain
        self.member = member

    def rpc_i18n(self, params) -> dict[str, Any]:
        return super().rpc_i18n(params)

    def rpc_snapshot(self, params) -> dict[str, Any]:
        return {**super().rpc_snapshot(params), "publicUrl": self.domain.current()}

    def rpc_settings(self, params) -> dict[str, Any]:
        # Starting with Windows is the admin app's own matter, not this process's.
        return {**super().rpc_settings(params), "autostartSupported": False}

    def rpc_settings_save(self, params) -> dict[str, Any]:
        from zonetrading_core.desktop import app_settings

        # Never touch the entry another installed launcher made for itself.
        params = {**params, "autostart": app_settings.autostart_enabled()}
        return super().rpc_settings_save(params)

    def rpc_restart_app(self, _params) -> bool:
        self.window.restart_service()
        return True

    # -- the host's own domain -------------------------------------------------
    def rpc_domain(self, _params) -> dict[str, Any]:
        return self.domain.to_json()

    def rpc_domain_save(self, params) -> dict[str, Any]:
        self.domain.save(
            _text(params, "mode"),
            _text(params, "address"),
            str(params.get("token") or ""),
            _flag(params, "autoStart"),
        )
        return self.domain.to_json()

    def rpc_domain_start(self, _params) -> bool:
        self.domain.start()
        return True

    def rpc_domain_stop(self, _params) -> bool:
        self.domain.stop()
        return True

    # -- a user's own PC -------------------------------------------------------
    def rpc_member(self, _params) -> dict[str, Any] | None:
        return self.member.to_json() if self.member else None

    def _joining(self, action: Any) -> dict[str, Any]:
        def work(job: Job):
            job.report("member.signing_in")
            action()
            return message("member.signed_in")

        return self.jobs.start(work)

    def rpc_member_sign_in(self, params) -> dict[str, Any]:
        server, email = _text(params, "server"), _text(params, "email")
        password = str(params.get("password") or "")
        return self._joining(lambda: self.member.sign_in(server, email, password))

    def rpc_member_code(self, params) -> dict[str, Any]:
        code = _text(params, "code")
        return self._joining(lambda: self.member.use_code(code))

    def rpc_member_sign_out(self, _params) -> bool:
        self.member.sign_out()
        return True

    def rpc_member_share(self, params) -> bool:
        self.member.share(_text(params, "id"), _flag(params, "on"))
        return True

    def rpc_member_source_autostart(self, params) -> bool:
        self.member.set_source_autostart(_text(params, "id"), _flag(params, "autoStart"))
        return True

    # -- apps for this host ----------------------------------------------------
    def _app_address(self, place: str = "public") -> str:
        """The address written into an app: for everyone, this network, or this PC."""

        controller = self.context.controller
        if place == "here":
            return controller.url
        if place == "lan":
            address = lan_address()
            return f"http://{address}:{controller.port}" if address else ""
        return self.domain.current() or self.domain.address

    def rpc_lan_enable(self, _params) -> bool:
        self.settings.update({"host": "0.0.0.0"})  # noqa: S104
        return self.rpc_restart_server({})

    def rpc_apps(self, _params) -> dict[str, Any]:
        return {
            "address": self._app_address(),
            "local": self.context.controller.url,
            "lan": self._app_address("lan"),
            "lanOn": self.context.controller.host == "0.0.0.0",  # noqa: S104
            "apps": {
                name: (
                    human_size(source.stat().st_size)
                    if (source := app_packages.template(name))
                    else None
                )
                for name in app_packages.NAMES
            },
            "folder": str(self.data_dir / "apps"),
        }

    def rpc_app_make(self, params) -> dict[str, Any]:
        platform = _text(params, "platform")
        place = _text(params, "place", "public")
        address = self._app_address(place)
        if not address:
            lan = place == "lan"
            raise RpcError("admin.apps.no_lan" if lan else "admin.apps.no_address")
        folder = Path(self.data_dir) / "apps"
        wanted = ["windows", "android"] if platform == "all" else [platform]
        android_host = address
        if "android" in wanted and app_packages.template("android") is not None:
            candidates = [address, self._app_address()]
            if self.context.controller.host == "0.0.0.0":  # noqa: S104
                candidates.append(self._app_address("lan"))
            for candidate in candidates:
                try:
                    android_host = app_packages.android_address(candidate)
                    break
                except app_packages.PackageError:
                    continue
            else:
                raise RpcError("admin.apps.android_address")

        def work(job: Job):
            job.report("admin.apps.making")
            made = []
            for name in wanted:
                try:
                    content = app_packages.make(
                        name, android_host if name == "android" else address
                    )
                except app_packages.PackageError as error:
                    if platform == "all" and app_packages.template(name) is None:
                        continue
                    raise RpcError("admin.apps.missing") from error
                folder.mkdir(parents=True, exist_ok=True)
                path = folder / app_packages.NAMES[name]
                path.write_bytes(content)
                made.append(str(path))
            if not made:
                raise RpcError("admin.apps.missing")
            return message("admin.apps.done", path="  ·  ".join(made))

        return self.jobs.start(work)

    def rpc_open_folder(self, params) -> bool:
        if _text(params, "kind") == "apps":
            from zonetrading_core.desktop.desktop_actions import open_folder

            open_folder(Path(self.data_dir) / "apps")
            return True
        return super().rpc_open_folder(params)
