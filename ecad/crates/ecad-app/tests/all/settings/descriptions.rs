//! A location's description in more than one language (docs/user/locations.md, "Descriptions in more than one language"):
//! typed in Properties and in the table, shown on a box's label.

use ecad_electrical::locations::designations::{self, Aspect};
use ecad_model::{Language, PageId, Pt};
use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::canvas::mouse::{Deltas, doc};
use crate::pages::project_panel::take;
use crate::plc::counts_on_the_demo::{H, demo};

const OTHERS: &str = "Other languages";

fn run(h: &mut H, id: &str, params: Value) -> Value {
    crate::plc::counts_on_the_demo::run(h, id, params.clone()).unwrap_or_else(|e| panic!("{id} {params}: {e}"))
}

fn draw_in(h: &mut H, language: &str) {
    run(h, "setdefault", json!({"key": "print.language", "level": "project", "value": language}));
    h.run_steps(4);
}

/// Type `text` over the field Properties calls `label`, and press Enter.
fn type_in(h: &mut H, label: &str, text: &str) {
    h.get_by_role_and_label(Role::TextInput, label).focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, label).type_text(text);
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(6);
}

/// The descriptions `+PUMP` holds.
fn held(h: &mut H) -> Vec<(Language, String)> {
    let d = doc(h);
    let e = designations::find(&d, Aspect::Location, "+PUMP").unwrap();
    e.descriptions.into_iter().map(|(l, d)| (l, d.to_string())).collect()
}

/// What the label of the box on `page` reads.
fn label(h: &mut H, page: PageId) -> String {
    let d = doc(h);
    ecad_electrical::locations::labels_on_page(&d, page).into_iter().map(|l| l.text).find(|t| t.contains("+PUMP")).expect("the box's label")
}

/// Whether the table has a row that says `words`.
fn listed(h: &H, words: &str) -> bool {
    h.query_all_by(|n| n.role() == Role::Row && n.label().is_some_and(|l| l.contains("+PUMP") && l.contains(words))).next().is_some()
}

fn pick(h: &mut H) {
    h.state_mut().open_structure(None);
    h.run_steps(4);
    let v = &mut h.state_mut().shell.structure;
    let row = v.entries(Aspect::Location).iter().position(|r| r.code == "+PUMP").unwrap();
    v.pick(0, row);
    h.run_steps(4);
}

#[test]
fn a_location_is_described_in_each_language_and_shown_in_the_drawings() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let page: PageId = run(&mut h, "newpage", json!({"title": "Pumps"}))["page"].as_str().and_then(PageId::parse).unwrap();
    run(&mut h, "locationbox", json!({"location": "+PUMP", "corners": [[60, 60], [200, 160]]}));
    pick(&mut h);

    // One language: a description, and no word of another.
    type_in(&mut h, "Description", "Pump frame");
    assert_eq!(held(&mut h), [(Language::English, "Pump frame".into())]);
    assert!(h.query_by_label(OTHERS).is_none());

    // Drawn in German: the English is what there is, and stays where it was typed.
    draw_in(&mut h, "german");
    assert!(listed(&h, "Pump frame") && label(&mut h, page).contains("Pump frame"));
    type_in(&mut h, "Description", "Pumpenrahmen");
    assert_eq!(held(&mut h), [(Language::English, "Pump frame".into()), (Language::German, "Pumpenrahmen".into())]);
    assert!(listed(&h, "Pumpenrahmen") && label(&mut h, page).contains("Pumpenrahmen"));

    // The other languages are folded under it, each typed there.
    assert!(h.query_by_role_and_label(Role::TextInput, "English").is_none(), "folded");
    h.get_by_label(OTHERS).click();
    h.run_steps(4);
    type_in(&mut h, "Fran\u{e7}ais", "Ch\u{e2}ssis de pompe");
    assert_eq!(held(&mut h).len(), 3);
    take(&h, &deltas, "descriptions-properties.png");

    // Back in English, the table and the label read English at once.
    draw_in(&mut h, "english");
    assert!(listed(&h, "Pump frame") && label(&mut h, page).contains("Pump frame"));
    pictures(&mut h, &deltas, page);
}

/// The box as drawn in German and in English (only when `ECAD_TESTER_SHOTS` names a folder).
fn pictures(h: &mut H, deltas: &Deltas, page: PageId) {
    if crate::pages::project_panel::shots().is_none() {
        return;
    }
    for language in ["german", "english"] {
        draw_in(h, language);
        h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
        h.state_mut().goto_place(page, Pt::new(85.0, 145.0));
        let view = ecad_canvas::View { center: ecad_canvas::geom::Vec2::new(85.0, 145.0), height: 60.0 };
        h.state_mut().cad.session.state_mut().unwrap().set_view(view);
        h.run_steps(8);
        take(h, deltas, &format!("descriptions-{language}.png"));
    }
}
