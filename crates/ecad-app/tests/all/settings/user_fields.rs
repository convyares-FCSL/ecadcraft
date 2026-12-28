//! User fields on the demo: named in Settings ▸ User fields, filled in on an object's panel and in its list, and a
//! column of the BOM once it is ticked.

use serde_json::json;

use crate::common::{get_by_key, has_key};
use crate::pages::project_panel::{doc, head};
use crate::reports::part_lines::{in_devices, k01_in_draw, run, type_into};
use crate::shell::on_the_demo::{H, demo};
use ecad_app::settings::{Section, user_fields};
use ecad_app::shell::ListsView;
use ecad_app::workspace::detail::DETAIL_FIELD;
use ecad_model::UserFieldNo as No;

/// Name `field` in Settings.
fn name(h: &mut H, field: &str, words: &str) {
    h.state_mut().open_settings(Section::UserFields);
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
