//! Steps packed in blocks ([`ecad_file::steps`]): the same steps and chain values whichever way they are stored, packed in
//! the write of a snapshot or not at all, and a damaged block that costs its own steps only.

use std::path::Path;

use crate::common::*;
use crate::container::files::{TempDir, edits};
use ecad_file::chain::{self, ChainKind, Hash};
use ecad_file::schema::{self, BranchId, RowKind};
use ecad_file::steps::{BLOCK_STEPS, StepRow};
use ecad_file::{Project, Store};
use ecad_model::*;
use ecad_store::dev::power::{CrashMode, PowerLoss, Rng};

const BLOCK: u64 = BLOCK_STEPS as u64;

fn main_branch() -> BranchId {
    BranchId::main_of(PROJECT.0)
}

/// The first and last step of every row of main, in order.
fn rows(s: &Store) -> Vec<(u64, u64)> {
    let r = s.reader().unwrap();
    let rows = r.step_rows(main_branch(), 0..=u64::MAX).unwrap();
    rows.iter().map(|(k, v)| StepRow::read(*k, v).unwrap()).map(|r| (r.first(), r.last())).collect()
}

/// The blocks among [`rows`].
fn blocks(s: &Store) -> Vec<(u64, u64)> {
    rows(s).into_iter().filter(|(a, b)| a < b).collect()
}

/// The chain values of `log` on main, worked out here from the records: the one after step `n` at `n`.
fn chains(log: &[Transaction]) -> Vec<Hash> {
    let mut out = vec![chain::seed(ChainKind::Project, PROJECT.0)];
    for record in records_of(log) {
        out.push(chain::tx_hash(out.last().unwrap(), &record));
    }
    out
}

/// Every step of main in `s` is the one in `log`, however it is asked for, and so is its chain value.
fn assert_holds(s: &Store, log: &[Transaction], why: &str) {
    let r = s.reader().unwrap();
    let main = main_branch();
    let want = chains(log);
    let head = log.len() as u64;
    assert_eq!(r.step_count(main).unwrap(), head, "{why}");
    assert_eq!(r.last_seq(main).unwrap(), Some(head), "{why}");
    let all = r.steps(main, 1, head, Some(want[0])).unwrap();
    assert!(all.stopped.is_none() && all.steps.len() as u64 == head, "{why}: {:?}", all.stopped);
    let names = r.names(main).unwrap();
    for (step, tx) in all.steps.iter().zip(log) {
        let value = ecad_file::record::value(&step.record, &names).unwrap();
        assert_eq!(ecad_file::record::decode_tx(&value).unwrap(), ecad_file::record::recorded(tx).unwrap(), "{why}");
        assert_eq!((step.seq, step.chain), (tx.seq, want[tx.seq as usize]), "{why}");
        assert_eq!(r.chain(main, tx.seq).unwrap(), Some(step.chain), "{why}");
        assert_eq!(r.step(main, tx.seq).unwrap().as_ref(), Some(step), "{why}");
    }
    assert_eq!((r.step(main, head + 1).unwrap(), r.chain(main, head + 1).unwrap()), (None, None), "{why}");
}

/// A saved project whose steps are partly packed, and its whole log.
fn packed(p: &Path, every: u64, rounds: usize) -> (Project, Fixture) {
    let mut f = fixture();
    let (mut proj, _) = Project::create(Store::create(p).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, every).unwrap();
    f.ledger.mark_persisted(f.ledger.head()).unwrap();
    for n in 0..rounds {
        edits(&mut f, 1 + n * 7 % 40);
        proj.save(&mut f.ledger).unwrap();
    }
    (proj, f)
}

#[test]
fn every_step_reads_the_same_packed_and_by_itself() {
    let dir = TempDir::in_memory("blocks-same");
    let p = dir.path("p.ecadproj");
    let (proj, f) = packed(&p, 50, 18);
    let log = f.ledger.full_log().unwrap();
    let head = f.ledger.head();
    let made = blocks(proj.store());
    assert!(made.len() > 2 && made.iter().all(|(a, b)| b - a + 1 == BLOCK), "{made:?}");
    assert!(made.last().unwrap().1 < head && rows(proj.store()).len() > made.len(), "the newest steps are not packed");
    assert_holds(proj.store(), &log, "as saved");
    // Ranges that start and end anywhere, with nothing told of what is before them.
    let r = proj.store().reader().unwrap();
    let want = chains(&log);
    let mut rng = Rng::new(0xB10C);
    let mut ranges: Vec<(u64, u64)> = (0..200).map(|_| (2 + rng.below(head - 1), 1 + rng.below(head))).collect();
    ranges.extend([(BLOCK, BLOCK + 1), (BLOCK + 1, BLOCK + 1), (2, BLOCK), (BLOCK, BLOCK)]);
    for (from, to) in ranges {
        let got = r.steps(main_branch(), from, to, None).unwrap();
        assert_eq!((got.before, got.stopped.is_none()), (want[from as usize - 1], true), "{from}..={to}");
        let seqs: Vec<u64> = got.steps.iter().map(|s| s.seq).collect();
        assert_eq!(seqs, (from..=to).collect::<Vec<_>>());
        let shown = proj.tx_display(main_branch(), from, to).unwrap();
        assert_eq!(shown, recorded(log.get(from as usize - 1..to as usize).unwrap_or_default()), "{from}..={to}");
        let times: Vec<(u64, Option<u64>)> = shown.iter().map(|t| (t.seq, t.time_ms)).collect();
        assert_eq!(proj.step_times(main_branch(), from, to).unwrap(), times, "{from}..={to}");
        // Another chain value before it is refused.
        if from <= to {
            let wrong = r.steps(main_branch(), from, to, Some([7; 32])).unwrap();
            assert!(wrong.steps.is_empty() && wrong.stopped.is_some_and(|(seq, _)| seq == from), "{from}..={to}");
        }
    }
    drop(r);
    drop(proj);

    // Opened again: undo goes back past what is in memory, through the blocks, to the first step.
    let mut o = Project::open(Store::open(&p, true).unwrap(), SEED, WRITER).unwrap();
    assert!(o.report.damage.is_none());
    assert_eq!(o.ledger.full_log().unwrap(), log);
    for seq in [1, BLOCK - 1, BLOCK, BLOCK + 1, 2 * BLOCK + 9, head] {
        assert_eq!(o.ledger.state_at(seq).unwrap(), f.ledger.state_at(seq).unwrap(), "{seq}");
    }
    let mut same = f.ledger;
    let mut undone = 0;
    while same.undo(Author::User).is_ok() {
        o.ledger.undo(Author::User).unwrap();
        assert_eq!(o.ledger.document(), same.document(), "after {undone}");
        undone += 1;
    }
    assert!(undone > 2 * BLOCK && o.ledger.undo(Author::User).is_err());
    let v = ecad_file::verify::verify(o.project.store());
    assert!(v.ok, "{:#?}", v.lines);
}

/// A step is a row of its own when it is written; the snapshot after it packs it. A named version is such a snapshot.
#[test]
fn steps_are_packed_with_a_snapshot_and_not_before() {
    let dir = TempDir::in_memory("blocks-when");
    let (mut proj, mut f) = packed(&dir.path("p.ecadproj"), 100_000, 0);
    let before = rows(proj.store());
    while f.ledger.head() < 3 * BLOCK {
        edits(&mut f, 9);
        proj.save(&mut f.ledger).unwrap();
    }
    assert_eq!(rows(proj.store()).len() - before.len(), (f.ledger.head() - before.last().unwrap().1) as usize, "no snapshot, so none is packed");
    let at = f.ledger.head();
    f.commit("Name", vec![Op::NameVersion { name: PointName::version("Issue A").unwrap(), at, description: None }]);
    proj.save(&mut f.ledger).unwrap();
    let made = blocks(proj.store());
    assert_eq!(made.last().unwrap().1, at / BLOCK * BLOCK, "{made:?}");
    assert_holds(proj.store(), &f.ledger.full_log().unwrap(), "after the version");
}

/// The power goes at every disk operation of a save that packs: what is there after it is the project before that save or
/// after it, whole, with its blocks or without them.
#[test]
fn a_power_cut_at_any_moment_of_the_packing_loses_nothing() {
    let start = PowerLoss::default();
    let mut f = fixture();
    let every = 2 * BLOCK;
    let (mut proj, _) = Project::create(Store::with_backend(start.clone()).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, every).unwrap();
    f.ledger.mark_persisted(f.ledger.head()).unwrap();
    while f.ledger.head() + 20 < proj.snapshot_seq() + every {
        edits(&mut f, 5);
        proj.save(&mut f.ledger).unwrap();
    }
    let blocks_before = blocks(proj.store()).len();
    drop(proj);
    let image = start.crash(&mut Rng::new(1), CrashMode::Reordered);
    let log_before = f.ledger.full_log().unwrap();
    edits(&mut f, 30);
    let log_after = f.ledger.full_log().unwrap();

    // The same save from the same file, cut after `cut` operations; how many it takes, the disk after it.
    let save = |cut: Option<u64>| {
        let disk = PowerLoss::from_image(image.clone());
        let mut o = Project::open(Store::with_backend(disk.clone()).unwrap(), 1, WRITER).unwrap();
        for tx in &log_after[log_before.len()..] {
            o.ledger.commit(tx.author.clone(), &tx.label, tx.ops.clone()).unwrap();
        }
        let head = o.ledger.head();
        if let Some(n) = cut {
            disk.cut_after(n);
        }
        let ops = disk.ops();
        let saved = o.project.save(&mut o.ledger).is_ok();
        let ops = disk.ops() - ops;
        if cut.is_none() {
            assert!(saved && blocks(o.project.store()).len() > blocks_before, "this save packs");
        }
        drop(o);
        (saved, head, ops, disk)
    };
    let (_, head, ops, _) = save(None);
    assert!(ops > 4);
    let (mut old, mut new) = (0, 0);
    for cut in 0..=ops {
        // Both ways a disk loses writes, by turns: each save and its reopening take a while.
        let mode = if cut % 2 == 0 { CrashMode::Reordered } else { CrashMode::TornLast };
        let why = format!("cut after {cut} of {ops}");
        let (saved, _, _, disk) = save(Some(cut));
        let after = PowerLoss::from_image(disk.crash(&mut Rng::new(cut + 1), mode));
        let o = Project::open(Store::with_backend(after).unwrap(), 1, WRITER).unwrap_or_else(|e| panic!("{why}: {e}"));
        assert!(o.report.damage.is_none(), "{why}: {:?}", o.report.damage);
        let whole = o.ledger.head() == head;
        assert!(whole || (!saved && o.ledger.head() == log_before.len() as u64), "{why}: at {}", o.ledger.head());
        assert_eq!(blocks(o.project.store()).len() > blocks_before, whole, "{why}: the blocks come with the save");
        let r = o.project.store().reader().unwrap();
        let read = r.steps(main_branch(), 1, o.ledger.head(), Some(chain::seed(ChainKind::Project, PROJECT.0))).unwrap().whole();
        assert_eq!(read.unwrap().len() as u64, o.ledger.head(), "{why}");
        let known = &log_before[..];
        assert_eq!(&o.ledger.full_log().unwrap()[..known.len()], known, "{why}");
        let v = ecad_file::verify::verify(o.project.store());
        assert!(v.ok, "{why}: {:#?}", v.lines);
        if whole { new += 1 } else { old += 1 }
    }
    assert!(old > 0 && new > 0, "{old} cuts before it landed, {new} after");
}

/// Change the stored row of main that holds step `seq`.
fn change_row(p: &Path, seq: u64, change: impl FnOnce(&mut [u8])) {
    let (key, mut row) = Store::open(p, false).unwrap().reader().unwrap().step_rows(main_branch(), seq..=seq).unwrap().remove(0);
    change(&mut row);
    let db = redb::Database::open(p).unwrap();
    let w = db.begin_write().unwrap();
    w.open_table(schema::TRANSACTIONS).unwrap().insert(schema::tx_key(main_branch(), key), row.as_slice()).unwrap();
    w.commit().unwrap();
}

fn flip_last(row: &mut [u8]) {
    *row.last_mut().unwrap() ^= 1;
}

#[test]
fn a_damaged_block_costs_its_own_steps_only() {
    let dir = TempDir::in_memory("blocks-damaged");
    let p = dir.path("p.ecadproj");
    let (mut proj, mut f) = packed(&p, 50, 18);
    let main = main_branch();
    // A branch from a step inside the block that will be damaged.
    let fork = BLOCK + 20;
    let (branch, _) = proj.create_branch(ecad_store::random_u128(), "Option B", main, fork, None, None).unwrap();
    let (mut other, _) = proj.switch_to(&f.ledger, branch, SEED ^ 2).unwrap();
    let id: ItemId = f.ids.fresh();
    let line = ItemKind::Primitive(Primitive::Line { a: Pt::new(0.0, 0.0), b: Pt::new(3.0, 9.0) });
    other.commit(Author::User, "LINE", vec![Op::AddItem { id, item: Item::new(f.page, style(f.layer), line) }]).unwrap();
    proj.save(&mut other).unwrap();
    proj.switch_to(&other, main, SEED ^ 3).unwrap();
    drop(proj);
    let head = f.ledger.head();
    let (first, last) = (BLOCK + 1, 2 * BLOCK);
    change_row(&p, fork, flip_last);

    let store = Store::open(&p, false).unwrap();
    let v = ecad_file::verify::verify(&store);
    assert!(!v.ok && v.failures.iter().any(|l| l.contains(&format!("transactions {first} to {last} are packed together"))), "{:#?}", v.lines);
    let r = store.reader().unwrap();
    let read = r.stored_steps(main, 1..=head).unwrap();
    let lost: Vec<(u64, u64)> = read.iter().filter_map(|s| s.as_ref().err()).map(|u| (u.first, u.last)).collect();
    assert_eq!((lost, read.len() as u64), (vec![(first, last)], head - BLOCK + 1));
    // The steps after it are read and proved, their first chain value being in their own block.
    let after = r.steps(main, last + 1, head, None).unwrap();
    assert_eq!((after.before, after.steps.len() as u64), (chains(&f.ledger.full_log().unwrap())[last as usize], head - last));
    let before = r.steps(main, first - 3, head, None).unwrap();
    assert_eq!((before.steps.len(), before.stopped.map(|s| s.0)), (3, Some(first)));
    // A range that starts inside it stops at once, at the step asked for.
    let inside = r.steps(main, fork, head, None);
    assert!(inside.map_or(true, |s| s.steps.is_empty() && s.stopped.is_some_and(|x| x.0 == fork)));
    drop(r);
    drop(store);

    // The drawing opens from its snapshot, and the branch from its own.
    let mut o = Project::open(Store::open(&p, true).unwrap(), SEED, WRITER).unwrap();
    assert_eq!((o.ledger.head(), o.ledger.document()), (head, f.ledger.document()));
    let snapshots = o.project.store().reader().unwrap().versions(main, RowKind::Auto).unwrap();
    let after = snapshots.iter().map(|v| v.point.seq).find(|s| *s > last).unwrap() + 3;
    assert_eq!(o.ledger.state_at(after).unwrap(), f.ledger.state_at(after).unwrap());
    assert!(o.project.tx_display(main, 1, head).is_err(), "never a history with a gap nobody is told of");
    let times = o.project.step_times(main, 1, head).unwrap();
    assert!(times.last().is_some_and(|t| t.0 == head) && (times.len() as u64) < head, "the times of the sound steps are there");
    let (b, _) = o.project.switch_to(&o.ledger, branch, 5).unwrap();
    assert!(b.document().items().contains_key(&id));
}

/// A step that is damaged before it is packed is left as it is, and the work goes on being saved: what it says is not made
/// to look sound, and the sound steps around it are packed.
#[test]
fn a_damaged_step_is_not_packed_and_the_save_goes_on() {
    let dir = TempDir::in_memory("blocks-loose");
    let p = dir.path("p.ecadproj");
    let (mut proj, mut f) = packed(&p, 100_000, 0);
    let start = blocks(proj.store()).last().map_or(0, |b| b.1);
    while f.ledger.head() < start + 4 * BLOCK {
        edits(&mut f, 20);
        proj.save(&mut f.ledger).unwrap();
    }
    drop(proj);
    let bad = start + BLOCK + 10;
    change_row(&p, bad, flip_last);
    let mut o = Project::open(Store::open(&p, true).unwrap(), SEED, WRITER).unwrap();
    let writable = o.project.read_only().is_none();
    let at = o.ledger.head();
    let saved =
        o.ledger.commit(Author::User, "Name", vec![Op::NameVersion { name: PointName::version("Issue A").unwrap(), at, description: None }]).is_ok()
            && o.project.save(&mut o.ledger).is_ok();
    // Without a snapshot after it, opening reads that step and stops before it: nothing is written at all.
    assert_eq!(saved, writable);
    drop(o);
    let r = Store::open(&p, true).unwrap();
    let mut w = r.writer().unwrap();
    let seed = chain::seed(ChainKind::Project, PROJECT.0);
    w.pack_steps(main_branch(), f.ledger.head(), &seed).unwrap();
    w.commit().unwrap();
    let made: Vec<_> = blocks(&r).into_iter().filter(|b| b.0 > start).collect();
    assert_eq!(made[0], (start + 1, start + BLOCK));
    assert!(made[1].1 == bad - 1 && made[2].0 == bad + 1, "{made:?}");
    let read = r.reader().unwrap().steps(main_branch(), 1, f.ledger.head(), Some(seed)).unwrap();
    assert_eq!((read.steps.len() as u64, read.stopped.map(|s| s.0)), (bad - 1, Some(bad)));
}

/// Whatever bytes a block row has, it is read or refused: no panic, and no memory for what it only claims.
#[test]
fn hostile_blocks_are_refused_in_words() {
    let dir = TempDir::in_memory("blocks-hostile");
    let p = dir.path("p.ecadproj");
    let (proj, _) = packed(&p, 50, 12);
    let good = proj.store().reader().unwrap().step_rows(main_branch(), 1..=1).unwrap().remove(0).1;
    let sound = StepRow::read(BLOCK, &good).unwrap().steps().unwrap();
    assert_eq!(sound.len(), BLOCK_STEPS);
    let refused = |row: &[u8], key: u64| StepRow::read(key, row).and_then(|r| r.steps()).unwrap_err().to_string();
    let with = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut row = good.clone();
        change(&mut row);
        row
    };
    for count in [0, 65, 255] {
        assert!(refused(&with(&|r| r[33] = count), BLOCK).contains(&format!("holds {count} transactions")));
    }
    // More steps than there are before it, and another number than its lengths give.
    assert!(refused(&good, BLOCK - 1).contains("holds 64"));
    assert!(refused(&with(&|r| r[33] = 63), BLOCK).contains("lengths"));
    assert!(refused(&with(&|r| r[1] ^= 1), BLOCK).contains("chain"));
    assert!(refused(&with(&|r| r[34] ^= 1), BLOCK).contains("chain"));
    // Stored as it is, with a length past its end.
    let raw = |body: &[u8]| [&[2][..], &good[1..66], body].concat();
    assert!(refused(&raw(&[0xFF; 300]), BLOCK).contains("lengths"));
    assert!(refused(&raw(&[]), BLOCK).contains("lengths"));
    // A small frame of more bytes than any block has.
    let bomb = [&[3][..], &good[1..66], &zstd::bulk::compress(&vec![0; 64 << 20], 1).unwrap()].concat();
    assert!(refused(&bomb, BLOCK).contains("expands"));
    let mut rng = Rng::new(0x0B5E);
    for _ in 0..3_000 {
        let mut row = good[..1 + rng.below(good.len() as u64) as usize].to_vec();
        for _ in 0..rng.below(4) {
            let at = rng.below(row.len() as u64) as usize;
            row[at] = rng.next_u64() as u8;
        }
        if let Ok(steps) = StepRow::read(BLOCK, &row).and_then(|r| r.steps()) {
            assert!(matches!(row[0], 0 | 1) || steps == sound, "a changed block reads only as itself");
        }
    }
}

/// A copy of the part that is sound may end inside a block: the steps up to there are kept, and no more.
#[test]
fn a_copy_cut_inside_a_block_keeps_the_steps_before_the_cut() {
    let dir = TempDir::in_memory("blocks-cut");
    let (proj, f) = packed(&dir.path("p.ecadproj"), 50, 12);
    let log = f.ledger.full_log().unwrap();
    let r = proj.store().reader().unwrap();
    for cut in [1, BLOCK - 1, BLOCK, BLOCK + 5, f.ledger.head()] {
        let to = Store::create(&dir.path(&format!("copy{cut}.ecadproj"))).unwrap();
        let mut w = to.writer().unwrap();
        w.copy_all(&r, Some((main_branch(), cut))).unwrap();
        w.commit().unwrap();
        assert_holds(&to, &log[..cut as usize], &format!("cut at {cut}"));
    }
    assert!(!r.versions(main_branch(), RowKind::Auto).unwrap().is_empty());
}
