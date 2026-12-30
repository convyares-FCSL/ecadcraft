//! The project's history as the user sees it: the History tab's graph,
//! checkpoints, points shown read-only, Restore, and branches (create, rename, switch, archive,
//! reopen), with their commands.
//!
//! - The graph is built from the `branches` and `versions` rows and **one** transaction row per
//!   node (its time, author and label), plus, for the branch shown, the ledger's unsaved steps.
//!   It never reads the logs.
//! - A point is shown on a copy, from its nearest snapshot (the branch's own or its ancestry's)
//!   and at most the snapshot interval of steps; nothing is recorded.
//! - Restore is one ordinary transaction labelled `Restore "…"` whose ops are the
//!   difference between the live state and the point's ([`ecad_model::document::diff`]), so they scale with
//!   what differs; checkpoints and revision fields are never restored (they are history, not
//!   design).
//! - Branch actions are written to the file at once, after saving the
//!   branch shown.
//!
//! - Merges ([`crate::history::merging`]) are rows of their own, read from the merge index,
//!   drawn as joins from the source's line.
//! - The graph reads one page of rows ([`PAGE`]) and the next on request (`limit`); each row
//!   reads its step's time and author only when it comes into the page.
//! - The graph's model (rows, session groups, time text, JSON rows) is
//!   [`ecad_file::history`]; this module reads the project and the local zone for it.

pub mod branches;
pub mod checkpoints;
pub mod clouds;
pub mod compare;
pub mod event_log;
pub mod lines;
pub mod merging;
pub mod points;
pub mod replies;
use crate::ProjectError;
use branches::{Archivebranch, Branch, Branches, Renamebranch, Reopenbranch, Switchbranch};
use checkpoints::Checkpoint;
use points::{Closepoint, PointQuery, Pointinfo, Restore, Showpoint};
use replies::{GraphBranch, GraphNode, HistoryReply, StepRow, StepsReply};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::request::Request;
use ecad_file::chunks::{ChunkKey, ModelKind};
use ecad_file::schema::{BranchId, BranchRecord, BranchStatus, RowKind};
use ecad_model::{Document, Op, RecordedTx, Transaction};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::access::Pages;
use crate::commands::input::{Command, Typed, typed};
use crate::commands::{in_any_page, in_project};
use crate::pages::commands::sheets::{RevisionView, next_view_id};
use crate::project::Project;
use ecad_electrical::releases::revisions;
use ecad_model::{PointName, Rev, VersionName};

use ecad_file::history::{
    BranchRow, Graph, MAX_VERSION_NAME, Named, Node, NodeKind, PAGE, Point, RestorePlan, STEPS_PAGE, Show, author_text, full_time_in,
    merge_by_time_paged, short_time_in, status_word,
};

// ---------------------------------------------------------------- reading the project

/// `main`'s ID for this project.
pub fn main_of(p: &Project) -> BranchId {
    BranchId::main_of(p.id.0)
}

/// The branch shown.
pub fn current(p: &Project) -> BranchId {
    p.storage.file.project().map_or_else(|| main_of(p), ecad_file::Project::branch)
}

/// The branch shown's name.
pub fn current_name(p: &Project) -> String {
    p.storage.file.project().map_or_else(|| "main".to_string(), |v| v.branch_record().name.clone())
}

/// Every branch (`main` first), as the project stands now; a project without a version 2 file has only
/// `main`, in memory.
///
/// # Errors
/// The file could not be read.
pub fn branch_rows(p: &Project) -> Result<Vec<(BranchId, BranchRecord)>, ProjectError> {
    match p.storage.file.project() {
        Some(v) => v.branches_now(&p.ledger).map_err(ProjectError::from),
        None => {
            let head = ecad_file::schema::Point { seq: p.ledger.head(), chain: String::new() };
            Ok(vec![(main_of(p), BranchRecord::main(head))])
        }
    }
}

/// The lineage of `branch`: itself, then its parents up to `main`, each with the parent's step it
/// forks after.
fn lineage_of(p: &Project, branch: BranchId) -> Result<Vec<(BranchId, Option<u64>)>, ProjectError> {
    let Some(v) = p.storage.file.project() else {
        return Ok(vec![(main_of(p), None)]);
    };
    let line = if branch == v.branch() {
        v.lineage().clone()
    } else {
        let r = v.store().reader()?;
        ecad_file::project::lineage(&r, p.id, branch)?
    };
    Ok(line.iter().map(|l| (l.branch, l.fork.map(|f| f.1))).collect())
}

/// The version rows (user and revision) of `branch` in the file.
fn rows(p: &Project, branch: BranchId, kinds: &[RowKind]) -> Result<Vec<ecad_file::schema::VersionRecord>, ProjectError> {
    let Some(v) = p.storage.file.project() else { return Ok(Vec::new()) };
    let r = v.store().reader()?;
    let mut out = Vec::new();
    for k in kinds {
        out.extend(r.versions(branch, *k)?);
    }
    Ok(out)
}

/// The named points of `branch`'s line: its own, then the inherited ones.
///
/// # Errors
/// The file could not be read.
pub fn named_points(p: &Project, branch: BranchId) -> Result<Vec<Named>, ProjectError> {
    let line = lineage_of(p, branch)?;
    let scheme = &p.ledger.document().project().rev_scheme;
    let mut inherited: Vec<Named> = Vec::new();
    for i in 1..line.len() {
        let (anc, _) = line[i];
        let bound = line.get(i - 1).and_then(|l| l.1).unwrap_or(0);
        for v in rows(p, anc, &[RowKind::VERSION, RowKind::REVISION])? {
            if v.point.seq <= bound
                && let Some(point) = v.named_point()
            {
                inherited.push(Named { name: point.label(scheme), point, branch: anc, seq: v.point.seq, description: v.description.clone() });
            }
        }
    }
    let mut own: Vec<Named> = Vec::new();
    if branch == current(p) {
        // The branch shown: from the ledger, so unsaved versions count and undone ones do not.
        let doc = p.ledger.document();
        let stored: BTreeMap<PointName, Option<String>> = rows(p, branch, &[RowKind::VERSION, RowKind::REVISION])?
            .into_iter()
            .filter_map(|v| v.named_point().map(|k| (k, v.description)))
            .collect();
        let names: BTreeSet<&PointName> = inherited.iter().map(|n| &n.point).collect();
        for (point, at) in doc.versions() {
            if names.contains(point) {
                continue;
            }
            let description = stored.get(point).cloned().flatten().or_else(|| unsaved_description(p, point));
            own.push(Named { name: point.label(scheme), point: point.clone(), branch, seq: *at, description });
        }
    } else {
        for v in rows(p, branch, &[RowKind::VERSION, RowKind::REVISION])? {
            if let Some(point) = v.named_point() {
                own.push(Named { name: point.label(scheme), point, branch, seq: v.point.seq, description: v.description });
            }
        }
    }
    own.sort_by_key(|n| std::cmp::Reverse(n.seq));
    own.extend(inherited);
    Ok(own)
}

/// The description of an unsaved version, from the step that named it.
fn unsaved_description(p: &Project, name: &PointName) -> Option<String> {
    p.ledger.log().iter().rev().flat_map(|t| t.ops.iter()).find_map(|op| match op {
        Op::NameVersion { name: n, description, .. } if n == name => description.clone(),
        _ => None,
    })
}

/// Transaction `seq` of `branch`: from the ledger for the branch shown (unsaved steps too), else
/// read from the file for display, its ops as recorded.
fn tx_at(p: &Project, branch: BranchId, seq: u64) -> Option<RecordedTx> {
    if seq == 0 {
        return None;
    }
    if branch == current(p)
        && let Some(t) = p.ledger.transaction(seq)
    {
        return Some(t.clone().into());
    }
    p.storage.file.project()?.tx_display(branch, seq, seq).ok()?.into_iter().next()
}

/// Steps `from..=to` of `branch`, oldest first, for display: the ops of a saved one are as recorded.
fn txs(p: &Project, branch: BranchId, from: u64, to: u64) -> Result<Vec<RecordedTx>, ProjectError> {
    if from > to {
        return Ok(Vec::new());
    }
    if branch == current(p) {
        let base = p.ledger.base();
        let mut out = Vec::new();
        if from <= base {
            let hi = to.min(base);
            match (p.storage.file.project(), p.ledger.history()) {
                (Some(v), _) => out.extend(v.tx_display(branch, from, hi)?),
                (None, Some(h)) => out.extend(h.transactions(from, hi)?),
                (None, None) => {}
            }
        }
        for s in from.max(base + 1)..=to {
            if let Some(t) = p.ledger.transaction(s) {
                out.push(t.clone().into());
            }
        }
        return Ok(out);
    }
    p.storage.file.project().ok_or(ProjectError::refused("this branch is not in a file"))?.tx_display(branch, from, to).map_err(ProjectError::from)
}

/// Steps `from..=to` of `branch`, oldest first and whole, one at a time to `visit`. `before` is the state before `from`, for a caller
/// that holds it; without it, it is read when a step is the file's.
///
/// # Errors
/// The history could not be read.
pub(crate) fn whole_steps(
    p: &Project, branch: BranchId, from: u64, to: u64, before: Option<&Document>, visit: &mut dyn FnMut(&Transaction),
) -> Result<(), ProjectError> {
    // The ones after the branch shown's base are in memory; the ones before are the file's.
    let base = if branch == current(p) { p.ledger.base() } else { to };
    if from <= to.min(base) {
        let file = p.storage.file.project().ok_or(ProjectError::refused("this branch is not in a file"))?;
        file.whole_steps(branch, from, to.min(base), before.cloned(), visit)?;
    }
    for t in (from.max(base.saturating_add(1))..=to).filter_map(|s| p.ledger.transaction(s)) {
        visit(t);
    }
    Ok(())
}

/// The local zone's offset from UTC at `ms`, in seconds (the graph and the
/// details show local time; the file keeps UTC). `None` when the time is out of range.
pub fn local_offset(ms: u64) -> Option<i64> {
    use chrono::{Offset, TimeZone};
    let utc = chrono::DateTime::from_timestamp(i64::try_from(ms / 1000).ok()?, 0)?.naive_utc();
    Some(i64::from(chrono::Local.offset_from_utc_datetime(&utc).fix().local_minus_utc()))
}

/// `MM-DD HH:MM` this year, `YYYY-MM-DD` otherwise, in local time; ` UTC`
/// follows when the local zone cannot be read.
pub fn short_time(ms: Option<u64>, now_ms: Option<u64>) -> String {
    short_time_in(ms, now_ms, ms.and_then(local_offset))
}

/// `YYYY-MM-DD HH:MM` in local time; ` UTC` follows when the local zone cannot be read.
pub fn full_time(ms: Option<u64>) -> String {
    full_time_in(ms, ms.and_then(local_offset))
}

/// The graph of the project: one row per node, newest first.
///
/// # Errors
/// The file could not be read.
pub fn graph(p: &Project, show: Show) -> Result<Graph, ProjectError> {
    let cur = current(p);
    let main = main_of(p);
    let all = branch_rows(p)?;
    let unsaved = p.unsaved_transactions();
    let mut g = Graph { current: Some(cur), ..Graph::default() };
    let shown: Vec<(BranchId, BranchRecord)> =
        all.into_iter().filter(|(id, b)| *id == cur || b.status != BranchStatus::Archived || show.archived).collect();
    let mut per: BTreeMap<BranchId, Vec<(Node, Option<u64>)>> = BTreeMap::new();
    let names: BTreeMap<BranchId, String> = shown.iter().map(|(id, b)| (*id, b.name.clone())).collect();
    for (id, b) in &shown {
        let is_cur = *id == cur;
        let head = if is_cur { p.ledger.head() } else { b.head.seq };
        let fork = b.parent.zip(b.fork_point.as_ref().map(|f| f.seq));
        g.branches.push(BranchRow {
            id: *id,
            name: b.name.clone(),
            status: b.status.clone(),
            fork,
            head,
            unsaved: if is_cur { unsaved } else { 0 },
            current: is_cur,
            created_ms: b.created_ms,
        });
        let mut nodes = Vec::new();
        let head_tx = tx_at(p, *id, head);
        let now_label = if b.status == BranchStatus::Archived { format!("Archived \"{}\"", b.name) } else { format!("Now · {}", b.name) };
        nodes.push(Node {
            branch: *id,
            seq: head,
            kind: NodeKind::Now,
            name: None,
            label: now_label,
            time_ms: head_tx.as_ref().and_then(|t| t.time_ms).or(b.created_ms),
            author: head_tx.as_ref().map(|t| author_text(&t.author)).or_else(|| b.created_by.clone()).unwrap_or_default(),
            description: None,
            forks: Vec::new(),
            from: None,
        });
        // Rows other than Now read their step's time and author only when they come into the
        // page (one transaction row per node shown).
        let mut lazy: Vec<(Node, Option<u64>)> = Vec::new();
        let own = named_points(p, *id)?.into_iter().filter(|n| n.branch == *id);
        for n in own {
            lazy.push((
                Node {
                    branch: *id,
                    seq: n.seq,
                    kind: if n.is_revision() { NodeKind::Revision } else { NodeKind::Version },
                    label: n.name.clone(),
                    name: Some(n.name),
                    time_ms: None,
                    author: String::new(),
                    description: n.description,
                    forks: Vec::new(),
                    from: None,
                },
                Some(n.seq + 1),
            ));
        }
        if show.autos {
            for v in rows(p, *id, &[RowKind::Auto])? {
                lazy.push((
                    Node {
                        branch: *id,
                        seq: v.point.seq,
                        kind: NodeKind::Auto,
                        name: None,
                        label: "Auto".into(),
                        time_ms: None,
                        author: String::new(),
                        description: None,
                        forks: Vec::new(),
                        from: None,
                    },
                    Some(v.point.seq),
                ));
            }
        }
        // Merges into this branch (the merge index), its unsaved ones included.
        if let Some(v) = p.storage.file.project() {
            let merges = if is_cur { v.merge_index(&p.ledger) } else { v.merge_rows(*id) }?;
            for m in merges {
                let src = names.get(&m.source).cloned().unwrap_or_else(|| "a branch".into());
                let update = b.parent == Some(m.source);
                lazy.push((
                    Node {
                        branch: *id,
                        seq: m.seq,
                        kind: NodeKind::Merge,
                        name: None,
                        label: if update { format!("Updated from {src}") } else { format!("Merged \"{src}\"") },
                        time_ms: None,
                        author: String::new(),
                        description: None,
                        forks: Vec::new(),
                        from: Some((m.source, m.source_head.0)),
                    },
                    Some(m.seq),
                ));
            }
        }
        if *id == main {
            let label = "Project created".to_string();
            let created = p.storage.file.project().and_then(ecad_file::Project::created_ms);
            nodes.push(Node {
                branch: main,
                seq: 0,
                kind: NodeKind::Root,
                name: None,
                label,
                time_ms: created,
                author: String::new(),
                description: None,
                forks: Vec::new(),
                from: None,
            });
        }
        let mut nodes: Vec<(Node, Option<u64>)> = nodes.into_iter().map(|n| (n, None)).chain(lazy).collect();
        // Within a branch: newest step first; at one step, Now above a version above an auto.
        nodes.sort_by(|(a, _), (b, _)| b.seq.cmp(&a.seq).then(a.kind.cmp(&b.kind)));
        nodes.dedup_by(|(a, _), (b, _)| a.kind == NodeKind::Now && b.kind == NodeKind::Now);
        per.insert(*id, nodes);
    }
    // Fork rows: a branch starts at a node of its parent, or at a row of its own.
    for row in g.branches.clone() {
        let Some((parent, seq)) = row.fork else { continue };
        let Some(list) = per.get_mut(&parent) else { continue };
        match list.iter_mut().find(|(n, _)| n.seq == seq && n.kind != NodeKind::Now && n.kind != NodeKind::Merge) {
            Some((n, _)) => n.forks.push(row.id),
            None => {
                let at = list.iter().position(|(n, _)| n.seq < seq || (n.seq == seq && n.kind > NodeKind::Fork)).unwrap_or(list.len());
                list.insert(
                    at,
                    (
                        Node {
                            branch: parent,
                            seq,
                            kind: NodeKind::Fork,
                            name: None,
                            label: format!("Branch \"{}\" started", row.name),
                            time_ms: row.created_ms,
                            author: String::new(),
                            description: None,
                            forks: vec![row.id],
                            from: None,
                        },
                        None,
                    ),
                );
            }
        }
    }
    let limit = if show.limit == 0 { PAGE } else { show.limit };
    let now = crate::project::now_ms();
    let mut fill = |n: &mut Node, seq: u64| {
        if let Some(t) = tx_at(p, n.branch, seq) {
            n.time_ms = t.time_ms;
            n.author = author_text(&t.author);
        }
        if n.kind == NodeKind::Auto {
            n.label = format!("Auto · {}", short_time(n.time_ms, now));
        }
    };
    let (nodes, more) = merge_by_time_paged(per, &g.branches, limit, &mut fill);
    g.nodes = nodes;
    g.more = more;
    Ok(g)
}

// ---------------------------------------------------------------- points

/// Find a branch by ID (32 hex digits) or name (open ones first, any case).
///
/// # Errors
/// No such branch.
pub(crate) fn find_branch(p: &Project, text: &str) -> Result<(BranchId, BranchRecord), ProjectError> {
    let all = branch_rows(p)?;
    let t = text.trim();
    if let Some(id) = BranchId::parse(t)
        && let Some(found) = all.iter().find(|(i, _)| *i == id)
    {
        return Ok(found.clone());
    }
    let lower = t.to_lowercase();
    let mut by_name: Vec<&(BranchId, BranchRecord)> = all.iter().filter(|(_, b)| b.name.to_lowercase() == lower).collect();
    by_name.sort_by_key(|(_, b)| b.status != BranchStatus::Open);
    by_name.first().map(|f| (*f).clone()).ok_or_else(|| ProjectError::not_found("branch", format!("There is no branch \"{t}\".")))
}
// ---------------------------------------------------------------- the commands

/// The commands of this module with a typed input.
pub const TYPED: &[Typed] = &[
    Typed::of::<History>(),
    Typed::of::<Steps>(),
    Typed::of::<Pointinfo>(),
    Typed::of::<Checkpoint>(),
    Typed::of::<Showpoint>(),
    Typed::of::<Closepoint>(),
    Typed::of::<Restore>(),
    Typed::of::<Branches>(),
    Typed::of::<Branch>(),
    Typed::of::<Renamebranch>(),
    Typed::of::<Switchbranch>(),
    Typed::of::<Archivebranch>(),
    Typed::of::<Reopenbranch>(),
];

/// The commands this module adds.
pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new(History::ID, "History", typed::<History>).noundo(),
        CommandSpec::new(Steps::ID, "History Steps", typed::<Steps>).noundo(),
        CommandSpec::new(Pointinfo::ID, "Point Info", typed::<Pointinfo>).noundo(),
        CommandSpec::new(Checkpoint::ID, "New Checkpoint", typed::<Checkpoint>).noundo(),
        CommandSpec::new(Showpoint::ID, "Show Point", typed::<Showpoint>).noundo(),
        CommandSpec::new(Closepoint::ID, "Back to Current", typed::<Closepoint>).noundo(),
        CommandSpec::new(Restore::ID, "Restore", typed::<Restore>).noundo(),
        CommandSpec::new(Branches::ID, "Branches", typed::<Branches>).noundo(),
        CommandSpec::new(Branch::ID, "New Branch", typed::<Branch>).noundo(),
        CommandSpec::new(Renamebranch::ID, "Rename Branch", typed::<Renamebranch>).noundo(),
        CommandSpec::new(Switchbranch::ID, "Switch Branch", typed::<Switchbranch>).noundo(),
        CommandSpec::new(Archivebranch::ID, "Archive Branch", typed::<Archivebranch>).noundo(),
        CommandSpec::new(Reopenbranch::ID, "Reopen Branch", typed::<Reopenbranch>).noundo(),
    ]
}

/// The History graph, newest first, `limit` rows. Read only.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct HistoryParams {
    /// Also the automatic steps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autos: Option<bool>,
    /// Also merged and archived branches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
    /// Rows to read (default one page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}

/// `history`: the History graph.
pub enum History {}
impl Request for History {
    const ID: &'static str = "history";
    type Params = HistoryParams;
    type Reply = HistoryReply;
}

impl Command for History {
    fn run(params: HistoryParams, s: &mut Session) -> Result<HistoryReply, CmdError> {
        let show = Show {
            autos: params.autos.unwrap_or(false),
            archived: params.archived.unwrap_or(false),
            limit: params.limit.map_or(0, |l| usize::try_from(l).unwrap_or(usize::MAX).max(1)),
        };
        in_any_page(s, |p, _| {
            let g = graph(p, show).map_err(CmdError::from)?;
            Ok(HistoryReply {
                current: g.current,
                branches: g.branches.iter().map(GraphBranch::from).collect(),
                nodes: g.nodes.iter().map(GraphNode::from).collect(),
                more: g.more,
            })
        })
    }
}

/// Steps of `branch` newest first, for display, `limit` of them, before `before` (exclusive; default after
/// the head).
///
/// # Errors
/// The history could not be read.
pub fn steps(p: &Project, branch: BranchId, before: Option<u64>, limit: u64) -> Result<Vec<RecordedTx>, ProjectError> {
    let head = if branch == current(p) { p.ledger.head() } else { find_branch(p, &branch.hex())?.1.head.seq };
    let to = before.map_or(head, |b| b.saturating_sub(1).min(head));
    if to == 0 {
        return Ok(Vec::new());
    }
    let from = to.saturating_sub(limit.max(1) - 1).max(1);
    let mut v = txs(p, branch, from, to)?;
    v.reverse();
    Ok(v)
}

/// When each step `from..=to` of `branch` was made, by its number, oldest first. Nothing else of a step is read; one that is missing or damaged is left out.
///
/// # Errors
/// The history could not be read.
pub fn times(p: &Project, branch: BranchId, from: u64, to: u64) -> Result<Vec<(u64, Option<u64>)>, ProjectError> {
    // The ones after the branch shown's base are in memory; the ones before are the file's.
    let base = if branch == current(p) { p.ledger.base() } else { to };
    let mut out = Vec::new();
    if from <= to.min(base) {
        match (p.storage.file.project(), p.ledger.history()) {
            (Some(file), _) => out.extend(file.step_times(branch, from, to.min(base))?),
            (None, Some(h)) => out.extend(h.transactions(from, to.min(base))?.iter().map(|t| (t.seq, t.time_ms))),
            (None, None) => {}
        }
    }
    out.extend((from.max(base.saturating_add(1))..=to).filter_map(|s| p.ledger.transaction(s)).map(|t| (t.seq, t.time_ms)));
    Ok(out)
}

/// The steps of a branch, newest first. Read only.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct StepsParams {
    /// The branch: its ID or name (default: the branch shown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Only steps before this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
    /// At most this many (default 50, at most 1000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}

/// `steps`: a branch's steps.
pub enum Steps {}
impl Request for Steps {
    const ID: &'static str = "steps";
    type Params = StepsParams;
    type Reply = StepsReply;
}

impl Command for Steps {
    fn run(params: StepsParams, s: &mut Session) -> Result<StepsReply, CmdError> {
        let limit = params.limit.unwrap_or(STEPS_PAGE).clamp(1, 1_000);
        in_any_page(s, |p, _| {
            let b = match &params.branch {
                Some(t) => find_branch(p, t).map_err(CmdError::from)?.0,
                None => current(p),
            };
            let v = steps(p, b, params.before, limit).map_err(CmdError::from)?;
            let steps = v
                .iter()
                .map(|t| StepRow {
                    seq: t.seq,
                    label: t.label.as_str().to_string(),
                    author: author_text(&t.author),
                    time: t.time_ms,
                    kind: t.kind.into(),
                })
                .collect();
            Ok(StepsReply { steps })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_in_the_local_zone() {
        // 10 November 2026, 09:12 UTC. This build reads the local zone: no label.
        let ms = 1_794_301_920_000;
        assert!(local_offset(ms).is_some());
        assert!(!full_time(Some(ms)).ends_with("UTC"));
        assert_eq!(full_time(Some(ms)), full_time_in(Some(ms), local_offset(ms)));
    }
}
