//! Asking a window for a frame from work on another thread.
//!
//! # Semantics
//! - The work holds nothing of the window: once the [`Wakes`] it was given by is dropped, which goes with the window or
//!   with what wanted the work, waking does nothing and the window's context is let go of, however long the work goes on.

use std::sync::{Arc, Mutex, PoisonError};

/// Wakes one window while it is there.
#[derive(Default)]
pub struct Wakes(Arc<Mutex<Option<egui::Context>>>);

impl Wakes {
    /// What work on another thread calls when it is done, for the window of `ctx` to draw a frame.
    pub fn wake(&self, ctx: &egui::Context) -> impl FnOnce() + Send + 'static {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(ctx.clone());
        let held = Arc::clone(&self.0);
        move || {
            if let Some(ctx) = held.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
                ctx.request_repaint();
            }
        }
    }
}

impl Drop for Wakes {
    fn drop(&mut self) {
        let ctx = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        drop(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Held(#[expect(dead_code, reason = "held, never read")] Arc<()>);
    impl egui::Plugin for Held {
        fn debug_name(&self) -> &'static str {
            "ecad test held"
        }
    }

    /// Work that never ends, as on a drive that does not answer, keeps nothing of a window that is gone.
    #[test]
    fn work_that_goes_on_does_not_keep_the_window() {
        let (ours, ctx, wakes) = (Arc::new(()), egui::Context::default(), Wakes::default());
        ctx.add_plugin(Held(ours.clone()));
        let still_going = wakes.wake(&ctx);
        drop((ctx, wakes));
        assert_eq!(Arc::strong_count(&ours), 1);
        still_going();
    }
}
