"""Tests for personal-hosting HostPolicy enforcement (ADR 0002)."""

import os
import tempfile
import unittest

from fastapi import FastAPI
from fastapi.testclient import TestClient

from zonetrading_core.accounts.access_control import install_access_control
from zonetrading_core.accounts.host_policy import MAX_MEMBERS
from zonetrading_core.accounts.user_access import UserAdminError, create_user
from zonetrading_core.accounts.user_sync import router as auth_router


class HostPolicyEnforcementTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.previous = os.environ.get("OPENCHARTS_USERS_DB")
        os.environ["OPENCHARTS_USERS_DB"] = os.path.join(self.temp.name, "users.sqlite3")
        app = FastAPI()
        app.include_router(auth_router)
        install_access_control(app)
        self.client = TestClient(app)

    def tearDown(self):
        if self.previous is None:
            os.environ.pop("OPENCHARTS_USERS_DB", None)
        else:
            os.environ["OPENCHARTS_USERS_DB"] = self.previous
        self.temp.cleanup()

    def test_public_registration_route_is_removed_and_config_reports_disabled(self):
        config = self.client.get("/api/auth/config")
        self.assertEqual(config.status_code, 200)
        self.assertFalse(config.json()["registrationEnabled"])
        self.assertEqual(config.json()["registration"], "disabled")

        resp = self.client.post(
            "/api/auth/register",
            json={"email": "new@example.com", "password": "a-strong-password"},
        )
        self.assertIn(resp.status_code, (404, 405))

    def test_owner_and_up_to_max_members_admitted_sixth_refused_and_stranger_401(self):
        pw = "personal-host-pass"
        create_user("owner@example.com", pw)
        for idx in range(MAX_MEMBERS):
            create_user(f"member{idx}@example.com", pw)

        with self.assertRaises(UserAdminError) as error:
            create_user("sixth@example.com", pw)
        self.assertEqual(error.exception.code, "member_limit")

        stranger = self.client.post(
            "/api/auth/login",
            json={"email": "stranger@example.com", "password": pw},
        )
        # Same answer as a wrong password: nobody learns which addresses have accounts.
        self.assertEqual(stranger.status_code, 401)

        owner = self.client.post(
            "/api/auth/login",
            json={"email": "owner@example.com", "password": pw},
        )
        self.assertEqual(owner.status_code, 200)
        self.assertEqual(owner.json()["user"]["email"], "owner@example.com")

        member = self.client.post(
            "/api/auth/login",
            json={"email": "member0@example.com", "password": pw},
        )
        self.assertEqual(member.status_code, 200)
        self.assertEqual(member.json()["user"]["email"], "member0@example.com")


if __name__ == "__main__":
    unittest.main()
