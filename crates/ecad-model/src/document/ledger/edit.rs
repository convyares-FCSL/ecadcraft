//! Changing a ledger: preview, commit, undo, redo, and the states in its past.

use crate::Document;
use crate::document::op::Op;
use crate::error::{ModelError, Result};
use crate::naming::id::TxId;

use super::*;

impl Ledger {
    /// The document after `ops`, without committing anything.
    ///
    /// # Semantics
    /// Works on a copy of the document (a preview is a second document by nature); the live
    /// document is not touched.
    ///
    /// # Errors
    /// Precondition or invariant failures, exactly as [`Ledger::commit`] would report them.
    pub fn preview(&self, ops: &[Op]) -> Result<Document> {
        let mut next = self.document().clone();
        apply_scratch(&mut next, ops, self.verify)?;
        Ok(next)
    }

    /// Run `read` on the document as it would be after `ops`, without copying it and without
    /// committing anything: [`Document::with_applied`] on the live document, in this ledger's
    /// verify mode.
    ///
    /// # Semantics
    /// The document, its indexes and the log are left exactly as they were, also when `read`
    /// panics. In the never expected case that reverting an op fails, the document is rebuilt by
    /// replaying the log, as for a failed commit, and [`Ledger::diagnostics`] records it.
    ///
    /// # Errors
    /// Precondition or invariant failures, exactly as [`Ledger::commit`] would report them (then
    /// `read` has not run). [`ModelError::CorruptLog`] when a revert failed and replaying the log
    /// could not restore the document either, from this call on, as commits are refused then.
    pub fn with_applied<R>(&mut self, ops: &[Op], read: impl FnOnce(&Document) -> R) -> Result<R> {
        self.with_applied_and_rewrite(ops, |d, _| read(d))
    }

    /// [`Ledger::with_applied`], also handing `read` the wire rewrite a commit of `ops` adds
    /// ([`crate::connectivity::wire_order::rewrite`]): the document `read` sees has it applied. A caller that
    /// commits those ops with its own ops leaves the commit's rewrite nothing to do.
    ///
    /// # Errors
    /// As [`Ledger::with_applied`].
    pub fn with_applied_and_rewrite<R>(&mut self, ops: &[Op], read: impl FnOnce(&Document, &[Op]) -> R) -> Result<R> {
        if self.health.broken {
            return Err(ModelError::CorruptLog("the document could not be restored after a failed rollback; reopen the project".into()));
        }
        let committed = Committed { log: &self.log, base: self.base, history: self.history.as_ref() };
        let (result, failure) = applied_then_reverted(Arc::make_mut(&mut self.doc), ops, self.verify, Some(committed), &mut self.health, read);
        match failure {
            // The revert failed and replaying the log could not restore the document either.
            Some(f) if self.health.broken => Err(ModelError::CorruptLog(format!("{f}; reopen the project"))),
            _ => result,
        }
    }

    /// Validate and append an edit.
    ///
    /// # Errors
    /// [`ModelError::Empty`] for no ops; [`ModelError::Label`] for a label that is empty, longer
    /// than [`MAX_TX_LABEL`] or holds a hidden character; precondition or
    /// invariant failures. On error nothing changes.
    pub fn commit(&mut self, author: Author, label: &str, ops: Vec<Op>) -> Result<TxId> {
        self.commit_at(author, label, ops, None)
    }

    /// [`Ledger::commit`] with a wall-clock time.
    ///
    /// # Errors
    /// As [`Ledger::commit`].
    pub fn commit_at(&mut self, author: Author, label: &str, ops: Vec<Op>, time_ms: Option<u64>) -> Result<TxId> {
        self.commit_extended(author, label, ops, time_ms, Passes::default())
    }

    /// [`Ledger::commit_at`] with passes that extend the transaction (a strip's items following its drawing, wire
    /// numbering): after `ops` are applied, the first pass, the rules of every edit (the wire rewrite,
    /// [`crate::connectivity::wire_order::rewrite`]) and the last pass in turn see the document as those before left it
    /// (no copy), with every op so far, and return more ops, recorded in the same transaction after `ops`, so one undo
    /// undoes all.
    ///
    /// # Errors
    /// As [`Ledger::commit`]; the extra ops are checked like any other.
    pub fn commit_extended(&mut self, author: Author, label: &str, ops: Vec<Op>, time_ms: Option<u64>, passes: Passes<'_>) -> Result<TxId> {
        self.commit_new(TxKind::Edit, author, label, ops, time_ms, passes)
    }

    /// Commit a Restore: `ops`, the difference between the project now and at an earlier point, as one transaction of kind
    /// [`TxKind::Restore`], otherwise as [`Ledger::commit_extended`]. The nets are compared with a fresh build afterwards,
    /// as after a merge.
    ///
    /// # Errors
    /// As [`Ledger::commit`].
    pub fn commit_restore(&mut self, author: Author, label: &str, ops: Vec<Op>, time_ms: Option<u64>, passes: Passes<'_>) -> Result<TxId> {
        let id = self.commit_new(TxKind::Restore, author, label, ops, time_ms, passes)?;
        self.renew_nets("a Restore");
        Ok(id)
    }

    /// [`Ledger::commit_extended`], recorded as `kind`.
    fn commit_new(&mut self, kind: TxKind, author: Author, label: &str, ops: Vec<Op>, time_ms: Option<u64>, passes: Passes<'_>) -> Result<TxId> {
        let (label, seq) = self.admit_edit(label, &ops)?;
        crate::dev::note_commit(seq);
        let stacks = &self.stacks;
        let committed = Committed { log: &self.log, base: self.base, history: self.history.as_ref() };
        let admit = |_: &Document, _: &[Op]| stacks.admit_kind(kind, "the new transaction");
        let (more, ()) = apply_tx_extended(
            Arc::make_mut(&mut self.doc),
            &ops,
            self.verify,
            Some(committed),
            &mut self.health,
            (Rules::Edit, passes),
            admit,
            Finish::Keep,
        )?;
        let mut ops = ops;
        ops.extend(more);
        let id: TxId = self.ids.fresh();
        let tx = Transaction { id, seq, author, label, kind, time_ms, ops };
        self.stacks.push(&tx);
        self.log.push(tx);
        self.after_append();
        Ok(id)
    }

    /// What [`Ledger::commit_extended`] would record for `ops`, without recording it: every check
    /// the commit makes, the same passes extending the transaction, and `read` on the document as
    /// the transaction would leave it, given every op it would record (`ops`, then the passes').
    /// Returns those ops and what `read` gave.
    ///
    /// # Semantics
    /// The document, its indexes, the log and the undo stacks are left as they were, also when
    /// `read` panics. A trial and the commit of the same `ops` on the same ledger record the same
    /// ops and refuse alike, in the same words.
    ///
    /// # Errors
    /// As [`Ledger::commit_extended`] (then `read` has not run). [`ModelError::CorruptLog`] when
    /// reverting the trial failed and the document could not be rebuilt from the log either.
    pub fn trial<R>(&mut self, label: &str, ops: &[Op], passes: Passes<'_>, read: impl FnOnce(&Document, &[Op]) -> R) -> Result<(Vec<Op>, R)> {
        self.admit_edit(label, ops)?;
        let kind = TxKind::Edit;
        let stacks = &self.stacks;
        let committed = Committed { log: &self.log, base: self.base, history: self.history.as_ref() };
        let then = |doc: &Document, more: &[Op]| {
            stacks.admit_kind(kind, "the new transaction")?;
            let all: Vec<Op> = ops.iter().chain(more).cloned().collect();
            let r = read(doc, &all);
            Ok((all, r))
        };
        let (_, (all, r)) = apply_tx_extended(
            Arc::make_mut(&mut self.doc),
            ops,
            self.verify,
            Some(committed),
            &mut self.health,
            (Rules::Edit, passes),
            then,
            Finish::Revert,
        )?;
        Ok((all, r))
    }

    /// The checks every edit passes before its ops are applied: some ops, a valid label, a
    /// ledger that can still record, and bookmarks that name earlier transactions. Returns the
    /// label and the sequence number the edit would get.
    fn admit_edit(&self, label: &str, ops: &[Op]) -> Result<(TxLabel, u64)> {
        if ops.is_empty() {
            return Err(ModelError::Empty);
        }
        let label = TxLabel::new(label).map_err(ModelError::Label)?;
        if self.health.broken {
            return Err(ModelError::CorruptLog("the document could not be restored after a failed rollback; reopen the project".into()));
        }
        let seq = self.next_seq()?;
        check_bookmarks(ops, seq)?;
        Ok((label, seq))
    }

    /// Commit a merge: `ops` as one transaction of kind [`TxKind::Merge`],
    /// checked like any edit. A merge may have no ops (the target's side kept for every
    /// conflict): it is still recorded, so the next merge compares against it.
    ///
    /// # Semantics
    /// `passes` extend it as they do an edit ([`Ledger::commit_extended`]); the wire rewrite does not run, a merge
    /// brings both sides' wires as they are.
    ///
    /// The nets are compared with a fresh build afterwards, in every build of the program, and built again if the
    /// kept ones are wrong ([`Ledger::nets_renewed`]): a merge joins in one step what was drawn apart.
    ///
    /// # Errors
    /// As [`Ledger::commit`].
    pub fn commit_merge(
        &mut self, author: Author, label: &str, kind: TxKind, ops: Vec<Op>, time_ms: Option<u64>, passes: Passes<'_>,
    ) -> Result<TxId> {
        if !matches!(kind, TxKind::Merge { .. }) {
            return Err(ModelError::Precondition("a merge must be recorded as a merge".into()));
        }
        let label = TxLabel::new(label).map_err(ModelError::Label)?;
        let id = self.append(author, label, kind, ops, time_ms, passes)?;
        self.renew_nets("a merge");
        Ok(id)
    }

    /// Compare the kept nets with a fresh build after `what`, and keep the fresh ones when they differ
    /// ([`Ledger::nets_renewed`]). For a step that writes the difference of two states, not one edit: a merge, a Restore,
    /// and an undo or redo of either. Nothing is built when the last step changed nothing the nets are built from.
    pub(super) fn renew_nets(&mut self, what: &str) {
        self.renew_nets_after(what, self.log.len().saturating_sub(1));
    }

    /// [`Ledger::renew_nets`] after the steps of the log from place `from` on.
    pub(super) fn renew_nets_after(&mut self, what: &str, from: usize) {
        let steps = self.log.get(from..).unwrap_or_default();
        if !steps.iter().flat_map(|t| &t.ops).any(crate::connectivity::Connectivity::reads) {
            return;
        }
        self.health.nets_compared = self.health.nets_compared.saturating_add(1);
        if Arc::make_mut(&mut self.doc).renew_nets() {
            self.health.nets_renewed = self.health.nets_renewed.saturating_add(1);
            self.health.diagnostics.push(format!("the kept nets were wrong after {what} (step {}); they were built again", self.head()));
        }
    }

    pub(super) fn append(
        &mut self, author: Author, label: TxLabel, kind: TxKind, ops: Vec<Op>, time_ms: Option<u64>, passes: Passes<'_>,
    ) -> Result<TxId> {
        if self.health.broken {
            return Err(ModelError::CorruptLog("the document could not be restored after a failed rollback; reopen the project".into()));
        }
        let seq = self.next_seq()?;
        crate::dev::note_commit(seq);
        check_bookmarks(&ops, seq)?;
        // Not refused through undo/redo (their target is the stack top); kept so a bad kind can
        // never be recorded.
        let stacks = &self.stacks;
        let committed = Committed { log: &self.log, base: self.base, history: self.history.as_ref() };
        let admit = |_: &Document, _: &[Op]| stacks.admit_kind(kind, "the new transaction");
        let (more, ()) = apply_tx_extended(
            Arc::make_mut(&mut self.doc),
            &ops,
            self.verify,
            Some(committed),
            &mut self.health,
            (Rules::AsGiven, passes),
            admit,
            Finish::Keep,
        )?;
        let mut ops = ops;
        ops.extend(more);
        let id: TxId = self.ids.fresh();
        let tx = Transaction { id, seq, author, label, kind, time_ms, ops };
        self.stacks.push(&tx);
        self.log.push(tx);
        self.after_append();
        Ok(id)
    }

    /// After a transaction is appended: undo or redo may have exposed a top before the base, or
    /// emptied what the snapshot recorded. Read it now, so labels and the next step never wait on
    /// the store. A failure is reported here, and retried by the step.
    pub(super) fn after_append(&mut self) {
        let read = if self.stacks.top_hidden() { self.rebuild_stacks() } else { self.load_tops() };
        if let Err(e) = read {
            self.health.diagnostics.push(format!("could not read an older step for undo or redo: {e}"));
        }
    }

    /// The transaction on top of `stack`, if held in memory.
    pub(super) fn top(&self, stack: &[(u64, TxId)]) -> Option<&Transaction> {
        stack.last().and_then(|(seq, _)| self.tx(*seq))
    }

    /// The step [`Ledger::undo`] would undo, when held in memory (undoing a merge
    /// asks first).
    pub fn undo_top(&self) -> Option<&Transaction> {
        self.top(&self.stacks.undo)
    }

    /// The undo held by the step [`Ledger::redo`] would redo, when held in memory (an
    /// agent redoes only its own undos).
    pub fn redo_top(&self) -> Option<&Transaction> {
        self.top(&self.stacks.redo)
    }

    /// The steps [`Ledger::undo`] would take back, oldest first (`(seq, id)`; the last is the next
    /// one). Only the entries known in memory: a snapshot's older entries may not be read yet
    /// (Undo session looks only at an agent session's recent steps).
    pub fn undo_stack(&self) -> &[(u64, TxId)] {
        &self.stacks.undo
    }

    /// Label of the step [`Ledger::undo`] would undo.
    pub fn undo_label(&self) -> Option<&str> {
        self.top(&self.stacks.undo).map(|t| t.label.as_str())
    }

    /// Label of the step [`Ledger::redo`] would redo.
    pub fn redo_label(&self) -> Option<&str> {
        self.top(&self.stacks.redo).map(|t| t.label.as_str())
    }

    /// The top of the undo (or redo) stack, read from the history first if it lies before the
    /// base and was not read yet (a failed earlier read is retried here).
    pub(super) fn ensure_top(&mut self, undo: bool, nothing: &'static str) -> Result<&Transaction> {
        if self.stacks.top_hidden() {
            self.rebuild_stacks()?;
        }
        let empty = if undo { self.stacks.undo.is_empty() } else { self.stacks.redo.is_empty() };
        if empty {
            return Err(ModelError::NothingTo(nothing));
        }
        self.load_tops()?;
        let stack = if undo { &self.stacks.undo } else { &self.stacks.redo };
        self.top(stack).ok_or(ModelError::NothingTo(nothing))
    }

    /// Append the inverse of the latest effective step.
    ///
    /// # Errors
    /// [`ModelError::NothingTo`] when there is nothing to undo.
    pub fn undo(&mut self, author: Author) -> Result<TxId> {
        self.undo_at(author, None)
    }

    /// [`Ledger::undo`] with a wall-clock time.
    ///
    /// # Errors
    /// As [`Ledger::undo`]; [`ModelError::CorruptLog`] when the step lies before the base and
    /// could not be read.
    pub fn undo_at(&mut self, author: Author, time_ms: Option<u64>) -> Result<TxId> {
        self.invert(true, author, time_ms)
    }

    /// The ops [`Ledger::undo_at`] would apply now (the inverse of the transaction it undoes), or
    /// `None` when there is nothing to undo. Reads only.
    pub fn undo_ops(&self) -> Option<Vec<Op>> {
        self.top(&self.stacks.undo).map(|t| inverse_ops(&t.ops))
    }

    /// The ops [`Ledger::redo_at`] would apply now, or `None` when there is nothing to redo.
    pub fn redo_ops(&self) -> Option<Vec<Op>> {
        self.top(&self.stacks.redo).map(|t| inverse_ops(&t.ops))
    }

    /// Append the inverse of the latest undo.
    ///
    /// # Errors
    /// [`ModelError::NothingTo`] when there is nothing to redo.
    pub fn redo(&mut self, author: Author) -> Result<TxId> {
        self.redo_at(author, None)
    }

    /// [`Ledger::redo`] with a wall-clock time.
    ///
    /// # Errors
    /// As [`Ledger::redo`].
    pub fn redo_at(&mut self, author: Author, time_ms: Option<u64>) -> Result<TxId> {
        self.invert(false, author, time_ms)
    }

    /// Append the inverse of the top of the undo stack (or of the redo stack).
    fn invert(&mut self, undo: bool, author: Author, time_ms: Option<u64>) -> Result<TxId> {
        let target = self.ensure_top(undo, if undo { "nothing to undo" } else { "nothing to redo" })?;
        let (of, seq, label, ops) = (target.id, target.seq, target.label.clone(), inverse_ops(&target.ops));
        let kind = if undo { TxKind::Undo { of } } else { TxKind::Redo { of } };
        // One that cannot be read counts as the difference of two states: the nets are only compared once more.
        let one_edit = self.tx(seq).is_some_and(|t| matches!(self.first_kind(t), Ok(TxKind::Edit)));
        let id = self.append(author, label, kind, ops, time_ms, Passes::default())?;
        if !one_edit {
            self.renew_nets(if undo { "an undo" } else { "a redo" });
        }
        Ok(id)
    }

    /// The kind of the change `t` is about: its own, or for an undo or a redo that of the edit, Restore or merge it takes
    /// back or makes again, followed through the steps it inverts.
    ///
    /// # Errors
    /// A step before the base could not be read, or the history does not hold the one inverted.
    pub fn first_kind(&self, t: &Transaction) -> Result<TxKind> {
        let (mut kind, mut seq) = (t.kind, t.seq);
        while let TxKind::Undo { of } | TxKind::Redo { of } = kind {
            (kind, seq) = self.before(seq, of)?;
        }
        Ok(kind)
    }

    /// The kind and place of transaction `id`, looked for backwards from the one before `seq`: in memory, then in the
    /// history before the base.
    fn before(&self, seq: u64, id: TxId) -> Result<(TxKind, u64)> {
        /// How many transactions are read from the history at a time.
        const READ: u64 = 64;
        let of = |t: &Transaction| (t.kind, t.seq);
        let held = self.log.iter().rev().skip_while(|t| t.seq >= seq).chain(self.older.values());
        if let Some(t) = held.into_iter().find(|t| t.id == id && t.seq < seq) {
            return Ok(of(t));
        }
        let mut to = self.base.min(seq.saturating_sub(1));
        while let (Some(h), true) = (&self.history, to > 0) {
            let from = to.saturating_sub(READ - 1).max(1);
            if let Some(t) = h.transactions(from, to)?.iter().find(|t| t.id == id) {
                return Ok(of(t));
            }
            to = from.saturating_sub(1);
        }
        Err(ModelError::CorruptLog(format!("the history holds no transaction {id} before {seq}")))
    }

    /// Reconstruct the document as it was after transaction `seq`, separately from the live
    /// state (which is not touched).
    ///
    /// # Semantics
    /// From the root, replaying the log, when the base is 0. Otherwise a point at or after the
    /// base is reached by undoing the later transactions on a copy of the live document, and a
    /// point before it is read from the history (its nearest snapshot and the rows after it).
    ///
    /// # Errors
    /// [`ModelError::Precondition`] when `seq` is past the head; replay or store failures.
    pub fn state_at(&self, seq: u64) -> Result<Document> {
        if seq > self.head() {
            return Err(ModelError::Precondition(format!("sequence {seq} is past the head {}", self.head())));
        }
        // From the root only when nothing precedes the log: a branch's ledger based at its `seq` 0
        // starts from its parent's state, which its history gives.
        if self.base == 0 && self.history.is_none() {
            let mut doc = Document::default();
            for tx in self.log.iter().take(usize::try_from(seq).unwrap_or(usize::MAX)) {
                apply_scratch(&mut doc, &tx.ops, self.verify)?;
            }
            return Ok(doc);
        }
        if seq < self.base {
            let h = self
                .history
                .as_ref()
                .ok_or_else(|| ModelError::CorruptLog(format!("transaction {seq} is before the base and there is no history")))?;
            return h.state_at(seq);
        }
        let mut doc = self.document().clone();
        for tx in self.log.iter().rev().take_while(|t| t.seq > seq) {
            apply_scratch(&mut doc, &inverse_ops(&tx.ops), self.verify)?;
        }
        Ok(doc)
    }

    /// Replay the log from the root (or, for a ledger with a base, from the state the history
    /// gives at the base) into a fresh document and compare it with the live one.
    ///
    /// # Errors
    /// Replay failures.
    pub fn replay_matches(&self) -> Result<bool> {
        let mut doc = match (&self.history, self.base) {
            (Some(h), base) => h.state_at(base)?,
            (None, 0) => Document::default(),
            (None, base) => {
                return Err(ModelError::CorruptLog(format!("the state at {base} cannot be read: no history")));
            }
        };
        for tx in &self.log {
            apply_scratch(&mut doc, &tx.ops, self.verify)?;
        }
        Ok(doc == *self.doc)
    }
}
