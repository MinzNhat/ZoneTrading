"""Give interactive tick reads precedence over waiting history/backfill work."""

from contextlib import contextmanager
from heapq import heapify, heappush
from itertools import count
from threading import Condition
from time import monotonic


class PriorityLock:
    def __init__(self, max_fg_streak: int = 8, max_wait: float = 0.25):
        self._condition = Condition()
        self._tickets = count()
        self._waiters = []
        # When each waiting ticket arrived: steady normal-priority traffic (a connector asking
        # prices and state every second) must not keep a background read waiting forever.
        self._since = {}
        self._max_wait = max(0.0, float(max_wait))
        self._busy = False
        self._max_fg_streak = max(1, int(max_fg_streak))
        self._fg_streak = 0

    def _next_ticket(self):
        if not self._waiters:
            return None
        now = monotonic()
        overdue = [
            item
            for item in self._waiters
            if item[0] > 0 and now - self._since.get(item[1], now) >= self._max_wait
        ]
        if overdue:
            return min(overdue, key=lambda item: item[1])
        if self._fg_streak >= self._max_fg_streak and any(item[0] > 0 for item in self._waiters):
            # Aging: let the oldest non-foreground waiter run to prevent starvation.
            return min((item for item in self._waiters if item[0] > 0), key=lambda x: x[1])
        return self._waiters[0]

    def acquire(self, priority=1, timeout=None):
        with self._condition:
            ticket = (priority, next(self._tickets))
            self._since[ticket[1]] = monotonic()
            heappush(self._waiters, ticket)
            self._condition.notify_all()
            ready = self._wait_turn(ticket, timeout)
            self._since.pop(ticket[1], None)
            if not ready:
                self._waiters.remove(ticket)
                heapify(self._waiters)
                self._condition.notify_all()
                return False
            self._waiters.remove(ticket)
            heapify(self._waiters)
            if priority == 0 and any(item[0] > 0 for item in self._waiters):
                self._fg_streak += 1
            elif priority > 0:
                self._fg_streak = 0
            self._busy = True
            return True

    def _wait_turn(self, ticket, timeout):
        """Waits until this ticket is next; wakes now and then so a waiter turns overdue."""
        end = None if timeout is None else monotonic() + timeout
        while True:
            if not self._busy and self._next_ticket() == ticket:
                return True
            left = None if end is None else end - monotonic()
            if left is not None and left <= 0:
                return False
            step = self._max_wait if self._max_wait > 0 else None
            if left is not None:
                step = left if step is None else min(step, left)
            self._condition.wait(step)

    def release(self):
        with self._condition:
            self._busy = False
            self._condition.notify_all()

    def __enter__(self):
        self.acquire()
        return self

    def __exit__(self, *_args):
        self.release()

    @contextmanager
    def foreground(self):
        self.acquire(priority=0)
        try:
            yield self
        finally:
            self.release()

    @contextmanager
    def background(self):
        self.acquire(priority=2)
        try:
            yield self
        finally:
            self.release()
