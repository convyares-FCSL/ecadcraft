//! Developer and test hooks of `ecad-model`: **verify mode**.
//!
//! Verify mode runs the full invariant and index check after every transaction, beside the scoped
//! check, and treats a disagreement as a bug. It is on in every `cargo test` (the
//! `verify-invariants` feature, which dependent crates enable through their dev-dependencies),
//! with `ECAD_VERIFY_INVARIANTS=1` at run time (read by each program at start-up, which passes it
//! in through [`set_verify_invariants`]: Core reads no environment), and in
//! [`Ledger::replay_verified`] (the
//! debugger's **Verify replay**). App builds, debug or release, take the fast path. The file's
//! Verify never uses it: it replays with [`crate::Check::Commit`].
//!
//! A long test may check every Nth transaction in full instead ([`set_verify_every`]): the
//! full check and the views' comparison with a fresh build cost time in proportion to the
//! project, so checking each of thousands of commits makes such a test quadratic. The scoped
//! check still runs on every commit.
//!
//! This module is the only place in the crate where the `verify-invariants` feature is read
//! (`cargo xtask layers` enforces it).

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::Document;
use crate::error::Result;
use crate::{Ledger, RecordedTx};

/// The run-time switch, set by the program ([`set_verify_invariants`]).
static SWITCH: AtomicBool = AtomicBool::new(false);

/// Turn verify mode on or off for this process. A program calls it once at start-up with
/// [`switch_on`] of its `ECAD_VERIFY_INVARIANTS` environment variable (the model
/// reads no environment).
pub fn set_verify_invariants(on: bool) {
    SWITCH.store(on, Ordering::Relaxed);
}

/// Whether the value of `ECAD_VERIFY_INVARIANTS` turns verify mode on: only the value `1` does.
///
/// # Example
/// ```
/// use std::ffi::OsStr;
/// assert!(ecad_model::document::ledger::verify_switch_on(Some(OsStr::new("1"))));
/// assert!(!ecad_model::document::ledger::verify_switch_on(Some(OsStr::new("0"))));
/// ```
pub fn switch_on(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_some_and(|v| v == "1")
}

/// Whether verify mode is on for this build or process (the `verify-invariants` feature, which
/// every `cargo test` turns on, or `ECAD_VERIFY_INVARIANTS=1`) and for the commit in progress on
/// this thread ([`set_verify_every`]): derived indexes kept outside the model (the reference
/// index) compare themselves with a rebuild after the change.
pub fn verify_mode() -> bool {
    verifying(false)
}

thread_local! {
    /// Check every how many-th commit in full on this thread (1: every commit).
    static EVERY: Cell<u64> = const { Cell::new(1) };
    /// Whether the commit in progress on this thread is one the full check skips.
    static SKIPPED: Cell<bool> = const { Cell::new(false) };
}

/// Verify mode on this thread checks only every `n`th transaction in full (`n` below 1 reads as
/// 1, every transaction, the default). Each test runs on its own thread, so a long test sets it
/// without changing any other test; it sets it back to 1 before its last checks. A ledger put in
/// verify mode of its own ([`Ledger::replay_verified`]) still checks every transaction.
pub fn set_verify_every(n: u64) {
    EVERY.with(|c| c.set(n.max(1)));
    SKIPPED.with(|c| c.set(false));
}

/// A transaction numbered `seq` is being committed on this thread: whether verify mode checks
/// it in full follows [`set_verify_every`], until the next one.
pub(crate) fn note_commit(seq: u64) {
    let every = EVERY.with(Cell::get);
    SKIPPED.with(|c| c.set(!seq.is_multiple_of(every)));
}

/// Whether to run the full check alongside the scoped one (`local`: this ledger is in verify
/// mode).
pub(crate) fn verifying(local: bool) -> bool {
    local || ((cfg!(feature = "verify-invariants") || SWITCH.load(Ordering::Relaxed)) && !SKIPPED.with(Cell::get))
}

impl Ledger {
    /// [`Ledger::replay`] in verify mode: every transaction is also checked in full, and the
    /// resulting ledger stays in verify mode. Used by the debugger's **Verify replay** and by
    /// tests, never by the file's Verify.
    ///
    /// # Errors
    /// As [`Ledger::replay`].
    pub fn replay_verified(log: Vec<impl Into<RecordedTx>>, seed: u64) -> Result<Self> {
        Self::rebuild(Document::default(), 0, log, seed, true)
    }

    /// [`Ledger::replay_verified`] from `doc` instead of the empty project: a branch's history
    /// replayed on its parent's state at the fork point.
    ///
    /// # Errors
    /// As [`Ledger::replay`].
    pub fn replay_verified_from(doc: Document, log: Vec<impl Into<RecordedTx>>, seed: u64) -> Result<Self> {
        Self::rebuild(doc, 0, log, seed, true)
    }
}
