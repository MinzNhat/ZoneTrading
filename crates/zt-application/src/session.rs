use crate::runtime::{policy::ResourcePolicy, BoundedQueue, Budget, BudgetError, PaneScope};

/// App session -> workspace preview -> pane. Nothing points back to its owner.
/// Account switch replaces this entire value before accepting any new work.
#[derive(Debug)]
pub struct ShellSession {
    /// Memory budget of every managed buffer.
    pub budget: Budget,
    pane: PaneScope,
    pending: BoundedQueue,
    policy: ResourcePolicy,
}
impl Default for ShellSession {
    fn default() -> Self {
        Self::new(ResourcePolicy::current())
    }
}
impl ShellSession {
    /// A session under this policy.
    pub fn new(policy: ResourcePolicy) -> Self {
        Self {
            budget: Budget::new(policy.buffer_bytes),
            pane: PaneScope::default(),
            pending: BoundedQueue::new(policy.queue_items, policy.queue_bytes),
            policy,
        }
    }
    /// Loads the preview pane.
    pub fn open_preview(&mut self) -> Result<(), BudgetError> {
        self.pane
            .load_preview(&self.budget, self.policy.max_payload_bytes)
    }
    /// Closes the preview pane and drops everything waiting for it.
    pub fn close_preview(&mut self) {
        self.pending.cancel();
        self.pending = BoundedQueue::new(self.policy.queue_items, self.policy.queue_bytes);
        self.pane = PaneScope::default();
    }
}
