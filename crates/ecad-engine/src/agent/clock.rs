//! The clock agent access measures its waits on ([`Clock`]).

use std::time::{Duration, Instant};

/// The clock an agent's waits are measured on. Real time by default. A test may give a simulated one, which moves only
/// when told ([`Clock::advance`]), so a wait is checked exactly, without waiting and whatever the machine's load.
#[derive(Debug, Clone, Default)]
pub struct Clock(Option<std::sync::Arc<SimTime>>);

/// A simulated clock's start and how far it has been moved on, in nanoseconds.
#[derive(Debug)]
struct SimTime {
    base: Instant,
    offset_ns: std::sync::atomic::AtomicU64,
}

impl Clock {
    /// A clock that stands still until [`Clock::advance`] moves it. Clones share it.
    pub fn simulated() -> Self {
        Clock(Some(std::sync::Arc::new(SimTime { base: Instant::now(), offset_ns: std::sync::atomic::AtomicU64::new(0) })))
    }

    /// The time now.
    pub fn now(&self) -> Instant {
        match &self.0 {
            None => Instant::now(),
            Some(s) => {
                let ns = s.offset_ns.load(std::sync::atomic::Ordering::Relaxed);
                s.base.checked_add(Duration::from_nanos(ns)).unwrap_or(s.base)
            }
        }
    }

    /// How long since `t`, on this clock.
    pub fn since(&self, t: Instant) -> Duration {
        self.now().saturating_duration_since(t)
    }

    /// Move a simulated clock on by `d`; real time ignores it.
    pub fn advance(&self, d: Duration) {
        if let Some(s) = &self.0 {
            let ns = u64::try_from(d.as_nanos()).unwrap_or(u64::MAX);
            let relaxed = std::sync::atomic::Ordering::Relaxed;
            let mut cur = s.offset_ns.load(relaxed);
            while let Err(seen) = s.offset_ns.compare_exchange_weak(cur, cur.saturating_add(ns), relaxed, relaxed) {
                cur = seen;
            }
        }
    }
}
