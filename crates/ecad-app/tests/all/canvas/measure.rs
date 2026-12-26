//! Measuring on the demo: the keys start the tools, clicks snap, the value is in the bottom bar, and nothing is recorded.
//! Pictures are written only when `ECAD_TESTER_SHOTS` names a folder.

use ecad_app::shell::app::App;
use ecad_canvas::geom::Vec2;
use ecad_canvas::view::measured;
use ecad_model::PageId;
use eframe::egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::common::{click, pointer_to};
use crate::pages::project_panel::{Deltas, head, take};

type H = Harness<'static, App>;

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"))
}

fn at(h: &H, x: f64, y: f64) -> eframe::egui::Pos2 {
    h.state().cad.canvas.xf.expect("a page is shown").to_screen(Vec2::new(x, y))
}

/// What the tool reads now; the bottom bar says the same.
fn read(h: &mut H) -> String {
    h.run_steps(2);
    let words = measured::words(&h.state().cad).expect("something is measured");
    assert!(h.query_by_label(&words).is_some(), "in the bottom bar: {words}");
    words
}

fn press(h: &mut H, modifiers: Modifiers, key: Key) {
    h.key_press_modifiers(modifiers, key);
    h.run_steps(2);
}

/// A new page in view with a rectangle of 40 by 30 mm on it, whose corners the clicks snap to.
fn page_with_a_plate(h: &mut H) {
    let page = run(h, "newpage", json!({"title": "Plate"}))["page"].as_str().and_then(PageId::parse).unwrap();
    h.state_mut().show_page(page).unwrap();
    run(h, "rectang", json!({"p1": [100, 100], "p2": [140, 130]}));
    run(h, "circle", json!({"center": [120, 115], "radius": 5}));
    run(h, "zoom", json!({"mode": "window", "p1": [60, 80], "p2": [180, 150]}));
    h.run_steps(4);
}

#[test]
fn distances_and_areas_are_read_beside_the_pointer_and_in_the_bottom_bar() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    page_with_a_plate(&mut h);
    let before = head(&mut h);
    let near = |h: &H, x, y| at(h, x, y) + eframe::egui::vec2(3.0, -2.0);

    // Two corners, clicked a little off: the distance is from corner to corner.
    let p = near(&h, 100.0, 100.0);
    pointer_to(&mut h, p);
    press(&mut h, Modifiers::NONE, Key::Q);
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.as_str()), Some("dist"));
    assert_eq!(measured::words(&h.state().cad), None, "nothing before the first click");
    click(&mut h, p);
    let p = near(&h, 140.0, 130.0);
    pointer_to(&mut h, p);
    assert_eq!(read(&mut h), "Distance 50 mm, horizontal 40, vertical 30", "as the pointer goes");
    let _ = take(&h, &deltas, "measure-distance.png");
    click(&mut h, p);
    let p = near(&h, 170.0, 90.0);
    pointer_to(&mut h, p);
    assert_eq!(read(&mut h), "Distance 50 mm, horizontal 40, vertical 30", "it stays after the last click");
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().cad.session.running.is_none());

    // The plate by its corners, then less its hole.
    press(&mut h, Modifiers::SHIFT, Key::Q);
    for (x, y) in [(100.0, 100.0), (140.0, 100.0), (140.0, 130.0), (100.0, 130.0)] {
        let p = near(&h, x, y);
        click(&mut h, p);
    }
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(read(&mut h), "Area 1200 mm\u{b2}, perimeter 140 mm");
    let _ = take(&h, &deltas, "measure-area.png");
    for word in ["a", "o"] {
        super::mouse::type_enter(&mut h, word);
    }
    let p = near(&h, 120.0, 130.0);
    click(&mut h, p);
    assert_eq!(read(&mut h), "Total area 1200 mm\u{b2}");
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert_eq!(head(&mut h), before, "nothing is recorded");
}

/// On a panel layout a length is the plate's own, not the paper's.
#[test]
fn a_panel_layout_is_measured_at_true_size() {
    let (_tmp, mut h) = crate::wires::volt_drop::demo(Deltas::default());
    let d = crate::pages::project_panel::doc(&mut h);
    let (page, scale) = d
        .pages()
        .iter()
        .find_map(|(id, p)| if let ecad_model::PageKind::PanelLayout { scale, .. } = p.kind { Some((*id, scale.n())) } else { None })
        .expect("the demo has a panel layout");
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    assert!(scale > 1.0);
    let v = run(&mut h, "dist", json!({"p1": [100, 100], "p2": [130, 140]}));
    assert_eq!(v, json!({"distance": 50.0 * scale, "horizontal": 30.0 * scale, "vertical": 40.0 * scale, "unit": "mm"}));
}
