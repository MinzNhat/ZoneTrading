//! Aggregate preview-only counters; no account, chat, market or credential payloads.
use std::sync::atomic::{AtomicUsize, Ordering};
use zt_application::runtime::Snapshot;
static RESETS: AtomicUsize = AtomicUsize::new(0);
static QUIESCENT: AtomicUsize = AtomicUsize::new(0);

pub fn after_close(snapshot: Snapshot) {
    QUIESCENT.store(snapshot.reserved + snapshot.allocated, Ordering::Relaxed);
    let count = RESETS.fetch_add(1, Ordering::Relaxed) + 1;
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var_os("ZT_PREVIEW_PROBE").is_some() {
        println!(
            "{{\"previewResets\":{count},\"quiescentManagedBytes\":{}}}",
            snapshot.reserved + snapshot.allocated
        );
    }
    #[cfg(target_arch = "wasm32")]
    let _ = count;
}

// Exported C ABI probe counter symbol (#[no_mangle]).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn zt_preview_reset_count() -> usize {
    RESETS.load(Ordering::Relaxed)
}
// Exported C ABI probe counter symbol (#[no_mangle]).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn zt_preview_quiescent_bytes() -> usize {
    QUIESCENT.load(Ordering::Relaxed)
}
