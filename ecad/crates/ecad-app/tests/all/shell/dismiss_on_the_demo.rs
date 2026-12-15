//! Dismiss on the intent line, on the demo project: a refused line dismissed while Place runs ends Place too, so the
//! next click on the page places nothing.

use crate::canvas::mouse::{doc, harness_with};
use egui_kittest::kittest::Queryable;

#[test]
fn dismiss_ends_the_running_place_tool() {
    let tmp = tempfile::Builder::new().prefix("ecad-dismiss-demo-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().set_cad_chrome(false);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let devices = doc(&mut h).devices().len();
    let _ = h.state_mut().submit_command("place");
    h.run_steps(2);
    assert!(h.state().cad.session.running.is_some(), "Place runs");
    // A symbol name that does not exist: refused on the intent line.
    let _ = h.state_mut().submit_command("nosuchsymbol");
    h.run_steps(3);
    let dismiss = h.query_by_label(ecad_app::shell::intent::DISMISS);
    assert!(dismiss.is_some(), "the refusal offers Dismiss");
    dismiss.unwrap().click();
    h.run_steps(3);
    assert!(h.state().cad.session.running.is_none(), "Dismiss ended Place");
    assert_eq!(doc(&mut h).devices().len(), devices, "nothing placed");
}
