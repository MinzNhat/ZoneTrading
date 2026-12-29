"""An account's Telegram settings live on the host, private to that account."""

import os
import tempfile
import unittest
from unittest.mock import patch

from fastapi import FastAPI
from fastapi.testclient import TestClient

from zonetrading_core.accounts.user_access import create_user
from zonetrading_core.accounts.user_sync import router as auth_router
from zonetrading_core.documents.profile_preferences import router as profile_router

URL = "/api/profile/telegram"
TOKEN = "123456789:AAH-test_token_value_0123456789ab"


class TelegramProfileTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.env = patch.dict(
            os.environ,
            {"OPENCHARTS_USERS_DB": os.path.join(self.directory.name, "test.sqlite3")},
        )
        self.env.start()
        app = FastAPI()
        app.include_router(auth_router)
        app.include_router(profile_router)
        self.client = TestClient(app)
        self.first = self.account("first@example.test")
        self.second = self.account("second@example.test")

    def tearDown(self):
        self.client.close()
        self.env.stop()
        self.directory.cleanup()

    def account(self, email):
        create_user(email, "password12345")
        response = self.client.post(
            "/api/auth/login",
            json={"email": email, "password": "password12345"},
        )
        self.assertEqual(response.status_code, 200, response.text)
        return {"Authorization": f"Bearer {response.json()['accessToken']}"}

    def test_saved_values_come_back_only_to_their_owner(self):
        self.assertEqual(self.client.get(URL, headers=self.first).json(), {})
        saved = self.client.put(URL, headers=self.first, json={"token": TOKEN, "chat": "-1001234"})
        self.assertEqual(saved.status_code, 200, saved.text)
        self.assertEqual(
            self.client.get(URL, headers=self.first).json(),
            {"token": TOKEN, "chat": "-1001234"},
        )
        self.assertEqual(self.client.get(URL, headers=self.second).json(), {})
        self.assertEqual(self.client.get(URL).status_code, 401)

    def test_bad_values_are_refused_and_delete_turns_it_off(self):
        bad = self.client.put(URL, headers=self.first, json={"token": "nope", "chat": "1"})
        self.assertEqual(bad.status_code, 400)
        self.client.put(URL, headers=self.first, json={"token": TOKEN, "chat": "@my_channel"})
        self.assertEqual(self.client.delete(URL, headers=self.first).status_code, 200)
        self.assertEqual(self.client.get(URL, headers=self.first).json(), {})


if __name__ == "__main__":
    unittest.main()
