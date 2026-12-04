//! "Unsaved work after a crash" in `docs/user/recovery.md`: a session that ends without saving is
//! offered back in the Recover / Discard dialog when the project is opened again; Recover brings the
//! edits back unsaved, Discard opens the file as saved.

use std::path::PathBuf;

use ecad_app::shell::app::{App, DialogKind};
use serde_json::{Value, json};

fn new_app() -> App {
    ecad_engine::install();
    let mut t = App::new(None).unwrap();
    crate::common::save_as_services(&mut t);
    t
}

/// A fresh folder under the system temp folder, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad-app-{name}-{}", ecad_store::disk::unique()));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn doc(t: &mut App) -> ecad_model::Document {
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap()
}

fn one_frame(t: &mut App, ctx: &eframe::egui::Context) {
    let mut out = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
        t.logic(ui.ctx());
        t.ui(ui);
    });
    out.textures_delta.clear();
}

/// A project saved at `path`, then `n` wires, and the app ends without saving (it is dropped, as
/// a crash leaves it). Returns the drawing before the crash.
fn crashed(path: &str, n: usize) -> ecad_model::Document {
    let mut t = new_app();
    t.cad.run("wire", json!({"points": [[0, 0], [40, 0]], "join": false})).unwrap();
    let _ = t.cad.run("qsave", Value::Null);
    t.after_logic();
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
fn recover_brings_the_unsaved_edits_back_after_a_crash() {
    let d = TempDir::new("recover");
    let path = d.path("r.ecad");
    let live = crashed(&path, 2);
    let mut t = reopened(&path);
    let ask = t.recovery().expect("the dialog asks");
    assert_eq!(ask.summary().0, 2);
    assert!(!ask.untitled());
    assert!(t.notice().is_none(), "one question, not a notice as well");
    // The dialog lays out headless and stays until answered.
    let ctx = eframe::egui::Context::default();
    one_frame(&mut t, &ctx);
    assert!(t.recovery().is_some());
    t.answer_recovery(true);
    assert!(t.recovery().is_none());
    assert_eq!(doc(&mut t), live);
    assert_eq!(t.status().unwrap().unsaved, 2, "recovered edits are unsaved until saved");
    one_frame(&mut t, &ctx);
}

#[test]
fn discard_opens_the_file_as_saved_and_keeps_the_journal_aside() {
    let d = TempDir::new("discard");
    let path = d.path("r.ecad");
    crashed(&path, 1);
    let mut t = reopened(&path);
    let saved = doc(&mut t);
    t.answer_recovery(false);
    assert!(t.recovery().is_none());
    assert_eq!(doc(&mut t), saved);
    assert_eq!(t.status().unwrap().unsaved, 0);
    let journal = ecad_file::journal::beside(std::path::Path::new(&path));
    assert!(ecad_store::disk::sibling(&journal, ecad_file::journal::DISCARDED).exists());
}

#[test]
fn quitting_with_dont_save_leaves_no_journal() {
    let d = TempDir::new("quit-discard");
    let path = d.path("q.ecad");
    let mut t = new_app();
    t.cad.run("wire", json!({"points": [[0, 0], [40, 0]], "join": false})).unwrap();
    let _ = t.cad.run("qsave", Value::Null);
    t.after_logic();
    t.set_dialog_path(&path);
    t.confirm_dialog();
    t.cad.run("wire", json!({"points": [[0, 10], [40, 10]], "join": false})).unwrap();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| p.journal_flush()).unwrap();
    let journal = ecad_file::journal::beside(std::path::Path::new(&path));
    assert!(journal.exists(), "the unsaved wire is journalled");
    assert!(t.request_quit());
    t.after_logic();
    t.answer(ecad_app::shell::app::Answer::Discard);
    assert!(t.cad.quit_requested, "Don't save lets the app quit");
    assert!(!journal.exists(), "and the journal goes with the unsaved work");
}
