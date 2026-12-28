//! Verify on branches. They add what `verify_contracts` does not
//! cover: every damage case on a **branch** as well as on main, the stored chain column changed on
//! its own, a rewrite at a snapshot's own transaction, a rewrite between two snapshots of a
//! branch, damage after the last snapshot, a rewrite before a fork, and hostile truncations.
//!
//! The reference (a Verify that runs the full check after every transaction) is an
//! independent copy here. With `ECAD_TESTER029_EXPORT=<folder>` the damaged files are also kept
//! there, so another build can verify the same bytes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::common::*;
use crate::container::files::TempDir;
use ecad_file::chain::{self, Hash};
use ecad_file::schema::{self, BranchId, RowKind, VersionRecord};
use ecad_file::verify::{verify, verify_chain};
use ecad_file::{Project, Store};
use ecad_model::*;
use redb::ReadableTable;

const EVERY: u64 = 16;
const NOTE: &str = "tester.note";
const BRANCH: &str = "Option T";

struct Fx {
    path: PathBuf,
    main: BranchId,
    branch: BranchId,
    /// The branch's transaction that sets [`NOTE`] (branch-local seq).
    note_at: u64,
    page: PageId,
    _dir: TempDir,
}

fn line(ids: &mut IdAllocator, page: PageId, layer: LayerId, x: f64) -> Op {
    let id: ItemId = ids.fresh();
    Op::AddItem { id, item: Item::new(page, style(layer), ItemKind::Primitive(Primitive::Line { a: Pt::new(x, 0.0), b: Pt::new(x, 9.0) })) }
}

/// Main: 40 lines with saves (automatic snapshots every 16) and a named version; a branch
/// [`BRANCH`] forked at main's head with 20 lines, a save, the note, 20 more lines and a save, so
/// the branch has snapshots on both sides of its note; then three lines on main after the fork and
/// after main's last snapshot.
fn build(name: &str) -> Fx {
    let dir = TempDir::new(&format!("t029-{name}"));
    let mut f = fixture();
    let path = dir.path("p.ecadproj");
    let mut proj = Project::create(Store::create(&path).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, EVERY).unwrap().0;
    f.ledger.mark_persisted(f.ledger.head()).unwrap();
    for i in 0..40 {
        let op = line(&mut f.ids, f.page, f.layer, 10.0 + f64::from(i));
        f.ledger.commit(Author::User, "LINE", vec![op]).unwrap();
        if i % 17 == 16 {
            proj.save(&mut f.ledger).unwrap();
        }
    }
    let at = f.ledger.head();
    f.ledger
        .commit(Author::User, "Version", vec![Op::NameVersion { name: ecad_model::PointName::version("Issue T").unwrap(), at, description: None }])
        .unwrap();
    proj.save(&mut f.ledger).unwrap();
    let main = proj.branch();
    let (branch, _) = proj.create_branch(ecad_store::random_u128(), BRANCH, main, at, None, None).unwrap();
    let (mut bl, _) = proj.switch_to(&f.ledger, branch, SEED ^ 7).unwrap();
    for i in 0..20 {
        let op = line(&mut f.ids, f.page, f.layer, 500.0 + f64::from(i));
        bl.commit(Author::User, "LINE", vec![op]).unwrap();
    }
    proj.save(&mut bl).unwrap();
    let note = vec![Op::SetProperty { object: ObjectRef::Project, key: NOTE.into(), before: None, after: Some("first".into()) }];
    bl.commit(Author::User, "Note", note).unwrap();
    let note_at = bl.head();
    for i in 0..20 {
        let op = line(&mut f.ids, f.page, f.layer, 600.0 + f64::from(i));
        bl.commit(Author::User, "LINE", vec![op]).unwrap();
    }
    proj.save(&mut bl).unwrap();
    let (mut ml, _) = proj.switch_to(&bl, main, SEED ^ 8).unwrap();
    for i in 0..3 {
        let op = line(&mut f.ids, f.page, f.layer, 900.0 + f64::from(i));
        ml.commit(Author::User, "LINE", vec![op]).unwrap();
    }
    proj.save(&mut ml).unwrap();
    drop(proj);
    Fx { path, main, branch, note_at, page: f.page, _dir: dir }
}

fn store(p: &Path) -> Store {
    Store::open(p, false).unwrap()
}

fn write(p: &Path, f: impl FnOnce(&redb::WriteTransaction)) {
    let db = redb::Database::open(p).unwrap();
    let w = db.begin_write().unwrap();
    f(&w);
    w.commit().unwrap();
}

fn log_of(p: &Path, b: BranchId) -> Vec<Transaction> {
    let o = Project::open(store(p), 1, WRITER).unwrap();
    let last = o.project.store().reader().unwrap().last_seq(b).unwrap().unwrap();
    let mut log = Vec::new();
    o.project.whole_steps(b, 1, last, None, &mut |t| log.push(t.clone())).unwrap();
    log
}

fn snapshots_of(p: &Path, b: BranchId) -> Vec<VersionRecord> {
    let r = store(p).reader().unwrap();
    let mut v = Vec::new();
    for kind in [RowKind::VERSION, RowKind::REVISION, RowKind::Auto] {
        v.extend(r.versions(b, kind).unwrap());
    }
    v.sort_by_key(|v| v.point.seq);
    v
}

/// Rewrite `b`'s rows from `from` on as `txs`, re-chained, with the head and every version row
/// at or after `from` re-pointed, so the chain check passes. (Branches forked from `b` keep their
/// old fork chain value.)
fn rewrite(p: &Path, b: BranchId, from: u64, txs: &[Transaction]) {
    unpack_steps(p, b);
    let s = store(p);
    let r = s.reader().unwrap();
    let mut prev = if from == 1 { ecad_file::project::lineage(&r, PROJECT, b).unwrap()[0].seed } else { r.chain(b, from - 1).unwrap().unwrap() };
    let mut chains: BTreeMap<u64, Hash> = BTreeMap::new();
    let mut rows = Vec::new();
    let mut names = r.names(b).unwrap().at(from - 1);
    for tx in txs {
        let record = ecad_file::record::bytes(tx, &mut names).unwrap();
        let h = chain::tx_hash(&prev, &record);
        let (flag, body) = ecad_file::pack::pack(&record);
        rows.push((tx.seq, schema::tx_value(flag, &h, &body)));
        chains.insert(tx.seq, h);
        prev = h;
    }
    let mut rec = r.branch(b).unwrap().unwrap();
    rec.head = schema::Point::new(rec.head.seq, &chains[&rec.head.seq]);
    let mut versions = Vec::new();
    for kind in [RowKind::VERSION, RowKind::REVISION, RowKind::Auto, RowKind::Merge] {
        for mut v in r.versions(b, kind).unwrap() {
            if let Some(h) = chains.get(&v.point.seq) {
                v.point = schema::Point::new(v.point.seq, h);
                versions.push((schema::version_key(b, kind, &v.name), v));
            }
        }
    }
    drop(r);
    drop(s);
    write(p, |w| {
        let mut t = w.open_table(schema::TRANSACTIONS).unwrap();
        for (seq, row) in &rows {
            t.insert(schema::tx_key(b, *seq), row.as_slice()).unwrap();
        }
        w.open_table(schema::NAMES).unwrap().insert(b.0, names.row().as_slice()).unwrap();
        w.open_table(schema::BRANCHES).unwrap().insert(b.0, serde_json::to_vec(&rec).unwrap().as_slice()).unwrap();
        let mut vt = w.open_table(schema::VERSIONS).unwrap();
        for (k, v) in &versions {
            vt.insert(k.as_slice(), serde_json::to_vec(v).unwrap().as_slice()).unwrap();
        }
    });
}

/// The full Verify, as a reference: rows against the chain, the replay with the full check
/// after every transaction, merge rows, then each snapshot (and its chunks) against a forward
/// replay. One failure line each, naming the branch and the transaction or snapshot.
fn reference(p: &Path) -> Vec<String> {
    let s = store(p);
    let r = s.reader().unwrap();
    let mut out = Vec::new();
    let mut branches = Vec::new();
    for (id, b) in r.branches().unwrap() {
        match ecad_file::project::lineage(&r, PROJECT, id) {
            Ok(l) => branches.push((id, b, l)),
            Err(e) => out.push(format!("{}: {e}", b.name)),
        }
    }
    branches.sort_by_key(|(_, _, l)| l.len());
    for (id, b, line) in branches {
        let name = &b.name;
        let start = match line[0].fork {
            Some((pi, fseq)) => match ecad_file::project::line_state(&r, &line, pi, fseq) {
                Ok((d, _)) => d,
                Err(e) => {
                    out.push(format!("{name}: fork: {e}"));
                    continue;
                }
            },
            None => Document::default(),
        };
        let last = r.last_seq(id).unwrap().unwrap_or(0);
        let names = r.names(id).unwrap();
        let mut prev = line[0].seed;
        let mut chains = vec![prev];
        let mut txs = Vec::new();
        let mut broken = false;
        for (i, step) in r.stored_steps(id, 1..=last).unwrap().into_iter().enumerate() {
            let (seq, step) = match step {
                Ok(s) => (s.seq, Ok(s)),
                Err(u) => (u.first, Err(u.error.to_string())),
            };
            if seq != i as u64 + 1 {
                out.push(format!("{name}: transaction {} is missing", i + 1));
                broken = true;
                break;
            }
            let decoded = step.and_then(|step| {
                if chain::tx_hash(&prev, &step.record) != step.chain {
                    return Err("the record does not match its chain value".to_string());
                }
                prev = step.chain;
                let v = ecad_file::record::value(&step.record, &names).map_err(|e| e.to_string())?;
                ecad_file::record::decode_tx(&v).map_err(|e| format!("{e:?}"))
            });
            match decoded {
                Ok(tx) => txs.push(tx),
                Err(e) => {
                    out.push(format!("{name}: transaction {seq}: {e}"));
                    broken = true;
                    break;
                }
            }
            chains.push(prev);
        }
        if !broken && (b.head.seq != last || b.head.hash().ok() != Some(prev)) {
            out.push(format!("{name}: the head ({}) is not the last transaction ({last})", b.head.seq));
        }
        if broken {
            continue;
        }
        let ledger = match Ledger::replay_verified_from(start.clone(), txs, 0) {
            Ok(l) => l,
            Err(e) => {
                out.push(format!("{name}: replay failed: {e}"));
                continue;
            }
        };
        for v in r.versions(id, RowKind::Merge).unwrap() {
            if chains.get(v.point.seq as usize).map(chain::hex) != Some(v.point.chain.clone()) {
                out.push(format!("{name}: the merge row at {}: its chain value differs from the log's", v.point.seq));
            }
        }
        let mut doc = start;
        let mut done = 0u64;
        for v in snapshots_of(p, id) {
            for tx in ledger.log().iter().skip(done as usize).take((v.point.seq - done) as usize) {
                for op in &tx.ops {
                    op.apply(&mut doc).unwrap();
                }
            }
            done = v.point.seq;
            let set = ecad_file::chunks::ChunkSet::from_record(&v.chunks).unwrap();
            let mut bodies = Vec::new();
            let mut bad = None;
            for (k, h) in &set.chunks {
                match r.chunk_body(h) {
                    Ok(b) => bodies.push((k.clone(), b)),
                    Err(e) => bad = Some(e.to_string()),
                }
            }
            if let Some(e) = bad {
                out.push(format!("{name}: version {:?}: {e}", v.name));
                continue;
            }
            let (d, _) = ecad_file::chunks::assemble(&set, bodies).unwrap();
            if d != doc {
                out.push(format!("{name}: snapshot {:?} at {} DIFFERS from the replay", v.name, v.point.seq));
            }
        }
    }
    out
}

fn has(lines: &[String], want: &str) -> bool {
    lines.iter().any(|l| l.contains(want))
}

/// Keep the damaged file for the old-build check, when asked to.
fn export(f: &Fx, case: &str, want: &str) {
    if let Ok(dir) = std::env::var("ECAD_TESTER029_EXPORT") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(&f.path, dir.join(format!("{case}.ecadproj"))).unwrap();
        std::fs::write(dir.join(format!("{case}.want")), want).unwrap();
    }
}

// ------------------------------------------------------------------ damage

fn flip_body_byte(p: &Path, b: BranchId, seq: u64) {
    unpack_steps(p, b);
    write(p, |w| {
        let mut t = w.open_table(schema::TRANSACTIONS).unwrap();
        let k = schema::tx_key(b, seq);
        let mut v = t.get(k).unwrap().unwrap().value().to_vec();
        let i = v.len() - 3;
        v[i] ^= 0x20;
        t.insert(k, v.as_slice()).unwrap();
    });
}

/// The stored chain value of a row replaced; the body is untouched.
fn replace_chain_column(p: &Path, b: BranchId, seq: u64) {
    unpack_steps(p, b);
    let s = store(p);
    let (_, mut row) = s.reader().unwrap().step_rows(b, seq..=seq).unwrap().remove(0);
    drop(s);
    row[1..33].fill(0x5A);
    write(p, |w| {
        w.open_table(schema::TRANSACTIONS).unwrap().insert(schema::tx_key(b, seq), row.as_slice()).unwrap();
    });
}

fn remove_row(p: &Path, b: BranchId, seq: u64) {
    unpack_steps(p, b);
    write(p, |w| {
        w.open_table(schema::TRANSACTIONS).unwrap().remove(schema::tx_key(b, seq)).unwrap();
    });
}

fn head_one_back(p: &Path, b: BranchId) {
    let s = store(p);
    let mut rec = s.reader().unwrap().branch(b).unwrap().unwrap();
    let c = s.reader().unwrap().chain(b, rec.head.seq - 1).unwrap().unwrap();
    drop(s);
    rec.head = schema::Point::new(rec.head.seq - 1, &c);
    write(p, |w| {
        w.open_table(schema::BRANCHES).unwrap().insert(b.0, serde_json::to_vec(&rec).unwrap().as_slice()).unwrap();
    });
}

/// Transaction `seq` of `b` rewritten to add a line on a layer that does not exist, re-chained.
fn invariant_break(f: &Fx, b: BranchId, seq: u64) {
    let mut log = log_of(&f.path, b);
    let mut ids = IdAllocator::seeded(0x7E57);
    let ghost: LayerId = ids.fresh();
    let i = (seq - 1) as usize;
    log[i].ops = vec![line(&mut ids, f.page, ghost, 4242.0)];
    log[i].kind = TxKind::Edit;
    rewrite(&f.path, b, seq, &log[i..]);
}

/// `b`'s snapshot `i` given snapshot `j`'s chunks.
fn swap_snapshot_chunks(p: &Path, b: BranchId, i: usize, j: usize) -> VersionRecord {
    let a = snapshots_of(p, b);
    let mut v = a[i].clone();
    v.chunks = a[j].chunks.clone();
    write(p, |w| {
        let k = schema::version_key(b, v.kind, &v.name);
        w.open_table(schema::VERSIONS).unwrap().insert(k.as_slice(), serde_json::to_vec(&v).unwrap().as_slice()).unwrap();
    });
    a[i].clone()
}

/// A chunk only `b`'s snapshots name.
fn own_chunk(p: &Path, b: BranchId, other: BranchId) -> Hash {
    let theirs: BTreeSet<String> = snapshots_of(p, other).into_iter().flat_map(|v| v.chunks.into_values()).collect();
    let mine = snapshots_of(p, b).into_iter().flat_map(|v| v.chunks.into_values()).find(|h| !theirs.contains(h)).unwrap();
    chain::parse_hex(&mine).unwrap()
}

fn merge_row(p: &Path, b: BranchId, source: BranchId, seq: u64) {
    let rec = VersionRecord {
        kind: RowKind::Merge,
        name: schema::auto_name(seq),
        point: schema::Point::new(seq, &[9; 32]),
        chunks: Default::default(),
        release: None,
        undo: Vec::new(),
        redo: Vec::new(),
        undo_hidden: 0,
        redo_hidden: 0,
        stack_cap: 0,
        description: None,
        merge: schema::MergeRow::of(&TxKind::Merge {
            source: source.0,
            source_head: StepPoint { seq: 1, chain: [1; 32] },
            ancestor: BranchPoint { branch: b.0, seq: 0, chain: [2; 32] },
        }),
    };
    write(p, |w| {
        let k = schema::version_key(b, RowKind::Merge, &rec.name);
        w.open_table(schema::VERSIONS).unwrap().insert(k.as_slice(), serde_json::to_vec(&rec).unwrap().as_slice()).unwrap();
    });
}

/// Both Verifies fail and name `want`; the chain check alone fails too when `chain`.
fn both_fail(case: &str, f: &Fx, want: &str, chain: bool) {
    export(f, case, want);
    let old = reference(&f.path);
    let new = verify(&store(&f.path));
    assert!(has(&old, want), "{case}: the old Verify names {want:?}: {old:#?}");
    assert!(!new.ok && has(&new.failures, want), "{case}: the new Verify names {want:?}: {:#?}", new.lines);
    let c = verify_chain(&store(&f.path));
    if chain {
        assert!(!c.ok && has(&c.failures, want), "{case}: the chain check names {want:?}: {:#?}", c.lines);
    } else {
        assert!(c.ok, "{case}: the chain check passes: {:#?}", c.lines);
    }
}

#[test]
fn the_tester_fixture_verifies_clean_with_snapshots_either_side_of_the_branch_note() {
    let f = build("clean");
    export(&f, "clean", "");
    assert!(reference(&f.path).is_empty(), "{:#?}", reference(&f.path));
    let v = verify(&store(&f.path));
    assert!(v.ok, "{:#?}", v.lines);
    let snaps = snapshots_of(&f.path, f.branch);
    assert!(snaps.iter().any(|s| s.point.seq < f.note_at) && snaps.iter().any(|s| s.point.seq > f.note_at), "{snaps:#?}");
    assert!(snapshots_of(&f.path, f.main).len() >= 3);
}

#[test]
fn chain_tamper_on_a_branch_is_found_by_both_and_by_the_chain_check() {
    let f = build("b-flip");
    flip_body_byte(&f.path, f.branch, 5);
    both_fail("b-flip", &f, &format!("{BRANCH}: transaction 5"), true);
    let f = build("b-missing");
    remove_row(&f.path, f.branch, 7);
    both_fail("b-missing", &f, &format!("{BRANCH}: transaction 7 is missing"), true);
    let f = build("b-head");
    head_one_back(&f.path, f.branch);
    both_fail("b-head", &f, &format!("{BRANCH}: the head"), true);
    let f = build("b-last-row");
    let last = store(&f.path).reader().unwrap().last_seq(f.branch).unwrap().unwrap();
    remove_row(&f.path, f.branch, last);
    let v = verify(&store(&f.path));
    assert!(!v.ok, "the branch's last row removed: {:#?}", v.lines);
    assert!(!reference(&f.path).is_empty());
}

#[test]
fn a_chain_value_changed_without_its_body_is_found() {
    for (case, on_main, name) in [("m-chaincol", true, "main"), ("b-chaincol", false, BRANCH)] {
        let f = build(case);
        let br = if on_main { f.main } else { f.branch };
        replace_chain_column(&f.path, br, 6);
        both_fail(case, &f, &format!("{name}: transaction 6"), true);
    }
}

#[test]
fn an_invariant_break_on_a_branch_names_its_transaction() {
    let f = build("b-invariant");
    invariant_break(&f, f.branch, 9);
    both_fail("b-invariant", &f, &format!("{BRANCH}: replay failed"), false);
    let v = verify(&store(&f.path));
    let l = v.failures.iter().find(|l| l.contains("replay failed")).cloned().unwrap_or_default();
    assert!(l.contains("transaction 9"), "names the branch's transaction 9: {:#?}", v.lines);
}

#[test]
fn an_invariant_break_after_the_last_snapshot_is_found() {
    let f = build("m-invariant-late");
    // Main's last three rows are lines after the fork and after main's last snapshot.
    let last = store(&f.path).reader().unwrap().last_seq(f.main).unwrap().unwrap();
    let snaps = snapshots_of(&f.path, f.main);
    let seq = last - 1;
    assert!(snaps.iter().all(|s| s.point.seq < seq - 1), "no snapshot at or after {seq}: {snaps:#?}");
    invariant_break(&f, f.main, seq);
    both_fail("m-invariant-late", &f, "main: replay failed", false);
    let v = verify(&store(&f.path));
    assert!(has(&v.failures, &format!("transaction {seq}")), "{:#?}", v.lines);
}

#[test]
fn a_branch_snapshot_that_differs_from_the_replay_is_found() {
    let f = build("b-snapshot");
    let snaps = snapshots_of(&f.path, f.branch);
    assert!(snaps.len() >= 2, "{snaps:#?}");
    let target = swap_snapshot_chunks(&f.path, f.branch, 1, 0);
    both_fail("b-snapshot", &f, &format!("{BRANCH}: snapshot {:?} at {} DIFFERS from the replay", target.name, target.point.seq), false);
}

#[test]
fn a_missing_or_wrong_chunk_of_a_branch_snapshot_is_found() {
    let f = build("b-chunk-missing");
    let h = own_chunk(&f.path, f.branch, f.main);
    write(&f.path, |w| {
        w.open_table(schema::CHUNKS).unwrap().remove(h).unwrap();
    });
    both_fail("b-chunk-missing", &f, "is missing", true);
    assert!(has(&verify(&store(&f.path)).failures, BRANCH), "names the branch");
    let f = build("b-chunk-bad");
    let h = own_chunk(&f.path, f.branch, f.main);
    write(&f.path, |w| {
        let mut v = vec![0u8];
        v.extend_from_slice(br#"{"a":"different"}"#);
        w.open_table(schema::CHUNKS).unwrap().insert(h, v.as_slice()).unwrap();
    });
    both_fail("b-chunk-bad", &f, "does not match its hash", true);
}

#[test]
fn a_bad_merge_row_on_a_branch_is_found() {
    let f = build("b-merge");
    merge_row(&f.path, f.branch, f.main, 4);
    both_fail("b-merge", &f, &format!("{BRANCH}: the merge row at 4"), true);
}

#[test]
fn a_valid_rewrite_between_two_branch_snapshots_is_caught_at_the_next_one() {
    let f = build("b-rewrite");
    let snaps = snapshots_of(&f.path, f.branch);
    let next = snaps.iter().find(|s| s.point.seq > f.note_at).cloned().unwrap();
    let mut log = log_of(&f.path, f.branch);
    let i = (f.note_at - 1) as usize;
    log[i].ops = vec![Op::SetProperty { object: ObjectRef::Project, key: NOTE.into(), before: None, after: Some("second".into()) }];
    rewrite(&f.path, f.branch, f.note_at, &log[i..]);
    export(&f, "b-rewrite", &format!("snapshot {:?} at {}", next.name, next.point.seq));
    let c = verify_chain(&store(&f.path));
    assert!(c.ok, "chain PASS: {:#?}", c.lines);
    let v = verify(&store(&f.path));
    assert!(!v.ok);
    assert!(!has(&v.failures, "replay failed"), "replay PASS: {:#?}", v.lines);
    let want = format!("{BRANCH}: snapshot {:?} at {} DIFFERS from the replay", next.name, next.point.seq);
    assert!(v.failures[0].starts_with(&want), "the first failure names the next snapshot: {:#?}", v.lines);
    assert!(v.failures[0].contains(NOTE), "and the first difference: {:#?}", v.lines);
    assert!(has(&reference(&f.path), &format!("snapshot {:?} at {}", next.name, next.point.seq)));
}

#[test]
fn a_valid_rewrite_of_a_snapshots_own_transaction_is_caught_at_that_snapshot() {
    // On the branch: a rewrite on main before the fork would also change the fork's chain value.
    let f = build("b-rewrite-at");
    let snaps = snapshots_of(&f.path, f.branch);
    let mut log = log_of(&f.path, f.branch);
    // An automatic snapshot whose own transaction is a line.
    let at = snaps
        .iter()
        .find(|s| s.kind == RowKind::Auto && matches!(log[(s.point.seq - 1) as usize].ops.as_slice(), [Op::AddItem { .. }]))
        .cloned()
        .unwrap();
    let i = (at.point.seq - 1) as usize;
    if let [Op::AddItem { item, .. }] = log[i].ops.as_mut_slice() {
        item.kind = ItemKind::Primitive(Primitive::Line { a: Pt::new(-1.0, -1.0), b: Pt::new(-2.0, -2.0) });
    }
    rewrite(&f.path, f.branch, at.point.seq, &log[i..]);
    export(&f, "b-rewrite-at", &format!("snapshot {:?} at {}", at.name, at.point.seq));
    let c = verify_chain(&store(&f.path));
    assert!(c.ok, "{:#?}", c.lines);
    let v = verify(&store(&f.path));
    let want = format!("{BRANCH}: snapshot {:?} at {} DIFFERS from the replay", at.name, at.point.seq);
    assert!(!v.ok && v.failures[0].starts_with(&want), "{:#?}", v.lines);
    assert!(has(&reference(&f.path), &format!("snapshot {:?} at {}", at.name, at.point.seq)));
}

#[test]
fn a_rewrite_on_main_before_a_fork_is_found_by_the_chain_check_at_the_fork() {
    let f = build("m-before-fork");
    let mut log = log_of(&f.path, f.main);
    // Main's first line: the fixture's own transactions come before it.
    let i = log.iter().position(|t| matches!(t.ops.as_slice(), [Op::AddItem { .. }])).unwrap();
    if let [Op::AddItem { item, .. }] = log[i].ops.as_mut_slice() {
        item.kind = ItemKind::Primitive(Primitive::Line { a: Pt::new(-1.0, -1.0), b: Pt::new(-2.0, -2.0) });
    }
    // Main alone re-chained; the branch keeps the old fork chain value.
    rewrite(&f.path, f.main, i as u64 + 1, &log[i..]);
    export(&f, "m-before-fork", "fork point");
    let c = verify_chain(&store(&f.path));
    assert!(!c.ok && has(&c.failures, "fork point"), "{:#?}", c.lines);
    assert!(!verify(&store(&f.path)).ok);
    assert!(!reference(&f.path).is_empty(), "the old Verify finds it too");
}

#[test]
fn verify_never_panics_on_truncated_or_byte_flipped_files() {
    let f = build("hostile");
    let bytes = std::fs::read(&f.path).unwrap();
    let dir = TempDir::new("t029-hostile-cuts");
    let p = dir.path("cut.ecadproj");
    let step = (bytes.len() / 24).max(1);
    let mut n = 0;
    for cut in (0..bytes.len()).step_by(step) {
        std::fs::write(&p, &bytes[..cut]).unwrap();
        if let Ok(s) = Store::open(&p, false) {
            let _ = verify(&s);
            let _ = verify_chain(&s);
        }
        n += 1;
    }
    for at in (64..bytes.len()).step_by(step) {
        let mut b = bytes.clone();
        b[at] ^= 0xFF;
        std::fs::write(&p, &b).unwrap();
        if let Ok(s) = Store::open(&p, false) {
            let _ = verify(&s);
        }
        n += 1;
    }
    assert!(n > 40);
}
