//! Files on disk: file identity, the writer lock and the replacement steps.

use std::path::{Path, PathBuf};

use ecad_store::FileIdentity;
use ecad_store::disk::{self, LockAttempt, WriterLock};

/// A fresh folder under the system temp folder, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad-store-{name}-{}", disk::unique()));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn acquired(project: &Path, who: &str) -> (WriterLock, Option<String>) {
    match WriterLock::try_acquire(project, who).unwrap() {
        LockAttempt::Acquired { lock, leftover } => (lock, leftover),
        LockAttempt::HeldByOther { holder } => panic!("lock held by {holder:?}"),
    }
}

#[test]
fn an_active_lock_refuses_other_writers_and_a_crash_never_locks_out() {
    let d = TempDir::new("lock");
    let p = d.path("p.ecadproj");
    let (lock, leftover) = acquired(&p, "pid 1 since t0");
    assert_eq!(leftover, None, "a new lock file has no leftover record");
    // A second writer (another handle, even in this process) is refused. Who holds it: see
    // `a_refused_writer_is_told_who_holds_the_lock`.
    assert!(matches!(WriterLock::try_acquire(&p, "pid 2").unwrap(), LockAttempt::HeldByOther { .. }), "two writers");
    // A clean release deletes the lock file: nothing is left beside the project, and the next
    // writer sees no leftover.
    drop(lock);
    assert!(!disk::lock_path(&p).exists(), "a clean release leaves no lock file");
    let (lock, leftover) = acquired(&p, "pid 3");
    assert_eq!(leftover, None);
    let _still_running = lock; // the handle stays open, like a process that is still running
    // A session that ended without releasing (a crash): the OS releases its lock, the record
    // stays. Simulated by writing a record into an unlocked lock file.
    let q = d.path("q.ecadproj");
    std::fs::write(disk::lock_path(&q), "pid 4 since t1 (crashed)").unwrap();
    let (_lock, leftover) = acquired(&q, "pid 5");
    assert_eq!(leftover.as_deref(), Some("pid 4 since t1 (crashed)"), "reclaimed and reported");
    assert!(disk::lock_path(&q).exists(), "a reclaimed lock file stays while it is held");
    // `_still_running` is released here, before `d` removes the folder (Windows keeps open files).
}

/// What a refused writer is told about the holder: its record, except on Windows, where the
/// mandatory lock keeps the record unreadable and nothing is shown.
fn expected_holder(record: &str) -> Option<&str> {
    assert_eq!(disk::HOLDER_SHOWN, !cfg!(windows));
    disk::HOLDER_SHOWN.then_some(record)
}

#[test]
fn a_refused_writer_is_told_who_holds_the_lock_where_the_system_shows_it() {
    let d = TempDir::new("holder");
    let p = d.path("p.ecadproj");
    let (_lock, _) = acquired(&p, "pid 1 since t0");
    match WriterLock::try_acquire(&p, "pid 2").unwrap() {
        LockAttempt::HeldByOther { holder } => assert_eq!(holder.as_deref(), expected_holder("pid 1 since t0")),
        LockAttempt::Acquired { .. } => panic!("two writers"),
    }
}

#[test]
fn a_lock_file_that_cannot_be_opened_is_an_error_not_another_writer() {
    let d = TempDir::new("nolock");
    let p = d.path("p.ecadproj");
    // Something that is not a file where the lock file belongs: no lock can be taken.
    std::fs::create_dir(disk::lock_path(&p)).unwrap();
    assert!(WriterLock::try_acquire(&p, "pid 1").is_err());
}

#[test]
fn replacement_steps_are_atomic_and_identity_tracks_the_file() {
    let d = TempDir::new("replace");
    let target = d.path("p.ecadproj");
    std::fs::write(&target, b"old").unwrap();
    let temp = disk::temp_path(&target);
    assert_eq!(temp.parent(), target.parent(), "same folder, so the rename is atomic");
    assert_ne!(disk::temp_path(&target), temp, "unique names");
    disk::write_new_file(&temp, b"new").unwrap();
    assert!(disk::write_new_file(&temp, b"x").is_err(), "never overwrites");
    let handle = FileIdentity::at(&temp).unwrap();
    disk::replace(&temp, &target).unwrap();
    disk::sync_dir(&disk::parent_dir(&target)).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"new");
    assert!(!temp.exists());
    // An identity holds its file open and follows it when renamed. That the path now names a different file than
    // before: see `identity_changes_when_another_file_replaces_the_path`.
    assert_eq!(handle, FileIdentity::at(&target).unwrap());
    assert_eq!(disk::parent_dir(Path::new("x.ecadproj")), PathBuf::from("."));
    assert_eq!(disk::sibling(&target, ".lock"), d.path("p.ecadproj.lock"));
}

#[test]
fn identity_changes_when_another_file_replaces_the_path() {
    let d = TempDir::new("identity");
    let target = d.path("p.ecadproj");
    std::fs::write(&target, b"old").unwrap();
    // Renamed over.
    let before = FileIdentity::at(&target).unwrap();
    assert_eq!(before, FileIdentity::at(&target).unwrap(), "the same file, looked at twice");
    let temp = disk::temp_path(&target);
    disk::write_new_file(&temp, b"new").unwrap();
    disk::replace(&temp, &target).unwrap();
    assert_ne!(before, FileIdentity::at(&target).unwrap());
    // Deleted and recreated, while a handle to the old file is still open (as the writer's is).
    let before = FileIdentity::at(&target).unwrap();
    disk::remove_file(&target).unwrap();
    std::fs::write(&target, b"recreated").unwrap();
    assert_ne!(before, FileIdentity::at(&target).unwrap());
    assert!(FileIdentity::at(&d.path("missing")).is_err(), "nothing there");
}

#[test]
fn a_folder_flush_really_runs() {
    let d = TempDir::new("syncdir");
    disk::sync_dir(&d.0).unwrap();
    // It is not a no-op: a folder that is not there cannot be flushed.
    assert!(disk::sync_dir(&d.path("missing")).is_err());
}

#[test]
fn only_a_folder_that_cannot_be_flushed_counts_as_flushed_with_its_file() {
    use std::io::{Error, ErrorKind};
    // Windows' answers over a share: ERROR_INVALID_FUNCTION and ERROR_NOT_SUPPORTED. Others are failures.
    for (code, unsupported) in [(1, true), (50, true), (5, false), (59, false), (112, false)] {
        assert_eq!(disk::folder_flush_unsupported(&Error::from_raw_os_error(code), true), unsupported, "os error {code}");
    }
    assert!(!disk::folder_flush_unsupported(&Error::from_raw_os_error(1), false), "another system's error 1 is something else");
    assert!(disk::folder_flush_unsupported(&ErrorKind::Unsupported.into(), false));

    let d = TempDir::new("settle");
    let drive = ecad_store::dev::drive::Drive::at(&d.0);
    let p = d.path("p.ecadproj");
    std::fs::write(&p, b"new").unwrap();
    drive.has_no_folder_flush();
    disk::settle_entry(&p).unwrap();
    assert!(disk::settle_entry(&d.path("missing")).is_err(), "the file itself is still flushed");
    drive.go();
    assert!(disk::settle_entry(&p).is_err());
}

#[test]
fn a_lock_lost_with_its_drive_is_noticed_and_the_next_holders_is_left_alone() {
    let d = TempDir::new("lost-lock");
    let p = d.path("p.ecadproj");
    let drive = ecad_store::dev::drive::Drive::at(&d.0);
    let (first, _) = acquired(&p, "first");
    assert!(first.held());
    drive.go();
    assert!(!first.held());
    assert!(WriterLock::try_acquire(&p, "second").is_err(), "nothing can be reached");
    drive.back();
    assert!(!first.held(), "it stays lost");
    let (second, _) = acquired(&p, "second");
    drop(first);
    assert!(second.held() && disk::lock_path(&p).exists());
    assert!(matches!(WriterLock::try_acquire(&p, "third").unwrap(), LockAttempt::HeldByOther { .. }));
}

#[test]
fn a_lock_file_deleted_and_made_again_by_another_session_is_not_this_ones() {
    let d = TempDir::new("other-lock");
    let p = d.path("p.ecadproj");
    let (first, _) = acquired(&p, "first");
    if std::fs::remove_file(disk::lock_path(&p)).is_err() || disk::lock_path(&p).exists() {
        return; // Windows keeps a file that is open.
    }
    let (second, _) = acquired(&p, "second");
    assert!(!first.held());
    drop(first);
    assert!(second.held());
}

#[test]
fn transient_failures_are_retried_on_windows_only_and_a_bounded_number_of_times() {
    for (code, transient) in [(32, true), (33, true), (5, true), (2, false)] {
        let mut tries = 0;
        let start = std::time::Instant::now();
        let r: std::io::Result<()> = disk::retry_transient(|| {
            tries += 1;
            Err(std::io::Error::from_raw_os_error(code))
        });
        assert!(r.is_err());
        let expected = if cfg!(windows) && transient { disk::TRANSIENT_ATTEMPTS } else { 1 };
        assert_eq!(tries, expected, "os error {code}");
        assert!(start.elapsed() < std::time::Duration::from_secs(2), "bounded");
    }
    // A failure that clears up is retried until it succeeds (on Windows).
    let mut tries = 0;
    let r = disk::retry_transient(|| {
        tries += 1;
        if tries < 3 { Err(std::io::Error::from_raw_os_error(32)) } else { Ok(tries) }
    });
    if cfg!(windows) {
        assert_eq!(r.unwrap(), 3);
    } else {
        assert!(r.is_err());
    }
}

/// Windows only: another program holding the target open without letting it be deleted (as a
/// virus scanner or indexer may, briefly) delays the replacement instead of failing it. Elsewhere
/// an open file never stops a rename.
#[cfg(windows)]
#[test]
fn a_replacement_waits_for_a_program_that_briefly_holds_the_target() {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let d = TempDir::new("sharing");
    let target = d.path("p.ecadproj");
    std::fs::write(&target, b"old").unwrap();
    let hold = || std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&target).unwrap();
    // Released after 150 ms: the replacement succeeds.
    let held = hold();
    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(150));
        drop(held);
    });
    let temp = disk::temp_path(&target);
    disk::write_new_file(&temp, b"new").unwrap();
    disk::replace(&temp, &target).unwrap();
    release.join().unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"new");
    // Held throughout: it fails after a bounded wait, and nothing changes.
    let held = hold();
    let temp = disk::temp_path(&target);
    disk::write_new_file(&temp, b"newer").unwrap();
    let start = std::time::Instant::now();
    assert!(disk::replace(&temp, &target).is_err());
    assert!(start.elapsed() < std::time::Duration::from_secs(2), "bounded");
    assert!(disk::remove_file(&target).is_err(), "removal is refused too");
    drop(held);
    assert_eq!(std::fs::read(&target).unwrap(), b"new");
    disk::remove_file(&temp).unwrap();
}

/// Run by the killed-writer tests in a child process: take the lock named by
/// `ECAD_LOCK_CHILD`, say so, and wait to be killed.
#[test]
#[ignore = "run by a_killed_writer_releases_its_lock and another_process_is_told_who_holds_the_lock_where_the_system_shows_it in a child process"]
fn child_holds_lock_until_killed() {
    let Some(project) = std::env::var_os("ECAD_TEST_CHILD").and(std::env::var_os("ECAD_LOCK_CHILD")) else { return };
    let (_lock, _) = acquired(Path::new(&project), &format!("pid {} (child)", std::process::id()));
    println!("LOCKED");
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

/// Start a child process holding the lock on `project`; returns it once it has the lock, with the
/// record it wrote.
fn child_holding_lock(project: &Path) -> (std::process::Child, String) {
    use std::io::BufRead;
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "disk_contracts::child_holds_lock_until_killed", "--nocapture", "--test-threads=1"])
        .env("ECAD_TEST_CHILD", "1")
        .env("ECAD_LOCK_CHILD", project)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = std::io::BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !line.contains("LOCKED") {
        line.clear();
        assert!(out.read_line(&mut line).unwrap() > 0, "the child ended before locking");
    }
    let record = format!("pid {} (child)", child.id());
    (child, record)
}

#[test]
fn a_killed_writer_releases_its_lock() {
    let d = TempDir::new("crash");
    let p = d.path("p.ecadproj");
    let (mut child, child_record) = child_holding_lock(&p);
    assert!(matches!(WriterLock::try_acquire(&p, "parent").unwrap(), LockAttempt::HeldByOther { .. }), "the child's lock was not respected");
    // A crash: the process is killed without releasing anything.
    child.kill().unwrap();
    child.wait().unwrap();
    // Windows releases a killed process's locks a little later (review R-M3), so poll briefly.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    let leftover = loop {
        match WriterLock::try_acquire(&p, "parent").unwrap() {
            LockAttempt::Acquired { leftover, .. } => break leftover,
            LockAttempt::HeldByOther { .. } if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            LockAttempt::HeldByOther { holder } => panic!("still locked 2 s after the kill: {holder:?}"),
        }
    };
    assert_eq!(leftover.as_deref(), Some(child_record.as_str()), "no lockout; the leftover is reported");
}

#[test]
fn another_process_is_told_who_holds_the_lock_where_the_system_shows_it() {
    let d = TempDir::new("holder-process");
    let p = d.path("p.ecadproj");
    let (mut child, child_record) = child_holding_lock(&p);
    let attempt = WriterLock::try_acquire(&p, "parent").unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    match attempt {
        LockAttempt::HeldByOther { holder } => assert_eq!(holder.as_deref(), expected_holder(&child_record)),
        LockAttempt::Acquired { .. } => panic!("the child's lock was not respected"),
    }
}

#[test]
fn one_path_rule_reads_dots_either_separator_and_existing_folders_alike() {
    let t = TempDir::new("same-path");
    let (folder, unborn) = (t.path("Project"), t.path("Project").join("release").join("Rev A"));
    std::fs::create_dir_all(&folder).unwrap();
    // Not on disk yet: compared by spelling, `.` and `..` read.
    assert!(disk::same_path(&unborn, &folder.join("release").join("x").join("..").join(".").join("Rev A")));
    assert!(disk::same_or_below(&unborn, &folder));
    assert!(!disk::same_or_below(&folder, &unborn));
    // On disk: compared by canonical path.
    assert!(disk::same_path(&folder, &t.path("Project").join("..").join("Project")));
    assert!(!disk::same_path(&folder, &t.path("Other")));
    if cfg!(any(windows, target_os = "macos")) {
        assert!(disk::same_path(&unborn, &t.path("PROJECT").join("Release").join("rev a")));
    }
    if cfg!(windows) {
        let slashed = std::path::PathBuf::from(unborn.to_string_lossy().replace('\\', "/"));
        assert!(disk::same_path(&unborn, &slashed));
    }
}

#[test]
fn times_read_as_utc_dates_including_leap_days_and_the_far_future() {
    for (secs, want) in [
        (0, "1970-01-01 00:00:00 UTC"),
        (951_825_600, "2000-02-29 12:00:00 UTC"),
        (1_798_761_599, "2026-12-31 23:59:59 UTC"),
        (u64::MAX, "time unknown"),
    ] {
        assert_eq!(disk::utc(secs), want, "{secs}");
    }
}

/// A rule holds for every way a file is opened, an inner rule opens nothing an outer one shuts, and all are gone afterwards.
#[test]
fn a_rule_is_asked_before_a_file_is_opened() {
    use ecad_store::limit::{Access, Rule, own, within};
    let d = TempDir::new("limit");
    let (open, shut) = (d.path("open.txt"), d.path("shut.txt"));
    for p in [&open, &shut] {
        std::fs::write(p, b"x").unwrap();
    }
    let only = |name: &'static str| -> Rule {
        std::rc::Rc::new(move |p: &Path, _: Access| if p.ends_with(name) { Ok(()) } else { Err(std::io::ErrorKind::PermissionDenied.into()) })
    };
    let refused = |r: std::io::Result<()>| assert_eq!(r.unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
    within(only("open.txt"), || {
        disk::read_all(&open, 10).unwrap();
        refused(disk::read_all(&shut, 10).map(drop));
        refused(disk::read_up_to(&shut, 10).map(drop));
        refused(disk::write_replacing(&shut, b"y"));
        refused(disk::write_new_file(&d.path("new.txt"), b"y"));
        assert!(!disk::is_file(&shut) && disk::is_file(&open));
        assert!(WriterLock::try_acquire(&shut, "pid 1").is_err());
        within(only("shut.txt"), || refused(disk::read_all(&shut, 10).map(drop)));
        assert_eq!(own(|| disk::read_all(&shut, 10)).unwrap(), b"x");
        refused(disk::read_all(&shut, 10).map(drop));
    });
    assert_eq!(disk::read_all(&shut, 10).unwrap(), b"x");
    assert!(!d.path("new.txt").exists());
}
