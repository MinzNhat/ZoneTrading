"""Who may hold an account on a self-hosted server.

A self-hosted ZoneTrading server is personal: the owner plus a few invited members. There is
no public sign-up, and the cap is a constant of this build, not a setting, so the open-source
server cannot be turned into a service for the public by configuration alone.
"""

from __future__ import annotations

from dataclasses import dataclass, field

MAX_MEMBERS = 5
"""Accounts besides the owner. Raising it means changing and rebuilding the code."""


class SignUpRefused(Exception):
    """Raised when an address may not get an account on this server."""


def _normal(email: str) -> str:
    return email.strip().lower()


@dataclass
class HostPolicy:
    """The owner, the invited addresses and the members who took their invitation."""

    owner: str
    invited: set[str] = field(default_factory=set)
    members: set[str] = field(default_factory=set)

    def __post_init__(self) -> None:
        self.owner = _normal(self.owner)
        self.invited = {_normal(one) for one in self.invited}
        self.members = {_normal(one) for one in self.members}

    def invite(self, email: str) -> None:
        """The owner invites an address; refused once members and invitations fill the cap."""
        email = _normal(email)
        if email == self.owner or email in self.members or email in self.invited:
            return
        if len(self.members) + len(self.invited) >= MAX_MEMBERS:
            raise SignUpRefused(f"this server holds at most {MAX_MEMBERS} members")
        self.invited.add(email)

    def admit(self, email: str) -> bool:
        """Whether `email` may sign in, turning a pending invitation into a membership.

        Returns True for the owner, a member or an invited address. Anyone else is refused.
        """
        email = _normal(email)
        if email == self.owner or email in self.members:
            return True
        if email not in self.invited:
            raise SignUpRefused("this server is personal: ask its owner for an invitation")
        self.invited.discard(email)
        self.members.add(email)
        return True
