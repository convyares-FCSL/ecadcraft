//! "The save state" and "When the file cannot be written" in `docs/user/saving.md`, in the window on the demo project:
//! work goes into the file while frames are drawn, the bottom bar shows how it is kept, Ctrl+S says it and writes
//! nothing, and a file that cannot be written opens no dialog. Pictures are written when `ECAD_TESTER_SHOTS` names a
//! folder and a wgpu adapter exists; they are never committed.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ecad_app::shell::app::{App, DialogKind};
use ecad_app::shell::status_bar::{SAVE_STATE, SaveState};
use ecad_store::dev::drive::{Drive, Held};
use eframe::egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::canvas::mouse::{Deltas, doc, shot};
use crate::common::{self, Opts};

type H = Harness<'static, App>;

fn picture(h: &H, deltas: &Deltas, name: &str) {
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from)
        && shot(h, deltas, &dir.join(name)).is_none()
    {
        eprintln!("no wgpu adapter: {name} skipped");
    }
}

/// The window as a person has it.
fn window(deltas: Option<Deltas>) -> H {
    common::harness(Opts::new().size(1920.0, 1080.0).deltas(deltas))
}

/// Frames until the state is `want`, as the window draws them.
fn frames_until(h: &mut H, want: fn(&SaveState) -> bool) -> SaveState {
    let start = Instant::now();
    loop {
        h.run_steps(1);
        let state = h.state_mut().save_state();
        if want(&state) || start.elapsed() > Duration::from_secs(60) {
            return state;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn wire(h: &mut H, y: f64) {
    h.state_mut().cad.run("wire", json!({"points": [[0, y], [30, y]], "join": false})).unwrap();
    h.run_steps(2);
}

/// Whether the bottom bar says `text`.
fn says(h: &H, text: &str) -> bool {
    h.query_all_by_label(text).count() > 0
}

fn ctrl_s(h: &mut H) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    h.run_steps(3);
}

#[test]
fn the_bar_shows_how_the_work_is_kept_and_ctrl_s_says_it() {
    let tmp = tempfile::Builder::new().prefix("ecad-saving-ui-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas: Deltas = Arc::default();
    let mut h = window(Some(deltas.clone()));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    assert!(h.query_all_by_label("Undo (Ctrl+Z)").count() > 0 && h.query_all_by_label("Save (Ctrl+S)").count() == 0, "no Save button");

    let made = Instant::now();
    wire(&mut h, 200.0);
    assert_eq!(h.state_mut().save_state(), SaveState::Saving);
    picture(&h, &deltas, "saving-writing.png");
    // Ctrl+S writes nothing and does not hurry the file.
    let before = std::fs::read(&path).unwrap();
    ctrl_s(&mut h);
    assert!(says(&h, "All changes are saved."));
    // On a computer so slow that the write was due meanwhile, this says nothing.
    if made.elapsed() < ecad_engine::project::autosave::IDLE_AFTER {
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
    assert_eq!(frames_until(&mut h, |s| *s == SaveState::Saved), SaveState::Saved, "written by itself");
    assert_ne!(std::fs::read(&path).unwrap(), before);
    picture(&h, &deltas, "saving-saved.png");

    // The file is moved away: work goes on, no dialog, and the bar says it.
    let away = Path::new(&path).with_extension("moved");
    std::fs::rename(&path, &away).unwrap();
    wire(&mut h, 210.0);
    let state = frames_until(&mut h, |s| matches!(s, SaveState::NotWritten(_)));
    assert!(matches!(state, SaveState::NotWritten(_)), "{state:?}");
    assert!(h.state().notice().is_none() && h.state().dialog().is_none(), "nothing to answer");
    ctrl_s(&mut h);
    let said = state.sentence();
    assert!(says(&h, &said));
    picture(&h, &deltas, "saving-cannot-write.png");
    // The state offers the way on.
    let pill = format!("{SAVE_STATE}: {}", state.shown());
    h.get_by_label(&pill).click();
    h.run_steps(3);
    assert!(matches!(h.state().dialog(), Some((DialogKind::SaveAs, ..))));
    h.state_mut().cancel_dialog();
    // Put back, it is written again by itself.
    std::fs::rename(&away, &path).unwrap();
    assert_eq!(frames_until(&mut h, |s| *s == SaveState::Saved), SaveState::Saved);
}

/// A new project that is given a name has its file from the start; a name that is taken gets a number, and no file is replaced.
#[test]
fn a_new_project_gets_a_file_and_never_replaces_one() {
    let tmp = tempfile::Builder::new().prefix("ecad-saving-new-").tempdir().unwrap();
    let taken = tmp.path().join("Panel.ecadproj");
    std::fs::write(&taken, b"mine").unwrap();
    let mut h = window(None);
    h.state_mut().ask_new_project();
    let d = h.state_mut().shell.home.new.as_mut().unwrap();
    d.name = "Panel".into();
    d.folder = tmp.path().display().to_string();
    h.state_mut().create_new_project();
    h.run_steps(3);
    let t = h.state_mut();
    assert!(t.notice().is_none(), "{:?}", t.notice());
    let file = t.status().unwrap().file.path.unwrap();
    assert_eq!(Path::new(&file).file_name().unwrap(), "Panel 2.ecadproj");
    assert_eq!(std::fs::read(&taken).unwrap(), b"mine");
    t.close_project();
    assert!(!t.project_open());
}

/// New project offers the folder set in Settings. One that is gone is not made: New project asks for a folder.
#[test]
fn a_new_project_goes_in_the_folder_set_in_settings_and_asks_when_it_is_gone() {
    use crate::common::ById;
    use egui_kittest::kittest::NodeT;
    let tmp = tempfile::Builder::new().prefix("ecad-saving-folder-").tempdir().unwrap();
    let chosen = tmp.path().join("jobs");
    std::fs::create_dir_all(&chosen).unwrap();
    let mut h = window(None);
    h.state_mut().shell.state.projects_folder = chosen.display().to_string();
    h.state_mut().ask_new_project();
    h.run_steps(3);
    h.get_by_id("Create").click();
    h.run_steps(6);
    // As the dialog stood: the first change makes the file.
    wire(&mut h, 200.0);
    assert_eq!(frames_until(&mut h, |s| *s == SaveState::Saved), SaveState::Saved);
    let file = h.state_mut().status().unwrap().file.path.unwrap();
    assert_eq!(Path::new(&file).parent().unwrap(), chosen);
    h.state_mut().close_project();
    h.run_steps(3);

    std::fs::remove_dir_all(&chosen).unwrap();
    h.state_mut().ask_new_project();
    h.run_steps(3);
    assert!(h.get_by_id("Create").accesskit_node().is_disabled(), "a folder is asked for");
    assert!(h.query_all_by_label_contains("The folder for new projects is not there now").next().is_some());
    h.state_mut().shell.home.new.as_mut().unwrap().folder = tmp.path().display().to_string();
    h.run_steps(3);
    h.get_by_id("Create").click();
    h.run_steps(6);
    let file = h.state_mut().status().unwrap().file.path.unwrap();
    assert_eq!(Path::new(&file).parent().unwrap(), tmp.path());
    assert!(!chosen.exists());
}

/// History ▸ Back to the start of this session: one step that undo takes back.
#[test]
fn history_takes_the_project_back_to_where_the_session_started() {
    let tmp = tempfile::Builder::new().prefix("ecad-saving-start-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas: Deltas = Arc::default();
    let mut h = window(Some(deltas.clone()));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let start = doc(&mut h);
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::History);
    const BACK: &str = "Back to the start of this session";
    assert!(h.query_by_label(BACK).is_none(), "nothing has changed yet");
    wire(&mut h, 200.0);
    wire(&mut h, 210.0);
    let live = doc(&mut h);
    picture(&h, &deltas, "saving-history.png");
    crate::pages::project_panel::click(&mut h, BACK);
    crate::pages::project_panel::click(&mut h, "ecad.restore.ok");
    let back = doc(&mut h);
    assert_eq!((back.routes(), back.wires()), (start.routes(), start.wires()));
    h.state_mut().submit_command("u");
    assert_eq!(doc(&mut h), live);
}

/// The demo project open in a window that does not wait for a Save As, and a drive for its new files.
fn beside_the_drawing(tmp: &Path, deltas: Option<Deltas>) -> (H, Drive, String) {
    let path = crate::checks::ui::demo_file(tmp);
    let work = tmp.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let drive = Drive::at(&work);
    let mut h = window(deltas);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.state_mut().builds_inline = false;
    h.run_steps(3);
    (h, drive, path)
}

/// Save As with the path typed.
fn save_as(h: &mut H, path: &str) {
    h.state_mut().request_save_as();
    h.run_steps(2);
    assert!(matches!(h.state().dialog(), Some((DialogKind::SaveAs, ..))));
    h.state_mut().set_dialog_path(path);
    h.state_mut().confirm_dialog();
    h.run_steps(3);
}

fn file(h: &mut H) -> String {
    h.state_mut().status().unwrap().file.path.unwrap()
}

fn routes(path: &str) -> usize {
    ecad_file::disk::DiskProject::open(Path::new(path), 1, "test").unwrap().ledger.document().routes().len()
}

/// Frames until `what` holds.
fn wait_for(h: &mut H, what: fn(&mut H) -> bool) {
    let start = Instant::now();
    while !what(h) {
        assert!(start.elapsed() < Duration::from_secs(300), "it never came");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
}

/// Drawing goes on while the new file is made; the bar says so, and then that it is saved.
#[test]
fn save_as_goes_on_beside_the_drawing_and_the_bar_says_it() {
    let tmp = tempfile::Builder::new().prefix("ecad-save-as-ui-").tempdir().unwrap();
    let deltas: Deltas = Arc::default();
    let (mut h, drive, old) = beside_the_drawing(tmp.path(), Some(deltas.clone()));
    let before = std::fs::read(&old).unwrap();
    let new = tmp.path().join("work").join("Panel B.ecadproj").display().to_string();
    let hold = drive.hold(Held::NewFiles);
    save_as(&mut h, &new);
    assert!(h.state().dialog().is_none() && h.state().notice().is_none());
    assert_eq!(h.state_mut().save_state(), SaveState::Copying("Panel B".into()));
    let count = doc(&mut h).routes().len();
    wire(&mut h, 200.0);
    wire(&mut h, 210.0);
    assert_eq!(doc(&mut h).routes().len(), count + 2, "the window draws meanwhile");
    assert!(h.query_all_by_label_contains("Copying to Panel B…").next().is_some());
    assert_eq!(file(&mut h), old);
    assert!(!Path::new(&new).exists());
    picture(&h, &deltas, "save-as-copying.png");
    drop(hold);
    wait_for(&mut h, |h| says(h, "Saved as Panel B"));
    picture(&h, &deltas, "save-as-saved.png");
    assert_eq!(file(&mut h), new);
    assert!(h.state().cad.session.log.iter().any(|l| l.starts_with("Saved to ") && l.contains("Panel B.ecadproj")));
    assert_eq!(frames_until(&mut h, |s| *s == SaveState::Saved), SaveState::Saved);
    h.state_mut().ask_to_close();
    wait_for(&mut h, |h| !h.state().project_open());
    assert_eq!(routes(&new), count + 2);
    assert_eq!(std::fs::read(&old).unwrap(), before);
}

/// One that fails says why and in which file the person still is, and closes nothing.
#[test]
fn a_save_as_that_fails_says_why_and_stays_in_the_old_file() {
    let tmp = tempfile::Builder::new().prefix("ecad-save-as-full-").tempdir().unwrap();
    let deltas: Deltas = Arc::default();
    let (mut h, drive, old) = beside_the_drawing(tmp.path(), Some(deltas.clone()));
    let new = tmp.path().join("work").join("Panel B.ecadproj").display().to_string();
    let hold = drive.hold(Held::NewFiles);
    save_as(&mut h, &new);
    wire(&mut h, 200.0);
    let count = doc(&mut h).routes().len();
    // A close that waits for the copy is called off.
    h.state_mut().ask_to_close();
    h.run_steps(3);
    drive.is_full(true);
    drop(hold);
    wait_for(&mut h, |h| h.state().notice().is_some());
    h.run_steps(3);
    picture(&h, &deltas, "save-as-failed.png");
    let said = h.state().notice().unwrap().to_string();
    assert!(said.starts_with("Save As did not work: ") && said.contains("You are still in demo, with every change."), "{said}");
    assert!(h.state().project_open());
    assert_eq!(file(&mut h), old);
    assert_eq!(std::fs::read_dir(tmp.path().join("work")).unwrap().count(), 0, "nothing half made");
    drive.is_full(false);
    assert_eq!(frames_until(&mut h, |s| *s == SaveState::Saved), SaveState::Saved);
    h.state_mut().close_project();
    assert_eq!(routes(&old), count);
}

/// A close and a second Save As wait for the one under way, and the window says for what.
#[test]
fn a_close_and_a_second_save_as_wait_for_the_copy() {
    let tmp = tempfile::Builder::new().prefix("ecad-save-as-wait-").tempdir().unwrap();
    let deltas: Deltas = Arc::default();
    let (mut h, drive, _) = beside_the_drawing(tmp.path(), Some(deltas.clone()));
    let at = |name: &str| tmp.path().join("work").join(name).display().to_string();
    // What the dialog says, not the bar.
    let waits = |h: &H, then: &str| h.query_all_by_label_contains(then).next().is_some() && h.query_by_label("Cancel").is_some();
    let hold = drive.hold(Held::NewFiles);
    save_as(&mut h, &at("Two.ecadproj"));
    h.state_mut().request_save_as();
    h.run_steps(3);
    assert!(h.state().dialog().is_none() && waits(&h, "Save As opens again as soon as the copy is made."));
    picture(&h, &deltas, "save-as-second-waits.png");
    drop(hold);
    wait_for(&mut h, |h| h.state().dialog().is_some());
    assert_eq!(file(&mut h), at("Two.ecadproj"));

    let hold = drive.hold(Held::NewFiles);
    h.state_mut().set_dialog_path(&at("Three.ecadproj"));
    h.state_mut().confirm_dialog();
    wire(&mut h, 200.0);
    let count = doc(&mut h).routes().len();
    h.state_mut().ask_to_close();
    h.run_steps(3);
    assert!(h.state().project_open() && waits(&h, "It closes as soon as"), "it says what it waits for");
    picture(&h, &deltas, "save-as-close-waits.png");
    drop(hold);
    wait_for(&mut h, |h| !h.state().project_open());
    assert_eq!(routes(&at("Three.ecadproj")), count);
    assert_eq!(routes(&at("Two.ecadproj")), count - 1);
}
