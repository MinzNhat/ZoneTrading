"""Tests for revisioned per-account paper book sync (`/api/profile/paper`)."""

from __future__ import annotations

import unittest

from fastapi import FastAPI
from fastapi.testclient import TestClient

from zonetrading_core.accounts import user_access
from zonetrading_core.accounts.user_sync import router as user_sync_router
from zonetrading_core.documents.profile_preferences import router as profile_router


class ProfilePaperSyncTests(unittest.TestCase):
    def setUp(self) -> None:
        self.app = FastAPI()
        self.app.include_router(user_sync_router)
        self.app.include_router(profile_router)
        self.client = TestClient(self.app)
        user_access.create_user("alice@example.com", "Password123!", display_name="Alice")
        user_access.create_user("bob@example.com", "Password123!", display_name="Bob")

    def _login(self, email: str) -> dict[str, str]:
        resp = self.client.post(
            "/api/auth/login", json={"email": email, "password": "Password123!"}
        )
        self.assertEqual(resp.status_code, 200)
        return {"Authorization": f"Bearer {resp.json()['accessToken']}"}

    def test_requires_authentication(self) -> None:
        self.assertEqual(self.client.get("/api/profile/paper").status_code, 401)
        self.assertEqual(
            self.client.put(
                "/api/profile/paper",
                json={"revision": 0, "document": {"book": "{}"}},
            ).status_code,
            401,
        )

    def test_save_revision_conflict_and_account_isolation(self) -> None:
        alice = self._login("alice@example.com")
        bob = self._login("bob@example.com")

        empty = self.client.get("/api/profile/paper", headers=alice)
        self.assertEqual(empty.status_code, 200)
        self.assertEqual(empty.json(), {"revision": 0, "document": {}})

        first = self.client.put(
            "/api/profile/paper",
            headers=alice,
            json={"revision": 0, "document": {"book": '{"balance":10000}'}},
        )
        self.assertEqual(first.status_code, 200)
        self.assertEqual(first.json()["revision"], 1)
        self.assertEqual(first.json()["document"]["book"], '{"balance":10000}')

        # Stale revision 0 is rejected with 409 Conflict and returns current server state.
        conflict = self.client.put(
            "/api/profile/paper",
            headers=alice,
            json={"revision": 0, "document": {"book": '{"balance":500}'}},
        )
        self.assertEqual(conflict.status_code, 409)
        self.assertEqual(conflict.json()["revision"], 1)
        self.assertEqual(conflict.json()["document"]["book"], '{"balance":10000}')

        # Updating with current revision 1 succeeds.
        second = self.client.put(
            "/api/profile/paper",
            headers=alice,
            json={"revision": 1, "document": {"book": '{"balance":10500}'}},
        )
        self.assertEqual(second.status_code, 200)
        self.assertEqual(second.json()["revision"], 2)

        # Bob never sees Alice's paper book.
        bob_view = self.client.get("/api/profile/paper", headers=bob)
        self.assertEqual(bob_view.status_code, 200)
        self.assertEqual(bob_view.json(), {"revision": 0, "document": {}})


if __name__ == "__main__":
    unittest.main()
