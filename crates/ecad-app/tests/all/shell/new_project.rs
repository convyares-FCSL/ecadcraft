//! A new project nobody has changed leaves no file, and the first change makes it. (See `docs/user/saving.md`, "A new project".)
//! Each test runs in a process of its own: it has a settings folder and a folder for new projects of its own, and the first host a
//! process installs stays.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::canvas::mouse::{doc, harness_with};
use crate::shell::on_the_demo::H;
use ecad_app::shell::host::Host;
use ecad_app::shell::status_bar::SaveState;
use ecad_engine::cables::views::Settings;
use serde_json::json;

/// Run the ignored test `name` of this module in a process of its own.
fn in_child(name: &str) {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .env("ECAD_TEST_CHILD", "1")
        .args(["--exact", &format!("shell::new_project::{name}"), "--ignored", "--nocapture", "--test-threads=1"])
        .output()
        .unwrap();
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && text.contains("1 passed"), "child failed:\n{text}");
}

/// The folder for new projects, which is not there yet, with ECAD's settings folder beside it; `None` unless run as a child.
fn folder(tag: &str) -> Option<(tempfile::TempDir, PathBuf)> {
    std::env::var_os("ECAD_TEST_CHILD")?;
    let dir = tempfile::Builder::new().prefix(tag).tempdir().unwrap();
    let mine = dir.path().join("projects");
    let settings = Settings::at(dir.path().join("settings"));
    ecad_app::shell::host::install(Host { settings, default_folder: mine.display().to_string(), ..Host::default() });
    Some((dir, mine))
}

/// A start of the program. Boxed: a test here has many, and each is large on the stack.
fn window() -> Box<H> {
    let mut h = Box::new(harness_with(None));
    h.state_mut().close_project();
    h.run_steps(4);
    h
}

/// A start of the program after one that ended without closing.
fn window_as_started() -> Box<H> {
    let mut h = Box::new(harness_with(None));
    h.run_steps(4);
    h
}

/// New project, its dialog answered as it stands.
fn new_as_offered(h: &mut H) {
    h.state_mut().ask_new_project();
    h.run_steps(2);
    h.state_mut().create_new_project();
    h.run_steps(6);
    assert!(h.state().project_open() && h.state().notice().is_none(), "{:?}", h.state().notice());
}

fn files(folder: &Path) -> Vec<String> {
    let all = std::fs::read_dir(folder).map(|d| d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect());
    let mut all: Vec<String> = all.unwrap_or_default();
    all.sort();
    all
}

fn wire(h: &mut H, y: f64) {
    h.state_mut().cad.run("wire", json!({"points": [[0, y], [40, y]], "join": false})).unwrap();
}

fn saved(h: &mut H) -> PathBuf {
    let end = Instant::now() + Duration::from_secs(60);
    while h.state_mut().save_state() != SaveState::Saved {
        assert!(Instant::now() < end, "{:?}", h.state_mut().save_state());
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
    h.state_mut().status().unwrap().file.path.unwrap().into()
}

#[test]
fn a_new_project_nobody_changed_leaves_no_file() {
    in_child("child_unchanged");
}

#[test]
#[ignore = "run by a_new_project_nobody_changed_leaves_no_file in a child process"]
fn child_unchanged() {
    let Some((dir, mine)) = folder("ecad-new-unchanged") else { return };
    let recovery = dir.path().join("settings").join("recovery");
    // Closed, and then ended without closing.
    for closes in [true, false] {
        let mut h = window();
        new_as_offered(&mut h);
        assert_eq!(h.state_mut().save_state(), SaveState::Unchanged);
        assert_eq!(h.state_mut().save_state().shown(), "No file yet");
        assert!(h.state_mut().save_state().sentence().contains("at the first change"));
        if closes {
            h.state_mut().ask_to_close();
            h.run_steps(4);
            assert!(!h.state().project_open(), "nothing to ask");
        }
        drop(h);
        assert_eq!((files(&mine), files(&recovery)), (vec![], vec![]), "closes: {closes}");
        assert!(!mine.exists(), "nor the folder");
    }
    let mut h = window();
    assert!(!h.state().project_open() && h.state().home_shown() && h.state().shell.views.recent.is_empty());
    // One that was given a name has its file at once.
    h.state_mut().ask_new_project();
    h.state_mut().shell.home.new.as_mut().unwrap().name = "Pump".into();
    h.state_mut().create_new_project();
    assert_eq!(h.state_mut().status().unwrap().file.path.map(PathBuf::from), Some(mine.join("Pump.ecadproj")));
}

#[test]
fn the_first_change_makes_the_file_and_no_other_is_replaced() {
    in_child("child_first_change");
}

#[test]
#[ignore = "run by the_first_change_makes_the_file_and_no_other_is_replaced in a child process"]
fn child_first_change() {
    let Some((_dir, mine)) = folder("ecad-new-changed") else { return };
    let (mut a, mut b) = (window(), window());
    new_as_offered(&mut a);
    new_as_offered(&mut b);
    // The name is taken after both were made.
    std::fs::create_dir_all(&mine).unwrap();
    std::fs::write(mine.join("Untitled.ecadproj"), b"somebody else's").unwrap();
    wire(&mut a, 40.0);
    wire(&mut b, 50.0);
    // Both files are made at the same time.
    let end = Instant::now() + Duration::from_secs(60);
    while [&mut a, &mut b].into_iter().any(|h| h.state_mut().status().unwrap().file.path.is_none()) {
        assert!(Instant::now() < end);
        a.run_steps(1);
        b.run_steps(1);
    }
    let mut paths = [saved(&mut a), saved(&mut b)];
    let docs = [doc(&mut a), doc(&mut b)];
    assert!(docs[0] != docs[1]);
    for ((h, path), was) in [a, b].into_iter().zip(&paths).zip(&docs) {
        drop(h);
        let mut h = window();
        h.state_mut().open_project(&path.display().to_string()).unwrap();
        assert!(doc(&mut h) == *was, "{path:?} has its own project");
    }
    paths.sort();
    assert_eq!(paths, [mine.join("Untitled 2.ecadproj"), mine.join("Untitled 3.ecadproj")]);
    assert_eq!(std::fs::read(mine.join("Untitled.ecadproj")).unwrap(), b"somebody else's");
    let left: Vec<String> = files(&mine).into_iter().filter(|n| n.contains("tmp")).collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_first_change_is_kept_when_the_program_ends_at_once() {
    in_child("child_ends_at_once");
}

#[test]
#[ignore = "run by a_first_change_is_kept_when_the_program_ends_at_once in a child process"]
fn child_ends_at_once() {
    let Some((_dir, mine)) = folder("ecad-new-ends") else { return };
    // Killed before a frame has passed: the next start brings it back, and it has a file.
    let mut h = window();
    new_as_offered(&mut h);
    wire(&mut h, 40.0);
    let was = doc(&mut h);
    drop(h);
    assert!(files(&mine).is_empty(), "the file was not there yet");
    let mut h = window_as_started();
    assert!(doc(&mut h) == was);
    assert_eq!(saved(&mut h), mine.join("Untitled.ecadproj"));
    h.state_mut().close_project();
    drop(h);
    // Closed before a frame has passed: closing makes the file, and waits for it.
    let mut h = window();
    new_as_offered(&mut h);
    wire(&mut h, 60.0);
    let was = doc(&mut h);
    h.state_mut().ask_to_close();
    let end = Instant::now() + Duration::from_secs(60);
    while h.state().project_open() {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
    drop(h);
    let mut h = window();
    h.state_mut().open_project(&mine.join("Untitled 2.ecadproj").display().to_string()).unwrap();
    assert!(doc(&mut h) == was);
    h.state_mut().close_project();
    drop(h);
    // A picture is in no journal: the file is there when the command answers.
    let mut h = window();
    new_as_offered(&mut h);
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/images/guides/drawing-prompt.png");
    h.state_mut().cad.run("addimage", json!({"path": picture.display().to_string()})).unwrap();
    let was = doc(&mut h);
    drop(h);
    let mut h = window();
    h.state_mut().open_project(&mine.join("Untitled 3.ecadproj").display().to_string()).unwrap();
    assert!(doc(&mut h) == was);
    h.state_mut().close_project();
    drop(h);
    // A branch made straight after the change needs the file, and has it.
    let mut h = window();
    new_as_offered(&mut h);
    wire(&mut h, 80.0);
    h.state_mut().cad.run("branch", json!({"name": "Trial"})).unwrap();
    assert!(mine.join("Untitled 4.ecadproj").is_file());
}

#[test]
fn a_file_that_cannot_be_made_is_tried_again_and_nothing_is_lost() {
    in_child("child_cannot_be_made");
}

#[test]
#[ignore = "run by a_file_that_cannot_be_made_is_tried_again_and_nothing_is_lost in a child process"]
fn child_cannot_be_made() {
    let Some((_dir, mine)) = folder("ecad-new-cannot") else { return };
    // Something else has the folder's name.
    std::fs::write(&mine, b"a file").unwrap();
    let mut h = window();
    new_as_offered(&mut h);
    wire(&mut h, 40.0);
    h.run_steps(4);
    let end = Instant::now() + Duration::from_secs(60);
    while h.state_mut().save_state() == SaveState::Saving && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
    assert_eq!(h.state_mut().save_state(), SaveState::NoFile, "its changes are in the settings folder");
    assert!(h.state().notice().is_none(), "nothing to answer");
    std::fs::remove_file(&mine).unwrap();
    wire(&mut h, 50.0);
    let was = doc(&mut h);
    let path = saved(&mut h);
    assert_eq!(path, mine.join("Untitled.ecadproj"));
    drop(h);
    let mut h = window();
    h.state_mut().open_project(&path.display().to_string()).unwrap();
    assert!(doc(&mut h) == was);
}
