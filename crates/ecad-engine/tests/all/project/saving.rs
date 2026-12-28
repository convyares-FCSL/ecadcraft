//! Work goes into the project's file by itself, and none of it is lost: a killed process, a close, undo across a
//! write and a reopen, a write under way while something else needs the file, and a file that cannot be written. The
//! rules are in `docs/design/saving.md` and, for a person, `docs/user/saving.md` and `docs/user/recovery.md`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::common::{H, close_all, pts, small_project, tmp_dir};
use ecad_canvas::Session;
use ecad_engine::project::autosave::{AT_MOST, IDLE_AFTER, RETRY_AFTER, Saving};
use ecad_engine::{Persistence, ProjectHandle};
use ecad_store::dev::drive::{Drive, Held};
use serde_json::{Value, json};

/// A project with a file, a settings folder of its own and a clock the test moves.
pub(super) struct Kept {
    pub(super) h: H,
    pub(super) dir: PathBuf,
    pub(super) path: String,
    pub(super) now: Instant,
}

fn settings(dir: &Path) -> ecad_engine::cables::views::Settings {
    ecad_engine::cables::views::Settings::at(dir.join("settings"))
}

pub(crate) fn open(dir: &Path, path: &str) -> (H, String) {
    ecad_engine::install();
    let mut s = Session::empty();
    let (project, summary) = ProjectHandle::open_file_in(&mut s, path, 91, settings(dir)).unwrap();
    (H { s, project, trail: Vec::new() }, summary)
}

impl Kept {
    pub(super) fn new(tag: &str, seed: u64) -> Kept {
        let dir = tmp_dir(tag);
        let (mut h, ..) = small_project(seed);
        h.cfg(|p| {
            p.storage.persistence = Persistence::File;
            p.display.view_settings = settings(&dir);
        });
        let path = dir.join("demo.ecadproj").display().to_string();
        h.run("saveas", json!({"path": path})).unwrap();
        Kept { h, dir, path, now: Instant::now() }
    }

    pub(super) fn wire(&mut self, i: usize) {
        let y = 50.0 + 5.0 * i as f64;
        self.h.run("wire", json!({"points": pts(&[(0.0, y), (30.0, y)])})).unwrap();
    }

    /// The window's frame, `later` after the last one.
    pub(super) fn frame(&mut self, later: Duration) -> Option<Duration> {
        self.now += later;
        self.h.project.autosave(&mut self.h.s, self.now)
    }

    /// Frames until nothing waits, or a write failed and nothing more is under way.
    pub(super) fn idle(&mut self) -> Saving {
        self.frame(Duration::ZERO);
        self.frame(IDLE_AFTER);
        write_ended(&mut self.h, self.now)
    }

    pub(super) fn saving(&mut self) -> Saving {
        self.h.p(|p| p.saving())
    }

    /// The session ends as a kill leaves it, and the project is opened again from `path`.
    pub(super) fn crash_and_open(self, path: &str) -> (H, String) {
        let Kept { h, dir, .. } = self;
        drop(h);
        open(&dir, path)
    }

    /// What a copy of the file alone, made now, opens as.
    pub(super) fn in_the_file(&self) -> ecad_model::Document {
        let copy = self.dir.join("copy.ecadproj");
        std::fs::copy(&self.path, &copy).unwrap();
        let (mut h, _) = open(&self.dir.join("elsewhere"), &copy.display().to_string());
        h.doc()
    }
}

/// Longest that a write is waited for: a flush alone can take over ten seconds on a busy disk.
pub(super) const WRITE_ENDS: Duration = Duration::from_secs(300);

/// Frames at `now` until no write, and no opening of the file again, is under way; how the work is kept then.
pub(super) fn write_ended(h: &mut H, now: Instant) -> Saving {
    let start = Instant::now();
    loop {
        let next = h.project.autosave(&mut h.s, now);
        let saving = h.p(|p| p.saving());
        // Called again soon means a job is under way.
        if saving != Saving::Writing && next.is_none_or(|t| t >= Duration::from_secs(1)) {
            return saving;
        }
        assert!(start.elapsed() < WRITE_ENDS, "the write never ended: {saving:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub(super) fn beside(path: &str) -> PathBuf {
    ecad_file::journal::beside(Path::new(path))
}

#[test]
fn the_file_has_everything_shortly_after_work_stops_and_during_long_work() {
    let mut k = Kept::new("saving-times", 201);
    let empty = k.h.doc();
    k.wire(0);
    let wait = k.frame(Duration::ZERO).expect("a write is coming");
    assert!(wait <= IDLE_AFTER);
    assert_eq!(k.in_the_file(), empty, "not on every change");
    assert_eq!(k.idle(), Saving::Saved);
    assert_eq!(k.in_the_file(), k.h.doc(), "a copy made after stopping has it all");
    k.h.cfg(|p| p.journal_flush());
    assert!(!beside(&k.path).exists(), "the journal is short-lived");
    assert_eq!(k.frame(AT_MOST), None, "nothing waits");

    // Changes that never pause as long as the idle time still reach the file.
    let before = k.h.p(|p| p.ledger.persisted());
    let step = IDLE_AFTER / 2;
    let mut spent = Duration::ZERO;
    let mut i = 1;
    while spent <= AT_MOST + step {
        k.wire(i);
        k.frame(step);
        spent += step;
        i += 1;
    }
    k.h.cfg(|p| p.journal_flush());
    k.wire(i);
    let start = Instant::now();
    while k.h.p(|p| p.ledger.persisted()) == before && start.elapsed() < WRITE_ENDS {
        k.frame(Duration::ZERO);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(k.h.p(|p| p.ledger.persisted()) > before, "written while work went on");
    // A crash right then: the journal has what came after the write.
    let live = k.h.doc();
    let path = k.path.clone();
    let (mut h, _) = k.crash_and_open(&path);
    assert_eq!(h.doc(), live);
}

#[test]
fn closing_writes_what_is_left_and_undo_reaches_across_writes_and_openings() {
    let mut k = Kept::new("saving-close", 202);
    let start = k.h.doc();
    k.wire(0);
    k.idle();
    let one = k.h.doc();
    k.wire(1);
    assert!(!k.h.s.doc_unsaved(0), "nothing to ask about on close");
    close_all(&mut k.h.s);
    assert!(!beside(&k.path).exists());
    let (mut h, summary) = open(&k.dir, &k.path);
    assert!(!summary.contains('\n'), "nothing to say: {summary}");
    h.run("u", Value::Null).unwrap();
    assert_eq!(h.doc(), one);
    h.run("u", Value::Null).unwrap();
    assert_eq!(h.doc(), start, "past the write");
    h.run("redo", Value::Null).unwrap();
    assert_eq!(h.doc(), one);
}

#[test]
fn whatever_needs_the_file_waits_for_the_write_under_way() {
    // Not through `H::run`: a merge or a switch shows another branch, whose steps are counted on their own.
    let act = |k: &mut Kept, cmd: &str, params: Value| k.h.s.execute(cmd, &params).map_err(|e| e.to_string());
    for action in ["undo", "branch", "switchbranch", "merge", "restore", "saveas", "version", "issue", "release", "close"] {
        let mut k = Kept::new(&format!("saving-race-{action}"), 203);
        k.h.run("projectprops", json!({"title": "Pump panel", "drawing_number": "D-1"})).unwrap();
        k.h.run("revision", json!({"description": "First issue", "drawn": "CVA"})).unwrap();
        k.h.run("branch", json!({"name": "Side"})).unwrap();
        k.wire(0);
        if action != "merge" {
            act(&mut k, "switchbranch", json!({"branch": "main"})).unwrap();
        }
        k.wire(1);
        k.wire(2);
        // The write starts, and is not waited for.
        k.frame(Duration::ZERO);
        k.frame(IDLE_AFTER);
        k.wire(3);
        let other = k.dir.join("other.ecadproj").display().to_string();
        let mut path = k.path.clone();
        match action {
            "undo" => act(&mut k, "u", Value::Null),
            "branch" => act(&mut k, "branch", json!({"name": "New"})),
            "switchbranch" => act(&mut k, "switchbranch", json!({"branch": "Side"})),
            "merge" => act(&mut k, "merge", json!({"from": "Side", "into": "main"})),
            "restore" => act(&mut k, "restore", json!({"seq": 2})),
            "saveas" => {
                path = other.clone();
                act(&mut k, "saveas", json!({"path": other}))
            }
            "version" => act(&mut k, "checkpoint", json!({"name": "V"})),
            "issue" => act(&mut k, "issuerevision", json!({"date": "2026-11-01"})),
            "release" => act(&mut k, "release", json!({"accept": "errors", "provisional": "issue"})),
            _ => {
                let live = k.h.doc();
                close_all(&mut k.h.s);
                let (mut h, _) = open(&k.dir, &path);
                assert_eq!(h.doc(), live, "{action}");
                continue;
            }
        }
        .unwrap_or_else(|e| panic!("{action}: {e}"));
        k.wire(4);
        let (live, log) = (k.h.doc(), k.h.p(|p| p.ledger.full_log().unwrap()));
        let (mut h, summary) = k.crash_and_open(&path);
        assert_eq!(h.doc(), live, "{action}: {summary}");
        assert_eq!(h.p(|p| p.ledger.full_log().unwrap()), log, "{action}: every change once, in order");
        h.check();
        // And the file verifies on its own once closed.
        close_all(&mut h.s);
        drop(h);
        let o = ecad_file::disk::DiskProject::open(Path::new(&path), 1, "check").unwrap();
        assert!(o.report.damage.is_none(), "{action}: {:?}", o.report.damage);
    }
}

#[test]
fn back_to_the_start_of_the_session_is_one_step_and_undo_takes_it_back() {
    let mut k = Kept::new("saving-start", 204);
    k.wire(0);
    close_all(&mut k.h.s);
    let (h, _) = open(&k.dir, &k.path);
    k.h = h;
    let opened = k.h.doc();
    k.wire(1);
    k.idle();
    k.wire(2);
    let live = k.h.doc();
    let head = k.h.p(|p| p.ledger.head());
    k.h.run("restore", json!({"opened": true})).unwrap();
    assert_eq!(k.h.doc(), opened);
    assert_eq!(k.h.p(|p| p.ledger.head()), head + 1);
    k.h.run("u", Value::Null).unwrap();
    assert_eq!(k.h.doc(), live);
}

/// What the file is put through while the project is open, and how it is put right (none: Save As is the way out).
type Fault = (&'static str, fn(&Path), Option<fn(&Path)>);

fn aside(path: &Path) -> PathBuf {
    path.with_extension("moved")
}

const FAULTS: &[Fault] = &[
    ("the file is moved away", |p| std::fs::rename(p, aside(p)).unwrap(), Some(|p| std::fs::rename(aside(p), p).unwrap())),
    (
        "another file is in its place",
        |p| {
            std::fs::copy(p, aside(p)).unwrap();
            std::fs::rename(aside(p), p).unwrap();
        },
        None,
    ),
    // Windows does not let the folder of an open file be renamed: there only the next one is tried.
    #[cfg(not(windows))]
    (
        "the folder is gone",
        |p| std::fs::rename(p.parent().unwrap(), p.parent().unwrap().with_extension("gone")).unwrap(),
        Some(|p| std::fs::rename(p.parent().unwrap().with_extension("gone"), p.parent().unwrap()).unwrap()),
    ),
    (
        "the folder cannot be reached",
        |p| {
            let drive = Drive::at(p.parent().unwrap());
            drive.go();
            std::mem::forget(drive);
        },
        Some(|p| drop(Drive::at(p.parent().unwrap()))),
    ),
];

#[test]
fn a_file_that_cannot_be_written_blocks_nothing_and_loses_nothing() {
    for (what, break_it, mend) in FAULTS {
        for crash in [false, true] {
            let mut k = Kept::new("saving-fault", 205);
            // The project's own folder, so the settings folder stays.
            let folder = k.dir.join("work");
            std::fs::create_dir_all(&folder).unwrap();
            let path = folder.join("demo.ecadproj");
            k.path = path.display().to_string();
            let p = k.path.clone();
            k.h.run("saveas", json!({"path": p})).unwrap();
            k.wire(0);
            break_it(&path);
            assert!(matches!(k.idle(), Saving::NotWritten(_)), "{what}");
            let failed =
                |k: &mut Kept| k.h.p(|p| p.events.events().filter(|e| e.kind == ecad_engine::history::event_log::EventKind::SaveFailed).count());
            assert_eq!(failed(&mut k), 1, "{what}");
            // Work goes on; trying again says nothing new.
            k.wire(1);
            k.frame(RETRY_AFTER);
            k.idle();
            assert_eq!(failed(&mut k), 1, "{what}: said once");
            k.h.cfg(|p| p.journal_flush());
            assert!(!k.h.s.doc_unsaved(0), "{what}: closing loses nothing, so it asks nothing");
            let live = k.h.doc();
            let Some(mend) = mend else {
                // The way out is Save As, with everything.
                let other = k.dir.join("other.ecadproj").display().to_string();
                k.h.run("saveas", json!({"path": other})).unwrap();
                assert_eq!(k.idle(), Saving::Saved, "{what}");
                let (mut h, _) = k.crash_and_open(&other);
                assert_eq!(h.doc(), live, "{what}");
                continue;
            };
            if crash {
                mend(&path);
                // The write being tried again may just have made it; otherwise the journal has it.
                let (mut h, summary) = k.crash_and_open(&p);
                assert_eq!(h.doc(), live, "{what}: {summary}");
            } else {
                close_all(&mut k.h.s);
                mend(&path);
                let (mut h, summary) = open(&k.dir, &p);
                assert!(summary.contains("2 changes"), "{what}: {summary}");
                assert_eq!(h.doc(), live, "{what}");
                close_all(&mut h.s);
                let left: Vec<_> = std::fs::read_dir(k.dir.join("settings").join(ecad_file::journal::RECOVERY_FOLDER))
                    .map(|d| d.flatten().map(|e| e.file_name()).collect())
                    .unwrap_or_default();
                assert!(left.is_empty(), "{what}: no journal left behind: {left:?}");
            }
        }
    }
}

#[test]
fn a_file_put_back_is_written_again() {
    let mut k = Kept::new("saving-back", 206);
    let path = PathBuf::from(&k.path);
    k.wire(0);
    std::fs::rename(&path, aside(&path)).unwrap();
    assert!(matches!(k.idle(), Saving::NotWritten(_)));
    std::fs::rename(aside(&path), &path).unwrap();
    k.frame(RETRY_AFTER);
    assert_eq!(write_ended(&mut k.h, k.now), Saving::Saved);
    assert_eq!(k.in_the_file(), k.h.doc());
}

#[test]
fn a_journal_that_does_not_follow_the_file_is_kept_aside_and_never_applied() {
    let mut k = Kept::new("saving-older", 207);
    k.wire(0);
    k.idle();
    let older = std::fs::read(&k.path).unwrap();
    k.wire(1);
    k.idle();
    k.wire(2);
    let path = k.path.clone();
    let dir = k.dir.clone();
    drop(k);
    let journal = std::fs::read(beside(&path)).unwrap();
    std::fs::write(&path, older).unwrap();
    let (mut h, summary) = open(&dir, &path);
    assert!(summary.contains("cannot be used"), "{summary}");
    assert!(!h.p(|p| p.storage.open_plain));
    let refused = ecad_store::disk::sibling(&beside(&path), ecad_file::journal::REFUSED);
    assert_eq!(std::fs::read(refused).unwrap(), journal);
    h.check();
}

#[cfg(unix)]
#[test]
fn a_write_protected_file_is_worked_on_and_gets_everything_once_it_can_be_written() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &str, mode| std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    let mut k = Kept::new("saving-protected", 208);
    k.wire(0);
    let (dir, path) = (k.dir.clone(), k.path.clone());
    drop(k);
    mode(&path, 0o444);
    if std::fs::OpenOptions::new().write(true).open(&path).is_ok() {
        return; // This user may write anything.
    }
    let (h, summary) = open(&dir, &path);
    assert!(summary.contains("Your last change was put back."), "{summary}");
    let mut k = Kept { h, dir: dir.clone(), path: path.clone(), now: Instant::now() };
    k.wire(1);
    assert!(matches!(k.idle(), Saving::NotWritten(_) | Saving::ReadOnly));
    let live = k.h.doc();
    assert!(!k.h.s.doc_unsaved(0), "closing loses nothing, so it asks nothing");
    close_all(&mut k.h.s);
    drop(k);
    mode(&path, 0o644);
    let (mut h, _) = open(&dir, &path);
    assert_eq!(h.doc(), live);
}

#[test]
fn a_second_session_shows_the_kept_work_leaves_it_alone_and_asks_only_about_its_own() {
    let mut k = Kept::new("saving-second", 210);
    k.wire(0);
    k.h.cfg(|p| p.journal_flush());
    let journal = std::fs::read(beside(&k.path)).unwrap();
    let (mut h, _) = open(&k.dir, &k.path);
    assert_eq!(h.p(|p| p.saving()), Saving::ReadOnly);
    assert!(!h.s.doc_unsaved(0), "nothing of its own yet");
    h.run("wire", json!({"points": pts(&[(0.0, 90.0), (30.0, 90.0)])})).unwrap();
    assert!(h.s.doc_unsaved(0), "this one is only in its memory");
    drop(h);
    assert_eq!(std::fs::read(beside(&k.path)).unwrap(), journal, "the first session's journal is as it was");
    let live = k.h.doc();
    let path = k.path.clone();
    let (mut h, _) = k.crash_and_open(&path);
    assert_eq!(h.doc(), live);
}

const CHILD_DIR: &str = "ECAD_SAVING_CHILD_DIR";

/// The process the next test kills: it draws, writes the file as the window does, and notes each change the
/// journal has.
#[test]
#[ignore = "run by a_killed_process_loses_no_change_the_journal_had"]
fn child_that_draws() {
    use std::io::Write as _;
    let Some(dir) = std::env::var_os(CHILD_DIR).map(PathBuf::from) else { return };
    let path = dir.join("demo.ecadproj").display().to_string();
    let (h, _) = open(&dir, &path);
    let mut k = Kept { h, path, now: Instant::now(), dir };
    let mut acks = std::fs::OpenOptions::new().append(true).create(true).open(k.dir.join("acks")).unwrap();
    for i in 0..100_000 {
        if i % 7 == 6 {
            k.h.run("u", Value::Null).unwrap();
        } else {
            k.wire(i % 40);
        }
        k.frame(IDLE_AFTER / 2);
        k.h.cfg(|p| p.journal_flush());
        writeln!(acks, "{}", k.h.p(|p| p.ledger.head())).unwrap();
        if i % 5 == 4 {
            k.frame(IDLE_AFTER);
        }
    }
}

#[test]
fn a_killed_process_loses_no_change_the_journal_had() {
    let k = Kept::new("saving-kill", 209);
    let (dir, path) = (k.dir.clone(), k.path.clone());
    drop(k);
    let acked = || std::fs::read_to_string(dir.join("acks")).unwrap_or_default();
    for round in 0..8u64 {
        let before = acked().lines().count();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "project::saving::child_that_draws", "--nocapture", "--test-threads=1"])
            .env(CHILD_DIR, &dir)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let start = Instant::now();
        while acked().lines().count() <= before && start.elapsed() < Duration::from_secs(60) {
            assert!(child.try_wait().unwrap().is_none(), "round {round}: the child ended by itself");
            std::thread::sleep(Duration::from_millis(2));
        }
        std::thread::sleep(Duration::from_millis(37 * round % 211));
        child.kill().unwrap();
        child.wait().unwrap();
        // A number torn by the kill acknowledged nothing.
        let text = acked();
        let last: u64 = text.rsplit_once('\n').and_then(|(whole, _)| whole.lines().last()?.parse().ok()).unwrap();
        let (mut h, summary) = open(&dir, &path);
        assert!(h.p(|p| p.ledger.head()) >= last, "round {round}: {last} was in the journal; {summary}");
        assert!(!summary.contains("cannot be used") && !summary.contains("Only part"), "round {round}: {summary}");
        h.check();
        std::fs::write(dir.join("acks"), format!("{last}\n")).unwrap();
    }
}

/// The process the next test kills: it draws while the first flush of the journal does not end.
#[test]
#[ignore = "run by a_process_killed_while_a_flush_is_stuck_loses_nothing_drawn_meanwhile"]
fn child_that_draws_while_a_flush_is_stuck() {
    let Some(dir) = std::env::var_os(CHILD_DIR).map(PathBuf::from) else { return };
    let drive = Drive::at(&dir);
    let path = dir.join("demo.ecadproj").display().to_string();
    let (h, _) = open(&dir, &path);
    let mut k = Kept { h, path, now: Instant::now(), dir };
    let _stuck = drive.hold(Held::JournalFlushes);
    for i in 0..DRAWN {
        k.wire(i);
        k.frame(Duration::ZERO);
    }
    std::thread::sleep(WRITE_ENDS);
}

const DRAWN: usize = 8;

#[test]
fn a_process_killed_while_a_flush_is_stuck_loses_nothing_drawn_meanwhile() {
    let k = Kept::new("saving-stuck", 212);
    let (dir, path) = (k.dir.clone(), k.path.clone());
    drop(k);
    let (mut h, _) = open(&dir, &path);
    let before = h.p(|p| p.ledger.head());
    let file = h.p(|p| p.storage.file.journal_head()).unwrap();
    drop(h);
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "project::saving::child_that_draws_while_a_flush_is_stuck", "--nocapture", "--test-threads=1"])
        .env(CHILD_DIR, &dir)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let kept = || ecad_file::journal::read(&beside(&path), &file).ok().flatten().map_or(0, |r| r.txs.len());
    let start = Instant::now();
    while kept() < DRAWN && start.elapsed() < Duration::from_secs(60) {
        assert!(child.try_wait().unwrap().is_none(), "the child ended by itself");
        std::thread::sleep(Duration::from_millis(5));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    let (mut h, summary) = open(&dir, &path);
    assert_eq!(h.p(|p| p.ledger.head()), before + DRAWN as u64, "{summary}");
    h.check();
}

/// A crash between making the journal and its first bytes leaves an empty one.
#[test]
fn an_empty_journal_is_nothing_to_speak_of() {
    let k = Kept::new("saving-empty", 211);
    let (dir, path) = (k.dir.clone(), k.path.clone());
    drop(k);
    let (mut h, before) = open(&dir, &path);
    close_all(&mut h.s);
    drop(h);
    std::fs::write(beside(&path), "").unwrap();
    let (mut h, summary) = open(&dir, &path);
    assert_eq!(summary, before);
    close_all(&mut h.s);
    assert!(!beside(&path).exists());
}
