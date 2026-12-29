use super::{Budget, BudgetError, TrackedBytes};
use std::sync::{Arc, Weak};

/// Proof that work belongs to the pane as it is now; closing the pane makes it stale.
#[derive(Debug, Clone)]
pub struct Ticket(Weak<()>);
impl Ticket {
    /// The pane it was issued by is still the same.
    pub fn is_current(&self) -> bool {
        self.0.strong_count() != 0
    }
}

/// One-way owner graph. Closing/replacing a pane invalidates all its weak tickets.
#[derive(Debug, Default)]
pub struct PaneScope {
    generation: Arc<()>,
    buffers: Vec<TrackedBytes>,
}
impl PaneScope {
    /// A ticket for work this pane starts.
    pub fn ticket(&self) -> Ticket {
        Ticket(Arc::downgrade(&self.generation))
    }

    /// Takes a finished buffer when `ticket` is current; `false` when the pane changed since.
    pub fn accept(&mut self, ticket: &Ticket, buffer: TrackedBytes) -> bool {
        if !Weak::ptr_eq(&ticket.0, &Arc::downgrade(&self.generation)) || !ticket.is_current() {
            return false;
        }
        // The foundation owns a single preview chunk. Real history paging is not ported.
        self.buffers.clear();
        self.buffers.push(buffer);
        true
    }

    /// Loads the preview chunk of at most `max_payload` bytes.
    pub fn load_preview(&mut self, budget: &Budget, max_payload: usize) -> Result<(), BudgetError> {
        let bytes = TrackedBytes::zeroed(budget, 64, 64, max_payload)?;
        let ticket = self.ticket();
        self.accept(&ticket, bytes);
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    #[test]
    fn another_live_pane_cannot_deliver_here_and_failed_replacement_preserves_state() {
        let budget = Budget::new(4096);
        let mut owner = PaneScope::default();
        let other = PaneScope::default();
        let ticket = other.ticket();
        assert!(ticket.is_current());
        assert!(!owner.accept(&ticket, TrackedBytes::zeroed(&budget, 16, 1, 4096).unwrap()));
        owner.load_preview(&budget, 4096).unwrap();
        assert_eq!(owner.load_preview(&budget, 4096), Err(BudgetError::Limit));
        assert_eq!(budget.snapshot().allocated, 4096);
        drop(owner);
        assert_eq!(budget.snapshot().allocated, 0);
    }
    #[test]
    fn stale_completion_cannot_retain_a_previous_pane_buffer() {
        let budget = Budget::new(128);
        let old = PaneScope::default();
        let ticket = old.ticket();
        drop(old);
        assert!(!ticket.is_current());
        let mut next = PaneScope::default();
        let bytes = TrackedBytes::zeroed(&budget, 32, 1, 128).unwrap();
        assert!(!next.accept(&ticket, bytes));
        assert_eq!(budget.snapshot().allocated, 0);
    }
}
