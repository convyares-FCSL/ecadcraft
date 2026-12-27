//! Saving: the pending transactions, their merges, snapshots and stacks, in one write transaction.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ecad_model::{Document, History, Ledger, ModelError, Op, PointName, Rev, Transaction, TxId, TxKind};
use serde_json::json;

use super::lineage::{StackState, encode_tx, line_high, lineage};
use super::report::{BranchError, SaveError, Saved};
use super::{MergeFollow, MergeIndex, Project, Snap};
use crate::FileError;
use crate::batch::Row;
use crate::chain::Hash;
use crate::chunks::{self, Dirty, ModelMeta};
use crate::compact::Names;
use crate::schema::{
    BranchId, BranchRecord, BranchStatus, Cache, MergeRow, Merged, Point, Release, RowKind, STACK_CAP, SnapshotRef, VersionRecord, asset_hash,
    auto_name,
};
use crate::store::{Reader, Store};
use ecad_model::naming::tag::HighWater;

/// The assets `txs` name that `has` does not hold yet, from the bytes the ledger kept this session or its
/// history's store. A picture (an image's bytes, a part view) that is lost, here and in the file, is passed
/// over: the rest of the project still saves.
///
/// # Errors
/// A background drawing neither kept nor stored ([`FileError::MissingAsset`]); the engine failed.
pub(crate) fn asset_rows(
    has: impl Fn(&Hash) -> Result<bool, crate::store::StoreError>, ledger: &Ledger, txs: &[Transaction],
) -> Result<Vec<Row>, SaveError> {
    let mut rows = Vec::new();
    let mut named = BTreeSet::new();
    for op in txs.iter().flat_map(|t| t.ops.iter()) {
        let pictures = op.pictures();
        for hash in op.assets() {
            if !named.insert(hash.0) || has(&hash.0)? {
                continue;
            }
            let found = ledger.asset(&hash);
            if pictures.contains(&hash) {
                rows.extend(found.filter(|a| asset_hash(&a.bytes) == hash.0).map(|asset| Row::Asset { hash: hash.0, asset }));
            } else {
                let asset = found.ok_or_else(|| SaveError::Encode(FileError::MissingAsset(hash.hex())))?;
                rows.push(Row::Asset { hash: hash.0, asset });
            }
        }
    }
    Ok(rows)
}

/// A save made and not written yet ([`Project::prepare_save`]). It holds no part of the project or its ledger, so
/// it is written on any thread ([`Prepared::write`]) while both go on changing.
#[derive(Debug)]
pub struct Prepared {
    store: Arc<Store>,
    branch: BranchId,
    /// The branch head the rows follow.
    after: (u64, Hash),
    rows: Vec<Row>,
    saved: Saved,
    next: Next,
}

/// What the project knows of its file once the save is in it.
#[derive(Debug)]
struct Next {
    rec: BranchRecord,
    head: (u64, Hash),
    names: Names,
    snap: Snap,
    cache: Cache,
    txs: Vec<TxId>,
    reopened: BTreeMap<u64, BranchId>,
}

/// A save that is in the file, to be told to the project ([`Project::finish_save`]).
#[derive(Debug)]
pub struct Written {
    saved: Saved,
    next: Next,
}

// A save is written on a thread of its own.
const _: fn() = || {
    fn send<T: Send>() {}
    send::<Prepared>();
    send::<Written>();
};

impl Prepared {
    /// The branch head the file has once this is written.
    pub(crate) fn head(&self) -> (u64, Hash) {
        self.next.head
    }

    /// Write the save in one write transaction, durable when this returns.
    ///
    /// # Errors
    /// [`SaveError`]; the file is then as it was.
    pub fn write(self) -> Result<Written, SaveError> {
        let Prepared { store, branch, after: (head, chain), rows, mut saved, next } = self;
        let mut w = store.writer()?;
        // Another writer cannot exist (locks); check anyway, inside this write transaction: one
        // row read.
        match w.branch(branch)? {
            Some(b) if b.head.seq == head && b.head.hash().ok() == Some(chain) => {}
            Some(b) => return Err(SaveError::ExternalChange(format!("the branch head is now {}", b.head.seq))),
            None => return Err(SaveError::ExternalChange("the branch is gone".into())),
        }
        crate::batch::put_all(rows, &mut w, &mut saved)?;
        w.commit()?;
        Ok(Written { saved, next })
    }
}

impl Project {
    /// Save the transactions after the file's head, with the snapshots of any
    /// versions they name and an automatic snapshot when due, in one write transaction. On
    /// success the ledger is marked persisted.
    ///
    /// # Errors
    /// [`SaveError`]; the file and the ledger are then unchanged.
    pub fn save(&mut self, ledger: &mut Ledger) -> Result<Saved, SaveError> {
        match self.prepare_save(ledger)? {
            Some(p) => self.finish_save(ledger, p.write()?),
            None => {
                let head = self.head.0;
                if ledger.persisted() != head {
                    ledger.mark_persisted(head).map_err(|e| SaveError::Encode(e.into()))?;
                }
                Ok(Saved { first_seq: head.saturating_add(1), last_seq: head, ..Saved::default() })
            }
        }
    }

    /// Make the save of the transactions after the file's head without writing anything: `None` when there are
    /// none. Until [`Project::finish_save`] is told that it was written, no other save or branch action may be
    /// made: this one's rows follow the file as it is now.
    ///
    /// # Errors
    /// The file is read-only or could not be read, or a transaction does not encode.
    pub fn prepare_save(&mut self, ledger: &mut Ledger) -> Result<Option<Prepared>, SaveError> {
        if let Some(r) = &self.read_only {
            return Err(SaveError::ReadOnly(r.clone()));
        }
        let (head, mut prev) = self.head;
        if ledger.head() == head {
            return Ok(None);
        }
        if ledger.base() > head || ledger.head() < head {
            return Err(SaveError::Encode(FileError::NotContinuing { base: ledger.base(), head: ledger.head(), file: head }));
        }
        let start = usize::try_from(head - ledger.base()).map_err(|e| SaveError::Encode(e.into()))?;
        let pending: Vec<Transaction> = ledger.log().get(start..).unwrap_or_default().to_vec();
        let r = self.store.reader()?;
        let mut saved = Saved { first_seq: head.saturating_add(1), last_seq: ledger.head(), ..Saved::default() };
        let mut chains: BTreeMap<u64, Hash> = BTreeMap::new();
        chains.insert(head, prev);
        let mut rows = Vec::with_capacity(pending.len() + 2);
        let mut names = self.names.clone();
        for tx in &pending {
            let (record, chain) = encode_tx(tx, &prev, &mut names).map_err(SaveError::Encode)?;
            rows.push(Row::Tx { branch: self.branch, seq: tx.seq, chain, record });
            chains.insert(tx.seq, chain);
            prev = chain;
        }
        if names.len() != self.names.len() {
            rows.push(Row::Names { branch: self.branch, names: names.clone() });
        }
        rows.extend(asset_rows(|h| r.has_asset(h), ledger, &pending)?);
        // Versions named or unnamed by these transactions, in order; then an automatic snapshot.
        let mut snap = self.snap.clone();
        let mut cache = self.cache.clone();
        for tx in &pending {
            for op in &tx.ops {
                match op {
                    Op::NameVersion { name, at, description } => {
                        let (kind, key) = (RowKind::of(name), name.key());
                        let release = match name {
                            PointName::Revision(rev) => Some(release_at(ledger, tx, *rev).map_err(SaveError::Encode)?),
                            PointName::Version(_) => None,
                        };
                        let chain = self.chain_at(*at, &chains)?;
                        self.snapshot_rows(&mut rows, ledger, &mut snap, &mut cache, *at, chain, kind, &key, release, &mut saved)?;
                        if let Some(d) = description {
                            rows.push(Row::Describe { branch: self.branch, kind, name: key, text: d.to_string() });
                        }
                    }
                    Op::UnnameVersion { name, .. } => {
                        rows.push(Row::RemoveVersion { branch: self.branch, kind: RowKind::of(name), name: name.key() });
                    }
                    _ => {}
                }
            }
        }
        // The merge index and the sources' statuses follow merges, their undos and redos.
        let follow = self.follow_merges(ledger, &pending)?;
        for (seq, row) in &follow.rows {
            rows.push(match row {
                Some(row) => Row::Version { branch: self.branch, record: Box::new(merge_record(*seq, self.chain_at(*seq, &chains)?, row)) },
                None => Row::RemoveVersion { branch: self.branch, kind: RowKind::Merge, name: auto_name(*seq) },
            });
        }
        let sources = self.followed_sources(&r, &follow)?;
        rows.extend(sources.into_iter().map(|(branch, b)| Row::Branch { branch, record: Box::new(b) }));
        let end = ledger.head();
        // A branch's first save writes its first snapshot: until then it opens from its
        // parent's state at the fork, which costs more than an open.
        if end.saturating_sub(snap.seq) >= cache.every || (snap.set.is_none() && end > snap.seq) {
            self.snapshot_rows(&mut rows, ledger, &mut snap, &mut cache, end, prev, RowKind::Auto, &auto_name(end), None, &mut saved)?;
        }
        // The steps up to the last snapshot made here are packed, after the rows of this save are in.
        let snapshots = rows.iter().filter_map(|r| match r {
            Row::Version { record, .. } if record.kind != RowKind::Merge => Some(record.point.seq),
            _ => None,
        });
        if let Some(upto) = snapshots.max() {
            rows.push(Row::Pack { branch: self.branch, upto, seed: self.seed() });
        }
        // The row as stored now (a rename or archive may have changed it since it was read), with
        // the new head.
        let mut rec = r.branch(self.branch)?.unwrap_or_else(|| self.rec.clone());
        rec.head = Point::new(end, &prev);
        rows.push(Row::Branch { branch: self.branch, record: Box::new(rec.clone()) });
        if !self.wrote_writer {
            rows.push(Row::Meta { name: "writer", value: json!(self.writer) });
        }
        if cache != self.cache {
            rows.push(Row::Meta { name: "cache", value: serde_json::to_value(&cache).map_err(|e| SaveError::Encode(FileError::json(&e)))? });
        }
        Ok(Some(Prepared {
            store: self.store.clone(),
            branch: self.branch,
            after: self.head,
            rows,
            saved,
            next: Next { rec, head: (end, prev), names, snap, cache, txs: pending.iter().map(|t| t.id).collect(), reopened: follow.reopened },
        }))
    }

    /// The save `written` is in the file: the project follows it, and `ledger` is marked persisted up to it (it
    /// may have gone further since).
    ///
    /// # Errors
    /// The ledger is behind the save (it is another ledger).
    pub fn finish_save(&mut self, ledger: &mut Ledger, written: Written) -> Result<Saved, SaveError> {
        let Written { saved, next } = written;
        self.rec = next.rec;
        self.head = next.head;
        self.names = next.names;
        self.snap = next.snap;
        self.snap_ref = next.cache.latest.get(&self.branch.hex()).cloned();
        self.cache = next.cache;
        for tx in &next.txs {
            self.closing.remove(tx);
        }
        for (u, source) in next.reopened {
            self.reopened.insert((self.branch, u), source);
        }
        self.last_save = Some(saved.clone());
        self.wrote_writer = true;
        ledger.mark_persisted(self.head.0).map_err(|e| SaveError::Encode(e.into()))?;
        Ok(saved)
    }

    /// Follow merges, their undos and redos over `steps` (the branch shown's steps after the
    /// file's head): which merge index rows to write or remove, and which sources to close or
    /// reopen. Only the steps' kinds are read, plus the undo and redo stacks when the branch has
    /// merges at all (in the file, or in `steps`) and a step is an undo or redo.
    fn follow_merges(&self, ledger: &Ledger, steps: &[Transaction]) -> Result<MergeFollow, SaveError> {
        let mut out = MergeFollow::default();
        let any_merge = steps.iter().any(|t| matches!(t.kind, TxKind::Merge { .. }));
        let any_step = steps.iter().any(|t| matches!(t.kind, TxKind::Undo { .. } | TxKind::Redo { .. }));
        if !any_merge && !any_step {
            return Ok(out);
        }
        let r = self.store.reader()?;
        let rows = r.versions(self.branch, RowKind::Merge)?;
        let mut live: BTreeMap<u64, MergeRow> = rows.into_iter().filter_map(|v| v.merge.map(|m| (v.point.seq, m))).collect();
        let reopened_before: BTreeMap<u64, BranchId> =
            self.reopened.iter().filter(|((b, _), _)| *b == self.branch).map(|((_, u), s)| (*u, *s)).collect();
        if !any_merge && live.is_empty() && reopened_before.is_empty() && !self.has_undone_merges(ledger, steps) {
            return Ok(out);
        }
        let Some(first) = steps.first() else { return Ok(out) };
        let mut stacks = self.stacks_at_ro(ledger, first.seq.saturating_sub(1))?;
        // The live merges that closed their source: only those reopen it
        // when undone, and only a redo of such an undo closes it again. A stored merge closed its
        // source when the source's row says it was merged into this branch at that step.
        let mut closed: BTreeMap<u64, BranchId> = BTreeMap::new();
        for (x, row) in &live {
            let Some(source) = row.source_id() else { continue };
            let rec = r.branch(source)?;
            if rec.is_some_and(|b| b.status == BranchStatus::Merged && b.merged.as_ref().is_some_and(|m| m.into == self.branch.hex() && m.seq == *x))
            {
                closed.insert(*x, source);
            }
        }
        // Merges undone in this pass, by the undo's `seq`.
        let mut undone: BTreeMap<u64, MergeRow> = BTreeMap::new();
        for tx in steps {
            match tx.kind {
                TxKind::Merge { .. } => {
                    if let Some(row) = MergeRow::of(&tx.kind) {
                        out.rows.insert(tx.seq, Some(row.clone()));
                        if let Some(source) = self.closing.get(&tx.id) {
                            out.status.push((*source, Some(tx.seq)));
                            closed.insert(tx.seq, *source);
                        }
                        live.insert(tx.seq, row);
                    }
                }
                TxKind::Undo { .. } => {
                    if stacks.undo.is_empty() && stacks.undo_hidden > 0 {
                        stacks = self.stacks_at_ro(ledger, tx.seq.saturating_sub(1))?;
                    }
                    if let Some((x, _)) = stacks.undo.last().copied()
                        && let Some(row) = live.remove(&x)
                    {
                        out.rows.insert(x, None);
                        if let Some(source) = closed.remove(&x) {
                            out.status.push((source, None));
                            out.reopened.insert(tx.seq, source);
                        }
                        undone.insert(tx.seq, row);
                    }
                }
                TxKind::Redo { .. } => {
                    if stacks.redo.is_empty() && stacks.redo_hidden > 0 {
                        stacks = self.stacks_at_ro(ledger, tx.seq.saturating_sub(1))?;
                    }
                    if let Some((u, _)) = stacks.redo.last().copied() {
                        let row = match undone.remove(&u) {
                            Some(r) => Some(r),
                            None => self.undone_merge(ledger, u),
                        };
                        if let Some(row) = row {
                            out.rows.insert(tx.seq, Some(row.clone()));
                            if let Some(source) = out.reopened.remove(&u).or_else(|| reopened_before.get(&u).copied()) {
                                out.status.push((source, Some(tx.seq)));
                                closed.insert(tx.seq, source);
                            }
                            live.insert(tx.seq, row);
                        }
                    }
                }
                TxKind::Edit | TxKind::Restore => {}
            }
            if !stacks.advance(std::slice::from_ref(tx)) {
                stacks = self.stacks_at_ro(ledger, tx.seq)?;
            }
        }
        Ok(out)
    }

    /// Whether a redo in `steps` may redo a merge undone before them: a redo whose undo's label
    /// is a merge's (a cheap filter; [`Project::undone_merge`] then reads the stacks).
    fn has_undone_merges(&self, ledger: &Ledger, steps: &[Transaction]) -> bool {
        let _ = ledger;
        steps.iter().any(|t| matches!(t.kind, TxKind::Redo { .. }) && (t.label.starts_with("Merge ") || t.label.starts_with("Update from ")))
    }

    /// The merge an undo at `u` undid, when the undo is of a merge (or of a redo of one): read
    /// from the undo's own stack position. Used for a redo whose undo was saved before.
    fn undone_merge(&self, ledger: &Ledger, u: u64) -> Option<MergeRow> {
        let mut at = u;
        for _ in 0..64 {
            // The step the undo at `at` undid: the undo stack's top just before it.
            let (x, _) = *self.stacks_at_ro(ledger, at.checked_sub(1)?).ok()?.undo.last()?;
            let kind = match ledger.transaction(x) {
                Some(t) => t.kind,
                None => self.history().transaction(x).ok()?.kind,
            };
            match kind {
                TxKind::Merge { .. } => return MergeRow::of(&kind),
                // A redo: the undo it redid is the redo stack's top just before it.
                TxKind::Redo { .. } => at = self.stacks_at_ro(ledger, x.checked_sub(1)?).ok()?.redo.last()?.0,
                TxKind::Edit | TxKind::Restore | TxKind::Undo { .. } => return None,
            }
        }
        None
    }

    /// The source branches as `follow` leaves them: closed by a merge into the branch shown, or open again by its
    /// undo.
    fn followed_sources(&self, r: &crate::store::Reader, follow: &MergeFollow) -> Result<BTreeMap<BranchId, BranchRecord>, crate::StoreError> {
        let mut sources: BTreeMap<BranchId, BranchRecord> = BTreeMap::new();
        for (source, merged) in &follow.status {
            let stored = match sources.get(source) {
                Some(b) => Some(b.clone()),
                None => r.branch(*source)?,
            };
            // The release line (or any branch without a parent) is never closed by a merge.
            if let Some(mut b) = stored.filter(|b| !b.release_line && b.parent.is_some()) {
                match merged {
                    Some(seq) if b.status == BranchStatus::Open => {
                        b.status = BranchStatus::Merged;
                        b.merged = Some(Merged { into: self.branch.hex(), seq: *seq });
                    }
                    None if b.status == BranchStatus::Merged => {
                        b.status = BranchStatus::Open;
                        b.merged = None;
                    }
                    _ => continue,
                }
                sources.insert(*source, b);
            }
        }
        Ok(sources)
    }

    /// The steps of `ledger` after the file's head.
    fn after_file<'a>(&self, ledger: &'a Ledger) -> &'a [Transaction] {
        if ledger.head() <= self.head.0 || ledger.base() > self.head.0 {
            return &[];
        }
        let start = usize::try_from(self.head.0 - ledger.base()).unwrap_or(usize::MAX);
        ledger.log().get(start..).unwrap_or_default()
    }

    /// Every branch as [`Project::branches`] gives it, with what the steps the file does not have yet change: a
    /// branch closed by a merge, or open again by its undo.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn branches_now(&self, ledger: &Ledger) -> Result<Vec<(BranchId, BranchRecord)>, FileError> {
        let mut all = self.branches()?;
        let steps = self.after_file(ledger);
        if !steps.is_empty() {
            let follow = self.follow_merges(ledger, steps).map_err(|e| FileError::Save(Box::new(e)))?;
            if !follow.status.is_empty() {
                let mut now = self.followed_sources(&self.store.reader()?, &follow)?;
                for (id, b) in &mut all {
                    if let Some(new) = now.remove(id) {
                        *b = new;
                    }
                }
            }
        }
        Ok(all)
    }

    /// The live merges into the branch shown (the merge index), its unsaved steps
    /// included, oldest first.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn merge_index(&self, ledger: &Ledger) -> Result<Vec<MergeIndex>, FileError> {
        let mut rows: BTreeMap<u64, MergeRow> =
            self.store.reader()?.versions(self.branch, RowKind::Merge)?.into_iter().filter_map(|v| v.merge.map(|m| (v.point.seq, m))).collect();
        let pending = self.after_file(ledger);
        if !pending.is_empty() {
            let follow = self.follow_merges(ledger, pending).map_err(|e| FileError::Save(Box::new(e)))?;
            for (seq, row) in follow.rows {
                match row {
                    Some(r) => rows.insert(seq, r),
                    None => rows.remove(&seq),
                };
            }
        }
        rows.iter().map(|(seq, r)| MergeIndex::of(*seq, r)).collect()
    }

    /// The live merges into `branch` as saved (the merge index), oldest first.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn merge_rows(&self, branch: BranchId) -> Result<Vec<MergeIndex>, FileError> {
        let r = self.store.reader()?;
        let rows = r.versions(branch, RowKind::Merge)?;
        let mut out = Vec::new();
        for v in &rows {
            if let Some(m) = &v.merge {
                out.push(MergeIndex::of(v.point.seq, m)?);
            }
        }
        out.sort_by_key(|m| m.seq);
        Ok(out)
    }

    /// Close `source` when the merge `tx` is saved (the merge dialog's Close branch
    /// option). Forgotten if the merge is never saved.
    pub fn close_on_save(&mut self, tx: TxId, source: BranchId) {
        self.closing.insert(tx, source);
    }

    /// The chain value of `branch` at its stored step `seq` (its seed at 0).
    ///
    /// # Errors
    /// The step is not stored, or the branch's lineage cannot be read.
    pub fn chain_of(&self, branch: BranchId, seq: u64) -> Result<Hash, FileError> {
        let r = self.store.reader()?;
        if seq == 0 {
            let line = lineage(&r, self.project, branch)?;
            return line.first().map(|l| l.seed).ok_or(FileError::EmptyLineage);
        }
        r.chain(branch, seq)?.ok_or(FileError::StepNotStored(seq))
    }

    /// Mark `source` merged into `into` at its step `seq`, written at once (a merge with nothing
    /// to merge, closed from the merge dialog).
    ///
    /// # Errors
    /// As [`Project::create_branch`].
    pub fn mark_merged(&mut self, source: BranchId, into: BranchId, seq: u64) -> Result<BranchRecord, BranchError> {
        self.check_writable()?;
        if source == BranchId::main_of(self.project.0) {
            return Err(BranchError::Refused("main is the release line and is always open.".into()));
        }
        self.update_branch(source, |b| {
            b.status = BranchStatus::Merged;
            b.merged = Some(Merged { into: into.hex(), seq });
        })
    }

    /// Whether the merge `tx` (unsaved) will close its source when saved.
    pub fn closes_on_save(&self, tx: TxId) -> Option<BranchId> {
        self.closing.get(&tx).copied()
    }

    /// The chain value at `seq`: from this save's rows, or the stored row.
    fn chain_at(&self, seq: u64, chains: &BTreeMap<u64, Hash>) -> Result<Hash, SaveError> {
        if let Some(c) = chains.get(&seq) {
            return Ok(*c);
        }
        if seq == 0 {
            return Ok(self.seed());
        }
        let r = self.store.reader()?;
        r.chain(self.branch, seq)?.ok_or(SaveError::Encode(FileError::TxNotStored(seq)))
    }

    /// The rows of the snapshot at `at` (a point at or before the ledger's head), relative to
    /// `snap` when the transactions between them are in memory.
    #[allow(clippy::too_many_arguments)]
    fn snapshot_rows(
        &mut self, rows: &mut Vec<Row>, ledger: &mut Ledger, snap: &mut Snap, cache: &mut Cache, at: u64, chain: Hash, kind: RowKind, name: &str,
        release: Option<Release>, saved: &mut Saved,
    ) -> Result<(), SaveError> {
        let enc = SaveError::Encode;
        let base = ledger.base();
        let meta = ModelMeta { tag_high: self.tag_high_at(ledger, at)? };
        let (lo, hi) = (at.min(snap.seq), at.max(snap.seq));
        let in_memory = lo >= base;
        let built = if let (true, Some(prev)) = (in_memory, snap.set.clone()) {
            let mut dirty = Dirty::default();
            for seq in lo.saturating_add(1)..=hi {
                if let Some(tx) = ledger.transaction(seq) {
                    dirty.add_ops(&tx.ops);
                }
            }
            let undo_after: Vec<Op> =
                ledger.log().iter().rev().take_while(|t| t.seq > at).flat_map(|t| t.ops.iter().rev().map(Op::inverse)).collect();
            if undo_after.is_empty() {
                chunks::build_incremental(ledger.document(), &prev, &dirty, &meta)
            } else {
                ledger.with_applied(&undo_after, |d| chunks::build_incremental(d, &prev, &dirty, &meta)).map_err(|e| enc(e.into()))?
            }
        } else {
            let doc = ledger.state_at(at).map_err(|e| enc(e.into()))?;
            chunks::build_full(&doc, &meta)
        }
        .map_err(enc)?;
        let (set, new) = built;
        rows.extend(new.into_iter().map(|p| Row::Chunk { hash: p.hash, body: p.body }));
        let (undo, redo, undo_hidden, redo_hidden) = self.stacks_at(ledger, at)?.record();
        rows.push(Row::Version {
            branch: self.branch,
            record: Box::new(VersionRecord {
                kind,
                name: name.to_string(),
                point: Point::new(at, &chain),
                chunks: set.to_record(),
                release,
                undo,
                redo,
                undo_hidden,
                redo_hidden,
                stack_cap: STACK_CAP,
                description: None,
                merge: None,
            }),
        });
        saved.snapshots += 1;
        // The latest snapshot (the one opening uses) only moves forward.
        let latest = cache.latest.get(&self.branch.hex()).map_or(0, |s| s.seq);
        if at >= latest {
            cache.latest.insert(self.branch.hex(), SnapshotRef { kind, name: name.to_string(), seq: at });
        }
        if in_memory {
            *snap = Snap { seq: at, set: Some(set) };
        }
        Ok(())
    }

    /// After a rescue copy (Save As of a damaged file, rows after the verified head left out):
    /// set the branch head to the verified one, drop versions after it, make whole the snapshots that
    /// lost a part, and point the cache at the snapshot this project opened from (none: the root).
    ///
    /// # Errors
    /// The engine failed.
    pub(crate) fn write_rescue(&self, w: &mut crate::store::Writer, r: &Reader) -> Result<(), SaveError> {
        let (seq, chain) = self.head;
        let mut rec = self.rec.clone();
        rec.head = Point::new(seq, &chain);
        w.put_branch(self.branch, &rec)?;
        for kind in [RowKind::VERSION, RowKind::REVISION, RowKind::Auto, RowKind::Merge] {
            for v in r.versions(self.branch, kind)? {
                if v.point.seq > seq {
                    w.remove_version(self.branch, kind, &v.name)?;
                }
            }
        }
        if self.salvaged {
            super::salvage::whole_snapshots(r, w, self.project, (self.branch, seq)).map_err(SaveError::Encode)?;
        }
        let mut cache = self.cache.clone();
        cache.latest.remove(&self.branch.hex());
        if let Some(s) = self.snap_ref.as_ref().filter(|s| s.seq <= seq) {
            cache.latest.insert(self.branch.hex(), s.clone());
        }
        w.set_meta("cache", &serde_json::to_value(&cache).map_err(|e| SaveError::Encode(FileError::json(&e)))?)?;
        Ok(())
    }

    /// The undo and redo stacks at `at`: from those at the snapshot this project was opened from
    /// and the transactions after it in memory. When that pops below what is held, the next
    /// entries of the snapshot's stacks are read from the file (the record's cap at a time, walking
    /// back only as far as they go) and kept. A point before the snapshot is read from the file.
    fn stacks_at(&mut self, ledger: &Ledger, at: u64) -> Result<StackState, SaveError> {
        let history = self.history();
        let mut base = std::mem::take(&mut self.base_stacks);
        let r = stacks_from(&*history, &mut base, self.base_seq, ledger, at);
        self.base_stacks = base;
        r
    }

    /// [`Project::stacks_at`] without keeping what it read (for reads that do not save).
    fn stacks_at_ro(&self, ledger: &Ledger, at: u64) -> Result<StackState, SaveError> {
        let mut base = self.base_stacks.clone();
        stacks_from(&*self.history(), &mut base, self.base_seq, ledger, at)
    }

    /// The tag high-water mark at `at`: from the one at the snapshot this project was opened from
    /// and the transactions after it in memory, or (for an earlier point) read from the file.
    fn tag_high_at(&self, ledger: &Ledger, at: u64) -> Result<HighWater, SaveError> {
        if at >= self.base_seq && self.base_seq >= ledger.base() {
            let mut high = self.base_tag_high.clone();
            for seq in self.base_seq.saturating_add(1)..=at {
                if let Some(tx) = ledger.transaction(seq) {
                    ecad_model::naming::tag::note_ops(&mut high, &tx.ops);
                }
            }
            return Ok(high);
        }
        let r = self.store.reader()?;
        line_high(&r, &self.lineage, 0, at).map_err(SaveError::Encode)
    }
}

/// The undo and redo stacks at `at`: from `base` (those at `base_seq`, the snapshot opened from)
/// and the transactions after it in memory. When that pops below what `base` holds, its next
/// entries are read from `history` (the record's cap at a time, walking back only as far as they
/// go) and kept in `base`. A point before `base_seq` is read from the history.
fn stacks_from(history: &dyn History, base: &mut StackState, base_seq: u64, ledger: &Ledger, at: u64) -> Result<StackState, SaveError> {
    let enc = |e: ModelError| SaveError::Encode(e.into());
    if at >= base_seq && base_seq >= ledger.base() {
        let from = usize::try_from(base_seq - ledger.base()).unwrap_or(usize::MAX);
        let to = usize::try_from(at - ledger.base()).unwrap_or(usize::MAX);
        let txs = ledger.log().get(from..to).unwrap_or_default();
        loop {
            let mut s = base.clone();
            if s.advance(txs) {
                return Ok(s);
            }
            let cap = base.cap.max(1);
            let mut grew = false;
            for undo in [true, false] {
                let (stack, hidden) = if undo { (&mut base.undo, &mut base.undo_hidden) } else { (&mut base.redo, &mut base.redo_hidden) };
                if *hidden == 0 {
                    continue;
                }
                let n = (*hidden).min(cap);
                let more = history.stack_slice(base_seq, undo, stack.len() as u64, n).map_err(enc)?;
                if more.len() as u64 != n {
                    return Err(SaveError::Encode(FileError::FewerUndo));
                }
                let mut all = more;
                all.append(stack);
                *stack = all;
                *hidden -= n;
                grew = true;
            }
            if !grew {
                return Err(SaveError::Encode(FileError::UndoInconsistent));
            }
        }
    }
    let (undo, redo) = history.stacks_at(at).map_err(enc)?;
    Ok(StackState { undo, redo, undo_hidden: 0, redo_hidden: 0, cap: 0 })
}

/// A merge index row for the step at `seq` with chain value `chain`.
fn merge_record(seq: u64, chain: Hash, row: &MergeRow) -> VersionRecord {
    VersionRecord {
        kind: RowKind::Merge,
        name: auto_name(seq),
        point: Point::new(seq, &chain),
        chunks: BTreeMap::new(),
        release: None,
        undo: Vec::new(),
        redo: Vec::new(),
        undo_hidden: 0,
        redo_hidden: 0,
        stack_cap: 0,
        description: None,
        merge: Some(row.clone()),
    }
}

/// The issued revision row `rev` of `doc`, as release data.
pub(super) fn revision_of(doc: &Document, rev: Rev) -> Option<Release> {
    let row = doc.project().revisions.iter().find(|r| r.issued && r.rev == Some(rev))?;
    Some(Release { revision: row.clone(), assets: Vec::new() })
}

/// The release data of revision `rev` as issued by `tx`: the revision row once `tx`
/// applied (fields are never changed after issuing, so the document after `tx` is read).
fn release_at(ledger: &mut Ledger, tx: &Transaction, rev: Rev) -> Result<Release, FileError> {
    let undo_after: Vec<Op> = ledger.log().iter().rev().take_while(|t| t.seq > tx.seq).flat_map(|t| t.ops.iter().rev().map(Op::inverse)).collect();
    let release =
        if undo_after.is_empty() { revision_of(ledger.document(), rev) } else { ledger.with_applied(&undo_after, |d| revision_of(d, rev))? };
    Ok(release.unwrap_or_default())
}
