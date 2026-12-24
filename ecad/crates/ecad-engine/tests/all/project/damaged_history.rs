//! What a file holds is checked when it opens, in every build of the program: the drawing's own rules before it is
//! shown, and whether the history leads to that drawing beside the open project. Either failing makes the project
//! read-only and leaves the file, and its journal, as they are (`docs/design/saving.md`, "A file that is damaged").

use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::common::{H, pts, small_project, tmp_dir};
use ecad_canvas::Session;
use ecad_engine::background::{At, Jobs};
use ecad_engine::project::autosave::{AT_MOST, CHECK_AGAIN, CHECK_HOLDS, IDLE_AFTER, Saving};
use ecad_engine::{Persistence, ProjectHandle};
use ecad_file::chunks::{ModelMeta, build_full};
use ecad_file::schema::RowKind;
use ecad_model::Document;
use serde_json::json;

/// The project of `h` in the file `path`, with a step after its last snapshot; its history as it was saved.
fn saved_twice(h: &mut H, path: &str) -> Vec<ecad_model::Transaction> {
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": path})).unwrap();
    h.run("wire", json!({"points": pts(&[(0.0, 40.0), (30.0, 40.0)])})).unwrap();
    h.project.write_rest(&mut h.s).unwrap();
    h.p(|p| p.ledger.full_log().unwrap())
}

/// The file `path` with one byte of the record of its step `seq` changed.
fn damage_step(path: &str, seq: u64) {
    let store = ecad_file::Store::open(path.as_ref(), false).unwrap();
    let r = store.reader().unwrap();
    let (main, _) = r.branches().unwrap().into_iter().find(|(_, b)| b.is_main()).unwrap();
    let (flag, chain, body) = r.tx(main, seq).unwrap().unwrap();
    let row = ecad_file::schema::tx_value(flag, &chain, &body);
    drop((r, store));
    let mut bytes = std::fs::read(path).unwrap();
    let at: Vec<usize> = bytes.windows(row.len()).enumerate().filter(|(_, w)| *w == row.as_slice()).map(|(i, _)| i).collect();
    assert!(!at.is_empty());
    for start in at {
        bytes[start + row.len() - 1] ^= 1;
    }
    std::fs::write(path, bytes).unwrap();
}

const LONG: Duration = Duration::from_secs(60);

/// A project in a file of its own, closed, its last snapshot then made to hold what `change` leaves of the drawing.
fn with_snapshot_changed(tag: &str, seed: u64, change: impl FnOnce(&mut Document)) -> String {
    let dir: PathBuf = tmp_dir(tag);
    let (mut h, ..) = small_project(seed);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = dir.join("demo.ecad").display().to_string();
    h.run("saveas", json!({"path": path})).unwrap();
    let mut doc = h.doc();
    drop(h);
    change(&mut doc);
    let store = ecad_file::Store::open(path.as_ref(), true).unwrap();
    let r = store.reader().unwrap();
    let (branch, _) = r.branches().unwrap().into_iter().find(|(_, b)| b.is_main()).unwrap();
    let mut version = r.versions(branch, RowKind::Auto).unwrap().pop().unwrap();
    drop(r);
    let (set, chunks) = build_full(&doc, &ModelMeta::default()).unwrap();
    version.chunks = set.chunks.iter().map(|(k, h)| (k.clone(), ecad_file::chain::hex(h))).collect();
    let mut w = store.writer().unwrap();
    for c in &chunks {
        w.put_chunk(&c.hash, &c.body).unwrap();
    }
    w.put_version(branch, &version).unwrap();
    w.commit().unwrap();
    path
}

fn open(path: &str) -> (H, String) {
    ecad_engine::install();
    let mut s = Session::empty();
    let (project, summary) = ProjectHandle::open_file(&mut s, path, 91).unwrap();
    (H { s, project, trail: Vec::new() }, summary)
}

fn why_read_only(h: &mut H) -> Option<String> {
    h.p(|p| p.storage.file.status().read_only)
}

fn checked(h: &mut H) {
    h.project.settle_history_check(&mut h.s, LONG).unwrap();
}

/// Whether the file still holds exactly the rows `before` lists: opening it for writing may touch the container's own
/// header, never a record.
fn rows(path: &str) -> Vec<(&'static str, Vec<u8>, Vec<u8>)> {
    let mut out = Vec::new();
    let store = ecad_file::Store::open(path.as_ref(), false).unwrap();
    store
        .reader()
        .unwrap()
        .raw_rows(|t, k, v| {
            out.push((t, k.to_vec(), v.to_vec()));
            Ok(())
        })
        .unwrap();
    out
}

fn renamed(doc: &mut Document) {
    doc.edit_parts(|p| p.display.insert("site.note".into(), "not in the history".into()));
}

#[test]
fn a_drawing_that_breaks_its_own_rules_opens_read_only() {
    let path = with_snapshot_changed("damaged-rules", 301, |doc| {
        doc.edit_parts(|p| {
            let (_, item) = p.items.iter_mut().next().unwrap();
            item.page = ecad_model::PageId(0xBAD);
        });
    });
    let before = rows(&path);
    let (mut h, summary) = open(&path);
    assert!(summary.contains("Opened read-only: the file is damaged"), "{summary}");
    assert!(why_read_only(&mut h).is_some());
    assert!(h.doc().check().is_ok(), "what is shown is sound");
    drop(h);
    assert_eq!(rows(&path), before);
}

#[test]
fn a_history_that_does_not_lead_to_the_drawing_makes_the_project_read_only_soon_after_it_opens() {
    let path = with_snapshot_changed("damaged-history", 302, renamed);
    let before = rows(&path);
    let (mut h, _) = open(&path);
    // Work goes on meanwhile, and does not reach a file that is not known to be sound.
    h.run("wire", json!({"points": pts(&[(0.0, 50.0), (30.0, 50.0)])})).unwrap();
    checked(&mut h);
    let why = why_read_only(&mut h).expect("read-only");
    assert!(why.contains("its history does not lead to the drawing it holds"), "{why}");
    let now = Instant::now();
    for later in [Duration::ZERO, IDLE_AFTER, AT_MOST] {
        h.project.autosave(&mut h.s, now + later);
    }
    assert_eq!(h.p(|p| p.saving()), Saving::ReadOnly);
    assert_eq!(rows(&path), before);

    // Save As keeps what is shown, and the new file is sound.
    let shown = h.doc();
    let copy = tmp_dir("damaged-history-copy").join("sound.ecad").display().to_string();
    h.run("saveas", json!({"path": copy})).unwrap();
    assert_eq!(why_read_only(&mut h), None);
    h.run("wire", json!({"points": pts(&[(0.0, 60.0), (30.0, 60.0)])})).unwrap();
    h.run("undo", json!({})).unwrap();
    h.project.write_rest(&mut h.s).unwrap();
    drop(h);
    let (mut h, summary) = open(&copy);
    assert!(!summary.contains("read-only"), "{summary}");
    checked(&mut h);
    assert_eq!(why_read_only(&mut h), None);
    assert_eq!(h.doc(), shown);
}

#[test]
fn a_sound_file_is_written_once_its_history_is_checked() {
    let path = with_snapshot_changed("sound-history", 303, |_| {});
    let (mut h, _) = open(&path);
    h.run("wire", json!({"points": pts(&[(0.0, 50.0), (30.0, 50.0)])})).unwrap();
    checked(&mut h);
    let now = Instant::now();
    h.project.autosave(&mut h.s, now);
    h.project.autosave(&mut h.s, now + IDLE_AFTER);
    for _ in 0..2000 {
        if h.p(|p| p.saving()) == Saving::Saved {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
        h.project.autosave(&mut h.s, now + IDLE_AFTER);
    }
    panic!("not written");
}

/// Over a slow network the check can take minutes. Work does not stay out of the file that long, and the file is checked
/// all the same.
#[test]
fn a_check_that_takes_long_makes_way_for_a_write_and_starts_again_when_work_stops() {
    let path = with_snapshot_changed("slow-history", 304, renamed);
    // The background pool is busy, so the check is under way until this is dropped.
    let (busy, wait) = std::sync::mpsc::channel::<()>();
    let wait = std::sync::Arc::new(std::sync::Mutex::new(wait));
    let mut jobs = Jobs::default();
    for _ in 0..256 {
        let wait = wait.clone();
        jobs.spawn(At { project: ecad_model::ProjectId(0), head: 0 }, move || {
            let _ = wait.lock().unwrap().recv();
        });
    }
    let (mut h, _) = open(&path);
    let before = rows(&path);
    h.run("wire", json!({"points": pts(&[(0.0, 50.0), (30.0, 50.0)])})).unwrap();
    let now = Instant::now();
    let due = now + IDLE_AFTER;
    for at in [now, due, due + CHECK_HOLDS / 2] {
        h.project.autosave(&mut h.s, at);
        assert_eq!(h.p(|p| p.saving()), Saving::Writing);
    }
    assert!(rows(&path) == before, "it waits for the check at first");
    let written = due + CHECK_HOLDS;
    for _ in 0..2000 {
        h.project.autosave(&mut h.s, written);
        if h.p(|p| p.saving()) == Saving::Saved {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(h.p(|p| p.saving()), Saving::Saved);
    drop(busy);
    checked(&mut h);
    assert_eq!(why_read_only(&mut h), None, "no check is under way");
    h.project.autosave(&mut h.s, written + CHECK_AGAIN);
    checked(&mut h);
    assert!(why_read_only(&mut h).is_some(), "checked after all");
}

#[test]
fn a_file_that_lost_its_last_step_says_which_state_it_shows_and_keeps_the_file_and_its_journal() {
    let dir = tmp_dir("damaged-last");
    let path = dir.join("demo.ecad").display().to_string();
    let (mut h, ..) = small_project(305);
    let log = saved_twice(&mut h, &path);
    // Work after the last write is only in the journal, which goes on from the step that will be lost.
    h.run("wire", json!({"points": pts(&[(0.0, 45.0), (30.0, 45.0)])})).unwrap();
    drop(h);
    let journal = ecad_file::journal::beside(path.as_ref());
    let kept = std::fs::read(&journal).expect("the journal of the work not written");
    damage_step(&path, log.len() as u64);
    let damaged = std::fs::read(&path).unwrap();

    let (mut h, summary) = open(&path);
    let last = &log[log.len() - 2];
    let time = ecad_engine::history::full_time(last.time_ms);
    assert!(
        summary.contains(&format!(
            "Opened read-only: the file is damaged and is kept as it is; this is the project as it was on {time}, without the change after it. \
             Save As makes a sound new file from it."
        )),
        "{summary}"
    );
    assert!(summary.contains("A recovery journal was found but cannot be used"), "{summary}");
    assert_eq!(h.p(|p| p.ledger.full_log().unwrap()), log[..log.len() - 1], "undo goes back all the way");
    // An agent reads the same words.
    let mut s = Session::empty();
    let settings = ecad_engine::cables::views::Settings::none();
    let (agent, said) = ProjectHandle::open_file_read_only(&mut s, &path, 91, settings).unwrap();
    let line = |t: &str| t.lines().find(|l| l.contains("damaged")).unwrap().to_string();
    assert_eq!(line(&said), line(&summary));
    drop((agent, s));

    let shown = h.doc();
    let copy = dir.join("sound.ecad").display().to_string();
    h.run("saveas", json!({"path": copy})).unwrap();
    drop(h);
    assert!(std::fs::read(&path).unwrap() == damaged && std::fs::read(&journal).unwrap() == kept, "both are kept as they were");
    let (mut h, summary) = open(&copy);
    assert!(!summary.contains("read-only"), "{summary}");
    assert_eq!((h.doc(), h.p(|p| p.ledger.full_log().unwrap())), (shown, log[..log.len() - 1].to_vec()), "with its history");
}

#[test]
fn a_journal_that_goes_on_from_the_state_shown_is_put_on_top_of_it() {
    let path = tmp_dir("damaged-journal").join("demo.ecad").display().to_string();
    let (mut h, ..) = small_project(306);
    let log = saved_twice(&mut h, &path);
    h.run("wire", json!({"points": pts(&[(0.0, 45.0), (30.0, 45.0)])})).unwrap();
    let all = h.doc();
    drop(h);
    // The damage takes nothing from the drawing.
    let store = ecad_file::Store::open(path.as_ref(), true).unwrap();
    let mut w = store.writer().unwrap();
    w.set_meta("active", &json!("not a branch")).unwrap();
    w.commit().unwrap();
    drop(store);
    let (mut h, summary) = open(&path);
    assert!(
        summary.contains("with every change that was saved") && summary.contains("1 change is not in the file yet. It is shown here"),
        "{summary}"
    );
    assert_eq!((h.p(|p| p.ledger.head()), h.doc()), (log.len() as u64 + 1, all));
}
