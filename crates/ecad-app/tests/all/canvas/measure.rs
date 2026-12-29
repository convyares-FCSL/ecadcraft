//! Measuring on the demo: the keys start the tools, clicks snap, the value is in the bottom bar, and nothing is recorded.
//! Pictures are written only when `ECAD_TESTER_SHOTS` names a folder.

use ecad_app::shell::app::App;
use ecad_canvas::geom::Vec2;
use ecad_canvas::view::measured;
use ecad_model::PageId;
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{Face, FacePt};
use ecad_model::palette::sheet::{DARK, PAPER};
use eframe::egui::{Color32, Key, Modifiers, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::common::{click, pointer_to};
use crate::pages::project_panel::{Deltas, head, take};

type H = Harness<'static, App>;

pub(super) fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"))
}

pub(super) fn at(h: &H, x: f64, y: f64) -> eframe::egui::Pos2 {
    h.state().cad.canvas.xf.expect("a page is shown").to_screen(Vec2::new(x, y))
}

/// The words painted that are `text`, with their colours.
fn painted(h: &H, text: &str) -> Vec<Color32> {
    let of = |s: &Shape| match s {
        Shape::Text(t) if t.galley.text() == text => Some(t.override_text_color.unwrap_or(t.fallback_color)),
        _ => None,
    };
    h.output().shapes.iter().filter_map(|c| of(&c.shape)).collect()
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
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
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
    parts_shown(&h, ["50 mm", "40 mm", "30 mm"]);
    assert_eq!(painted(&h, "Distance 50 mm, horizontal 40, vertical 30").len(), 1, "in the bottom bar, not beside the pointer too");
    let _ = take(&h, &deltas, "measure-distance.png");
    click(&mut h, p);
    let p = near(&h, 170.0, 90.0);
    pointer_to(&mut h, p);
    assert_eq!(read(&mut h), "Distance 50 mm, horizontal 40, vertical 30", "it stays after the last click");
    parts_shown(&h, ["50 mm", "40 mm", "30 mm"]);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().cad.session.running.is_none());
    assert!(painted(&h, "50 mm").is_empty(), "Esc takes it away");

    // A level and an upright line are their own part: one length each.
    for (to, length, name) in [((140.0, 100.0), "40 mm", "measure-level.png"), ((100.0, 130.0), "30 mm", "measure-upright.png")] {
        press(&mut h, Modifiers::NONE, Key::Q);
        for (x, y) in [(100.0, 100.0), to] {
            let p = near(&h, x, y);
            pointer_to(&mut h, p);
            click(&mut h, p);
        }
        h.run_steps(2);
        let mm = h.output().shapes.iter().filter(|c| matches!(&c.shape, Shape::Text(t) if t.galley.text().ends_with(" mm") && painted(&h, t.galley.text()).contains(&measure_colour()))).count();
        assert_eq!((painted(&h, length).len(), mm), (1, 1), "{length}");
        let _ = take(&h, &deltas, name);
        press(&mut h, Modifiers::NONE, Key::Escape);
    }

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

fn measure_colour() -> Color32 {
    ecad_widgets::color(ecad_widgets::SHELL.page.placement_preview)
}

/// The line and its level and upright parts each have their length on them, in the colour of what a tool shows.
fn parts_shown(h: &H, lengths: [&str; 3]) {
    for l in lengths {
        assert_eq!(painted(h, l), [measure_colour()], "{l}");
    }
}

/// The colour of a measure is no wire's, and is read on the white page and on the dark one.
#[test]
fn the_colour_of_a_measure_is_no_wires() {
    for (page, dark) in [(&PAPER, false), (&DARK, true)] {
        let colour = page.placement_preview;
        assert!(colour.contrast(page.sheet) >= 4.5, "{}", page.word);
        for (name, on_paper, on_dark) in ecad_electrical::cables::words::CODE_COLOURS {
            assert_ne!(colour, if dark { on_dark } else { on_paper }, "{name:?} on the {} page", page.word);
        }
    }
}

/// The demo's panel layout in view, drawn at 1:10.
pub(super) fn panel_layout_at_1_to_10(h: &mut H) -> (PageId, ecad_model::EnclosureId) {
    let d = crate::pages::project_panel::doc(h);
    let (page, enclosure) = d
        .pages()
        .iter()
        .find_map(|(id, p)| if let ecad_model::PageKind::PanelLayout { enclosure, .. } = p.kind { Some((*id, enclosure)) } else { None })
        .expect("the demo has a panel layout");
    run(h, "pageprops", json!({"page": page.hex(), "scale": "1:10"}));
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    (page, enclosure)
}

/// On a panel layout at 1:10 a length is the plate's own, not the paper's: by hand and by the command.
#[test]
fn a_panel_layout_is_measured_at_true_size() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    let (page, enclosure) = panel_layout_at_1_to_10(&mut h);

    // The plate from corner to corner reads as its size in the project.
    let d = crate::pages::project_panel::doc(&mut h);
    let enclosure = &d.enclosures()[&enclosure];
    let layout = ecad_electrical::panel::layout::layout(&d, page, enclosure).unwrap();
    let plate = enclosure.plate;
    let on_page = |x, y| layout.to_page(Face::Plate, FacePt { x, y }).expect("the plate is on the page");
    let (w, high) = (plate.width.0, plate.height.0);
    let (from, to) = (on_page(Mm(0.0), Mm(0.0)), on_page(plate.width, plate.height));
    assert!(((to.x - from.x).abs() - w / 10.0).abs() < 1e-9, "drawn at 1:10");
    let p = at(&h, from.x, from.y);
    pointer_to(&mut h, p);
    press(&mut h, Modifiers::NONE, Key::Q);
    click(&mut h, p);
    let p = at(&h, to.x, to.y);
    pointer_to(&mut h, p);
    let words = read(&mut h);
    assert!(words.ends_with(&format!("mm, horizontal {w}, vertical {high}")), "{words}");
    let _ = take(&h, &deltas, "measure-panel.png");
    press(&mut h, Modifiers::NONE, Key::Escape);

    let v = run(&mut h, "dist", json!({"p1": [100, 100], "p2": [130, 140]}));
    assert_eq!(v, json!({"distance": 500.0, "horizontal": 300.0, "vertical": 400.0, "unit": "mm"}));
}
