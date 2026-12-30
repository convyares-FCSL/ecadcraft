//! The box **Cores** in the Properties of a cable (docs/user/cables.md, "Cores of more than one size"), on the demo.
//! `ECAD_TESTER_SHOTS` takes the pictures.

use egui::{Key, Modifiers};
use egui_kittest::kittest::NodeT;

use crate::cables::cores_together::with_cable;
use crate::canvas::mouse::{Deltas, doc, head};
use crate::common::ById;
use crate::pages::project_panel::take;
use crate::wires::rating::H;
use crate::wires::volt_drop::{demo, run};

const CORES: &str = "ecad.project.detail.cable.cores";

/// `text` typed over what the box says, and Enter.
fn type_over(h: &mut H, text: &str) {
    h.get_by_id(CORES).click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    h.get_by_id(CORES).type_text(text);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(6);
}

#[test]
fn the_cores_box_says_two_sizes_and_takes_them_typed() {
    let deltas = Deltas::default();
    let (_t, mut h) = demo(deltas.clone());
    let h = &mut h;
    let k = with_cable(h, "6G2.5");
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.details = true;
    h.run_steps(6);
    let says = |h: &H| h.get_by_id(CORES).accesskit_node().value().unwrap_or_default();
    assert_eq!(says(h), "6G2.5");
    run(h, "coreedit", serde_json::json!({"cable": k.hex(), "cores": ["4", "5"], "size": "1.5"}));
    h.run_steps(6);
    assert_eq!(says(h), "4G2.5+2x1.5");
    let _ = take(h, &deltas, "1-cores-box.png");

    let before = head(h);
    type_over(h, "5G2.5+2x1.5");
    assert_eq!((says(h).as_str(), head(h)), ("5G2.5+2x1.5", before + 1));
    assert_eq!(doc(h).cables()[&k].cores.len(), 7);
    type_over(h, "5G2.5+thick");
    assert_eq!(head(h), before + 1, "nothing is written");
    let why = h.state().dialogs.reports.as_ref().unwrap().cables.edit.error.clone().unwrap().1;
    assert!(why.contains("does not read") && why.contains("4G2.5+2x1.5"), "{why}");
    let _ = take(h, &deltas, "2-cores-box-refused.png");
}
