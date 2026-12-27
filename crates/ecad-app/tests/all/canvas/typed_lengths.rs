//! Lengths typed on the demo's panel layout, drawn at 1:10: they are the plate's own for every tool. On a page that is not to
//! scale they are the paper's. Pictures are written only when `ECAD_TESTER_SHOTS` names a folder.

use ecad_app::shell::app::App;
use ecad_canvas::doc::EntityKind;
use ecad_canvas::geom::Vec2;
use ecad_electrical::panel::layout::{FaceLayout, layout};
use ecad_model::PanelItemId;
use ecad_model::objects::panel::{Axis, Face, FacePt, PanelItemKind};
use eframe::egui::{Key, Modifiers};
use egui_kittest::Harness;
use serde_json::json;

use super::measure::{at, panel_layout_at_1_to_10, run};
use super::mouse::type_enter;
use crate::common::{click, pointer_to};
use crate::pages::project_panel::{Deltas, doc, take};

type H = Harness<'static, App>;

fn start(h: &mut H, command: &str) {
    h.state_mut().cad.session.start(command).unwrap_or_else(|e| panic!("{command}: {e}"));
    h.run_steps(2);
}

/// The newest shape of the page in view.
fn newest(h: &H) -> EntityKind {
    h.state().cad.session.doc().unwrap().model.iter_rev().next().expect("a shape").kind.clone()
}

fn line(h: &H) -> (Vec2, Vec2) {
    match newest(h) {
        EntityKind::Line(l) => (l.a.xy(), l.b.xy()),
        other => panic!("not a line: {other:?}"),
    }
}

fn pointer(h: &mut H, x: f64, y: f64) {
    let p = at(h, x, y);
    pointer_to(h, p);
}

fn end(h: &mut H) {
    h.key_press_modifiers(Modifiers::NONE, Key::Escape);
    h.run_steps(2);
}

#[test]
fn shapes_on_a_panel_layout_take_the_plates_own_lengths() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    panel_layout_at_1_to_10(&mut h);
    h.state_mut().cad.session.settings.osmode = 0;
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} is not {b}");

    // A line 500 long, towards the pointer; then by length and angle.
    start(&mut h, "line");
    let p = at(&h, 60.0, 60.0);
    click(&mut h, p);
    pointer(&mut h, 80.0, 60.0);
    let _ = take(&h, &deltas, "typed-on-a-panel.png");
    type_enter(&mut h, "500");
    let (a, b) = line(&h);
    near(a.dist(b), 50.0);
    type_enter(&mut h, "300<90");
    let (a, b) = line(&h);
    near(b.y - a.y, 30.0);
    near(a.dist(b), 30.0);
    end(&mut h);

    // A circle's radius, and the one offered for the next.
    start(&mut h, "circle");
    let p = at(&h, 100.0, 60.0);
    click(&mut h, p);
    type_enter(&mut h, "80");
    let EntityKind::Circle(c) = newest(&h) else { panic!("a circle") };
    near(c.radius, 8.0);
    start(&mut h, "circle");
    click(&mut h, p);
    assert_eq!(h.state().cad.session.current_prompt().unwrap().default.as_deref(), Some("80.0000"));
    end(&mut h);

    // A move by a typed distance.
    let circle = h.state().cad.session.doc().unwrap().model.iter_rev().next().unwrap().handle;
    h.state_mut().cad.session.set_selection(vec![circle]);
    start(&mut h, "move");
    let p = at(&h, 100.0, 60.0);
    click(&mut h, p);
    pointer(&mut h, 100.0, 90.0);
    let before = c.center;
    type_enter(&mut h, "200");
    let moved = h.state().cad.session.doc().unwrap().entity(circle).unwrap().kind.clone();
    let EntityKind::Circle(c) = moved else { panic!("a circle") };
    near(c.center.y - before.y, 20.0);
    near(c.center.x, before.x);

    // On a page that is not to scale a length is the paper's.
    let page = run(&mut h, "newpage", json!({"title": "Paper"}))["page"].as_str().and_then(ecad_model::PageId::parse).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    start(&mut h, "line");
    let p = at(&h, 60.0, 60.0);
    click(&mut h, p);
    pointer(&mut h, 80.0, 60.0);
    type_enter(&mut h, "50");
    let (a, b) = line(&h);
    near(a.dist(b), 50.0);
}

/// A rail by a length alone, and by X and Y from the plate's corner.
#[test]
fn a_rail_takes_a_length_and_x_and_y_from_the_plates_corner() {
    let (_tmp, mut h) = crate::wires::volt_drop::demo(Deltas::default());
    let (page, enclosure) = panel_layout_at_1_to_10(&mut h);
    h.state_mut().cad.session.settings.snapmode = false;
    h.state_mut().cad.session.settings.osmode = 0;
    let d = doc(&mut h);
    let on: FaceLayout = layout(&d, page, &d.enclosures()[&enclosure]).unwrap();
    let old: Vec<PanelItemId> = d.panel_items().keys().copied().collect();
    let place = |x: f64, y: f64| on.to_page(Face::Plate, FacePt::new(x, y)).unwrap();
    let rails = |h: &mut H| -> Vec<(FacePt, f64, Axis)> {
        let d = doc(h);
        let new = d.panel_items().iter().filter(|(id, _)| !old.contains(id));
        new.filter_map(|(_, i)| if let PanelItemKind::Rail { from, length, axis, .. } = i.kind { Some((from, length.0, axis)) } else { None })
            .collect()
    };
    start(&mut h, "rail");
    type_enter(&mut h, "40,40");
    let p = place(300.0, 45.0);
    pointer(&mut h, p.x, p.y);
    type_enter(&mut h, "200");
    assert_eq!(rails(&mut h), [(FacePt::new(40.0, 40.0), 200.0, Axis::Horizontal)]);
    // From a clicked end, `@` goes on from there.
    let p = place(40.0, 80.0);
    let p = at(&h, p.x, p.y);
    click(&mut h, p);
    type_enter(&mut h, "@150,0");
    let (_, length, _) = rails(&mut h).into_iter().find(|(from, ..)| from.y.0 > 60.0).expect("a second rail");
    assert!((length - 150.0).abs() < 1.0, "{length}");
}
