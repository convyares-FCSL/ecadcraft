//! What a person sees of a location as the place that holds what is under it (docs/user/locations.md, "Levels"): the
//! Devices panel's groups in one another, the devices still to place in a panel, and the BOM rolled up to a level.

use ecad_app::devices::panel::NOT_IN_PANEL_GROUP;
use ecad_app::shell::ListsView;
use ecad_app::shell::state::LeftTab;
use ecad_electrical::defaults::bom::RollUp;
use ecad_electrical::reports::bom::Setup;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use crate::canvas::mouse::{Deltas, shot};
use crate::common::{get_by_key, has_key};
use crate::pages::project_panel::{doc, ok};
use crate::shell::on_the_demo::{H, ribbon};

/// Cabinets in two rooms of one site, one with a door, each device with its part, and an enclosure for the first.
fn site(deltas: &Deltas) -> H {
    let mut h = crate::common::harness(crate::common::Opts::new().size(1920.0, 1080.0).deltas(Some(deltas.clone())));
    let at = ["+SITE+R1+CP1", "+SITE+R1+CP1", "+SITE+R1+CP1+DOOR", "+SITE+R1+CP2", "+SITE+R2+CP3", "+SITE+R2+CP10"];
    for (i, at) in at.into_iter().enumerate() {
        let x = 60 + 40 * i;
        ok(&mut h, &format!(r#"place {{"symbol":"coil","at":[{x},100],"tag":"-K{}"}}"#, i + 1));
        let d = doc(&mut h).components_tagged(&format!("-K{}", i + 1))[0].hex();
        for (key, value) in [("location", at), ("description", "Contactor"), ("size", "45x90x75")] {
            ok(&mut h, &format!(r#"setprop {{"device":"{d}","key":"{key}","value":"{value}"}}"#));
        }
        ok(&mut h, &format!(r#"partset {{"device":"{d}","manufacturer":"Generic","manufacturer_part_no":"KM-9","pack_size":"5"}}"#));
    }
    h
}

fn picture(h: &H, deltas: &Deltas, name: &str) {
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS") {
        shot(h, deltas, &std::path::Path::new(&dir).join(name));
    }
}

/// The groups shown, as `<designation>: <count>`, in order.
fn groups(h: &H) -> Vec<String> {
    let of = h.query_all_by_label_contains("Group +").filter_map(|n| n.accesskit_node().label());
    of.map(|l| l.trim_start_matches("Group ").to_string()).collect()
}

#[test]
fn the_devices_panel_lists_each_location_in_the_one_above_it() {
    let deltas = Deltas::default();
    let mut h = site(&deltas);
    h.state_mut().toggle_panel(LeftTab::Devices);
    h.run_steps(6);
    let all = [
        "+SITE: 6",
        "+SITE+R1: 4",
        "+SITE+R1+CP1: 3",
        "+SITE+R1+CP1+DOOR: 1",
        "+SITE+R1+CP2: 1",
        "+SITE+R2: 2",
        "+SITE+R2+CP3: 1",
        "+SITE+R2+CP10: 1",
    ];
    assert_eq!(groups(&h), all, "the tree's order, each with what is under it");
    picture(&h, &deltas, "levels-devices.png");
    h.get_by_label("Group +SITE+R1: 4").click();
    h.run_steps(4);
    assert_eq!(groups(&h), ["+SITE: 6", "+SITE+R1: 4", "+SITE+R2: 2", "+SITE+R2+CP3: 1", "+SITE+R2+CP10: 1"], "folded with what is in it");

    // Show devices of a location offers its branch, here and in the Devices table.
    h.state_mut().show_devices_of("+SITE+R2");
    h.run_steps(6);
    let found: Vec<_> = h.state().panel.devices.entries().into_iter().filter_map(|e| e.shown()).collect();
    assert_eq!(found, ["-K05", "-K06"]);
}

#[test]
fn a_panel_waits_for_the_devices_of_the_locations_in_it() {
    let deltas = Deltas::default();
    let mut h = site(&deltas);
    ok(&mut h, r#"newpage {"location":"+SITE+R1+CP1"}"#);
    let page = doc(&mut h).pages().iter().find(|(_, p)| p.kind.enclosure().is_some()).map(|(id, _)| *id).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.state_mut().toggle_panel(LeftTab::Devices);
    h.run_steps(8);
    assert_eq!(h.state().panel.devices.panel.as_ref().unwrap().to_place.len(), 3, "the door's device with the cabinet's two");
    for (tag, x) in [("-K01", 100), ("-K03", 250)] {
        let d = doc(&mut h).components_tagged(tag)[0].hex();
        ok(&mut h, &format!(r#"placefootprint {{"device":"{d}","at":[{x},300]}}"#));
    }
    h.run_steps(6);
    assert_eq!(h.state().panel.devices.panel.as_ref().unwrap().to_place.len(), 1);
    assert!(has_key(&h, NOT_IN_PANEL_GROUP));
    picture(&h, &deltas, "levels-panel.png");
}

#[test]
fn the_bom_is_rolled_up_to_a_room_in_its_pages_properties() {
    let deltas = Deltas::default();
    let mut h = site(&deltas);
    h.state_mut().show_project_tab(ListsView::Reports);
    h.run_steps(8);
    picture(&h, &deltas, "levels-bom-cabinets.png");
    // It is the report's: picked in the Properties of its page.
    ok(&mut h, r#"newpage {"report":"Parts list"}"#);
    let d = doc(&mut h);
    let of_parts = |p: &ecad_model::PageId| d.pages()[p].kind.report() == Some(ecad_model::objects::report::PARTS_LIST);
    let page = d.page_order().iter().copied().find(of_parts).unwrap();
    h.state_mut().choose_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(8);
    ribbon(&mut h, "Group");
    get_by_key(&h, ecad_app::reports::report_choices::ROLL_UP).click();
    h.run_steps(6);
    h.get_by_label("Level 2, as +SITE+R1").click();
    h.run_steps(6);
    picture(&h, &deltas, "levels-bom-properties.png");
    h.state_mut().show_project_tab(ListsView::Reports);
    h.run_steps(8);
    assert_eq!(Setup::of(&doc(&mut h)).roll_up, RollUp::Two);
    assert!(h.query_all_by_label_contains("+SITE+R1+CP1").next().is_none(), "no cabinet has a row of its own");
    assert!(h.query_all_by_label_contains("+SITE+R2").next().is_some());
    assert_eq!(h.query_all_by_label_contains("1 pack of 5").count(), 2, "one for each room, not one for each cabinet");
    picture(&h, &deltas, "levels-bom-rooms.png");
}
