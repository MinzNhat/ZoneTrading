//! Initial safety ceilings for managed payload buffers, not process RAM limits.
//! Tune after measuring actual migrated features; do not silently reduce fidelity.
/// Byte ceilings for managed payload buffers on one platform.
#[derive(Debug, Clone, Copy)]
pub struct ResourcePolicy {
    /// All managed buffers together.
    pub buffer_bytes: usize,
    /// One payload.
    pub max_payload_bytes: usize,
    /// All buffers waiting in the queue.
    pub queue_bytes: usize,
    /// Buffers waiting in the queue.
    pub queue_items: usize,
}

impl ResourcePolicy {
    /// The policy when every size is positive and payload and queue fit in the buffer budget.
    pub fn validate(self) -> Result<Self, &'static str> {
        if self.buffer_bytes == 0
            || self.max_payload_bytes == 0
            || self.queue_items == 0
            || self.queue_bytes == 0
            || self.max_payload_bytes > self.buffer_bytes
            || self.queue_bytes > self.buffer_bytes
            || self.buffer_bytes > isize::MAX as usize
        {
            return Err("Invalid managed-payload policy: require positive sizes and payload/queue <= buffer budget");
        }
        Ok(self)
    }
    /// Ceilings on the desktop.
    pub const DESKTOP: Self = Self {
        buffer_bytes: 64 * 1024 * 1024,
        max_payload_bytes: 1024 * 1024,
        queue_bytes: 4 * 1024 * 1024,
        queue_items: 32,
    };
    /// Ceilings in a browser.
    pub const WEB: Self = Self {
        buffer_bytes: 24 * 1024 * 1024,
        max_payload_bytes: 512 * 1024,
        queue_bytes: 2 * 1024 * 1024,
        queue_items: 16,
    };
    /// Ceilings on Android.
    pub const ANDROID: Self = Self {
        buffer_bytes: 32 * 1024 * 1024,
        ..Self::WEB
    };

    /// Ceilings of the platform this build is for.
    pub const fn current() -> Self {
        if cfg!(target_arch = "wasm32") {
            Self::WEB
        } else if cfg!(target_os = "android") {
            Self::ANDROID
        } else {
            Self::DESKTOP
        }
    }
}
