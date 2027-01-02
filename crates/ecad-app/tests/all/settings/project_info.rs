//! Settings ▸ Project, on the demo project: the picture of the title block shows what is typed, a click on a field in
//! it goes to the field's box, and a field no title block prints says so.

use crate::common::ById;
use crate::pages::project_panel::{active, build, new_app, ok};
use ecad_app::settings::Section;
use ecad_app::shell::app::App;
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

type H = Harness<'static, App>;

const KEYS: [&str; 7] = ["title", "project_number", "drawing_number", "customer", "site", "company", "notice"];
const NOWHERE: &str = "No title block prints it.";

/// The demo with the details of its project left blank.
fn open(dir: &std::path::Path) -> H {
    let path = crate::checks::ui::demo_file(dir);
    let mut h = build(new_app(), None);
    h.set_size(vec2(1920.0, 1080.0));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    let blank: serde_json::Map<String, Value> = KEYS.iter().map(|k| (k.to_string(), Value::Null)).collect();
    h.state_mut().cad.run("projectprops", Value::Object(blank)).unwrap();
    h.run_steps(4);
    h
}

fn settings(h: &mut H) {
    h.state_mut().open_settings(Section::Project);
    h.run_steps(5);
}

fn pictured(h: &H, key: &str) -> Option<String> {
    h.query_by_id(&format!("settings.project.title_block.{key}")).and_then(|n| n.accesskit_node().label())
}

#[test]
fn a_field_in_the_picture_goes_to_its_box_and_shows_what_is_typed() {
    let tmp = tempfile::tempdir().unwrap();
    let mut h = open(tmp.path());
    let page = active(&mut h).unwrap();
    let total = {
        let p = h.state().project().unwrap().clone();
        p.read(&mut h.state_mut().cad.session, |p, _| {
            ecad_engine::pages::generated::input_of(p.ledger.document(), page, p.last_reports()).0.total.clone()
        })
        .unwrap()
    };
    let checks = h.state_mut().cad.run("checks", json!({})).unwrap();
    settings(&mut h);
    let picture = h.get_by_id("settings.project.title_block").accesskit_node().label().unwrap_or_default();
    assert!(picture.ends_with(&format!("of {total}")), "the picture counts the sheets the page does: {picture}");
    assert_eq!(h.query_all_by_label(NOWHERE).count(), 0, "the built-in title block prints every field");
    for key in KEYS {
        assert!(pictured(&h, key).is_some_and(|l| l.ends_with(": blank")), "{key}: {:?}", pictured(&h, key));
        h.get_by_id(&format!("settings.project.title_block.{key}")).click();
        h.run_steps(4);
        let boxed = format!("ecad.projectprops.{key}");
        assert!(h.get_by_id(&boxed).accesskit_node().is_focused(), "the click on {key} goes to its box");
        h.get_by_id(&boxed).type_text(&format!("my {key}"));
        h.run_steps(4);
        assert!(pictured(&h, key).is_some_and(|l| l.ends_with(&format!(": my {key}"))), "{key}: {:?}", pictured(&h, key));
    }
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(4);
    let now = h.state_mut().cad.run("projectprops", json!({})).unwrap();
    for key in KEYS {
        assert_eq!(now[key], json!(format!("my {key}")), "{now}");
    }
    let after = h.state_mut().cad.run("checks", json!({})).unwrap();
    assert_eq!(after["count"], checks["count"], "a blank field was no check before, and a filled one takes none away");
}

/// Other properties lists what a person made: a setting the app keeps with the project has its own place in Settings.
#[test]
fn other_properties_are_a_person_s_own() {
    let tmp = tempfile::tempdir().unwrap();
    let mut h = open(tmp.path());
    let name = "emergency_contact_for_the_whole_site";
    h.state_mut().cad.run("projectprops", json!({"props": {name: "North"}})).unwrap();
    settings(&mut h);
    let others = &h.state().dialogs.project_props.as_ref().unwrap().others;
    assert_eq!(others, &[(name.to_string(), "North".to_string())]);
    // Saving something else leaves the setting as it was.
    h.get_by_id("ecad.projectprops.site").click();
    h.run_steps(2);
    h.get_by_id("ecad.projectprops.site").type_text("Hull");
    h.run_steps(2);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(4);
    let now = h.state_mut().cad.run("projectprops", json!({})).unwrap();
    assert_eq!((&now["site"], &now["props"]["wiring.number_auto"], &now["props"][name]), (&json!("Hull"), &json!("yes"), &json!("North")));
}

#[test]
fn a_field_no_title_block_prints_says_so() {
    let tmp = tempfile::tempdir().unwrap();
    let mut h = open(tmp.path());
    let page = active(&mut h).unwrap();
    let v = h.state_mut().cad.run("titleblock", json!({"new": {"from": "sheet", "sheet": "A3"}})).unwrap();
    let id = v["id"].as_str().unwrap().to_string();
    let mut body: Value = h.state_mut().cad.run("titleblock", json!({"id": id})).unwrap()["body"].clone();
    body["items"].as_array_mut().unwrap().retain(|i| i["bind"] != "project:site");
    h.state_mut().cad.run("titleblock", json!({"id": id, "body": body})).unwrap();
    // On the page shown alone: the others print the field.
    ok(&mut h, &format!(r#"setdefault {{"key":"print.frame.style","level":"page","page":"{}","value":"{id}"}}"#, page.hex()));
    settings(&mut h);
    assert!(pictured(&h, "site").is_none() && pictured(&h, "customer").is_some());
    assert!(h.query_by_label("Not in this title block; another page's prints it.").is_some());
    h.state_mut().close_settings();
    // On every page.
    ok(&mut h, &format!(r#"setdefault {{"key":"print.frame.style","level":"project","value":"{id}"}}"#));
    settings(&mut h);
    assert_eq!(h.query_all_by_label(NOWHERE).count(), 1);
    // The button opens the pictured block in the editor.
    h.get_by_id("settings.project.edit_title_block").click();
    h.run_steps(5);
    assert!(h.state().library.tb.draft.as_ref().is_some_and(|d| d.id == id), "the block pictured is open");
}
