use super::{Budget, BudgetError, Lease};

/// No Clone: transfer ownership across queue/page boundaries instead of copying buffers.
#[derive(Debug)]
pub struct TrackedBytes {
    data: Vec<u8>,
    _lease: Lease,
}

impl TrackedBytes {
    /// A buffer of `rows` × `stride` zero bytes, counted against `budget`; refused above `max_bytes`.
    pub fn zeroed(
        budget: &Budget,
        rows: usize,
        stride: usize,
        max_bytes: usize,
    ) -> Result<Self, BudgetError> {
        let bytes = rows.checked_mul(stride).ok_or(BudgetError::Overflow)?;
        if bytes > max_bytes {
            return Err(BudgetError::Oversized);
        }
        let mut lease = budget.reserve(bytes)?;
        let mut data = Vec::new();
        data.try_reserve_exact(bytes)
            .map_err(|_| BudgetError::Allocation)?;
        lease.commit(data.capacity())?;
        data.resize(bytes, 0);
        Ok(Self {
            data,
            _lease: lease,
        })
    }

    /// Bytes it holds.
    pub fn len(&self) -> usize {
        self.data.len()
    }
    /// It holds no bytes.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
    /// Bytes it can hold without growing.
    pub fn capacity(&self) -> usize {
        self.data.capacity()
    }
    /// Its bytes.
    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    /// Empties it but keeps its capacity for reuse.
    pub fn clear_for_reuse(&mut self) {
        self.data.clear();
        self._lease.retain();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn rejects_hostile_sizes_before_allocation_and_releases_capacity() {
        let b = Budget::new(128);
        assert!(matches!(
            TrackedBytes::zeroed(&b, usize::MAX, 8, 128),
            Err(BudgetError::Overflow)
        ));
        assert!(matches!(
            TrackedBytes::zeroed(&b, 129, 1, 128),
            Err(BudgetError::Oversized)
        ));
        assert_eq!(b.snapshot().allocated, 0);
        let mut bytes = TrackedBytes::zeroed(&b, 8, 8, 128).unwrap();
        let capacity = bytes.capacity();
        bytes.clear_for_reuse();
        assert_eq!(b.snapshot().retained, capacity);
        drop(bytes);
        assert_eq!(b.snapshot().allocated, 0);
        assert_eq!(b.snapshot().retained, 0);
    }
}
