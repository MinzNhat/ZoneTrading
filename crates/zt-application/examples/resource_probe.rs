//! Offline synthetic resource soak; no market/network/account data.
use zt_application::{runtime::policy::ResourcePolicy, ShellSession};

fn main() {
    let delay = std::env::args()
        .nth(2)
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0)
        .min(20);
    let rounds = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(10_000)
        .min(1_000_000);
    let mut session = ShellSession::new(ResourcePolicy::DESKTOP);
    for _ in 0..1000 {
        session.open_preview().expect("warmup");
        session.close_preview();
    }
    if delay > 0 {
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    for round in 0..rounds {
        session.open_preview().expect("bounded synthetic preview");
        session.close_preview();
        let snapshot = session.budget.snapshot();
        assert_eq!(
            (snapshot.reserved, snapshot.allocated, snapshot.retained),
            (0, 0, 0)
        );
        if delay > 0 && round % 100 == 0 {
            std::thread::sleep(std::time::Duration::from_millis(delay));
        }
    }
    let s = session.budget.snapshot();
    println!(
        "{{\"warmupRounds\":1000,\"rounds\":{rounds},\"reserved\":{},\"allocated\":{},\"retained\":{},\"peak\":{}}}",
        s.reserved, s.allocated, s.retained, s.peak
    );
    if delay > 0 {
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}
