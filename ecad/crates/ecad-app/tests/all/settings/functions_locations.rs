//! Devices ▸ Structure shows the project's locations and functions with the counts `designations` gives,
//! follows commits that touch the lists, and its ribbon's Remove unused is one immediate command.

use crate::common::ById;
use ecad_app::shell::app::App;
use ecad_electrical::locations::designations::{self, Aspect};
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::pages::project_panel::{doc, rev3_app};

type H = Harness<'static, App>;

fn window() -> H {
    let mut h = Harness::builder()
        .with_context_setup(ecad_canvas::view::framework::install_headless)
        .with_size(vec2(1920.0, 1200.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut App| {
                let r = ui.ctx().content_rect();
                ui.scope_builder(eframe::egui::UiBuilder::new().max_rect(r), |ui| {
                    ui.set_clip_rect(r);
                    t.logic(&ui.ctx().clone());
                    t.ui(ui);
                });
            },
            rev3_app(),
        );
    h.run_steps(5);
    h
}

fn ok(h: &mut H, line: &str) {
    let e = h.state_mut().submit_command(line);
    assert!(e.is_none(), "{line}: {e:?}");
    h.run_steps(2);
}

fn codes(h: &H, a: Aspect) -> Vec<String> {
    h.state().shell.structure.entries(a).iter().map(|r| r.code.clone()).collect()
}

#[test]
fn the_structure_lists_entries_and_acts_at_once() {
    let mut h = window();
    ok(&mut h, r#"place {"symbol": "coil", "at": [60, 150]}"#);
    let c = doc(&mut h).devices().iter().find(|(_, x)| !x.tag.is_none()).map(|(id, _)| *id).unwrap();
    ok(&mut h, &format!(r#"setlocation {{"device": "{}", "value": "+CP1"}}"#, c.hex()));
    ok(&mut h, r#"designationadd {"aspect": "location", "code": "+SPARE"}"#);
    ok(&mut h, r#"projectprops {"location": "+CP1"}"#);
    h.state_mut().open_structure(None);
    h.run_steps(4);
    assert!(h.state().structure_shown());
    let locations = codes(&h, Aspect::Location);
    assert!(locations.contains(&"+CP1".to_string()) && locations.contains(&"+SPARE".to_string()), "{locations:?}");
    let rows = h.state().shell.structure.entries(Aspect::Location);
    let cp1 = rows.iter().find(|r| r.code == "+CP1").unwrap();
    assert!(cp1.devices > 0 && cp1.default, "the used entry with its count, the project's default");
    assert!(!rows.iter().find(|r| r.code == "+SPARE").unwrap().default, "only the project's default is marked");
    // A commit elsewhere that touches the list is read again: a new entry appears.
    ok(&mut h, r#"designationadd {"aspect": "function", "code": "=F1"}"#);
    h.run_steps(2);
    assert!(codes(&h, Aspect::Function).contains(&"=F1".to_string()), "the new entry is listed");
    h.run_steps(2);
    let said = |n: egui_kittest::Node<'_>| n.accesskit_node().description().unwrap_or_default();
    let heads: Vec<String> = h.query_all_by_label("Functions").map(said).collect();
    assert!(heads.iter().any(|d| d.split(" \u{b7} ").next() == Some("1 function")), "one function, in the singular: {heads:?}");
    // Remove unused, on the ribbon, acts on the list last clicked in: one transaction, at once (no Save).
    h.state_mut().shell.structure.pick(0, 0);
    h.get_by_label("Remove unused").click();
    h.run_steps(4);
    let d = doc(&mut h);
    assert!(designations::find(&d, Aspect::Location, "+SPARE").is_none(), "removed at once");
    assert!(designations::find(&d, Aspect::Location, "+CP1").is_some(), "a used entry stays");
    assert!(designations::find(&d, Aspect::Function, "=F1").is_some(), "the locations list's button removes locations only");
    assert!(!codes(&h, Aspect::Location).contains(&"+SPARE".to_string()));
}

/// While an issued revision is open read-only, every table (Structure here) is locked with the engine's words,
/// so a cell edit is refused out loud rather than silently; the words name no command id. Back to current unlocks.
#[test]
fn a_revision_open_read_only_locks_the_tables_in_words() {
    let mut h = window();
    ok(&mut h, r#"revision {"description": "First issue", "drawn": "CVA"}"#);
    ok(&mut h, r#"issuerevision {}"#);
    ok(&mut h, r#"openrevision {"rev": "1"}"#);
    h.state_mut().open_structure(None);
    h.run_steps(4);
    let why = ecad_widgets::table::locked(&h.ctx).expect("the tables are locked");
    assert!(why.contains("Revision 1 is open read-only") && why.contains("Back to current"), "{why}");
    assert!(!why.contains("closerevision"), "no command id on screen: {why}");
    ok(&mut h, r#"closerevision {}"#);
    h.run_steps(4);
    assert!(ecad_widgets::table::locked(&h.ctx).is_none(), "unlocked");
}

/// By keyboard, with a screen reader: the ribbon's Add ▸ Location answers Enter when it has the focus, the
/// entry line then takes the keys, and a refused code is announced (politely, once).
#[test]
fn the_structure_answers_the_keyboard_and_announces_a_refusal() {
    use eframe::egui::Key;
    let mut h = window();
    ok(&mut h, r#"designationadd {"aspect": "location", "code": "+CP1"}"#);
    h.state_mut().open_structure(None);
    h.run_steps(4);
    h.get_by_label("Location").focus();
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(3);
    let entry = h.get_by_id("ecad.structure.entry");
    assert!(entry.is_focused(), "the entry line takes the keys");
    entry.type_text("+CP1");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    let refusal = h.state().shell.structure.refusal().map(str::to_string).expect("+CP1 is there already: refused");
    assert_eq!(ecad_widgets::live::last(&h.ctx).as_deref(), Some(refusal.as_str()), "the refusal is announced");
}

/// A right-click on an entry opens its menu: Make default sets the project's default, Remove is
/// greyed while the entry is used, Show devices opens Devices searched for it. Each list has its
/// own search.
#[test]
fn an_entry_has_a_row_menu_and_each_list_a_search() {
    use eframe::egui::accesskit::Role;
    let mut h = window();
    ok(&mut h, r#"place {"symbol": "coil", "at": [60, 150]}"#);
    let c = doc(&mut h).devices().iter().find(|(_, x)| !x.tag.is_none()).map(|(id, _)| *id).unwrap();
    ok(&mut h, &format!(r#"setlocation {{"device": "{}", "value": "+CP1"}}"#, c.hex()));
    ok(&mut h, r#"designationadd {"aspect": "location", "code": "+SPARE"}"#);
    h.state_mut().open_structure(None);
    h.run_steps(4);
    let has =
        |h: &H, code: &str| h.query_all_by_role(Role::Row).any(|n| n.accesskit_node().label().is_some_and(|l| l.split(", ").next() == Some(code)));
    let right_click = |h: &mut H, code: &str| {
        let row = h.query_all_by_role(Role::Row).find(|n| n.accesskit_node().label().is_some_and(|l| l.split(", ").next() == Some(code)));
        row.unwrap_or_else(|| panic!("the row {code}")).click_secondary();
        h.run_steps(3);
    };
    right_click(&mut h, "+SPARE");
    h.get_by_label("Make default").click();
    h.run_steps(4);
    let d = doc(&mut h);
    assert_eq!(designations::default_key(d.project(), Aspect::Location), designations::find(&d, Aspect::Location, "+SPARE").map(|e| e.key));
    right_click(&mut h, "+CP1");
    let remove = h.query_all_by_label("Remove").find(|n| n.accesskit_node().role() == Role::Button).expect("Remove");
    assert!(remove.accesskit_node().is_disabled(), "used by a device");
    h.get_by_label("Show devices").click();
    h.run_steps(4);
    assert!(!h.state().structure_shown(), "on Devices");
    assert_eq!(h.state().panel.devices.table.query, "+CP1");
    assert_eq!(h.state().panel.devices.table.view.visible_keys(), vec![c], "the device with +CP1");
    h.state_mut().open_structure(None);
    h.run_steps(3);
    h.get_by_label("Filter locations").focus();
    h.run_steps(1);
    h.get_by_label("Filter locations").type_text("spare");
    h.run_steps(3);
    let rows: Vec<String> = h.query_all_by_role(Role::Row).filter_map(|n| n.accesskit_node().label()).collect();
    assert!(!has(&h, "+CP1") && has(&h, "+SPARE"), "the search keeps +SPARE only: {rows:?}");
}
