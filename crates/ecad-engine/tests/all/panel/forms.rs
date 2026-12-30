//! The panel layout's click-based forms: a rail by two clicks and by a typed length, a footprint placed from
//! the list butting against its neighbour on the rail, a device at another location asking before it moves,
//! a rail moved with its device in one transaction, a dimension between anchors, a round cut-out typed on the
//! door, turning, removing and deleting by a pick. Every form refuses to start off a panel layout page, and Esc
//! writes nothing.

use crate::common::{H, id, place};

use ecad_canvas::Input;
use ecad_canvas::geom::Vec2;
use ecad_electrical::panel::layout::{FaceLayout, layout};
use ecad_electrical::panel::{footprint_of, to_place};
use ecad_engine::panel::draw::PanelObject;
use ecad_model::objects::panel::{Anchor, Axis, CutOutShape, Face, FacePt, ItemPoint, PanelItemKind};
use ecad_model::{DeviceId, Document, EnclosureId, PageId, PageKind, PanelItemId};
use serde_json::json;

const SEED: u64 = 0x25_0406;

pub(super) struct Panel {
    pub(super) h: H,
    pub(super) page: PageId,
    enclosure: EnclosureId,
    /// Rail devices of +CP1, 45 × 90, in tag order.
    pub(super) k: Vec<DeviceId>,
    /// A device of +CP2.
    other: DeviceId,
}

fn device(h: &mut H, at: (f64, f64), location: &str) -> DeviceId {
    let v = place(h, "coil", at);
    let d = v["device"].as_str().unwrap().to_string();
    h.run("setprop", json!({"device": d, "key": "location", "value": location})).unwrap();
    h.run("setprop", json!({"device": d, "key": "size", "value": "45x90x75"})).unwrap();
    h.run("setprop", json!({"device": d, "key": "mounting", "value": "rail"})).unwrap();
    id(&v, "device")
}

/// +CP1's panel layout page open, with three rail devices of +CP1 and one of +CP2; Snap off.
pub(super) fn panel() -> Panel {
    let mut h = H::new(SEED);
    h.s.viewport_px = (1280.0, 800.0);
    let k = vec![device(&mut h, (100.0, 100.0), "+CP1"), device(&mut h, (150.0, 100.0), "+CP1"), device(&mut h, (200.0, 100.0), "+CP1")];
    let other = device(&mut h, (250.0, 100.0), "+CP2");
    let v = h.run("newpage", json!({"location": "+CP1"})).unwrap();
    let page: PageId = id(&v, "page");
    h.activate(page);
    h.s.settings.snapmode = false;
    let enclosure = match h.doc().pages()[&page].kind {
        PageKind::PanelLayout { enclosure, .. } => enclosure,
        _ => panic!("not a panel page"),
    };
    Panel { h, page, enclosure, k, other }
}

impl Panel {
    pub(super) fn layout(&mut self) -> FaceLayout {
        let doc = self.h.doc();
        layout(&doc, self.page, &doc.enclosures()[&self.enclosure]).unwrap()
    }

    /// The page point of face point `(x, y)`.
    pub(super) fn at(&mut self, face: Face, x: f64, y: f64) -> Vec2 {
        let p = self.layout().to_page(face, FacePt::new(x, y)).unwrap();
        Vec2::new(p.x, p.y)
    }

    pub(super) fn click(&mut self, face: Face, x: f64, y: f64) {
        let at = self.at(face, x, y);
        self.h.s.cursor = at;
        self.h.s.input(Input::Point(at)).unwrap();
        self.h.check();
    }

    pub(super) fn typed(&mut self, text: &str) {
        if text.is_empty() {
            self.h.s.input(Input::Enter).unwrap();
        } else {
            self.h.s.cmdline(text).unwrap();
        }
        self.h.check();
    }

    pub(super) fn start(&mut self, cmd: &str) {
        self.h.s.start(cmd).unwrap();
        self.h.check();
    }

    pub(super) fn last_echo(&self) -> String {
        self.h.s.log.last().cloned().unwrap_or_default()
    }

    pub(super) fn log_len(&mut self) -> usize {
        self.h.p(|p| p.ledger.log().len())
    }

    pub(super) fn prompt(&self) -> String {
        self.h.s.current_prompt().map(|p| p.display()).unwrap_or_default()
    }

    pub(super) fn items(&mut self) -> Vec<(PanelItemId, PanelItemKind, Face)> {
        self.h.doc().panel_items().iter().map(|(id, it)| (*id, it.kind.clone(), it.face)).collect()
    }

    pub(super) fn rail_at_600(&mut self) -> PanelItemId {
        let v = self.h.run("rail", json!({"location": "+CP1", "from": [20, 600], "length": 500})).unwrap();
        id(&v, "item")
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn run_of(kind: &PanelItemKind) -> (FacePt, f64, Axis) {
    match kind {
        PanelItemKind::Rail { from, length, axis, .. } | PanelItemKind::Trunking { from, length, axis, .. } => (*from, length.0, *axis),
        other => panic!("not a run: {other:?}"),
    }
}

#[test]
fn a_rail_drawn_by_two_clicks_or_a_typed_length_is_one_transaction_each() {
    let mut t = panel();
    let before = t.log_len();
    t.start("rail");
    assert!(t.prompt().contains("Rail TS35 \u{d7} 7.5: first end"), "{}", t.prompt());
    t.click(Face::Plate, 520.0, 600.0);
    assert!(t.prompt().starts_with("Second end, or type a length"), "{}", t.prompt());
    t.click(Face::Plate, 20.0, 600.0);
    assert_eq!(t.log_len(), before + 1, "one transaction");
    let (from, length, axis) = run_of(&t.items()[0].1);
    let first = t.items()[0].0;
    assert!(close(from.x.0, 20.0) && close(from.y.0, 600.0) && close(length, 500.0) && axis == Axis::Horizontal, "{from:?} {length}");

    // A typed length goes the way the cursor points, along the nearer axis; the form repeats.
    t.click(Face::Plate, 100.0, 100.0);
    t.h.s.cursor = t.at(Face::Plate, 100.0, 140.0);
    t.typed("300");
    assert_eq!(t.log_len(), before + 2);
    let second = t.items().into_iter().find(|(id, ..)| *id != first).unwrap();
    let (from, length, axis) = run_of(&second.1);
    assert!(close(from.x.0, 100.0) && close(from.y.0, 100.0) && close(length, 300.0) && axis == Axis::Vertical, "{from:?} {length} {axis:?}");

    // Typed points are face millimetres; the profile is a keyword.
    t.typed("PRofile");
    t.typed("ts15");
    t.typed("10,10");
    t.typed("110,10");
    t.typed("");
    let it = t.items();
    let ts15 = it.iter().find(|(_, k, _)| matches!(k, PanelItemKind::Rail { profile: ecad_model::objects::panel::RailProfile::Ts15, .. }));
    assert_eq!(it.len(), 3);
    assert_eq!(run_of(&ts15.expect("a TS15 rail").1).0, FacePt::new(10.0, 10.0));
    assert!(t.h.s.running.is_none(), "Enter ends the form");
}

#[test]
fn a_point_off_every_view_is_refused_and_esc_writes_nothing() {
    let mut t = panel();
    let before = (t.log_len(), t.h.doc());
    t.start("trunking");
    let off = t.at(Face::Plate, -500.0, -500.0);
    t.h.s.cursor = off;
    t.h.s.input(Input::Point(off)).unwrap();
    assert_eq!(t.last_echo(), "That point is on none of the page's views.");
    t.click(Face::Plate, 10.0, 10.0);
    t.h.s.input(Input::Cancel).unwrap();
    assert_eq!((t.log_len(), t.h.doc()), before, "nothing written");
}

#[test]
fn every_panel_form_refuses_to_start_on_a_schematic_page() {
    let mut t = panel();
    let first = t.h.first_page();
    t.h.activate(first);
    for cmd in
        ["rail", "trunking", "cutout", "dimension", "panelmove", "panelrotate", "panelcopy", "panelarray", "removefootprint", "deletepanelitem"]
    {
        let e = t.h.s.start(cmd).unwrap_err().to_string();
        assert!(e.contains("Panel items go on a panel layout page."), "{cmd}: {e}");
    }
    let e = t.h.s.start("placefootprint").unwrap_err().to_string();
    assert!(e.contains("Panel footprints go on a panel layout page."), "{e}");
}

#[test]
fn placing_from_the_list_butts_rail_devices_and_asks_before_moving_another_location() {
    let mut t = panel();
    let rail = t.rail_at_600();
    t.start("placefootprint");
    let first = t.h.doc();
    let tag0 = ecad_electrical::devices::tags::tag_words(&first, t.k[0]);
    assert!(t.prompt().starts_with(&format!("Place {tag0} (45 \u{d7} 90 mm): click on a view.")), "{}", t.prompt());
    let before = t.log_len();
    t.click(Face::Plate, 100.0, 610.0);
    assert_eq!(t.log_len(), before + 1, "one transaction");
    let doc = t.h.doc();
    let f0 = footprint_of(&doc, t.k[0]).unwrap();
    assert_eq!(f0.place.rail, Some(rail), "on the rail");
    assert!(close(f0.place.at.y.0, 600.0) && close(f0.place.at.x.0, 100.0), "on its centre line: {:?}", f0.place.at);
    assert_eq!(to_place(&doc, t.enclosure).len(), 2, "the next row comes up");

    // Clicked over the first, the second butts against it on the side its centre is on.
    t.click(Face::Plate, 110.0, 600.0);
    let f1 = footprint_of(&t.h.doc(), t.k[1]).unwrap();
    assert!(close(f1.place.at.x.0, 145.0), "butted: {:?}", f1.place.at);

    // Next skips a row; Esc leaves the rest unplaced.
    t.typed("Next");
    t.h.s.input(Input::Cancel).unwrap();
    assert!(footprint_of(&t.h.doc(), t.k[2]).is_none());

    // By tag: the +CP2 device asks; Leave (Enter) keeps +CP2.
    let other_tag = ecad_electrical::devices::tags::tag_words(&t.h.doc(), t.other);
    t.start("placefootprint");
    t.typed("Tag");
    t.typed(&other_tag);
    t.click(Face::Plate, 300.0, 300.0);
    assert!(t.prompt().contains("Move it to +CP1? [Move/Leave] <Leave>"), "{}", t.prompt());
    let before = t.log_len();
    t.typed("");
    assert_eq!(t.log_len(), before + 1);
    let doc = t.h.doc();
    assert!(footprint_of(&doc, t.other).is_some());
    let loc = doc.devices()[&t.other].location.id().unwrap();
    assert_eq!(doc.project().location(loc).unwrap().tag.to_string(), "+CP2", "Leave keeps +CP2");

    // A device already on the panel is refused by tag.
    t.typed("Tag");
    t.h.s.cmdline(&tag0).unwrap();
    assert_eq!(t.last_echo(), format!("{tag0} is already on the panel (plate, rail 1); use Move."));
}

#[test]
fn moving_a_rail_carries_its_device_in_one_transaction_and_one_undo_puts_it_back() {
    let mut t = panel();
    let rail = t.rail_at_600();
    let page = t.page.hex();
    t.h.run("placefootprint", json!({"device": t.k[0].hex(), "page": page, "at": [100, 600]})).unwrap();
    let before = (t.log_len(), t.h.doc());
    t.start("panelmove");
    t.click(Face::Plate, 300.0, 600.0);
    t.click(Face::Plate, 300.0, 600.0);
    t.click(Face::Plate, 300.0, 500.0);
    assert_eq!(t.log_len(), before.0 + 1, "one transaction");
    let doc = t.h.doc();
    assert!(close(run_of(&doc.panel_items()[&rail].kind).0.y.0, 500.0));
    let f = footprint_of(&doc, t.k[0]).unwrap();
    assert!(close(f.place.at.y.0, 500.0) && f.place.rail == Some(rail), "the device went with it: {:?}", f.place);
    t.h.s.undo().unwrap();
    t.h.check();
    assert_eq!(t.h.doc(), before.1, "one undo puts all back");
}

#[test]
fn a_dimension_measures_between_anchors_and_a_round_cut_out_is_typed_on_the_door() {
    let mut t = panel();
    let page = t.page.hex();
    t.h.run("placefootprint", json!({"device": t.k[0].hex(), "page": page, "at": [100, 300], "location": "keep"})).unwrap();
    let rep = footprint_of(&t.h.doc(), t.k[0]).unwrap().rep;

    t.start("dimension");
    t.click(Face::Plate, 0.5, 0.5);
    t.click(Face::Plate, 100.0, 300.0);
    t.click(Face::Plate, 50.0, -20.0);
    let it = t.items();
    let PanelItemKind::Dimension { a, b, axis, offset } = &it[0].1 else { panic!("{:?}", it[0].1) };
    assert_eq!(*a, Anchor::Face { face: Face::Plate, point: ItemPoint::BottomLeft });
    assert_eq!(*b, Anchor::Footprint { rep, point: ItemPoint::Centre });
    assert_eq!(*axis, Axis::Horizontal);
    assert!(close(offset.0, -20.0), "{offset:?}");
    t.h.s.input(Input::Cancel).unwrap();

    t.start("cutout");
    t.typed("ROund");
    t.typed("22.5");
    t.typed("Door");
    t.typed("100,200");
    let it = t.items();
    let (_, kind, face) = it.iter().find(|(_, k, _)| matches!(k, PanelItemKind::CutOut { .. })).unwrap();
    assert_eq!(*face, Face::DoorOutside);
    let PanelItemKind::CutOut { at, shape, .. } = kind else { unreachable!() };
    assert_eq!((*at, *shape), (FacePt::new(100.0, 200.0), CutOutShape::Round { diameter: ecad_model::geometry::units::Mm(22.5) }));
}

#[test]
fn turning_removing_and_deleting_go_by_a_pick() {
    let mut t = panel();
    let rail = t.rail_at_600();
    let page = t.page.hex();
    t.h.run("placefootprint", json!({"device": t.k[0].hex(), "page": page, "at": [100, 300], "location": "keep"})).unwrap();

    t.start("panelrotate");
    t.click(Face::Plate, 100.0, 300.0);
    assert!(footprint_of(&t.h.doc(), t.k[0]).unwrap().place.turn.is_sideways());
    t.h.s.input(Input::Cancel).unwrap();

    t.start("deletepanelitem");
    let p = t.at(Face::Plate, 100.0, 300.0);
    t.h.s.cursor = p;
    t.h.s.input(Input::Point(p)).unwrap();
    assert_eq!(t.last_echo(), "That is a footprint; use Remove from panel.");
    t.click(Face::Plate, 400.0, 600.0);
    assert!(!t.h.doc().panel_items().contains_key(&rail));

    t.start("removefootprint");
    t.click(Face::Plate, 100.0, 300.0);
    let doc: Document = t.h.doc();
    assert!(footprint_of(&doc, t.k[0]).is_none(), "removed; the device stays");
    assert!(doc.devices().contains_key(&t.k[0]));
}

/// Placed by clicks on the rail, the second device closes up against the first whatever the gap clicked: a
/// little to the right, well to the right, or to the left.
#[test]
fn clicked_onto_a_rail_a_device_closes_up_against_its_neighbour() {
    for (x, want) in [(160.0, 145.0), (260.0, 145.0), (30.0, 55.0)] {
        let mut t = panel();
        let rail = t.rail_at_600();
        t.start("placefootprint");
        t.click(Face::Plate, 100.0, 600.0);
        t.click(Face::Plate, x, 600.0);
        let f1 = footprint_of(&t.h.doc(), t.k[1]).unwrap();
        assert_eq!(f1.place.rail, Some(rail));
        assert!(close(f1.place.at.x.0, want), "clicked at {x}: {:?}, want {want}", f1.place.at);
    }
}

/// Copying a rail leaves its devices with the first one; copying a device asks first, by the tag the new one is to have, and
/// makes a real device of the same type and part. Each copy is one step.
#[test]
fn a_copy_of_a_rail_is_a_rail_and_of_a_device_a_new_device_named_first() {
    let mut t = panel();
    let rail = t.rail_at_600();
    t.h.run("panelnote", json!({"item": rail.hex(), "note": "Motor starters"})).unwrap();
    t.h.run("rail", json!({"item": rail.hex(), "manufacturer_part_no": "RL-35"})).unwrap();
    let (k, page) = (t.k[0], t.page.hex());
    t.h.run("setprop", json!({"device": k.hex(), "key": "manufacturer_part_no", "value": "CT-9A"})).unwrap();
    t.h.run("placefootprint", json!({"device": k.hex(), "page": page, "at": [100, 600]})).unwrap();
    let before = t.log_len();

    t.start("panelcopy");
    t.click(Face::Plate, 400.0, 600.0);
    t.click(Face::Plate, 400.0, 600.0);
    t.click(Face::Plate, 400.0, 400.0);
    assert_eq!(t.log_len(), before + 1, "one step");
    let doc = t.h.doc();
    let copy = doc.panel_items().iter().find(|(id, _)| **id != rail).map(|(id, it)| (*id, it.clone())).unwrap();
    let first = &doc.panel_items()[&rail];
    assert!(close(run_of(&copy.1.kind).0.y.0, 400.0) && close(run_of(&copy.1.kind).1, 500.0));
    assert_eq!(copy.1.note, first.note, "its note with it");
    assert_eq!(ecad_electrical::panel::run_part(&copy.1.kind), ecad_electrical::panel::run_part(&first.kind), "and its part");
    assert_eq!(footprint_of(&doc, k).unwrap().place.rail, Some(rail), "the device stays on the first");

    // No: nothing is made, and another can be picked.
    let devices = doc.devices().len();
    let tag = ecad_electrical::devices::tags::tag_words(&doc, k);
    t.start("panelcopy");
    t.click(Face::Plate, 100.0, 600.0);
    let asked = t.prompt();
    assert!(asked.starts_with("Make -K") && asked.contains(&format!(", a copy of {tag}?")), "{asked}");
    t.typed("No");
    assert!(t.prompt().starts_with("Pick a rail"), "{}", t.prompt());
    t.click(Face::Plate, 100.0, 600.0);
    t.typed("");
    t.click(Face::Plate, 100.0, 600.0);
    t.click(Face::Plate, 200.0, 600.0);
    let doc = t.h.doc();
    assert_eq!(t.log_len(), before + 2, "the device and its place are one step");
    assert_eq!(doc.devices().len(), devices + 1);
    let new = *doc.devices().keys().find(|d| ecad_electrical::devices::tags::tag_words(&doc, **d) == asked[5..].split(',').next().unwrap()).unwrap();
    let (a, b) = (&doc.devices()[&k], &doc.devices()[&new]);
    assert_eq!((&a.device_type, &a.main, &a.accessories, &a.datasheet), (&b.device_type, &b.main, &b.accessories, &b.datasheet));
    let f = footprint_of(&doc, new).unwrap();
    assert_eq!((f.place.rail, f.place.at), (Some(rail), FacePt::new(200.0, 600.0)), "on the same rail");
    assert_eq!(doc.representations().values().filter(|r| r.subject == ecad_model::Subject::Device(new)).count(), 1, "on no schematic page");
}

/// An array is typed: how many each way, the first among them, and how far apart; it is one step, and nothing at all when
/// it cannot be.
#[test]
fn an_array_of_a_cut_out_is_typed_and_is_one_step() {
    let mut t = panel();
    let hole = json!({"location": "+CP1", "face": "door-outside", "at": [100, 200], "size": "22.5", "note": "Lamp"});
    let hole: PanelItemId = id(&t.h.run("cutout", hole).unwrap(), "item");
    let before = t.log_len();
    t.start("panelarray");
    t.click(Face::DoorOutside, 100.0, 200.0);
    t.typed("4");
    t.typed("2");
    t.typed("60");
    t.typed("-80");
    assert_eq!(t.log_len(), before + 1, "one step");
    let mut at: Vec<(f64, f64)> =
        t.items().iter().map(|(_, k, _)| if let PanelItemKind::CutOut { at, .. } = k { (at.x.0, at.y.0) } else { panic!("{k:?}") }).collect();
    at.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.total_cmp(&b.0)));
    let want: Vec<(f64, f64)> = [200.0, 120.0].iter().flat_map(|y| [100.0, 160.0, 220.0, 280.0].map(|x| (x, *y))).collect();
    assert_eq!(at, want);
    assert!(t.h.doc().panel_items().values().all(|it| it.note.as_ref().is_some_and(|n| n.as_str() == "Lamp")), "each with its note");

    for (rows, columns, spacing) in [(1, 1, [60, 60]), (0, 3, [60, 0]), (1, 101, [60, 0]), (1, 2, [0, 60])] {
        let p = json!({"item": hole.hex(), "rows": rows, "columns": columns, "spacing": spacing});
        t.h.run("panelarray", p).unwrap_err();
    }
    let k = t.k[0];
    let e = t.h.run("panelcopy", json!({"device": k.hex(), "by": [50, 0]})).unwrap_err().to_string();
    assert!(e.contains("is not on the panel"), "{e}");
    assert_eq!(t.log_len(), before + 1, "a refusal writes nothing");
}

/// What a drag asks each frame, on a panel with three devices and with a dozen: the work goes by what is moved, and the page is
/// not drawn again.
#[test]
fn a_frame_of_a_move_works_out_what_is_moved_whatever_else_is_on_the_page() {
    use ecad_electrical::dev::{Counted, counted};
    let mut t = panel();
    t.rail_at_600();
    let page = t.page.hex();
    let k = t.k.clone();
    for (n, d) in k.iter().enumerate() {
        t.h.run("placefootprint", json!({"device": d.hex(), "page": page, "at": [60 + 50 * n, 600]})).unwrap();
    }
    let frame = |t: &mut Panel, devices: &[DeviceId]| {
        let doc = t.h.doc();
        let things: Vec<_> = devices.iter().map(|d| PanelObject::Footprint(footprint_of(&doc, *d).unwrap().rep)).collect();
        let handles = t.h.p(|p| {
            let map = &p.pages[&p.active_page().unwrap()].map;
            things.iter().flat_map(|of| map.panel_handles(*of)).collect()
        });
        t.start("panelmove");
        t.h.s.input(Input::Pick(handles)).unwrap();
        t.click(Face::Plate, 60.0, 600.0);
        let drawn = t.h.s.state().unwrap().doc.clone();
        let at = t.at(Face::Plate, 90.0, 604.0);
        let before = counted(Counted::Footprint);
        t.h.s.move_cursor(at, 1.0, false);
        let shown = t.h.s.preview(at).len();
        let _ = t.h.s.current_prompt();
        let read = counted(Counted::Footprint) - before;
        assert!(std::sync::Arc::ptr_eq(&drawn, &t.h.s.state().unwrap().doc), "the page is as it was");
        assert_eq!(shown, devices.len() + 1, "what is moved, and its rail");
        t.h.s.cancel();
        read
    };
    let few = [frame(&mut t, &k[..1]), frame(&mut t, &k)];
    assert!(few[0] >= 1 && few[1] <= 3 * few[0], "{few:?}");
    for n in 0..9 {
        t.h.run("panelcopy", json!({"device": k[0].hex(), "by": [50 * n, -200]})).unwrap();
    }
    assert_eq!([frame(&mut t, &k[..1]), frame(&mut t, &k)], few, "nine more devices are no more work");
}

/// Several things as one command: each lands as it would alone, what a rail among them carries goes once, and what follows
/// another thing is left to follow it.
#[test]
fn several_things_move_as_far_in_one_transaction() {
    let mut t = panel();
    let rail = t.rail_at_600();
    let page = t.page.hex();
    for (n, d) in t.k.clone().into_iter().enumerate() {
        let y = if n == 2 { 300 } else { 600 };
        t.h.run("placefootprint", json!({"device": d.hex(), "page": page, "at": [100 + 60 * n, y]})).unwrap();
    }
    let k = t.k.clone();
    let places = |t: &mut Panel| k.iter().map(|d| footprint_of(&t.h.doc(), *d).unwrap().place).collect::<Vec<_>>();
    let was = places(&mut t);
    let before = t.log_len();
    // The rail, one of its devices, and one on no rail: both on the rail move once.
    let devices = [k[0].hex(), k[2].hex()];
    let r = t.h.run("panelmove", json!({"item": rail.hex(), "devices": devices, "by": [0, -50]})).unwrap();
    t.h.check();
    assert_eq!(t.log_len(), before + 1);
    let now = places(&mut t);
    for (n, (a, b)) in was.iter().zip(&now).enumerate() {
        assert!(close(b.at.y.0, a.at.y.0 - 50.0) && close(b.at.x.0, a.at.x.0) && a.rail == b.rail, "{n}: {a:?} {b:?}");
    }
    assert!(r["message"].as_str().unwrap().contains("rail 1"), "{r}");
    t.h.s.undo().unwrap();
    assert_eq!(places(&mut t), was);
    // One beside a rail that goes away does not land on it.
    let r = t.h.run("panelmove", json!({"item": rail.hex(), "devices": [k[2].hex()], "by": [0, 300]})).unwrap();
    assert_eq!(places(&mut t)[2].rail, None, "{r}");
    t.h.s.undo().unwrap();
    let nothing = t.h.run("panelmove", json!({"device": k[0].hex(), "devices": [k[1].hex()], "by": [0, 0]})).unwrap();
    assert_eq!(nothing["changed"], json!(false));
}
