//! What the History panel draws its lines from: each branch, where it left its parent, and what was merged into it.
//! Read from the branch rows and the merge index alone, never from the steps, so it costs the same however long the
//! history is.

use crate::ProjectError;
use crate::project::Project;
use ecad_file::schema::{BranchId, BranchStatus};

/// A merge into a branch, as the merge index holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergedIn {
    /// The step of the branch merged into.
    pub seq: u64,
    /// The branch merged.
    pub source: BranchId,
    /// The last step of it that came in.
    pub source_head: u64,
}

/// A branch, as its line is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchLine {
    pub id: BranchId,
    pub name: String,
    pub status: BranchStatus,
    /// Whether it is the branch shown.
    pub current: bool,
    /// The parent, and the parent's step it left after (`None`: main).
    pub fork: Option<(BranchId, u64)>,
    /// Its last step.
    pub head: u64,
    /// What was merged into it, oldest first; a merge that was undone is not there.
    pub merges: Vec<MergedIn>,
}

/// Every branch of `p` with what was merged into it, main first. An archived branch comes with `archived`, or when its
/// line is needed: it is the branch shown, was merged, or another one shown left it.
///
/// # Errors
/// The file could not be read.
pub fn lines(p: &Project, archived: bool) -> Result<Vec<BranchLine>, ProjectError> {
    let current = super::current(p);
    let mut out = Vec::new();
    for (id, b) in super::branch_rows(p)? {
        let is_current = id == current;
        let merges = match p.storage.file.project() {
            Some(v) => if is_current { v.merge_index(&p.ledger) } else { v.merge_rows(id) }?,
            None => Vec::new(),
        };
        out.push(BranchLine {
            id,
            fork: b.parent.zip(b.fork_point.as_ref().map(|f| f.seq)),
            head: if is_current { p.ledger.head() } else { b.head.seq },
            name: b.name,
            status: b.status,
            current: is_current,
            merges: merges.iter().map(|m| MergedIn { seq: m.seq, source: m.source, source_head: m.source_head.0 }).collect(),
        });
    }
    if !archived {
        let merged: std::collections::BTreeSet<BranchId> = out.iter().flat_map(|b| b.merges.iter().map(|m| m.source)).collect();
        let parent: std::collections::BTreeMap<BranchId, Option<BranchId>> = out.iter().map(|b| (b.id, b.fork.map(|f| f.0))).collect();
        let mut keep = std::collections::BTreeSet::new();
        for b in out.iter().filter(|b| b.current || b.status != BranchStatus::Archived || merged.contains(&b.id)) {
            // The branch and the ones it left, up to main.
            let mut at = Some(b.id);
            while let Some(id) = at.filter(|id| keep.insert(*id)) {
                at = parent.get(&id).copied().flatten();
            }
        }
        out.retain(|b| keep.contains(&b.id));
    }
    Ok(out)
}
