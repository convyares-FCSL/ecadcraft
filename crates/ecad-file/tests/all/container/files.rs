//! Container version 2: a project written to a redb file opens from its
//! latest snapshot and tail exactly as the replayed project; saves append only; damage opens
//! read-only; the append-only API refuses rewrites.

use std::path::{Path, PathBuf};

use crate::common;

use common::*;
use ecad_file::schema::{self, BranchId, RowKind};
use ecad_file::{Project, Store, StoreError};
use ecad_model::*;

/// A fresh folder under the system temp folder, removed when dropped.
pub(crate) struct TempDir(PathBuf);

impl TempDir {
    pub(crate) fn new(name: &str) -> Self {
        Self::under(&std::env::temp_dir(), name)
    }
    /// One kept in memory where the system has a folder for that (Linux), for a test that writes hundreds of files and
    /// proves nothing about the drive: each save waits for the drive, and on a busy one that is nearly all its time.
    pub(crate) fn in_memory(name: &str) -> Self {
        let memory = Path::new("/dev/shm");
        if memory.is_dir() { Self::under(memory, name) } else { Self::new(name) }
    }
    fn under(folder: &Path, name: &str) -> Self {
        let p = folder.join(format!("ecad-v2-{name}-{}", ecad_store::disk::unique()));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Write `ledger` to a new file at `path` with snapshots every `every` transactions.
fn create(path: &std::path::Path, ledger: &Ledger, every: u64) -> Project {
    let store = Store::create(path).unwrap();
    Project::create(store, PROJECT, ledger, Some(1), WRITER, every).unwrap().0
}

fn open(path: &std::path::Path) -> ecad_file::Opened {
    Project::open(Store::open(path, true).unwrap(), SEED ^ 1, WRITER).unwrap()
}

/// A page with `n` lines, one transaction each, and some undo and redo.
pub(crate) fn edits(f: &mut Fixture, n: usize) {
    for i in 0..n {
        let id: ItemId = f.ids.fresh();
        f.commit(
            "LINE",
            vec![Op::AddItem {
                id,
                item: Item::new(
                    f.page,
                    style(f.layer),
                    ItemKind::Primitive(Primitive::Line { a: Pt::new(i as f64, 0.0), b: Pt::new(i as f64, 9.0) }),
                ),
            }],
        );
        if i % 7 == 3 {
            f.ledger.undo(Author::User).unwrap();
            f.ledger.redo(Author::User).unwrap();
        }
        if i % 7 == 5 {
            f.ledger.undo(Author::User).unwrap();
        }
    }
}

#[test]
fn a_written_project_reopens_identically_and_undoes_like_the_replayed_one() {
    let dir = TempDir::new("reopen");
    let f = fixture();
    let p = dir.path("p.ecadproj");
    let (_, saved) = {
        let store = Store::create(&p).unwrap();
        Project::create(store, PROJECT, &f.ledger, Some(1), WRITER, 2_000).unwrap()
    };
    assert_eq!(saved.last_seq, f.ledger.head());
    let mut o = open(&p);
    assert!(o.report.damage.is_none(), "{:?}", o.report);
    assert_eq!(o.report.snapshot_seq, f.ledger.head(), "opened from the head snapshot");
    assert_eq!(o.report.tail, 0);
    assert_eq!(o.ledger.document(), f.ledger.document());
    assert_eq!(o.ledger.stacks(), f.ledger.stacks());
    assert!(!o.ledger.is_unsaved());
    // Undo everything: every step reads its row from the file on demand.
    let mut r = f.ledger.clone();
    while r.undo(Author::User).is_ok() {
        o.ledger.undo(Author::User).unwrap();
        assert_eq!(o.ledger.document(), r.document());
    }
    assert!(o.ledger.undo(Author::User).is_err());
    for seq in 0..=f.ledger.head() {
        assert_eq!(o.ledger.state_at(seq).unwrap(), f.ledger.state_at(seq).unwrap(), "state_at {seq}");
    }
    // The undos save, and reopen at the same state.
    o.project.save(&mut o.ledger).unwrap();
    let doc = o.ledger.document().clone();
    drop(o);
    let again = open(&p);
    assert_eq!(again.ledger.document(), &doc);
}

#[test]
fn saves_append_and_snapshots_keep_the_tail_short() {
    let dir = TempDir::new("saves");
    let mut f = fixture();
    let p = dir.path("p.ecadproj");
    let mut proj = create(&p, &f.ledger, 16);
    let base = f.ledger.head();
    f.ledger.mark_persisted(base).unwrap();
    for round in 0..10 {
        edits(&mut f, 5);
        let s = proj.save(&mut f.ledger).unwrap();
        assert_eq!(s.last_seq, f.ledger.head(), "round {round}");
        assert!(!f.ledger.is_unsaved());
    }
    let head = f.ledger.head();
    drop(proj);
    let o = open(&p);
    assert!(o.report.damage.is_none(), "{:?}", o.report);
    assert_eq!(o.ledger.head(), head);
    assert_eq!(o.ledger.document(), f.ledger.document());
    assert_eq!(o.ledger.stacks(), f.ledger.stacks());
    assert!(o.report.snapshot_seq > base, "automatic snapshots were written");
    assert!(o.report.tail < 16, "the tail is shorter than the snapshot interval: {}", o.report.tail);
    // The whole history is still there, row by row.
    let r = o.project.store().reader().unwrap();
    assert_eq!(r.step_count(o.project.branch()).unwrap(), head);
    let autos = r.versions(o.project.branch(), RowKind::Auto).unwrap();
    assert!(autos.len() >= 3, "{}", autos.len());
    let v = ecad_file::verify::verify(o.project.store());
    assert!(v.ok, "{:#?}", v.lines);
    assert_eq!(v.transactions, head);
    // Every automatic snapshot equals the replayed state at its point.
    let full = Ledger::replay(f.ledger.full_log().unwrap(), 0).unwrap();
    for v in autos {
        let doc = o.ledger.state_at(v.point.seq).unwrap();
        assert_eq!(doc, full.state_at(v.point.seq).unwrap(), "snapshot at {}", v.point.seq);
    }
}

#[test]
fn named_versions_and_revisions_get_rows_with_their_snapshot() {
    let dir = TempDir::new("versions");
    let mut f = fixture();
    let p = dir.path("p.ecadproj");
    let mut proj = create(&p, &f.ledger, 2_000);
    f.ledger.mark_persisted(f.ledger.head()).unwrap();
    edits(&mut f, 3);
    let at = f.ledger.head();
    f.commit("Name", vec![Op::NameVersion { name: ecad_model::PointName::version("Before").unwrap(), at, description: None }]);
    edits(&mut f, 2);
    let at2 = f.ledger.head();
    let row = |issued: bool| ecad_model::Revision {
        rev: Some(ecad_model::Rev { stage: 0, n: 1 }),
        description: ecad_model::RevValue::new("First issue").ok(),
        drawn: ecad_model::RevValue::new("CV").ok(),
        issued,
        ..ecad_model::Revision::default()
    };
    let base = f.ledger.document().project().clone();
    let with = |issued: bool| ecad_model::Project { revisions: vec![row(issued)], ..base.clone() };
    f.commit("Rev fields", vec![Op::ModifyProject { before: base.clone(), after: with(false) }]);
    let at3 = f.ledger.head();
    f.commit(
        "Issue",
        vec![
            Op::ModifyProject { before: with(false), after: with(true) },
            Op::NameVersion { name: ecad_model::PointName::Revision(ecad_model::Rev { stage: 0, n: 1 }), at: at3, description: None },
        ],
    );
    edits(&mut f, 2);
    proj.save(&mut f.ledger).unwrap();
    let r = proj.store().reader().unwrap();
    let b = proj.branch();
    let v = r.version(b, RowKind::VERSION, "Before").unwrap().unwrap();
    assert_eq!(v.point.seq, at);
    let rev = r.version(b, RowKind::REVISION, &ecad_model::Rev { stage: 0, n: 1 }.key()).unwrap().unwrap();
    assert_eq!(rev.point.seq, at3);
    let release = rev.release.unwrap();
    assert_eq!(release.revision.rev, Some(ecad_model::Rev { stage: 0, n: 1 }));
    assert_eq!(release.revision.drawn.as_ref().map(|d| d.as_str()), Some("CV"));
    assert!(release.revision.issued);
    assert!(at2 < at3);
    drop(r);
    drop(proj);
    let o = open(&p);
    assert_eq!(o.ledger.document(), f.ledger.document());
    let v = ecad_file::verify::verify(o.project.store());
    assert!(v.ok, "{:#?}", v.lines);
    // A version's snapshot is the state at its point.
    let reader = o.project.store().reader().unwrap();
    for (kind, name, seq) in [(RowKind::VERSION, "Before".to_string(), at), (RowKind::REVISION, ecad_model::Rev { stage: 0, n: 1 }.key(), at3)] {
        let v = reader.version(o.project.branch(), kind, &name).unwrap().unwrap();
        let set = ecad_file::chunks::ChunkSet::from_record(&v.chunks).unwrap();
        let bodies = set.chunks.iter().map(|(k, h)| (k.clone(), reader.chunk_body(h).unwrap())).collect::<Vec<_>>();
        let (doc, _) = ecad_file::chunks::assemble(&set, bodies).unwrap();
        assert_eq!(doc, f.ledger.state_at(seq).unwrap(), "{name}");
    }
}

#[test]
fn the_append_only_api_refuses_rewrites_and_unknown_meta() {
    let dir = TempDir::new("append-only");
    let f = fixture();
    let p = dir.path("p.ecadproj");
    let proj = create(&p, &f.ledger, 2_000);
    let b = proj.branch();
    let mut w = proj.store().writer().unwrap();
    for seq in [1, f.ledger.head(), f.ledger.head() + 2] {
        assert!(matches!(w.append_tx(b, seq, &[0; 32], b"{}"), Err(StoreError::Refused(_))), "{seq}");
    }
    assert!(matches!(w.set_meta("title", &serde_json::json!("x")), Err(StoreError::Refused(_))));
    assert!(matches!(w.put_chunk(&[1; 32], b"not this"), Err(StoreError::Refused(_))));
    drop(w);
    // A stored chunk is never replaced: putting it again writes nothing.
    let mut w = proj.store().writer().unwrap();
    let body = b"{\"x\":1}";
    let h = schema::chunk_hash(body);
    assert!(w.put_chunk(&h, body).unwrap() > 0);
    assert_eq!(w.put_chunk(&h, body).unwrap(), 0);
    let (asset, wrote) = w.put_asset("image/png", b"\x89PNG....").unwrap();
    assert!(wrote > 0);
    assert_eq!(w.put_asset("image/png", b"\x89PNG....").unwrap(), (asset, 0));
    w.commit().unwrap();
    assert_eq!(BranchId::main_of(PROJECT.0), b);
}

/// The stored value of the asset `hash`, after `change` when one is given, past the program.
fn asset_row(path: &std::path::Path, hash: [u8; 32], change: Option<Vec<u8>>) -> Vec<u8> {
    use redb::ReadableTable;
    let db = redb::Database::builder().set_concurrency_mode(redb::ConcurrencyMode::SingleWriter).open(path).unwrap();
    let w = db.begin_write().unwrap();
    let value = {
        let mut t = w.open_table(redb::TableDefinition::<[u8; 32], &[u8]>::new("assets")).unwrap();
        if let Some(value) = change {
            t.insert(hash, value.as_slice()).unwrap();
        }
        t.get(hash).unwrap().unwrap().value().to_vec()
    };
    w.commit().unwrap();
    value
}

#[test]
fn a_file_is_one_asset_packed_or_not_and_a_damaged_copy_is_written_over() {
    let dir = TempDir::new("asset-forms");
    let p = dir.path("p.ecadproj");
    drop(create(&p, &fixture().ledger, 2_000));
    let dxf = DXF.repeat(8);
    let put = || {
        let store = Store::open(&p, true).unwrap();
        let mut w = store.writer().unwrap();
        let put = w.put_asset("image/vnd.dxf", &dxf).unwrap();
        w.commit().unwrap();
        put
    };
    let read = |hash| Store::open(&p, false).unwrap().reader().unwrap().asset(&hash);
    let whole = Some(("image/vnd.dxf".to_string(), dxf.clone()));

    let (hash, wrote) = put();
    assert_eq!(hash, schema::asset_hash(&dxf), "the hash is of the file, not of what is stored");
    let packed = asset_row(&p, hash, None);
    assert_eq!((packed[0], packed.len() as u64), (ecad_file::pack::ZSTD, wrote));
    assert!(packed.len() < dxf.len());
    assert_eq!(read(hash).unwrap(), whole);

    // The same file stored raw is the same asset: it reads, and nothing is written over it.
    let raw = [&b"\x00\x0dimage/vnd.dxf"[..], &dxf].concat();
    asset_row(&p, hash, Some(raw.clone()));
    assert_eq!(read(hash).unwrap(), whole);
    assert_eq!(put(), (hash, 0));
    assert_eq!(asset_row(&p, hash, None), raw);

    // A flag no build writes is damage, and the message says what it is.
    let mut unknown = packed.clone();
    unknown[0] = 9;
    let mut cut = packed.clone();
    cut.truncate(packed.len() - 4);
    for (damaged, says) in [(unknown, "unknown compression flag 9"), (cut, "damaged compressed body")] {
        asset_row(&p, hash, Some(damaged));
        assert!(matches!(read(hash), Err(StoreError::Damaged(e)) if e.contains(says)), "{says}");
        assert_eq!(put(), (hash, wrote), "written over");
        assert_eq!(asset_row(&p, hash, None), packed);
    }
}

#[test]
fn a_damaged_tail_or_snapshot_opens_read_only_at_what_verifies() {
    let dir = TempDir::new("damaged");
    let mut f = fixture();
    let p = dir.path("p.ecadproj");
    let mut proj = create(&p, &f.ledger, 2_000);
    f.ledger.mark_persisted(f.ledger.head()).unwrap();
    let snap = f.ledger.head();
    edits(&mut f, 6);
    proj.save(&mut f.ledger).unwrap();
    let b = proj.branch();
    // Replace row snap+3's body through redb directly (what damage at rest looks like).
    drop(proj);
    {
        let db = redb::Database::builder().set_concurrency_mode(redb::ConcurrencyMode::SingleWriter).open(&p).unwrap();
        let w = db.begin_write().unwrap();
        {
            use redb::ReadableTable;
            let mut t = w.open_table(schema::TRANSACTIONS).unwrap();
            let key = schema::tx_key(b, snap + 3);
            let mut v = t.get(key).unwrap().unwrap().value().to_vec();
            // In the middle of the body (a Zstandard frame's last bytes are its checksum, which
            // the content's chain value makes redundant).
            let mid = 33 + (v.len() - 33) / 2;
            v[mid] ^= 0x20;
            t.insert(key, v.as_slice()).unwrap();
        }
        w.commit().unwrap();
    }
    let o = open(&p);
    let d = o.report.damage.clone().unwrap();
    assert_eq!(d.seq, Some(snap + 3), "{d:?}");
    assert_eq!(o.ledger.head(), snap + 2);
    assert!(o.project.read_only().is_some());
    assert_eq!(o.ledger.document(), &f.ledger.state_at(snap + 2).unwrap());
    let mut ledger = o.ledger;
    let mut proj = o.project;
    assert!(proj.save(&mut ledger).is_err(), "a damaged file is never written");
    assert!(o.report.describe().contains("read-only"));
}

#[test]
fn a_file_opens_from_its_bytes_in_memory() {
    // `Store::from_bytes`: a file read from its bytes in memory.
    let dir = TempDir::new("bytes");
    let mut f = fixture();
    let p = dir.path("p.ecadproj");
    let mut proj = create(&p, &f.ledger, 16);
    f.ledger.mark_persisted(f.ledger.head()).unwrap();
    edits(&mut f, 20);
    proj.save(&mut f.ledger).unwrap();
    drop(proj);
    let bytes = std::fs::read(&p).unwrap();
    let o = Project::open(Store::from_bytes(bytes).unwrap(), 1, WRITER).unwrap();
    assert!(o.report.damage.is_none(), "{:?}", o.report);
    assert_eq!(o.ledger.document(), f.ledger.document());
    assert_eq!(o.ledger.head(), f.ledger.head());
}

/// A snapshot records only the top 1 024 entries of each undo and redo
/// stack and how many lie below. Reopened, undo below them reads the whole stacks from the file
/// once and then undoes exactly as the replayed project; snapshots written after it are right.
#[test]
fn undo_below_the_recorded_stack_top_reads_the_history_once() {
    let dir = TempDir::new("stack-cap");
    let mut f = fixture();
    let first = f.ledger.head();
    for i in 0..1_100 {
        f.commit("Property", vec![Op::SetProperty { object: ObjectRef::Project, key: format!("k{i}"), before: None, after: Some("v".into()) }]);
    }
    let p = dir.path("p.ecadproj");
    let proj = create(&p, &f.ledger, 2_000);
    let r = proj.store().reader().unwrap();
    let head = r.auto_at_or_before(proj.branch(), f.ledger.head()).unwrap().unwrap();
    assert_eq!(head.undo.len() as u64, schema::STACK_CAP);
    assert_eq!(head.undo_hidden + schema::STACK_CAP, f.ledger.stacks().0.len() as u64);
    assert_eq!(head.stack_cap, schema::STACK_CAP);
    drop(r);
    drop(proj);
    let mut o = open(&p);
    assert_eq!(o.ledger.stack_depths().0, f.ledger.stacks().0.len() as u64);
    let mut reference = f.ledger.clone();
    // Undo below the 1 024 recorded entries, all the way back.
    let mut n = 0;
    while reference.undo(Author::User).is_ok() {
        o.ledger.undo(Author::User).unwrap();
        n += 1;
        if n % 100 == 0 || reference.head() > first + 2_000 {
            assert_eq!(o.ledger.document(), reference.document(), "after {n} undos");
        }
    }
    assert!(o.ledger.undo(Author::User).is_err());
    assert_eq!(o.ledger.document(), reference.document());
    assert_eq!(o.ledger.stack_rebuilds(), 1, "the history was read whole exactly once");
    // Saving now writes a snapshot whose stacks need the whole history at the base: still right.
    o.project.set_snapshot_every(16).unwrap();
    o.project.save(&mut o.ledger).unwrap();
    let v = ecad_file::verify::verify(o.project.store());
    assert!(v.ok, "{:#?}", v.lines);
    drop(o);
    let again = open(&p);
    assert_eq!(again.ledger.document(), reference.document());
    assert_eq!(again.ledger.stack_depths(), (reference.stacks().0.len() as u64, reference.stacks().1.len() as u64));
}

/// The store walks the history backwards for stack entries below what a snapshot held: the same
/// entries as slicing the stacks replayed from the root, for undos and redos mixed with edits.
#[test]
fn the_backward_walk_finds_the_same_stack_entries_as_a_full_replay() {
    let dir = TempDir::new("walk");
    let mut f = fixture();
    edits(&mut f, 60);
    for _ in 0..9 {
        f.ledger.undo(Author::User).unwrap();
    }
    f.ledger.redo(Author::User).unwrap();
    f.ledger.redo(Author::User).unwrap();
    let p = dir.path("p.ecadproj");
    drop(create(&p, &f.ledger, 2_000));
    let o = open(&p);
    let h = o.ledger.history().unwrap().clone();
    let at = f.ledger.head();
    let (undo, redo) = f.ledger.stacks();
    for (which, full) in [(true, &undo), (false, &redo)] {
        for (skip, count) in [(0, 1), (0, 5), (2, 3), (3, 10), (0, 10_000), (50, 7), (10_000, 4)] {
            let walked = h.stack_slice(at, which, skip, count).unwrap();
            let end = full.len().saturating_sub(skip as usize);
            let start = end.saturating_sub(count as usize);
            let seqs = |v: &[(u64, TxId)]| v.iter().map(|x| x.0).collect::<Vec<_>>();
            assert_eq!(seqs(&walked), seqs(&full[start..end]), "undo {which}, skip {skip}, count {count}");
        }
    }
}

/// `ProjectSettings.wiring` and `Definition.bridges` survive the
/// chunks (in a snapshot and in the tail).
#[test]
fn wiring_settings_and_bridges_survive_chunks() {
    let dir = TempDir::new("wiring");
    let mut f = fixture();
    // In the tail: written by a save after the file was created.
    let tail = dir.path("tail.ecadproj");
    create(&tail, &f.ledger, 2_000);
    let mut o = open(&tail);
    let before = f.ledger.document().settings().clone();
    let mut after = before.clone();
    after.wiring.colour_style = Some(ecad_model::geometry::colour::ColourWords::Code3);
    after.wiring.label_height = Some(2.5);
    after.wiring.label_rule = Some(ecad_model::connectivity::wiring::LabelRule::Each);
    after.wiring.label_min_length = Some(10.0);
    let def: DefinitionId = f.ids.fresh();
    let mut bridged = coil(2.0);
    bridged.name = "Bridged".parse().unwrap();
    bridged.bridges = vec![vec!["A1".parse().unwrap(), "A2".parse().unwrap()]];
    let edits = [
        ("Wiring", vec![Op::SetProjectSettings { before, after: after.clone() }]),
        ("Embed", vec![Op::EmbedDefinition { id: def, definition: bridged.clone() }]),
    ];
    for (label, ops) in edits {
        f.commit(label, ops.clone());
        o.ledger.commit(Author::User, label, ops).unwrap();
    }
    o.project.save(&mut o.ledger).unwrap();
    drop(o);
    let expected = f.ledger.document().clone();
    let check = |doc: &Document, how: &str| {
        assert_eq!(doc, &expected, "{how}");
        assert_eq!(doc.settings().wiring, after.wiring, "{how}: the wiring settings");
        assert_eq!(doc.definitions().get(&def).map(|d| &d.bridges), Some(&bridged.bridges), "{how}: the bridges");
    };
    let o = open(&tail);
    assert!(o.report.damage.is_none() && o.report.tail == 2, "{:?}", o.report);
    check(o.ledger.document(), "tail");
    // In the head snapshot.
    let snap = dir.path("snap.ecadproj");
    create(&snap, &f.ledger, 2_000);
    let o = open(&snap);
    assert_eq!(o.report.tail, 0);
    check(o.ledger.document(), "snapshot");
}

/// A project of `n` edits written to `p`, and the reference ledger.
pub(crate) fn deep(dir: &TempDir, n: usize) -> (PathBuf, Ledger) {
    let mut f = fixture();
    for i in 0..n {
        f.commit("Property", vec![Op::SetProperty { object: ObjectRef::Project, key: format!("k{i}"), before: None, after: Some("v".into()) }]);
    }
    let p = dir.path("p.ecadproj");
    create(&p, &f.ledger, 2_000);
    (p, f.ledger)
}

/// Rewrite the head snapshot's version row of the file at `p` with `edit`.
pub(crate) fn craft_head_record(p: &std::path::Path, head: u64, edit: impl FnOnce(&mut schema::VersionRecord)) {
    let store = Store::open(p, true).unwrap();
    let branch = BranchId::main_of(PROJECT.0);
    let r = store.reader().unwrap();
    let mut v = r.auto_at_or_before(branch, head).unwrap().unwrap();
    drop(r);
    edit(&mut v);
    let mut w = store.writer().unwrap();
    w.put_version(branch, &v).unwrap();
    w.commit().unwrap();
}

/// Readers take the stack cap from the record, not this build's 1 024: a record written with a
/// cap of 100 reads the entries below it 100 at a time, and undoes exactly as the replayed
/// project all the way back.
#[test]
fn a_stack_record_with_another_cap_is_read_with_its_own_cap() {
    let dir = TempDir::new("other-cap");
    let (p, reference) = deep(&dir, 400);
    let depth = reference.stacks().0.len() as u64;
    craft_head_record(&p, reference.head(), |v| {
        let cut = v.undo.len() - 100;
        v.undo.drain(..cut);
        v.undo_hidden += cut as u64;
        v.stack_cap = 100;
    });
    let mut o = open(&p);
    assert!(o.report.damage.is_none(), "{:?}", o.report);
    assert_eq!(o.ledger.stack_depths().0, depth);
    let mut r = reference.clone();
    while r.undo(Author::User).is_ok() {
        o.ledger.undo(Author::User).unwrap();
    }
    assert_eq!(o.ledger.document(), r.document());
    assert!(o.ledger.undo(Author::User).is_err());
    // The entries below the record, 100 at a time (1 024 at a time would be one read).
    assert_eq!(u64::from(o.ledger.stack_rebuilds()), (depth - 100).div_ceil(100));
    assert!(o.ledger.stack_rebuilds() > 1);
}

/// Crafted stack records (deeper than the history, more entries than the cap, entries below with
/// no cap) are damage: the project opens read-only from the root, never overflows.
#[test]
fn crafted_stack_records_open_read_only_from_the_root() {
    type Craft = fn(&mut schema::VersionRecord);
    let crafts: [(&str, Craft); 4] = [
        ("undo deeper than u64", |v| v.undo_hidden = u64::MAX),
        ("redo deeper than the history", |v| v.redo_hidden = v.point.seq),
        ("more entries than the cap", |v| v.stack_cap = 2),
        ("entries below and no cap", |v| {
            v.undo_hidden = 1;
            v.stack_cap = 0;
        }),
    ];
    for (what, craft) in crafts {
        let dir = TempDir::new("crafted-stack");
        let (p, reference) = deep(&dir, 20);
        craft_head_record(&p, reference.head(), craft);
        let o = Project::open(Store::open(&p, true).unwrap(), SEED ^ 1, WRITER).unwrap_or_else(|e| panic!("{what}: refused the whole project: {e}"));
        assert!(o.report.damage.is_some(), "{what}: no damage reported");
        assert!(o.project.read_only().is_some(), "{what}: not read-only");
        assert_eq!(o.ledger.document(), reference.document(), "{what}");
    }
}

/// A crafted file with a stored row at `u64::MAX`: appending after it is refused (no overflow),
/// and the project still opens. (The export's refusal of the gap is tested with `ecadinspect`, in
/// `tools/ecad-inspector`.)
#[test]
fn a_row_at_the_largest_sequence_number_is_refused_not_overflowed() {
    let dir = TempDir::new("max-seq");
    let f = fixture();
    let p = dir.path("p.ecadproj");
    create(&p, &f.ledger, 2_000);
    let branch = BranchId::main_of(PROJECT.0);
    {
        let db = redb::Database::open(&p).unwrap();
        let w = db.begin_write().unwrap();
        {
            let mut t = w.open_table(schema::TRANSACTIONS).unwrap();
            let value = schema::tx_value(0, &[0; 32], b"{}");
            t.insert(schema::tx_key(branch, u64::MAX), value.as_slice()).unwrap();
        }
        w.commit().unwrap();
    }
    let store = Store::open(&p, true).unwrap();
    let mut w = store.writer().unwrap();
    for seq in [0, 1, u64::MAX] {
        assert!(matches!(w.append_tx(branch, seq, &[0; 32], b"{}"), Err(StoreError::Refused(_))), "seq {seq}");
    }
    drop(w);
    drop(store);
    let o = open(&p);
    assert_eq!(o.ledger.document(), f.ledger.document());
}

/// A new file is created with create-new semantics: a file already at that name is refused and
/// left as it was.
#[test]
fn creating_a_file_never_replaces_one_already_there() {
    let dir = TempDir::new("create-new");
    let p = dir.path("taken.ecadproj");
    std::fs::write(&p, b"someone else's file").unwrap();
    assert!(matches!(Store::create(&p), Err(StoreError::Refused(_))));
    assert_eq!(std::fs::read(&p).unwrap(), b"someone else's file");
}
