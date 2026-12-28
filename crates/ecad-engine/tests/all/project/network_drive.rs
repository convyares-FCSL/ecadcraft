//! Saving on a network drive: one that cannot flush its folders, one that goes and comes back with every handle and
//! lock on it dead, and somebody else who takes the file meanwhile. The measure is that every change is in at least
//! one place ECAD tells the person about. The rules are in `docs/design/saving.md`, "A network drive".

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::saving::{Kept, beside, open, write_ended};
use crate::common::{H, close_all};
use ecad_canvas::Session;
use ecad_engine::history::event_log::EventKind;
use ecad_engine::project::autosave::{IDLE_AFTER, RETRY_AFTER, Saving};
use ecad_engine::{Keeping, ProjectHandle};
use ecad_store::dev::drive::{Drive, Held};
use serde_json::json;

/// A project in a file on a drive, everything written, and its settings folder on the computer itself.
fn on_a_drive(tag: &str, seed: u64) -> (Drive, Kept) {
    let mut k = Kept::new(tag, seed);
    let share = k.dir.join("share");
    std::fs::create_dir_all(&share).unwrap();
    let drive = Drive::at(&share);
    k.path = share.join("demo.ecadproj").display().to_string();
    let path = k.path.clone();
    k.h.run("saveas", json!({"path": path})).unwrap();
    k.wire(0);
    assert_eq!(k.idle(), Saving::Saved);
    k.h.cfg(|p| p.journal_flush());
    (drive, k)
}

/// The next try, and frames until nothing of it is under way. Whether it came to `done`.
fn tried(k: &mut Kept, done: impl Fn(&Saving) -> bool) -> bool {
    // A Save As that failed set the next try by the computer's clock, which this one may be behind by now.
    k.now = k.now.max(Instant::now());
    k.frame(RETRY_AFTER);
    done(&write_ended(&mut k.h, k.now))
}

fn why(k: &mut Kept) -> String {
    match k.saving() {
        Saving::NotWritten(why) => why,
        other => panic!("{other:?}"),
    }
}

/// The same file opened on another computer: its settings folder is its own.
fn elsewhere(k: &Kept) -> Kept {
    let dir = k.dir.join("other computer");
    let (h, _) = open(&dir, &k.path);
    Kept { h, dir, path: k.path.clone(), now: Instant::now() }
}

fn recovery(k: &Kept) -> Vec<PathBuf> {
    let folder = k.dir.join("settings").join(ecad_file::journal::RECOVERY_FOLDER);
    std::fs::read_dir(folder).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default()
}

#[test]
fn where_folders_cannot_be_flushed_a_new_file_is_saved_and_the_work_is_in_the_file_being_edited() {
    let (drive, mut k) = on_a_drive("drive-flush", 401);
    drive.has_no_folder_flush();
    k.wire(1);
    let one = k.path.clone();
    let left_in_one = k.h.doc();
    let two = PathBuf::from(&one).with_file_name("two.ecadproj").display().to_string();
    k.h.run("saveas", json!({"path": two})).unwrap();
    assert_eq!(k.saving(), Saving::Saved);
    k.wire(2);
    let live = k.h.doc();
    k.h.cfg(|p| p.journal_flush());
    assert!(beside(&two).exists() && !beside(&one).exists(), "the journal is the new file's");
    let dir = k.dir.clone();
    let (mut h, _) = k.crash_and_open(&two);
    assert_eq!(h.doc(), live);
    let (mut h, summary) = open(&dir, &one);
    assert!(!summary.contains("put back"), "{summary}");
    assert_ne!(h.doc(), live);
    assert_ne!(h.doc(), left_in_one, "what was not in the old file yet went to the new one");
}

/// The old file is let go of on a thread of its own, which can take long on a drive. Its journal still goes, and is not
/// taken for another session's.
#[test]
fn the_old_files_journal_goes_while_the_old_file_is_still_being_let_go_of() {
    let (drive, mut k) = on_a_drive("drive-let-go", 416);
    let one = k.path.clone();
    let two = PathBuf::from(&one).with_file_name("two.ecadproj");
    // The journal is still being written while the new file is made, so it turns to the new one only once the old file's
    // lock is on its way out.
    let (writes, lock) = (drive.hold(Held::JournalWrites), drive.hold(Held::LocksLetGo));
    let made = two.clone();
    let later = std::thread::spawn(move || {
        while !made.exists() {
            std::thread::sleep(Duration::from_millis(1));
        }
        for hold in [writes, lock] {
            std::thread::sleep(Duration::from_millis(500));
            drop(hold);
        }
    });
    k.wire(1);
    let said = k.h.run("saveas", json!({"path": two.display().to_string()})).unwrap();
    later.join().unwrap();
    assert!(!said.to_string().contains("was left there"), "{said}");
    assert!(!beside(&one).exists(), "the old file's journal is gone");
}

#[test]
fn after_a_save_as_that_cannot_be_confirmed_the_new_file_still_has_the_newest_work() {
    let (drive, mut k) = on_a_drive("drive-unconfirmed", 402);
    let one = k.path.clone();
    let name = |n: &str| PathBuf::from(&one).with_file_name(n).display().to_string();
    k.wire(1);
    let before = k.h.doc();
    drive.folder_flush_fails(true);
    for (i, n) in ["two.ecadproj", "three.ecadproj"].iter().enumerate() {
        let e = k.h.run("saveas", json!({"path": name(n)})).unwrap_err().to_string();
        assert!(e.contains("could not confirm"), "{e}");
        assert!(why(&mut k).contains("could not confirm"));
        k.wire(2 + i);
    }
    k.h.cfg(|p| p.journal_flush());
    let live = k.h.doc();
    // As another computer finds them now: the newest work is with the newest file, and the first has only its own.
    let look = |path: &str| {
        let mut s = Session::empty();
        let (project, _) = ProjectHandle::open_file_read_only(&mut s, path, 7, ecad_engine::cables::views::Settings::none()).unwrap();
        H { s, project, trail: Vec::new() }.doc()
    };
    assert_eq!(look(&name("three.ecadproj")), live);
    assert_eq!(look(&one), before);
    // Confirmed at last: the old files' journals are not needed any more.
    drive.folder_flush_fails(false);
    assert!(tried(&mut k, |s| *s == Saving::Saved), "{:?}", k.saving());
    k.h.cfg(|p| p.journal_flush());
    assert_eq!(look(&name("three.ecadproj")), live);
    for n in [one.clone(), name("two.ecadproj"), name("three.ecadproj")] {
        assert!(!beside(&n).exists(), "{n}");
    }
}

#[test]
fn a_drive_that_comes_back_is_written_again_after_any_number_of_tries() {
    for tries in [0, 1, 3] {
        for pending in [false, true] {
            let (drive, mut k) = on_a_drive("drive-back", 403);
            if pending {
                // In the journal beside the file when the drive goes, so that one and the one in recovery/ are both there.
                k.wire(1);
                k.h.cfg(|p| p.journal_flush());
            }
            drive.go();
            k.wire(2);
            assert!(matches!(k.idle(), Saving::NotWritten(_)));
            k.h.cfg(|p| p.journal_flush());
            assert!(!k.h.s.doc_unsaved(0), "the journal has it, so closing asks nothing");
            assert_eq!(recovery(&k).iter().filter(|p| p.extension().is_some_and(|e| e == "journal")).count(), 1);
            for i in 0..tries {
                k.wire(3 + i);
                assert!(!tried(&mut k, |s| *s == Saving::Saved));
            }
            drive.back();
            assert!(tried(&mut k, |s| *s == Saving::Saved), "tries {tries}: {:?}", k.saving());
            assert_eq!(k.in_the_file(), k.h.doc());
            k.h.cfg(|p| p.journal_flush());
            assert!(!beside(&k.path).exists() && recovery(&k).is_empty(), "{:?}", recovery(&k));
            // The lock is this session's again, and undo reaches over the break.
            let mut other = elsewhere(&k);
            assert_eq!(other.saving(), Saving::ReadOnly);
            drop(other);
            k.h.run("u", json!(null)).unwrap();
            assert_eq!(k.idle(), Saving::Saved);
            k.h.check();
            let live = k.h.doc();
            close_all(&mut k.h.s);
            let (mut h, summary) = open(&k.dir, &k.path);
            assert!(!summary.contains('\n'), "{summary}");
            assert_eq!(h.doc(), live);
        }
    }
}

#[test]
fn closing_as_the_drive_is_back_writes_the_file() {
    let (drive, mut k) = on_a_drive("drive-close", 404);
    drive.go();
    drive.back();
    k.wire(1);
    let live = k.h.doc();
    close_all(&mut k.h.s);
    let (mut h, summary) = open(&k.dir, &k.path);
    assert!(!summary.contains('\n'), "{summary}");
    assert_eq!(h.doc(), live);
}

#[test]
fn a_file_somebody_else_changed_meanwhile_is_left_alone_and_save_as_keeps_the_work() {
    // They write the file; or they take the journal beside it, draw, and are gone before they write.
    for they_write in [true, false] {
        let (drive, mut k) = on_a_drive("drive-taken", 405);
        k.wire(1);
        k.h.cfg(|p| p.journal_flush());
        drive.go();
        k.wire(2);
        k.idle();
        drive.back();
        let mut other = elsewhere(&k);
        assert_ne!(other.saving(), Saving::ReadOnly, "the server let go of the lock");
        other.wire(9);
        other.h.cfg(|p| p.journal_flush());
        let theirs = other.h.doc();
        if they_write {
            close_all(&mut other.h.s);
        }
        drop(other);
        let disk = |k: &Kept| (std::fs::read(&k.path).unwrap(), std::fs::read(beside(&k.path)).ok());
        let before = disk(&k);
        assert!(tried(&mut k, |s| matches!(s, Saving::NotWritten(w) if w.contains("changed by somebody else"))), "{:?}", k.saving());
        k.wire(3);
        assert!(!tried(&mut k, |s| *s == Saving::Saved));
        k.h.run("branch", json!({"name": "Side"})).unwrap_err();
        k.h.cfg(|p| p.journal_flush());
        assert!(disk(&k) == before, "nothing of theirs is touched");
        assert!(k.h.s.doc_unsaved(0), "the journal will not fit their file, so closing asks");
        assert_eq!(recovery(&k).iter().filter(|p| p.extension().is_some_and(|e| e == "journal")).count(), 1);

        let live = k.h.doc();
        let log = k.h.p(|p| p.ledger.full_log().unwrap());
        let copy = k.dir.join("copy of mine.ecadproj").display().to_string();
        k.h.run("saveas", json!({"path": copy})).unwrap();
        assert_eq!(k.idle(), Saving::Saved);
        assert!(disk(&k) == before, "nor by Save As");
        let dir = k.dir.clone();
        close_all(&mut k.h.s);
        let (mut h, summary) = open(&dir, &copy);
        assert!(!summary.contains('\n'), "{summary}");
        assert_eq!(h.doc(), live);
        assert_eq!(h.p(|p| p.ledger.full_log().unwrap()), log, "with its history");
        let (mut h, _) = open(&dir.join("other computer"), &k.path);
        assert_eq!(h.doc(), theirs, "and they have theirs");
    }
}

#[test]
fn a_file_somebody_else_only_looked_at_is_written_once_they_close_it() {
    let (drive, mut k) = on_a_drive("drive-held", 406);
    // Nothing was going on, so this session does not notice the drive going and coming back.
    drive.go();
    drive.back();
    let mut other = elsewhere(&k);
    assert_ne!(other.saving(), Saving::ReadOnly);
    let before = std::fs::read(&k.path).unwrap();
    k.wire(1);
    k.idle();
    assert!(tried(&mut k, |s| matches!(s, Saving::NotWritten(w) if w.contains("another session"))), "{:?}", k.saving());
    k.h.cfg(|p| p.journal_flush());
    assert_eq!(std::fs::read(&k.path).unwrap(), before);
    assert!(!beside(&k.path).exists(), "the journal beside the file is theirs to make");
    assert!(ecad_store::disk::lock_path(k.path.as_ref()).exists(), "and so is the lock");
    close_all(&mut other.h.s);
    drop(other);
    assert!(tried(&mut k, |s| *s == Saving::Saved), "{:?}", k.saving());
    assert_eq!(k.in_the_file(), k.h.doc());
}

#[test]
fn save_as_while_the_drive_is_away_keeps_the_drawing_and_says_the_history_stayed_behind() {
    let (drive, mut k) = on_a_drive("drive-away-copy", 407);
    drive.go();
    k.wire(1);
    k.idle();
    let live = k.h.doc();
    let copy = k.dir.join("copy.ecadproj").display().to_string();
    k.h.run("saveas", json!({"path": copy})).unwrap();
    assert!(k.h.s.log.iter().any(|l| l.contains("without its earlier history")));
    k.wire(2);
    let both = k.h.doc();
    assert_ne!(both, live);
    let (mut h, _) = k.crash_and_open(&copy);
    assert_eq!(h.doc(), both);
}

#[test]
fn a_project_opened_read_only_says_how_many_changes_its_file_lacks_and_shows_them() {
    let (drive, mut k) = on_a_drive("drive-reading", 408);
    let journals = |k: &Kept| (std::fs::read(beside(&k.path)).ok(), recovery(k).iter().map(|p| std::fs::read(p).unwrap()).collect::<Vec<_>>());
    let look = |k: &Kept, reading: bool| {
        let mut s = Session::empty();
        let settings = ecad_engine::cables::views::Settings::at(k.dir.join("settings"));
        let (project, summary) = if reading {
            ProjectHandle::open_file_read_only(&mut s, &k.path, 7, settings).unwrap()
        } else {
            ProjectHandle::open_file_in(&mut s, &k.path, 7, settings).unwrap()
        };
        (H { s, project, trail: Vec::new() }.doc(), summary)
    };
    // Beside the file.
    k.wire(1);
    k.wire(2);
    k.h.cfg(|p| p.journal_flush());
    let before = journals(&k);
    assert!(before.0.is_some());
    for reading in [true, false] {
        let (doc, summary) = look(&k, reading);
        assert!(summary.contains("2 changes are not in the file yet"), "{summary}");
        assert_eq!(doc, k.h.doc());
        assert!(journals(&k) == before);
    }
    // In recovery/, with the session that made them gone.
    drive.go();
    k.wire(3);
    k.idle();
    k.h.cfg(|p| p.journal_flush());
    let live = k.h.doc();
    let Kept { h, dir, path, now } = k;
    drop(h);
    drive.back();
    let k = Kept { h: open(&dir.join("other computer"), &dir.join("demo.ecadproj").display().to_string()).0, dir, path, now };
    let before = journals(&k);
    assert_eq!(before.1.len(), 1);
    let (doc, summary) = look(&k, true);
    assert!(summary.contains("3 changes are not in the file yet"), "{summary}");
    assert_eq!(doc, live);
    assert!(journals(&k) == before);
}

#[test]
fn a_drive_that_goes_is_said_within_seconds_while_drawing_goes_on_and_never_called_a_replaced_file() {
    for unmapped in [false, true] {
        let (drive, mut k) = on_a_drive("drive-said", 411);
        k.wire(1);
        k.frame(Duration::ZERO);
        k.h.cfg(|p| p.journal_flush());
        drive.go();
        if unmapped {
            drive.unmapped();
        }
        // Drawn without a pause long enough for a write.
        let pause = IDLE_AFTER / 4;
        let mut spent = Duration::ZERO;
        let mut i = 2;
        while !matches!(k.saving(), Saving::NotWritten(_)) {
            assert!(spent <= RETRY_AFTER, "said within a few seconds");
            k.wire(i);
            k.h.cfg(|p| p.journal_flush());
            k.frame(pause);
            std::thread::sleep(Duration::from_millis(20));
            k.frame(Duration::ZERO);
            spent += pause;
            i += 1;
        }
        let said = why(&mut k);
        assert!(said.contains("connection") || said.contains("its drive is away"), "{said}");
        // The same words from the first try on.
        for _ in 0..2 {
            assert!(tried(&mut k, |s| matches!(s, Saving::NotWritten(_))));
            let said = why(&mut k);
            assert!(said.contains("its drive is away") && !said.contains("replaced") && !said.contains("Save As"), "{said}");
        }
        let failed = k.h.p(|p| p.events.events().filter(|e| e.kind == EventKind::SaveFailed).count());
        assert_eq!(failed, 1, "said once");
        drive.back();
        assert!(tried(&mut k, |s| *s == Saving::Saved), "{:?}", k.saving());
        assert_eq!(k.in_the_file(), k.h.doc());
    }
}

#[test]
fn an_agents_change_is_on_the_disk_before_the_answer_and_waits_for_no_write_of_the_file() {
    let (drive, mut k) = on_a_drive("drive-busy", 412);
    k.wire(1);
    k.frame(Duration::ZERO);
    let file = k.h.p(|p| p.storage.file.journal_head()).unwrap();
    let busy = drive.hold(Held::DatabaseFlushes);
    k.frame(IDLE_AFTER);
    let written = k.h.p(|p| p.ledger.persisted());
    // The write of the first change is under way, and stays so.
    for i in 2..5 {
        k.wire(i);
        k.h.project.keep_changes(&mut k.h.s).unwrap();
        assert_eq!(k.h.p(|p| (p.keeping(), p.ledger.persisted())), (Keeping::Kept, written));
        k.frame(IDLE_AFTER);
        // The journal has all that the file has not. The file itself is locked while it is written.
        let journal = ecad_file::journal::read(&beside(&k.path), &file).unwrap().expect("a journal");
        let missing: Vec<_> =
            k.h.p(|p| p.ledger.log().iter().filter(|t| t.seq > file.seq).map(|t| ecad_file::record::recorded(t).unwrap()).collect());
        assert_eq!(journal.txs, missing);
    }
    drop(busy);
    // What came meanwhile goes in the next write.
    assert_eq!(k.idle(), Saving::Saved);
    assert_eq!(k.in_the_file(), k.h.doc());
}

#[test]
fn a_frame_never_waits_for_the_journal_and_knows_what_it_has() {
    for (i, what) in [Held::JournalFlushes, Held::JournalWrites].into_iter().enumerate() {
        let (drive, mut k) = on_a_drive(&format!("drive-journal-{i}"), 413);
        let busy = drive.hold(what);
        for i in 1..5 {
            k.wire(i);
            k.frame(Duration::ZERO);
            assert_eq!(k.h.p(|p| p.keeping()), Keeping::Coming, "{what:?}");
        }
        drop(busy);
        let live = k.h.doc();
        k.h.project.keep_changes(&mut k.h.s).unwrap();
        assert_eq!(k.h.p(|p| p.keeping()), Keeping::Kept);
        let path = k.path.clone();
        let (mut h, _) = k.crash_and_open(&path);
        assert_eq!(h.doc(), live, "{what:?}");
    }
}

/// What was written and never flushed is written again, wherever the journal goes then.
#[test]
fn a_flush_that_fails_loses_none_of_the_changes_it_was_for() {
    let (drive, mut k) = on_a_drive("drive-flush-fails", 415);
    let busy = drive.hold(Held::JournalFlushes);
    for i in 1..5 {
        k.wire(i);
        k.frame(Duration::ZERO);
    }
    drive.go();
    drop(busy);
    k.h.project.keep_changes(&mut k.h.s).unwrap();
    let live = k.h.doc();
    drive.back();
    let path = k.path.clone();
    let (mut h, summary) = k.crash_and_open(&path);
    assert_eq!(h.doc(), live, "{summary}");
}

#[test]
fn a_change_that_nothing_can_take_is_said_to_the_agent() {
    let (drive, mut k) = on_a_drive("drive-nothing", 414);
    // The settings folder is on it too.
    let all = Drive::at(&k.dir.join("settings"));
    drive.go();
    all.go();
    k.wire(1);
    let e = k.h.project.keep_changes(&mut k.h.s).unwrap_err().to_string();
    assert!(e.contains("cannot be reached"), "{e}");
    assert!(matches!(k.h.p(|p| p.keeping()), Keeping::Nowhere(_)));
    all.back();
    drive.back();
    k.h.project.keep_changes(&mut k.h.s).unwrap();
}
