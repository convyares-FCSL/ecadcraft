//! Edits on the panel layout that must keep it whole: a vertical rail turned keeps its devices on it, a run's
//! face changes only by `panelmove`, and nothing is placed on a face the enclosure does not have (an enclosure
//! with no door), while what was already there shows in Checks.

use crate::common::{H, id, place};

use ecad_electrical::panel::{footprint_area, footprint_of};
use ecad_engine::dev::debug::ObjectId;
use ecad_engine::dev::objects::object_label;
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::in_3d::*;
use ecad_model::objects::panel::{Axis, DeviceSize, Face, FacePt, PanelItemKind, QuarterTurn, RailProfile, Size2, Size3};
use ecad_model::objects::underlay::AssetHash;
use ecad_model::{DeviceId, Enclosure, Form, Op, PageId, PanelItem, PanelItemId, Representation};
use serde_json::json;

const SEED: u64 = 0x25_0407;

fn device(h: &mut H, at: (f64, f64)) -> DeviceId {
    let v = place(h, "coil", at);
    let d = v["device"].as_str().unwrap().to_string();
    h.run("setprop", json!({"device": d, "key": "location", "value": "+CP1"})).unwrap();
    h.run("setprop", json!({"device": d, "key": "size", "value": "45x90x75"})).unwrap();
    h.run("setprop", json!({"device": d, "key": "mounting", "value": "rail"})).unwrap();
    id(&v, "device")
}

/// Two devices of +CP1 and its panel layout page.
fn panel() -> (H, PageId, Vec<DeviceId>) {
    let mut h = H::new(SEED);
    let k = vec![device(&mut h, (100.0, 100.0)), device(&mut h, (150.0, 100.0))];
    let v = h.run("newpage", json!({"location": "+CP1"})).unwrap();
    let page: PageId = id(&v, "page");
    (h, page, k)
}

fn checks_of(h: &mut H, kind: &str) -> Vec<String> {
    let v = h.run("checks", json!({})).unwrap();
    let rows = v["rows"].as_array().or_else(|| v["checks"].as_array()).cloned().unwrap_or_default();
    rows.into_iter().filter(|r| r["kind"] == kind).map(|r| r.to_string()).collect()
}

/// A vertical rail turned a quarter lies along x on the side its devices turn to, so they stay on it.
#[test]
fn a_vertical_rail_turned_keeps_its_devices_on_it() {
    let (mut h, page, k) = panel();
    let v = h.run("rail", json!({"location": "+CP1", "from": [400, 100], "length": 300, "axis": "vertical"})).unwrap();
    let rail: PanelItemId = id(&v, "item");
    h.run("placefootprint", json!({"device": k[0].hex(), "page": page, "at": [400, 150], "rail": rail})).unwrap();
    h.run("placefootprint", json!({"device": k[1].hex(), "page": page, "at": [400, 300], "rail": rail})).unwrap();
    h.run("panelrotate", json!({"item": rail})).unwrap();

    let doc = h.doc();
    let PanelItemKind::Rail { from, length, axis, .. } = doc.panel_items()[&rail].kind else { panic!("a rail") };
    assert_eq!(axis, Axis::Horizontal);
    for d in &k {
        let f = footprint_of(&doc, *d).unwrap();
        let r = footprint_area(&doc, &f);
        let mid = (r.x0 + r.x1) / 2.0;
        assert!(mid >= from.x.0 - 1e-6 && mid <= from.x.0 + length.0 + 1e-6, "{d:?} at {r:?} is off the rail {from:?} + {}", length.0);
    }
}

/// A real device's middle is seldom on its rail's line. Moved along the rail it keeps the rail and stays as far off the line; moved
/// off it, by its end or across, it is on no rail.
#[test]
fn a_device_off_its_rails_centre_line_keeps_the_rail_when_moved_along_it() {
    for (axis, from, at, along, across) in [
        ("horizontal", [20, 600], FacePt::new(100.0, 576.5), [50.0, 2.0], [0.0, -40.0]),
        ("vertical", [400, 100], FacePt::new(376.5, 150.0), [2.0, 50.0], [-40.0, 0.0]),
    ] {
        let (mut h, page, k) = panel();
        let v = h.run("rail", json!({"location": "+CP1", "from": from, "length": 300, "axis": axis})).unwrap();
        let rail: PanelItemId = id(&v, "item");
        h.run("placefootprint", json!({"device": k[0].hex(), "page": page, "at": from, "rail": rail})).unwrap();
        // 23.5 mm off the line: past the rail's own half width, as an update from 3D may put it.
        let rep = footprint_of(&h.doc(), k[0]).unwrap();
        let before = h.doc().representations()[&rep.rep].clone();
        let place = ecad_model::PanelPlacement { at, rail: Some(rail), ..rep.place };
        let after = Representation { form: Form::Footprint(place), ..before.clone() };
        h.project.apply_ops(&mut h.s, "Update", vec![Op::ModifyRepresentation { id: rep.rep, before, after }]).unwrap();

        h.run("panelmove", json!({"device": k[0].hex(), "by": along})).unwrap();
        let f = footprint_of(&h.doc(), k[0]).unwrap().place;
        let there = if axis == "horizontal" { FacePt::new(150.0, 576.5) } else { FacePt::new(376.5, 200.0) };
        assert_eq!((f.at, f.rail), (there, Some(rail)), "{axis}");
        h.run("panelmove", json!({"device": k[0].hex(), "by": across})).unwrap();
        assert_eq!(footprint_of(&h.doc(), k[0]).unwrap().place.rail, None, "{axis}");
    }
}

/// `rail {item, face}` does not move a rail to the other face: that is `panelmove`'s, with its devices.
#[test]
fn a_run_changes_face_only_by_panelmove() {
    let (mut h, page, k) = panel();
    let v = h.run("rail", json!({"location": "+CP1", "from": [20, 600], "length": 300})).unwrap();
    let rail: PanelItemId = id(&v, "item");
    h.run("placefootprint", json!({"device": k[0].hex(), "page": page, "at": [100, 600], "rail": rail})).unwrap();
    let err = h.run("rail", json!({"item": rail, "face": "door-outside"})).unwrap_err();
    assert!(err.contains("panelmove"), "{err}");
    let err = h.run("trunking", json!({"location": "+CP1", "from": [20, 500], "length": 300})).and_then(|v| {
        let t: PanelItemId = id(&v, "item");
        h.run("trunking", json!({"item": t, "face": "door-outside"}))
    });
    assert!(err.is_err(), "{err:?}");
}

/// With the door taken away, nothing new goes on the door, and what is still there is a Checks row.
#[test]
fn nothing_goes_on_a_door_the_enclosure_does_not_have() {
    let (mut h, page, k) = panel();
    let v = h.run("cutout", json!({"location": "+CP1", "face": "door-outside", "at": [100, 100], "size": "22.5"})).unwrap();
    let cut: PanelItemId = id(&v, "item");
    h.run("enclosure", json!({"location": "+CP1", "door": "none"})).unwrap();

    let err = h.run("placefootprint", json!({"device": k[0].hex(), "page": page, "face": "door-outside", "at": [100, 300]})).unwrap_err();
    assert!(err.contains("has no door"), "{err}");
    let err = h.run("cutout", json!({"location": "+CP1", "face": "door-outside", "at": [200, 200], "size": "22.5"})).unwrap_err();
    assert!(err.contains("has no door"), "{err}");
    let err = h.run("rail", json!({"location": "+CP1", "face": "door-outside", "from": [20, 600], "length": 300})).unwrap_err();
    assert!(err.contains("has no door"), "{err}");

    let rows = checks_of(&mut h, "off-face");
    assert!(rows.iter().any(|r| r.contains("no longer has")), "{rows:#?} (cut-out {cut:?})");
}

/// A location with an enclosure is in use: it is not removed, by name or as unused, nor merged away.
#[test]
fn a_location_with_an_enclosure_stays() {
    let mut h = H::new(SEED);
    h.run("designationadd", json!({"aspect": "location", "tag": "+CP1"})).unwrap();
    h.run("designationadd", json!({"aspect": "location", "tag": "+CP2"})).unwrap();
    h.run("enclosure", json!({"location": "+CP1"})).unwrap();

    let err = h.run("designationremove", json!({"aspect": "location", "tag": "+CP1"})).unwrap_err();
    assert!(err.contains("has an enclosure"), "{err}");
    h.run("designationremove", json!({"aspect": "location", "unused": true})).unwrap();
    let codes: Vec<String> = h.doc().project().locations.iter().map(|l| l.tag.to_string()).collect();
    assert_eq!(codes, vec!["+CP1".to_string()], "+CP2 was unused, +CP1 has the enclosure");
}

/// `deleteenclosure` with drawing on the panel layout page refuses in words, writes nothing and leaves the page
/// shown; with only the layout on it, it goes in one transaction and the page before it is shown.
#[test]
fn deleteenclosure_keeps_drawing_on_its_page() {
    let (mut h, page, k) = panel();
    h.activate(page);
    h.run("placefootprint", json!({"device": k[0].hex(), "page": page, "at": [100, 300]})).unwrap();
    h.run("line", json!({"points": [[0, 15], [60, 15]]})).unwrap();
    let before = h.doc().clone();
    let err = h.run("deleteenclosure", json!({"location": "+CP1"})).unwrap_err();
    assert!(err.contains("has drawing on it"), "{err}");
    assert!(h.doc() == before, "nothing written");
    assert_eq!(h.p(|p| p.active_page()), Some(page), "the page stays shown");
}

/// What goes with an enclosure is counted from the delete's own changes: its pages, runs, cut-outs and dimensions, and the
/// devices that come off it.
#[test]
fn what_goes_with_an_enclosure_is_counted() {
    let (mut h, page, k) = panel();
    h.run("placefootprint", json!({"device": k[0].hex(), "page": page, "at": [100, 300]})).unwrap();
    h.run("rail", json!({"location": "+CP1", "from": [20, 600], "length": 300})).unwrap();
    for y in [200, 400] {
        h.run("trunking", json!({"location": "+CP1", "from": [20, y], "length": 300, "size": "60x80"})).unwrap();
    }
    h.run("cutout", json!({"location": "+CP1", "face": "door-outside", "at": [100, 100], "size": "22.5"})).unwrap();
    let ends = ["start", "end"].map(|p| json!({"face": {"face": "plate", "point": p}}));
    h.run("dimension", json!({"location": "+CP1", "a": ends[0], "b": ends[1]})).unwrap();
    let goes = ecad_electrical::panel::commands::plan_delete_enclosure(&h.doc(), "+CP1", page).unwrap().goes();
    let want = ecad_electrical::panel::commands::GoesWithEnclosure {
        pages: 1,
        devices: 1,
        rails: 1,
        trunking: 2,
        cut_outs: 1,
        dimensions: 1,
        ..Default::default()
    };
    assert_eq!(goes, want);
}

/// A panel layout page is made by location; the type alone makes no page with no enclosure.
#[test]
fn a_panel_layout_page_is_made_by_location() {
    let mut h = H::new(SEED);
    let pages = h.doc().page_order().len();
    let err = h.run("newpage", json!({"type": "panel"})).unwrap_err();
    assert!(err.contains("made for a location"), "{err}");
    assert_eq!(h.doc().page_order().len(), pages);
}

/// A dimension is made between points on its own face of its own enclosure: an end on the other face, or naming
/// an item that is not there, is refused; one between two points on the plate is made.
#[test]
fn a_dimensions_ends_are_on_its_own_face() {
    let (mut h, _, _) = panel();
    let v = h.run("cutout", json!({"location": "+CP1", "face": "door-outside", "at": [100, 100], "size": "22.5"})).unwrap();
    let cut = v["item"].as_str().unwrap().to_string();
    let v = h.run("rail", json!({"location": "+CP1", "from": [20, 600], "length": 300})).unwrap();
    let rail = v["item"].as_str().unwrap().to_string();
    let corner = json!({"face": {"face": "plate", "point": "start"}});

    let err = h.run("dimension", json!({"location": "+CP1", "a": corner, "b": {"item": {"item": cut, "point": "centre"}}})).unwrap_err();
    assert!(err.contains("not on +CP1's plate"), "{err}");
    let v = h.run("rail", json!({"location": "+CP1", "from": [20, 400], "length": 300})).unwrap();
    let gone = v["item"].as_str().unwrap().to_string();
    h.run("deletepanelitem", json!({"item": gone})).unwrap();
    let err = h.run("dimension", json!({"location": "+CP1", "a": corner, "b": {"item": {"item": gone, "point": "start"}}})).unwrap_err();
    assert!(err.contains("not on +CP1's plate"), "{err}");
    h.run("dimension", json!({"location": "+CP1", "a": corner, "b": {"item": {"item": rail, "point": "start"}}})).unwrap();
}

/// Place from list on the page of a location with no devices says how to give it one, not that all are placed.
#[test]
fn place_from_list_on_a_new_location_says_how_to_give_it_devices() {
    let mut h = H::new(SEED);
    h.run("designationadd", json!({"aspect": "location", "tag": "+CP1"})).unwrap();
    let v = h.run("newpage", json!({"location": "+CP1"})).unwrap();
    let page: PageId = id(&v, "page");
    h.activate(page);
    h.s.start("placefootprint").unwrap();
    let prompt = h.s.current_prompt().map(|p| p.display()).unwrap_or_default();
    let said = format!("{prompt} {}", h.s.log.last().cloned().unwrap_or_default());
    assert!(said.contains("+CP1 has no devices yet") && said.contains("location box"), "{said}");
}

/// `project` lists a panel layout page as `panel`.
#[test]
fn project_lists_a_panel_layout_page() {
    let (mut h, page, _) = panel();
    let v = h.run("project", json!({})).unwrap();
    let pages = v["pages"].as_array().cloned().unwrap_or_default();
    let row = pages.iter().find(|p| p["page"] == json!(page.hex())).unwrap_or_else(|| panic!("{v}"));
    assert_eq!(row["kind"], json!("panel"), "{row}");
}

/// An empty rail uses 0 mm, never -0 (an empty sum of floats is negative zero).
#[test]
fn an_empty_rail_uses_zero_not_negative_zero() {
    let (mut h, _, _) = panel();
    let v = h.run("rail", json!({"location": "+CP1", "from": [20, 300], "length": 360})).unwrap();
    let rail: PanelItemId = id(&v, "item");
    let u = ecad_electrical::panel::rail_use(&h.doc(), rail).unwrap();
    assert!(u.used == 0.0 && u.used.is_sign_positive(), "{}", u.used);
}

/// A device of +CP1 placed on +CP1's panel layout page is in +CP1: Checks no longer says none of its symbols is.
#[test]
fn a_placed_footprint_is_in_its_panels_location() {
    let (mut h, page, k) = panel();
    let first = h.doc().page_order()[0];
    h.activate(first);
    h.run("locationbox", json!({"location": "+CP2", "corners": [[60, 60], [200, 140]]})).unwrap();
    h.activate(page);
    assert_eq!(checks_of(&mut h, "location-unused").len(), 2, "before: the symbols are in +CP2");
    h.run("placefootprint", json!({"device": k[0].hex(), "page": page, "at": [100, 300]})).unwrap();
    let rows = checks_of(&mut h, "location-unused");
    assert_eq!(rows.len(), 1, "only the device not placed yet: {rows:?}");
    assert!(!rows[0].contains(&k[0].hex()), "{rows:?}");
}

/// On a rail, a device clicked a little or a long way from its neighbour butts against it, on the side clicked.
#[test]
fn a_rail_device_butts_against_its_nearest_neighbour() {
    let (mut h, page, k) = panel();
    let v = h.run("rail", json!({"location": "+CP1", "from": [20, 300], "length": 360})).unwrap();
    let rail: PanelItemId = id(&v, "item");
    h.run("placefootprint", json!({"device": k[0].hex(), "page": page, "at": [60, 300], "rail": rail})).unwrap();
    let d = h.doc();
    let first = footprint_area(&d, &footprint_of(&d, k[0]).unwrap());
    let size = ecad_model::objects::panel::Size2::new(45.0, 90.0);
    let fp = |x: f64| ecad_model::objects::panel::FacePt::new(x, 300.0);
    // 13 mm clear of -K01: butted.
    let near = ecad_electrical::panel::pick::on_rail(&d, rail, Some(k[1]), size, fp(first.x1 + 13.0 + 22.5));
    assert!((near.x.0 - (first.x1 + 22.5)).abs() < 1e-6, "butted: {near:?} against {first:?}");
    // 13 mm clear on the left side: butted there.
    let left = ecad_electrical::panel::pick::on_rail(&d, rail, Some(k[1]), size, fp(first.x0 - 13.0 - 22.5));
    assert!((left.x.0 - (first.x0 - 22.5)).abs() < 1e-6, "{left:?}");
    // 60 mm clear (wider than the device): butted too.
    let far = ecad_electrical::panel::pick::on_rail(&d, rail, Some(k[1]), size, fp(first.x1 + 60.0 + 22.5));
    assert!((far.x.0 - (first.x1 + 22.5)).abs() < 1e-6, "{far:?}");
}

/// A device or a rail moved, turned or resized by hand keeps what 3D last said of it, so it can still be told where the
/// change was made; the debugger shows both.
#[test]
fn an_edit_by_hand_keeps_what_3d_last_said() {
    let (mut h, page, k) = panel();
    let v = h.run("rail", json!({"location": "+CP1", "from": [20, 600], "length": 300})).unwrap();
    let rail: PanelItemId = id(&v, "item");
    h.run("placefootprint", json!({"device": k[0].hex(), "page": page, "at": [100, 600], "rail": rail})).unwrap();
    let doc = h.doc();
    let view = |n: u8| AssetHash([n; 32]);
    let device = DeviceIn3d {
        face: Face::Plate,
        at: FacePt::new(100.0, 600.0),
        turn: QuarterTurn::R0,
        part_no: None,
        shape: Some(ShapeIn3d {
            size: DeviceSize::new(45.0, 90.0, Some(75.0)),
            front: Mm(82.5),
            picture: Picture { view: view(7), fits: Size2::new(45.0, 90.0) },
            from_left: Some(Picture { view: view(6), fits: Size2::new(75.0, 90.0) }),
        }),
    };
    let run = ItemIn3d::Rail {
        face: Face::Plate,
        from: FacePt::new(20.0, 600.0),
        axis: Axis::Horizontal,
        length: Mm(300.0),
        profile: RailProfile::Ts35x7_5,
        part_no: None,
    };
    let box_in_3d = EnclosureIn3d {
        link: LinkTo3d::Follows,
        taken: DrawingFingerprint(view(8)),
        size: Size3::new(600.0, 800.0, 250.0),
        plate: SheetIn3d { size: Size2::new(530.0, 730.0), view: view(9) },
        door: None,
        room: None,
        left_out: vec![LeftOut { name: "Earth bar".parse().unwrap(), why: WhyLeftOut::NoDevice }],
    };
    let f = footprint_of(&doc, k[0]).unwrap();
    let before = doc.representations()[&f.rep].clone();
    let place = ecad_model::PanelPlacement { in_3d: Some(Box::new(device.clone())), ..f.place.clone() };
    let item = doc.panel_items()[&rail].clone();
    let (e, enclosure) = doc.enclosures().iter().next().map(|(k, v)| (*k, v.clone())).unwrap();
    let ops = vec![
        Op::ModifyRepresentation { id: f.rep, after: Representation { form: Form::Footprint(place), ..before.clone() }, before },
        Op::ModifyPanelItem { id: rail, after: PanelItem { in_3d: Some(run.clone()), ..item.clone() }, before: item },
        Op::ModifyEnclosure { id: e, after: Enclosure { in_3d: Some(Box::new(box_in_3d.clone())), ..enclosure.clone() }, before: enclosure },
    ];
    h.project.apply_ops(&mut h.s, "Update", ops).unwrap();

    h.run("panelmove", json!({"device": k[0].hex(), "by": [50, 0]})).unwrap();
    h.run("panelrotate", json!({"device": k[0].hex()})).unwrap();
    h.run("rail", json!({"item": rail, "length": 400})).unwrap();
    h.run("panelmove", json!({"item": rail, "by": [0, -100]})).unwrap();

    let doc = h.doc();
    let f = footprint_of(&doc, k[0]).unwrap();
    assert_ne!((f.place.at, f.place.turn), (device.at, device.turn), "moved and turned");
    assert_eq!(f.place.in_3d.as_deref(), Some(&device));
    let item = &doc.panel_items()[&rail];
    let PanelItemKind::Rail { from, length, .. } = item.kind else { panic!("a rail") };
    assert_eq!((from.y, length), (Mm(500.0), Mm(400.0)));
    assert_eq!(item.in_3d.as_ref(), Some(&run));

    for (object, want) in [
        (ObjectId::Representation(f.rep), "in 3D on the plate at 100, 600, 45 × 90 × 75, front 82.5 mm, picture 07070707…"),
        (ObjectId::PanelItem(rail), "rail ts35x7.5 400 mm on the plate · in 3D rail ts35x7.5 300 mm on the plate from 20, 600, horizontal"),
        (
            ObjectId::Enclosure(e),
            "follows 3D, drawing 08080808…, 600 × 800 × 250, plate 530 × 730, no door, left out: Earth bar (no device assigned)",
        ),
    ] {
        let label = object_label(&doc, object);
        assert!(label.contains(want), "{want} in {label}");
    }
}
