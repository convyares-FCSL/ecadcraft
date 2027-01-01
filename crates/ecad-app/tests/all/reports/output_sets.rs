//! Publish's output sets on the demo: made, ticked, switched, renamed and deleted from the window, and there again when
//! the project is opened again.

use ecad_app::publish;
use ecad_app::shell::Workspace;
use ecad_model::OutputSetId;

use crate::canvas::mouse::{Deltas, harness_with, shot};
use crate::common::{get_by_key, has_key};
use crate::pages::project_panel::{doc, head};
use crate::shell::on_the_demo::{H, ribbon, ribbon_greyed};

fn open(h: &mut H) {
    h.state_mut().set_workspace(Workspace::Release);
    h.run_steps(8);
}

fn press(h: &mut H, id: &str) {
    get_by_key(h, id).click();
    h.run_steps(6);
}

fn shown(h: &H) -> OutputSetId {
    h.state().publish.sets.shown.expect("a set is shown")
}

fn type_name(h: &mut H, name: &str) {
    h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::A);
    get_by_key(h, publish::SET_NAME).type_text(name);
    h.run_steps(2);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(6);
}

fn sheets(h: &H) -> usize {
    h.state().dialogs.print_book.as_ref().map_or(0, |d| d.sheets)
}

#[test]
fn a_set_keeps_its_pages_and_settings_and_publish_starts_with_the_last_one() {
    let tmp = tempfile::Builder::new().prefix("ecad-output-sets-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(6);
    open(&mut h);
    let all = sheets(&h);
    assert!(all > 2 && ribbon_greyed(&h, "Rename") && ribbon_greyed(&h, "Delete"), "Full booklet is no set");

    ribbon(&mut h, "New set");
    let customer = shown(&h);
    type_name(&mut h, "Customer");
    assert_eq!(doc(&mut h).output_sets()[&customer].settings.name.as_str(), "Customer");

    // A tick and a switch are the set's own, each one step.
    let page = doc(&mut h).page_order()[0];
    let at = head(&mut h);
    press(&mut h, &format!("{}.{}.include", publish::PAGE, page.hex()));
    assert_eq!(head(&mut h), at + 1);
    press(&mut h, publish::LAYERS[0].1);
    press(&mut h, "publish.print.date");
    press(&mut h, "publish.print.draft");
    let set = doc(&mut h).output_sets()[&customer].clone();
    assert!(
        !set.has(page, 0) && set.settings.watermark && set.settings.print_date && set.settings.without.contains(&publish::LAYERS[0].0),
        "{set:?}"
    );
    assert_eq!(head(&mut h), at + 4);
    let own = ecad_electrical::defaults::print::Marks::of_project(&doc(&mut h));
    assert_eq!(own, ecad_electrical::defaults::print::Marks::default(), "the project's own pages carry neither");
    assert_eq!(sheets(&h), all - 1);
    if let Some(out) = crate::pages::project_panel::shots() {
        h.run_steps(30);
        let _ = shot(&h, &deltas, &out.join("rep6-output-sets.png"));
    }

    // Undo shows the set as it was.
    h.state_mut().cad.run("undo", serde_json::json!({})).unwrap();
    h.run_steps(6);
    assert!(!h.state().publish.excluded.is_empty() && !doc(&mut h).output_sets()[&customer].settings.watermark);

    // A copy is a set of its own; Full booklet has every page and the project's settings.
    ribbon(&mut h, "Duplicate");
    let copy = shown(&h);
    assert_ne!(copy, customer);
    assert_eq!(sheets(&h), all - 1);
    press(&mut h, publish::SET_FULL);
    assert_eq!(sheets(&h), all);
    let at = head(&mut h);
    press(&mut h, &format!("{}.{}.include", publish::PAGE, page.hex()));
    assert_eq!(head(&mut h), at, "Full booklet's ticks are not the project's");

    // Deleted in one step, and back with one undo.
    press(&mut h, &format!("{}.{}", publish::SET, copy.hex()));
    ribbon(&mut h, "Delete");
    assert!(h.state().publish.sets.shown.is_none() && !has_key(&h, &format!("{}.{}", publish::SET, copy.hex())));
    h.state_mut().cad.run("undo", serde_json::json!({})).unwrap();
    h.run_steps(6);
    assert!(has_key(&h, &format!("{}.{}", publish::SET, copy.hex())));

    // Opened again, Publish starts with the set shown last.
    press(&mut h, &format!("{}.{}", publish::SET, customer.hex()));
    let export = h.state().dialogs.print_book.as_ref().map(|d| d.path.clone()).unwrap_or_default();
    assert!(export.ends_with("26014-E-101 Customer.pdf"), "a file of its own: {export}");
    let printed = h.state_mut().print_from_dialog().unwrap();
    assert_eq!(printed.sheets, all - 1);
    press(&mut h, publish::FORMAT_DXF);
    press(&mut h, publish::DXF_EXPLODE);
    assert!(doc(&mut h).output_sets()[&customer].settings.explode, "symbols without blocks, for this set");
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = shot(&h, &deltas, &out.join("rep18-explode-symbols.png"));
    }
    h.state_mut().close_project();
    h.run_steps(4);
    h.state_mut().open_project(&path).unwrap();
    open(&mut h);
    assert_eq!(shown(&h), customer);
    assert_eq!(sheets(&h), all - 1);
    assert!(h.state().publish.dxf && h.state().publish.dxf_explode);
}
