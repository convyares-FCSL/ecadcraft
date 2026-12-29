//! Add reference by hand on the demo, one end alone: the card says which way it goes, one click places it, and it waits. Only
//! what is not known is asked: where a cable typed by its tag stands. See docs/user/references.md, "Add a reference".

use ecad_app::shell::reference_card::DIRECTION;
use ecad_electrical::continuations::waits;
use ecad_model::connectivity::derive::cable_references;
use ecad_model::objects::aid::ReferenceDirection::{From, To};
use ecad_model::{Aid, CableId, Document};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::common::ById;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo, ribbon};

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
fn one_end_goes_the_way_the_card_says_and_is_not_asked_again() {
    let (_tmp, mut h, _) = demo("add-reference");
    let k = cable(&doc(&mut h));
    let page = h.state_mut().cad.run("newpage", json!({"title": "Far"})).unwrap()["page"].as_str().unwrap().to_string();
    let page = ecad_model::PageId::parse(&page).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);

    // The cable: not on this page, so it can only arrive here.
    ribbon(&mut h, "Add reference");
    assert!(h.query_by_id(&format!("{DIRECTION}.to")).is_some(), "the card starts on one end, with its direction");
    h.state_mut().cad.session.cmdline("-W01").unwrap();
    h.run_steps(4);
    let before = cable_references(&doc(&mut h)).iter().filter(|r| r.cable == k).count();
    if asked(&h) == "Which end is it linked to?" {
        h.state_mut().cad.session.cmdline("None yet").unwrap();
    }
    assert_eq!(asked(&h), "Specify reference point");
    click(&mut h, 200.0, 150.0);
    let d = doc(&mut h);
    let ends: Vec<_> = cable_references(&d).into_iter().filter(|r| r.cable == k).collect();
    assert_eq!(ends.len(), before + 1);
    let new = ends.iter().find(|r| r.page == page).expect("its end is on this page");
    assert!(new.direction == From && new.orphan, "{new:?}");

    // At a free place one click is all; the choice holds for the next one.
    ribbon(&mut h, "Add reference");
    let waiting = |h: &mut H, way| {
        let d = doc(h);
        let made = d
            .aids()
            .iter()
            .filter(|(id, a)| matches!(a, Aid::Continuation { name: None, direction, .. } if *direction == Some(way)) && waits(&d, **id));
        made.count()
    };
    let (to, from) = (waiting(&mut h, To), waiting(&mut h, From));
    click(&mut h, 100.0, 100.0);
    assert_eq!(waiting(&mut h, To), to + 1, "an arrow that leaves, and waits");
    h.get_by_id(&format!("{DIRECTION}.from")).click();
    h.run_steps(4);
    for y in [120.0, 140.0] {
        click(&mut h, 100.0, y);
    }
    assert_eq!(waiting(&mut h, From), from + 2);
    assert!(h.query_by_label("Does it leave here (To) or arrive here (From)?").is_none());
}
