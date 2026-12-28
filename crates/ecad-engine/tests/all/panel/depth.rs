//! The cabinet in depth: the check for what meets with the door shut, by the sizes of what stands on every side; the smallest gap; and
//! the two views of it, where a blank is drawn as one and nothing can be placed.

use ecad_canvas::doc::EntityKind;
use ecad_canvas::{Input, geom::Vec2};
use ecad_electrical::panel::depth::{Cabinet, Gap, Other, Solid, Thing, clashes, smallest_gap};
use ecad_electrical::panel::geometry::Rect;
use ecad_engine::panel::draw::{PanelObject, PanelPart, Tone, parts_on_page};
use ecad_engine::panel::views::Views;
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{DepthFrom, Enclosure, Face, FacePt, Size2, Size3, View};
use ecad_model::{DeviceId, LocationId, PanelItemId, RepresentationId};
use serde_json::{Value, json};

use super::forms::{Panel, panel};

const LEFT: View = View::Depth(DepthFrom::Left);
const RIGHT: View = View::Depth(DepthFrom::Right);

fn cabinet(w: f64, h: f64, d: f64, room: Option<f64>) -> Enclosure {
    Enclosure { room: room.map(Mm), ..Enclosure::new(LocationId(1), Size3::new(w, h, d), Size2::new(w - 100.0, h - 100.0)) }
}

/// A device `n` of `w` × `h` with its middle at `at` of `face`.
fn solid(n: u128, face: Face, at: (f64, f64), (w, h): (f64, f64), depth: f64, behind: f64) -> Solid {
    let area = Rect::centred(FacePt::new(at.0, at.1), Size2::new(w, h));
    Solid { of: Thing::Device(DeviceId(n), RepresentationId(n)), face, area, from: 0.0, depth: Some(depth), behind: Some(behind) }
}

/// Every pair of faces that can meet: what stands on them is in the one corner of the cabinet both reach.
#[test]
fn things_on_any_two_sides_meet_where_their_boxes_do() {
    // 600 x 800 x 210 with the plate 30 from the back; its left is 50 from the enclosure's.
    let enc = cabinet(600.0, 800.0, 210.0, Some(180.0));
    let small = (40.0, 40.0);
    // Behind the door, 172 from the back to its front: x 60 to 100, y 380 to 420.
    let on_plate = solid(1, Face::Plate, (30.0, 350.0), small, 142.0, 0.0);
    let cases = [
        (solid(2, Face::DoorOutside, (80.0, 400.0), small, 5.0, 48.0), 10.0),
        // Seen from inside, its left is the cabinet's right.
        (solid(2, Face::DoorInside, (520.0, 400.0), small, 48.0, 0.0), 10.0),
        // From within, the front edge of the left side is at its left, of the right side at its right.
        (solid(2, Face::LeftInside, (110.0, 400.0), small, 65.0, 0.0), 5.0),
        // From outside the front of the left side is at its right.
        (solid(2, Face::LeftOutside, (100.0, 400.0), small, 5.0, 65.0), 5.0),
    ];
    for (other, by) in cases {
        let found = clashes(&enc, &[on_plate, other]);
        assert_eq!(found.len(), 1, "{}", other.face.name());
        assert!((found[0].by - by).abs() < 1e-9, "{}: {}", other.face.name(), found[0].by);
        assert_eq!((found[0].a, found[0].b), (0, Other::Solid(1)), "what is on the plate comes first");
        assert_eq!(clashes(&enc, &[other, on_plate])[0].a, 1, "whatever their order");
    }
    // The top and the right side, with nothing of the plate: the corner at the top right.
    let top = solid(1, Face::TopInside, (580.0, 100.0), small, 100.0, 0.0);
    let right = solid(2, Face::RightInside, (100.0, 720.0), small, 30.0, 0.0);
    assert!((clashes(&enc, &[top, right])[0].by - 30.0).abs() < 1e-9);
    let bottom = solid(1, Face::BottomOutside, (580.0, 100.0), small, 10.0, 100.0);
    assert!(clashes(&enc, &[bottom, right]).is_empty(), "the other end of the wall");
}

/// 1 mm is touching, more is a row; a blank is never one.
#[test]
fn more_than_a_millimetre_meets_and_a_blank_never_does() {
    let enc = cabinet(600.0, 800.0, 210.0, Some(180.0));
    let at = |depth: f64| {
        [solid(1, Face::Plate, (100.0, 100.0), (45.0, 90.0), depth, 0.0), solid(2, Face::DoorOutside, (150.0, 150.0), (96.0, 96.0), 8.0, 50.0)]
    };
    assert!(clashes(&enc, &at(131.0)).is_empty());
    let found = clashes(&enc, &at(131.1));
    assert!((found[0].by - 1.1).abs() < 1e-9, "{found:?}");
    let [mut a, mut b] = at(150.0);
    assert!(clashes(&Enclosure { room: None, ..enc.clone() }, &[a, b]).is_empty(), "no plate to door");
    a.depth = None;
    assert!(clashes(&enc, &[a, b]).is_empty(), "no depth");
    a.depth = Some(150.0);
    b.behind = None;
    assert!(clashes(&enc, &[a, b]).is_empty(), "no depth behind");
}

/// On the plate, a device that reaches through the shut door meets the door itself.
#[test]
fn a_device_longer_than_the_room_reaches_through_the_door() {
    let enc = cabinet(600.0, 800.0, 210.0, Some(180.0));
    let at = |depth: f64| [solid(1, Face::Plate, (100.0, 100.0), (45.0, 90.0), depth, 0.0)];
    assert!(clashes(&enc, &at(181.0)).is_empty());
    let found = clashes(&enc, &at(185.0));
    assert_eq!((found[0].b, found[0].by), (Other::Door, 5.0));
    assert!(clashes(&Enclosure { door: None, ..enc }, &at(185.0)).is_empty(), "with no door it is only deep");
}

#[test]
fn the_smallest_gap_is_to_a_device_the_door_or_the_plate() {
    let enc = cabinet(600.0, 800.0, 210.0, Some(180.0));
    let g = solid(1, Face::Plate, (100.0, 100.0), (45.0, 90.0), 120.0, 0.0);
    let p = solid(2, Face::DoorOutside, (150.0, 150.0), (96.0, 96.0), 8.0, 49.5);
    assert_eq!(smallest_gap(&enc, &[g, p]), Some(Gap { mm: 10.5, a: 0, to: Other::Solid(1) }));
    let aside = solid(2, Face::DoorOutside, (450.0, 600.0), (96.0, 96.0), 8.0, 49.5);
    assert_eq!(smallest_gap(&enc, &[g, aside]), Some(Gap { mm: 60.0, a: 0, to: Other::Door }));
    let deep = Solid { behind: Some(175.0), ..aside };
    assert_eq!(smallest_gap(&enc, &[g, deep]), Some(Gap { mm: 5.0, a: 1, to: Other::Plate }));
    assert_eq!(smallest_gap(&enc, &[]), None);
    assert_eq!(smallest_gap(&Enclosure { door: None, ..enc.clone() }, &[g]), None);
    assert_eq!(smallest_gap(&Enclosure { room: None, ..enc }, &[g, p]), None);
}

/// Boxes are found by place, not each compared with each.
#[test]
fn twice_the_devices_is_about_twice_the_boxes_compared() {
    let work = |rows: u32| {
        let high = f64::from(rows) * 100.0 + 200.0;
        let enc = cabinet(1200.0, high, 210.0, Some(180.0));
        let mut all = Vec::new();
        for n in 0..rows * 20 {
            let at = (30.0 + f64::from(n % 20) * 50.0, 60.0 + f64::from(n / 20) * 100.0);
            all.push(solid(u128::from(n), Face::Plate, at, (45.0, 90.0), 140.0, 0.0));
            all.push(solid(u128::from(n) + 10_000, Face::DoorOutside, (at.0 + 60.0, at.1 + 50.0), (45.0, 90.0), 5.0, 45.0));
        }
        let before = ecad_electrical::dev::boxes_compared();
        assert!(clashes(&enc, &all).len() >= (rows * 20) as usize);
        assert!(smallest_gap(&enc, &all).is_some());
        ecad_electrical::dev::boxes_compared() - before
    };
    let (one, two) = (work(20), work(40));
    assert!(one > 0 && two < one * 5 / 2, "{one} for 800 devices, {two} for 1600");
}

/// A plate device -G01 on the plate and -P01 in the door before it, 600 × 800 × 210 with 180 of room. They have 12 mm between them.
pub(super) fn before_each_other() -> Panel {
    let mut t = panel();
    t.h.run("enclosure", json!({"location": "+CP1", "size": "600x800x210", "plate": "500x700", "door": "600x800", "room": 180})).unwrap();
    let (g, p, page) = (t.k[0].hex(), t.k[1].hex(), t.page.hex());
    for (d, key, value) in [
        (&g, "tag", "-G01"),
        (&g, "size", "60x120x120"),
        (&g, "mounting", "plate"),
        (&p, "tag", "-P01"),
        (&p, "size", "96x96x8"),
        (&p, "mounting", "door"),
        (&p, "behind", "48"),
    ] {
        t.h.run("setprop", json!({"device": d, "key": key, "value": value})).unwrap();
    }
    t.h.run("placefootprint", json!({"device": g, "page": page, "face": "plate", "at": [200, 400]})).unwrap();
    t.h.run("placefootprint", json!({"device": p, "page": page, "face": "door-outside", "at": [260, 470]})).unwrap();
    t.h.check();
    t
}

fn rows(t: &mut Panel) -> Vec<Value> {
    t.h.check();
    let v = t.h.run("checks", json!({"limit": 500})).unwrap();
    let rows = v["checks"].as_array().unwrap().clone();
    rows.into_iter().filter(|r| r["kind"] == "depth-clash" && r["ignored"] != json!(true)).collect()
}

fn says(t: &mut Panel) -> Vec<String> {
    rows(t).iter().map(|r| r["which"].as_str().unwrap_or_default().to_string()).collect()
}

pub(super) fn set(t: &mut Panel, k: usize, key: &str, value: &str) {
    let d = t.k[k].hex();
    t.h.run("setprop", json!({"device": d, "key": key, "value": value})).unwrap();
}

/// The row comes and goes with what made it: a size, a place, the room, a tag, and what stands on the enclosure at all. `H::check`
/// compares each time with every row worked out from new.
#[test]
fn the_row_follows_every_edit_that_moves_a_box() {
    let mut t = before_each_other();
    assert!(rows(&mut t).is_empty());
    set(&mut t, 0, "size", "60x120x140");
    assert_eq!(says(&mut t), ["-G01 on the plate and -P01 in the door meet by 8 mm with the door shut"]);
    set(&mut t, 1, "tag", "-P02");
    assert_eq!(says(&mut t), ["-G01 on the plate and -P02 in the door meet by 8 mm with the door shut"]);
    set(&mut t, 1, "behind", "30");
    assert!(rows(&mut t).is_empty());
    t.h.run("enclosure", json!({"location": "+CP1", "room": 165})).unwrap();
    assert_eq!(rows(&mut t).len(), 1, "5 mm");
    t.h.run("enclosure", json!({"location": "+CP1", "room": null})).unwrap();
    assert!(rows(&mut t).is_empty(), "a blank gives no result");
    t.h.run("undo", json!({})).unwrap();
    assert_eq!(rows(&mut t).len(), 1);
    let p = t.k[1].hex();
    t.h.run("panelmove", json!({"device": p, "by": [0, 200]})).unwrap();
    assert!(rows(&mut t).is_empty());
    t.h.run("undo", json!({})).unwrap();
    set(&mut t, 0, "size", "60x120x170");
    assert_eq!(rows(&mut t).len(), 2, "the door as well");
    t.h.run("removefootprint", json!({"device": p})).unwrap();
    assert_eq!(says(&mut t), ["-G01 on the plate reaches through the shut door by 5 mm"]);
    t.h.run("deleteenclosure", json!({"location": "+CP1"})).unwrap();
    assert!(rows(&mut t).is_empty());
}

/// A device on a rail stands on the rail's front, and a trunking run is as deep as its size says.
#[test]
fn a_rail_lifts_its_device_and_a_run_has_its_depth() {
    let mut t = before_each_other();
    set(&mut t, 0, "size", "60x120x130");
    assert!(rows(&mut t).is_empty(), "2 mm apart on the plate");
    let rail = t.h.run("rail", json!({"location": "+CP1", "from": [100, 400], "length": 300, "profile": "ts35x7.5"})).unwrap();
    let (g, page) = (t.k[0].hex(), t.page.hex());
    t.h.run("removefootprint", json!({"device": g})).unwrap();
    t.h.run("placefootprint", json!({"device": g, "page": page, "face": "plate", "at": [200, 400], "rail": rail["item"]})).unwrap();
    assert_eq!(says(&mut t), ["-G01 on the plate and -P01 in the door meet by 5.5 mm with the door shut"]);
    t.h.run("removefootprint", json!({"device": g})).unwrap();
    t.h.run("trunking", json!({"location": "+CP1", "from": [50, 460], "length": 400, "size": "40x140"})).unwrap();
    assert_eq!(says(&mut t), ["Trunking 1 on the plate and -P01 in the door meet by 8 mm with the door shut"]);
}

#[test]
fn a_row_is_ignored_or_its_check_turned_off() {
    let mut t = before_each_other();
    set(&mut t, 0, "size", "60x120x140");
    let finding = rows(&mut t)[0]["finding"].clone();
    t.h.run("ignorecheck", json!({"finding": finding, "reason": "The picture shows it clears"})).unwrap();
    assert!(rows(&mut t).is_empty());
    set(&mut t, 0, "tag", "-G05");
    assert!(rows(&mut t).is_empty(), "known by its devices, not by their tags");
    t.h.run("ignorecheck", json!({"finding": finding, "back": true})).unwrap();
    assert_eq!(rows(&mut t).len(), 1);
    t.h.run("checkrule", json!({"check": "depth-clash", "on": "no"})).unwrap();
    assert!(rows(&mut t).is_empty());
}

#[test]
fn the_two_lengths_are_typed_cleared_and_refused_in_words() {
    let mut t = before_each_other();
    let e = *t.h.doc().enclosures().keys().next().unwrap();
    assert_eq!(t.h.doc().enclosures()[&e].room, Some(Mm(180.0)));
    for bad in [json!("deep"), json!(0), json!(-5)] {
        assert!(t.h.run("enclosure", json!({"location": "+CP1", "room": bad})).is_err(), "{bad}");
    }
    t.h.run("enclosure", json!({"location": "+CP1", "room": null})).unwrap();
    assert_eq!(t.h.doc().enclosures()[&e].room, None);
    let (d, hex) = (t.k[1], t.k[1].hex());
    let behind = |t: &mut Panel| t.h.doc().devices()[&d].datasheet.behind;
    set(&mut t, 1, "behind", "0");
    assert_eq!(behind(&mut t), Some(Mm(0.0)), "nothing behind is a value, not a blank");
    assert!(t.h.run("setprop", json!({"device": hex, "key": "behind", "value": "deep"})).is_err());
    set(&mut t, 1, "behind", "");
    assert_eq!(behind(&mut t), None);
}

fn show(t: &mut Panel, views: &[&str]) -> Vec<PanelPart> {
    let page = t.page;
    t.h.run("pageprops", json!({"page": page.hex(), "views": views})).unwrap();
    t.h.check();
    let doc = t.h.doc();
    parts_on_page(&doc, page, &DrawStyles::new(&doc, &ecad_model::palette::sheet::PAPER), &Views::default(), None)
}

fn texts(parts: &[PanelPart]) -> Vec<(String, Tone)> {
    let text = |p: &PanelPart| match &p.kind {
        EntityKind::Text(t) => Some((t.value.clone(), p.tone)),
        _ => None,
    };
    parts.iter().filter_map(text).collect()
}

/// What the captions of the depth views say, their lines put together.
pub(super) fn captions(parts: &[PanelPart]) -> String {
    let own: Vec<PanelPart> = parts.iter().filter(|p| matches!(p.of, PanelObject::Depth(..))).cloned().collect();
    texts(&own).into_iter().map(|(t, _)| t).collect::<Vec<_>>().join(" ")
}

/// The views stand in the fixed order, both are as deep and as high as the cabinet, and the door is at the side one looks from.
#[test]
fn a_depth_view_shows_the_plate_the_door_and_what_is_on_both() {
    let mut t = before_each_other();
    let parts = show(&mut t, &["depth-right", "door-outside", "plate", "depth-left"]);
    let (l, k) = (t.layout(), [t.k[0], t.k[1]]);
    assert_eq!(l.views().map(View::word).collect::<Vec<_>>(), ["depth-left", "plate", "depth-right", "door-outside"]);
    let at = |v: View, x: f64, y: f64| l.view_to_page(v, FacePt::new(x, y)).unwrap();
    assert!(at(LEFT, 210.0, 0.0).x < at(View::Face(Face::Plate), 0.0, 0.0).x && at(View::Face(Face::Plate), 500.0, 0.0).x < at(RIGHT, 0.0, 0.0).x);
    let doc = t.h.doc();
    let rep = |d| ecad_electrical::panel::footprint_of(&doc, d).unwrap().rep;
    let outline = |d, (a, b): (ecad_model::Pt, ecad_model::Pt)| {
        parts.iter().filter(|p| p.of == PanelObject::Footprint(rep(d))).any(|p| match &p.kind {
            EntityKind::LwPolyline(o) => {
                let near = |q: ecad_model::Pt| o.vertices.iter().any(|v| (v.p.x - q.x).abs() < 1e-6 && (v.p.y - q.y).abs() < 1e-6);
                near(a) && near(b)
            }
            _ => false,
        })
    };
    // The plate's front is 30 from the back and its foot 50 up; -G01 is 120 deep, -P01 stands 8 out of the door and 48 behind it.
    assert!(outline(k[0], (at(LEFT, 30.0, 390.0), at(LEFT, 150.0, 510.0))));
    assert!(outline(k[0], (at(RIGHT, 60.0, 390.0), at(RIGHT, 180.0, 510.0))));
    assert!(outline(k[1], (at(LEFT, 162.0, 422.0), at(LEFT, 210.0, 518.0))) && outline(k[1], (at(LEFT, 210.0, 422.0), at(LEFT, 218.0, 518.0))));
    assert!(captions(&parts).contains("Smallest gap 12: -G01 to -P01"), "{}", captions(&parts));
    assert!(parts.iter().filter(|p| matches!(p.of, PanelObject::Depth(..))).all(|p| p.tone != Tone::Missing), "all is known");
}

/// What meets is said on the page as Checks says it, and no view says that a door clears while something is blank.
#[test]
fn the_caption_says_what_meets_and_what_is_not_checked() {
    let mut t = before_each_other();
    set(&mut t, 0, "size", "60x120x140");
    let said = captions(&show(&mut t, &["depth-left"]));
    assert!(said.contains("-G01 and -P01 meet by 8") && !said.contains("gap"), "{said}");
    set(&mut t, 0, "size", "60x120");
    set(&mut t, 1, "behind", "");
    let parts = show(&mut t, &["depth-left"]);
    let said = captions(&parts);
    assert!(said.contains("Not checked: no depth for -G01") && said.contains("Not checked: no depth behind for -P01"), "{said}");
    assert!(!said.contains("gap") && !said.contains("meet"), "{said}");
    assert!(texts(&parts).iter().any(|(t, tone)| t == "depth?" && *tone == Tone::Missing), "{:?}", texts(&parts));
    let doc = t.h.doc();
    let g = ecad_electrical::panel::footprint_of(&doc, t.k[0]).unwrap().rep;
    assert!(parts.iter().any(|p| p.of == PanelObject::Footprint(g) && p.linetype == ecad_model::palette::line::DASHED), "drawn as a blank");
    t.h.run("enclosure", json!({"location": "+CP1", "room": null})).unwrap();
    set(&mut t, 0, "size", "60x120x120");
    set(&mut t, 1, "behind", "48");
    let parts = show(&mut t, &["depth-left"]);
    assert!(captions(&parts).ends_with("Not checked: no plate to door"), "{}", captions(&parts));
    assert!(texts(&parts).iter().all(|(t, _)| t != "depth?"), "the depths are typed");
}

/// A door device over the shoulder of a stepped one clears it; before its raised middle it does not. Two parts that meet are one row, and
/// with the shoulder blank the device is the box its size gives.
#[test]
fn a_stepped_device_is_judged_by_its_steps() {
    let mut t = before_each_other();
    // The door device is 48 deep and 96 high, 422 to 518 up the door; -G01 reaches from 390 to 510.
    set(&mut t, 0, "size", "60x120x140");
    assert_eq!(rows(&mut t).len(), 1, "as a box");
    set(&mut t, 0, "shape", "stepped");
    assert_eq!(rows(&mut t).len(), 1, "both of its lengths blank");
    set(&mut t, 0, "nose", "60");
    assert_eq!(rows(&mut t).len(), 1, "the shoulder blank");
    set(&mut t, 0, "shoulder", "100");
    assert_eq!(says(&mut t), ["-G01 on the plate and -P01 in the door meet by 8 mm with the door shut"], "its raised middle does");
    let p = t.k[1].hex();
    t.h.run("panelmove", json!({"device": p, "by": [0, 62]})).unwrap();
    assert!(rows(&mut t).is_empty(), "over the shoulder, 484 to 510, there is room");
    let said = captions(&show(&mut t, &["depth-left"]));
    assert!(said.contains("Smallest gap") && !said.contains("meet"), "{said}");
    set(&mut t, 0, "shoulder", "138");
    assert_eq!(says(&mut t), ["-G01 on the plate and -P01 in the door meet by 6 mm with the door shut"]);
    set(&mut t, 0, "shoulder", "");
    assert_eq!(says(&mut t), ["-G01 on the plate and -P01 in the door meet by 8 mm with the door shut"], "blank, it is a box");
    t.h.run("undo", json!({})).unwrap();
    t.h.run("panelmove", json!({"device": p, "by": [0, -62]})).unwrap();
    assert_eq!(says(&mut t).len(), 1, "both parts meet it, and that is one row");
    let doc = t.h.doc();
    let e = *doc.enclosures().keys().next().unwrap();
    let found = ecad_electrical::panel::depth::depth(&doc, e, &doc.enclosures()[&e]);
    assert_eq!((found.solids.len(), found.clashes.len()), (3, 1));
}

/// A stepped device is one outline there, with its tag on it.
#[test]
fn a_depth_view_shows_the_steps() {
    let mut t = before_each_other();
    for (key, value) in [("shape", "stepped"), ("nose", "60"), ("shoulder", "80")] {
        set(&mut t, 0, key, value);
    }
    let parts = show(&mut t, &["depth-left"]);
    let doc = t.h.doc();
    let rep = ecad_electrical::panel::footprint_of(&doc, t.k[0]).unwrap().rep;
    let mine: Vec<&PanelPart> = parts.iter().filter(|p| p.of == PanelObject::Footprint(rep)).collect();
    let corners: Vec<usize> = mine
        .iter()
        .filter_map(|p| match &p.kind {
            EntityKind::LwPolyline(o) => Some(o.vertices.len()),
            _ => None,
        })
        .collect();
    assert!(!corners.is_empty() && corners.iter().all(|n| *n == 8), "two shoulders: {corners:?}");
    assert!(texts(&parts).iter().any(|(t, _)| t == "-G01"));
}

/// The other devices of a full panel have no tag there: six views on a page are small.
#[test]
fn only_the_two_with_the_smallest_gap_are_named() {
    let mut t = before_each_other();
    let (other, page) = (t.k[2].hex(), t.page.hex());
    set(&mut t, 2, "tag", "-K09");
    set(&mut t, 2, "size", "45x90x60");
    t.h.run("placefootprint", json!({"device": other, "page": page, "face": "plate", "at": [400, 100]})).unwrap();
    let said: Vec<String> = texts(&show(&mut t, &["depth-left"])).into_iter().map(|(t, _)| t).collect();
    assert!(said.contains(&"-G01".to_string()) && said.contains(&"-P01".to_string()) && !said.contains(&"-K09".to_string()), "{said:?}");
}

/// A click in a depth view is on no side: nothing is put there, and a move that ends there moves nothing.
#[test]
fn nothing_is_placed_or_moved_in_a_depth_view() {
    let mut t = before_each_other();
    show(&mut t, &["depth-left", "plate", "door-outside"]);
    let before = t.h.doc();
    let p = t.layout().view_to_page(LEFT, FacePt::new(100.0, 450.0)).unwrap();
    let p = Vec2::new(p.x, p.y);
    let click_there = |t: &mut Panel| {
        t.h.s.cursor = p;
        let _ = t.h.s.input(Input::Point(p));
        t.h.check();
        assert_eq!(t.h.doc(), before);
    };
    for start in ["rail", "cutout"] {
        t.start(start);
        click_there(&mut t);
        t.h.s.input(Input::Cancel).unwrap();
    }
    t.start("panelmove");
    t.click(Face::Plate, 200.0, 400.0);
    t.click(Face::Plate, 200.0, 400.0);
    click_there(&mut t);
}

/// A 2100 high cabinet with its depth beside its three main views is still on A3 at 1:10, and a small one at 1:5.
#[test]
fn depth_leaves_a_cabinet_on_its_sheet() {
    for (size, plate, door, scale) in [("800x2100x400", "700x1900", "800x2100", "1:10"), ("600x600x210", "530x530", "600x600", "1:5")] {
        let mut t = panel();
        t.h.run("enclosure", json!({"location": "+CP1", "size": size, "plate": plate, "door": door, "room": 180})).unwrap();
        let page = t.page.hex();
        t.h.run("pageprops", json!({"page": page, "views": ["depth-left", "plate", "door-outside"], "scale": scale})).unwrap();
        assert!(t.layout().fits, "{size} at {scale}");
    }
}

/// A rail, a trunking run and a device on the plate, for what is behind the door of a cabinet with nothing in the door.
#[test]
fn a_run_is_a_box_too() {
    let enc = cabinet(600.0, 800.0, 210.0, Some(180.0));
    let run = Solid { of: Thing::Run(PanelItemId(9)), ..solid(1, Face::Plate, (250.0, 100.0), (400.0, 40.0), 80.0, 0.0) };
    assert_eq!(smallest_gap(&enc, &[run]), Some(Gap { mm: 100.0, a: 0, to: Other::Door }));
    let b = run.box_in(&Cabinet::new(&enc)).unwrap();
    assert_eq!((b.x(), b.y(), b.z()), ((100.0, 500.0), (130.0, 170.0), (30.0, 110.0)));
}
