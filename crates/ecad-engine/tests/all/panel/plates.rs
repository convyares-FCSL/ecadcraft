//! Fitted plates: what stands on one says so and goes with it in one undo step, losing the plate loses nothing on it, a copy takes
//! its holes, it is drawn on both sides and bought as one piece, and its holes are left to its own drilling.

use ecad_canvas::doc::EntityKind;
use ecad_electrical::panel::footprint_of;
use ecad_electrical::panel::holes::drilling;
use ecad_electrical::panel::labels::apart;
use ecad_electrical::reports::{BomRow, Group};
use ecad_engine::panel::draw::{PanelObject, PanelPart, parts_on_page};
use ecad_engine::panel::views::Views;
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::objects::panel::{Face, FacePt, PanelItemKind};
use ecad_model::{Document, Form, PanelItem, PanelItemId, PanelPlacement};
use serde_json::{Value, json};

use super::drilling::boxes;
use super::forms::{Panel, panel};
use crate::common::id;

/// The bottom of a 600 x 800 x 250 enclosure from both sides, a gland plate 200 x 100 at (150, 100) seen from outside.
fn with_gland() -> (Panel, PanelItemId) {
    let mut t = panel();
    t.h.run("enclosure", json!({"location": "+CP1", "size": "600x800x250"})).unwrap();
    t.h.run("pageprops", json!({"page": t.page.hex(), "views": ["bottom-outside", "bottom-inside"]})).unwrap();
    let plate = make(&mut t, "fittedplate", json!({"face": "bottom-outside", "at": [150, 100], "size": "200x100"}));
    (t, plate)
}

fn make(t: &mut Panel, cmd: &str, mut p: Value) -> PanelItemId {
    p["location"] = json!("+CP1");
    let v = t.h.run(cmd, p).unwrap();
    t.h.check();
    id(&v, "item")
}

fn hole(t: &mut Panel, plate: Option<PanelItemId>, x: f64) -> PanelItemId {
    make(t, "cutout", json!({"face": "bottom-outside", "at": [x, 100], "size": "20", "plate": plate.map(|p| p.hex())}))
}

/// Device 0 on the plate, with no rail.
fn device_on(t: &mut Panel, plate: PanelItemId, at: [f64; 2]) {
    let p = json!({"device": t.k[0].hex(), "page": t.page.hex(), "face": "bottom-outside", "at": at, "plate": plate.hex()});
    t.h.run("placefootprint", p).unwrap();
    t.h.check();
}

fn item(doc: &Document, id: PanelItemId) -> &PanelItem {
    &doc.panel_items()[&id]
}

fn middle(doc: &Document, id: PanelItemId) -> [f64; 2] {
    match item(doc, id).kind {
        PanelItemKind::CutOut { at, .. } | PanelItemKind::FittedPlate { at, .. } => [at.x.0, at.y.0],
        PanelItemKind::Rail { from, .. } => [from.x.0, from.y.0],
        _ => panic!("no middle"),
    }
}

fn place(doc: &Document, t: &Panel, k: usize) -> PanelPlacement {
    footprint_of(doc, t.k[k]).unwrap().place
}

fn message(v: &Value) -> &str {
    v["message"].as_str().unwrap_or_default()
}

/// Holes, a rail with its device and a device of its own go with their plate, to the other face as well, in one undo step each; a
/// hole that only lies over it stays.
#[test]
fn what_stands_on_a_plate_goes_with_it_in_one_step() {
    let (mut t, plate) = with_gland();
    let (on, over) = (hole(&mut t, Some(plate), 100.0), hole(&mut t, None, 130.0));
    let rail = make(&mut t, "rail", json!({"face": "bottom-outside", "from": [160, 70], "length": 80, "plate": plate.hex()}));
    let railed = json!({"device": t.k[1].hex(), "page": t.page.hex(), "face": "bottom-outside", "at": [200, 70], "rail": rail.hex()});
    t.h.run("placefootprint", railed).unwrap();
    device_on(&mut t, plate, [190.0, 120.0]);
    let before = t.h.doc();
    assert_eq!(place(&before, &t, 1).plate, None, "a device on a rail names the rail alone");

    for face in [Face::BottomOutside, Face::BottomInside] {
        let steps = t.log_len();
        let v = t.h.run("panelmove", json!({"item": plate.hex(), "by": [30, 10], "face": face})).unwrap();
        t.h.check();
        assert_eq!(t.log_len(), steps + 1, "one step");
        assert!(message(&v).contains("with 1 cut-out, 1 rail and 2 devices"), "{v}");
        let doc = t.h.doc();
        for i in [plate, on, rail] {
            let (was, now) = (middle(&before, i), middle(&doc, i));
            assert_eq!((now, item(&doc, i).face), ([was[0] + 30.0, was[1] + 10.0], face));
        }
        assert_eq!((item(&doc, on).plate, item(&doc, rail).plate), (Some(plate), Some(plate)));
        assert_eq!(item(&doc, over), item(&before, over), "never on it by where it lies");
        for k in [0, 1] {
            let (was, now) = (place(&before, &t, k), place(&doc, &t, k));
            assert_eq!(now, PanelPlacement { face, at: FacePt::new(was.at.x.0 + 30.0, was.at.y.0 + 10.0), ..was });
        }
        t.h.run("undo", json!({})).unwrap();
        assert_eq!(t.h.doc(), before);
    }
    // The centre typed in Properties carries them as well.
    t.h.run("fittedplate", json!({"item": plate.hex(), "at": [180, 110]})).unwrap();
    assert_eq!(middle(&t.h.doc(), on), [130.0, 110.0]);
}

/// Deleting a plate asks nothing: what stood on it is where it was, on no plate, and the message says so; undo puts it all back.
#[test]
fn deleting_a_plate_leaves_what_stood_on_it() {
    let (mut t, plate) = with_gland();
    let on = hole(&mut t, Some(plate), 100.0);
    device_on(&mut t, plate, [190.0, 120.0]);
    let before = t.h.doc();
    let v = t.h.run("deletepanelitem", json!({"item": plate.hex()})).unwrap();
    t.h.check();
    assert_eq!(message(&v), "Deleted the gland plate 1 on +CP1. 1 cut-out and 1 device stay on the bottom (outside), where they were.");
    let doc = t.h.doc();
    assert_eq!(item(&doc, on), &PanelItem { plate: None, ..item(&before, on).clone() });
    assert_eq!(place(&doc, &t, 0), PanelPlacement { plate: None, ..place(&before, &t, 0) });
    t.h.run("undo", json!({})).unwrap();
    assert_eq!(t.h.doc(), before);
}

/// A thing moved on its plate stays on it, moved off it is on none and the answer says so, and `plate` alone puts it on or takes it
/// off where it is. A device on a rail is refused with what to do.
#[test]
fn a_thing_comes_off_its_plate_and_goes_on_by_name() {
    let (mut t, plate) = with_gland();
    let on = hole(&mut t, Some(plate), 100.0);
    let mv = |t: &mut Panel, by: [f64; 2]| t.h.run("panelmove", json!({"item": on.hex(), "by": by})).unwrap();
    mv(&mut t, [20.0, 0.0]);
    assert_eq!(item(&t.h.doc(), on).plate, Some(plate));
    let v = mv(&mut t, [300.0, 0.0]);
    assert!(message(&v).contains("no longer on gland plate 1"), "{v}");
    assert_eq!(item(&t.h.doc(), on).plate, None);
    mv(&mut t, [-300.0, 0.0]);
    assert_eq!(item(&t.h.doc(), on).plate, None, "back over it is not back on it");
    let v = t.h.run("panelmove", json!({"item": on.hex(), "by": [0, 0], "plate": plate.hex()})).unwrap();
    assert!(message(&v).contains("is now on gland plate 1"), "{v}");
    t.h.run("cutout", json!({"item": on.hex(), "plate": null})).unwrap();
    assert_eq!((item(&t.h.doc(), on).plate, middle(&t.h.doc(), on)), (None, [120.0, 100.0]));

    let rail = make(&mut t, "rail", json!({"face": "bottom-outside", "from": [100, 70], "length": 100}));
    t.h.run("placefootprint", json!({"device": t.k[1].hex(), "page": t.page.hex(), "face": "bottom-outside", "at": [150, 70], "rail": rail.hex()}))
        .unwrap();
    let e = t.h.run("panelmove", json!({"device": t.k[1].hex(), "by": [0, 0], "plate": plate.hex()})).unwrap_err();
    assert!(e.contains("put rail 1 on gland plate 1"), "{e}");
    let e = t.h.run("cutout", json!({"location": "+CP1", "face": "bottom-inside", "at": [100, 100], "size": "20", "plate": plate.hex()}));
    assert!(e.unwrap_err().contains("not on +CP1's bottom (inside)"));
}

/// Copy and Array take a plate with its holes, each copy's on the copy.
#[test]
fn a_plate_is_copied_with_its_holes() {
    let (mut t, plate) = with_gland();
    hole(&mut t, Some(plate), 100.0);
    hole(&mut t, Some(plate), 140.0);
    t.h.run("panelcopy", json!({"item": plate.hex(), "by": [250, 0]})).unwrap();
    t.h.check();
    let on = |doc: &Document| {
        let plates = doc.panel_items().iter().filter(|(_, it)| it.is_fitted_plate()).map(|(id, _)| *id);
        plates.map(|p| doc.panel_items().values().filter(|it| it.plate == Some(p)).count()).collect::<Vec<_>>()
    };
    assert_eq!(on(&t.h.doc()), [2, 2]);
    t.h.run("undo", json!({})).unwrap();
    t.h.run("panelarray", json!({"item": plate.hex(), "rows": 1, "columns": 2, "spacing": [220, 0]})).unwrap();
    t.h.check();
    assert_eq!(on(&t.h.doc()), [2, 2]);
}

/// Clicks on a gland plate put a hole on it, and the prompt says so before; Wall puts the next on the wall.
#[test]
fn a_click_on_a_plate_puts_a_thing_on_it_and_the_prompt_says_so() {
    let mut t = panel();
    t.h.run("pageprops", json!({"page": t.page.hex(), "views": ["bottom-outside"]})).unwrap();
    t.start("fittedplate");
    assert!(t.prompt().starts_with("Gland plate 200x100: centre or"), "{}", t.prompt());
    t.typed("Connector");
    t.typed("Size");
    t.typed("160x80");
    t.click(Face::BottomOutside, 150.0, 100.0);
    assert!(t.last_echo().to_lowercase().contains("connector plate"), "{}", t.last_echo());
    t.typed("");
    let plate = t.items()[0].0;
    t.start("cutout");
    t.typed("20");
    t.h.s.cursor = t.at(Face::BottomOutside, 120.0, 100.0);
    assert!(t.prompt().contains("on connector plate 1"), "{}", t.prompt());
    t.click(Face::BottomOutside, 120.0, 100.0);
    assert!(t.last_echo().contains("on connector plate 1"), "{}", t.last_echo());
    t.typed("Wall");
    t.click(Face::BottomOutside, 180.0, 100.0);
    t.typed("");
    let doc = t.h.doc();
    let mut on: Vec<_> = doc.panel_items().values().filter(|it| !it.is_fitted_plate()).map(|it| it.plate).collect();
    on.sort();
    assert_eq!(on, [None, Some(plate)]);
}

fn parts(t: &mut Panel) -> Vec<PanelPart> {
    let doc = t.h.doc();
    parts_on_page(&doc, t.page, &DrawStyles::new(&doc, &ecad_model::palette::sheet::PAPER), &Views::default(), None)
}

/// The plate is an outline on its own side and dashed on the other, turned over front to back as the bottom is, named on both.
#[test]
fn a_plate_is_drawn_from_both_sides() {
    let (mut t, plate) = with_gland();
    let deep = 250.0;
    let l = t.layout();
    let drawn: Vec<PanelPart> = parts(&mut t).into_iter().filter(|p| p.of == PanelObject::Item(plate)).collect();
    for (face, y) in [(Face::BottomOutside, 50.0), (Face::BottomInside, deep - 50.0)] {
        let corner = l.to_page(face, FacePt::new(50.0, y)).unwrap();
        let near = |p: &PanelPart| {
            let is = |x: f64, y: f64| (x - corner.x).abs() < 1e-6 && (y - corner.y).abs() < 1e-6;
            match &p.kind {
                EntityKind::LwPolyline(l) => l.vertices.iter().any(|v| is(v.p.x, v.p.y)),
                EntityKind::Line(l) => is(l.a.x, l.a.y) || is(l.b.x, l.b.y),
                _ => false,
            }
        };
        assert!(drawn.iter().any(near), "a corner on the {}: {:?}", face.name(), drawn.iter().map(|p| &p.kind).collect::<Vec<_>>());
    }
    let named = |p: &&PanelPart| matches!(&p.kind, EntityKind::Text(x) if x.value.to_lowercase().contains("gland plate 1"));
    assert_eq!(parts(&mut t).iter().filter(named).count(), 2, "its name on both sides");
}

/// Connectors in a plate, seen from both sides: no tag is written over the plate's name.
#[test]
fn the_tags_of_a_plates_devices_keep_off_its_name() {
    let mut t = panel();
    t.h.run("enclosure", json!({"location": "+CP1", "size": "600x600x210"})).unwrap();
    t.h.run("pageprops", json!({"page": t.page.hex(), "views": ["right-inside", "right-outside"], "scale": "1:4"})).unwrap();
    let plate = make(&mut t, "fittedplate", json!({"face": "right-outside", "at": [105, 380], "size": "150x220", "use": "connector"}));
    make(&mut t, "cutout", json!({"face": "right-outside", "at": [105, 380], "size": "130x190"}));
    for (k, at) in [(0, [70, 430]), (1, [140, 430])] {
        let d = t.k[k].hex();
        for (key, value) in [("tag", ["-X11", "-X12"][k]), ("mounting", "wall"), ("cut_out", "34x36"), ("size", "42x46x40")] {
            t.h.run("setprop", json!({"device": d, "key": key, "value": value})).unwrap();
        }
        let p = json!({"device": d, "page": t.page.hex(), "face": "right-outside", "at": at, "plate": plate.hex()});
        t.h.run("placefootprint", p).unwrap();
    }
    t.h.check();
    let doc = t.h.doc();
    let boxes = boxes(&doc, &parts(&mut t));
    let of = |start: &'static str| boxes.iter().filter(move |b| b.0.starts_with(start));
    assert_eq!((of("Connector plate").count(), of("-X").count()), (2, 4), "each on both sides: {boxes:?}");
    for name in of("Connector plate") {
        for tag in of("-X") {
            assert!(apart(name.1, tag.1), "{tag:?} over {name:?}");
        }
    }
}

/// One piece on the BOM, by its part or by its use and size, at its enclosure's location; the wall's drilling leaves its holes out.
#[test]
fn a_plate_is_bought_and_drilled_by_itself() {
    let (mut t, plate) = with_gland();
    let on = hole(&mut t, Some(plate), 100.0);
    let wall = hole(&mut t, None, 400.0);
    let rows = |t: &mut Panel| -> Vec<BomRow> {
        t.h.run("bom", json!({})).unwrap();
        t.h.checks_as_built("plates");
        t.h.cfg(|p| p.reports().bom_with(Group::Location, false))
    };
    t.h.run("fittedplate", json!({"item": plate.hex(), "manufacturer": "Generic", "manufacturer_part_no": "GP-200"})).unwrap();
    let all = rows(&mut t);
    let row = all.iter().find(|r| r.manufacturer_part_no.as_deref() == Some("GP-200")).unwrap();
    assert_eq!((row.qty_text().as_str(), row.location.as_deref()), ("1", Some("+CP1")));
    assert_eq!(row.description.as_deref(), Some("Gland plate 200 \u{d7} 100"));

    let doc = t.h.doc();
    let e = *doc.enclosures().keys().next().unwrap();
    let d = drilling(&doc, e, Face::BottomOutside);
    let holes: Vec<_> = d.holes.iter().filter_map(|h| h.item).collect();
    assert_eq!((holes, d.plates), (vec![wall], vec![plate]));
    assert_eq!(item(&doc, on).plate, Some(plate));
    assert!(doc.representations().values().all(|r| !matches!(&r.form, Form::Footprint(p) if p.plate.is_some())));
}

/// A hole is dimensioned from its plate's own corner.
#[test]
fn a_hole_is_dimensioned_from_its_plates_corner() {
    let (mut t, plate) = with_gland();
    let on = hole(&mut t, Some(plate), 100.0);
    let a = json!({"item": {"item": plate.hex(), "point": "bottom-left"}});
    let b = json!({"item": {"item": on.hex(), "point": "centre"}});
    make(&mut t, "dimension", json!({"face": "bottom-outside", "a": a, "b": b, "axis": "horizontal", "offset": -20}));
    let read = |t: &mut Panel| parts(t).iter().any(|p| matches!(&p.kind, EntityKind::Text(x) if x.value == "50"));
    assert!(read(&mut t));
    t.h.run("panelmove", json!({"item": plate.hex(), "by": [40, 0]})).unwrap();
    t.h.check();
    assert!(read(&mut t), "it goes with the plate and still says 50");
}

/// An export for 3D has every fitted plate and says which one a thing is on; nothing is left out for its face.
#[test]
fn an_export_has_the_fitted_plates() {
    let (mut t, _) = with_gland();
    let on_plate = make(&mut t, "fittedplate", json!({"face": "plate", "at": [200, 300], "size": "200x100", "use": "mounting"}));
    make(&mut t, "cutout", json!({"face": "plate", "at": [200, 300], "size": "20", "plate": on_plate.hex()}));
    let v = t.h.run("panelexport", json!({"location": "+CP1"})).unwrap();
    assert!(message(&v).contains("2 fitted plates"), "{v}");
    assert_eq!((&v["fitted_plates"], &v["cut_outs"]), (&json!(2), &json!(1)));
    assert!(!message(&v).contains("left out"), "{v}");
    let x = &v["exchange"];
    assert_eq!(x["fitted_plates"].as_array().unwrap().iter().filter(|p| p["id"] == x["cut_outs"][0]["plate"]).count(), 1, "{v}");
}
