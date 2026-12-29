use std::sync::{Arc, Mutex, MutexGuard};

/// Why memory could not be granted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetError {
    /// More than the budget allows.
    Limit,
    /// One request larger than may ever be granted.
    Oversized,
    /// The count does not fit in a number.
    Overflow,
    /// A lease used twice.
    Allocation,
}

/// What a budget has handed out, in bytes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Snapshot {
    /// Allocation permissions not yet committed to buffer capacity.
    pub reserved: usize,
    /// Vec capacity currently owned, including retained capacity.
    pub allocated: usize,
    /// Subset of allocated capacity intentionally held for reuse.
    pub retained: usize,
    /// Peak reserved + allocated, with no double counting.
    pub peak: usize,
}

/// A shared limit on the bytes buffers may hold.
#[derive(Clone, Debug)]
pub struct Budget {
    inner: Arc<Mutex<Snapshot>>,
    limit: usize,
}

impl Budget {
    /// A budget of `limit` bytes.
    pub fn new(limit: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Snapshot::default())),
            limit,
        }
    }

    fn state(&self) -> MutexGuard<'_, Snapshot> {
        self.inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    /// What it has handed out now.
    pub fn snapshot(&self) -> Snapshot {
        *self.state()
    }

    /// Reserves `bytes` for a buffer about to grow.
    pub fn reserve(&self, bytes: usize) -> Result<Lease, BudgetError> {
        let mut state = self.state();
        let total = state
            .reserved
            .checked_add(state.allocated)
            .and_then(|used| used.checked_add(bytes))
            .ok_or(BudgetError::Overflow)?;
        if total > self.limit {
            return Err(BudgetError::Limit);
        }
        state.reserved += bytes;
        state.peak = state.peak.max(total);
        Ok(Lease {
            budget: self.clone(),
            bytes,
            committed: false,
            retained: false,
        })
    }
}

/// Non-cloneable ownership token; Drop returns accounting exactly once.
#[derive(Debug)]
pub struct Lease {
    budget: Budget,
    bytes: usize,
    committed: bool,
    retained: bool,
}

impl Lease {
    /// Turns the reservation into the buffer's real capacity, in bytes.
    pub fn commit(&mut self, actual_capacity: usize) -> Result<(), BudgetError> {
        if self.committed {
            return Err(BudgetError::Allocation);
        }
        let mut state = self.budget.state();
        let total = (state.reserved - self.bytes)
            .checked_add(state.allocated)
            .and_then(|used| used.checked_add(actual_capacity))
            .ok_or(BudgetError::Overflow)?;
        if total > self.budget.limit {
            return Err(BudgetError::Limit);
        }
        state.reserved -= self.bytes;
        state.allocated += actual_capacity;
        state.peak = state.peak.max(total);
        self.bytes = actual_capacity;
        self.committed = true;
        Ok(())
    }

    pub(crate) fn retain(&mut self) {
        if self.committed && !self.retained {
            self.budget.state().retained += self.bytes;
            self.retained = true;
        }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let mut state = self.budget.state();
        if self.committed {
            state.allocated -= self.bytes;
            if self.retained {
                state.retained -= self.bytes;
            }
        } else {
            state.reserved -= self.bytes;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn exact_boundary_zero_and_concurrent_leases() {
        let zero = Budget::new(0);
        drop(zero.reserve(0).unwrap());
        assert!(matches!(zero.reserve(1), Err(BudgetError::Limit)));
        let budget = Budget::new(64);
        let barrier = Arc::new(std::sync::Barrier::new(8));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let budget = budget.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    let lease = budget.reserve(8).unwrap();
                    barrier.wait();
                    assert!(budget.snapshot().reserved <= 64);
                    drop(lease);
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(
            budget.snapshot(),
            Snapshot {
                peak: 64,
                ..Snapshot::default()
            }
        );
    }

    #[test]
    fn release_and_failed_growth_preserve_accounting() {
        let budget = Budget::new(64);
        let mut lease = budget.reserve(32).unwrap();
        assert_eq!(budget.snapshot().reserved, 32);
        assert_eq!(lease.commit(65), Err(BudgetError::Limit));
        assert_eq!(budget.snapshot().reserved, 32);
        lease.commit(40).unwrap();
        lease.retain();
        assert_eq!(budget.snapshot().allocated, 40);
        assert_eq!(budget.snapshot().retained, 40);
        assert!(matches!(budget.reserve(25), Err(BudgetError::Limit)));
        drop(lease);
        assert_eq!(
            budget.snapshot(),
            Snapshot {
                peak: 40,
                ..Snapshot::default()
            }
        );
    }

    #[test]
    fn integer_overflow_and_uncommitted_drop_are_safe() {
        let budget = Budget::new(usize::MAX);
        let lease = budget.reserve(1).unwrap();
        assert!(matches!(
            budget.reserve(usize::MAX),
            Err(BudgetError::Overflow)
        ));
        drop(lease);
        assert_eq!(budget.snapshot().reserved, 0);
    }
}
