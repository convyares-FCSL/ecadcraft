//! Pair, Group and Ungroup on the cores picked in Wiring ▸ Cables, on the ribbon and with a right-click, on the demo
//! (docs/user/cables.md, "Screen, pairs and length").

use ecad_model::CableId;
use eframe::egui::Modifiers;
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::canvas::mouse::{Deltas, doc, head};
use crate::shell::on_the_demo::{ribbon, ribbon_greyed};
use crate::wires::rating::H;
use crate::wires::volt_drop::{demo, run};

/// Wiring ▸ Cables on a new cable of the demo with `cores`.
pub(crate) fn with_cable(h: &mut H, cores: &str) -> CableId {
    let v = run(h, "cablenew", serde_json::json!({"tag": "-W09", "cores": cores}));
    let k = CableId::parse(v["cable"].as_str().unwrap()).unwrap();
    crate::pages::project_workspace::show(h, ecad_app::shell::ListsView::Cables);
    h.run_steps(4);
    let i = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == k).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([i]);
    h.run_steps(6);
    k
}

/// The row of core `label` clicked, with `modifiers`; by the other button when `right`.
pub(crate) fn click_core(h: &mut H, label: &str, modifiers: Modifiers, right: bool) {
    let row = h
        .query_all_by_role(Role::Row)
        .find(|n| n.accesskit_node().label().is_some_and(|l| l.split(", ").next() == Some(label)))
        .unwrap_or_else(|| panic!("the core row {label}"));
    if right {
        row.click_secondary()
    } else {
        row.click_modifiers(modifiers)
    }
    h.run_steps(4);
}

fn groups(h: &mut H, k: CableId) -> Vec<Option<u16>> {
    doc(h).cables()[&k].cores.iter().map(|c| c.group).collect()
}

#[test]
fn the_picked_cores_are_paired_grouped_and_taken_out() {
    let (_t, mut h) = demo(Deltas::default());
    let h = &mut h;
    let k = with_cable(h, "BN, WH, GN, YE, GY");
    let all = ["Pair", "Group", "Ungroup"];
    let greyed = |h: &H| all.map(|b| ribbon_greyed(h, b));
    assert_eq!(greyed(h), [true, true, true], "no core is picked");
    click_core(h, "BN", Modifiers::NONE, false);
    assert_eq!(greyed(h), [true, true, true], "one core, in no group");
    click_core(h, "WH", Modifiers::COMMAND, false);
    assert_eq!(greyed(h), [false, false, true]);
    let n = head(h);
    ribbon(h, "Pair");
    assert_eq!(head(h), n + 1, "one step");
    assert_eq!(groups(h, k), [Some(1), Some(1), None, None, None]);

    // With a right-click on one of the cores picked.
    click_core(h, "GN", Modifiers::NONE, false);
    for core in ["YE", "GY"] {
        click_core(h, core, Modifiers::COMMAND, false);
    }
    assert_eq!(greyed(h), [true, false, true], "three cores are no pair");
    click_core(h, "YE", Modifiers::NONE, true);
    let item = |h: &H, words: &str| h.query_all_by_label(words).last().unwrap().accesskit_node().is_disabled();
    assert!(item(h, "Pair") && !item(h, "Group") && item(h, "Ungroup"));
    h.query_all_by_label("Group").last().unwrap().click();
    h.run_steps(4);
    assert_eq!(groups(h, k), [Some(1), Some(1), Some(2), Some(2), Some(2)], "the next number that is free");

    click_core(h, "BN", Modifiers::NONE, false);
    ribbon(h, "Ungroup");
    assert_eq!(groups(h, k), [None, Some(1), Some(2), Some(2), Some(2)]);
}
