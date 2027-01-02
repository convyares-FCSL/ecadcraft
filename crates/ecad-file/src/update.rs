//! Bringing a project file of an older release up to date: the one place that knows how each file version became the next.
//!
//! # Semantics
//! - [`Upgrades::SHIPPED`] has one [`Upgrade`] for every file version from [`crate::FIRST_VERSION`] to this build's. A new version without
//!   its upgrade does not compile.
//! - An upgrade changes the rows a file is made of, as JSON: each step, each branch's row and the row of each named point. It knows no type
//!   of the program, whose types are always those of the newest version.
//! - [`bring_up`] makes a new file in memory from an old one, which is only read. Every step is written anew, with the chain values that go
//!   with it, and the references of branches and merges follow. Snapshots are not converted: each is made again from the steps. What the
//!   recovery journal held comes after them, as steps that were saved. The new file is then checked whole ([`crate::verify`]).
//! - A file that does not read whole is not brought up to date: nothing is left out in silence.
//!
//! Excludes files on disk: the copy of the old file and the new one in its place ([`crate::disk::Updated`]).
//!
//! # To change the format
//! 1. Raise [`crate::SCHEMA_VERSION`] and add its [`Upgrade`]: what the version before wrote, turned into what this one reads.
//! 2. If a step is written differently, give the recovery journal's first line a new word ([`crate::journal::MAGIC`]).

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use ecad_model::{ProjectId, RecordedTx};
use serde_json::{Value, json};

use crate::chain::{self, ChainKind, Hash};
use crate::chunks::{ModelMeta, build_full};
use crate::compact::Names;
use crate::container::Holds;
use crate::journal::{self, FileHead};
use crate::project::{Opened, Project, line_state, lineage};
use crate::record::{self, FIRST_VERSION, SCHEMA_VERSION};
use crate::schema::{
    BranchId, BranchRecord, BranchStatus, CODEC, CONTAINER_VERSION, Cache, Point, RowKind, SNAPSHOT_EVERY_RANGE, SnapshotRef, VersionRecord,
};
use crate::steps::{Run, Step};
use crate::store::{Reader, Store, Writer};
use crate::{FileError, verify};

/// Which row of a file an [`Upgrade`] is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// A step: a transaction record.
    Step,
    /// A branch ([`BranchRecord`]).
    Branch,
    /// A checkpoint, a revision, an automatic snapshot or a merge ([`VersionRecord`]).
    Version,
}

/// Why an [`Upgrade`] cannot turn a row into the next version's.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct NotTurned(pub String);

/// How a file of version `from` becomes one of the version after it.
#[derive(Debug, Clone, Copy)]
pub struct Upgrade {
    pub from: u64,
    /// Turn a row as version `from` wrote it into what the next one reads. The error says why it cannot.
    pub change: fn(Row, &mut Value) -> Result<(), NotTurned>,
}

/// Every upgrade there is, from the file version `first` on, one for each.
#[derive(Debug, Clone, Copy)]
pub struct Upgrades {
    pub first: u64,
    pub list: &'static [Upgrade],
}

impl Upgrades {
    /// Those of the program.
    pub const SHIPPED: Upgrades = Upgrades { first: FIRST_VERSION, list: &[] };

    /// The version they lead to.
    pub const fn to(&self) -> u64 {
        self.first + self.list.len() as u64
    }

    /// Those a file of version `file` needs; `None` when it is not one they lead on from.
    pub fn after(&self, file: u64) -> Option<&'static [Upgrade]> {
        let skip = usize::try_from(file.checked_sub(self.first)?).ok()?;
        self.list.get(skip..).filter(|l| !l.is_empty())
    }
}

const _: () = assert!(Upgrades::SHIPPED.to() == SCHEMA_VERSION, "a file version without its upgrade: see `update`");

/// A file made up to date, in memory.
pub(crate) struct Made {
    pub store: Arc<Store>,
    /// How many changes of the recovery journal are in it.
    pub recovered: usize,
    /// Why the rest of the journal is not.
    pub journal_cut: Option<String>,
    /// Whether the journal holds nothing else that the file lacks.
    pub journal_done: bool,
}

/// The old and the new chain value of a step; of `seq` 0, the one a branch starts from.
type Chains = BTreeMap<(BranchId, u64), (Hash, Hash)>;

/// The new chain value of step `seq` of `branch`, whose old one was written down as `old`; `None` while it is not there yet.
fn follow(chains: &Chains, branch: BranchId, seq: u64, old: Hash) -> Result<Option<Hash>, FileError> {
    match chains.get(&(branch, seq)) {
        Some((was, _)) if *was != old => Err(FileError::ForkMismatch { branch: branch.hex(), seq }),
        found => Ok(found.map(|(_, now)| *now)),
    }
}

/// A branch on its way: its steps up to `next` are in the new file.
struct Line {
    id: BranchId,
    head: u64,
    head_chain: Hash,
    old_names: Names,
    names: Names,
    old_prev: Hash,
    prev: Hash,
    next: u64,
    read: VecDeque<Step>,
    run: Run,
}

/// How many steps are read at a time.
const AT_ONCE: u64 = 4_096;

/// What is done to the rows of one file, and its project.
pub(crate) struct Work<'a> {
    pub(crate) project: ProjectId,
    pub(crate) change: &'a dyn Fn(Row, &mut Value) -> Result<(), FileError>,
}

impl Work<'_> {
    fn typed<T: serde::de::DeserializeOwned>(&self, row: Row, stored: &[u8]) -> Result<T, FileError> {
        let mut v: Value = serde_json::from_slice(stored).map_err(|e| FileError::json(&e))?;
        (self.change)(row, &mut v)?;
        serde_json::from_value(v).map_err(|e| FileError::json(&e))
    }

    /// A step's record as it is from now on, `None` while a step it points to is not in the new file yet.
    fn step(&self, mut v: Value, chains: &Chains) -> Result<Option<Value>, FileError> {
        (self.change)(Row::Step, &mut v)?;
        if let Some(merge) = v.get_mut("kind").and_then(|k| k.get_mut("merge")) {
            let source = merge.get("source").cloned();
            for (at, branch) in [("source_head", source), ("ancestor", merge.get("ancestor").and_then(|a| a.get("branch")).cloned())] {
                let Some(point) = merge.get_mut(at) else { return Err(FileError::MergeNoAncestor) };
                let branch = branch.as_ref().and_then(Value::as_str).and_then(BranchId::parse).ok_or(FileError::MergeNoSource)?;
                let seq = point.get("seq").and_then(Value::as_u64).ok_or(FileError::MergeAncestorChain)?;
                let old = point.get("chain").and_then(Value::as_str).and_then(chain::parse_hex).ok_or(FileError::MergeAncestorChain)?;
                let Some(now) = follow(chains, branch, seq, old)? else { return Ok(None) };
                if let Some(c) = point.get_mut("chain") {
                    *c = json!(chain::hex(&now));
                }
            }
        }
        Ok(Some(v))
    }

    fn start(
        &self, r: &Reader, id: BranchId, rec: &BranchRecord, names: &BTreeMap<BranchId, Names>, chains: &mut Chains,
    ) -> Result<Option<Line>, FileError> {
        let (old, new, known) = match (rec.parent, &rec.fork_point) {
            (Some(parent), Some(fork)) => {
                let old = fork.hash()?;
                let Some(now) = follow(chains, parent, fork.seq, old)? else { return Ok(None) };
                let Some(known) = names.get(&parent) else { return Ok(None) };
                let seed = |c: &Hash| chain::branch_seed(self.project.0, &id.0, c);
                (seed(&old), seed(&now), known.clone().at(fork.seq).forked())
            }
            (None, None) => {
                let seed = chain::seed(ChainKind::Project, self.project.0);
                (seed, seed, Names::default())
            }
            _ => return Err(FileError::NoForkPoint(rec.name.clone())),
        };
        chains.insert((id, 0), (old, new));
        Ok(Some(Line {
            id,
            head: rec.head.seq,
            head_chain: rec.head.hash()?,
            old_names: r.names(id)?,
            names: known,
            old_prev: old,
            prev: new,
            next: 1,
            read: VecDeque::new(),
            run: Run::new(new),
        }))
    }

    /// Write the steps of `line` that wait for nothing. Whether there were any.
    fn go_on(&self, r: &Reader, w: &mut Writer, line: &mut Line, chains: &mut Chains) -> Result<bool, FileError> {
        let from = line.next;
        while line.next <= line.head {
            if line.read.is_empty() {
                let to = line.head.min(line.next.saturating_add(AT_ONCE - 1));
                let steps = r.steps(line.id, line.next, to, Some(line.old_prev))?;
                line.old_prev = steps.after();
                line.read = steps.whole()?.into();
            }
            let Some(step) = line.read.front() else { return Err(FileError::TxNotStored(line.next)) };
            let Some(v) = self.step(record::value(&step.record, &line.old_names)?, chains)? else { break };
            let (seq, old) = (step.seq, step.chain);
            if record::seq_of(&v) != Some(seq) {
                return Err(FileError::RowHolds { seq, held: record::seq_of(&v) });
            }
            let bytes = record::value_bytes(&v, &mut line.names, seq)?;
            let now = chain::tx_hash(&line.prev, &bytes);
            if !line.run.takes(bytes.len()) {
                w.append_run(line.id, &line.run)?;
                line.run = Run::new(line.prev);
            }
            line.run.push(seq, now, bytes);
            chains.insert((line.id, seq), (old, now));
            line.prev = now;
            line.next = seq.saturating_add(1);
            line.read.pop_front();
        }
        Ok(line.next > from)
    }

    /// The history of `r` in the new file `w`: its steps, names and branches, in the order in which each branch comes after its parent.
    pub(crate) fn history(&self, r: &Reader, w: &mut Writer, rows: Vec<(BranchId, BranchRecord)>) -> Result<(Vec<BranchId>, Chains), FileError> {
        let mut chains = Chains::new();
        let mut waiting = rows.clone();
        let mut going: Vec<Line> = Vec::new();
        loop {
            let mut moved = false;
            let names: BTreeMap<BranchId, Names> = going.iter().map(|l| (l.id, l.names.clone())).collect();
            let mut still = Vec::new();
            for (id, rec) in waiting {
                match self.start(r, id, &rec, &names, &mut chains)? {
                    Some(line) => {
                        going.push(line);
                        moved = true;
                    }
                    None => still.push((id, rec)),
                }
            }
            waiting = still;
            for line in &mut going {
                moved |= self.go_on(r, w, line, &mut chains)?;
            }
            if waiting.is_empty() && going.iter().all(|l| l.next > l.head) {
                break;
            }
            if !moved {
                return Err(FileError::LineageLoop);
            }
        }
        for line in &going {
            let (id, head) = (line.id, line.head);
            if r.last_seq(id)?.unwrap_or(0) != head {
                return Err(FileError::HeadRow { head });
            }
            let now = follow(&chains, id, head, line.head_chain)?.ok_or(FileError::TxNotStored(head))?;
            if line.run.is_full() {
                w.append_run(id, &line.run)?;
            } else {
                for (seq, chain, record) in line.run.steps() {
                    w.append_tx(id, *seq, chain, record)?;
                }
            }
            w.put_names(id, &line.names)?;
            let (_, rec) = rows.iter().find(|(b, _)| *b == id).ok_or_else(|| FileError::BranchMissing(id.hex()))?;
            let mut rec = rec.clone();
            rec.head = Point::new(head, &now);
            if let Some(fork) = rec.fork_point.as_mut()
                && let Some(parent) = rec.parent
            {
                let now = follow(&chains, parent, fork.seq, fork.hash()?)?.ok_or(FileError::TxNotStored(fork.seq))?;
                *fork = Point::new(fork.seq, &now);
            }
            w.put_branch(id, &rec)?;
        }
        Ok((going.iter().map(|l| l.id).collect(), chains))
    }

    /// The rows of the named points, snapshots and merges of `r`, with the chain values of the new file. Their chunks are still to be made.
    pub(crate) fn points(&self, r: &Reader, chains: &Chains) -> Result<Vec<(BranchId, VersionRecord)>, FileError> {
        let mut out = Vec::new();
        for (key, stored) in raw(r, "versions")? {
            let branch = BranchId(*key.first_chunk::<16>().ok_or(FileError::EmptyRow)?);
            let mut v: VersionRecord = self.typed(Row::Version, &stored)?;
            let now = |branch: BranchId, seq: u64, old: Hash| follow(chains, branch, seq, old)?.ok_or(FileError::TxNotStored(seq));
            v.point = Point::new(v.point.seq, &now(branch, v.point.seq, v.point.hash()?)?);
            if let Some(m) = v.merge.as_mut() {
                let (source, ancestor) = (m.source_id().ok_or(FileError::MergeNoSource)?, m.ancestor_id().ok_or(FileError::MergeNoAncestor)?);
                m.source_head = Point::new(m.source_head.seq, &now(source, m.source_head.seq, m.source_head.hash()?)?);
                let old = chain::parse_hex(&m.ancestor.chain).ok_or(FileError::MergeAncestorChain)?;
                m.ancestor.chain = chain::hex(&now(ancestor, m.ancestor.seq, old)?);
            }
            out.push((branch, v));
        }
        Ok(out)
    }

    /// Put the rows `points` in, each snapshot among them made from the steps that lead to it; the latest of each branch.
    fn snapshots(
        &self, store: &Store, order: &[BranchId], points: Vec<(BranchId, VersionRecord)>,
    ) -> Result<BTreeMap<String, SnapshotRef>, FileError> {
        let mut latest = BTreeMap::new();
        for id in order {
            let mut own: Vec<VersionRecord> = points.iter().filter(|(b, _)| b == id).map(|(_, v)| v.clone()).collect();
            own.sort_by_key(|v| v.point.seq);
            for mut v in own {
                let mut w = store.writer()?;
                if v.kind != RowKind::Merge {
                    let r = store.reader()?;
                    let (doc, tag_high) = line_state(&r, &lineage(&r, self.project, *id)?, 0, v.point.seq)?;
                    let (set, chunks) = build_full(&doc, &ModelMeta { tag_high })?;
                    for c in &chunks {
                        w.put_chunk(&c.hash, &c.body)?;
                    }
                    v.chunks = set.to_record();
                    latest.insert(id.hex(), SnapshotRef { kind: v.kind, name: v.name.clone(), seq: v.point.seq });
                }
                w.put_version(*id, &v)?;
                w.commit()?;
            }
        }
        Ok(latest)
    }
}

/// Every row of `table` as it is stored.
pub(crate) fn raw(r: &Reader, table: &str) -> Result<Vec<(Vec<u8>, Vec<u8>)>, FileError> {
    let (lo, hi) = match table {
        "branches" => (vec![0; 16], vec![0xFF; 16]),
        "assets" => (vec![0; 32], vec![0xFF; 32]),
        _ => (Vec::new(), vec![0xFF; 64]),
    };
    let mut out = Vec::new();
    r.rows(table, &lo, &hi, false, &mut |k, v| out.push((k.to_vec(), v.to_vec())))?;
    Ok(out)
}

pub(crate) fn rows_of(work: &Work<'_>, r: &Reader) -> Result<Vec<(BranchId, BranchRecord)>, FileError> {
    let rows = raw(r, "branches")?;
    rows.iter().map(|(k, v)| Ok((BranchId(*k.first_chunk::<16>().ok_or(FileError::EmptyRow)?), work.typed(Row::Branch, v)?))).collect()
}

pub(crate) fn project_of(r: &Reader) -> Result<ProjectId, FileError> {
    let meta = |name: &'static str| r.meta_json(name).map_err(|e| FileError::Meta { name, error: e.to_string() });
    meta("file_id")?.and_then(|v| v.as_str().and_then(ProjectId::parse)).ok_or(FileError::FileId)
}

/// The facts of `r` that stay as they are, and every picture and background drawing.
pub(crate) fn carry_over(r: &Reader, w: &mut Writer) -> Result<(), FileError> {
    const MADE: [&str; 6] = ["format", "container_version", "schema_version", "codec", "writer", "cache"];
    for (k, v) in raw(r, "meta")?.iter().filter(|(k, _)| !MADE.iter().any(|m| m.as_bytes() == k.as_slice())) {
        w.put_row("meta", k, v)?;
    }
    for (k, v) in &raw(r, "assets")? {
        w.put_row("assets", k, v)?;
    }
    Ok(())
}

/// `old`, a file of the version the first of `upgrades` leads on from, made up to date in memory. `journal`: the bytes of the recovery journal beside it.
/// `old` is only read.
///
/// # Errors
/// What of it does not read, or does not hold together once it is made. Nothing is left out to get past it.
pub(crate) fn bring_up(old: &Store, upgrades: &[Upgrade], journal: Option<&[u8]>, writer: &str) -> Result<Made, FileError> {
    let r = old.reader()?;
    let meta = |name: &'static str| r.meta_json(name).map_err(|e| FileError::Meta { name, error: e.to_string() });
    if meta("container_version")? != Some(json!(CONTAINER_VERSION)) || meta("codec")? != Some(json!(CODEC)) {
        return Err(FileError::OtherForm);
    }
    let change =
        |row: Row, v: &mut Value| upgrades.iter().try_for_each(|u| (u.change)(row, v).map_err(|why| FileError::Upgrade { from: u.from, why: why.0 }));
    let work = Work { project: project_of(&r)?, change: &change };
    let store = Arc::new(Store::from_bytes(Vec::new())?);
    let rows = rows_of(&work, &r)?;
    let mut w = store.writer()?;
    carry_over(&r, &mut w)?;
    let (order, chains) = work.history(&r, &mut w, rows.clone())?;
    w.put_facts(Holds::Project, SCHEMA_VERSION, writer)?;
    w.commit()?;
    let latest = work.snapshots(&store, &order, work.points(&r, &chains)?)?;
    let every = meta("cache")?.and_then(|c| c.get("every")?.as_u64()).filter(|n| (SNAPSHOT_EVERY_RANGE.0..=SNAPSHOT_EVERY_RANGE.1).contains(n));
    let mut cache = Cache { latest, ..Cache::default() };
    cache.every = every.unwrap_or(cache.every);
    let mut w = store.writer()?;
    w.set_meta("cache", &serde_json::to_value(&cache).map_err(|e| FileError::json(&e))?)?;
    w.commit()?;

    let (mut recovered, mut journal_cut, mut journal_done) = (0, None, false);
    if let Some(found) = journal.and_then(|bytes| pending(&work, &r, &rows, &chains, bytes)) {
        journal_cut = found.cut;
        (recovered, journal_cut) = put_back(&store, found.steps, journal_cut, writer)?;
        journal_done = true;
    }
    let found = verify::verify(&store);
    if !found.ok {
        return Err(FileError::NotSound(found.lines.join("; ")));
    }
    if let Some(last) = upgrades.last() {
        let mut w = store.writer()?;
        w.set_meta("schema_version", &json!(last.from + 1))?;
        w.commit()?;
    }
    Ok(Made { store, recovered, journal_cut, journal_done })
}

/// The changes of a recovery journal that the file lacks.
struct Pending {
    steps: Vec<RecordedTx>,
    cut: Option<String>,
}

/// What the journal `bytes` holds after the head of the branch the project was last shown on; `None` when it does not go on from it.
/// Opening then says so, as it does of any journal.
fn pending(work: &Work<'_>, r: &Reader, rows: &[(BranchId, BranchRecord)], chains: &Chains, bytes: &[u8]) -> Option<Pending> {
    let main = BranchId::main_of(work.project.0);
    let active = r.meta_json("active").ok().flatten().and_then(|v| v.as_str().and_then(BranchId::parse));
    let open = |id: BranchId| rows.iter().find(|(b, rec)| *b == id && rec.status == BranchStatus::Open);
    let (id, rec) = active.and_then(open).or_else(|| open(main))?;
    let head = FileHead { project: work.project, branch: id.0, seq: rec.head.seq, chain: rec.head.hash().ok()?, names: r.names(*id).ok()? };
    let (found, mut cut) = journal::pending(bytes, &head).ok()?;
    let mut steps = Vec::new();
    for (seq, v) in found {
        let made =
            work.step(v, chains).and_then(|v| v.ok_or(FileError::MergeAncestorChain)).and_then(|v| record::decode_tx(&v).map_err(FileError::Decode));
        match made {
            Ok(tx) => steps.push(tx),
            Err(e) => {
                cut = Some(format!("transaction {seq}: {e}"));
                break;
            }
        }
    }
    Some(Pending { steps, cut })
}

/// Save `steps` in `store` as the program saves a person's changes: how many could be applied, and why the rest could not.
fn put_back(store: &Arc<Store>, steps: Vec<RecordedTx>, cut: Option<String>, writer: &str) -> Result<(usize, Option<String>), FileError> {
    if steps.is_empty() {
        return Ok((0, cut));
    }
    let Opened { mut project, mut ledger, .. } = Project::open_shared(store, writer).map_err(|e| FileError::NotSound(e.to_string()))?;
    let n = steps.len();
    let (kept, cut) = match ledger.recover(steps, 0) {
        Some((i, e)) => (i, Some(format!("{} of its changes could not be applied: {e}", n - i))),
        None => (n, cut),
    };
    project.save(&mut ledger).map_err(|e| FileError::Save(Box::new(e)))?;
    Ok((kept, cut))
}
