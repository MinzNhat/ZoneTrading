//! A number no other run of the program begins with.
use makepad_widgets::Cx;
use std::hash::{BuildHasher, Hasher};

/// The browser gives no random numbers here, but ids only have to differ within one account.
pub fn seed() -> u64 {
    let random = std::hash::RandomState::new().build_hasher().finish();
    random ^ Cx::time_now().to_bits() ^ Cx::monotonic_now().to_bits().rotate_left(32)
}
