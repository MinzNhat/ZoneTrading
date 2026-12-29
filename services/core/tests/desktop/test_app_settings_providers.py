"""Self-hosted OSS Core and Connector enable VN Stocks and US Stocks by default."""

from __future__ import annotations

import unittest

from zonetrading_core.desktop import app_settings


class ProviderTests(unittest.TestCase):
    def test_host_admin_enables_vn_and_us_stocks_by_default(self) -> None:
        self.assertEqual(app_settings.KNOWN_PROVIDERS, ("vn-stock", "us-stock"))
        self.assertEqual(app_settings.enabled_providers({}), ["vn-stock", "us-stock"])

    def test_upgrade_from_v4_enables_vn_and_us_stocks(self) -> None:
        config = {
            app_settings.PROVIDERS_KEY: [],
            app_settings.PROVIDERS_VERSION_KEY: 4,
        }
        self.assertEqual(app_settings.enabled_providers(config), ["vn-stock", "us-stock"])

    def test_host_and_member_connector_enable_vn_and_us_stocks_locally(self) -> None:
        host_env: dict[str, str] = {}
        app_settings.apply_startup_environment({}, None, environ=host_env)
        self.assertEqual(host_env["ZONETRADING_MARKET_PROVIDERS"], "mt5,vn-stock,us-stock")

        member_env: dict[str, str] = {"ZONETRADING_MEMBER": "1"}
        app_settings.apply_startup_environment({}, None, environ=member_env)
        self.assertEqual(member_env["ZONETRADING_MARKET_PROVIDERS"], "mt5,vn-stock,us-stock")


if __name__ == "__main__":
    unittest.main()
