//! Applying a transaction in place with a rollback journal, and the check after it.

use std::sync::Arc;

use crate::Document;
use crate::document::invariant::Touched;
use crate::document::op::Op;
use crate::error::{ModelError, Result};

use super::*;

/// What [`validate`] checks: the build's choice (the scoped check, plus the full one in verify
/// mode or when `true`), or exactly one [`Check`].
#[derive(Debug, Clone, Copy)]
pub(super) enum Level {
    Build(bool),
    Exactly(Check),
}

/// What went wrong with rollbacks and kept nets. Empty in any correct build.
#[derive(Debug, Clone, Default)]
pub(super) struct Health {
    /// One line per rollback that could not revert an op, and per time the kept nets were wrong.
    pub(super) diagnostics: Vec<String>,
    /// How often the kept nets were found wrong and built again ([`Ledger::nets_renewed`]).
    pub(super) nets_renewed: u32,
    /// How often they were compared with a fresh build ([`Ledger::nets_compared`]).
    pub(super) nets_compared: u32,
    /// A failed rollback could not be repaired by replaying the log, so the document may be
    /// corrupt: the ledger refuses further changes.
    pub(super) broken: bool,
}

/// The committed state a failed rollback is repaired from: the state at `base` (read from
/// `history` when `base` is not 0) followed by `log`.
#[derive(Clone, Copy)]
pub(super) struct Committed<'a> {
    pub(super) log: &'a [Transaction],
    pub(super) base: u64,
    pub(super) history: Option<&'a Arc<dyn History>>,
}

impl<'a> Committed<'a> {
    pub(super) fn root(log: &'a [Transaction]) -> Self {
        Self { log, base: 0, history: None }
    }
}

/// The document after replaying `history` (already committed transactions), without checks.
pub(super) fn restore(history: Committed<'_>) -> Option<Document> {
    let mut doc = match (history.base, history.history) {
        (0, _) => Document::default(),
        (base, Some(h)) => h.state_at(base).ok()?,
        (_, None) => return None,
    };
    for tx in history.log {
        for op in &tx.ops {
            op.apply(&mut doc).ok()?;
        }
    }
    Some(doc)
}

/// The rollback journal of one transaction: the ops applied to the live document so far.
///
/// # Semantics
/// Unless [`Journal::commit`] is called, dropping the journal reverts the applied ops in reverse
/// order. That includes unwinding from a panic in the middle of a transaction, so the document
/// never keeps part of a transaction. If a revert fails (it cannot, by construction), the
/// document is rebuilt by replaying `history`, the committed log it reflects; if that is not
/// possible either, `health.broken` is set. Nothing here panics, as it may run during unwinding.
pub(super) struct Journal<'a> {
    pub(super) doc: &'a mut Document,
    /// Borrowed, unless a numbering pass extended the transaction.
    pub(super) ops: std::borrow::Cow<'a, [Op]>,
    pub(super) applied: usize,
    /// The committed transactions whose replay gives the state before this one; `None` when the
    /// caller discards the document on error.
    pub(super) history: Option<Committed<'a>>,
    pub(super) health: &'a mut Health,
    pub(super) open: bool,
}

impl<'a> Journal<'a> {
    pub(super) fn new(doc: &'a mut Document, ops: &'a [Op], history: Option<Committed<'a>>, health: &'a mut Health) -> Self {
        doc.conn.hold();
        Self { doc, ops: std::borrow::Cow::Borrowed(ops), applied: 0, history, health, open: true }
    }

    /// Apply every op in order; what they touched.
    pub(super) fn apply(&mut self) -> Result<Touched> {
        let mut touched = Touched::default();
        self.apply_rest(&mut touched)?;
        Ok(touched)
    }

    /// Append `more` ops to the transaction (the numbering pass) and apply them.
    pub(super) fn extend(&mut self, more: Vec<Op>, touched: &mut Touched) -> Result<()> {
        if more.is_empty() {
            return Ok(());
        }
        self.ops.to_mut().extend(more);
        self.apply_rest(touched)
    }

    /// The rules every edit's ops `ops` bring with them: applied, and returned.
    fn edit_rules(&mut self, ops: &[Op], touched: &mut Touched) -> Result<Vec<Op>> {
        // The wires of every net whose points changed, in the same transaction.
        let mut wires = crate::connectivity::wire_order::rewrite(self.doc, ops);
        if !wires.is_empty() {
            self.extend(wires.clone(), touched)?;
        }
        // The cores on the routes changed move with them.
        let cores = crate::connectivity::wire_order::cores(self.doc, ops);
        if !cores.is_empty() {
            self.extend(cores.clone(), touched)?;
            wires.extend(cores);
        }
        self.screens(ops, &mut wires, touched)?;
        self.slashes(ops, &mut wires, touched)?;
        // A deleted device's `protected_by`s are cleared.
        let unprotected = crate::connectivity::wire_order::unprotect(self.doc, ops);
        if !unprotected.is_empty() {
            self.extend(unprotected.clone(), touched)?;
            wires.extend(unprotected);
        }
        // A deleted symbol leaves its device's symbol links.
        let unlinked = crate::connectivity::wire_order::unlinked_symbols(self.doc, ops);
        if !unlinked.is_empty() {
            self.extend(unlinked.clone(), touched)?;
            wires.extend(unlinked);
        }
        // What was ignored about an object goes with the object.
        let orphaned = crate::objects::checks::orphaned(self.doc);
        if !orphaned.is_empty() {
            self.extend(orphaned.clone(), touched)?;
            wires.extend(orphaned);
        }
        Ok(wires)
    }

    /// Run the screens pass ([`crate::connectivity::wire_order::screens`]) until it changes nothing: a cable's screen
    /// that lands on another line runs between the cable's own ends. `ops` are the transaction's and `more` those of the
    /// passes before it, which its own join.
    fn screens(&mut self, ops: &[Op], more: &mut Vec<Op>, touched: &mut Touched) -> Result<()> {
        // Nothing to look at unless a cable changed (the pass's own test, before any op is copied).
        if !ops.iter().chain(more.iter()).any(|op| matches!(op, Op::CreateCable { .. } | Op::ModifyCable { .. })) {
            return Ok(());
        }
        loop {
            let all: Vec<Op> = ops.iter().chain(more.iter()).cloned().collect();
            let next = crate::connectivity::wire_order::screens(self.doc, &all);
            if next.is_empty() {
                return Ok(());
            }
            self.extend(next.clone(), touched)?;
            more.extend(next);
        }
    }

    /// Run the slashes pass ([`crate::connectivity::wire_order::slashes`]) over the transaction's `ops` and those of the
    /// passes before it, `more`, which its own join.
    fn slashes(&mut self, ops: &[Op], more: &mut Vec<Op>, touched: &mut Touched) -> Result<()> {
        let slashes = crate::connectivity::wire_order::slashes(self.doc, ops.iter().chain(more.iter()));
        self.extend(slashes.clone(), touched)?;
        more.extend(slashes);
        Ok(())
    }

    /// Apply the ops not applied yet, in order, adding what they touch to `touched`; the nets are
    /// settled once at the end.
    pub(super) fn apply_rest(&mut self, touched: &mut Touched) -> Result<()> {
        // Disjoint borrows: the ops stay in place, so a panic part-way still rolls them back.
        let Journal { doc, ops, applied, .. } = self;
        for op in ops.get(*applied..).unwrap_or(&[]) {
            #[cfg(test)]
            hooks::maybe_panic(*applied);
            if let Err(e) = op.apply_unsettled(doc, true) {
                crate::document::op::settle(doc);
                return Err(e);
            }
            touched.add(op);
            *applied += 1;
        }
        crate::document::op::settle(doc);
        #[cfg(test)]
        hooks::maybe_panic(*applied);
        Ok(())
    }

    /// Read `recorded` in order, each against the document as the ones before it leave it, and apply it; the nets are
    /// settled once at the end.
    fn apply_recorded(&mut self, recorded: Vec<RecordedOp>, touched: &mut Touched) -> Result<()> {
        let each = recorded.into_iter().try_for_each(|r| {
            let op = r.into_op(self.doc, OpSide::Before)?;
            self.push(op, touched)
        });
        crate::document::op::settle(self.doc);
        each
    }

    /// Append `op` and apply it, with the nets not settled.
    fn push(&mut self, op: Op, touched: &mut Touched) -> Result<()> {
        // In the journal before anything else can fail, so a panic after it still rolls it back.
        let ops = self.ops.to_mut();
        ops.truncate(self.applied);
        ops.push(op);
        if let Some(op) = ops.last() {
            op.apply_unsettled(self.doc, true)?;
            self.applied += 1;
            touched.add(op);
        }
        Ok(())
    }

    /// Keep the applied ops, and return them.
    pub(super) fn commit(mut self) -> std::borrow::Cow<'a, [Op]> {
        self.open = false;
        self.doc.conn.release();
        std::mem::take(&mut self.ops)
    }

    /// Revert the applied ops. Returns the failure, if a revert failed (the document has then
    /// been restored from the history when possible).
    pub(super) fn roll_back(&mut self) -> Option<String> {
        if !self.open {
            return None;
        }
        self.open = false;
        let ops = std::mem::take(&mut self.ops);
        let applied = ops.get(..self.applied).unwrap_or(&[]);
        self.applied = 0;
        let mut failed = None;
        for op in applied.iter().rev() {
            #[cfg(test)]
            if hooks::fail_revert() {
                failed = Some(format!("rollback of {} failed: injected", op.name()));
                break;
            }
            if let Err(e) = op.revert(self.doc) {
                failed = Some(format!("rollback of {} failed: {e}", op.name()));
                break;
            }
        }
        crate::document::op::settle(self.doc);
        self.doc.conn.take_back();
        let failed = failed?;
        let repaired = match self.history.map(restore) {
            Some(Some(mut doc)) => {
                doc.here = std::mem::take(&mut self.doc.here);
                *self.doc = doc;
                format!("{failed}; the document was rebuilt from the log")
            }
            Some(None) => {
                self.health.broken = true;
                format!("{failed}; rebuilding the document from the log failed too")
            }
            None => format!("{failed}; the document was discarded"),
        };
        self.health.diagnostics.push(repaired.clone());
        Some(repaired)
    }
}

impl Drop for Journal<'_> {
    fn drop(&mut self) {
        self.roll_back();
    }
}

/// Check the end state of a transaction that touched `touched`. Also returns a disagreement
/// between the scoped and the full check, found in verify mode, for the caller to assert on once
/// the transaction is settled.
pub(super) fn validate(doc: &Document, touched: &Touched, verify: bool) -> (Result<()>, Option<String>) {
    validate_at(doc, touched, Level::Build(verify))
}

/// [`validate`] at an explicit [`Level`].
pub(super) fn validate_at(doc: &Document, touched: &Touched, level: Level) -> (Result<()>, Option<String>) {
    let scoped = doc.check_touched(touched);
    let full = match level {
        Level::Build(verify) => crate::dev::verifying(verify),
        Level::Exactly(Check::Full) => true,
        Level::Exactly(Check::Commit) => false,
    };
    if full {
        let full = doc.check().and_then(|()| doc.check_index());
        let disagreement = (scoped.is_ok() != full.is_ok()).then(|| format!("scoped check {scoped:?} disagrees with the full check {full:?}"));
        return (full.and(scoped), disagreement);
    }
    // On failure, report the full check's first violation, so messages do not depend on which
    // objects were touched.
    (scoped.map_err(|e| doc.check().err().unwrap_or(e)), None)
}

/// Apply `ops` to `doc` in place as one transaction, then run `then`: all or nothing.
///
/// # Errors
/// The first op's precondition failure, an invariant failure of the end state, or `then`'s
/// error. On error, or if anything panics, `doc` is exactly as it was (see [`Journal`]).
pub(super) fn apply_tx(
    doc: &mut Document, ops: &[Op], verify: bool, history: Option<Committed<'_>>, health: &mut Health, then: impl FnOnce() -> Result<()>,
) -> Result<()> {
    apply_tx_at(doc, ops, Level::Build(verify), history, health, then)
}

/// [`apply_tx`] at an explicit [`Level`].
pub(super) fn apply_tx_at(
    doc: &mut Document, ops: &[Op], level: Level, history: Option<Committed<'_>>, health: &mut Health, then: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let mut journal = Journal::new(doc, ops, history, health);
    let (result, disagreement) = match journal.apply() {
        Ok(touched) => validate_at(journal.doc, &touched, level),
        Err(e) => (Err(e), None),
    };
    let result = result.and_then(|()| then());
    let rollback_failure = match result {
        Ok(()) => {
            journal.commit();
            None
        }
        Err(_) => journal.roll_back(),
    };
    // Assertions only now, with the document settled: a panic here loses nothing.
    debug_assert!(rollback_failure.is_none(), "{rollback_failure:?}");
    debug_assert!(disagreement.is_none(), "{disagreement:?}");
    result
}

/// [`apply_tx_at`] for the ops of a transaction as recorded: the ops, whole.
pub(super) fn apply_recorded_at(
    doc: &mut Document, ops: Vec<RecordedOp>, level: Level, history: Option<Committed<'_>>, health: &mut Health,
    then: impl FnOnce(&[Op]) -> Result<()>,
) -> Result<Vec<Op>> {
    let mut journal = Journal::new(doc, &[], history, health);
    let mut touched = Touched::default();
    let (result, disagreement) = match journal.apply_recorded(ops, &mut touched) {
        Ok(()) => validate_at(journal.doc, &touched, level),
        Err(e) => (Err(e), None),
    };
    let result = result.and_then(|()| then(&journal.ops));
    let (result, rollback_failure) = match result {
        Ok(()) => (Ok(journal.commit().into_owned()), None),
        Err(e) => (Err(e), journal.roll_back()),
    };
    debug_assert!(rollback_failure.is_none(), "{rollback_failure:?}");
    debug_assert!(disagreement.is_none(), "{disagreement:?}");
    result
}

/// The ops of a transaction as recorded, whole, read from `doc`, the state just after it: each op is taken back to
/// read the one before it, and `doc` is left as it was.
///
/// # Errors
/// An op that does not fit the document.
pub(super) fn read_back(doc: &mut Arc<Document>, ops: Vec<RecordedOp>, history: Option<Committed<'_>>, health: &mut Health) -> Result<Vec<Op>> {
    // The ops before the first change say all of themselves.
    let Some(first) = ops.iter().position(|o| matches!(o, RecordedOp::Change(_))) else {
        return ops.into_iter().map(|o| o.into_op(doc, OpSide::After)).collect();
    };
    let last = ops.len().saturating_sub(1);
    if first == last {
        return ops.into_iter().map(|o| o.into_op(doc, OpSide::After)).collect();
    }
    let mut journal = Journal::new(Arc::make_mut(doc), &[], history, health);
    let mut touched = Touched::default();
    let mut out = Vec::with_capacity(ops.len());
    let read = ops.into_iter().enumerate().rev().try_for_each(|(i, recorded)| {
        let op = recorded.into_op(journal.doc, OpSide::After)?;
        if i > first {
            journal.push(op.inverse(), &mut touched)?;
        }
        out.push(op);
        Ok(())
    });
    crate::document::op::settle(journal.doc);
    let failed = journal.roll_back();
    drop(journal);
    debug_assert!(failed.is_none(), "{failed:?}");
    read?;
    out.reverse();
    Ok(out)
}

/// Whether [`apply_tx_extended`] keeps the transaction (a commit) or reverts it once read (a trial).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Finish {
    Keep,
    Revert,
}

/// A pass over a transaction before it is recorded: it sees the document as the ops so far left it, and those ops, and
/// returns more ops for the same transaction.
pub type Pass<'a> = &'a dyn Fn(&Document, &[Op]) -> Vec<Op>;

/// The passes a transaction runs besides the model's own.
#[derive(Clone, Copy, Default)]
pub struct Passes<'a> {
    /// Before the rules of every edit (the wire rewrite and the others): what the edit's own ops mean, spelled out (a
    /// strip's items following its drawing).
    pub first: Option<Pass<'a>>,
    /// After them, on the document as it will be (wire numbering).
    pub last: Option<Pass<'a>>,
}

impl<'a> Passes<'a> {
    /// Only `pass`, after the rules of every edit.
    pub fn last(pass: Pass<'a>) -> Passes<'a> {
        Passes { first: None, last: Some(pass) }
    }
}

/// What a transaction is, for [`apply_tx_extended`]: an edit runs the rules of every edit; the ops of an undo or a redo
/// bring what those would add.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rules {
    Edit,
    /// The ops bring both sides' wires as they are; only what neither side could know is added
    /// ([`crate::connectivity::wire_order::merged`]).
    Merge,
    AsGiven,
}

/// [`apply_tx`] with passes: after `ops`, `passes` and the `rules` between them each see the document and
/// return more ops for the same transaction, applied before the end state is checked. Then
/// `then` reads the document as the transaction leaves it, with those extra ops; with
/// [`Finish::Revert`] the transaction is reverted afterwards, also when it succeeded. Returns the
/// extra ops and what `then` read.
pub(super) fn apply_tx_extended<R>(
    doc: &mut Document, ops: &[Op], verify: bool, history: Option<Committed<'_>>, health: &mut Health, (rules, passes): (Rules, Passes<'_>),
    then: impl FnOnce(&Document, &[Op]) -> Result<R>, finish: Finish,
) -> Result<(Vec<Op>, R)> {
    let mut journal = Journal::new(doc, ops, history, health);
    let mut touched = Touched::default();
    let mut more = Vec::new();
    let applied = journal.apply_rest(&mut touched).and_then(|()| {
        if rules == Rules::AsGiven && passes.first.is_none() && passes.last.is_none() {
            return Ok(());
        }
        let mut all = ops.to_vec();
        if let Some(first) = passes.first {
            let extra = first(journal.doc, &all);
            all.extend(extra.iter().cloned());
            journal.extend(extra, &mut touched)?;
        }
        if rules == Rules::Edit {
            let ruled = journal.edit_rules(&all, &mut touched)?;
            all.extend(ruled);
        }
        if rules == Rules::Merge {
            let extra = crate::connectivity::wire_order::merged(journal.doc, &all);
            all.extend(extra.iter().cloned());
            journal.extend(extra, &mut touched)?;
        }
        if let Some(last) = passes.last {
            let extra = last(journal.doc, &all);
            all.extend(extra.iter().cloned());
            journal.extend(extra, &mut touched)?;
        }
        more = all.split_off(ops.len());
        Ok(())
    });
    let (result, disagreement) = match applied {
        Ok(()) => validate(journal.doc, &touched, verify),
        Err(e) => (Err(e), None),
    };
    let result = result.and_then(|()| then(journal.doc, &more));
    let rollback_failure = match (&result, finish) {
        (Ok(_), Finish::Keep) => {
            journal.commit();
            None
        }
        (Ok(_), Finish::Revert) | (Err(_), _) => {
            let failed = journal.roll_back();
            drop(journal);
            failed
        }
    };
    debug_assert!(rollback_failure.is_none(), "{rollback_failure:?}");
    debug_assert!(disagreement.is_none(), "{disagreement:?}");
    match (result, rollback_failure) {
        // A trial whose revert failed and whose document could not be rebuilt from the log either.
        (Ok(_), Some(f)) if finish == Finish::Revert && health.broken => Err(ModelError::CorruptLog(format!("{f}; reopen the project"))),
        (Ok(r), _) => Ok((more, r)),
        (Err(e), _) => Err(e),
    }
}

/// Apply `ops` to `doc` in place, check the end state as [`apply_tx`] does, run `read` on it, and
/// always roll back (also when `read` panics: the [`Journal`] reverts on drop). Returns `read`'s
/// result and, apart from the result, any rollback failure (the document has then been restored
/// from `history` when possible).
pub(super) fn applied_then_reverted<R>(
    doc: &mut Document, ops: &[Op], verify: bool, history: Option<Committed<'_>>, health: &mut Health, read: impl FnOnce(&Document, &[Op]) -> R,
) -> (Result<R>, Option<String>) {
    let mut journal = Journal::new(doc, ops, history, health);
    let mut touched = Touched::default();
    // As a commit does: the wires of the nets whose points changed follow.
    let mut rewritten = Vec::new();
    let applied = journal.apply_rest(&mut touched).and_then(|()| {
        rewritten = crate::connectivity::wire_order::rewrite(journal.doc, ops);
        journal.extend(rewritten.clone(), &mut touched)?;
        let cores = crate::connectivity::wire_order::cores(journal.doc, ops);
        journal.extend(cores.clone(), &mut touched)?;
        let mut all: Vec<Op> = rewritten.iter().cloned().chain(cores).collect();
        journal.screens(ops, &mut all, &mut touched)?;
        journal.slashes(ops, &mut all, &mut touched)?;
        let unlinked = crate::connectivity::wire_order::unlinked_symbols(journal.doc, ops);
        journal.extend(unlinked, &mut touched)
    });
    let (checked, disagreement) = match applied {
        Ok(()) => validate(journal.doc, &touched, verify),
        Err(e) => (Err(e), None),
    };
    let result = checked.map(|()| read(journal.doc, &rewritten));
    let rollback_failure = journal.roll_back();
    drop(journal);
    // Assertions only now, with the document settled: a panic here loses nothing.
    debug_assert!(rollback_failure.is_none(), "{rollback_failure:?}");
    debug_assert!(disagreement.is_none(), "{disagreement:?}");
    (result, rollback_failure)
}

impl Document {
    /// Run `read` on the document as it would be after `ops`, without copying it and without
    /// keeping the change.
    ///
    /// # Semantics
    /// The ops are applied in place, in order, and the end state is checked exactly as
    /// [`Ledger::commit`] checks it (only where the ops touched the document; in verify mode also
    /// in full). Only if that succeeds does `read` run, on the changed document. Afterwards the
    /// ops are always reverted in reverse order, leaving the document, its indexes and
    /// everything `==` compares exactly as they were, also when `read` panics (the rollback
    /// journal reverts on unwinding). The cost follows the size of `ops`, not of the document.
    ///
    /// # Errors
    /// The first op's precondition failure or the end state's invariant failure, with the same
    /// error [`Ledger::commit`] would report; `read` has then not run. In the never expected case
    /// that reverting an op fails, [`ModelError::Invariant`] says so: the document may then no
    /// longer be valid and should be discarded.
    ///
    /// # Example
    /// ```rust
    /// use ecad_model::{Document, Op, Page, PageId};
    /// let mut doc = Document::default();
    /// let add = vec![Op::AddPage { id: PageId(1), page: Page::titled("1").unwrap(), index: 0 }];
    /// let pages = doc.with_applied(&add, |d| d.pages().len()).unwrap();
    /// assert_eq!(pages, 1);
    /// assert!(doc.pages().is_empty()); // reverted
    /// ```
    pub fn with_applied<R>(&mut self, ops: &[Op], read: impl FnOnce(&Document) -> R) -> Result<R> {
        let (result, failure) = applied_then_reverted(self, ops, false, None, &mut Health::default(), |d, _| read(d));
        match failure {
            Some(f) => Err(ModelError::Invariant(format!("{f}: the document may no longer be valid"))),
            None => result,
        }
    }
}

/// [`apply_tx`] for a scratch document that the caller discards on error.
pub(super) fn apply_scratch(doc: &mut Document, ops: &[Op], verify: bool) -> Result<()> {
    apply_tx(doc, ops, verify, None, &mut Health::default(), || Ok(()))
}

/// A named version must name a transaction before the one naming it (0 is the empty project), so
/// [`Ledger::state_at`] can always resolve it.
pub(super) fn check_bookmarks(ops: &[Op], seq: u64) -> Result<()> {
    for op in ops {
        if let Op::NameVersion { name, at, .. } = op
            && *at >= seq
        {
            return Err(ModelError::Invariant(format!("version {name:?} names transaction {at}, which does not precede transaction {seq}")));
        }
    }
    Ok(())
}

pub(super) fn inverse_ops(ops: &[Op]) -> Vec<Op> {
    ops.iter().rev().map(Op::inverse).collect()
}

/// Test-only fault injection.
#[cfg(test)]
pub(super) mod hooks {
    use std::cell::Cell;

    thread_local! {
        /// Panic when this many ops of a transaction have been applied.
        pub(crate) static PANIC_AT: Cell<Option<usize>> = const { Cell::new(None) };
        /// Treat every revert as failed.
        pub(crate) static FAIL_REVERT: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn maybe_panic(applied: usize) {
        if PANIC_AT.with(Cell::get) == Some(applied) {
            std::panic::resume_unwind(Box::new("injected panic"));
        }
    }

    pub(super) fn fail_revert() -> bool {
        FAIL_REVERT.with(Cell::get)
    }
}
