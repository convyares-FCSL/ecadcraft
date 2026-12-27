//! Add reference by hand on the demo: the line at the top of the page asks To or From with buttons, the one that can't be is
//! greyed, and the end is linked to the one that is picked.

use ecad_model::connectivity::derive::cable_references;
use ecad_model::objects::aid::ReferenceDirection::{From, To};
use ecad_model::{Aid, CableId, Document};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo, ribbon};

/// The button of the line called `label`.
fn chip(h: &mut H, label: &str) {
    h.query_all_by_label(label).last().unwrap_or_else(|| panic!("{label}")).click();
    h.run_steps(4);
}

fn asked(h: &H) -> String {
    h.state().cad.session.current_prompt().map(|p| p.message).unwrap_or_default()
}

fn click(h: &mut H, x: f64, y: f64) {
    let at = ecad_canvas::geom::Vec2::new(x, y);
    h.state_mut().cad.session.cursor = at;
    let _ = h.state_mut().cad.session.input(ecad_canvas::Input::Point(at));
    h.run_steps(4);
}

fn cable(d: &Document) -> CableId {
    d.cables_tagged("-W01")[0]
}

#[test]
fn a_cable_and_a_wire_are_asked_the_same_from_the_ribbon() {
    let (_tmp, mut h, _) = demo("add-reference");
    let k = cable(&doc(&mut h));
    let page = h.state_mut().cad.run("newpage", json!({"title": "Far"})).unwrap()["page"].as_str().unwrap().to_string();
    let page = ecad_model::PageId::parse(&page).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);

    // The cable: not on this page, so it can only arrive here.
    ribbon(&mut h, "Add reference");
    h.state_mut().cad.session.cmdline("-W01").unwrap();
    h.run_steps(4);
    assert_eq!(asked(&h), "Does it leave here (To) or arrive here (From)?");
    let to = h.query_all_by_label("To").last().expect("To stands in the line");
    assert!(to.accesskit_node().is_disabled(), "greyed, not left out");
    chip(&mut h, "From");
    let before = cable_references(&doc(&mut h)).iter().filter(|r| r.cable == k).count();
    if asked(&h) == "Which end is it linked to?" {
        chip(&mut h, "None yet");
    }
    click(&mut h, 200.0, 150.0);
    let d = doc(&mut h);
    let ends: Vec<_> = cable_references(&d).into_iter().filter(|r| r.cable == k).collect();
    assert_eq!(ends.len(), before + 1);
    let new = ends.iter().find(|r| r.page == page).expect("its end is on this page");
    assert!(new.direction == From && new.orphan, "{new:?}");

    // A wire, at a free place: the same words, and a name for the link.
    ribbon(&mut h, "Add reference");
    click(&mut h, 100.0, 100.0);
    assert_eq!(asked(&h), "Does it leave here (To) or arrive here (From)?");
    chip(&mut h, "To");
    assert_eq!(asked(&h), "Which reference does it belong with? Pick one or type a new name");
    h.state_mut().cad.session.cmdline("FAR").unwrap();
    h.run_steps(2);
    let d = doc(&mut h);
    let made = d.aids().values().any(|a| matches!(a, Aid::Continuation { name: Some(name), direction: Some(To), .. } if *name == "FAR"));
    assert!(made, "an arrow named FAR that leaves");
}
