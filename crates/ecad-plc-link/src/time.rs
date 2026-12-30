//! The time a session goes by, which the caller supplies.
//!
//! # Semantics
//! - [`Time::now`] is the time since any fixed moment, and never goes back.
//! - A session rests between two rounds with [`Time::rest`]. The [`Bell`] ends a rest at once when the session is stopped.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Where a session gets the time.
pub trait Time: Send + Sync {
    /// The time since a fixed moment.
    fn now(&self) -> Duration;

    /// Waits this long, or until the bell rings.
    fn rest(&self, bell: &Bell, at_most: Duration) {
        bell.wait(at_most);
    }
}

/// Rings once, when a session is to end.
#[derive(Debug, Clone, Default)]
pub struct Bell(Arc<(Mutex<bool>, Condvar)>);

impl Bell {
    /// Whether it has rung.
    pub fn has_rung(&self) -> bool {
        *self.rung()
    }

    /// Waits until it rings, and no longer than this.
    pub fn wait(&self, at_most: Duration) {
        // Whether it rang or the time is up, the wait is over.
        drop(self.0.1.wait_timeout_while(self.rung(), at_most, |rung| !*rung));
    }

    pub(crate) fn ring(&self) {
        *self.rung() = true;
        self.0.1.notify_all();
    }

    /// Waits until it rings or `done` says so; [`Self::look_again`] makes it ask again.
    pub(crate) fn wait_until(&self, mut done: impl FnMut() -> bool) {
        drop(self.0.1.wait_while(self.rung(), |rung| !*rung && !done()));
    }

    pub(crate) fn look_again(&self) {
        // With the lock held, no waiter is between asking and going to sleep.
        let rung = self.rung();
        self.0.1.notify_all();
        drop(rung);
    }

    fn rung(&self) -> MutexGuard<'_, bool> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
