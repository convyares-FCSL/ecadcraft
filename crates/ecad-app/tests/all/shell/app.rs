//! The app without a window: Save, Save As and Open through the app's own file
//! dialog, the question of a close that would lose work (one page, two pages, quitting), read-only
//! projects, snapshot export, and frames laid out headless. What these tests cannot show is how it
//! looks and feels on a display.

use crate::common::{Tmp, doc_of as doc, frame as one_frame};
use std::path::PathBuf;

use ecad_app::shell::app::{Answer, App, DialogKind, SNAPSHOT_NOTE};
use serde_json::{Value, json};

fn new_app(snapshots: Option<PathBuf>) -> App {
    ecad_engine::install();
    let mut t = App::new(snapshots).unwrap();
    crate::common::save_as_services(&mut t);
    t
}

/// The window title and the Project panel's note name the product once, as ECAD.
#[test]
fn the_title_and_note_say_ecad() {
    assert_eq!(ecad_app::shell::app::TITLE, "ECAD");
    let note = ecad_app::shell::app::NOTE;
    assert!(note.starts_with("ECAD") && !note.to_lowercase().contains("experiment"), "{note}");
}

fn edit(t: &mut App) {
    // The same line again stays a line of its own (else its ends would close a loop);
    // its ends are free, so it carries no wire.
    t.cad.run("wire", json!({"points": [[0, 0], [40, 0]], "join": false})).unwrap();
}

/// Give the project a file the way a person does: Save As, type a path, confirm.
fn save_via_dialog(t: &mut App, path: &str) {
    t.request_save_as();
    assert!(matches!(t.dialog(), Some((DialogKind::SaveAs, ..))));
    t.set_dialog_path(path);
    t.confirm_dialog();
    assert!(t.dialog().is_none(), "saved: {:?}", t.dialog());
}

#[test]
fn starts_with_one_new_project_and_nothing_to_lose() {
    let mut t = new_app(None);
    assert_eq!(t.cad.session.docs.len(), 1);
    assert!(t.project_open());
    assert!(t.cad.session.log.iter().any(|l| l.contains("PROJECT panel on the left lists the pages")));
    let s = t.status().unwrap();
    assert_eq!((s.pages, s.unsaved, s.file.path), (1, 0, None));
    // An untouched project closes without a question.
    t.close_project();
    assert!(t.pending_close().is_none());
    assert!(t.cad.session.docs.is_empty() && !t.project_open());
    t.new_project().unwrap();
    assert!(t.project_open());
    assert!(t.new_project().is_err(), "one project at a time");
}

#[test]
fn save_as_gives_a_file_and_later_changes_go_there_by_themselves() {
    let d = Tmp::new("save");
    let mut t = new_app(None);
    edit(&mut t);
    // The dialog suggests the default folder.
    t.request_save_as();
    let (kind, suggested, _) = t.dialog().unwrap();
    assert_eq!(kind, DialogKind::SaveAs);
    let sep = std::path::MAIN_SEPARATOR;
    assert_eq!(suggested, format!("{}{sep}untitled.ecadproj", ecad_app::shell::host::Host::default().default_folder));
    t.cancel_dialog();
    assert!(t.status().unwrap().unsaved > 0, "cancel saves nothing");
    // Saved to a chosen file (the extension is added).
    save_via_dialog(&mut t, &d.path("demo"));
    let path = d.path("demo.ecadproj");
    let s = t.status().unwrap();
    assert_eq!((s.name.as_str(), s.unsaved, s.file.path.as_deref()), ("demo", 0, Some(path.as_str())));
    assert!(!t.cad.session.doc_unsaved(0));
    assert!(t.cad.session.log.iter().any(|l| l.starts_with("Saved to ")));
    // Later changes go to the same file while the window only draws frames.
    edit(&mut t);
    assert_eq!(t.status().unwrap().unsaved, 1);
    let ctx = eframe::egui::Context::default();
    let start = std::time::Instant::now();
    while t.status().unwrap().unsaved > 0 && start.elapsed() < std::time::Duration::from_secs(60) {
        one_frame(&mut t, &ctx);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(t.status().unwrap().unsaved, 0, "written by itself");
    assert!(t.dialog().is_none() && t.notice().is_none());
    // Save As from the menu asks again, suggesting the current file.
    let _ = t.cad.run("saveas", Value::Null);
    t.after_logic();
    assert_eq!(t.dialog().map(|d| d.1.to_string()), Some(path));
    t.cancel_dialog();
    // Exports (no project file) still get no file dialog.
    let _ = t.cad.run("exportpdf", Value::Null);
    t.after_logic();
    assert!(t.dialog().is_none());
}

/// The window title always names the open project, follows Save As, and is the product name
/// alone once the project is closed; a clean close deletes the project's lock file.
#[test]
fn the_title_names_the_project_and_a_clean_close_deletes_the_lock_file() {
    use ecad_app::shell::app::TITLE;
    let d = Tmp::new("title");
    let mut t = new_app(None);
    let untitled = t.window_title();
    assert!(untitled.contains(&t.status().unwrap().name) && untitled.contains(TITLE) && untitled != TITLE, "{untitled}");
    edit(&mut t);
    save_via_dialog(&mut t, &d.path("Panel A"));
    let title = t.window_title();
    assert!(title.starts_with("Panel A") && title.ends_with(TITLE), "{title}");
    let lock = ecad_store::disk::lock_path(std::path::Path::new(&d.path("Panel A.ecadproj")));
    assert!(lock.exists(), "an open project holds its lock");
    t.close_project();
    assert!(!t.project_open());
    assert_eq!(t.window_title(), TITLE);
    assert!(!lock.exists(), "a clean close leaves no lock file beside the project");
}

#[test]
fn save_as_over_an_existing_file_asks_once_more() {
    let d = Tmp::new("replace");
    let other = d.path("other.ecadproj");
    std::fs::write(&other, b"someone else's file\n").unwrap();
    let mut t = new_app(None);
    edit(&mut t);
    t.request_save_as();
    t.set_dialog_path(&other);
    t.confirm_dialog();
    let (_, _, error) = t.dialog().unwrap();
    assert!(error.unwrap_or_default().contains("already exists"), "{error:?}");
    assert_eq!(std::fs::read(&other).unwrap(), b"someone else's file\n");
    t.confirm_dialog();
    assert!(t.dialog().is_none());
    assert_eq!(t.status().unwrap().file.path.as_deref(), Some(other.as_str()));
}

#[test]
fn a_failed_save_keeps_the_dialog_open_with_the_reason() {
    let d = Tmp::new("missing");
    let mut t = new_app(None);
    edit(&mut t);
    t.request_save_as();
    t.set_dialog_path(&d.0.join("missing-folder").join("p.ecadproj").display().to_string());
    t.confirm_dialog();
    let (_, _, error) = t.dialog().unwrap();
    let error = error.unwrap_or_default().to_string();
    assert!(error.contains("not saved") && error.contains("unchanged"), "{error}");
    assert!(t.notice().is_none(), "reported once, in the dialog");
    assert_eq!(t.status().unwrap().unsaved, 1);
    t.set_dialog_path("x.dxf");
    t.confirm_dialog();
    assert!(t.dialog().unwrap().2.unwrap_or_default().contains(".ecadproj"));
}

/// A project with a file closes without a question, with everything in it. Here a project with no file has no
/// settings folder for its journal either, so closing it would lose work: that is asked.
#[test]
fn closing_asks_only_when_it_would_lose_work() {
    let d = Tmp::new("close");
    let mut t = new_app(None);
    edit(&mut t);
    t.close_project();
    assert!(t.pending_close().is_some(), "the app asks");
    assert!(t.cad.close_prompt().is_none(), "the page view's own prompt is not shown");
    t.answer(Answer::Cancel);
    assert!(t.project_open() && t.status().unwrap().unsaved > 0, "cancel keeps the project and its edit");
    // Save As: the dialog, then the close goes on.
    t.close_project();
    t.answer(Answer::SaveAs);
    assert!(t.project_open(), "still open while the file name is asked");
    t.set_dialog_path(&d.path("closing.ecadproj"));
    t.confirm_dialog();
    assert!(!t.project_open(), "saved, then closed");
    // With a file: an edit and a close, nothing asked, nothing lost.
    t.open_project(&d.path("closing.ecadproj")).unwrap();
    edit(&mut t);
    t.close_project();
    assert!(t.pending_close().is_none() && t.dialog().is_none() && !t.project_open());
    t.open_project(&d.path("closing.ecadproj")).unwrap();
    assert!(t.notice().is_none(), "{:?}", t.notice());
    assert_eq!(doc(&mut t).routes().len(), 2, "both lines are there");
}

#[test]
fn cancelling_the_save_as_of_a_close_keeps_the_project_open() {
    let mut t = new_app(None);
    edit(&mut t);
    t.close_project();
    t.answer(Answer::SaveAs);
    t.cancel_dialog();
    assert!(t.project_open() && t.pending_close().is_none());
    assert!(t.cad.session.log.iter().any(|l| l.contains("Close cancelled")));
}

/// Closing the one page window's tab only hides the page (no question, the
/// project and its unsaved edits stay); a click shows a page again; closing the project asks.
#[test]
fn the_page_tab_closes_quietly_and_closing_the_project_asks() {
    let mut t = new_app(None);
    edit(&mut t);
    t.cad.run("newpage", json!({"title": "2"})).unwrap();
    assert_eq!(t.cad.session.docs.len(), 1, "one page window");
    t.cad.request_close(None);
    t.after_logic();
    assert!(t.pending_close().is_none(), "closing the page window asks nothing");
    assert!(t.cad.session.docs.is_empty() && t.project_open() && !t.page_window_open());
    let s = t.status().unwrap();
    assert_eq!((s.pages, s.unsaved), (2, 2), "the project and both edits are still there");
    let first = doc(&mut t).page_order()[0];
    t.show_page(first).unwrap();
    assert_eq!(t.cad.session.docs.len(), 1, "one click shows the page again");
    t.close_project();
    assert!(t.pending_close().is_some(), "closing the project asks");
    t.answer(Answer::Cancel);
    assert_eq!(t.cad.session.docs.len(), 1);
    assert!(t.project_open());
    // Quitting with the page window closed still asks (never lose work).
    t.cad.request_close(None);
    t.after_logic();
    assert!(t.cad.session.docs.is_empty() && t.project_open());
    assert!(t.request_quit(), "the window close is held");
    assert!(t.pending_close().is_some(), "the quit asks about the unsaved project");
    t.answer(Answer::Cancel);
    assert!(t.project_open() && !t.cad.quit_requested);
}

#[test]
fn quitting_that_would_lose_work_asks_and_otherwise_just_quits() {
    let d = Tmp::new("quit");
    let mut t = new_app(None);
    edit(&mut t);
    assert!(t.request_quit(), "the window close is held");
    t.after_logic();
    assert!(t.pending_close().is_some());
    t.answer(Answer::Cancel);
    assert!(!t.cad.quit_requested && t.project_open(), "cancel keeps the app and the project");
    assert!(t.request_quit());
    t.after_logic();
    t.answer(Answer::SaveAs);
    t.set_dialog_path(&d.path("quit.ecadproj"));
    t.confirm_dialog();
    assert!(t.cad.quit_requested, "saved, then the app quits");
    // A project with a file: the quit writes what is left and is not held.
    let mut t = App::with_file(None, &d.path("quit.ecadproj")).unwrap();
    edit(&mut t);
    let live = doc(&mut t);
    assert!(!t.request_quit(), "nothing to ask");
    assert!(t.pending_close().is_none());
    drop(t);
    let mut t = App::with_file(None, &d.path("quit.ecadproj")).unwrap();
    assert_eq!(doc(&mut t), live);
    drop(t);
    let mut t = new_app(None);
    edit(&mut t);
    assert!(t.request_quit());
    t.after_logic();
    t.answer(Answer::Close);
    assert!(t.cad.quit_requested, "closing without the changes lets the app quit");
}

#[test]
fn open_reopens_a_saved_project_with_its_history() {
    let d = Tmp::new("open");
    let path = d.path("p.ecadproj");
    let mut t = new_app(None);
    edit(&mut t);
    t.cad.run("newpage", json!({"title": "2"})).unwrap();
    save_via_dialog(&mut t, &path);
    let saved = doc(&mut t);
    assert!(t.open_project(&path).is_err(), "close the open project first");
    t.close_project();
    assert!(!t.project_open());
    // Opening through the dialog.
    t.request_open();
    t.set_dialog_path(&path);
    t.confirm_dialog();
    assert!(t.dialog().is_none());
    assert!(t.notice().is_none(), "a clean open needs no dialog");
    assert_eq!(doc(&mut t), saved, "same pages, objects and IDs");
    let s = t.status().unwrap();
    assert_eq!((s.name.as_str(), s.unsaved, s.pages), ("p", 0, 2), "both pages, one shown");
    // History came back: undo asks, as it was done before the project was opened, then removes page 2.
    assert!(t.submit_command("u").is_some_and(|said| said.contains("Press again")));
    assert_eq!(doc(&mut t), saved);
    t.submit_command("u");
    assert_eq!(doc(&mut t).page_order().len(), 1);
    // A file that is not a project is refused in the dialog.
    t.close_project();
    let junk = d.path("junk.ecadproj");
    std::fs::write(&junk, b"hello\n").unwrap();
    t.request_open();
    t.set_dialog_path(&junk);
    t.confirm_dialog();
    assert!(t.dialog().unwrap().2.unwrap_or_default().contains("could not open"));
    // Starting the app with a file that cannot be opened shows Home and says why: no project nobody asked for.
    let t2 = App::with_file(None, &junk).unwrap();
    assert!(!t2.project_open() && t2.home_shown());
    assert!(t2.notice().unwrap_or_default().contains("could not be opened"));
}

/// A file of another version: the Open dialog, Home's list and starting with the file each say which and what to do, never that it is
/// damaged, and nothing opens.
#[test]
fn a_file_of_another_version_is_refused_wherever_it_is_opened() {
    let d = Tmp::new("other-version");
    let path = d.path("old.ecadproj");
    let mut t = new_app(None);
    edit(&mut t);
    save_via_dialog(&mut t, &path);
    t.close_project();
    let before_first = ecad_file::FIRST_VERSION - 1;
    let newer = ecad_file::SCHEMA_VERSION + 1;
    for (version, program, want) in [
        (before_first, "0.4.1", "ECADCraft 0.4.1, from before the first public release"),
        (newer, "9.1.0", "ECADCraft 9.1.0, which is newer than this one"),
    ] {
        {
            let store = ecad_file::Store::open(std::path::Path::new(&path), true).unwrap();
            let mut w = store.writer().unwrap();
            w.set_meta("schema_version", &serde_json::json!(version)).unwrap();
            w.set_meta("writer", &serde_json::json!(format!("ecad {program}"))).unwrap();
            w.commit().unwrap();
        }
        let bytes = std::fs::read(&path).unwrap();
        let fits = |said: &str| said.contains(want) && said.contains(&format!("file version {version}")) && !said.contains("damaged");
        t.request_open();
        t.set_dialog_path(&path);
        t.confirm_dialog();
        let said = t.dialog().unwrap().2.unwrap_or_default();
        assert!(fits(&said), "{said}");
        t.cancel_dialog();
        t.open_project_in_background(&path);
        assert!(!t.wait_opened(std::time::Duration::from_secs(20)));
        let said = t.notice().unwrap_or_default().to_string();
        assert!(fits(&said), "{said}");
        let t2 = App::with_file(None, &path).unwrap();
        let said = t2.notice().unwrap_or_default().to_string();
        assert!(!t2.project_open() && fits(&said), "{said}");
        assert!(std::fs::read(&path).unwrap() == bytes, "the file is kept as it was");
    }
}

/// A file of an older release opens, and a message that waits for the person says where the file as it was is
/// (`docs/user/projects.md`, "A project from an older version").
#[test]
fn a_file_of_an_older_release_opens_and_says_where_its_copy_is() {
    use ecad_file::dev::older as dev;
    use ecad_file::update::{Upgrade, Upgrades};
    const OLD: u64 = ecad_file::SCHEMA_VERSION - 1;
    let d = Tmp::new("older-release");
    let path = d.path("Pump.ecadproj");
    let mut t = new_app(None);
    edit(&mut t);
    save_via_dialog(&mut t, &path);
    t.close_project();
    let old = dev::as_older(&ecad_file::Store::open(std::path::Path::new(&path), false).unwrap(), OLD, |_, _| {}, "ecad 0.6.0").unwrap();
    std::fs::write(&path, &old).unwrap();
    dev::know(&d.0, Upgrades { first: OLD, list: &[Upgrade { from: OLD, change: |_, _| Ok(()) }] });
    t.open_project_in_background(&path);
    assert!(t.wait_opened(std::time::Duration::from_secs(20)));
    let said = t.notice().unwrap_or_default().to_string();
    let copy = "Pump (as saved by ECADCraft 0.6.0).ecadproj";
    assert!(said.contains("brought up to date") && said.contains(copy), "{said}");
    assert!(t.status().unwrap().file.read_only.is_none());
    assert!(std::fs::read(d.0.join(copy)).unwrap() == old);
}

#[test]
fn a_second_window_on_the_same_file_is_read_only() {
    let d = Tmp::new("second");
    let path = d.path("shared.ecadproj");
    let mut first = new_app(None);
    edit(&mut first);
    save_via_dialog(&mut first, &path);
    let mut second = App::with_file(None, &path).unwrap();
    assert!(second.notice().is_none(), "said in passing: {:?}", second.notice());
    assert!(second.status().unwrap().file.read_only.is_some());
    edit(&mut second);
    let before = std::fs::read(&path).unwrap();
    let said = second.save_state().sentence();
    assert!(said.contains("another window has this project open") && said.contains("Save As"), "{said}");
    assert_eq!(std::fs::read(&path).unwrap(), before);
    // Closing would lose the change: Save As puts it in another file.
    second.close_project();
    second.answer(Answer::SaveAs);
    assert!(matches!(second.dialog(), Some((DialogKind::SaveAs, ..))));
    second.set_dialog_path(&d.path("mine.ecadproj"));
    second.confirm_dialog();
    assert!(!second.project_open());
    assert!(std::path::Path::new(&d.path("mine.ecadproj")).exists());
}

#[test]
fn snapshots_are_exported_as_diagnostics_only() {
    let dir = Tmp::new("snapshots");
    let snaps = dir.0.join("snaps");
    let mut t = new_app(Some(snaps.clone()));
    edit(&mut t);
    let p = t.export_snapshot("manual").unwrap();
    let snap: Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
    assert_eq!(snap["format"], "ecad-inspect/2");
    assert_eq!(snap["seq"], snap["head"]);
    assert!(t.cad.session.log.iter().any(|l| l.contains(SNAPSHOT_NOTE)));
    // Closing without the changes exports one more first.
    t.close_project();
    t.answer(Answer::Close);
    let files: Vec<_> = std::fs::read_dir(&snaps).unwrap().filter_map(Result::ok).map(|e| e.file_name()).collect();
    assert_eq!(files.len(), 2, "{files:?}");
    assert!(files.iter().any(|f| f.to_string_lossy().ends_with("-discarded.json")));
    assert!(files.iter().all(|f| f.to_string_lossy().starts_with("ecad-desktop-")));
    // Without a folder, export is refused rather than written somewhere unexpected.
    let mut plain = new_app(None);
    assert!(plain.export_snapshot("manual").is_err());
}

#[test]
fn frames_lay_out_headless_with_every_dialog() {
    let d = Tmp::new("frames");
    let ctx = eframe::egui::Context::default();
    let mut t = new_app(Some(d.0.join("snaps")));
    one_frame(&mut t, &ctx);
    edit(&mut t);
    t.request_save_as();
    one_frame(&mut t, &ctx);
    assert!(t.dialog().is_some(), "the Save As dialog is up");
    t.set_dialog_path(&d.0.join("missing-folder").join("p").display().to_string());
    t.confirm_dialog();
    one_frame(&mut t, &ctx);
    t.cancel_dialog();
    t.close_project();
    one_frame(&mut t, &ctx);
    assert!(t.pending_close().is_some(), "the close dialog is up");
    one_frame(&mut t, &ctx);
    t.answer(Answer::Close);
    one_frame(&mut t, &ctx);
    assert!(!t.project_open(), "closed: Home offers New and Open");
    t.request_open();
    one_frame(&mut t, &ctx);
    t.cancel_dialog();
    t.new_project().unwrap();
    one_frame(&mut t, &ctx);
}

/// The steps of "Make a device from a drawing, typed" in `docs/user/scripts.md`, typed through the command
/// window's field. Mouse steps (window selection, dragging) are replaced by their JSON forms; how they look on
/// screen is not checked. Keep in step with that section.
#[test]
fn the_quick_start_runs_headless() {
    use ecad_canvas::doc::EntityKind;
    let home = Tmp::new("quickstart-home");
    let mut t = new_app(None);
    t.files.home = Some(home.0.clone());
    let p = t.project().unwrap().clone();
    let ok = |t: &mut App, line: &str| {
        let e = t.submit_command(line);
        assert!(e.is_none(), "{line}: {e:?}");
    };
    // 1. Draw a rectangle and convert it into a component with a terminal.
    ok(&mut t, "line 0,0 40,0 40,20 0,20 c");
    let lines: Vec<_> =
        t.cad.session.doc().unwrap().model.iter().filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER).map(|e| e.handle).collect();
    assert_eq!(lines.len(), 4);
    t.cad.session.set_selection(lines.clone());
    ok(&mut t, "convertcomponent");
    let right = t
        .cad
        .session
        .doc()
        .unwrap()
        .model
        .iter()
        .filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER)
        .find(|e| matches!(&e.kind, EntityKind::Line(l) if l.a.x == 40.0 && l.b.x == 40.0))
        .map(|e| e.handle)
        .unwrap();
    ok(&mut t, &format!("addconnectionpoint {{\"handle\":\"{}\",\"at\":[40,10]}}", right.hex()));
    // 2. Place a second component (a coil symbol), rotated: its terminals land at 95,0 and 105,0.
    ok(&mut t, r#"place {"at":[100,0],"rotation":90}"#);
    // 3. Connect the two terminals with a wire.
    ok(&mut t, r#"wire {"points":[[40,10],[70,10],[70,0],[95,0]]}"#);
    let dc = doc(&mut t);
    let cid = dc.wires().keys().next().unwrap();
    let cid = *cid; // a wire: both ends landed on connection points
    let page = dc.page_order()[0];
    // 4. Connected movement: move the rectangle; the wire end follows.
    let (rid, rep) =
        dc.representations().iter().find(|(_, r)| r.form == ecad_model::Form::Drawn && matches!(r.subject, ecad_model::Subject::Device(_))).unwrap();
    let rid = *rid;
    let ecad_model::Subject::Device(component) = rep.subject else { panic!("not a component") };
    let mut moved: Vec<String> = Vec::new();
    for i in &rep.items {
        moved.push(p.read(&mut t.cad.session, |p, _| p.pages[&page].map.item(*i).unwrap().hex()).unwrap());
    }
    for term in rep.connection_points.keys() {
        moved.push(p.read(&mut t.cad.session, |p, _| p.pages[&page].map.marker(rid, *term).unwrap().hex()).unwrap());
    }
    ok(&mut t, &format!("move {{\"handles\":{},\"delta\":[0,-5]}}", serde_json::to_string(&moved).unwrap()));
    let route_start = |d: &ecad_model::Document| ecad_model::connectivity::derive::route_on_page(d, cid, page).unwrap().1.path_ends().unwrap();
    assert_eq!(route_start(&doc(&mut t)).0, ecad_model::Pt::new(40.0, 5.0), "the wire end followed the terminal");
    assert!(ecad_model::connectivity::derive::mismatches(&doc(&mut t), 1e-9).is_empty());
    // 5. Undo/redo.
    let before = doc(&mut t);
    for _ in 0..3 {
        ok(&mut t, "u");
    }
    assert_ne!(doc(&mut t), before);
    for _ in 0..3 {
        ok(&mut t, "redo");
    }
    assert_eq!(doc(&mut t), before, "redo returns to the same document, IDs included");
    let n = t.cad.session.log.len();
    let _ = t.submit_command(r#"undo {"mode":"mark"}"#);
    assert!(t.cad.session.log[n..].iter().any(|l| l.contains("only a number of steps")));
    // 6. Two pages in one page window: switch from the Project panel; a quiet tab close, then a
    // click shows the page again with its content (user/scripts.md, "Make a device from a drawing, typed").
    ok(&mut t, r#"newpage {"title":"2"}"#);
    ok(&mut t, r#"wire {"points":[[0,0],[30,0]]}"#);
    assert_eq!(t.cad.session.docs.len(), 1, "one page window");
    let p2 = doc(&mut t).page_order()[1];
    t.show_page(page).unwrap();
    assert_eq!(t.cad.session.docs.len(), 1);
    t.cad.request_close(None);
    t.after_logic();
    assert!(t.pending_close().is_none() && t.cad.session.docs.is_empty() && t.project_open());
    t.show_page(p2).unwrap();
    assert_eq!(t.cad.session.docs.len(), 1);
    // The line, not counting the sheet frame; its ends are free, so it carries no
    // wire and shows no label.
    assert_eq!(
        t.cad.session.doc().unwrap().model.iter().filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER).count(),
        1,
        "page 2's wire is drawn again"
    );
    t.show_page(page).unwrap();
    // 7. Save, close and reopen: connectivity, IDs and history survive. The guide's `~/` path,
    // under a temporary home folder; this save creates the folder for new projects.
    save_via_dialog(&mut t, "~/Documents/ECADCraft/demo");
    let path = home.0.join("Documents").join("ECADCraft").join("demo.ecadproj").display().to_string();
    assert_eq!(
        ecad_app::shell::app::status_line(&t.status().unwrap()),
        format!("Project \"demo\": 2 pages, file {path}."),
        "the status line: project name, page count, file"
    );
    assert!(t.cad.session.docs.iter().any(|d| d.title == "demo - page 1: 1"), "the page's drawing is named after the project and page");
    assert!(t.cad.session.log.iter().any(|l| l.starts_with("Saved to ")));
    let saved = doc(&mut t);
    let history = p.read(&mut t.cad.session, |p, _| p.ledger.full_log().unwrap()).unwrap();
    t.close_project();
    assert!(t.pending_close().is_none(), "nothing unsaved: no question");
    assert!(!t.project_open());
    t.open_project(&path).unwrap();
    assert_eq!(doc(&mut t), saved);
    let reopened = t.project().unwrap().clone();
    assert_eq!(reopened.read(&mut t.cad.session, |p, _| p.ledger.full_log().unwrap()).unwrap(), history);
    assert!(ecad_model::connectivity::derive::mismatches(&doc(&mut t), 1e-9).is_empty(), "still connected");
    // The component ID noted before saving still names the component.
    ok(&mut t, &format!("setprop {{\"device\":\"{}\",\"key\":\"tag\",\"value\":\"-K1\"}}", component.hex()));
    assert!(t.submit_command(r#"setprop {"device":"0123456789abcdef0123456789abcdef","key":"tag","value":"x"}"#).is_some());
    ok(&mut t, "u");
    assert_eq!(doc(&mut t), saved, "undo of the property change");
    // What was done before the project was opened is asked about first.
    let asked = |t: &mut App, line: &str| {
        let before = doc(t);
        assert!(t.submit_command(line).is_some_and(|said| said.contains("Press again")), "{line} asks");
        assert_eq!(doc(t), before, "{line} changes nothing yet");
    };
    asked(&mut t, "u");
    ok(&mut t, "u");
    assert_eq!(doc(&mut t).page_order().len(), 2, "undo reaches back into the saved history");
    // The step just undone is done again without a question.
    ok(&mut t, "redo");
    assert_eq!(doc(&mut t), saved);
}

/// Spaces in the command field are inputs, as in a script line: a trailing space ends a command,
/// and an empty line is an Enter while one runs.
#[test]
fn the_command_field_keeps_trailing_enters() {
    let mut t = new_app(None);
    assert!(t.submit_command("line 0,0 10,0 ").is_none());
    assert!(t.cad.session.running.is_none(), "the trailing space ended LINE");
    assert!(t.submit_command("line 0,5 10,5").is_none());
    assert!(t.cad.session.running.is_some(), "LINE waits for its next point");
    assert!(t.submit_command("").is_none());
    assert!(t.cad.session.running.is_none(), "an empty line is Enter");
    assert_eq!(t.cad.session.doc().unwrap().model.iter().filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER).count(), 2);
    assert!(t.submit_command("   ").is_none(), "blank with nothing running does nothing");
}

fn frame_with(t: &mut App, ctx: &eframe::egui::Context, events: Vec<eframe::egui::Event>) {
    let raw = eframe::egui::RawInput { events, ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| {
        t.logic(ui.ctx());
        t.ui(ui);
    });
    out.textures_delta.clear();
}

#[test]
fn the_file_dialog_takes_typed_text_and_enter() {
    use eframe::egui::{Event, Key, Modifiers};
    let d = Tmp::new("keys");
    let ctx = eframe::egui::Context::default();
    let mut t = new_app(None);
    edit(&mut t);
    t.request_save_as();
    frame_with(&mut t, &ctx, vec![]);
    frame_with(&mut t, &ctx, vec![]);
    t.set_dialog_path("");
    frame_with(&mut t, &ctx, vec![Event::Text(d.path("typed"))]);
    assert_eq!(t.dialog().map(|x| x.1.to_string()), Some(d.path("typed")), "typing reaches the field");
    let enter = |pressed| Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::default() };
    frame_with(&mut t, &ctx, vec![enter(true), enter(false)]);
    frame_with(&mut t, &ctx, vec![]);
    assert!(t.dialog().is_none(), "Enter saves: {:?}", t.dialog());
    assert_eq!(t.status().unwrap().file.path, Some(d.path("typed.ecadproj")));
}

/// New and Open from the Project menu with a project open close it first, as Close does: a
/// project whose changes would be lost is asked about, and closing it all the same brings the Open dialog (or a new
/// project); Cancel keeps the project and nothing follows. No notice sends the person elsewhere.
#[test]
fn new_and_open_close_the_open_project_first() {
    use ecad_app::pages::project_panel::Action;
    let mut t = new_app(None);
    edit(&mut t);
    t.panel_action(Action::OpenProject);
    assert!(t.pending_close().is_some(), "work that would be lost is asked about first");
    assert!(t.dialog().is_none() && t.notice().is_none());
    // Cancel: the project stays and Open does not follow.
    t.answer(Answer::Cancel);
    t.after_logic();
    assert!(t.project_open() && t.dialog().is_none() && t.notice().is_none());
    // Without the changes: the project closes, then the Open dialog shows.
    t.panel_action(Action::OpenProject);
    t.answer(Answer::Close);
    t.after_logic();
    assert!(!t.project_open());
    assert!(matches!(t.dialog(), Some((DialogKind::Open, ..))), "{:?}", t.dialog());
    t.cancel_dialog();
    // New with an untouched project open: closed without a question, a new one follows.
    t.panel_action(Action::NewProject);
    assert!(t.project_open() && t.notice().is_none());
    t.panel_action(Action::NewProject);
    assert!(t.project_open() && t.pending_close().is_none() && t.notice().is_none(), "untouched: no question");
    assert_eq!(t.status().unwrap().unsaved, 0);
}

fn ecad_files(folder: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(folder)
        .map(|r| r.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".ecadproj")).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// The Open dialog lists the `.ecadproj` files in the typed folder, and one click opens one.
#[test]
fn open_lists_the_project_files_in_the_folder_to_pick_from() {
    use ecad_app::pages::project_panel::Action;
    let d = Tmp::new("pick");
    let path = d.path("picked.ecadproj");
    let mut t = new_app(None);
    t.files.list_projects = ecad_files;
    edit(&mut t);
    save_via_dialog(&mut t, &path);
    std::fs::write(d.0.join("notes.txt"), b"not a project").unwrap();
    let saved = doc(&mut t);
    t.panel_action(Action::OpenProject);
    assert!(!t.project_open(), "saved, so closed without a question");
    t.set_dialog_path(&format!("{}{}", d.0.display(), std::path::MAIN_SEPARATOR));
    let (folder, names) = t.dialog_projects().unwrap();
    assert_eq!((folder, names), (d.0.clone(), vec!["picked.ecadproj".to_string()]), "only .ecadproj files");
    t.pick_project("picked.ecadproj");
    assert!(t.dialog().is_none(), "{:?}", t.dialog());
    assert_eq!(doc(&mut t), saved);
}

/// A project always opens on Draw: after New or Open from another workspace, and at start
/// whichever workspace was stored.
#[test]
fn a_project_always_opens_on_draw() {
    use ecad_app::pages::project_panel::Action;
    use ecad_app::shell::state::{ShellState, Workspace};
    let mut t = new_app(None);
    t.set_workspace(Workspace::Release);
    t.panel_action(Action::NewProject);
    assert_eq!(t.shell_state().workspace, Workspace::Draw);
    let stored = ShellState { workspace: Workspace::Devices, ..ShellState::default() }.to_stored();
    let mut t = new_app(None);
    t.shell.load(Some(&stored), None);
    assert_eq!(t.shell_state().workspace, Workspace::Draw);
    // A saved project opened again, from Draw and from Project, through the Open dialog's list and
    // through a typed path, with frames run after it as the window does.
    let d = Tmp::new("opens-on-draw");
    let path = d.path("drawn.ecadproj");
    let ctx = eframe::egui::Context::default();
    let mut t = new_app(None);
    t.files.list_projects = ecad_files;
    edit(&mut t);
    save_via_dialog(&mut t, &path);
    for (from, by_list) in [(Workspace::Draw, true), (Workspace::Devices, true), (Workspace::Wiring, false), (Workspace::Release, false)] {
        t.set_workspace(from);
        one_frame(&mut t, &ctx);
        t.panel_action(Action::OpenProject);
        one_frame(&mut t, &ctx);
        if by_list {
            t.set_dialog_path(&format!("{}{}", d.0.display(), std::path::MAIN_SEPARATOR));
            t.pick_project("drawn.ecadproj");
        } else {
            t.set_dialog_path(&path);
            t.confirm_dialog();
        }
        assert!(t.dialog().is_none() && t.project_open(), "{from:?}: {:?}", t.dialog());
        for _ in 0..3 {
            one_frame(&mut t, &ctx);
        }
        assert_eq!(t.shell_state().workspace, Workspace::Draw, "opened from {from:?}, by list: {by_list}");
    }
    // Opened at start-up from a file.
    let mut t = App::with_file(None, &path).unwrap();
    t.shell.load(Some(&stored), None);
    one_frame(&mut t, &ctx);
    assert_eq!(t.shell_state().workspace, Workspace::Draw);
}

/// The Agent panel never opens by itself: left open, it starts closed, and the Device card pinned open starts without it.
#[test]
fn the_agent_panel_is_closed_at_the_start() {
    use ecad_app::shell::cards::Card::{Agent, Device};
    use ecad_app::shell::state::ShellState;
    let mut t = new_app(None);
    t.shell.load(None, None);
    assert!(!t.agent_panel_open(), "a fresh profile");
    let mut open = ShellState::default();
    open.card_open.open[Agent.index()] = true;
    open.card_open.open[Device.index()] = true;
    open.card_open.set_pinned(Device, true);
    let stored = open.to_stored();
    let mut t = new_app(None);
    t.shell.load(Some(&stored), None);
    assert!(!t.agent_panel_open(), "left open");
    assert!(t.card_is_open(Device), "pinned");
}

/// What was stored for another number of panels: which were open, off and pinned and their heights start afresh; the
/// places of the panels and everything else come back, and the new panel stands in its place.
#[test]
fn a_profile_stored_with_fewer_panels_keeps_all_but_which_were_open() {
    use ecad_app::shell::cards::{Card, Cards};
    use ecad_app::shell::state::ShellState;
    let mut kept = ShellState { interface_scale: 1.25, ..ShellState::default() };
    kept.cards.put(Card::History, ecad_app::shell::cards::Column::Right);
    let mut v: serde_json::Value = serde_json::from_str(&kept.to_stored()).unwrap();
    v["cards"]["right"].as_array_mut().unwrap().retain(|c| c != "Agent");
    for list in ["open", "off", "pinned"] {
        v["card_open"][list] = serde_json::json!([true, false, false, false, false, false, false, false]);
    }
    v["card_size"] = serde_json::json!(["Max", "Auto", "Auto", "Auto", "Auto", "Auto", "Auto", "Auto"]);
    let (state, said) = ShellState::from_stored(Some(&v.to_string()));
    assert_eq!(said, None);
    assert_eq!(state.interface_scale, 1.25);
    assert_eq!(state.card_open, Cards::default());
    assert_eq!(state.card_size, ShellState::default().card_size);
    let mut places = state.cards.normalized();
    places.right.retain(|c| c.is_in(ecad_app::shell::Workspace::Draw));
    assert_eq!(places.right, [Card::History, Card::Page, Card::Device, Card::Symbol, Card::Checks, Card::Agent]);
}

/// The interface scale is remembered with the shell: Ctrl+= changes the page view's interface scale and the
/// change is stored, and the stored scale is the page view's again when the app starts again.
#[test]
fn the_interface_scale_is_stored_and_comes_back() {
    use eframe::egui::{Event, Key, Modifiers, RawInput};
    let ctx = eframe::egui::Context::default();
    ecad_app::shell::runtime::install_headless(&ctx);
    let mut t = new_app(None);
    one_frame(&mut t, &ctx);
    let before = t.cad.options.interface_scale;
    let press = |pressed| Event::Key { key: Key::Equals, physical_key: None, pressed, repeat: false, modifiers: Modifiers::COMMAND };
    let input = RawInput { events: vec![press(true), press(false)], ..RawInput::default() };
    let mut out = ctx.run_ui(input, |ui| {
        t.logic(ui.ctx());
        t.ui(ui);
    });
    out.textures_delta.clear();
    one_frame(&mut t, &ctx);
    let zoomed = t.cad.options.interface_scale;
    assert!(zoomed > before, "Ctrl+= zoomed in: {before} -> {zoomed}");
    let (shell, _) = t.shell.to_save();
    let shell = shell.expect("the scale change is stored");
    // The next start applies it.
    let ctx = eframe::egui::Context::default();
    ecad_app::shell::runtime::install_headless(&ctx);
    let mut t = new_app(None);
    t.shell.load(Some(&shell), None);
    for _ in 0..2 {
        one_frame(&mut t, &ctx);
    }
    assert!((t.cad.options.interface_scale - zoomed).abs() < 1e-4, "{} vs {zoomed}", t.cad.options.interface_scale);
}

/// Ctrl+Shift+0 gives the interface its own size again; Ctrl+0 is a workspace's and leaves the size.
#[test]
fn ctrl_shift_0_gives_the_interface_its_own_size_and_ctrl_0_does_not() {
    use eframe::egui::{Event, Key, Modifiers, RawInput};
    let ctx = eframe::egui::Context::default();
    ecad_app::shell::runtime::install_headless(&ctx);
    let mut t = new_app(None);
    one_frame(&mut t, &ctx);
    let own = t.cad.options.interface_scale;
    let mut press = |key, modifiers| {
        let event = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
        let input = RawInput { events: vec![event(true), event(false)], ..RawInput::default() };
        let mut out = ctx.run_ui(input, |ui| {
            t.logic(ui.ctx());
            t.ui(ui);
        });
        out.textures_delta.clear();
        one_frame(&mut t, &ctx);
        t.cad.options.interface_scale
    };
    let larger = press(Key::Equals, Modifiers::COMMAND);
    assert!(larger > own, "{own} -> {larger}");
    assert_eq!(press(Key::Num0, Modifiers::COMMAND), larger);
    assert_eq!(press(Key::Num0, Modifiers::COMMAND | Modifiers::SHIFT), own);
}

/// Right after opening, the bottom bar says when the project was opened, never that ECAD saved it;
/// after a write it says when that was. Ctrl+S answers and writes nothing.
#[test]
fn the_status_says_opened_until_a_write_says_saved() {
    use ecad_app::shell::status_bar::{SaveState, Since};
    let d = Tmp::new("opened");
    let path = d.path("p.ecadproj");
    let mut t = new_app(None);
    edit(&mut t);
    save_via_dialog(&mut t, &path);
    t.close_project();
    let mut t = App::with_file(None, &path).unwrap();
    crate::common::save_as_services(&mut t);
    assert_eq!(t.save_state(), SaveState::Saved);
    assert_eq!(t.shell.saved_at.as_ref().map(|s| s.1), Some(Since::Opened), "opening saved nothing");
    edit(&mut t);
    assert_eq!(t.save_state(), SaveState::Saving);
    let before = std::fs::read(&path).unwrap();
    let ctx = eframe::egui::Context::default();
    let ctrl_s = eframe::egui::Event::Key {
        key: eframe::egui::Key::S,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: eframe::egui::Modifiers::COMMAND,
    };
    one_frame(&mut t, &ctx);
    frame_with(&mut t, &ctx, vec![ctrl_s]);
    assert_eq!(std::fs::read(&path).unwrap(), before, "Ctrl+S writes nothing");
    assert!(t.dialog().is_none() && t.notice().is_none());
    t.write_rest().unwrap();
    assert_eq!(t.save_state(), SaveState::Saved);
    assert_eq!(t.shell.saved_at.as_ref().map(|s| s.1), Some(Since::Saved));
}

/// Opening a saved project and closing it with nothing changed leaves its file as it was: not one byte, and not its
/// modified time (a close with no change writes nothing).
#[test]
fn closing_an_unchanged_project_writes_nothing() {
    let d = Tmp::new("untouched");
    let path = d.path("u.ecadproj");
    let mut t = new_app(None);
    edit(&mut t);
    save_via_dialog(&mut t, &path);
    t.close_project();
    assert!(!t.project_open());
    let stamp = |p: &str| {
        let m = std::fs::metadata(p).unwrap();
        (std::fs::read(p).unwrap(), m.modified().unwrap())
    };
    let before = stamp(&path);
    // The file's time has a coarse grain on some systems: a write would move it past this pause.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    t.open_project(&path).unwrap();
    assert_eq!(t.status().unwrap().unsaved, 0);
    t.close_project();
    assert!(!t.project_open(), "nothing to ask about");
    let after = stamp(&path);
    assert!(before.0 == after.0, "the bytes are unchanged");
    assert_eq!(before.1, after.1, "the file's modified time is unchanged");
}

/// The app is moved whole as it starts, and each step that hands it on has a copy on the stack: a new part of any size goes in a
/// box.
#[test]
fn the_app_is_small_enough_to_be_moved_about_on_the_stack() {
    let bytes = std::mem::size_of::<App>();
    assert!(bytes <= 16 * 1024, "{bytes} bytes: box its largest parts (`shell::app::App`)");
}
