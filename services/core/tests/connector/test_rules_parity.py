"""Parity test ensuring core and connector share identical relay rules."""

from __future__ import annotations

import unittest
from pathlib import Path


class RulesParityTests(unittest.TestCase):
    def test_core_and_connector_rules_are_identical(self) -> None:
        repo_root = Path(__file__).resolve().parents[4]
        core_rules = (
            repo_root / "services" / "core" / "src" / "zonetrading_core" / "connector" / "rules.py"
        )
        connector_rules = (
            repo_root / "services" / "connector" / "src" / "zonetrading_connector" / "rules.py"
        )
        self.assertTrue(core_rules.is_file(), f"Missing {core_rules}")
        self.assertTrue(connector_rules.is_file(), f"Missing {connector_rules}")
        self.assertEqual(
            core_rules.read_bytes(),
            connector_rules.read_bytes(),
            "zonetrading_core and zonetrading_connector rules.py must stay identical",
        )


if __name__ == "__main__":
    unittest.main()
