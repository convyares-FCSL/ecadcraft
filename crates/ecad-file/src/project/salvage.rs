//! What a damaged file still gives: the newest state of the project that can be proved.
//!
//! 1. Every row that can still be read is copied into a database in memory, each checked on its own: a transaction
//!    and a block of steps against their chain values, a chunk and an asset against their hashes, the other rows by decoding them. A page the
//!    storage engine stops at takes the rows on it, not the rows around it ([`readable`]).
//! 2. The project is opened from that copy by the same reader as any file ([`load_branch`]): the newest snapshot that
//!    is whole and the steps after it as far as the chain holds, else an older one, else from the first step. The
//!    branch is the one shown last; another is shown only when that one gives nothing, and the report says so.
//!
//! The damaged file is only read, and is let go of before the project is shown. From then on the copy in memory stands
//! for it, so nothing the storage engine would stop at is read again.
//!
//! Excludes repairing the file, and pages the storage engine cannot find its way to: a file whose first pages are gone
//! gives nothing.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use ecad_model::Document;
use serde_json::Value;

use super::Opened;
use super::lineage::{Line, line_state, lineage, load_snapshot};
use super::open::{load_branch, main_branch_pub, opened, read_facts};
use super::report::{Damage, LostBranch, OpenError, Shown};
use crate::chain::{self, ChainKind};
use crate::chunks::{ModelMeta, build_full};
use crate::compact::Names;
use crate::schema::{
    AssetRow, BranchId, BranchRecord, BranchStatus, Cache, META_NAMES, Point, RowKind, SNAPSHOT_EVERY_RANGE, VersionRecord, asset_hash, chunk_hash,
    key_seq, version_key,
};
use crate::steps::StepRow;
use crate::store::{Reader, Store, StoreError, TABLES, Writer};
use crate::{FileError, pack};

/// Opens the file once more, for reading only: a handle the storage engine stopped on is never used again.
pub type Again<'a> = &'a dyn Fn() -> Result<Store, StoreError>;

/// How often the storage engine may stop in one table before what is left of it is given up. Each stop costs a new
/// handle, and the places tried are spread evenly over what is missing.
const MAX_STOPS: u32 = 200;

/// The damaged file, read through one view for as long as that reads, and opened again whenever a read of it failed.
/// Whoever opened the file sees to it that every view is of one moment ([`crate::disk`]).
struct Source<'a> {
    open: Option<(Reader, Arc<Store>)>,
    again: Again<'a>,
}

impl Source<'_> {
    fn read<T>(&mut self, f: impl FnOnce(&Reader) -> Result<T, StoreError>) -> Result<T, StoreError> {
        let (r, store) = match self.open.take() {
            Some(open) => open,
            None => {
                let store = Arc::new((self.again)()?);
                (store.reader()?, store)
            }
        };
        let read = f(&r);
        if read.is_ok() {
            self.open = Some((r, store));
        }
        read
    }

    /// Read `table` from key `lo` to `hi`, or `back` from `hi` to `lo`, until the end or a place that does not read:
    /// the last key read, and whether it got to the end.
    fn sweep(&mut self, table: &str, (lo, hi): (&[u8], &[u8]), back: bool, each: &mut dyn FnMut(&[u8], &[u8])) -> (Option<Vec<u8>>, bool) {
        let mut last = None;
        let whole = self.read(|r| {
            r.rows(table, lo, hi, back, &mut |k, v| {
                last = Some(k.to_vec());
                each(k, v);
            })
        });
        (last, whole.is_ok())
    }

    /// Every row of `table` that can be reached: from the front to the first place that does not read, from the back to
    /// the last one, then from the middle of what is missing, again and again. Says whether that was all of it.
    fn table(&mut self, table: &str, each: &mut dyn FnMut(&[u8], &[u8])) -> bool {
        let (lo, hi) = match table {
            "branches" | "names" => (vec![0; 16], vec![0xFF; 16]),
            "transactions" => (vec![0; 24], vec![0xFF; 24]),
            "chunks" | "assets" => (vec![0; 32], vec![0xFF; 32]),
            _ => (Vec::new(), vec![0xFF; 64]),
        };
        let (first, whole) = self.sweep(table, (&lo, &hi), false, each);
        if whole {
            return true;
        }
        let (last, whole) = self.sweep(table, (&lo, &hi), true, each);
        if whole {
            return true;
        }
        if table == "meta" {
            for name in META_NAMES {
                if let Ok(Some(v)) = self.read(|r| r.meta(name)) {
                    each(name.as_bytes(), &v);
                }
            }
            return false;
        }
        let mut stops = 2;
        let mut missing = VecDeque::from([(first.unwrap_or(lo), last.unwrap_or(hi))]);
        while let Some((a, b)) = missing.pop_front().filter(|_| stops < MAX_STOPS) {
            let Some(mid) = middle(&a, &b) else { continue };
            let (up, whole) = self.sweep(table, (&mid, &b), false, each);
            if !whole {
                stops += 1;
                missing.push_back((up.unwrap_or_else(|| mid.clone()), b));
            }
            let (down, whole) = self.sweep(table, (&a, &mid), true, each);
            if !whole {
                stops += 1;
                missing.push_back((a, down.unwrap_or(mid)));
            }
        }
        false
    }
}

/// Every row that can be reached, as (table, key, stored value), table by table in the order of [`TABLES`], sound or not. Returns
/// the tables of which some rows may be missing. It reads through `view` as long as that reads, then through what `again` opens.
pub fn reachable_rows(view: Option<(Reader, Arc<Store>)>, again: Again<'_>, each: &mut dyn FnMut(&'static str, &[u8], &[u8])) -> Vec<&'static str> {
    let mut source = Source { open: view, again };
    TABLES.into_iter().filter(|table| !source.table(table, &mut |k, v| each(table, k, v))).collect()
}

/// The key half way between `a` and `b`; `None` when there is none between them.
fn middle(a: &[u8], b: &[u8]) -> Option<Vec<u8>> {
    let n = a.len().max(b.len());
    let at = |k: &[u8], i: usize| u16::from(k.get(i).copied().unwrap_or(0));
    let mut carry = 0;
    let mut sum: Vec<u16> = (0..n)
        .rev()
        .map(|i| {
            let s = at(a, i) + at(b, i) + carry;
            carry = s >> 8;
            s & 0xFF
        })
        .collect();
    sum.reverse();
    let mid: Vec<u8> = sum
        .into_iter()
        .map(|s| {
            let s = (carry << 8) | s;
            carry = s & 1;
            u8::try_from(s >> 1).unwrap_or(u8::MAX)
        })
        .collect();
    (mid.as_slice() > a && mid.as_slice() < b).then_some(mid)
}

/// Whether a stored row is what was written, as far as it can say so itself.
fn sound(table: &str, k: &[u8], v: &[u8]) -> bool {
    match table {
        "meta" => match std::str::from_utf8(k) {
            Ok("cache") => serde_json::from_slice::<Cache>(v).is_ok_and(|c| (SNAPSHOT_EVERY_RANGE.0..=SNAPSHOT_EVERY_RANGE.1).contains(&c.every)),
            Ok("active") => serde_json::from_slice::<BranchId>(v).is_ok(),
            Ok(name) if META_NAMES.contains(&name) => serde_json::from_slice::<Value>(v).is_ok(),
            // A word of another ECAD: kept as it is.
            other => other.is_ok(),
        },
        "branches" => serde_json::from_slice::<BranchRecord>(v).is_ok_and(|b| b.head.hash().is_ok()),
        "names" => Names::of_row(v).is_ok(),
        // A step in a row of its own is checked against its chain value once the row before it is there ([`unlinked`]).
        "transactions" => k.try_into().is_ok_and(|k| StepRow::read(key_seq(k), v).and_then(|r| r.steps()).is_ok()),
        "versions" => serde_json::from_slice::<VersionRecord>(v).is_ok_and(|r| {
            let branch = k.first_chunk::<16>().copied().map(BranchId);
            branch.is_some_and(|b| version_key(b, r.kind, &r.name) == k)
        }),
        "chunks" => v.split_first().is_some_and(|(flag, body)| pack::unpack(*flag, body).is_ok_and(|b| chunk_hash(&b).as_slice() == k)),
        "assets" => AssetRow::read(v).is_ok_and(|r| r.bytes().is_ok_and(|b| asset_hash(&b).as_slice() == k)),
        _ => false,
    }
}

/// The rows of the damaged file that read and are sound, in a database in memory; and whether the file named the branch
/// it was shown on in a way that does not read.
fn readable(source: &mut Source<'_>) -> Result<(Store, bool), StoreError> {
    let store = Store::from_bytes(Vec::new())?;
    let mut w = store.writer()?;
    let mut lost_active = false;
    let mut failed = None;
    for table in TABLES {
        source.table(table, &mut |k, v| {
            if !sound(table, k, v) {
                lost_active |= table == "meta" && k == b"active";
            } else if let Err(e) = w.put_row(table, k, v) {
                failed.get_or_insert(e);
            }
        });
    }
    if let Some(e) = failed {
        return Err(e);
    }
    w.commit()?;
    let r = store.reader()?;
    let mut apart = Vec::new();
    for (branch, _) in r.branches()? {
        apart.extend(unlinked(&r, branch)?.into_iter().map(|seq| (branch, seq)));
    }
    drop(r);
    if !apart.is_empty() {
        let mut w = store.writer()?;
        for (branch, seq) in apart {
            w.drop_row(branch, seq)?;
        }
        w.commit()?;
    }
    Ok((store, lost_active))
}

/// The steps of `branch` in rows of their own that do not fit the chain value of the row before them. One whose row before is
/// lost cannot be asked; whoever reads it has a chain value from elsewhere, or does not read it.
fn unlinked(r: &Reader, branch: BranchId) -> Result<Vec<u64>, StoreError> {
    let mut out = Vec::new();
    let mut before: Option<(u64, chain::Hash)> = None;
    r.each_step_row(branch, 0..=u64::MAX, &mut |key, value| {
        let Ok(row) = StepRow::read(key, value) else { return Ok(true) };
        if let StepRow::Step { seq, chain, .. } = row
            && let Some((_, prev)) = before.filter(|(last, _)| last.checked_add(1) == Some(seq))
            && row.unpacked().is_ok_and(|record| chain::tx_hash(&prev, &record) != chain)
        {
            out.push(seq);
        }
        before = Some((row.last(), row.chain()));
        Ok(true)
    })?;
    Ok(out)
}

/// Put right in the copy what the other rows prove: a branch head that names its last row by a wrong number, and the row
/// of `main`, which holds nothing but its head. Whether the head of `main` is as it was recorded.
fn mend(store: &Store, main: BranchId, seed: chain::Hash, main_reads: bool) -> Result<(), StoreError> {
    let r = store.reader()?;
    let last = |b: BranchId| -> Result<Option<(u64, chain::Hash)>, StoreError> {
        let Some(seq) = r.last_seq(b)? else { return Ok(None) };
        Ok(r.chain(b, seq)?.map(|c| (seq, c)))
    };
    let mut put: Vec<(BranchId, BranchRecord)> = Vec::new();
    for (id, mut rec) in r.branches()? {
        if let Some((seq, chain)) = last(id)?
            && seq != rec.head.seq
            && rec.head.hash().ok() == Some(chain)
        {
            rec.head = Point::new(seq, &chain);
            put.push((id, rec));
        }
    }
    if !main_reads {
        let (seq, chain) = last(main)?.unwrap_or((0, seed));
        put.push((main, BranchRecord::main(Point::new(seq, &chain))));
    }
    drop(r);
    let mut w = store.writer()?;
    for (id, rec) in &put {
        w.put_branch(*id, rec)?;
    }
    w.commit()
}

/// Make the list of names of each branch that lost it again from what its steps carry, as far as they are there without a gap.
pub(crate) fn mend_names(store: &Store) -> Result<(), StoreError> {
    let r = store.reader()?;
    let mut left: Vec<(BranchId, BranchRecord)> = r.branches()?;
    let mut names: BTreeMap<BranchId, Names> = BTreeMap::new();
    let mut w = store.writer()?;
    // Each branch after its parent; one whose parent is lost, or that is its own ancestor, starts with none.
    while !left.is_empty() {
        let waits = |b: &BranchRecord| b.parent.is_some_and(|p| left.iter().any(|(id, _)| *id == p));
        let i = left.iter().position(|(_, b)| !waits(b)).unwrap_or(0);
        let (id, rec) = left.swap_remove(i);
        let found = match r.names(id) {
            Ok(found) => found,
            Err(StoreError::Damaged(_)) => {
                let start = rec.parent.and_then(|p| names.get(&p)).zip(rec.fork_point);
                let made = r.names_carried(id, start.map(|(n, fork)| n.clone().at(fork.seq).forked()).unwrap_or_default())?;
                w.put_names(id, &made)?;
                made
            }
            Err(e) => return Err(e),
        };
        names.insert(id, found);
    }
    drop(r);
    w.commit()
}

/// When step `seq` of the first line of `lineage` was made; at its start, the step it forks after.
fn time_of(r: &Reader, lineage: &[Line], seq: u64) -> Option<u64> {
    let (mut i, mut at) = (0, seq);
    loop {
        let line = lineage.get(i)?;
        if at > 0 {
            let record = crate::record::value(&r.step(line.branch, at).ok()??.record, &r.names(line.branch).ok()?).ok()?;
            return record.get("time_ms")?.as_u64();
        }
        (i, at) = line.fork?;
    }
}

/// Whether there is anything to show: a page and a layer to draw on.
fn shows_something(doc: &Document) -> bool {
    !doc.page_order().is_empty() && doc.drawing_layer().is_some() && doc.check().is_ok()
}

/// Open what can be proved of a damaged file, read-only: through `view` for as long as that reads, then opened anew with
/// `again`. `found` is what was wrong with it.
///
/// # Errors
/// [`OpenError::NothingSound`]: no state of any branch can be proved. The file is as it was.
pub(super) fn open(view: Option<(Reader, Arc<Store>)>, again: Again<'_>, seed: u64, writer: &str, found: Damage) -> Result<Opened, OpenError> {
    let mut source = Source { open: view, again };
    let nothing = || OpenError::NothingSound(found.detail.clone());
    let (kept, lost_active) = readable(&mut source).map_err(|_| nothing())?;
    drop(source);
    let kept = Arc::new(kept);
    let mut facts = kept.reader().map_err(OpenError::Store).and_then(|r| read_facts(&r)).map_err(|_| nothing())?;
    // Every snapshot is tried, the newest first: which one was the latest is no help here.
    facts.cache.latest.clear();
    let main = BranchId::main_of(facts.project.0);
    let main_reads = main_branch_pub(&kept.reader()?, facts.project).is_ok();
    mend(&kept, main, chain::seed(ChainKind::Project, facts.project.0), main_reads)?;
    mend_names(&kept)?;

    let r = kept.reader()?;
    let rows: Vec<(BranchId, BranchRecord)> = r.branches()?;
    let row = |id: BranchId| rows.iter().find(|(b, _)| *b == id).map(|(_, r)| r);
    let open: Vec<BranchId> = rows.iter().filter(|(_, r)| r.status == BranchStatus::Open).map(|(id, _)| *id).collect();
    // The branch shown last; `main` when that one was closed, as for a sound file.
    let wanted = facts.active.filter(|a| row(*a).is_none_or(|r| r.status == BranchStatus::Open)).unwrap_or(main);
    let mut order = vec![wanted, main];
    order.extend(open.iter().copied().filter(|b| *b != wanted && *b != main));
    for (i, id) in order.into_iter().enumerate() {
        let Some(rec) = row(id).filter(|r| r.status == BranchStatus::Open) else { continue };
        let Ok(mut l) = load_branch(&kept, &r, facts.project, &facts.cache, id, rec, seed) else { continue };
        if !shows_something(l.ledger.document()) {
            continue;
        }
        let at = l.report.verified_seq;
        l.report.shown = Some(Shown {
            time_ms: time_of(&r, &l.lineage, at),
            missing: (id != main || main_reads).then(|| rec.head.seq.saturating_sub(at)),
            branch: rec.name.clone(),
            instead_of: if i > 0 && id != wanted {
                Some(LostBranch { name: row(wanted).map(|r| r.name.clone()) })
            } else {
                (lost_active && open.len() > 1).then_some(LostBranch { name: None })
            },
        });
        for i in l.ledger.document().images().values() {
            if !r.has_asset(&i.hash.0)? {
                l.report.lost_pictures.push(i.name.to_string());
            }
        }
        for view in l.ledger.document().part_views() {
            l.report.lost_views += usize::from(!r.has_asset(&view.0)?);
        }
        let why = format!("the file is damaged ({})", found.detail);
        l.damage = Some(why.clone());
        l.report.damage = Some(found);
        let rec = rec.clone();
        drop(r);
        return Ok(opened(kept, facts, id, rec, l, writer, Some(why)));
    }
    Err(nothing())
}

/// Make the snapshots in `w`, a copy of the salvaged file `r`, whole again: an automatic one with a part lost goes, and
/// the parts of a named version or a revision are made again from the steps that lead to it. Steps of `cut.0` after
/// `cut.1` are not in the copy.
pub(super) fn whole_snapshots(r: &Reader, w: &mut Writer, project: ecad_model::ProjectId, cut: (BranchId, u64)) -> Result<(), FileError> {
    for (branch, _) in r.branches()? {
        for kind in [RowKind::Auto, RowKind::VERSION, RowKind::REVISION] {
            for mut v in r.versions(branch, kind)? {
                if (branch == cut.0 && v.point.seq > cut.1) || load_snapshot(r, &v).is_ok() {
                    continue;
                }
                w.remove_version(branch, kind, &v.name)?;
                if kind != RowKind::Auto {
                    let (doc, tag_high) = line_state(r, &lineage(r, project, branch)?, 0, v.point.seq)?;
                    let (set, chunks) = build_full(&doc, &ModelMeta { tag_high })?;
                    for c in &chunks {
                        w.put_chunk(&c.hash, &c.body)?;
                    }
                    v.chunks = set.to_record();
                    w.put_version(branch, &v)?;
                }
            }
        }
    }
    Ok(())
}
