//! A file of an older version is brought up to date when it is opened: everything in it is there, the file as it was is kept beside it,
//! and where nothing may be written nothing is.
//!
//! The steps from version to version are made up here, and no program has them. Most tests make a file of the version before this one's
//! (a step's label and a branch's name had other field names) and open it as any file. The last ones take a file as it is written today
//! on to the next version.

use std::path::{Path, PathBuf};

use crate::common::*;
use crate::container::files::{TempDir, edits};
use ecad_file::dev::older as dev;
use ecad_file::disk::{DiskProject, OpenedDisk};
use ecad_file::schema::{BranchId, RowKind};
use ecad_file::update::{NotTurned, Row, Upgrade, Upgrades};
use ecad_file::verify::verify;
use ecad_file::{FileError, Project, ReadOnly, SCHEMA_VERSION, Store, journal};
use ecad_model::*;
use ecad_store::disk::{LockAttempt, WriterLock};
use serde_json::{Value, json};

const OLD: u64 = SCHEMA_VERSION - 1;

fn rename(v: &mut Value, from: &str, to: &str) {
    let fields = v.as_object_mut().unwrap();
    let value = fields.remove(from).unwrap_or_else(|| panic!("no {from}"));
    fields.insert(to.into(), value);
}

/// How version `OLD` wrote a row.
fn back(row: Row, v: &mut Value) {
    match row {
        Row::Step => rename(v, "label", "title"),
        Row::Branch => rename(v, "name", "title"),
        Row::Version => {}
    }
}

fn forward(row: Row, v: &mut Value) -> std::result::Result<(), NotTurned> {
    match row {
        Row::Step => rename(v, "title", "label"),
        Row::Branch => rename(v, "title", "name"),
        Row::Version => {}
    }
    Ok(())
}

const MADE_UP: Upgrades = Upgrades { first: OLD, list: &[Upgrade { from: OLD, change: forward }] };

/// The file of a program before this one.
const OLD_WRITER: &str = "ecad 0.6.0";
const COPY: &str = "p (as saved by ECADCraft 0.6.0).ecadproj";

fn names(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    out.sort();
    out
}

fn line(l: &mut Ledger, ids: &mut IdAllocator, page: PageId, layer: LayerId, x: f64) -> Op {
    let item = Item::new(page, style(layer), ItemKind::Primitive(Primitive::Line { a: Pt::new(x, 0.0), b: Pt::new(x, 9.0) }));
    let op = Op::AddItem { id: ids.fresh(), item };
    l.commit(Author::User, "LINE", vec![op.clone()]).unwrap();
    op
}

/// A project at `p` with everything a file can hold: the fixture, blocks of steps, snapshots, a checkpoint, a branch with a branch of its
/// own, and a merge into `main`; shown on `main`.
fn whole(p: &Path) {
    let mut f = fixture();
    edits(&mut f, 150);
    let at = f.ledger.head();
    f.commit("Name", vec![Op::NameVersion { name: PointName::version("For approval").unwrap(), at, description: None }]);
    let mut proj = Project::create(Store::create(p).unwrap(), PROJECT, &f.ledger, Some(1), OLD_WRITER, 64).unwrap().0;
    f.ledger.mark_persisted(f.ledger.head()).unwrap();
    let (main, fork) = (proj.branch(), f.ledger.head() - 20);
    let mut ids = IdAllocator::seeded(99);
    let (b, _) = proj.create_branch(ecad_store::random_u128(), "Option B", main, fork, Some(7), None).unwrap();
    let (mut bl, _) = proj.switch_to(&f.ledger, b, 2).unwrap();
    let added = line(&mut bl, &mut ids, f.page, f.layer, 500.0);
    line(&mut bl, &mut ids, f.page, f.layer, 510.0);
    proj.save(&mut bl).unwrap();
    let source = proj.head();
    let (c, _) = proj.create_branch(ecad_store::random_u128(), "Option C", b, 1, None, None).unwrap();
    let (mut cl, _) = proj.switch_to(&bl, c, 3).unwrap();
    line(&mut cl, &mut ids, f.page, f.layer, 520.0);
    proj.save(&mut cl).unwrap();
    let (mut ml, _) = proj.switch_to(&cl, main, 4).unwrap();
    let kind = TxKind::Merge {
        source: b.0,
        source_head: StepPoint { seq: source.0, chain: source.1 },
        ancestor: BranchPoint { branch: main.0, seq: fork, chain: proj.chain_of(main, fork).unwrap() },
    };
    let tx = ml.commit_merge(Author::User, "Merge \"Option B\"", kind, vec![added], None, Passes::default()).unwrap();
    proj.close_on_save(tx, b);
    proj.save(&mut ml).unwrap();
    ml.undo(Author::User).unwrap();
    ml.redo(Author::User).unwrap();
    for i in 0..5 {
        line(&mut ml, &mut ids, f.page, f.layer, 600.0 + f64::from(i));
    }
    proj.save(&mut ml).unwrap();
}

/// What a person has in a file, whatever its rows look like: each branch with its state, its steps, its named points and its merges.
fn holds(store: &Store) -> Vec<String> {
    let r = store.reader().unwrap();
    let project = ecad_file::project::project_id(&r).unwrap();
    let mut out = Vec::new();
    for (id, rec) in r.branches().unwrap() {
        let (doc, _) = ecad_file::project::line_state(&r, &ecad_file::project::lineage(&r, project, id).unwrap(), 0, rec.head.seq).unwrap();
        out.push(format!("{id:?} {} {:?} {:?} {:?} {:?}", rec.name, rec.status, rec.parent, rec.fork_point.map(|p| p.seq), rec.merged));
        out.push(format!("{doc:?}"));
        let names = r.names(id).unwrap();
        for step in r.stored_steps(id, 1..=rec.head.seq).unwrap() {
            let mut v = ecad_file::record::value(&step.unwrap().record, &names).unwrap();
            if let Some(merge) = v["kind"].get_mut("merge") {
                merge["source_head"]["chain"].take();
                merge["ancestor"]["chain"].take();
            }
            out.push(v.to_string());
        }
        for kind in [RowKind::VERSION, RowKind::REVISION, RowKind::Auto, RowKind::Merge] {
            for v in r.versions(id, kind).unwrap() {
                out.push(format!("{kind:?} {} {} {:?} {:?} {:?} {:?}", v.name, v.point.seq, v.release, v.undo, v.redo, v.chunks.keys()));
            }
        }
    }
    r.asset_rows(&mut |hash, row| {
        out.push(format!("{hash:?} {}", row.len()));
        Ok(())
    })
    .unwrap();
    out
}

/// A folder with the older file `p.ecadproj`, which this test's program can bring up to date; and what the project holds.
struct OldFile {
    dir: TempDir,
    p: PathBuf,
    bytes: Vec<u8>,
    holds: Vec<String>,
}

fn old_file(name: &str) -> OldFile {
    let dir = TempDir::new(name);
    let made = TempDir::new("as-it-is-now");
    let now = made.path("p.ecadproj");
    whole(&now);
    let store = Store::open(&now, false).unwrap();
    let bytes = dev::as_older(&store, OLD, back, OLD_WRITER).unwrap();
    let p = dir.path("p.ecadproj");
    std::fs::write(&p, &bytes).unwrap();
    dev::know(p.parent().unwrap(), MADE_UP);
    OldFile { holds: holds(&store), dir, p, bytes }
}

impl OldFile {
    fn folder(&self) -> &Path {
        self.p.parent().unwrap()
    }

    fn open(&self) -> OpenedDisk {
        DiskProject::open(&self.p, SEED ^ 1, WRITER).unwrap()
    }

    /// Nothing was written: the folder has what it had, and the file is as it was.
    fn untouched(&self, had: &[String]) {
        assert_eq!(names(self.folder()), had);
        assert!(std::fs::read(&self.p).unwrap() == self.bytes, "the file is as it was");
    }

    /// A journal beside the file, as its own program left it, with `n` changes the file did not get; what the last `cut` bytes of it are
    /// is lost.
    fn leave_journal(&self, n: u64, cut: usize) -> Vec<u8> {
        let store = Store::from_bytes(self.bytes.clone()).unwrap();
        let r = store.reader().unwrap();
        let main = BranchId::main_of(PROJECT.0);
        // The row of a branch is not one this program reads: its last step says where it ends.
        let seq = r.last_seq(main).unwrap().unwrap();
        let mut prev = r.chain(main, seq).unwrap().unwrap();
        let mut names = r.names(main).unwrap();
        let branch: String = main.0.iter().map(|b| format!("{b:02x}")).collect();
        let mut out = format!("{} {:032x} {branch} {seq} {}\n", journal::MAGIC, PROJECT.0, ecad_file::chain::hex(&prev)).into_bytes();
        for i in 1..=n {
            let op = Op::SetProperty { object: ObjectRef::Project, key: format!("unsaved{i}"), before: None, after: Some("yes".into()) };
            let step = json!({
                "type": "tx", "seq": seq + i, "id": format!("{:032x}", 0xabc0_0000_u64 + i), "kind": "edit", "author": "user", "time_ms": 1,
                "title": "Property", "ops": [ecad_file::record::op_value(&op).unwrap()],
            });
            let record = ecad_file::compact::write(&step, &mut names, seq + i).unwrap();
            let chain = ecad_file::chain::tx_hash(&prev, &record);
            let mut frame = u32::try_from(record.len()).unwrap().to_le_bytes().to_vec();
            frame.extend([record.as_slice(), &chain].concat());
            let crc = ecad_file::crc32c(&frame);
            frame.extend(crc.to_le_bytes());
            out.extend(frame);
            prev = chain;
        }
        out.truncate(out.len() - cut);
        std::fs::write(journal::beside(&self.p), &out).unwrap();
        out
    }
}

fn unsaved(l: &Ledger) -> usize {
    l.document().display().keys().filter(|k| k.starts_with("unsaved")).count()
}

#[test]
fn an_older_file_is_brought_up_to_date_with_all_it_holds_and_its_copy_beside_it() {
    let old = old_file("older");
    let o = old.open();
    let updated = o.updated.clone().expect("it is said");
    assert_eq!((updated.from.file, updated.from.program.as_deref(), updated.copy_name().as_deref()), (OLD, Some("0.6.0"), Some(COPY)));
    assert!(updated.sentence().contains(COPY) && updated.sentence().contains("ECADCraft 0.6.0"), "{}", updated.sentence());
    assert!(o.project.read_only().is_none() && o.report.damage.is_none());
    assert!(std::fs::read(old.dir.path(COPY)).unwrap() == old.bytes, "the copy is the file as it was");
    let (mut project, mut ledger) = (o.project, o.ledger);

    // Work goes on in it.
    ledger.undo(Author::User).unwrap();
    ledger.redo(Author::User).unwrap();
    project.save(&mut ledger).unwrap();
    drop(project);
    assert_eq!(names(old.folder()), [COPY, "p.ecadproj"], "nothing else is left in the folder");
    let store = Store::open(&old.p, false).unwrap();
    let found = verify(&store);
    assert!(found.ok, "{:#?}", found.lines);
    drop(store);

    // It is a file like any other now.
    let again = old.open();
    assert!(again.updated.is_none() && again.project.read_only().is_none());
    assert_eq!(names(old.folder()).iter().filter(|n| n.ends_with(".ecadproj")).count(), 2, "one copy only");
}

/// Every branch, step, checkpoint, merge and picture is there, and the same.
#[test]
fn nothing_an_older_file_holds_is_lost() {
    let old = old_file("older-all");
    drop(old.open());
    let now = holds(&Store::open(&old.p, false).unwrap());
    assert_eq!(now.len(), old.holds.len());
    for (now, was) in now.iter().zip(&old.holds) {
        assert!(now == was, "was: {was:.400}\nnow: {now:.400}");
    }
}

#[test]
fn work_an_older_program_had_not_saved_is_brought_along() {
    let old = old_file("older-journal");
    let journal = old.leave_journal(2, 0);
    let o = old.open();
    let updated = o.updated.clone().unwrap();
    assert_eq!((updated.recovered, updated.journal_cut, unsaved(&o.ledger)), (2, None, 2));
    drop(o);
    assert!(!journal::beside(&old.p).exists(), "its changes are in the file");
    assert!(std::fs::read(journal::beside(&old.dir.path(COPY))).unwrap() == journal, "the copy has its journal");
    assert_eq!(unsaved(&old.open().ledger), 2);
}

/// A journal with a damaged end gives what is sound of it, and all of it is kept.
#[test]
fn a_damaged_journal_of_an_older_program_is_kept_whole() {
    let old = old_file("older-journal-cut");
    let mut journal = old.leave_journal(2, 0);
    let n = journal.len();
    journal[n - 20] ^= 0xFF;
    std::fs::write(journal::beside(&old.p), &journal).unwrap();
    let o = old.open();
    let updated = o.updated.clone().unwrap();
    assert!(updated.recovered == 1 && updated.journal_cut.is_some(), "{updated:?}");
    assert!(std::fs::read(journal::beside(&old.dir.path(COPY))).unwrap() == journal);

    // One that is no journal of this file stays where it is, for opening to say so.
    let old = old_file("older-journal-other");
    std::fs::write(journal::beside(&old.p), "not a journal").unwrap();
    let o = old.open();
    assert_eq!(o.updated.as_ref().map(|u| u.recovered), Some(0));
    assert_eq!(std::fs::read(journal::beside(&old.p)).unwrap(), b"not a journal");
}

/// Shown from memory, with the work that was not saved, and nothing written; Save As makes a whole file of it.
fn shown_only(old: &OldFile, o: OpenedDisk, had: &[String]) {
    let (mut project, mut ledger) = (o.project, o.ledger);
    let updated = o.updated.expect("it is said");
    assert_eq!((updated.copy, updated.recovered, unsaved(&ledger)), (None, 1, 1));
    assert!(project.read_only().is_some());
    assert!(project.save(&mut ledger).is_err());
    old.untouched(had);
    let other = TempDir::new("older-save-as");
    let to = other.path("new.ecadproj");
    project.save_as(&to, &mut ledger, None, WRITER).unwrap();
    drop(project);
    let store = Store::open(&to, false).unwrap();
    let found = verify(&store);
    assert!(found.ok, "{:#?}", found.lines);
    assert_eq!(store.reader().unwrap().branches().unwrap().len(), 3, "with its history");
    assert_eq!(names(old.folder()).iter().filter(|n| n.contains("as saved by")).count(), 0);
}

#[test]
fn nothing_is_written_when_it_is_opened_for_reading() {
    let old = old_file("older-reading");
    old.leave_journal(1, 0);
    let had = names(old.folder());
    let o = DiskProject::open_read_only(&old.p, SEED ^ 1, WRITER).unwrap();
    old.untouched(&had);
    shown_only(&old, o, &had);
}

#[test]
fn nothing_is_written_while_another_session_has_it() {
    let old = old_file("older-held");
    old.leave_journal(1, 0);
    let LockAttempt::Acquired { lock, .. } = WriterLock::try_acquire(&old.p, "an older ECADCraft").unwrap() else { panic!("the lock is free") };
    let had = names(old.folder());
    let o = old.open();
    assert!(matches!(o.project.read_only(), Some(ReadOnly::Locked { .. })));
    shown_only(&old, o, &had);
    drop(lock);
}

#[test]
fn nothing_is_left_behind_on_a_full_disk() {
    let old = old_file("older-full");
    old.leave_journal(1, 0);
    let had = names(old.folder());
    let drive = ecad_store::dev::drive::Drive::at(old.folder());
    drive.is_full(true);
    let o = old.open();
    assert!(matches!(o.project.read_only(), Some(ReadOnly::NotUpdated(_))), "{:?}", o.project.read_only());
    shown_only(&old, o, &had);
    // With room again it is brought up to date.
    drive.is_full(false);
    assert!(old.open().updated.unwrap().copy.is_some());
}

/// A folder nobody may write to, and a file nobody may.
#[cfg(unix)]
#[test]
fn nothing_is_written_where_it_may_not_be() {
    use std::os::unix::fs::PermissionsExt;
    for file_only in [false, true] {
        let old = old_file("older-denied");
        old.leave_journal(1, 0);
        let had = names(old.folder());
        let (at, usual, mode) = if file_only { (old.p.as_path(), 0o644, 0o444) } else { (old.folder(), 0o755, 0o555) };
        std::fs::set_permissions(at, std::fs::Permissions::from_mode(mode)).unwrap();
        // The system administrator may write anywhere: nothing to see then.
        if std::fs::OpenOptions::new().append(true).open(&old.p).is_ok() && std::fs::write(old.dir.path("x"), "").is_ok() {
            return;
        }
        let o = old.open();
        shown_only(&old, o, &had);
        std::fs::set_permissions(at, std::fs::Permissions::from_mode(usual)).unwrap();
    }
}

/// The new file and the copy are for the same people as the old one.
#[cfg(unix)]
#[test]
fn the_new_file_keeps_who_may_read_it() {
    use std::os::unix::fs::PermissionsExt;
    let old = old_file("older-mode");
    std::fs::set_permissions(&old.p, std::fs::Permissions::from_mode(0o600)).unwrap();
    drop(old.open());
    for p in [&old.p, &old.dir.path(COPY)] {
        assert_eq!(std::fs::metadata(p).unwrap().permissions().mode() & 0o777, 0o600, "{}", p.display());
    }
}

/// A copy that is there already, from an update that was cut short, is the copy; another file of that name is left alone.
#[test]
fn a_copy_is_made_once_and_replaces_nothing() {
    let old = old_file("older-copy");
    std::fs::write(old.dir.path(COPY), &old.bytes).unwrap();
    assert_eq!(old.open().updated.unwrap().copy_name().as_deref(), Some(COPY));
    assert_eq!(names(old.folder()), [COPY, "p.ecadproj"]);

    let old = old_file("older-copy-taken");
    std::fs::write(old.dir.path(COPY), "somebody else's").unwrap();
    assert_eq!(old.open().updated.unwrap().copy_name().as_deref(), Some("p (as saved by ECADCraft 0.6.0) 2.ecadproj"));
    assert_eq!(std::fs::read(old.dir.path(COPY)).unwrap(), b"somebody else's");
}

/// An older file that does not read whole is left alone, in words that say what to do: no part of it goes missing unseen.
#[test]
fn an_older_file_that_does_not_read_whole_is_left_as_it_is() {
    let old = old_file("older-damaged");
    let main = BranchId::main_of(PROJECT.0);
    {
        let db = redb::Database::open(&old.p).unwrap();
        let w = db.begin_write().unwrap();
        {
            let mut t = w.open_table(ecad_file::schema::TRANSACTIONS).unwrap();
            let (k, mut v) = {
                let row = redb::ReadableTable::iter(&t).unwrap().map(|r| r.unwrap()).find(|(k, _)| k.value()[..16] == main.0).unwrap();
                (row.0.value(), row.1.value().to_vec())
            };
            let n = v.len();
            v[n - 3] ^= 0xFF;
            t.insert(k, v.as_slice()).unwrap();
        }
        w.commit().unwrap();
    }
    let bytes = std::fs::read(&old.p).unwrap();
    let had = names(old.folder());
    for open in [DiskProject::open, DiskProject::open_read_only] {
        let e = open(&old.p, SEED ^ 1, WRITER).map(|_| ()).unwrap_err().to_string();
        assert!(e.contains("ECADCraft 0.6.0") && e.contains("could not be brought up to date") && e.contains("left as it is"), "{e}");
        assert_eq!(names(old.folder()), had);
        assert!(std::fs::read(&old.p).unwrap() == bytes);
    }
}

// --- From today's version to the next one -------------------------------------------------------

fn golden() -> Store {
    Store::from_bytes(std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/project.ecadproj")).unwrap()).unwrap()
}

fn said_otherwise(row: Row, v: &mut Value) -> std::result::Result<(), NotTurned> {
    if row == Row::Step {
        let label = v["label"].as_str().ok_or_else(|| NotTurned("no label".into()))?.to_uppercase();
        v["label"] = label.into();
    }
    Ok(())
}

/// The program's own version, `n` on.
fn meta_version(store: &Store) -> Value {
    store.reader().unwrap().meta_json("schema_version").unwrap().unwrap()
}

/// A file as this build writes it goes on to version 22 by a step that changes every record.
#[test]
fn todays_file_goes_on_to_the_next_version() {
    let now = golden();
    let next = dev::brought(&now, &[Upgrade { from: SCHEMA_VERSION, change: said_otherwise }], WRITER).unwrap();
    assert_eq!(meta_version(&next), json!(SCHEMA_VERSION + 1));
    let (a, b) = (now.reader().unwrap(), next.reader().unwrap());
    let main = BranchId::main_of(PROJECT.0);
    let (names_a, names_b) = (a.names(main).unwrap(), b.names(main).unwrap());
    let (was, is) = (a.stored_steps(main, 1..=u64::MAX).unwrap(), b.stored_steps(main, 1..=u64::MAX).unwrap());
    assert!(!was.is_empty() && was.len() == is.len());
    for (was, is) in was.into_iter().zip(is) {
        let mut want = ecad_file::record::value(&was.unwrap().record, &names_a).unwrap();
        said_otherwise(Row::Step, &mut want).unwrap();
        assert_eq!(ecad_file::record::value(&is.unwrap().record, &names_b).unwrap(), want);
    }
}

/// A version that changed nothing in the records leaves the history as it is, to its last chain value.
#[test]
fn a_step_that_changes_nothing_keeps_the_history_to_the_byte() {
    let now = golden();
    let next = dev::brought(&now, &[Upgrade { from: SCHEMA_VERSION, change: |_, _| Ok(()) }], WRITER).unwrap();
    let head = |s: &Store| s.reader().unwrap().branch(BranchId::main_of(PROJECT.0)).unwrap().unwrap().head;
    assert_eq!(head(&now), head(&next));
    assert_eq!(holds(&now), {
        let r = next.writer().unwrap();
        drop(r);
        let mut w = next.writer().unwrap();
        w.set_meta("schema_version", &json!(SCHEMA_VERSION)).unwrap();
        w.commit().unwrap();
        holds(&next)
    });
}

#[test]
fn an_upgrade_that_cannot_do_it_says_why() {
    let e = dev::brought(&golden(), &[Upgrade { from: SCHEMA_VERSION, change: |_, _| Err(NotTurned("no such symbol".into())) }], WRITER).unwrap_err();
    assert_eq!(e, FileError::Upgrade { from: SCHEMA_VERSION, why: "no such symbol".into() });
}
