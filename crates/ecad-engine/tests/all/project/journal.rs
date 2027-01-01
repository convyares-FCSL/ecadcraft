//! The recovery journal of a project file on disk: edits are journalled off the commit path, work the file lacks
//! after a crash is back on the next open, a damaged journal is refused or cut and never panics, and a commit
//! right after a write of the file is neither lost nor applied twice. The steps follow "After a crash" in
//! `docs/user/recovery.md`.

use std::path::{Path, PathBuf};

use crate::common::{H, pts, small_project};
use ecad_canvas::Session;
use ecad_engine::{Persistence, ProjectHandle};
use ecad_model::Document;
use serde_json::{Value, json};

/// A fresh folder under the system temp folder, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad-engine-{name}-{}", ecad_store::disk::unique()));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn journal_of(path: &str) -> PathBuf {
    ecad_file::journal::beside(Path::new(path))
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    ecad_store::disk::sibling(path, suffix)
}

/// A small project saved as `demo.ecadproj` in `d`: its handle and the file's path.
fn saved_project(d: &TempDir, seed: u64) -> (H, String) {
    let (mut h, ..) = small_project(seed);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = d.0.join("demo.ecadproj").display().to_string();
    h.run("saveas", json!({"path": path})).unwrap();
    (h, path)
}

/// `n` wires, one transaction each.
fn wires(h: &mut H, from: usize, n: usize) {
    for i in from..from + n {
        let y = 50.0 + 5.0 * i as f64;
        h.run("wire", json!({"points": pts(&[(0.0, y), (30.0, y)])})).unwrap();
    }
}

/// The session ends without saving or closing: the project is dropped as a crash leaves it (the
/// journal thread writes what it was sent; nothing else happens).
fn crash(h: H) {
    drop(h);
}

fn reopen(path: &str) -> (H, String) {
    let mut s = Session::empty();
    let (project, summary) = ProjectHandle::open_file(&mut s, path, 91).unwrap();
    (H { s, project, trail: Vec::new() }, summary)
}

fn seqs_are_consecutive(h: &mut H) {
    let log = h.p(|p| p.ledger.full_log().unwrap());
    for (i, t) in log.iter().enumerate() {
        assert_eq!(t.seq, i as u64 + 1, "each transaction once, in order");
    }
}

#[test]
fn work_the_file_lacks_after_a_crash_is_back_on_open_as_it_was() {
    let d = TempDir::new("journal-crash");
    let (mut h, path) = saved_project(&d, 41);
    let start = h.doc();
    wires(&mut h, 0, 3);
    let live: Document = h.doc();
    let head = h.p(|p| p.ledger.head());
    crash(h);
    assert!(journal_of(&path).exists(), "the journal outlives the session");

    let (mut h, summary) = reopen(&path);
    assert!(summary.contains("3 changes") && summary.contains("put back"), "{summary}");
    assert!(h.p(|p| p.storage.open_plain), "nothing that needs a dialog");
    assert_eq!(h.doc(), live, "the same objects and IDs as before the crash");
    assert_eq!(h.p(|p| p.ledger.head()), head);
    seqs_are_consecutive(&mut h);
    h.check();

    // Work goes on in the same journal: a second crash before the file is written brings back both.
    wires(&mut h, 3, 1);
    let live = h.doc();
    crash(h);
    let (mut h, summary) = reopen(&path);
    assert!(summary.contains("4 changes"), "{summary}");
    assert_eq!(h.doc(), live);
    seqs_are_consecutive(&mut h);

    // Closing puts it in the file; the journal goes. Undo reaches back over all of it.
    crate::common::close_all(&mut h.s);
    drop(h);
    assert!(!journal_of(&path).exists());
    let (mut h, summary) = reopen(&path);
    assert!(!summary.contains("put back"), "{summary}");
    assert_eq!(h.doc(), live);
    for _ in 0..4 {
        h.run("u", Value::Null).unwrap();
    }
    assert_eq!(h.doc(), start, "undo takes back work from before the crash");
}

#[test]
fn a_commit_right_after_a_write_is_neither_lost_nor_applied_twice() {
    // Without waiting for the journal thread (the two edits may not be written yet when the file is), and after
    // waiting (they are written, then deleted).
    for wait in [false, true] {
        let d = TempDir::new("journal-race");
        let (mut h, path) = saved_project(&d, 44);
        wires(&mut h, 0, 2);
        if wait {
            h.cfg(|p| p.journal_flush());
        }
        h.write().unwrap();
        let written = h.p(|p| p.ledger.head());
        // Lands before the journal thread has handled the new base.
        wires(&mut h, 2, 1);
        let live = h.doc();
        crash(h);

        let (mut h, summary) = reopen(&path);
        assert!(summary.contains("Your last change was put back."), "wait {wait}: {summary}");
        assert_eq!(h.doc(), live, "wait {wait}");
        assert_eq!(h.p(|p| p.ledger.head()), written + 1);
        seqs_are_consecutive(&mut h);
    }
}

#[test]
fn a_damaged_or_truncated_journal_is_refused_or_cut_never_a_panic() {
    let d = TempDir::new("journal-damage");
    let (mut h, path) = saved_project(&d, 45);
    let saved_doc = h.doc();
    let saved = h.p(|p| p.ledger.head());
    wires(&mut h, 0, 4);
    crash(h);
    let journal = journal_of(&path);
    let refused = with_suffix(&journal, ecad_file::journal::REFUSED);
    let good = std::fs::read(&journal).unwrap();
    let header_end = good.iter().position(|b| *b == b'\n').unwrap() + 1;

    // Truncated in its last frame: the first three are back, as a crash mid-write leaves it.
    std::fs::write(&journal, &good[..good.len() - 10]).unwrap();
    let (mut h, summary) = reopen(&path);
    assert!(summary.contains("3 changes"), "{summary}");
    h.check();
    drop(h);

    // A flipped byte in the second frame: the first is back, with the reason, and all of it is kept aside.
    let first_frame = 4 + u32::from_le_bytes(good[header_end..header_end + 4].try_into().unwrap()) as usize + 36;
    let mut flipped = good.clone();
    flipped[header_end + first_frame + 20] ^= 0x40;
    std::fs::write(&journal, &flipped).unwrap();
    let (mut h, summary) = reopen(&path);
    assert!(summary.contains("Your last change was put back.") && summary.contains("damaged"), "{summary}");
    assert!(!h.p(|p| p.storage.open_plain), "the window says so");
    assert_eq!(h.p(|p| p.ledger.head()), saved + 1);
    assert_eq!(std::fs::read(&refused).unwrap(), flipped);
    drop(h);

    // Not a journal at all, and another project's: refused, kept aside, the file opens as written.
    for bad in [b"not a journal".to_vec(), good.iter().map(|b| if *b == b'0' { b'1' } else { *b }).collect()] {
        std::fs::write(&journal, &bad).unwrap();
        let (mut h, summary) = reopen(&path);
        assert!(summary.contains("cannot be used"), "{summary}");
        assert_eq!(std::fs::read(&refused).unwrap(), bad);
        assert!(!journal.exists());
        assert_eq!(h.doc(), saved_doc);
        wires(&mut h, 9, 1);
        drop(h);
        let _ = std::fs::remove_file(&journal);
    }
}

#[test]
fn a_read_only_open_never_touches_the_journal() {
    let d = TempDir::new("journal-readonly");
    let (mut h, path) = saved_project(&d, 46);
    wires(&mut h, 0, 1);
    crash(h);
    let before = std::fs::read(journal_of(&path)).unwrap();
    let mut s = Session::empty();
    let (_p, summary) = ProjectHandle::open_file_read_only(&mut s, &path, 5, ecad_engine::cables::views::Settings::none()).unwrap();
    assert!(!summary.contains("put back"), "{summary}");
    assert_eq!(std::fs::read(journal_of(&path)).unwrap(), before);
}

fn failures(h: &mut H) -> Vec<String> {
    h.p(|p| p.events.events().filter(|e| e.kind == ecad_engine::history::event_log::EventKind::JournalFailed).map(|e| e.message.clone()).collect())
}

#[test]
fn a_full_journal_keeps_what_it_holds_and_starts_again_after_a_write() {
    let d = TempDir::new("journal-full");
    let (mut h, path) = saved_project(&d, 47);
    h.cfg(|p| p.faults.journal_limit = Some(2));
    // A write of the file gives the journal thread its new start, and the cap with it.
    h.write().unwrap();
    // Written one at a time: the third is refused, and nothing more is written until the file is.
    for i in 0..4 {
        wires(&mut h, i, 1);
        h.cfg(|p| p.journal_flush());
    }
    let said = failures(&mut h);
    assert_eq!(said.len(), 1, "said once: {said:?}");
    assert!(said[0].contains("full"), "{said:?}");
    let full = std::fs::read(journal_of(&path)).unwrap();
    wires(&mut h, 4, 1);
    h.cfg(|p| p.journal_flush());
    assert_eq!(std::fs::read(journal_of(&path)).unwrap(), full, "never emptied by trying again");
    crash(h);

    let (mut h, summary) = reopen(&path);
    assert!(summary.contains("2 changes"), "the two written before it was full are back: {summary}");
    h.write().unwrap();
    wires(&mut h, 9, 1);
    crash(h);
    let (_, summary) = reopen(&path);
    assert!(summary.contains("Your last change was put back."), "{summary}");
}

#[test]
fn a_change_the_ledger_refuses_is_kept_aside_before_the_journal_is_cut() {
    let d = TempDir::new("journal-refused");
    let (mut h, path) = saved_project(&d, 49);
    let saved = h.p(|p| p.ledger.head());
    wires(&mut h, 0, 2);
    let (t1, t2) = h.p(|p| (p.ledger.transaction(saved + 1).cloned().unwrap(), p.ledger.transaction(saved + 2).cloned().unwrap()));
    crash(h);
    // The second change now adds what the first added: the ledger's check refuses it.
    let journal = journal_of(&path);
    let header = ecad_file::journal::read_header(&journal).unwrap();
    let names = ecad_file::Store::open(std::path::Path::new(&path), false)
        .unwrap()
        .reader()
        .unwrap()
        .names(ecad_file::schema::BranchId(header.branch))
        .unwrap();
    let bad = ecad_model::Transaction { ops: t1.ops.clone(), ..t2 };
    ecad_file::journal::Writer::create(&journal, &header, names).unwrap().append(&[t1, bad]).unwrap();
    let written = std::fs::read(&journal).unwrap();

    let (mut h, summary) = reopen(&path);
    assert!(summary.contains("Your last change was put back.") && summary.contains("could not be applied"), "{summary}");
    assert_eq!(h.p(|p| p.ledger.head()), saved + 1);
    let kept = with_suffix(&journal, ecad_file::journal::REFUSED);
    assert_eq!(std::fs::read(&kept).unwrap(), written, "the journal as found is kept aside");
    crash(h);
    let (_, summary) = reopen(&path);
    assert!(
        summary.contains("Your last change was put back.") && !summary.contains("could not be applied"),
        "the journal goes on after what was kept: {summary}"
    );
}

#[test]
fn work_with_no_file_is_given_to_one_session_and_what_is_none_is_seen_to() {
    use ecad_engine::project::journal::{NotGiven, untitled_journal, untitled_names};
    use ecad_file::journal::{RECOVERY_FOLDER, REFUSED, SUFFIX, untitled};
    let settings = TempDir::new("journal-given");
    assert_eq!(untitled_names(&settings.0), [], "no folder yet");
    let (mut h, ..) = small_project(63);
    h.cfg(|p| {
        p.storage.persistence = Persistence::File;
        p.display.view_settings = ecad_engine::cables::views::Settings::at(&settings.0);
    });
    wires(&mut h, 0, 1);
    let work = untitled(&settings.0, h.p(|p| p.id));
    h.cfg(|p| p.journal_flush());
    assert_eq!(untitled_journal(&work).unwrap_err(), NotGiven::InUse, "its own session has it");
    crash(h);
    let folder = settings.0.join(RECOVERY_FOLDER);
    let (damaged, empty) = (folder.join(format!("damaged{SUFFIX}")), folder.join(format!("empty{SUFFIX}")));
    std::fs::write(&damaged, b"not a journal\n").unwrap();
    std::fs::write(&empty, b"").unwrap();

    // By name: nothing is opened, so a damaged one counts, and nothing is locked or changed.
    let before: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().map(|e| e.file_name()).collect();
    let mut names: Vec<_> = untitled_names(&settings.0).into_iter().map(|(p, _)| p).collect();
    names.sort();
    let mut expected = vec![work.clone(), damaged.clone()];
    expected.sort();
    assert_eq!(names, expected);
    assert_eq!(std::fs::read_dir(&folder).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>(), before);

    let held = untitled_journal(&work).unwrap();
    assert_eq!(untitled_journal(&work).unwrap_err(), NotGiven::InUse, "one that is open is not given twice");
    drop(held);
    assert!(untitled_journal(&work).is_ok(), "let go of, it is there again");

    let NotGiven::NoWork(Some(said)) = untitled_journal(&damaged).unwrap_err() else { panic!("nothing said") };
    assert!(said.contains("cannot be used") && !damaged.exists() && with_suffix(&damaged, REFUSED).exists(), "{said}");
    assert_eq!(untitled_journal(&empty).unwrap_err(), NotGiven::NoWork(None));
    assert!(!empty.exists() && work.exists());
    assert_eq!(untitled_journal(&folder.join("gone.journal")).unwrap_err(), NotGiven::NoWork(None));
    assert!(!folder.join("gone.journal.lock").exists(), "no lock file for one that is not there");
}

#[test]
fn journals_of_projects_with_no_file_keep_no_lock_files() {
    let settings = TempDir::new("journal-untitled");
    for seed in [61, 62] {
        let (mut h, ..) = small_project(seed);
        h.cfg(|p| {
            p.storage.persistence = Persistence::File;
            p.display.view_settings = ecad_engine::cables::views::Settings::at(&settings.0);
        });
        wires(&mut h, 0, 1);
        crash(h);
    }
    let folder = settings.0.join(ecad_file::journal::RECOVERY_FOLDER);
    let names = |f: &Path| -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(f).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    };
    let paths = ecad_engine::project::journal::untitled_names(&settings.0);
    let found: Vec<_> = paths.iter().map(|(p, _)| ecad_engine::project::journal::untitled_journal(p).unwrap()).collect();
    assert_eq!(found.len(), 2);
    drop(found);
    let left = names(&folder);
    assert_eq!(left.len(), 2, "the journals stay for the next start: {left:?}");
    assert!(left.iter().all(|n| n.ends_with(ecad_file::journal::SUFFIX)), "and no lock files: {left:?}");
}

/// The file of an older release, with a journal its program left: the person reads once what came back and where the old file is.
#[test]
fn work_an_older_release_had_not_saved_is_put_back_and_said_once() {
    use ecad_file::dev::older as dev;
    use ecad_file::update::{Upgrade, Upgrades};
    const OLD: u64 = ecad_file::SCHEMA_VERSION - 1;
    for reading in [false, true] {
        let d = TempDir::new("journal-older");
        let (mut h, path) = saved_project(&d, 47);
        wires(&mut h, 0, 3);
        let live = h.doc();
        crash(h);
        let now = ecad_file::Store::open(Path::new(&path), false).unwrap();
        let old = dev::as_older(&now, OLD, |_, _| {}, "ecad 0.6.0").unwrap();
        drop(now);
        std::fs::write(&path, &old).unwrap();
        dev::know(&d.0, Upgrades { first: OLD, list: &[Upgrade { from: OLD, change: |_, _| Ok(()) }] });

        let mut s = Session::empty();
        let opened = if reading {
            ProjectHandle::open_file_read_only(&mut s, &path, 92, ecad_engine::cables::views::Settings::none())
        } else {
            ProjectHandle::open_file(&mut s, &path, 92)
        };
        let (project, summary) = opened.unwrap();
        let mut h = H { s, project, trail: Vec::new() };
        assert_eq!(h.doc(), live);
        seqs_are_consecutive(&mut h);
        assert!(!h.p(|p| p.storage.open_plain), "a person has to know it");
        assert_eq!(summary.matches("3 changes").count(), 1, "{summary}");
        assert!(summary.contains("ECADCraft 0.6.0") && !summary.contains("refused"), "{summary}");
        let copy = d.0.join("demo (as saved by ECADCraft 0.6.0).ecadproj");
        assert_eq!(copy.exists(), !reading, "{summary}");
        assert_eq!(std::fs::read(if reading { Path::new(&path) } else { &copy }).unwrap(), old);
        drop(h);
        assert_eq!(journal_of(&path).exists(), reading, "its changes are in the file, or it is left as it is");
    }
}
