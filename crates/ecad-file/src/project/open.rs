//! Opening a project: the container facts, loading a branch from its latest snapshot and tail, and
//! creating a new file.

use std::collections::BTreeMap;
use std::sync::Arc;

use ecad_model::{Base, Document, History, Ledger, ProjectId, Rev};
use serde_json::{Value, json};

use super::lineage::{Line, Lineage, StackState, StoreHistory, encode_tx, line_high, line_state, lineage, load_checked, read_rows};
use super::report::{Damage, OpenError, Report, SaveError, Saved};
use super::salvage::{self, Again};
use super::save::revision_of;
use super::{Opened, Project, Snap};
use crate::FileError;
use crate::chain::{self, ChainKind, Hash};
use crate::chunks::{self, ChunkSet, Dirty, ModelMeta};
use crate::compact::Names;
use crate::record::SCHEMA_VERSION;
use crate::schema::{
    BranchId, BranchRecord, BranchStatus, CODEC, CONTAINER_VERSION, Cache, FORMAT_PROJECT, Point, RowKind, SNAPSHOT_EVERY_RANGE, STACK_CAP,
    SnapshotRef, VersionRecord, asset_hash, auto_name,
};
use crate::steps::Run;
use crate::store::{Reader, Store, StoreError};
use ecad_model::naming::tag::HighWater;

/// The project ID and cache of a file, after checking its container facts.
pub(crate) fn read_facts_pub(r: &Reader) -> Result<(ProjectId, Cache), OpenError> {
    read_facts(r).map(|f| (f.project, f.cache))
}

/// The project ID of a file, after checking its container facts as opening does.
///
/// # Errors
/// Not a project file this build reads, or its facts are damaged.
pub fn project_id(r: &Reader) -> Result<ProjectId, OpenError> {
    read_facts(r).map(|f| f.project)
}

fn meta_json(r: &Reader, name: &'static str) -> Result<Option<Value>, OpenError> {
    match r.meta(name)? {
        None => Ok(None),
        Some(b) => serde_json::from_slice(&b).map(Some).map_err(|e| OpenError::Damaged(FileError::Meta { name, error: e.to_string() })),
    }
}

/// The container facts, checked as a container header is checked.
pub(super) struct Facts {
    pub(super) project: ProjectId,
    pub(super) cache: Cache,
    created_ms: Option<u64>,
    /// `meta.active`: the branch the project was last shown on (`None`: not recorded or not read).
    pub(super) active: Option<BranchId>,
    /// Why `meta.active` does not read, when it is recorded but unreadable.
    active_damage: Option<String>,
    /// The `meta` names this build does not read.
    unknown: Vec<ecad_model::document::strict::UnknownWord>,
}

/// Refuse a file that is not a project of this build's container and record versions. Read before anything else of the
/// file is decoded, so a file of another version is said to be one, never damaged. The whole `meta` table is read
/// first: a damaged page there stops the storage engine here, as for any file.
fn check_version(r: &Reader) -> Result<(), OpenError> {
    r.meta_all()?;
    let format = meta_json(r, "format")?;
    if format.as_ref().and_then(Value::as_str) != Some(FORMAT_PROJECT) {
        return Err(OpenError::Unsupported(format!("not an ECAD project file (format {format:?})")));
    }
    let cv = meta_json(r, "container_version")?.and_then(|v| v.as_u64());
    if cv != Some(CONTAINER_VERSION) {
        return Err(OpenError::Unsupported(format!("container version {cv:?} is not supported (this build reads {CONTAINER_VERSION})")));
    }
    match meta_json(r, "schema_version")?.and_then(|v| v.as_u64()).unwrap_or(0) {
        SCHEMA_VERSION => Ok(()),
        0 => Err(OpenError::Unsupported("the file has no schema version".into())),
        file => Err(OpenError::OtherVersion { file }),
    }
}

/// The container facts of a file of this build's version.
pub(super) fn read_facts(r: &Reader) -> Result<Facts, OpenError> {
    check_version(r)?;
    // A `meta` name this build does not read is an unknown word, so the project opens read-only and names it. Every
    // name this build needs is checked below.
    let unknown = r
        .meta_all()?
        .into_iter()
        .filter(|(name, _)| !crate::schema::META_NAMES.contains(&name.as_str()))
        .map(|(name, _)| ecad_model::document::strict::UnknownWord::MetaName { name })
        .collect();
    let codec = meta_json(r, "codec")?;
    if codec.as_ref().and_then(Value::as_str) != Some(CODEC) {
        return Err(OpenError::Unsupported(format!("codec {codec:?} is not supported (this build reads {CODEC:?})")));
    }
    let project = meta_json(r, "file_id")?.and_then(|v| v.as_str().and_then(ProjectId::parse)).ok_or(OpenError::Damaged(FileError::FileId))?;
    let cache: Cache = match meta_json(r, "cache")? {
        Some(v) => serde_json::from_value(v).map_err(|e| OpenError::Damaged(FileError::Meta { name: "cache", error: e.to_string() }))?,
        None => Cache::default(),
    };
    if !(SNAPSHOT_EVERY_RANGE.0..=SNAPSHOT_EVERY_RANGE.1).contains(&cache.every) {
        return Err(OpenError::Damaged(FileError::CacheEvery(cache.every)));
    }
    let created_ms = meta_json(r, "created_ms")?.and_then(|v| v.as_u64());
    // An `active` that does not read is damage, reported when the project opens (on `main`).
    let (active, active_damage) = match meta_json(r, "active") {
        Ok(None) => (None, None),
        Ok(Some(v)) => match v.as_str().and_then(BranchId::parse) {
            Some(b) => (Some(b), None),
            None => (None, Some(format!("`meta.active` is not a branch ID ({v})"))),
        },
        Err(e) => (None, Some(format!("`meta.active` does not read ({e})"))),
    };
    Ok(Facts { project, cache, created_ms, active, active_damage, unknown })
}

/// [`main_branch`], for Verify: the check that opening applies.
pub(crate) fn main_branch_pub(r: &Reader, project: ProjectId) -> Result<(), OpenError> {
    main_branch(r, project).map(|_| ())
}

/// The original branch, `main`.
fn main_branch(r: &Reader, project: ProjectId) -> Result<(BranchId, BranchRecord), OpenError> {
    let id = BranchId::main_of(project.0);
    let rec = r.branch(id)?.ok_or(OpenError::Damaged(FileError::NoMain))?;
    if rec.name != "main" || rec.parent.is_some() || rec.fork_point.is_some() || rec.status != BranchStatus::Open {
        return Err(OpenError::Damaged(FileError::MainInconsistent));
    }
    Ok((id, rec))
}

/// What loading one branch gave.
pub(super) struct Loaded {
    pub(super) ledger: Ledger,
    pub(super) report: Report,
    pub(super) lineage: Lineage,
    pub(super) head: (u64, Hash),
    pub(super) names: Names,
    pub(super) snap: Snap,
    pub(super) base_tag_high: HighWater,
    pub(super) snap_ref: Option<SnapshotRef>,
    pub(super) base_stacks: StackState,
    pub(super) damage: Option<String>,
}

/// Load `branch`: its latest snapshot and the transactions after it; a
/// branch with no snapshot of its own starts from its parent's state at the fork point. Damage
/// found loads the last state that verifies, with a report. `rec` was read through `r`, and everything else is too:
/// another session may save meanwhile, and the head of one moment beside the rows of the next would look like damage.
pub(super) fn load_branch(
    store: &Arc<Store>, r: &Reader, project: ProjectId, cache: &Cache, branch: BranchId, rec: &BranchRecord, seed: u64,
) -> Result<Loaded, OpenError> {
    let lineage = lineage(r, project, branch).map_err(OpenError::Damaged)?;
    let own = lineage.first().cloned().ok_or(OpenError::Damaged(FileError::EmptyLineage))?;
    let seed_chain = own.seed;
    let head = rec.head.seq;
    let head_chain = rec.head.hash().map_err(OpenError::Damaged)?;
    let mut damage = None;
    // The head must be the branch's last row, with the recorded chain value.
    let last = r.last_seq(branch)?.unwrap_or(0);
    if last != head {
        damage = Some(Damage { seq: Some(head), detail: format!("the head is {head} but the last stored transaction is {last}") });
    } else if head > 0 && r.chain(branch, head)? != Some(head_chain) {
        damage = Some(Damage { seq: Some(head), detail: "the head transaction does not match the branch head".into() });
    } else if head == 0 && head_chain != seed_chain {
        damage = Some(Damage { seq: Some(0), detail: "the branch head does not match its fork point".into() });
    }
    let names = match r.names(branch) {
        Ok(names) => names,
        Err(StoreError::Damaged(detail)) => {
            damage.get_or_insert(Damage { seq: None, detail });
            Names::default()
        }
        Err(e) => return Err(e.into()),
    };
    // The latest snapshot at or before the head, then every other one, the newest first, then the branch's start (the
    // project root, or the parent's state at the fork point): the first that gives a state is shown. Only the first is
    // looked for in a sound file.
    let to = head.min(last);
    let from = Start { r, store, lineage: &lineage, own: &own, branch, to, head: (head, head_chain), seed };
    let mut note = |seq: u64, detail: String| {
        if damage.is_none() {
            damage = Some(Damage { seq: Some(seq), detail });
        }
    };
    let mut started = None;
    let latest = cache.latest.get(&branch.hex()).filter(|s| s.seq <= head);
    if let Some(s) = latest {
        match r.version(branch, s.kind, &s.name)? {
            Some(v) if v.point.seq == s.seq => match from.snapshot(&v) {
                Ok((found, bare)) => {
                    if let Some(why) = bare {
                        note(s.seq, format!("snapshot: {why}"));
                    }
                    started = Some(found);
                }
                Err(e) => note(s.seq, format!("snapshot: {e}")),
            },
            _ => note(s.seq, "the latest snapshot is missing".into()),
        }
    }
    if started.is_none() {
        let mut older = Vec::new();
        for kind in [RowKind::Auto, RowKind::VERSION, RowKind::REVISION] {
            older.extend(r.versions(branch, kind).unwrap_or_default());
        }
        older.retain(|v| v.point.seq <= head && latest.is_none_or(|s| (s.kind, &s.name) != (v.kind, &v.name)));
        older.sort_by_key(|v| std::cmp::Reverse(v.point.seq));
        for v in older {
            match from.snapshot(&v) {
                Ok((found, bare)) => {
                    if let Some(why) = bare {
                        note(v.point.seq, format!("snapshot: {why}"));
                    }
                    started = Some(found);
                    break;
                }
                Err(e) => note(v.point.seq, format!("snapshot: {e}")),
            }
        }
    }
    let Started { ledger, failure, snap_seq, snap_chain, stacks, set, high: base_tag_high, tail_len, verified_chain, row_damage, snap_ref } =
        match started {
            Some(s) => s,
            None => from.first_step().map_err(OpenError::Damaged)?,
        };
    let damage = damage.or(row_damage);
    let damage =
        damage.or(failure.map(|(i, e)| Damage { seq: snap_seq.checked_add(i as u64).and_then(|n| n.checked_add(1)), detail: e.to_string() }));
    let verified = ledger.head();
    let names = names.at(verified);
    let verified_chain = if verified == snap_seq + tail_len {
        verified_chain
    } else {
        // Replay stopped early: the chain value of the last good row.
        r.chain(branch, verified)?.unwrap_or(snap_chain)
    };
    // An underlay whose kept DXF the file lacks: the project opens read-only, naming it.
    let mut ledger = ledger;
    let lost = keep_assets(r, &mut ledger)?;
    let missing =
        lost.first().map(|(page, hash)| format!("the kept drawing of the underlay on page {page} ({}) is missing from the file", hash.hex()));
    let lost_underlays: Vec<String> = lost.into_iter().map(|(page, _)| page).collect();
    let damage_text = damage.as_ref().map(|d| format!("the file is damaged ({})", d.detail)).or_else(|| missing.clone());
    let damage = damage.or(missing.map(|detail| Damage { seq: None, detail }));
    let report = Report {
        head,
        verified_seq: verified,
        snapshot_seq: snap_seq,
        tail: verified - snap_seq,
        repaired: store.repaired(),
        damage,
        lost_underlays,
        lost_pictures: Vec::new(),
        lost_views: 0,
        shown: None,
    };
    Ok(Loaded {
        ledger,
        report,
        lineage,
        head: (verified, verified_chain),
        names,
        snap: Snap { seq: snap_seq, set },
        base_tag_high,
        snap_ref,
        base_stacks: stacks,
        damage: damage_text,
    })
}

/// Where a branch can be loaded from, and up to which step.
struct Start<'a> {
    r: &'a Reader,
    store: &'a Arc<Store>,
    lineage: &'a Lineage,
    own: &'a Line,
    branch: BranchId,
    /// The last step to read: the head, or the last one stored.
    to: u64,
    /// The recorded head.
    head: (u64, Hash),
    seed: u64,
}

/// The ledger of a branch loaded from one of its starts.
struct Started {
    ledger: Ledger,
    failure: Option<(usize, ecad_model::ModelError)>,
    snap_seq: u64,
    snap_chain: Hash,
    stacks: StackState,
    set: Option<ChunkSet>,
    high: HighWater,
    tail_len: u64,
    verified_chain: Hash,
    row_damage: Option<Damage>,
    snap_ref: Option<SnapshotRef>,
}

impl Start<'_> {
    /// The branch from snapshot `v` and the steps after it. When only its undo steps cannot be read, the same state
    /// without them, and why.
    ///
    /// # Errors
    /// Why the snapshot gives no state.
    fn snapshot(&self, v: &VersionRecord) -> Result<(Started, Option<FileError>), FileError> {
        let (doc, meta) = self.load(v)?;
        let whole = self.proved(v).and_then(|()| {
            let high = match &meta {
                Some(m) => m.tag_high.clone(),
                // A snapshot written without the marks is scanned once (a cache, rebuilt from the history).
                None => line_high(self.r, self.lineage, 0, v.point.seq)?,
            };
            self.after(v.point.seq, v.point.hash()?, doc, StackState::from_record(v)?, Some(ChunkSet::from_record(&v.chunks)?), high)
        });
        let snap_ref = Some(SnapshotRef { kind: v.kind, name: v.name.clone(), seq: v.point.seq });
        match whole {
            Ok(s) => {
                // An undo among the steps after it can need steps under the snapshot too.
                if let Some((_, e @ ecad_model::ModelError::CorruptLog(_))) = &s.failure
                    && let Ok(b) = self.bare(v)
                    && b.ledger.head() > s.ledger.head()
                {
                    return Ok((Started { snap_ref, ..b }, Some(e.clone().into())));
                }
                Ok((Started { snap_ref, ..s }, None))
            }
            Err(e) => match self.bare(v) {
                Ok(s) => Ok((Started { snap_ref, ..s }, Some(e))),
                Err(_) => Err(e),
            },
        }
    }

    /// The state snapshot `v` holds, every invariant checked, at every open. Whether the history gives this snapshot is
    /// asked beside the open project (`HistoryCheck`).
    fn load(&self, v: &VersionRecord) -> Result<(Document, Option<ModelMeta>), FileError> {
        load_checked(self.r, v)
    }

    /// Whether the point of `v` is one of this branch: the chain value of its step, or, when that step does not read,
    /// of the recorded head or of the step after it.
    fn proved(&self, v: &VersionRecord) -> Result<(), FileError> {
        let (at, chain) = (v.point.seq, v.point.hash()?);
        let stored = match self.r.chain(self.branch, at) {
            // Its block does not read.
            Err(StoreError::Damaged(_)) => None,
            stored => stored?,
        };
        let same = match stored {
            _ if at == 0 => chain == self.own.seed,
            Some(stored) => stored == chain,
            None if (at, chain) == self.head => true,
            None => match at.checked_add(1) {
                Some(next) => read_rows(self.r, self.branch, next, next, chain)?.2.is_none(),
                None => false,
            },
        };
        if same { Ok(()) } else { Err(FileError::SnapshotPoint) }
    }

    /// The state of `v` with the steps after it, and no undo: for a file whose steps under the snapshot do not read.
    fn bare(&self, v: &VersionRecord) -> Result<Started, FileError> {
        self.proved(v)?;
        let (seq, chain) = (v.point.seq, v.point.hash()?);
        let (mut tail, _, _) = read_rows(self.r, self.branch, seq.saturating_add(1), self.to, chain)?;
        loop {
            let (mut doc, meta) = self.load(v)?;
            let mut high = match meta {
                Some(m) => m.tag_high,
                None => line_high(self.r, self.lineage, 0, seq).unwrap_or_default(),
            };
            let failed = tail.iter().position(|tx| match tx.clone().apply(&mut doc) {
                Ok(tx) => {
                    ecad_model::naming::tag::note_ops(&mut high, &tx.ops);
                    false
                }
                Err(_) => true,
            });
            match failed {
                Some(i) => tail.truncate(i),
                None if !tail.is_empty() && doc.check().is_err() => tail.truncate(tail.len() - 1),
                None => {
                    doc.renew_nets();
                    let at = tail.last().map_or(seq, |t| t.seq);
                    let chain = if at == seq { chain } else { self.r.chain(self.branch, at)?.unwrap_or(chain) };
                    return self.after_to(at, (at, chain), doc, StackState::default(), None, high);
                }
            }
        }
    }

    /// The branch from its start: the project's first step, or the parent's state at the fork point.
    fn first_step(&self) -> Result<Started, FileError> {
        let seed = self.own.seed;
        match self.own.fork {
            Some((pi, fseq)) => {
                let (mut doc, high) = line_state(self.r, self.lineage, pi, fseq)?;
                // Its steps were replayed: a missed update of the nets does not outlive the opening.
                doc.renew_nets();
                self.after(0, seed, doc, StackState::default(), None, high)
            }
            None => self.after(0, seed, Document::default(), StackState::default(), Some(ChunkSet::default()), HighWater::new()),
        }
    }

    fn after(&self, seq: u64, chain: Hash, doc: Document, stacks: StackState, set: Option<ChunkSet>, high: HighWater) -> Result<Started, FileError> {
        self.after_to(self.to, (seq, chain), doc, stacks, set, high)
    }

    /// `doc`, the state at step `seq` (chain value `chain`), and the steps after it up to `to`.
    fn after_to(
        &self, to: u64, (seq, chain): (u64, Hash), doc: Document, stacks: StackState, set: Option<ChunkSet>, high: HighWater,
    ) -> Result<Started, FileError> {
        let (tail, verified_chain, row_damage) = read_rows(self.r, self.branch, seq.saturating_add(1), to, chain)?;
        let history: Arc<dyn History> =
            Arc::new(StoreHistory { store: Arc::downgrade(self.store), branch: self.branch, seed: self.own.seed, lineage: self.lineage.clone() });
        let base = Base {
            seq,
            doc,
            undo: stacks.undo.clone(),
            redo: stacks.redo.clone(),
            undo_hidden: stacks.undo_hidden,
            redo_hidden: stacks.redo_hidden,
            stack_cap: stacks.cap,
            history,
        };
        let tail_len = tail.len() as u64;
        let (ledger, failure) = Ledger::from_base(base, tail, self.seed).map_err(|error| FileError::SnapshotAt { seq, error })?;
        Ok(Started { ledger, failure, snap_seq: seq, snap_chain: chain, stacks, set, high, tail_len, verified_chain, row_damage, snap_ref: None })
    }
}

/// Keep in `ledger` the bytes of every asset its document's underlays and its in-memory transactions name, read
/// through `r`: the underlays whose kept DXF the file lacks, by page number (none when every one is there). A
/// picture (an image's bytes, a part view) is not read here: it is when it is shown.
fn keep_assets(r: &Reader, ledger: &mut ecad_model::Ledger) -> Result<Vec<(String, ecad_model::objects::underlay::AssetHash)>, OpenError> {
    let doc = ledger.document();
    let mut wanted: std::collections::BTreeSet<ecad_model::objects::underlay::AssetHash> = doc.underlays().values().map(|u| u.dxf).collect();
    wanted.extend(ledger.log().iter().flat_map(|t| t.ops.iter()).filter(|op| op.pictures().is_empty()).flat_map(ecad_model::Op::assets));
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let mut missing = Vec::new();
    let mut kept = Vec::new();
    for hash in wanted {
        // One that does not read, or is not what was kept, is as good as missing.
        let stored = match r.asset(&hash.0) {
            Err(StoreError::Damaged(_)) => None,
            stored => stored?.filter(|(_, bytes)| asset_hash(bytes) == hash.0),
        };
        match stored {
            Some((media, bytes)) => kept.push((hash, ecad_model::objects::underlay::Asset { media, bytes: bytes.into() })),
            None => {
                let on = doc.underlays().values().filter(|u| u.dxf == hash);
                missing.extend(on.map(|u| (ecad_model::document::book::page_number(doc, u.page).to_string(), hash)));
            }
        }
    }
    missing.sort();
    for (hash, asset) in kept {
        ledger.keep_asset(hash, asset);
    }
    Ok(missing)
}

/// The open project of `l`, branch `branch` of the file in `store`. `file_read_only`: why nothing at all is written to
/// that file, not even a branch switch's `meta.active`; unknown `meta` names are a reason too.
pub(super) fn opened(
    store: Arc<Store>, facts: Facts, branch: BranchId, rec: BranchRecord, l: Loaded, writer: &str, file_read_only: Option<String>,
) -> Opened {
    let unknown_words = facts.unknown;
    let unknown_read_only = (!unknown_words.is_empty()).then(|| crate::disk::ReadOnly::UnknownWords(unknown_words.clone()).to_string());
    let file_read_only = file_read_only.or(unknown_read_only);
    let read_only = l.damage.or_else(|| file_read_only.clone());
    let project = Project {
        store,
        project: facts.project,
        branch,
        rec,
        lineage: l.lineage,
        head: l.head,
        names: l.names,
        cache: facts.cache,
        snap: l.snap,
        base_tag_high: l.base_tag_high,
        snap_ref: l.snap_ref,
        base_stacks: l.base_stacks,
        base_seq: l.report.snapshot_seq,
        writer: writer.to_string(),
        read_only,
        file_read_only,
        salvaged: l.report.shown.is_some(),
        created_ms: facts.created_ms,
        last_save: None,
        wrote_writer: false,
        closing: BTreeMap::new(),
        reopened: BTreeMap::new(),
    };
    Opened { project, ledger: l.ledger, report: l.report, unknown_words }
}

impl Project {
    /// Open the project in `store` on the branch it was last shown on
    /// (`meta.active`), or `main` when that is absent, unknown or not open. `seed` seeds IDs
    /// allocated after opening. Damage found while loading opens read-only, at the last state that
    /// verifies, with a report; so does a `meta.active` that does not read (on `main`).
    ///
    /// # Errors
    /// [`OpenError`] when the file is of another version, when the container facts or the branch row are unusable, or when a
    /// damaged page stopped the storage engine ([`crate::StoreError::Halted`]).
    pub fn open(store: Store, seed: u64, writer: &str) -> Result<Opened, OpenError> {
        let store = Arc::new(store);
        // A damaged page that stopped the storage engine refuses the file, in the engine's words, whatever
        // check was reading when it happened: nothing more can be read to open it at an earlier state.
        Self::open_store(&store, seed, writer).map_err(|e| store.halted().map_or(e, OpenError::Store))
    }

    /// [`Project::open`] over a store other readers hold too: the same file, opened again.
    pub(crate) fn open_shared(store: &Arc<Store>, writer: &str) -> Result<Opened, OpenError> {
        Self::open_store(store, 0, writer)
    }

    /// [`Project::open`], and when the project does not open whole, what can be proved of it ([`super::salvage`]):
    /// read-only, with [`Report::shown`] saying which state it is. `again` opens the same file once more, for reading
    /// only; the file is let go of before this returns the project, which then lives in a copy in memory. `unwritable` is
    /// asked about a project that did open whole: why a save could not reach the file ([`Store::unwritable`]), which is
    /// damage like any other.
    ///
    /// # Errors
    /// As [`Project::open`], but for damage: [`OpenError::NothingSound`] when no state can be proved.
    pub fn open_sound(
        store: Store, again: Again<'_>, unwritable: &dyn Fn() -> Option<StoreError>, seed: u64, writer: &str,
    ) -> Result<Opened, OpenError> {
        let store = Arc::new(store);
        let view = store.reader();
        let found = match view.as_ref().map_err(|e| OpenError::Store(e.clone())).and_then(|r| Self::open_at(&store, r, seed, writer)) {
            Ok(Opened { report: Report { damage: Some(d), .. }, .. }) => d,
            Err(OpenError::Store(e @ (StoreError::Busy | StoreError::Denied(_)))) => return Err(OpenError::Store(e)),
            Err(OpenError::Store(e)) => Damage { seq: None, detail: store.halted().unwrap_or(e).to_string() },
            Err(OpenError::Damaged(e)) => Damage { seq: None, detail: store.halted().map_or(e.to_string(), |h| h.to_string()) },
            Ok(whole) => match unwritable() {
                Some(why) => Damage { seq: None, detail: why.to_string() },
                None => return Ok(whole),
            },
            refused => return refused,
        };
        salvage::open(view.ok().map(|r| (r, store)), again, seed, writer, found)
    }

    /// What can be read of a file found damaged after it was opened ([`Project::open_sound`]).
    ///
    /// # Errors
    /// [`OpenError::NothingSound`].
    pub(crate) fn read_damaged(again: Again<'_>, writer: &str) -> Result<Opened, OpenError> {
        salvage::open(None, again, 0, writer, Damage { seq: None, detail: "it was found damaged after it was opened".into() })
    }

    fn open_store(store: &Arc<Store>, seed: u64, writer: &str) -> Result<Opened, OpenError> {
        Self::open_at(store, &store.reader()?, seed, writer)
    }

    /// The project as `r` sees it, whatever is saved meanwhile.
    fn open_at(store: &Arc<Store>, r: &Reader, seed: u64, writer: &str) -> Result<Opened, OpenError> {
        let facts = read_facts(r)?;
        let (main, main_rec) = main_branch(r, facts.project)?;
        let (branch, rec) = match facts.active.filter(|a| *a != main) {
            Some(a) => match r.branch(a)? {
                Some(rec) if rec.status == BranchStatus::Open => (a, rec),
                _ => (main, main_rec),
            },
            None => (main, main_rec),
        };
        let mut l = load_branch(store, r, facts.project, &facts.cache, branch, &rec, seed)?;
        if let Some(detail) = facts.active_damage.clone()
            && l.damage.is_none()
        {
            l.damage = Some(format!("the file is damaged ({detail})"));
            l.report.damage = Some(Damage { seq: None, detail });
        }
        let file_read_only = (!store.writable()).then(|| "it is open in another session".to_string());
        Ok(opened(store.clone(), facts, branch, rec, l, writer, file_read_only))
    }

    /// Write `ledger`'s whole history into the empty database `store` as a new project file:
    /// `main` from the project root, a snapshot for every named version, and a snapshot at the
    /// head.
    ///
    /// # Errors
    /// [`SaveError`]; nothing is committed. `every` outside [`SNAPSHOT_EVERY_RANGE`] is refused
    /// (an open would refuse the file).
    pub fn create(
        store: Store, project: ProjectId, ledger: &Ledger, created_ms: Option<u64>, writer: &str, every: u64,
    ) -> Result<(Project, Saved), SaveError> {
        if ledger.base() != 0 {
            return Err(SaveError::Encode(FileError::WholeHistory));
        }
        if !(SNAPSHOT_EVERY_RANGE.0..=SNAPSHOT_EVERY_RANGE.1).contains(&every) {
            return Err(SaveError::Encode(FileError::SnapshotEvery));
        }
        let store = Arc::new(store);
        let branch = BranchId::main_of(project.0);
        let seed = chain::seed(ChainKind::Project, project.0);
        let mut w = store.writer()?;
        let mut saved = Saved { first_seq: 1, last_seq: ledger.head(), ..Saved::default() };
        // Rows, and the chain value of every point.
        let mut chains = Vec::with_capacity(ledger.log().len() + 1);
        chains.push(seed);
        let mut prev = seed;
        // The snapshot at the head comes with them, so they go in as blocks, but for those that do not fill one.
        let mut run = Run::new(prev);
        let mut names = Names::default();
        for tx in ledger.log() {
            let (bytes, hash) = encode_tx(tx, &prev, &mut names).map_err(SaveError::Encode)?;
            if !run.takes(bytes.len()) {
                saved.bytes += w.append_run(branch, &run)?;
                run = Run::new(prev);
            }
            run.push(tx.seq, hash, bytes);
            chains.push(hash);
            prev = hash;
        }
        if run.is_full() {
            saved.bytes += w.append_run(branch, &run)?;
        } else {
            for (seq, chain, record) in run.steps() {
                saved.bytes += w.append_tx(branch, *seq, chain, record)?;
            }
        }
        saved.bytes += w.put_names(branch, &names)?;
        let assets = super::save::asset_rows(|_| Ok(false), ledger, ledger.log())?;
        crate::batch::put_all(assets, &mut w, &mut saved)?;
        // Version snapshots, then the head: one forward pass over the log.
        let doc_end = ledger.document();
        let mut points: Vec<(u64, RowKind, String)> = Vec::new();
        for (name, at) in doc_end.versions() {
            points.push((*at, RowKind::of(name), name.key()));
        }
        points.push((ledger.head(), RowKind::Auto, auto_name(ledger.head())));
        points.sort();
        let mut doc = Document::default();
        let mut stacks = StackState::default();
        let mut done = 0u64;
        let mut snap = (0u64, ChunkSet::default());
        let mut first = true;
        let mut latest: Option<SnapshotRef> = None;
        let mut high = HighWater::new();
        for (at, kind, name) in points {
            let range = ledger.log().get(done as usize..at as usize).unwrap_or_default();
            let mut dirty = Dirty::default();
            for tx in range {
                for op in &tx.ops {
                    op.apply(&mut doc).map_err(|error| SaveError::Encode(FileError::Replay { seq: tx.seq, error }))?;
                }
                dirty.add_ops(&tx.ops);
                ecad_model::naming::tag::note_ops(&mut high, &tx.ops);
            }
            stacks.advance(range);
            done = at;
            let meta = ModelMeta { tag_high: high.clone() };
            let (set, new) = if first { chunks::build_full(&doc, &meta) } else { chunks::build_incremental(&doc, &snap.1, &dirty, &meta) }
                .map_err(SaveError::Encode)?;
            first = false;
            for p in &new {
                let n = w.put_chunk(&p.hash, &p.body)?;
                saved.bytes += n;
                saved.chunks_written += usize::from(n > 0);
            }
            let chain = chains.get(at as usize).copied().unwrap_or(seed);
            let release = Rev::from_key(&name).filter(|_| kind == RowKind::REVISION).and_then(|rev| revision_of(doc_end, rev));
            let rec = stacks.record();
            w.put_version(
                branch,
                &VersionRecord {
                    kind,
                    name: name.clone(),
                    point: Point::new(at, &chain),
                    chunks: set.to_record(),
                    release,
                    undo: rec.0,
                    redo: rec.1,
                    undo_hidden: rec.2,
                    redo_hidden: rec.3,
                    stack_cap: STACK_CAP,
                    description: None,
                    merge: None,
                },
            )?;
            saved.snapshots += 1;
            latest = Some(SnapshotRef { kind, name, seq: at });
            snap = (at, set);
        }
        let mut cache = Cache { every, ..Cache::default() };
        if let Some(l) = &latest {
            cache.latest.insert(branch.hex(), l.clone());
        }
        let head = (ledger.head(), prev);
        let rec = BranchRecord::main(Point::new(head.0, &head.1));
        w.put_branch(branch, &rec)?;
        w.set_meta("format", &json!(FORMAT_PROJECT))?;
        w.set_meta("container_version", &json!(CONTAINER_VERSION))?;
        w.set_meta("schema_version", &json!(SCHEMA_VERSION))?;
        w.set_meta("codec", &json!(CODEC))?;
        w.set_meta("file_id", &json!(project.hex()))?;
        w.set_meta("writer", &json!(writer))?;
        w.set_meta("created_ms", &json!(created_ms))?;
        w.set_meta("cache", &serde_json::to_value(&cache).map_err(|e| SaveError::Encode(FileError::json(&e)))?)?;
        w.commit()?;
        let lineage = Arc::new(vec![Line { branch, seed, fork: None }]);
        let me = Project {
            store,
            project,
            branch,
            rec,
            lineage,
            head,
            names,
            cache,
            snap: Snap { seq: snap.0, set: Some(snap.1) },
            base_tag_high: HighWater::new(),
            snap_ref: latest,
            base_stacks: StackState::default(),
            base_seq: 0,
            writer: writer.to_string(),
            read_only: None,
            file_read_only: None,
            salvaged: false,
            created_ms,
            last_save: Some(saved.clone()),
            wrote_writer: true,
            closing: BTreeMap::new(),
            reopened: BTreeMap::new(),
        };
        Ok((me, saved))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_model::{Author, ObjectRef, Op};
    use ecad_store::dev::power::PowerLoss;

    /// Another session saves while this one opens: the project opens at the state it began to read, undamaged.
    #[test]
    fn a_save_during_an_open_does_not_look_like_damage() -> Result<(), Box<dyn std::error::Error>> {
        let edit = |l: &mut Ledger, key: &str| {
            let op = Op::SetProperty { object: ObjectRef::Project, key: key.into(), before: None, after: Some("v".into()) };
            l.commit(Author::User, "Property", vec![op]).map(|_| ())
        };
        let mut ledger = Ledger::new(1);
        edit(&mut ledger, "one")?;
        let store = Store::with_backend(PowerLoss::default())?;
        let (mut p, _) = Project::create(store, ProjectId(7), &ledger, None, "first", 500)?;
        ledger.mark_persisted(ledger.head())?;
        let before = (ledger.head(), ledger.document().clone());

        let r = p.store.reader()?;
        for key in ["two", "three"] {
            edit(&mut ledger, key)?;
            p.save(&mut ledger)?;
        }

        let o = Project::open_at(&p.store, &r, 9, "second")?;
        assert_eq!(o.report.damage.map(|d| d.detail), None);
        assert_eq!((o.ledger.head(), o.ledger.document()), (before.0, &before.1));
        Ok(())
    }
}
