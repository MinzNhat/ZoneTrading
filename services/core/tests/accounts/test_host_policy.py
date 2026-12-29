import pytest

from zonetrading_core.accounts.host_policy import MAX_MEMBERS, HostPolicy, SignUpRefused


def test_the_owner_and_invited_members_get_in_and_nobody_else():
    policy = HostPolicy(owner="Owner@Example.com")
    policy.invite("friend@example.com")
    assert policy.admit("owner@example.com")
    assert policy.admit("FRIEND@example.com")
    with pytest.raises(SignUpRefused):
        policy.admit("stranger@example.com")


def test_invitations_stop_at_the_cap():
    policy = HostPolicy(owner="owner@example.com")
    for index in range(MAX_MEMBERS):
        policy.invite(f"member{index}@example.com")
    with pytest.raises(SignUpRefused):
        policy.invite("one-more@example.com")
