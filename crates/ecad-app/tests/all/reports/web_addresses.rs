//! A part's Datasheet and Link on the demo: typed in Properties, opened by the button beside the field or from a row's
//! menu, and in columns that are off until they are ticked.

use std::sync::Mutex;

use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::json;

use super::part_lines::{in_devices, run, type_into};
use crate::canvas::mouse::Deltas;
use crate::common::{ById as _, has_key};
use crate::pages::project_panel::{doc, take};
use crate::shell::on_the_demo::H;

const SHEET: &str = "https://maker.example/ct-9a.pdf";
const LINK: &str = "https://company.example/parts/ct-9a";

/// What the browser was given.
static OPENED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn opened() -> Vec<String> {
    std::mem::take(&mut *OPENED.lock().unwrap())
}

fn click(h: &mut H, id: &str) {
    h.get_by_id(id).scroll_to_me();
    h.run_steps(4);
    h.get_by_id(id).click();
    h.run_steps(4);
}

/// The menu of the first table row that names `tag` offers `items`, those of the two addresses.
fn offers(h: &mut H, tag: &str) -> [bool; 2] {
    let row = h.query_all_by_role(Role::Row).find(|n| n.accesskit_node().label().is_some_and(|l| l.contains(tag)));
    row.unwrap_or_else(|| panic!("the row {tag}")).click_secondary();
    h.run_steps(5);
    ["Open datasheet", "Open link"]
        .map(|l| h.query_all_by_label(l).any(|n| n.accesskit_node().role() == Role::Button && n.accesskit_node().author_id().is_none()))
}

#[test]
fn a_parts_addresses_are_typed_and_opened_by_a_click() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    h.state_mut().files.open_web = |a| {
        OPENED.lock().unwrap().push(a.to_string());
        Ok(())
    };
    let k = doc(&mut h).components_tagged("-K01")[0];
    in_devices(&mut h, k);
    super::part_lines::more(&mut h, 0);
    let field = |key: &str| format!("ecad.inspector.part.0.{key}");
    assert!(!has_key(&h, &format!("{}.open", field("datasheet"))), "nothing to open yet");
    assert_eq!(offers(&mut h, "-K01"), [false, false]);
    type_into(&mut h, &field("datasheet"), SHEET);
    // Refused in the panel's own words, and nothing is stored.
    type_into(&mut h, &field("link"), "ftp://company.example/ct-9a");
    assert!(h.state().settings.inspector.part_store.refusal().is_some_and(|w| w.contains("http:// or https://")));
    assert!(!has_key(&h, &format!("{}.open", field("link"))));
    assert_eq!(offers(&mut h, "-K01"), [true, false], "an address it does not have is not offered");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    type_into(&mut h, &field("link"), LINK);
    let _ = take(&h, &deltas, "part-web-addresses.png");
    assert_eq!(opened(), Vec::<String>::new(), "only a click opens one");
    click(&mut h, &format!("{}.open", field("datasheet")));
    click(&mut h, &format!("{}.open", field("link")));
    assert_eq!(opened(), [SHEET, LINK]);
    assert_eq!(offers(&mut h, "-K01"), [true, true]);
    h.query_all_by_label("Open link").last().unwrap().click();
    h.run_steps(4);
    assert_eq!(opened(), [LINK]);
    // The project's own strip parts have them in Settings.
    run(&mut h, "strippart", json!({"project": true, "item": "end_stop", "datasheet": SHEET}));
    let parts = ecad_app::settings::lines::LINES.iter().find(|l| l.own == Some(ecad_app::settings::lines::Own::StripParts)).unwrap();
    h.state_mut().open_line(parts, None);
    h.run_steps(6);
    click(&mut h, "ecad.strip_defaults.row.end_stop");
    click(&mut h, "ecad.strip_defaults.part.end_stop.datasheet.open");
    let _ = take(&h, &deltas, "strip-web-addresses.png");
    assert_eq!(opened(), [SHEET]);
}

#[test]
fn the_lists_show_the_addresses_once_their_columns_are_ticked() {
    use ecad_app::{cables, devices};
    use ecad_widgets::table::TableSource;
    let (_tmp, mut h) = crate::wires::volt_drop::demo(Deltas::default());
    run(&mut h, "partset", json!({"device": "-K01", "datasheet": SHEET}));
    run(&mut h, "setstyle", json!({"catalogue": "cable", "name": "H07RN-F 4G1.5", "fields": {"link": LINK}}));
    let k = doc(&mut h).components_tagged("-K01")[0];
    in_devices(&mut h, k);
    let source = &h.state().panel.devices.source;
    assert!(source.columns().iter().filter(|c| [devices::list::DATASHEET, devices::list::LINK].contains(&c.id)).all(|c| c.off));
    let shown = |c: ecad_widgets::table::Cell| c.text(&Default::default()).into_owned();
    assert_eq!(shown(source.cell(k, devices::list::DATASHEET)), SHEET);
    // A cable's is its type's until it has its own.
    let w01 = crate::cables::custom::at_w01(&mut h);
    let v = &h.state().dialogs.reports.as_ref().unwrap().cables;
    let row = v.ids.iter().position(|c| *c == w01).unwrap();
    assert_eq!(shown(v.source.cell(row, cables::list::LINK)), LINK);
    // The BOM's columns are the project's.
    h.state_mut().panel_action(ecad_app::pages::project_panel::Action::Reports);
    h.run_steps(4);
    let headers = |h: &H| h.state().dialogs.reports.as_ref().unwrap().shown_table().headers;
    assert!(!headers(&h).contains(&"Datasheet"));
    h.get_by_id(ecad_app::reports::panel::COLUMNS).click();
    h.run_steps(3);
    h.get_by_id("ecad.reports.columns.web.datasheet").click();
    h.run_steps(5);
    assert!(headers(&h).contains(&"Datasheet") && !headers(&h).contains(&"Link"));
}
