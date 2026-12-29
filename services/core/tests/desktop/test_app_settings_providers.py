"""Host Admin no longer shares public data feeds; Connector (member mode) owns VN Stocks."""

from __future__ import annotations

import unittest

from zonetrading_core.desktop import app_settings


class ProviderTests(unittest.TestCase):
    def test_host_admin_has_no_shared_public_providers(self) -> None:
        self.assertEqual(app_settings.KNOWN_PROVIDERS, ())

    def test_old_saved_public_provider_choices_are_dropped_on_host(self) -> None:
        config = {
            app_settings.PROVIDERS_KEY: ["binance", "binance-futures", "vn-stock"],
            app_settings.PROVIDERS_VERSION_KEY: app_settings.PROVIDERS_VERSION,
        }
        self.assertEqual(app_settings.enabled_providers(config), [])
        self.assertEqual(app_settings.enabled_providers({}), [])

    def test_member_connector_enables_vn_stock_locally(self) -> None:
        host_env: dict[str, str] = {}
        app_settings.apply_startup_environment({}, None, environ=host_env)
        self.assertEqual(host_env["ZONETRADING_MARKET_PROVIDERS"], "mt5")

        member_env: dict[str, str] = {"ZONETRADING_MEMBER": "1"}
        app_settings.apply_startup_environment({}, None, environ=member_env)
        self.assertEqual(member_env["ZONETRADING_MARKET_PROVIDERS"], "mt5,vn-stock")


if __name__ == "__main__":
    unittest.main()
