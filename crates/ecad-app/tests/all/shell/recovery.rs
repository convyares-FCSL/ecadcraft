//! "After a crash" in `docs/user/recovery.md`: what a session that ended badly had not put in the file is there when
//! the project is opened again, with nothing asked.

use crate::common::{Tmp, doc_of as doc, frame as one_frame};

use ecad_app::shell::app::{App, DialogKind};
use serde_json::json;

fn new_app() -> App {
    ecad_engine::install();
    let mut t = App::new(None).unwrap();
    crate::common::save_as_services(&mut t);
    t
}

/// A project with its file at `path`, then `n` wires, and the app ends before they are written (it is dropped, as a
/// crash leaves it). Returns the drawing before the crash.
fn crashed(path: &str, n: usize) -> ecad_model::Document {
    let mut t = new_app();
    t.cad.run("wire", json!({"points": [[0, 0], [40, 0]], "join": false})).unwrap();
    t.request_save_as();
    assert!(matches!(t.dialog(), Some((DialogKind::SaveAs, ..))));
    t.set_dialog_path(path);
    t.confirm_dialog();
    for i in 0..n {
        let y = 10.0 * (i + 1) as f64;
        t.cad.run("wire", json!({"points": [[0, y], [40, y]], "join": false})).unwrap();
    }
    let live = doc(&mut t);
    drop(t);
    live
}

fn reopened(path: &str) -> App {
    let mut t = new_app();
    t.close_project();
    assert!(!t.project_open());
    t.open_project(path).unwrap();
    t
}

#[test]
fn work_a_crash_kept_from_the_file_is_put_back_without_a_question() {
    let d = Tmp::new("recover");
    let path = d.path("r.ecadproj");
    let live = crashed(&path, 2);
    let mut t = reopened(&path);
    assert_eq!(doc(&mut t), live);
    assert!(t.notice().is_none() && t.dialog().is_none(), "nothing to answer: {:?}", t.notice());
    assert!(t.cad.session.log.iter().any(|l| l.contains("2 changes")), "the command line says it: {:?}", t.cad.session.log);
    // The wires are undone one by one, as before the crash; undo and redo ask first, as they were drawn before this opening.
    assert!(t.submit_command("u").is_some_and(|said| said.contains("Press again")));
    assert_eq!(doc(&mut t), live);
    t.submit_command("u");
    assert_ne!(doc(&mut t), live);
    assert!(t.submit_command("redo").is_some_and(|said| said.contains("Press again")));
    t.submit_command("redo");
    assert_eq!(doc(&mut t), live);
    one_frame(&mut t, &eframe::egui::Context::default());
    t.close_project();
    assert!(!ecad_file::journal::beside(std::path::Path::new(&path)).exists());
}
