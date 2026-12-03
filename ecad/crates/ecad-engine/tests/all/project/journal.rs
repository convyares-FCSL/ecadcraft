//! The recovery journal of a project file on disk: edits are journalled off the commit path, a
//! session that ends without saving is offered back on the next open, a damaged journal is refused
//! or cut and never panics, a commit right after Save is neither lost nor replayed twice, and a
//! clean save leaves no journal behind. The steps follow "Unsaved work after a crash" in
//! `docs/user/recovery.md`.

use std::path::{Path, PathBuf};

use crate::common::{H, pts, small_project};
use cadcraft_engine::Session;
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

/// A small project saved as `demo.ecad` in `d`: its handle and the file's path.
fn saved_project(d: &TempDir, seed: u64) -> (H, String) {
    let (mut h, ..) = small_project(seed);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = d.0.join("demo.ecad").display().to_string();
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

/// `recoverjournal` through the session: it replays many transactions at once, so it is not run
/// through `H::run`, which checks one transaction per command.
fn recover(h: &mut H) -> Result<Value, String> {
    h.s.execute("recoverjournal", &json!({})).map_err(|e| e.to_string())
}

fn seqs_are_consecutive(h: &mut H) {
    let log = h.p(|p| p.ledger.full_log().unwrap());
    for (i, t) in log.iter().enumerate() {
        assert_eq!(t.seq, i as u64 + 1, "each transaction once, in order");
    }
}

#[test]
fn an_edit_and_a_crash_are_offered_and_recovered_on_open() {
    let d = TempDir::new("journal-crash");
    let (mut h, path) = saved_project(&d, 41);
    let saved = h.p(|p| p.ledger.head());
    wires(&mut h, 0, 3);
    let live: Document = h.doc();
    let head = h.p(|p| p.ledger.head());
    crash(h);
    assert!(journal_of(&path).exists(), "the journal outlives the session");

    let (mut h, summary) = reopen(&path);
    assert!(summary.contains("unsaved work from a session that ended without saving: 3 changes"), "{summary}");
    assert_eq!(h.p(|p| p.ledger.head()), saved, "nothing is applied before the person chooses");
    assert_eq!(h.p(|p| p.recovery().map(ecad_engine::project::journal::Offer::count)), Some(3));
    // Nothing else can be changed until then.
    let e = h.run("wire", json!({"points": pts(&[(0.0, 90.0), (30.0, 90.0)])})).unwrap_err();
    assert!(e.contains("Recover or discard"), "{e}");

    let r = recover(&mut h).unwrap();
    assert_eq!(r["recovered"], 3);
    assert_eq!(r["refused"], 0);
    assert_eq!(h.doc(), live, "the same objects and IDs as before the crash");
    assert_eq!(h.p(|p| p.ledger.head()), head);
    assert!(h.p(|p| p.unsaved()), "recovered work stays unsaved until saved");
    assert!(h.p(|p| p.recovery().is_none()));
    seqs_are_consecutive(&mut h);
    h.check();

    // Editing goes on in the same journal: a second crash offers both.
    wires(&mut h, 3, 1);
    let live = h.doc();
    crash(h);
    let (mut h, summary) = reopen(&path);
    assert!(summary.contains("4 changes"), "{summary}");
    recover(&mut h).unwrap();
    assert_eq!(h.doc(), live);
    seqs_are_consecutive(&mut h);

    // Save keeps it in the file; the journal goes.
    h.run("qsave", Value::Null).unwrap();
    h.cfg(|p| p.journal_flush());
    assert!(!journal_of(&path).exists());
    crash(h);
    let (mut h, summary) = reopen(&path);
    assert!(!summary.contains("unsaved work"), "{summary}");
    assert_eq!(h.doc(), live);
}

#[test]
fn discarding_keeps_the_journal_aside_and_the_file_as_saved() {
    let d = TempDir::new("journal-discard");
    let (mut h, path) = saved_project(&d, 42);
    let saved_doc = h.doc();
    wires(&mut h, 0, 2);
    crash(h);
    let (mut h, _) = reopen(&path);
    let r = h.run("discardjournal", json!({})).unwrap();
    let kept = with_suffix(&journal_of(&path), ecad_file::journal::DISCARDED);
    assert_eq!(r["kept_as"], kept.display().to_string());
    assert!(kept.exists());
    assert!(!journal_of(&path).exists());
    assert_eq!(h.doc(), saved_doc);
    assert!(!h.p(|p| p.unsaved()));
    // Editing is allowed again, and a second discard has nothing to discard.
    wires(&mut h, 5, 1);
    assert!(h.run("discardjournal", json!({})).unwrap_err().contains("no unsaved work"));
    assert!(recover(&mut h).unwrap_err().contains("no unsaved work"));
}

#[test]
fn a_clean_save_leaves_no_journal_behind() {
    let d = TempDir::new("journal-clean");
    let (mut h, path) = saved_project(&d, 43);
    wires(&mut h, 0, 2);
    h.cfg(|p| p.journal_flush());
    assert!(journal_of(&path).exists(), "unsaved work is journalled");
    h.run("qsave", Value::Null).unwrap();
    h.cfg(|p| p.journal_flush());
    assert!(!journal_of(&path).exists(), "Save deletes the journal");
    crate::common::close_all(&mut h.s);
    assert!(!journal_of(&path).exists(), "and closing leaves none");
    let (_, summary) = reopen(&path);
    assert!(!summary.contains("unsaved work"), "{summary}");
}

#[test]
fn a_commit_right_after_save_is_neither_lost_nor_replayed_twice() {
    // Without waiting for the journal thread (the two edits are not written yet when Save
    // rebases it), and after waiting (they are written, then deleted).
    for wait in [false, true] {
        let d = TempDir::new("journal-race");
        let (mut h, path) = saved_project(&d, 44);
        wires(&mut h, 0, 2);
        if wait {
            h.cfg(|p| p.journal_flush());
        }
        h.run("qsave", Value::Null).unwrap();
        let saved = h.p(|p| p.ledger.head());
        // Lands before the journal thread has handled the new base.
        wires(&mut h, 2, 1);
        let live = h.doc();
        crash(h);

        let (mut h, summary) = reopen(&path);
        assert!(summary.contains("1 change"), "wait {wait}: {summary}");
        assert_eq!(h.p(|p| p.recovery().unwrap().found.txs.iter().map(|t| t.seq).collect::<Vec<_>>()), vec![saved + 1]);
        recover(&mut h).unwrap();
        assert_eq!(h.doc(), live, "wait {wait}");
        assert_eq!(h.p(|p| p.ledger.head()), saved + 1);
        seqs_are_consecutive(&mut h);
    }
}

#[test]
fn a_damaged_or_truncated_journal_is_refused_or_cut_never_a_panic() {
    let d = TempDir::new("journal-damage");
    let (mut h, path) = saved_project(&d, 45);
    let saved_doc = h.doc();
    wires(&mut h, 0, 4);
    crash(h);
    let journal = journal_of(&path);
    let good = std::fs::read(&journal).unwrap();
    let header_end = good.iter().position(|b| *b == b'\n').unwrap() + 1;

    // Truncated in its last frame: the first three are offered, as a crash mid-write leaves it.
    std::fs::write(&journal, &good[..good.len() - 10]).unwrap();
    let (mut h, summary) = reopen(&path);
    assert!(summary.contains("3 changes"), "{summary}");
    recover(&mut h).unwrap();
    h.check();
    drop(h);

    // A flipped byte in the second frame: the first is offered, with the reason.
    std::fs::write(&journal, &good).unwrap();
    let first_frame = 4 + u32::from_le_bytes(good[header_end..header_end + 4].try_into().unwrap()) as usize + 36;
    let mut flipped = good.clone();
    flipped[header_end + first_frame + 20] ^= 0x40;
    std::fs::write(&journal, &flipped).unwrap();
    let (h, summary) = reopen(&path);
    assert!(summary.contains("1 change") && summary.contains("damaged"), "{summary}");
    drop(h);

    // Not a journal at all, and another project's: refused, kept aside, the file opens as saved.
    for bad in [b"not a journal".to_vec(), good.iter().map(|b| if *b == b'0' { b'1' } else { *b }).collect()] {
        std::fs::write(&journal, &bad).unwrap();
        let (mut h, summary) = reopen(&path);
        assert!(summary.contains("cannot be used"), "{summary}");
        assert!(with_suffix(&journal, ecad_file::journal::REFUSED).exists());
        assert!(!journal.exists());
        assert!(h.p(|p| p.recovery().is_none()));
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
    assert!(!summary.contains("unsaved work"), "{summary}");
    assert_eq!(std::fs::read(journal_of(&path)).unwrap(), before);
}

fn failures(h: &mut H) -> Vec<String> {
    h.p(|p| p.events.events().filter(|e| e.kind == ecad_engine::history::event_log::EventKind::JournalFailed).map(|e| e.message.clone()).collect())
}

#[test]
fn a_full_journal_keeps_what_it_holds_and_writes_again_after_save() {
    let d = TempDir::new("journal-full");
    let (mut h, path) = saved_project(&d, 47);
    h.cfg(|p| p.faults.journal_limit = Some(2));
    // Save tells the journal thread its new start, and the cap with it.
    h.run("qsave", Value::Null).unwrap();
    // Written one at a time: the third is refused, and nothing more is written until Save.
    for i in 0..4 {
        wires(&mut h, i, 1);
        h.cfg(|p| p.journal_flush());
    }
    let said = failures(&mut h);
    assert_eq!(said.len(), 1, "said once: {said:?}");
    assert!(said[0].contains("full"), "{said:?}");
    let full = std::fs::read(journal_of(&path)).unwrap();
    // Retrying never empties it.
    wires(&mut h, 4, 1);
    h.cfg(|p| p.journal_flush());
    assert_eq!(std::fs::read(journal_of(&path)).unwrap(), full);
    crash(h);

    let (mut h, summary) = reopen(&path);
    assert!(summary.contains("2 changes"), "the two written before it was full are offered: {summary}");
    recover(&mut h).unwrap();
    // After a save the journal starts again.
    h.run("qsave", Value::Null).unwrap();
    wires(&mut h, 9, 1);
    h.cfg(|p| p.journal_flush());
    crash(h);
    let (_, summary) = reopen(&path);
    assert!(summary.contains("1 change"), "{summary}");
}

#[test]
fn while_an_offer_waits_nothing_rebinds_switches_or_undoes() {
    let d = TempDir::new("journal-wait");
    let (mut h, path) = saved_project(&d, 48);
    h.run("branch", json!({"name": "side", "switch": false})).unwrap();
    wires(&mut h, 0, 2);
    crash(h);
    let (mut h, _) = reopen(&path);
    let other = d.0.join("other.ecad").display().to_string();
    let refused =
        [("saveas", json!({"path": other})), ("switchbranch", json!({"branch": "side"})), ("branch", json!({"name": "more"})), ("u", Value::Null)];
    for (cmd, params) in &refused {
        let e = h.s.execute(cmd, params).map(|_| ()).unwrap_err().to_string();
        assert!(e.contains("Recover or discard"), "{cmd}: {e}");
    }
    assert!(!Path::new(&other).exists(), "Save As wrote nothing");
    assert_eq!(h.p(|p| p.path.clone()), Some(path.clone()), "still bound to the file the journal continues");
    assert!(h.p(|p| p.recovery().is_some()), "the offer still waits");
    recover(&mut h).unwrap();
    h.run("saveas", json!({"path": other})).unwrap();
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
    let bad = ecad_model::Transaction { ops: t1.ops.clone(), ..t2 };
    ecad_file::journal::Writer::create(&journal, &header).unwrap().append(&[t1, bad]).unwrap();
    let written = std::fs::read(&journal).unwrap();

    let (mut h, summary) = reopen(&path);
    assert!(summary.contains("2 changes"), "{summary}");
    let r = recover(&mut h).unwrap();
    assert_eq!((r["recovered"].as_u64(), r["refused"].as_u64()), (Some(1), Some(1)), "{r}");
    let kept = with_suffix(&journal, ecad_file::journal::REFUSED);
    assert_eq!(std::fs::read(&kept).unwrap(), written, "the journal as offered is kept aside");
    crash(h);
    let (_, summary) = reopen(&path);
    assert!(summary.contains("1 change"), "the journal goes on after what was kept: {summary}");
}

#[test]
fn untitled_journals_left_unanswered_keep_no_lock_files() {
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
    let (found, said) = ecad_engine::project::journal::untitled_journals(&settings.0);
    assert_eq!(found.len(), 2, "{said:?}");
    drop(found);
    let left = names(&folder);
    assert_eq!(left.len(), 2, "the journals stay for the next start: {left:?}");
    assert!(left.iter().all(|n| n.ends_with(ecad_file::journal::SUFFIX)), "and no lock files: {left:?}");
}
