"""Tests for the address per-address limits count by."""

import time
import unittest
from types import SimpleNamespace

from zonetrading_core.accounts import user_sync
from zonetrading_core.accounts.client_address import client_ip


def _request(peer, forwarded=None):
    headers = {"cf-connecting-ip": forwarded} if forwarded else {}
    return SimpleNamespace(client=SimpleNamespace(host=peer), headers=headers)


class ClientAddressTests(unittest.TestCase):
    def test_tunnel_on_this_machine_passes_the_visitor(self):
        self.assertEqual(client_ip(_request("127.0.0.1", "203.0.113.7")), "203.0.113.7")
        self.assertEqual(client_ip(_request("::1", "203.0.113.7")), "203.0.113.7")

    def test_other_machines_cannot_claim_an_address(self):
        self.assertEqual(client_ip(_request("192.168.1.20", "203.0.113.7")), "192.168.1.20")

    def test_no_header_is_the_peer(self):
        self.assertEqual(client_ip(_request("127.0.0.1")), "127.0.0.1")
        self.assertEqual(client_ip(None), "unknown")


class LoginBucketTests(unittest.TestCase):
    def setUp(self):
        user_sync.reset_login_rate_limits()

    def tearDown(self):
        user_sync.reset_login_rate_limits()

    def test_a_flood_of_addresses_keeps_a_locked_account_locked(self):
        victim = ("email:owner@example.com",)
        for _ in range(user_sync.LOGIN_MAX_FAILURES):
            user_sync._record_login_failure(victim)
        self.assertTrue(user_sync._login_rate_limited(victim))
        time.sleep(0.01)
        for n in range(user_sync._LOGIN_BUCKET_CAP + 10):
            user_sync._record_login_failure((f"ip:10.0.{n // 250}.{n % 250}",))
        # The flood makes room by dropping its own keys, which hold one failure
        # each, while the victim's older but many failures stay.
        self.assertLessEqual(len(user_sync._login_failures), user_sync._LOGIN_BUCKET_CAP)
        self.assertTrue(user_sync._login_rate_limited(victim))
