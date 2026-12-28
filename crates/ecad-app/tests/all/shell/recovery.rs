//! "After a crash" in `docs/user/recovery.md`: what a session that ended badly had not put in the file is there when
//! the project is opened again, with nothing asked.

use std::path::PathBuf;

use ecad_app::shell::app::{App, DialogKind};
use serde_json::json;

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
    let d = TempDir::new("recover");
    let path = d.path("r.ecadproj");
    let live = crashed(&path, 2);
    let mut t = reopened(&path);
    assert_eq!(doc(&mut t), live);
    assert!(t.notice().is_none() && t.dialog().is_none(), "nothing to answer: {:?}", t.notice());
    assert!(t.cad.session.log.iter().any(|l| l.contains("2 changes")), "the command line says it: {:?}", t.cad.session.log);
    // The wires are undone one by one, as before the crash.
    t.submit_command("u");
    assert_ne!(doc(&mut t), live);
    t.submit_command("redo");
    assert_eq!(doc(&mut t), live);
    one_frame(&mut t, &eframe::egui::Context::default());
    t.close_project();
    assert!(!ecad_file::journal::beside(std::path::Path::new(&path)).exists());
}
