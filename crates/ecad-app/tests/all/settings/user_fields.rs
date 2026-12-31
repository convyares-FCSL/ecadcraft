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
use ecad_model::{UserFieldKind, UserFieldNo as No, Word as _};

/// Name `field` in Settings, in a row of its own that **+ Field** opens where it has none.
fn name(h: &mut H, field: &str, words: &str) {
    h.state_mut().open_settings(Section::Fields);
    h.run_steps(4);
    if !has_key(h, &format!("{}.{field}", user_fields::NAME)) {
        add(h, field.split('.').next().unwrap());
    }
    type_into(h, &format!("{}.{field}", user_fields::NAME), words);
    h.state_mut().close_settings();
    h.run_steps(4);
}

/// Press **+ Field** and choose what the field is on.
fn add(h: &mut H, object: &str) {
    get_by_key(h, user_fields::ADD).click();
    h.run_steps(4);
    get_by_key(h, &format!("{}.{object}", user_fields::ADD)).click();
    h.run_steps(4);
}

/// How many wires have a value in field `n`.
fn wires_with(h: &mut H, n: No) -> usize {
    doc(h).wires().values().filter(|w| w.user.contains_key(&n)).count()
}

/// The page has a row for each field with a name and no other: one line and the button while there is none, a row with the
/// cursor in its name from the button, and a type whose fields all have a name can't be chosen.
#[test]
fn the_page_is_one_table_of_the_fields_that_have_a_name() {
    use crate::common::keys;
    use eframe::egui::{Key, Modifiers};
    let deltas = Deltas::default();
    let (_tmp, mut h, _) = crate::terminal_strips::strip_tags_on_the_demo::demo_page_with(Some(deltas.clone()));
    let id = |what: &str, field: &str| format!("{what}.{field}");
    // Draw's ribbon has a tab called Number, as a kind is.
    h.state_mut().set_workspace(Workspace::Devices);
    h.run_steps(4);
    h.state_mut().open_settings(Section::Fields);
    h.run_steps(6);
    assert!(!has_key(&h, &id(user_fields::NAME, "device.user_1")), "no box for a field with no name");
    assert!(reads(&h, "A field of your own holds"));
    save_both(&mut h, &deltas, "empty");

    // The row opens with the cursor in its name; Enter writes it as one step.
    let before = head(&mut h);
    add(&mut h, "wire");
    assert_eq!(head(&mut h), before, "a row alone writes nothing");
    let entry = id(user_fields::NAME, "wire.user_1");
    assert!(get_by_key(&h, &entry).is_focused());
    get_by_key(&h, &entry).type_text("Fitted");
    h.run_steps(2);
    keys(&mut h, Modifiers::NONE, Key::Enter);
    h.run_steps(4);
    assert_eq!(head(&mut h), before + 1);
    // Esc puts a row away that has no name yet.
    add(&mut h, "wire");
    keys(&mut h, Modifiers::NONE, Key::Escape);
    h.run_steps(4);
    assert!(!has_key(&h, &id(user_fields::NAME, "wire.user_2")));
    assert_eq!(head(&mut h), before + 1);

    choose(&mut h, &id(user_field_kinds::KIND, "wire.user_1"), "One of a list");
    type_into(&mut h, &id(user_field_kinds::CHOICES, "wire.user_1"), "Shop; Site");
    get_by_key(&h, &id(user_field_kinds::PRINTS, "wire.user_1")).click();
    h.run_steps(4);
    for (field, words) in [("device.user_1", "Asset number"), ("terminal_block.user_1", "Torque"), ("page.user_1", "Reviewed by")] {
        name(&mut h, field, words);
    }
    h.state_mut().open_settings(Section::Fields);
    h.run_steps(6);
    choose(&mut h, &id(user_field_kinds::KIND, "terminal_block.user_1"), "Number");
    assert_eq!(doc(&mut h).settings().fields[&FieldId::User(Object::TerminalBlock, No::One)].kind, Some(UserFieldKind::Number));
    save_both(&mut h, &deltas, "four-fields");
    get_by_key(&h, user_fields::ADD).click();
    h.run_steps(6);
    save_both(&mut h, &deltas, "add");
    keys(&mut h, Modifiers::NONE, Key::Escape);
    h.run_steps(4);
    assert!(h.state().shell.settings_open, "Esc puts the menu away, not Settings");

    // All of a type's in use: it stands in the choice, greyed.
    for n in No::ALL {
        run(&mut h, "fieldrule", json!({"field": format!("cable.user_{}", n.word()), "name": format!("Cable {}", n.index())}));
    }
    h.run_steps(4);
    let was = head(&mut h);
    get_by_key(&h, user_fields::ADD).click();
    h.run_steps(6);
    assert!(reads(&h, "Cables: all 5 are in use"));
    save_both(&mut h, &deltas, "full");
    get_by_key(&h, &format!("{}.cable", user_fields::ADD)).click();
    h.run_steps(4);
    assert_eq!(head(&mut h), was);
    let rows = No::ALL.iter().filter(|n| has_key(&h, &format!("{}.cable.user_{}", user_fields::NAME, n.word()))).count();
    assert_eq!(rows, No::ALL.len());
}

/// With more fields than the page has room for there is a page bar under the table: every field is on one of its pages, and a new
/// one's row is brought into view with the cursor in its name.
#[test]
fn more_fields_than_fit_are_on_pages() {
    use ecad_widgets::paging;
    use eframe::egui::Id;
    let deltas = Deltas::default();
    let (_tmp, mut h, _) = crate::terminal_strips::strip_tags_on_the_demo::demo_page_with(Some(deltas.clone()));
    let fields: Vec<FieldId> = Object::WITH_USER_FIELDS.into_iter().flat_map(|o| No::ALL.iter().filter_map(move |n| n.field(o))).collect();
    let last = *fields.last().unwrap();
    for (i, f) in fields.iter().enumerate().filter(|(_, f)| **f != last) {
        run(&mut h, "fieldrule", json!({"field": f.word(), "name": format!("Field {i}")}));
    }
    h.state_mut().open_settings(Section::Fields);
    h.run_steps(6);
    let shown = |h: &H| fields.iter().filter(|f| has_key(h, &format!("{}.{}", user_fields::NAME, f.word()))).copied().collect::<Vec<_>>();
    let first = shown(&h);
    assert!(!first.is_empty() && first.len() < fields.len() - 1, "{} rows on the first page", first.len());
    assert!(get_by_key(&h, user_fields::ADD).rect().bottom() < h.ctx.content_rect().bottom(), "the button is in sight");
    save_both(&mut h, &deltas, "pages");
    let mut seen = first.clone();
    for page in 1..fields.len() {
        paging::set_page(&h.ctx, Id::unique(user_fields::PAGES), page);
        h.run_steps(4);
        let more: Vec<FieldId> = shown(&h).into_iter().filter(|f| !seen.contains(f)).collect();
        if more.is_empty() {
            break;
        }
        seen.extend(more);
    }
    assert_eq!(seen, fields[..fields.len() - 1], "each on one page, in order");

    paging::set_page(&h.ctx, Id::unique(user_fields::PAGES), 0);
    h.run_steps(4);
    add(&mut h, last.object().word());
    h.run_steps(4);
    assert!(get_by_key(&h, &format!("{}.{}", user_fields::NAME, last.word())).is_focused(), "its row is in view");
    save_both(&mut h, &deltas, "last-page");
}

/// Taking a name off asks where values are typed, says how many, and keeps them. The next field of that type is another one, so
/// they don't turn up under its name; **Name it again** brings them back.
#[test]
fn a_name_is_taken_off_and_its_values_stay() {
    use ecad_app::shell::sure;
    let deltas = Deltas::default();
    let (_tmp, mut h, _) = crate::terminal_strips::strip_tags_on_the_demo::demo_page_with(Some(deltas.clone()));
    run(&mut h, "fieldrule", json!({"field": "wire.user_1", "name": "Fitted"}));
    run(&mut h, "fieldrule", json!({"field": "wire.user_2", "name": "Checked by"}));
    let wire = doc(&mut h).wires().keys().next().unwrap().hex();
    run(&mut h, "setprop", json!({"wire": wire, "key": "user.1", "value": "Shop"}));
    assert_eq!(wires_with(&mut h, No::One), 1);
    h.state_mut().open_settings(Section::Fields);
    h.run_steps(6);
    let remove = |h: &mut H, field: &str| {
        get_by_key(h, &format!("{}.{field}", user_fields::REMOVE)).click();
        h.run_steps(4);
    };
    let named = |h: &mut H, n: No| doc(h).settings().fields.get(&FieldId::User(Object::Wire, n)).is_some_and(|r| r.name.is_some());
    // One nobody filled in goes at once.
    remove(&mut h, "wire.user_2");
    assert!(!named(&mut h, No::Two));
    remove(&mut h, "wire.user_1");
    assert!(named(&mut h, No::One), "asked first");
    assert!(reads(&h, "Wires: Fitted has 1 value."));
    save_both(&mut h, &deltas, "asks");
    get_by_key(&h, sure::YES).click();
    h.run_steps(5);
    assert!(!named(&mut h, No::One));
    assert_eq!(wires_with(&mut h, No::One), 1, "the value stays");
    save_both(&mut h, &deltas, "no-name");

    add(&mut h, "wire");
    assert!(has_key(&h, &format!("{}.wire.user_2", user_fields::NAME)), "the one with no values");
    type_into(&mut h, &format!("{}.wire.user_2", user_fields::NAME), "Colour");
    h.get_by_label("Name it again").click();
    h.run_steps(4);
    type_into(&mut h, &format!("{}.wire.user_1", user_fields::NAME), "Fitted");
    assert!(named(&mut h, No::One) && named(&mut h, No::Two));
    assert!(!reads(&h, "in a field with no name"));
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
        let t = h.state().dialogs.reports.as_ref().unwrap().table().clone();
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
    get_by_key(&h, &format!("{}.wire.user_1", user_field_kinds::PRINTS)).click();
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
