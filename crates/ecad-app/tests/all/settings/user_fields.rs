//! User fields on the demo: named in Settings ▸ Your own fields, filled in on an object's panel and in its list, and a
//! column of the BOM once it is ticked.

use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::canvas::mouse::Deltas;
use crate::common::{get_by_key, has_key, save_both};
use crate::pages::project_panel::{doc, head};
use crate::plc::set_in_properties_on_the_demo::reads;
use crate::reports::part_lines::{in_devices, k01_in_draw, run, type_into};
use crate::shell::on_the_demo::{H, demo};
use crate::terminal_strips::menus_on_the_demo::{five, pick_terminals};
use ecad_app::settings::{Section, user_field_kinds, user_fields};
use ecad_app::shell::{ListsView, Tab, Workspace};
use ecad_app::workspace::detail::DETAIL_FIELD;
use ecad_model::objects::fields::{FieldId, Object};
use ecad_model::{UserFieldKind, UserFieldNo as No};

/// Name `field` in Settings.
fn name(h: &mut H, field: &str, words: &str) {
    h.state_mut().open_settings(Section::Fields);
    h.run_steps(4);
    type_into(h, &format!("{}.{field}", user_fields::NAME), words);
    h.state_mut().close_settings();
    h.run_steps(4);
}

#[test]
fn a_device_s_field_is_named_filled_in_and_listed() {
    use ecad_app::reports::panel;
    let (_tmp, mut h, _) = demo("user-fields");
    let k = k01_in_draw(&mut h);
    let entry = "ecad.props.device.user.1";
    assert!(!has_key(&h, entry), "no name, not shown");
    let before = head(&mut h);
    name(&mut h, "device.user_1", "Panel row");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    h.state_mut().settings.inspector.folded.set_folded("device-user", false, false);
    h.run_steps(4);
    type_into(&mut h, entry, "Row 3");
    assert_eq!(doc(&mut h).devices()[&k].user[&No::One].as_str(), "Row 3");
    // The Devices list has it as a column, typed there too, and finds it.
    in_devices(&mut h, k);
    let find = |h: &mut H, words: &str| {
        h.state_mut().panel.devices.filter = words.into();
        h.run_steps(4);
        h.state().panel.devices.table.view.visible_keys()
    };
    assert_eq!(find(&mut h, "row 3"), [k]);
    find(&mut h, "");
    // Renamed, its value is under the new name; cleared, it is out of sight and kept.
    name(&mut h, "device.user_1", "Row");
    assert_eq!(doc(&mut h).devices()[&k].user[&No::One].as_str(), "Row 3");
    // The BOM has a column for it once it is ticked.
    h.state_mut().panel_action(ecad_app::pages::project_panel::Action::Reports);
    h.run_steps(4);
    let column = |h: &H| {
        let t = h.state().dialogs.reports.as_ref().unwrap().shown_table();
        let at = (0..t.headers.len()).find(|i| t.heading(*i) == "Row")?;
        Some(t.rows.iter().filter(|r| r[at].text == "Row 3").count())
    };
    assert_eq!(column(&h), None);
    get_by_key(&h, panel::COLUMNS).click();
    h.run_steps(3);
    get_by_key(&h, &format!("{}.device.user_1", panel::COLUMN_USER)).click();
    h.run_steps(5);
    assert!(column(&h).is_some_and(|n| n > 0), "the rows -K01 buys");
    run(&mut h, "fieldrule", json!({"field": "device.user_1", "name": ""}));
    h.run_steps(4);
    assert_eq!(column(&h), None, "a field with no name is on no report");
    in_devices(&mut h, k);
    assert_eq!(find(&mut h, "row 3"), []);
}

/// A cable's and an enclosure's panel each write their own type's field.
#[test]
fn a_cable_s_and_an_enclosure_s_panel_have_their_own_fields() {
    let (_tmp, mut h, _) = demo("user-fields-panels");
    run(&mut h, "fieldrule", json!({"field": "cable.user_2", "name": "Drum"}));
    run(&mut h, "fieldrule", json!({"field": "enclosure.user_2", "name": "Key"}));
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([0]);
    h.run_steps(6);
    let entry = format!("{DETAIL_FIELD}.user.2");
    type_into(&mut h, &entry, "D-7");
    assert_eq!(doc(&mut h).cables().values().filter(|c| c.user.get(&No::Two).is_some_and(|v| v.as_str() == "D-7")).count(), 1);
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Panels);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::PanelsManager);
    h.run_steps(8);
    type_into(&mut h, &entry, "3524E");
    assert_eq!(doc(&mut h).enclosures().values().filter(|e| e.user.get(&No::Two).is_some_and(|v| v.as_str() == "3524E")).count(), 1);
}

/// Pick `option` in the choice `id`.
fn choose(h: &mut H, id: &str, option: &str) {
    // The ten types are longer than the window.
    get_by_key(h, id).scroll_to_me();
    h.run_steps(20);
    get_by_key(h, id).click();
    h.run_steps(4);
    let found = h.query_all_by_label(option).last();
    found.unwrap_or_else(|| panic!("{id}: {option}")).click();
    h.run_steps(4);
}

/// The kind and the tick are set beside the name. A wire's, a terminal's and a location's own panel offer a list's values, keep
/// one that does not fit and say so, and their lists have a column and find it.
#[test]
fn a_kind_and_the_printing_are_set_and_wires_terminals_and_locations_are_filled_in() {
    let deltas = Deltas::default();
    let (_tmp, mut h, strip) = five(&deltas);
    let entry = format!("{DETAIL_FIELD}.user.1");
    for (object, words) in [("wire", "Fitted"), ("terminal_block", "Torque"), ("location", "Room"), ("connector", "Hood"), ("plc", "Firmware")] {
        run(&mut h, "fieldrule", json!({"field": format!("{object}.user_1"), "name": words}));
    }

    h.state_mut().open_settings(Section::Fields);
    h.run_steps(6);
    choose(&mut h, &format!("{}.wire.user_1", user_field_kinds::KIND), "One of a list");
    type_into(&mut h, &format!("{}.wire.user_1", user_field_kinds::CHOICES), "Shop; Site");
    choose(&mut h, &format!("{}.terminal_block.user_1", user_field_kinds::KIND), "Number");
    let prints = "Wires: User field 1: Prints";
    h.get_by_label(prints).scroll_to_me();
    h.run_steps(20);
    h.get_by_label(prints).click();
    h.run_steps(4);
    let doc_now = doc(&mut h);
    let rule = |f: FieldId| doc_now.settings().fields[&f].clone();
    assert!(matches!(&rule(FieldId::User(Object::Wire, No::One)).kind, Some(UserFieldKind::List(v)) if v.len() == 2));
    assert_eq!(rule(FieldId::User(Object::Wire, No::One)).prints, Some(true));
    assert_eq!(rule(FieldId::User(Object::TerminalBlock, No::One)).kind, Some(UserFieldKind::Number));
    save_both(&mut h, &deltas, "settings");
    h.state_mut().close_settings();
    h.run_steps(4);

    // A terminal: a word in a number's field stays, and the panel says so.
    pick_terminals(&mut h, &["2"]);
    h.run_steps(4);
    type_into(&mut h, &entry, "hand tight");
    let held = |h: &mut H| match &doc(h).devices()[&strip].device_type {
        ecad_model::DeviceType::TerminalStrip(s) => s.blocks().find_map(|(_, b)| b.user.get(&No::One).map(ToString::to_string)),
        _ => None,
    };
    assert_eq!(held(&mut h).as_deref(), Some("hand tight"));
    assert!(reads(&h, "Not a number"));
    save_both(&mut h, &deltas, "terminal");

    // A wire: a value of the list.
    h.state_mut().set_workspace(Workspace::Wiring);
    h.state_mut().shell.state.set_tab(Tab::Wires);
    h.run_steps(8);
    let wires = &mut h.state_mut().dialogs.reports.as_mut().unwrap().wires;
    let at = (0..wires.source.ids.len()).find(|k| wires.source.rows.text(*k, "Wire number") == "24V-02").expect("a wire of the demo");
    wires.table.reveal(&[at]);
    h.run_steps(8);
    h.query_all_by_label_contains("24V-02").next().expect("its row").click();
    h.run_steps(8);
    type_into(&mut h, &entry, "Yard");
    assert_eq!(doc(&mut h).wires().values().filter(|w| w.user.get(&No::One).is_some_and(|v| v.as_str() == "Yard")).count(), 1);
    assert!(reads(&h, "Not in the list"));
    save_both(&mut h, &deltas, "wire");

    // A location.
    h.state_mut().set_workspace(Workspace::Devices);
    h.state_mut().shell.state.set_tab(Tab::Structure);
    h.run_steps(8);
    let tag = doc(&mut h).project().locations[0].tag.to_string();
    h.query_all_by_label_contains(&tag).next().expect("a location of the demo").click();
    h.run_steps(8);
    type_into(&mut h, &entry, "Room 3");
    assert_eq!(doc(&mut h).project().locations.iter().filter(|l| l.user.contains_key(&No::One)).count(), 1);
    save_both(&mut h, &deltas, "location");
}
