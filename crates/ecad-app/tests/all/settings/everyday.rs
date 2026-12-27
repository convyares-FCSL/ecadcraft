//! Settings ▸ Everyday on the demo project: the few settings of the first week, each the one its own section has, and the
//! search that finds every setting.

use crate::canvas::mouse::{Deltas, doc, harness_with, shot};
use crate::checks::ui::demo_file;
use crate::common::ById;
use ecad_app::settings::{ADVANCED, Section, search, topic};
use ecad_app::shell::app::App;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, App>;

fn demo() -> (tempfile::TempDir, H, Deltas) {
    let tmp = tempfile::Builder::new().prefix("ecad-everyday-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let deltas = Deltas::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.set_size(egui::vec2(1920.0, 1080.0));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    (tmp, h, deltas)
}

fn picture(h: &H, deltas: &Deltas, name: &str) {
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS") {
        shot(h, deltas, &std::path::Path::new(&dir).join(name));
    }
}

fn type_in(h: &mut H, id: &str, text: &str) {
    let r = h.get_by_id(id);
    r.focus();
    r.type_text(text);
    h.run_steps(3);
}

/// Its rows are the ones of the sections under Advanced: OK writes them in one step, and the sections show the same.
#[test]
fn everyday_rows_are_the_sections_own() {
    let (_tmp, mut h, deltas) = demo();
    h.state_mut().open_settings_where_chosen();
    h.run_steps(5);
    picture(&h, &deltas, "everyday.png");
    let number = format!("{}.{}", topic::VALUE, ecad_model::connectivity::wiring::NUMBER_AUTO_KEY);
    let ids = [
        "ecad.projectprops.title",
        "ecad.projectprops.project_number",
        "ecad.projectprops.customer",
        "ecad.projectprops.company",
        "ecad.projectprops.size",
        "ecad.projectsettings.padding",
        "ecad.projectsettings.number_by.net",
        "ecad.projectsettings.label_rule.net",
        &number,
    ];
    for id in ids {
        assert!(h.query_by_id(id).is_some(), "{id}");
    }
    let before = doc(&mut h);
    type_in(&mut h, "ecad.projectprops.customer", " and Sons");
    h.get_by_id("ecad.projectsettings.number_by.conductor").click();
    h.run_steps(2);
    h.get_by_id("ecad.projectprops.ok").click();
    h.run_steps(4);
    let after = doc(&mut h);
    assert!(!h.state().shell.settings_open && after != before);
    h.state_mut().open_settings(Section::Wires);
    h.run_steps(4);
    let on = h.get_by_id("ecad.projectsettings.number_by.conductor").accesskit_node().toggled();
    assert_eq!(on, Some(egui::accesskit::Toggled::True), "Wires and cables shows it");
    picture(&h, &deltas, "advanced.png");
    h.state_mut().close_settings();
    h.state_mut().cad.run("undo", serde_json::json!({})).unwrap();
    while doc(&mut h) != before {
        h.state_mut().cad.run("undo", serde_json::json!({})).expect("both written by OK");
    }
}

/// The search finds a page, a row of the project and a default, with Everyday or Advanced open, and goes there.
#[test]
fn the_search_finds_every_setting() {
    // Every default and every page is found by its own words.
    for e in topic::TOPICS.iter().flat_map(|(s, _)| topic::entries(*s)) {
        assert!(search::find(e.label).iter().any(|f| f.key == Some(e.key)), "{}", e.key);
    }
    assert!(search::find("wire types").iter().any(|f| f.table == Some(ecad_model::StyleCatalogue::Wire)));
    for s in Section::ALL {
        assert_eq!(search::find(s.label()).iter().filter(|f| f.key.is_none() && f.section == s && f.label == s.label()).count(), 1, "{s:?}");
    }
    let (_tmp, mut h, deltas) = demo();
    h.state_mut().open_settings_where_chosen();
    h.run_steps(4);
    assert!(h.query_by_id(ADVANCED).is_some());
    type_in(&mut h, search::BOX, "spare");
    picture(&h, &deltas, "search.png");
    let found = search::find("spare");
    let at = found.iter().position(|f| f.key == Some("plc.spare.text")).expect("the PLC's spare text");
    h.get_by_id(&format!("{}.{at}", search::RESULT)).click();
    h.run_steps(4);
    assert_eq!(h.state().settings.section, Section::Plc);
    let value = h.get_by_id(&format!("{}.plc.spare.text", topic::VALUE));
    assert!(value.accesskit_node().is_focused(), "ready to type in");
    // The results stay for the next one; Enter takes the first.
    h.get_by_id(search::BOX).focus();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(2);
    type_in(&mut h, search::BOX, "theme");
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(h.state().settings.section, Section::Display);
    type_in(&mut h, search::BOX, "zzz");
    assert!(h.query_by_label("No setting has these words.").is_some());
}
