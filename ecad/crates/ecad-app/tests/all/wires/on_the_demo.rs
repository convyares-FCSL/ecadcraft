//! Wires drawn by the UI on the demo project (`ecad-demo` writes it): the Wire tool's Potential keyword, then
//! clicks; the wire carries the potential into the wire list, the Wires table and the label on the sheet. The tool
//! stays on after each wire until Esc, and a double-click ends a line with an open end.

use ecad_app::shell::ListsView;
use ecad_model::WireId;
use serde_json::json;

use crate::canvas::mouse::{button, prompt, screen, type_enter};
use crate::common::click;
use crate::pages::project_panel::{doc, ok};
use crate::shell::on_the_demo::{H, demo};

/// Page 1 of the demo with two coils placed clear of its drawing, -K09 at (150, 60) and -K10 at (180, 60) (A1 10
/// above, A2 10 below), and the view round them.
fn coils_on_page_one(h: &mut H) {
    ok(h, r#"place {"symbol":"coil","at":[150,60],"tag":"K09"}"#);
    ok(h, r#"place {"symbol":"coil","at":[180,60],"tag":"K10"}"#);
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [100, 30], "p2": [200, 110]})).unwrap();
    h.run_steps(3);
}

/// The Wire tool started from the strip, with potential `L1` chosen by its keyword.
fn wire_tool_with_l1(h: &mut H) {
    button(h, "Wire (W)");
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.to_lowercase()), Some("wire".into()), "the Wire tool runs");
    type_enter(h, "P");
    assert!(prompt(h).starts_with("Potential for new wires"), "{}", prompt(h));
    type_enter(h, "L1");
}

/// Clicks at each model point in turn.
fn clicks(h: &mut H, at: &[(f64, f64)]) {
    for (x, y) in at {
        let p = screen(h, *x, *y);
        click(h, p);
    }
}

/// The wires not in `before`.
fn new_wires(h: &mut H, before: &std::collections::BTreeSet<WireId>) -> Vec<WireId> {
    doc(h).wires().keys().filter(|w| !before.contains(w)).copied().collect()
}

/// `wire` is in the wire list with potential L1 and the L1 wire type's colour and size, Wiring ▸ Wires groups it
/// under L1, and its label on the sheet shows L1.
fn carries_l1(h: &mut H, wire: WireId) {
    let row = h.state_mut().cad.run("wirelist", json!({})).unwrap();
    let rows = row["rows"].as_array().cloned().unwrap_or_default();
    let r = rows.iter().find(|r| r.to_string().contains(&wire.hex())).unwrap_or_else(|| panic!("the wire is listed: {row}"));
    assert_eq!(r["potential"].as_str(), Some("L1"), "{r}");
    assert_eq!(r["colour"].as_str(), Some("BN"), "the L1 type's colour: {r}");
    assert!(r["cross_section"].as_str().is_some_and(|s| s.starts_with("2.5")), "the L1 type's size: {r}");
    h.state_mut().show_project_tab(ListsView::Wires);
    h.run_steps(6);
    let w = &h.state().dialogs.reports.as_ref().unwrap().wires;
    assert_eq!(w.table.view.group_by(), Some(ecad_app::wires::list::POTENTIAL));
    let k = w.source.ids.iter().position(|c| *c == wire).expect("the Wires table lists it");
    assert_eq!(w.source.rows.text(k, "Potential"), "L1");
    let d = doc(h);
    let label = ecad_model::connectivity::wiring::label_with(&d, wire, None, None).map(|l| l.text).unwrap_or_default();
    assert!(label.contains("L1"), "the sheet label shows the potential: {label:?}");
}

/// Wire tool, Potential, `L1`, then -K09:A2 and -K10:A2: the wire carries L1 everywhere it is shown.
#[test]
fn a_potential_chosen_in_the_wire_tool_reaches_the_lists_and_the_sheet() {
    let (mut h, dir, _) = demo("m1");
    coils_on_page_one(&mut h);
    let before = doc(&mut h).wires().keys().copied().collect();
    wire_tool_with_l1(&mut h);
    clicks(&mut h, &[(150.0, 50.0), (180.0, 50.0)]);
    let new = new_wires(&mut h, &before);
    assert_eq!(new.len(), 1, "one wire drawn: {:?}", h.state().cad.session.log.iter().rev().take(3).collect::<Vec<_>>());
    carries_l1(&mut h, new[0]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Wire tool, Potential, `L1`, a free point then -K09:A1 (a line with a free end, no wire yet), then from that free
/// end on to -K10:A1: the wire that forms carries L1.
#[test]
#[ignore = "known fault: a free line drops the potential chosen for it"]
fn a_potential_chosen_for_a_free_line_reaches_the_wire_it_becomes() {
    let (mut h, dir, _) = demo("m1f");
    coils_on_page_one(&mut h);
    let before = doc(&mut h).wires().keys().copied().collect();
    wire_tool_with_l1(&mut h);
    clicks(&mut h, &[(120.0, 90.0), (150.0, 70.0)]);
    assert!(new_wires(&mut h, &before).is_empty(), "a line with a free end carries no wire");
    // Back to auto, so only the line can give the wire its potential.
    button(&mut h, "Wire (W)");
    type_enter(&mut h, "P");
    type_enter(&mut h, "auto");
    clicks(&mut h, &[(120.0, 90.0), (180.0, 70.0)]);
    let new = new_wires(&mut h, &before);
    assert_eq!(new.len(), 1, "the wire forms: {:?}", h.state().cad.session.log.iter().rev().take(3).collect::<Vec<_>>());
    carries_l1(&mut h, new[0]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Wire tool: -K09:A2 to -K10:A2, then -K09:A1 to -K10:A1 in the same run (the tool stays on after each wire), then a
/// double-click on a free point ends a line there with an open end, and Esc with a line begun says it was dropped.
#[test]
fn the_wire_tool_stays_on_until_esc_and_a_double_click_ends_a_free_line() {
    let (mut h, dir, _) = demo("b1");
    coils_on_page_one(&mut h);
    let before = doc(&mut h).wires().keys().copied().collect();
    let routes = doc(&mut h).routes().len();
    button(&mut h, "Wire (W)");
    clicks(&mut h, &[(150.0, 50.0), (180.0, 50.0)]);
    assert!(prompt(&h).starts_with("Specify first point of wire"), "the tool waits for the next wire: {}", prompt(&h));
    clicks(&mut h, &[(150.0, 70.0), (165.0, 90.0), (180.0, 70.0)]);
    assert_eq!(new_wires(&mut h, &before).len(), 2, "two wires in one run");
    // A double-click on a free point: the line ends there.
    clicks(&mut h, &[(105.0, 75.0), (105.0, 45.0), (105.0, 45.0)]);
    assert!(prompt(&h).starts_with("Specify first point of wire"), "the double-click ended the line: {}", prompt(&h));
    assert_eq!(doc(&mut h).routes().len(), routes + 3, "the free line is kept");
    // Esc with a line begun: dropped, and said so.
    clicks(&mut h, &[(110.0, 40.0), (130.0, 40.0)]);
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
    assert!(h.state().cad.session.running.is_none(), "Esc ends the tool");
    let said = h.state().cad.session.log.iter().rev().take(3).cloned().collect::<Vec<_>>();
    assert!(said.iter().any(|l| l.starts_with("The line not finished was dropped")), "{said:?}");
    assert_eq!(doc(&mut h).routes().len(), routes + 3, "nothing drawn for the dropped line");
    let _ = std::fs::remove_dir_all(&dir);
}
