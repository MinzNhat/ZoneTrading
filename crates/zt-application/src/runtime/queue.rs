use super::TrackedBytes;
use std::collections::VecDeque;

/// Why a buffer was not queued; it comes back to the producer.
#[derive(Debug)]
pub enum PushError {
    /// The queue holds as many items or bytes as it may.
    Full(TrackedBytes),
    /// The queue was cancelled.
    Closed(TrackedBytes),
}

/// Lossless bounded handoff. Pressure returns the original buffer to the producer.
/// Caller must pause/backfill/report a gap, never discard an order/tick/deal silently.
#[derive(Debug)]
pub struct BoundedQueue {
    items: VecDeque<TrackedBytes>,
    bytes: usize,
    max_items: usize,
    max_bytes: usize,
    closed: bool,
}
impl BoundedQueue {
    /// An empty queue of at most `max_items` buffers and `max_bytes` bytes.
    pub fn new(max_items: usize, max_bytes: usize) -> Self {
        Self {
            items: VecDeque::new(),
            bytes: 0,
            max_items,
            max_bytes,
            closed: false,
        }
    }
    /// Queues a buffer, or hands it back when the queue is full or closed.
    pub fn push(&mut self, buffer: TrackedBytes) -> Result<(), PushError> {
        if self.closed {
            return Err(PushError::Closed(buffer));
        }
        let next = self.bytes.checked_add(buffer.capacity());
        if self.items.len() >= self.max_items
            || next.is_none_or(|n| n > self.max_bytes)
            || self.items.try_reserve(1).is_err()
        {
            return Err(PushError::Full(buffer));
        }
        self.bytes = next.unwrap_or(self.bytes);
        self.items.push_back(buffer);
        Ok(())
    }
    /// The oldest buffer waiting.
    pub fn pop(&mut self) -> Option<TrackedBytes> {
        let item = self.items.pop_front()?;
        self.bytes -= item.capacity();
        Some(item)
    }
    /// Explicit owner cancellation; producers keep rejected in-flight buffers.
    pub fn cancel(&mut self) {
        self.closed = true;
        self.items.clear();
        self.bytes = 0;
    }
    /// Bytes of the buffers waiting.
    pub fn bytes(&self) -> usize {
        self.bytes
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::runtime::Budget;
    #[test]
    fn fifo_pop_transfers_ownership_and_cancel_only_discards_scope_local_work() {
        let b = Budget::new(16);
        let mut q = BoundedQueue::new(3, 8);
        q.push(TrackedBytes::zeroed(&b, 1, 1, 8).unwrap()).unwrap();
        q.push(TrackedBytes::zeroed(&b, 2, 1, 8).unwrap()).unwrap();
        let first = q.pop().unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!(q.bytes(), 2);
        q.cancel();
        assert!(q.pop().is_none());
        assert_eq!(b.snapshot().allocated, first.capacity());
        drop(first);
        assert_eq!(b.snapshot().allocated, 0);
    }
    #[test]
    fn backpressure_returns_data_and_cancel_releases_queued_resources() {
        let b = Budget::new(64);
        let mut q = BoundedQueue::new(1, 16);
        q.push(TrackedBytes::zeroed(&b, 16, 1, 32).unwrap())
            .unwrap();
        let rejected = q.push(TrackedBytes::zeroed(&b, 8, 1, 32).unwrap());
        let Err(PushError::Full(buffer)) = rejected else {
            panic!("expected pressure")
        };
        assert_eq!(buffer.len(), 8);
        assert_eq!(q.bytes(), 16);
        q.cancel();
        assert_eq!(b.snapshot().allocated, buffer.capacity());
        assert!(matches!(q.push(buffer), Err(PushError::Closed(_))));
        assert_eq!(b.snapshot().allocated, 0);
    }
}
