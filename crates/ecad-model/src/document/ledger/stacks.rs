//! The undo and redo stacks derived from the log.

use std::collections::BTreeMap;

use crate::error::{ModelError, Result};
use crate::naming::id::TxId;

use super::*;

/// The derived undo/redo stacks: the `seq` and ID of each entry, so that admitting a step never
/// needs the transaction itself (which may lie before the ledger's base).
#[derive(Debug, Clone, Default)]
pub(super) struct Stacks {
    pub(super) undo: Vec<(u64, TxId)>,
    pub(super) redo: Vec<(u64, TxId)>,
    /// Entries below the visible ones that a snapshot did not record (a snapshot
    /// keeps the top of each stack and its depth). They are read once, from the history, when
    /// undo or redo first reaches them ([`Ledger::rebuild_stacks`]).
    pub(super) undo_hidden: u64,
    pub(super) redo_hidden: u64,
    /// How many entries of the base's stacks (from their tops) have been read so far.
    pub(super) undo_known: u64,
    pub(super) redo_known: u64,
    /// For each undo and redo pushed: the place of the step it is about, followed through the undos and redos between
    /// them that were pushed as well. An edit, a Restore or a merge, or a step from before the base.
    pub(super) about: BTreeMap<u64, u64>,
}

/// How many stack entries are read from the history at a time, when undo or redo reaches below
/// what is held (the cap a snapshot records).
pub(super) const STACK_READ: u64 = 1_024;

impl Stacks {
    /// Whether `kind` would pop a stack whose visible part is empty but which has hidden entries.
    pub(super) fn needs_full(&self, kind: TxKind) -> bool {
        match kind {
            TxKind::Edit | TxKind::Restore | TxKind::Merge { .. } => false,
            TxKind::Undo { .. } => self.undo.is_empty() && self.undo_hidden > 0,
            TxKind::Redo { .. } => self.redo.is_empty() && self.redo_hidden > 0,
        }
    }

    /// Whether either stack's visible part is empty while it has hidden entries.
    pub(super) fn top_hidden(&self) -> bool {
        (self.undo.is_empty() && self.undo_hidden > 0) || (self.redo.is_empty() && self.redo_hidden > 0)
    }
    /// Whether transaction `id`, of `kind`, may follow the entries already pushed.
    pub(super) fn admit_kind(&self, kind: TxKind, id: impl std::fmt::Display) -> Result<()> {
        let top = |stack: &Vec<(u64, TxId)>| stack.last().map(|(_, t)| *t);
        match kind {
            TxKind::Edit | TxKind::Restore | TxKind::Merge { .. } => Ok(()),
            TxKind::Undo { of } if top(&self.undo) != Some(of) => Err(ModelError::CorruptLog(format!("undo {id} does not undo the latest step"))),
            TxKind::Redo { of } if top(&self.redo) != Some(of) => Err(ModelError::CorruptLog(format!("redo {id} does not redo the latest undo"))),
            TxKind::Undo { .. } | TxKind::Redo { .. } => Ok(()),
        }
    }

    /// Whether `tx` may follow the entries already pushed.
    pub(super) fn admit(&self, tx: &Transaction) -> Result<()> {
        self.admit_kind(tx.kind, tx.id)
    }

    /// Account for `tx`, after [`Stacks::admit`] accepted it.
    pub(super) fn push(&mut self, tx: &Transaction) {
        self.push_kind(tx.kind, (tx.seq, tx.id));
    }

    /// [`Stacks::push`] for the transaction `entry` (its `seq` and ID), of `kind`.
    fn push_kind(&mut self, kind: TxKind, entry: (u64, TxId)) {
        match kind {
            TxKind::Edit | TxKind::Restore | TxKind::Merge { .. } => {
                self.undo.push(entry);
                self.redo.clear();
                self.redo_hidden = 0;
            }
            TxKind::Undo { .. } => {
                let of = self.undo.pop();
                self.note_about(entry.0, of);
                self.redo.push(entry);
            }
            TxKind::Redo { .. } => {
                let of = self.redo.pop();
                self.note_about(entry.0, of);
                self.undo.push(entry);
            }
        }
    }

    /// Record that step `seq` inverts `of`, the entry it took off a stack.
    fn note_about(&mut self, seq: u64, of: Option<(u64, TxId)>) {
        if let Some((of, _)) = of {
            let first = self.about.get(&of).copied().unwrap_or(of);
            self.about.insert(seq, first);
        }
    }
}

/// The kinds of the steps before the base, read backwards from it only as far as they were asked for, and each once.
#[derive(Debug, Default)]
pub(super) struct Earlier {
    /// The place and kind of each step read. An undo or a redo whose first step was found has that one's kind.
    kinds: BTreeMap<TxId, (u64, TxKind)>,
    /// The oldest place read.
    from: Option<u64>,
}

impl Earlier {
    /// The kind of step `id`, which comes before place `before`; for an undo or a redo that of the edit, Restore or merge
    /// it is about.
    ///
    /// # Errors
    /// The history could not be read, or does not hold a step before the one that inverts it.
    pub(super) fn first_kind(&mut self, h: &dyn History, base: u64, mut before: u64, id: TxId) -> Result<TxKind> {
        let mut at = id;
        loop {
            let Some(&(seq, kind)) = self.kinds.get(&at) else {
                if !self.read_on(h, base)? {
                    return Err(ModelError::CorruptLog(format!("the history holds no transaction {at} before {before}")));
                }
                continue;
            };
            if seq >= before {
                return Err(ModelError::CorruptLog(format!("transaction {at} is at {seq}, not before {before}, which inverts it")));
            }
            before = seq;
            match kind {
                TxKind::Undo { of } | TxKind::Redo { of } => at = of,
                TxKind::Edit | TxKind::Restore | TxKind::Merge { .. } => {
                    if let Some(asked) = self.kinds.get_mut(&id) {
                        asked.1 = kind;
                    }
                    return Ok(kind);
                }
            }
        }
    }

    /// Read the next older steps; `false` at the start of the history.
    fn read_on(&mut self, h: &dyn History, base: u64) -> Result<bool> {
        /// How many transactions are read from the history at a time: 1 to 64, 65 to 128 and so on, as the project file packs
        /// its old steps, so that each pack is unpacked once.
        const READ: u64 = 64;
        let to = self.from.map_or(base, |from| from.saturating_sub(1));
        if to == 0 {
            return Ok(false);
        }
        let from = (to - 1) / READ * READ + 1;
        self.kinds.extend(h.transactions(from, to)?.iter().map(|t| (t.id, (t.seq, t.kind))));
        self.from = Some(from);
        Ok(true)
    }
}

pub(super) fn stacks(log: &[Transaction]) -> Result<Stacks> {
    let mut s = Stacks::default();
    for tx in log {
        s.admit(tx)?;
        s.push(tx);
    }
    Ok(s)
}

/// The whole undo and redo stacks after transaction `seq`, from the kinds of every transaction
/// up to it.
pub(super) fn stacks_from<H: History + ?Sized>(h: &H, seq: u64) -> Result<(Vec<(u64, TxId)>, Vec<(u64, TxId)>)> {
    {
        let mut s = Stacks::default();
        let mut from = 1;
        while from <= seq {
            let to = seq.min(from.saturating_add(4_095));
            for tx in h.transactions(from, to)? {
                s.admit_kind(tx.kind, tx.id)?;
                s.push_kind(tx.kind, (tx.seq, tx.id));
            }
            let Some(next) = to.checked_add(1) else { break };
            from = next;
        }
        Ok((s.undo, s.redo))
    }
}
