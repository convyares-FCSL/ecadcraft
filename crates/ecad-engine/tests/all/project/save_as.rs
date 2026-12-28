//! Save As beside the drawing: work goes on while the new file is made, belongs to the new file, and is lost by nothing
//! that happens meanwhile. The rules are in `docs/design/saving.md`, "Save As", and for a person in `docs/user/projects.md`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::saving::{Kept, WRITE_ENDS, beside, open};
use crate::common::close_all;
use ecad_engine::ProjectFileError;
use ecad_engine::project::autosave::Saving;
use ecad_store::dev::drive::{Drive, Held};
use serde_json::json;

/// A project in `demo.ecadproj` with one change the file does not have, in a folder whose new files a test can hold back.
fn ready(tag: &str, seed: u64) -> (Drive, Kept, String) {
    let mut k = Kept::new(tag, seed);
    k.wire(0);
    let two = k.dir.join("two.ecadproj").display().to_string();
    (Drive::at(&k.dir), k, two)
}

/// Frames until the Save As has ended, and how.
fn ended(k: &mut Kept) -> Result<(), ProjectFileError> {
    let start = Instant::now();
    loop {
        k.frame(Duration::ZERO);
        if let Some(r) = k.h.project.take_save_as(&mut k.h.s) {
            return r;
        }
        assert!(start.elapsed() < WRITE_ENDS, "the copy never ended");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn start(k: &mut Kept, path: &str) {
    k.h.project.start_save_as(&mut k.h.s, path).unwrap();
}

fn file_of(k: &mut Kept) -> String {
    k.h.p(|p| p.path.clone()).unwrap()
}

/// The names in the project's folder, without the settings folder.
fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.retain(|n| n != "settings");
    v.sort();
    v
}

/// The folder and its settings as a computer that stopped now leaves them, in a folder of their own.
fn as_it_is_now(k: &Kept, name: &str) -> PathBuf {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let to = to.join(e.file_name());
            if e.path().is_dir() {
                copy(&e.path(), &to);
            } else if e.path().extension().is_some_and(|x| x == "lock") {
                // Windows lets nobody read a file another handle has locked. After a stop it is there with its holder's name.
                std::fs::write(to, "a session that stopped").unwrap();
            } else {
                std::fs::copy(e.path(), to).unwrap();
            }
        }
    }
    let to = beside_it(k, name);
    copy(&k.dir, &to);
    to
}

/// A folder beside the project's own, not made yet.
fn beside_it(k: &Kept, name: &str) -> PathBuf {
    let to = k.dir.with_file_name(format!("{}-{name}", k.dir.file_name().unwrap().to_string_lossy()));
    let _ = std::fs::remove_dir_all(&to);
    to
}

fn opened(dir: &Path, name: &str) -> (ecad_model::Document, String) {
    let (mut h, summary) = open(dir, &dir.join(name).display().to_string());
    (h.doc(), summary)
}

#[test]
fn work_goes_on_while_the_file_is_copied_and_belongs_to_the_new_file() {
    let (drive, mut k, two) = ready("save-as-beside", 501);
    let one = k.path.clone();
    let before = std::fs::read(&one).unwrap();
    let hold = drive.hold(Held::NewFiles);
    start(&mut k, &two);
    for i in 1..4 {
        k.wire(i);
        k.frame(ecad_engine::project::autosave::AT_MOST);
        assert_eq!(k.saving(), Saving::Copying(two.clone()));
        k.h.project.keep_changes(&mut k.h.s).unwrap();
        assert!(!Path::new(&two).exists(), "no other program sees half a file");
    }
    k.h.run("undo", json!({})).unwrap();
    k.wire(5);
    let live = k.h.doc();
    assert_eq!(file_of(&mut k), one);
    drop(hold);
    ended(&mut k).unwrap();
    assert_eq!(file_of(&mut k), two);
    k.path = two.clone();
    assert_eq!(k.h.doc(), live);
    assert_eq!(k.idle(), Saving::Saved);
    assert_eq!(k.in_the_file(), live);
    k.h.cfg(|p| p.journal_flush());
    assert_eq!(std::fs::read(&one).unwrap(), before, "the old file is as it was");
    assert_eq!(names(&k.dir), ["copy.ecadproj", "demo.ecadproj", "two.ecadproj", "two.ecadproj.lock"]);
    let dir = k.dir.clone();
    drop(k);
    assert_ne!(opened(&dir, "demo.ecadproj").0, live);
    let (mut h, _) = open(&dir, &two);
    h.run("undo", json!({})).unwrap();
    assert_ne!(h.doc(), live, "undo goes on across the copy");
}

/// The new file waits for the disk once, when it is whole: none of the storage engine's own flushes is waited for.
#[test]
fn the_storage_engine_waits_for_no_flush_while_it_makes_the_new_file() {
    let (drive, mut k, two) = ready("save-as-flushes", 502);
    let hold = drive.hold(Held::DatabaseFlushes);
    start(&mut k, &two);
    ended(&mut k).unwrap();
    assert_eq!(k.saving(), Saving::Saved);
    drop(hold);
}

#[test]
fn a_computer_that_stops_during_the_copy_loses_nothing() {
    let (drive, mut k, two) = ready("save-as-crash", 503);
    let hold = drive.hold(Held::NewFiles);
    start(&mut k, &two);
    k.wire(1);
    k.h.project.keep_changes(&mut k.h.s).unwrap();
    let live = k.h.doc();
    // Before the new file has its name: the old one has it all.
    let stopped = as_it_is_now(&k, "before");
    let (doc, summary) = opened(&stopped, "demo.ecadproj");
    assert_eq!(doc, live, "{summary}");
    // After it has, and before the window knows.
    drop(hold);
    let start = Instant::now();
    while !Path::new(&two).exists() {
        assert!(start.elapsed() < WRITE_ENDS);
        std::thread::sleep(Duration::from_millis(5));
    }
    let stopped = as_it_is_now(&k, "after");
    let (doc, summary) = opened(&stopped, "two.ecadproj");
    assert_eq!(doc, live, "{summary}");
    ended(&mut k).unwrap();
}

#[test]
fn a_copy_that_fails_leaves_the_project_in_its_file_with_every_change() {
    for (i, what) in ["full", "folder gone", "drive gone", "no right"].into_iter().enumerate() {
        // Windows does not let a folder go while a file in it is open.
        if cfg!(windows) && what == "folder gone" {
            continue;
        }
        let (drive, mut k, _) = ready("save-as-fails", 510 + i as u64);
        let there = if what == "drive gone" { beside_it(&k, "drive") } else { k.dir.join("there") };
        std::fs::create_dir_all(&there).unwrap();
        // The new file's own drive, where it is not the project's.
        let other = (what == "drive gone").then(|| Drive::at(&there));
        let two = match what {
            "no right" => k.dir.join("not made").join("two.ecadproj"),
            _ => there.join("two.ecadproj"),
        };
        let hold = other.as_ref().unwrap_or(&drive).hold(Held::NewFiles);
        start(&mut k, &two.display().to_string());
        k.wire(1);
        match what {
            "full" => drive.is_full(true),
            "drive gone" => other.as_ref().unwrap().go(),
            "folder gone" => std::fs::rename(&there, k.dir.join("elsewhere")).unwrap(),
            _ => {}
        }
        drop(hold);
        let e = ended(&mut k).unwrap_err().to_string();
        assert!(e.contains("could not be written"), "{what}: {e}");
        drive.is_full(false);
        assert_eq!(k.saving(), Saving::Writing, "{what}");
        let live = k.h.doc();
        k.h.cfg(|p| p.journal_flush());
        assert!(beside(&k.path).exists(), "{what}: the journal is beside the file again");
        assert_eq!(k.idle(), Saving::Saved, "{what}");
        assert_eq!(k.in_the_file(), live, "{what}");
        assert_eq!(file_of(&mut k), k.path);
        // On a drive that is gone nothing can be cleared away.
        assert!(what == "drive gone" || !there.exists() || names(&there).is_empty(), "{what}: {:?}", names(&there));
        assert!(!two.exists(), "{what}: half a file has the name asked for");
    }
}

#[test]
fn a_close_and_what_needs_the_file_let_the_copy_end_first() {
    let (drive, mut k, two) = ready("save-as-close", 520);
    let hold = drive.hold(Held::NewFiles);
    start(&mut k, &two);
    k.wire(1);
    let live = k.h.doc();
    k.h.project.start_rest(&mut k.h.s);
    assert!(k.h.project.still_writing(&mut k.h.s, Duration::from_millis(30)));
    assert_eq!(file_of(&mut k), k.path);
    drop(hold);
    while k.h.project.still_writing(&mut k.h.s, Duration::from_millis(30)) {}
    assert_eq!(file_of(&mut k), two);
    close_all(&mut k.h.s);
    let dir = k.dir.clone();
    drop(k);
    let (doc, summary) = opened(&dir, "two.ecadproj");
    assert_eq!(doc, live);
    assert!(!summary.contains("put back"), "{summary}");

    // A branch and a further Save As each start from the new file.
    let (_, mut k, two) = ready("save-as-branch", 521);
    start(&mut k, &two);
    k.wire(1);
    k.h.run("branch", json!({"name": "Option B"})).unwrap();
    assert_eq!(file_of(&mut k), two);
    let three = k.dir.join("three.ecadproj").display().to_string();
    let four = k.dir.join("four.ecadproj").display().to_string();
    start(&mut k, &three);
    k.wire(2);
    k.h.run("saveas", json!({"path": four})).unwrap();
    assert!(Path::new(&three).exists());
    assert_eq!(file_of(&mut k), four);
    k.path = four;
    assert_eq!(k.idle(), Saving::Saved);
    assert_eq!(k.in_the_file(), k.h.doc());
}

#[test]
fn what_is_drawn_while_a_file_without_its_history_is_made_is_in_it() {
    let mut k = Kept::new("save-as-away", 530);
    let share = k.dir.join("share");
    std::fs::create_dir_all(&share).unwrap();
    let away = Drive::at(&share);
    let path = share.join("demo.ecadproj").display().to_string();
    k.h.run("saveas", json!({"path": path})).unwrap();
    k.wire(0);
    away.go();
    let here = k.dir.join("here");
    std::fs::create_dir_all(&here).unwrap();
    let drive = Drive::at(&here);
    let hold = drive.hold(Held::NewFiles);
    let two = here.join("two.ecadproj").display().to_string();
    start(&mut k, &two);
    k.wire(1);
    let live = k.h.doc();
    drop(hold);
    ended(&mut k).unwrap();
    assert_eq!(k.h.doc(), live);
    k.path = two;
    assert_eq!(k.idle(), Saving::Saved);
    assert_eq!(k.in_the_file(), live);
}
