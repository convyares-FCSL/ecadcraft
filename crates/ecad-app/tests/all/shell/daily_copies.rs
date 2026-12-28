//! A project is copied on the days it is opened, and a file that cannot be read offers the copies.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::canvas::mouse::{Deltas, harness_with, shot};
use crate::common::ById;
use ecad_app::settings::{Section, projects};
use ecad_app::shell::app::App;
use ecad_app::shell::copies::OFFERED;
use ecad_app::shell::host::Host;
use ecad_engine::copies::{copies_of, day_of};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, App>;

const LONG: Duration = Duration::from_secs(60);
const DAY_MS: u64 = 24 * 60 * 60 * 1000;
/// The computer's clock.
static NOW: AtomicU64 = AtomicU64::new(1_900_000_000_000);

fn app(copies: &Path) -> (H, Deltas) {
    let deltas = Deltas::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().close_project();
    h.state_mut().shell.state.copies_folder = copies.display().to_string();
    h.run_steps(4);
    (h, deltas)
}

/// A picture of the window, when `ECAD_TESTER_SHOTS` names a folder.
fn picture(h: &H, deltas: &Deltas, name: &str) {
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS") {
        shot(h, deltas, &Path::new(&dir).join(name));
    }
}

/// The person's folder with a project in it, and the folder of the copies.
fn folders(tag: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    // Before any app is made: the first host stays.
    ecad_app::shell::host::install(Host { now_ms: || NOW.load(Ordering::Relaxed), ..Host::default() });
    let dir = tempfile::Builder::new().prefix(tag).tempdir().unwrap();
    let mine = dir.path().join("mine");
    std::fs::create_dir_all(&mine).unwrap();
    let path = mine.join("Panel A.ecadproj");
    std::fs::rename(crate::checks::ui::demo_file(dir.path()), &path).unwrap();
    let copies = dir.path().join("copies");
    (dir, path, copies)
}

fn open(h: &mut H, path: &Path) {
    h.state_mut().open_project_in_background(&path.display().to_string());
    h.state_mut().wait_opened(LONG);
    h.run_steps(4);
}

fn copied(h: &mut H) {
    let p = h.state().project().unwrap().clone();
    p.settle_daily_copy(&mut h.state_mut().cad.session, LONG).unwrap();
}

/// In a process of its own: the first host a process installs stays, and this test sets the computer's clock through it.
#[test]
fn a_project_opened_is_copied_and_the_copy_opens_in_place_of_a_file_that_cannot_be_read() {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .env("ECAD_TEST_CHILD", "1")
        .args(["--exact", "shell::daily_copies::child_copies_on_two_days", "--ignored", "--nocapture", "--test-threads=1"])
        .output()
        .unwrap();
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && text.contains("1 passed"), "child failed:\n{text}");
}

#[test]
#[ignore = "run by a_project_opened_is_copied_and_the_copy_opens_in_place_of_a_file_that_cannot_be_read in a child process"]
fn child_copies_on_two_days() {
    // Only as a child of its test, which sets `ECAD_TEST_CHILD`; run directly, it does nothing.
    if std::env::var_os("ECAD_TEST_CHILD").is_none() {
        return;
    }
    let (_dir, path, copies) = folders("ecad-daily");
    let (mut h, deltas) = app(&copies);
    let mut made = Vec::new();
    for _ in 0..2 {
        open(&mut h, &path);
        assert!(h.state().project_open());
        copied(&mut h);
        made.push(day_of(NOW.load(Ordering::Relaxed)));
        h.state_mut().close_project();
        h.run_steps(4);
        NOW.fetch_add(DAY_MS, Ordering::Relaxed);
    }
    let days: Vec<String> = copies_of(&copies, &path).into_iter().map(|c| c.day).collect();
    assert_eq!(days, [made[1].clone(), made[0].clone()]);

    std::fs::write(&path, vec![0u8; 9000]).unwrap();
    open(&mut h, &path);
    assert!(!h.state().project_open());
    assert!(h.query_all_by_label("Panel A.ecadproj cannot be read").next().is_some());
    for day in &made {
        assert!(h.query_by_id(&format!("{OFFERED}{day}")).is_some(), "{day} is offered");
    }
    picture(&h, &deltas, "daily-copies-offer.png");
    h.get_by_id(&format!("{OFFERED}{}", made[0])).click();
    h.run_steps(4);
    h.state_mut().wait_opened(LONG);
    h.run_steps(4);
    assert!(h.state().project_open());
    assert!(std::fs::read(&path).unwrap() == vec![0u8; 9000], "the damaged file is as it was");
    let beside = path.with_file_name(format!("Panel A (copy of {}).ecadproj", made[0]));
    assert!(beside.is_file());
    let p = h.state().project().unwrap().clone();
    let own = p.read(&mut h.state_mut().cad.session, |p, _| p.path.clone()).unwrap().unwrap();
    assert_eq!(Path::new(&own), beside);
}

/// A file with no copies says only why it did not open.
#[test]
fn a_file_with_no_copies_says_why_as_before() {
    let (_dir, path, copies) = folders("ecad-daily-none");
    let (mut h, _) = app(&copies);
    std::fs::write(&path, vec![0u8; 9000]).unwrap();
    open(&mut h, &path);
    assert_eq!(h.query_all_by_label("Panel A.ecadproj cannot be read").count(), 0);
    assert!(h.query_by_id("OK").is_some());
}

#[test]
fn settings_has_the_days_kept_and_the_folder_of_the_copies() {
    let (_dir, _, copies) = folders("ecad-daily-settings");
    let (mut h, deltas) = app(&copies);
    assert_eq!(h.state().shell.state.copies_kept, 7);
    h.state_mut().open_settings(Section::Projects);
    h.run_steps(4);
    h.get_by_id(projects::COPIES_FOLDER);
    picture(&h, &deltas, "daily-copies-settings.png");
    h.get_by_id(projects::OWN_FOLDER).click();
    h.run_steps(4);
    assert_eq!(h.state().shell.state.copies_folder, "");
    assert!(h.query_by_id(projects::OWN_FOLDER).is_none());
    let stored = h.state().shell.state.to_stored();
    assert!(stored.contains("copies_kept"), "kept for this computer");
}
