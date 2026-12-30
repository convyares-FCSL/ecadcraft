//! Pair, Group and Ungroup on the cores picked in Wiring ▸ Cables, on the ribbon and with a right-click, on the demo
//! (docs/user/cables.md, "Screen, pairs and length"), and the size typed for them ("Cores of more than one size").

use ecad_model::CableId;
use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers};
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

/// The Size cell of core `label` edited: `typed` and Enter, or with none the first choice taken, as the cable type.
fn size_typed(h: &mut H, label: &str, typed: Option<&str>) {
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().cables;
    let core = ecad_electrical::reports::kept::CoreColumn::Core.header();
    let k = v.cores.rows.keys.iter().copied().find(|k| v.cores.rows.text(*k, core) == label).unwrap();
    assert!(v.core_table.start_edit(&v.cores, k, ecad_app::cables::list::SIZE));
    h.run_steps(4);
    match typed {
        Some(size) => {
            h.event(eframe::egui::Event::Text(size.into()));
            h.run_steps(2);
            h.key_press(Key::Enter);
        }
        None => h.get_by_label("As the cable type").click(),
    }
    h.run_steps(6);
}

fn size_shown(h: &H, label: &str) -> String {
    let v = &h.state().dialogs.reports.as_ref().unwrap().cables;
    let core = ecad_electrical::reports::kept::CoreColumn::Core.header();
    let k = v.cores.rows.keys.iter().copied().find(|k| v.cores.rows.text(*k, core) == label).unwrap();
    use ecad_widgets::table::TableSource;
    match v.cores.cell(k, ecad_app::cables::list::SIZE) {
        ecad_widgets::table::Cell::Input(s) => s,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_size_typed_on_one_of_the_picked_cores_is_theirs_all() {
    let (_t, mut h) = demo(Deltas::default());
    let h = &mut h;
    let k = with_cable(h, "6G2.5");
    click_core(h, "4", Modifiers::NONE, false);
    click_core(h, "5", Modifiers::COMMAND, false);
    let n = head(h);
    size_typed(h, "5", Some("1.5"));
    assert_eq!(head(h), n + 1, "one step");
    let own = |h: &mut H| doc(h).cables()[&k].cores.iter().map(|c| c.size.map(|s| s.to_string()).unwrap_or_default()).collect::<Vec<_>>();
    assert_eq!(own(h), ["", "", "", "1.5", "1.5", ""]);
    assert_eq!(["3", "4", "GNYE"].map(|c| size_shown(h, c)), ["2.5 mm²", "1.5 mm²", "2.5 mm²"]);
    let v = &h.state().dialogs.reports.as_ref().unwrap().cables;
    let drawn = v.drawing(v.selected().unwrap());
    assert!(drawn.words.contains("4G2.5+2x1.5"), "{}", drawn.words);
    assert_eq!(drawn.cores[3].size.as_deref(), Some("1.5 mm²"));

    // A core that is not one of those picked is edited alone.
    size_typed(h, "1", Some("4"));
    assert_eq!(own(h), ["4", "", "", "1.5", "1.5", ""]);
    click_core(h, "1", Modifiers::NONE, false);
    for core in ["4", "5"] {
        click_core(h, core, Modifiers::COMMAND, false);
    }
    size_typed(h, "1", None);
    assert_eq!(own(h), [""; 6]);
    let v = &h.state().dialogs.reports.as_ref().unwrap().cables;
    assert_eq!(v.drawing(v.selected().unwrap()).cores[3].size, None, "all of one size: it is not said on each");
}
