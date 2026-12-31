//! The Symbol card's texts on the demo project (docs/user/styles.md, "The texts beside a symbol" and "Show and hide text"): how
//! far they stand off, typed in the project's unit, and a device's user field under the name the project gave it.

use ecad_app::settings::{Section, page};
use ecad_app::shell::cards::Card;
use ecad_electrical::defaults::text::OFFSET;
use ecad_model::Subject;
use ecad_model::registry::{Scope, Source, resolve};
use eframe::egui::vec2;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::common::{ById, get_by_key, has_key};
use crate::inspector::tabs::{coil, only};
use crate::pages::project_panel::{doc, head};
use crate::reports::part_lines::{run, type_into};
use crate::shell::on_the_demo::{H, demo};

const BOX: &str = "ecad.inspector.text.offset";
const FIELD: &str = "ecad.inspector.text.user_1.show";

fn shown(h: &H, id: &str) -> String {
    get_by_key(h, id).accesskit_node().value().unwrap_or_default()
}

/// -K01's coil selected, with its Texts in view.
fn texts(h: &mut H) -> ecad_model::RepresentationId {
    h.set_size(vec2(1920.0, 1400.0));
    let rep = coil(h);
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector();
    only(h, Card::Symbol);
    h.state_mut().settings.inspector.folded.set_folded("texts", false, false);
    h.run_steps(5);
    rep
}

#[test]
fn how_far_the_texts_stand_off_is_typed_and_reset() {
    let (_tmp, mut h, _) = demo("offset");
    let rep = texts(&mut h);
    let at = |h: &mut H| {
        let d = doc(h);
        let r = resolve(&d, &OFFSET, Scope::symbol(&d, rep));
        (r.number(), r.from)
    };
    assert_eq!((shown(&h, BOX).as_str(), at(&mut h)), ("1.5 mm", (1.5, Source::Builtin)));
    let before = head(&mut h);
    type_into(&mut h, BOX, "4");
    assert_eq!((head(&mut h), at(&mut h)), (before + 1, (4.0, Source::Symbol)), "this symbol's own, in one step");
    assert_eq!(shown(&h, BOX), "4 mm");
    type_into(&mut h, BOX, "90");
    assert!(h.query_by_label_contains("50 mm").is_some(), "the range is said");
    assert_eq!(at(&mut h), (4.0, Source::Symbol));
    h.get_by_id("ecad.inspector.reset.text.offset").click();
    h.run_steps(4);
    assert_eq!(at(&mut h), (1.5, Source::Builtin));
    // The project's, typed in Settings beside the other texts; the card says whose it is, in the project's unit.
    crate::common::open_setting(&mut h, "text.offset");
    assert_eq!(h.state().settings.section, Section::Text);
    assert!(has_key(&h, &format!("{}.text.offset", page::VALUE)));
    h.state_mut().close_settings();
    run(&mut h, "setdefault", json!({"key": "text.offset", "level": "project", "value": "2.54"}));
    let before = doc(&mut h).settings().clone();
    let after = ecad_model::ProjectSettings { length_unit: ecad_model::LengthUnit::Inch, ..before.clone() };
    let app = h.state_mut();
    let p = app.project().cloned().unwrap();
    p.apply_ops(&mut app.cad.session, "Length unit", vec![ecad_model::Op::SetProjectSettings { before, after }]).unwrap();
    h.run_steps(4);
    assert_eq!((shown(&h, BOX).as_str(), at(&mut h)), ("0.1 in", (2.54, Source::Project)));
    type_into(&mut h, BOX, "0.2");
    assert_eq!(at(&mut h), (5.08, Source::Symbol), "typed in the project's unit");
}

#[test]
fn a_user_field_has_a_tick_under_the_name_the_project_gave_it() {
    let (_tmp, mut h, _) = demo("user-tick");
    let rep = texts(&mut h);
    assert!(!has_key(&h, FIELD), "a field nobody named has no tick");
    run(&mut h, "fieldrule", json!({"field": "device.user_1", "name": "Panel row"}));
    h.run_steps(4);
    let tick = get_by_key(&h, FIELD);
    assert_eq!(tick.accesskit_node().label().as_deref(), Some("Panel row"));
    tick.click();
    h.run_steps(4);
    let d = doc(&mut h);
    let Subject::Device(c) = d.representations()[&rep].subject else { panic!("a device's symbol") };
    assert_eq!(d.devices()[&c].properties.get(&ecad_model::registry::symbol_key("text.user_1.show", rep)).map(String::as_str), Some("yes"));
    // Settings lists it too, by its name, and none of the four without one, on whichever page of the table of texts.
    h.state_mut().open_settings(Section::Text);
    h.run_steps(4);
    let (mut listed, mut named) = (std::collections::BTreeSet::new(), false);
    for _ in 0..5 {
        listed.extend((1..=5).filter(|n| has_key(&h, &format!("{}.text.user_{n}.show", page::VALUE))));
        named |= h.query_all_by_label("Panel row").next().is_some();
        // The table's page bar stands right of any panel's.
        let next = h.query_all_by_label("Next page").max_by(|a, b| a.rect().left().total_cmp(&b.rect().left()));
        match next.filter(|n| !n.accesskit_node().is_disabled()) {
            Some(n) => n.click(),
            None => break,
        }
        h.run_steps(4);
    }
    assert_eq!(listed.into_iter().collect::<Vec<i32>>(), [1]);
    assert!(named, "under the name the project gave it");
}
