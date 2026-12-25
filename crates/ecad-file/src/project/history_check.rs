//! The check of what opening takes on trust: that the history up to the snapshot gives the snapshot.
//!
//! Opening reads the latest snapshot and the steps after it, so it never reads the steps before. This reads them from
//! the first one, each against its chain value, applies them, and compares the objects they give with the snapshot's.
//! It takes seconds on a large project, so it runs beside the open project and may be stopped at any step.
//!
//! Excludes what the program works out from the objects (the indexes, the nets, the tag numbers, the undo stacks):
//! opening builds the first two afresh, and a difference in any of them says nothing about the drawing. **Verify**
//! ([`crate::verify`]) compares them too, on request.

use std::sync::Weak;

use ecad_model::Document;
use ecad_model::document::diff::ops_between;

use super::lineage::{Lineage, line_state, load_snapshot, read_rows};
use super::{Damage, Project};
use crate::FileError;
use crate::schema::{BranchId, SnapshotRef};
use crate::store::{Reader, Store};

/// Steps read at a time.
const SLICE: u64 = 1024;

/// A check of the branch shown, ready to run on any thread. It holds the file only while it runs.
#[derive(Debug)]
pub struct HistoryCheck {
    store: Weak<Store>,
    branch: BranchId,
    lineage: Lineage,
    /// The snapshot opened from (`None`: the parent's state at the fork).
    snapshot: Option<SnapshotRef>,
    /// The step the opened state is at.
    at: u64,
}

impl Project {
    /// The check of the history this project was opened past; `None` when opening read every step.
    pub fn history_check(&self) -> Option<HistoryCheck> {
        let forked = self.lineage.first().is_some_and(|l| l.fork.is_some());
        (self.base_seq > 0 || forked).then(|| HistoryCheck {
            store: std::sync::Arc::downgrade(&self.store),
            branch: self.branch,
            lineage: self.lineage.clone(),
            snapshot: self.snap_ref.clone().filter(|s| s.seq == self.base_seq),
            at: self.base_seq,
        })
    }
}

impl HistoryCheck {
    /// Run it, asking `stop` as it goes: what is wrong with the file, or `None` when nothing is, when it was stopped,
    /// or when the file was let go of.
    pub fn run(&self, stop: &dyn Fn() -> bool) -> Option<Damage> {
        let store = self.store.upgrade()?;
        let r = match store.reader() {
            Ok(r) => r,
            Err(e) => return Some(Damage { seq: None, detail: e.to_string() }),
        };
        match self.compare(&r, stop) {
            Ok(found) => found,
            Err(e) => Some(Damage { seq: None, detail: format!("its history: {e}") }),
        }
    }

    fn compare(&self, r: &Reader, stop: &dyn Fn() -> bool) -> Result<Option<Damage>, FileError> {
        let Some(replayed) = from_first_step(r, &self.lineage, 0, self.at, stop)? else { return Ok(None) };
        let shown = match &self.snapshot {
            Some(s) => load_snapshot(r, &r.version(self.branch, s.kind, &s.name)?.ok_or(FileError::SnapshotPoint)?)?.0,
            None => line_state(r, &self.lineage, 0, self.at)?.0,
        };
        let same = replayed.versions() == shown.versions() && ops_between(&replayed, &shown, &|_| true).is_empty();
        Ok((!same).then(|| Damage { seq: Some(self.at), detail: "its history does not give the drawing it holds".into() }))
    }
}

/// The state of line `i` at `seq`, applied from the project's first step, whatever snapshots there are; `None` when
/// stopped.
fn from_first_step(r: &Reader, lineage: &Lineage, i: usize, seq: u64, stop: &dyn Fn() -> bool) -> Result<Option<Document>, FileError> {
    let line = lineage.get(i).ok_or(FileError::LineageIndex)?;
    let mut doc = match line.fork {
        Some((parent, at)) => match from_first_step(r, lineage, parent, at, stop)? {
            Some(doc) => doc,
            None => return Ok(None),
        },
        None => Document::default(),
    };
    let (mut from, mut prev) = (1u64, line.seed);
    while from <= seq {
        let to = seq.min(from.saturating_add(SLICE - 1));
        let (txs, last, damage) = read_rows(r, line.branch, from, to, prev)?;
        if let Some(d) = damage {
            return Err(FileError::AtTx { seq: d.seq, detail: d.detail });
        }
        for tx in &txs {
            if stop() {
                return Ok(None);
            }
            for op in &tx.ops {
                op.apply(&mut doc).map_err(|error| FileError::Replay { seq: tx.seq, error })?;
            }
        }
        prev = last;
        let Some(next) = to.checked_add(1) else { break };
        from = next;
    }
    Ok(Some(doc))
}
