"""Unit tests for managed_market handle selection and principal gating."""

from __future__ import annotations

import os
import unittest
from unittest.mock import MagicMock, patch

from fastapi import HTTPException

from zonetrading_core.accounts import user_access
from zonetrading_core.accounts.access_control import Principal
from zonetrading_core.market import managed_market
from zonetrading_core.mt5 import instances as mt5_instances
from zonetrading_core.mt5.connection import DEFAULT_ENABLED_ENV, DESKTOP_ENV


def _handle(iid: str, *, role: str = "data", connected: bool = True, default_data: bool = False):
    h = MagicMock()
    h.id = iid
    h.descriptor.return_value = {
        "id": iid,
        "role": role,
        "connected": connected,
        "defaultData": default_data,
        "account": {"login": 1, "server": "Demo"},
    }
    return h


class ManagedMarketTests(unittest.TestCase):
    def tearDown(self) -> None:
        for iid in ("d1", "d2", "t1"):
            mt5_instances.unregister_handle(iid)

    def test_selected_handle_prefers_single_default_data_or_single_connected_data(self) -> None:
        d1 = _handle("d1", role="data", connected=True, default_data=False)
        d2 = _handle("d2", role="both", connected=True, default_data=True)
        t1 = _handle("t1", role="trade", connected=True, default_data=False)
        mt5_instances.register_handle(d1)
        mt5_instances.register_handle(t1)
        with patch.dict(os.environ, {DESKTOP_ENV: "1", DEFAULT_ENABLED_ENV: "false"}):
            self.assertIs(managed_market.selected_handle(), d1)
            mt5_instances.register_handle(d2)
            self.assertIs(managed_market.selected_handle(), d2)

    def test_market_read_blocks_member_without_host_data(self) -> None:
        user_access.create_user("owner@example.com", "owner-pass-123")
        member = user_access.create_user("member@example.com", "member-pass-123", host_data=False)
        principal = Principal(member)

        @managed_market.market_read
        def sample() -> str:
            return "ok"

        tok = managed_market.principal_context.set(principal)
        try:
            with self.assertRaises(HTTPException) as error:
                sample()
            self.assertEqual(error.exception.status_code, 403)
        finally:
            managed_market.principal_context.reset(tok)


if __name__ == "__main__":
    unittest.main()
