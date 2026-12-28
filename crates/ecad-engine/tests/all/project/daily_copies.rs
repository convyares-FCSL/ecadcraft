//! ECAD keeps a copy of a project's file for each of the last days it was opened, in a folder of its own.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::saving::write_ended;
use crate::common::{H, pts, small_project, tmp_dir};
use ecad_canvas::Session;
use ecad_engine::background::{At, Jobs};
use ecad_engine::copies::{Daily, copies_of, open_as_new};
use ecad_engine::project::autosave::{CHECK_AGAIN, CHECK_HOLDS, IDLE_AFTER, Saving};
use ecad_engine::{Persistence, ProjectHandle};
use serde_json::json;

const LONG: Duration = Duration::from_secs(60);

/// A project's file in a folder of the person's, closed, and the folder for ECAD's copies.
fn project(tag: &str, seed: u64) -> (String, PathBuf) {
    let dir = tmp_dir(tag);
    std::fs::create_dir_all(dir.join("mine")).unwrap();
    let path = dir.join("mine").join("Panel A.ecadproj").display().to_string();
    let (mut h, ..) = small_project(seed);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": path})).unwrap();
    drop(h);
    (path, dir.join("copies"))
}

fn open(path: &str) -> H {
    ecad_engine::install();
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, path, 91).unwrap();
    H { s, project, trail: Vec::new() }
}

fn want(h: &mut H, all: &Path, day: &str) {
    h.project.want_daily_copy(&mut h.s, Daily { folder: all.into(), keep: 7, day: day.into() }).unwrap();
}

/// Open the project on `day`, let the day's copy be made, and close it.
fn opened_on(path: &str, all: &Path, day: &str) {
    let mut h = open(path);
    want(&mut h, all, day);
    h.project.settle_daily_copy(&mut h.s, LONG).unwrap();
}

fn days(all: &Path, path: &str) -> Vec<String> {
    copies_of(all, path.as_ref()).into_iter().map(|c| c.day).collect()
}

fn names(dir: &Path) -> Vec<String> {
    let mut n: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    n.sort();
    n
}

#[test]
fn seven_days_are_kept_and_the_eighth_takes_the_place_of_the_oldest() {
    let (path, all) = project("daily-seven", 401);
    let before = std::fs::read(&path).unwrap();
    for d in 1..=7 {
        opened_on(&path, &all, &format!("2030-03-0{d}"));
    }
    assert_eq!(days(&all, &path).len(), 7);
    // The same day again makes no other copy.
    opened_on(&path, &all, "2030-03-07");
    assert_eq!(days(&all, &path).len(), 7);
    // What ECAD did not write there stays, even with a name like a copy's.
    let folder = copies_of(&all, path.as_ref())[0].path.parent().unwrap().to_path_buf();
    for name in ["2020-01-01.ecadproj", "notes.txt"] {
        std::fs::write(folder.join(name), "mine").unwrap();
    }
    opened_on(&path, &all, "2030-03-08");
    assert_eq!(days(&all, &path), (2..=8).rev().map(|d| format!("2030-03-0{d}")).collect::<Vec<_>>());
    let mut there: Vec<String> = (2..=8).map(|d| format!("2030-03-0{d}.ecadproj")).collect();
    there.insert(0, "2020-01-01.ecadproj".into());
    there.extend(["copies.json".into(), "notes.txt".into()]);
    assert_eq!(names(&folder), there);
    // The person's own folder holds the project as it was, and nothing else.
    assert_eq!(names(Path::new(&path).parent().unwrap()), ["Panel A.ecadproj"]);
    assert!(std::fs::read(&path).unwrap() == before);
}

#[test]
fn a_clock_put_back_makes_no_new_copy_the_first_to_go() {
    let (path, all) = project("daily-clock", 402);
    for d in 1..=7 {
        opened_on(&path, &all, &format!("2030-03-0{d}"));
    }
    opened_on(&path, &all, "2021-01-01");
    let kept = days(&all, &path);
    assert_eq!((kept.len(), kept[0].as_str(), kept[6].as_str()), (7, "2021-01-01", "2030-03-02"), "{kept:?}");
    // Back on a day that has a copy, that copy stays the day's.
    opened_on(&path, &all, "2030-03-05");
    assert_eq!(days(&all, &path), kept);
}

#[test]
fn a_copy_opens_as_a_new_file_and_nothing_is_replaced() {
    let (path, all) = project("daily-open", 403);
    opened_on(&path, &all, "2030-03-01");
    let doc = open(&path).doc();
    std::fs::write(&path, vec![0u8; 5000]).unwrap();
    let copy = copies_of(&all, path.as_ref()).remove(0);
    let named = |n: u32| if n == 1 { "Panel A".into() } else { format!("Panel A {n}") };
    let made: Vec<PathBuf> = (0..2).map(|_| open_as_new(&copy, path.as_ref(), None, named).unwrap()).collect();
    let folder = Path::new(&path).parent().unwrap();
    assert_eq!(made, [folder.join("Panel A 2.ecadproj"), folder.join("Panel A 3.ecadproj")]);
    assert!(std::fs::read(&path).unwrap() == vec![0u8; 5000], "the damaged file is as it was");
    assert_eq!(open(&made[0].display().to_string()).doc(), doc);
    assert_eq!(days(&all, &path), ["2030-03-01"]);
    // A folder that cannot be written: the new file goes in the other one.
    let other = all.parent().unwrap().join("projects");
    let gone = folder.join("gone").join("Panel A.ecadproj");
    assert_eq!(open_as_new(&copy, &gone, Some(&other), named).unwrap(), other.join("Panel A.ecadproj"));
}

#[test]
fn a_copy_that_cannot_be_made_is_said_once_and_stops_nothing() {
    let (path, all) = project("daily-refused", 404);
    // A file where the folder should be: nothing can be made there.
    std::fs::write(&all, "").unwrap();
    let mut h = open(&path);
    want(&mut h, &all, "2030-03-01");
    h.project.settle_daily_copy(&mut h.s, LONG).unwrap();
    let now = Instant::now();
    h.run("wire", json!({"points": pts(&[(0.0, 50.0), (30.0, 50.0)])})).unwrap();
    for later in [Duration::ZERO, IDLE_AFTER] {
        h.project.autosave(&mut h.s, now + later);
    }
    assert_eq!(write_ended(&mut h, now + IDLE_AFTER), Saving::Saved);
    h.project.autosave(&mut h.s, now + CHECK_AGAIN * 2);
    let said = h.s.log_since(0).iter().filter(|l| l.contains("Today's copy of the project could not be made")).count();
    assert_eq!(said, 1);
}

/// A damaged file never takes the place of a sound copy.
#[test]
fn a_damaged_file_is_not_copied() {
    let (path, all) = project("daily-damaged", 405);
    opened_on(&path, &all, "2030-03-01");
    let steps = {
        let mut h = open(&path);
        h.p(|p| p.ledger.head())
    };
    super::damaged_history::damage_step(&path, steps);
    opened_on(&path, &all, "2030-03-02");
    assert_eq!(days(&all, &path), ["2030-03-01"]);
}

/// Work goes into the file though the copy has not been made yet, and the copy is made once work stops.
#[test]
fn a_copy_that_takes_long_makes_way_for_a_write_and_is_made_when_work_stops() {
    let (path, all) = project("daily-slow", 406);
    // The background pool is busy, so the copy is under way until this is dropped.
    let (busy, wait) = std::sync::mpsc::channel::<()>();
    let wait = std::sync::Arc::new(std::sync::Mutex::new(wait));
    let mut jobs = Jobs::default();
    for _ in 0..256 {
        let wait = wait.clone();
        jobs.spawn(At { project: ecad_model::ProjectId(0), head: 0 }, move || {
            let _ = wait.lock().unwrap().recv();
        });
    }
    let mut h = open(&path);
    want(&mut h, &all, "2030-03-01");
    h.run("wire", json!({"points": pts(&[(0.0, 50.0), (30.0, 50.0)])})).unwrap();
    let now = Instant::now();
    let due = now + IDLE_AFTER;
    for at in [now, due] {
        h.project.autosave(&mut h.s, at);
        assert_eq!(h.p(|p| p.saving()), Saving::Writing);
    }
    let written = due + CHECK_HOLDS;
    h.project.autosave(&mut h.s, written);
    assert_eq!(write_ended(&mut h, written), Saving::Saved);
    drop(busy);
    assert!(days(&all, &path).is_empty());
    h.project.autosave(&mut h.s, written + CHECK_AGAIN);
    h.project.settle_daily_copy(&mut h.s, LONG).unwrap();
    assert_eq!(days(&all, &path), ["2030-03-01"]);
    let doc = h.doc();
    drop(h);
    let copy = copies_of(&all, path.as_ref()).remove(0);
    assert_eq!(open(&copy.path.display().to_string()).doc(), doc, "with what was done meanwhile");
}
