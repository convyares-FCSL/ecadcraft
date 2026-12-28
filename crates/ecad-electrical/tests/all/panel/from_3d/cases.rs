//! The particular cases: things only one side has, things renamed, moved to another enclosure or deleted, and files that are refused.

use ecad_electrical::panel::from_3d::Group;
use ecad_model::naming::tag::TagState;
use ecad_model::objects::panel::Face;
use ecad_model::objects::panel::in_3d::{LinkTo3d, WhyLeftOut};
use ecad_model::{ListTag, Location, LocationId, PageKind};

use super::*;

const THEIRS: PanelItemId = PanelItemId(0x7d1f_0c52_b6a9);

/// What the plan leaves out.
fn left(p: &Plan) -> Vec<(String, WhyLeftOut)> {
    p.left_out.iter().map(|l| (l.name.to_string(), l.why)).collect()
}

fn unplaced() -> Document {
    let mut doc = project();
    doc.edit_parts(|p| {
        p.representations.retain(|_, r| r.form.footprint().is_none());
        p.panel_items.clear();
        let pages: Vec<_> = p.pages.iter().filter(|(_, g)| matches!(g.kind, PageKind::PanelLayout { .. })).map(|(id, _)| *id).collect();
        p.pages.retain(|id, _| !pages.contains(id));
        p.page_order.retain(|id| !pages.contains(id));
    });
    doc
}

#[test]
fn an_enclosure_with_no_layout_page_gets_one_in_the_same_step() {
    let mut ecad = Ecad::new(unplaced());
    let mut design = Design::import(ecad.doc());
    design.add_rail(THEIRS.0, [40.0, 600.0], 450.0);
    let place = json!({"face": "plate", "at": [102.5, 596.5], "turn": 0, "rail": exchange::item_text(THEIRS)});
    design.device(K01)["placement"] = place;
    design.resize(K01, [45.0, 90.0, 75.0]);
    let f = design.send();
    assert!(ecad.plan(&f).adds_page);
    let s = ecad.update(&f, &[]);
    assert_eq!(s.said.english(), "-K01 placed, a rail added");
    assert_eq!((ecad.at(K01), ecad.place(K01).unwrap().rail), (Some([102.5, 596.5]), Some(THEIRS)));
    let page = ecad_electrical::panel::page_of(ecad.doc(), ENC).expect("the enclosure's page");
    assert!(ecad.doc().pages()[&page].number.is_some());
    ecad.0.undo(Author::User).unwrap();
    assert_eq!(ecad_electrical::panel::page_of(ecad.doc(), ENC), None, "one step");
}

/// The layout was in the export, so only what 3D changed is taken; what 3D never held stays.
#[test]
fn a_layout_made_in_ecad_first_keeps_what_3d_never_held() {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    design.remove(K02);
    design.remove_run(DUCT);
    design.move_to(K03, 250.0, 600.0);
    let f = design.send();
    let p = ecad.plan(&f);
    let q: Vec<_> = asked(&p);
    assert_eq!(said(&q), ["-K02: on the panel, and on none of its faces in 3D"]);
    assert_eq!((q[0].group, q[0].preset), (Group::GoneFrom3d, Answer::Ecad));
    ecad.update(&f, &[]);
    assert_eq!((ecad.at(K02), ecad.at(K03)), (Some([107.5, 600.0]), Some([250.0, 600.0])));
    assert!(ecad.doc().panel_items().contains_key(&DUCT));
    design.import_again(ecad.doc());
    assert!(asked(&ecad.plan(&design.send())).is_empty(), "kept once, and not asked again");
}

#[test]
fn a_rail_drawn_in_both_programs_is_offered_as_a_replacement_and_its_devices_go_with_it() {
    let start = || {
        let ecad = Ecad::new(project());
        let mut design = Design::import(ecad.doc());
        design.remove_run(RAIL);
        design.add_rail(THEIRS.0, [42.0, 602.0], 455.0);
        for d in [K01, K02, K03] {
            design.device(d)["placement"]["rail"] = json!(exchange::item_text(THEIRS));
        }
        (ecad, design)
    };
    let (mut ecad, design) = start();
    ecad.item(RAIL, |i| i.note = Some("Starters".parse().unwrap()));
    let f = design.send();
    let p = ecad.plan(&f);
    assert_eq!(said(&asked(&p)), ["rail 1: 3D has one of its own at the same place, 455 mm; it takes this one's place"]);
    ecad.update(&f, &[]);
    let items = ecad.doc().panel_items();
    assert!(!items.contains_key(&RAIL));
    assert_eq!(items[&THEIRS].note.as_ref().map(|n| n.to_string()).as_deref(), Some("Starters"));
    for d in [K01, K02, K03] {
        assert_eq!(ecad.place(d).unwrap().rail, Some(THEIRS));
    }
    assert!(asked(&ecad.plan(&design.send())).is_empty());
    // Kept: ECAD's rail stays, the devices stay on it, and it is not asked again.
    let (mut ecad, design) = start();
    ecad.update(&design.send(), &[(Thing::Item(RAIL), What::Replacement, Answer::Ecad)]);
    assert!(!ecad.doc().panel_items().contains_key(&THEIRS));
    assert_eq!(ecad.place(K01).unwrap().rail, Some(RAIL));
    assert!(asked(&ecad.plan(&design.send())).is_empty());
}

#[test]
fn a_device_and_a_rail_gone_from_3d_are_asked_and_the_device_is_never_deleted() {
    let (mut ecad, mut design) = linked();
    design.remove(K03);
    design.remove_run(RAIL);
    let f = design.send();
    let p = ecad.plan(&f);
    let q = asked(&p);
    assert_eq!(said(&q), ["rail 1: on the panel, and on none of its faces in 3D", "-K03: on the panel, and on none of its faces in 3D"]);
    assert!(q.iter().all(|q| q.preset == Answer::In3d), "3D held them before");
    let mut kept = Ecad::new(ecad.doc().clone());
    let s = ecad.update(&f, &[]);
    assert_eq!(s.said.english(), "-K03 taken off the panel, a rail taken off the panel");
    assert_eq!((ecad.place(K03), ecad.place(K01).unwrap().rail), (None, None));
    assert!(ecad.doc().devices().contains_key(&K03));
    // Kept on the panel, both are ECAD's alone and are not asked about again.
    kept.update(&f, &[(Thing::Device(K03), What::Removal, Answer::Ecad), (Thing::Item(RAIL), What::Removal, Answer::Ecad)]);
    assert!(kept.place(K03).unwrap().in_3d.is_none() && kept.doc().panel_items()[&RAIL].in_3d.is_none());
    design.import_again(kept.doc());
    assert!(asked(&kept.plan(&design.send())).is_empty());
}

#[test]
fn a_device_and_a_run_taken_off_in_ecad_and_still_in_3d_come_back_and_are_named() {
    let (mut ecad, design) = linked();
    ecad.take_off(K03);
    let item = ecad.doc().panel_items()[&DUCT].clone();
    ecad.commit(vec![Op::DeletePanelItem { id: DUCT, item }]);
    let f = design.send();
    assert_eq!(
        ecad.plan(&f).changes.iter().map(|l| l.said.english()).collect::<Vec<_>>(),
        ["a trunking run: added, the plate, x 40, y 660 mm", "-K03: added, rail 1, x 152.5, y 600 mm",]
    );
    let s = ecad.update(&f, &[]);
    assert_eq!(s.said.english(), "-K03 placed, a trunking run added");
    assert_eq!(ecad.at(K03), Some([152.5, 600.0]));
    assert!(ecad.doc().panel_items().contains_key(&DUCT));
}

#[test]
fn a_device_added_in_ecad_since_the_export_is_untouched() {
    let (mut ecad, design) = linked();
    let new = DeviceId(0x59);
    let device = ecad.doc().devices()[&K01].clone().with_tag(Some("-K09"), TagState::Fixed);
    ecad.commit(vec![Op::CreateDevice { id: new, device }]);
    let rep = footprint_of(ecad.doc(), K01).unwrap().rep;
    let place = PanelPlacement { at: FacePt::new(400.0, 600.0), rail: Some(RAIL), ..Default::default() };
    let rep = Representation {
        form: Form::Footprint(place.clone()),
        subject: ecad_model::Subject::Device(new),
        ..ecad.doc().representations()[&rep].clone()
    };
    ecad.commit(vec![Op::LinkRepresentation { id: ecad_model::RepresentationId(0x69), rep }]);
    let p = ecad.plan(&design.send());
    assert!(asked(&p).is_empty() && p.left_out.is_empty());
    ecad.update(&design.send(), &[]);
    assert_eq!(ecad.place(new), Some(place));
}

#[test]
fn a_device_deleted_in_ecad_is_not_placed_and_is_named() {
    let (mut ecad, design) = linked();
    ecad.take_off(K03);
    let device = ecad.doc().devices()[&K03].clone();
    ecad.commit(vec![Op::DeleteDevice { id: K03, device }]);
    let f = design.send();
    assert_eq!(left(&ecad.plan(&f)), [("-K03".to_string(), WhyLeftOut::NotInProject)]);
    let s = ecad.update(&f, &[]);
    assert_eq!(s.said.english(), "1 in 3D not placed");
    assert!(!ecad.doc().devices().contains_key(&K03));
    assert_eq!(ecad.enclosure().in_3d.as_ref().unwrap().left_out.len(), 1, "for the checks");
}

#[test]
fn a_device_retagged_in_ecad_is_matched_by_its_id_and_keeps_its_tag() {
    let (mut ecad, mut design) = linked();
    ecad.device(K03, |d| *d = d.clone().with_tag(Some("-K77"), TagState::Fixed));
    design.move_to(K03, 250.0, 600.0);
    let s = ecad.update(&design.send(), &[]);
    assert_eq!((s.said.english().as_str(), ecad.at(K03)), ("-K77 moved", Some([250.0, 600.0])));
}

#[test]
fn a_location_renamed_in_ecad_stays_and_is_said_once() {
    let mut doc = project();
    let design = Design::import(&doc);
    doc.edit_parts(|p| p.project.locations[0].tag = ListTag::new("+CP9").unwrap());
    let ecad = Ecad::new(doc);
    let notes: Vec<_> = ecad.plan(&design.send()).notes.iter().map(|l| l.said.english()).collect();
    assert_eq!(notes, ["Location renamed in ECAD since the export, +CP1 \u{2192} +CP9"]);
}

#[test]
fn a_device_in_another_enclosure_now_is_not_placed_and_is_named() {
    let (mut ecad, design) = linked();
    ecad.take_off(K03);
    let mut doc = ecad.doc().clone();
    let field = LocationId(0x99);
    doc.edit_parts(|p| {
        p.project.locations.push(Location::new(field, ListTag::new("+F1").unwrap()));
        p.devices.get_mut(&K03).unwrap().location = ecad_model::document::book::Place::Manual(field);
    });
    let mut ecad = Ecad::new(doc);
    let f = design.send();
    assert_eq!(left(&ecad.plan(&f)), [("-K03".to_string(), WhyLeftOut::OtherEnclosure)]);
    ecad.update(&f, &[]);
    assert_eq!(ecad.place(K03), None);
}

/// Only the door can be missing: a cabinet has every wall.
#[test]
fn what_stands_on_a_door_the_panel_lacks_is_named_and_not_placed() {
    let mut doc = project();
    doc.edit_parts(|p| {
        p.representations.retain(|_, r| r.subject != ecad_model::Subject::Device(S01));
        p.enclosures.get_mut(&ENC).unwrap().door = None;
    });
    let mut ecad = Ecad::new(doc);
    let mut design = Design::import(ecad.doc());
    ecad.update(&design.send(), &[]);
    for (d, face) in [(K01, "door-inside"), (K02, "door-outside"), (K03, "left-inside")] {
        let p = &mut design.device(d)["placement"];
        (p["face"], p["rail"]) = (json!(face), Value::Null);
    }
    design.run(DUCT)["face"] = json!("door-inside");
    let p = ecad.plan(&design.send());
    let off = |n: &str| (n.to_string(), WhyLeftOut::OffFace);
    let mut names = left(&p);
    names.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(names, [off("-K01"), off("-K02"), off("trunking 1")]);
    assert_eq!(asked(&p).len(), 3, "each is on the panel in ECAD, and asked about");
}

#[test]
fn devices_with_one_view_name_the_same_asset_until_one_is_replaced() {
    let (mut ecad, mut design) = linked();
    let picture = |e: &Ecad, d| e.place(d).unwrap().in_3d.unwrap().shape.unwrap().picture.view;
    assert_eq!(picture(&ecad, K01), picture(&ecad, K02));
    design.device(K02)["lines"] = json!([{"line": [0, 2000, 4500, 2000]}]);
    let s = ecad.update(&design.send(), &[]);
    assert_eq!(s.said.english(), "-K02: new picture");
    assert_ne!(picture(&ecad, K01), picture(&ecad, K02));
    assert_eq!(picture(&ecad, K01), picture(&ecad, K03));
    assert!(s.views.contains_key(&picture(&ecad, K02)), "its bytes come with the step");
}

#[test]
fn a_rail_moved_in_3d_takes_along_what_3d_does_not_have_on_it() {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    design.remove(K03);
    for d in [K01, K02] {
        let x = design.device(d)["placement"]["at"][0].as_f64().unwrap();
        design.move_to(d, x, 500.0);
    }
    design.run(RAIL)["from"] = json!([40.0, 500.0]);
    ecad.update(&design.send(), &[]);
    assert_eq!((ecad.at(K01), ecad.at(K03)), (Some([62.5, 500.0]), Some([152.5, 500.0])));
}

#[test]
fn an_unknown_profile_is_left_out_and_an_unknown_trunking_type_is_not() {
    let (mut ecad, mut design) = linked();
    design.add_rail(THEIRS.0, [40.0, 300.0], 450.0);
    design.run(THEIRS)["profile"] = Value::Null;
    design.run(DUCT)["type"] = Value::Null;
    let f = design.send();
    let p = ecad.plan(&f);
    assert_eq!(left(&p), [("rail, 450 mm".to_string(), WhyLeftOut::UnknownProfile)]);
    assert!(asked(&p).is_empty());
    ecad.update(&f, &[]);
    assert!(!ecad.doc().panel_items().contains_key(&THEIRS));
}

#[test]
fn a_device_too_heavy_to_draw_is_placed_and_named() {
    let (mut ecad, mut design) = linked();
    design.device(K03)["drawn"] = json!("too_heavy");
    design.move_to(K03, 250.0, 600.0);
    let s = ecad.update(&design.send(), &[]);
    assert_eq!((s.said.english().as_str(), ecad.at(K03)), ("-K03 moved", Some([250.0, 600.0])));
    assert_eq!(ecad.enclosure().in_3d.as_ref().unwrap().left_out[0].why, WhyLeftOut::TooHeavy);
}

/// A comb busbar lies where its devices are, so nothing is taken back of one, moved or gone in 3D.
#[test]
fn a_comb_busbar_is_not_taken_back() {
    use ecad_model::objects::panel::{BusbarEdge, BusbarEnds};
    let bar = DeviceId(0x58);
    let mut doc = project();
    doc.edit_parts(|p| {
        p.devices.insert(bar, p.devices[&K01].clone().with_tag(Some("-WB1"), TagState::Fixed));
        let kind = PanelItemKind::Busbar { device: bar, rail: RAIL, ends: BusbarEnds::Between { from: K01, to: K01 }, edge: BusbarEdge::Bottom };
        p.panel_items.insert(PanelItemId(0x72), PanelItem { enclosure: ENC, face: Face::Plate, kind, note: None, plate: None, in_3d: None });
    });
    let mut ecad = Ecad::new(doc);
    let mut design = Design::import(ecad.doc());
    let item = ecad.doc().panel_items()[&PanelItemId(0x72)].clone();
    for moved in [true, false] {
        if moved {
            design.move_to(bar, 300.0, 300.0)
        } else {
            design.remove(bar)
        }
        let f = design.send();
        let p = ecad.plan(&f);
        assert!(left(&p).is_empty() && p.changes.iter().all(|c| c.of != Thing::Device(bar)));
        ecad.update(&f, &[]);
        assert_eq!((ecad.place(bar), &ecad.doc().panel_items()[&PanelItemId(0x72)]), (None, &item));
    }
}

/// Both are in the 3D design, so ECAD's footprint stays as it is and nothing is asked.
#[test]
fn a_device_used_twice_or_behind_the_door_keeps_its_footprint() {
    let (mut ecad, mut design) = linked();
    design.remove(K02);
    design.remove(K03);
    design.leave_out("Contactor 2", "used_twice", Some(K02));
    design.leave_out("Contactor 3", "behind_door", Some(K03));
    design.leave_out("Earth bar", "no_device", None);
    let before = (ecad.place(K02), ecad.place(K03));
    let f = design.send();
    let p = ecad.plan(&f);
    let names = |n: &str, w| (n.to_string(), w);
    assert_eq!(
        left(&p),
        [names("Contactor 2", WhyLeftOut::UsedTwice), names("Contactor 3", WhyLeftOut::BehindDoor), names("Earth bar", WhyLeftOut::NoDevice)]
    );
    assert!(asked(&p).is_empty());
    ecad.update(&f, &[]);
    assert_eq!((ecad.place(K02), ecad.place(K03)), before);
}

#[test]
fn a_part_on_the_door_goes_to_the_door() {
    let (mut ecad, mut design) = linked();
    let p = &mut design.device(K03)["placement"];
    *p = json!({"face": "door-outside", "at": [100.0, 400.0], "turn": 90, "rail": null});
    let f = design.send();
    assert_eq!(
        ecad.plan(&f).changes[0].said.english(),
        "-K03: moved from rail 1, x 152.5, y 600 mm to the door (outside), x 100, y 400 mm, turned 90\u{b0}"
    );
    ecad.update(&f, &[]);
    let p = ecad.place(K03).unwrap();
    assert_eq!((p.face, p.rail), (Face::DoorOutside, None));
}

#[test]
fn a_detached_panel_is_refused() {
    let (ecad, design) = linked();
    let mut doc = ecad.doc().clone();
    doc.edit_parts(|p| p.enclosures.get_mut(&ENC).unwrap().in_3d.as_mut().unwrap().link = LinkTo3d::Detached);
    let e = plan(&doc, PROJECT, ENC, &design.send()).unwrap_err();
    assert_eq!(e.to_string(), "The panel of +CP1 is detached from 3D. Choose Follow 3D again to update it.");
}

#[test]
fn a_file_of_another_project_or_enclosure_is_refused() {
    let (ecad, design) = linked();
    let f = design.send();
    assert!(plan(ecad.doc(), ProjectId(0x02), ENC, &f).is_err());
    let mut doc = ecad.doc().clone();
    let other = EnclosureId(0x21);
    doc.edit_parts(|p| {
        let e = p.enclosures[&ENC].clone();
        p.enclosures.insert(other, Enclosure { in_3d: None, ..e });
    });
    assert!(plan(&doc, PROJECT, other, &f).is_err());
}

#[test]
fn an_answer_to_what_is_not_asked_is_refused() {
    let (ecad, design) = linked();
    let answers = Answers::from([(QuestionId { of: Thing::Device(K01), what: What::Size }, Answer::In3d)]);
    let e = step(ecad.doc(), &mut IdAllocator::seeded(9), PROJECT, ENC, &design.send(), &answers, None).unwrap_err();
    assert_eq!(e.to_string(), "An answer is to a question this update does not ask. Look at the update again.");
}

/// The busbar laid across -K01 and -K02.
const BAR: DeviceId = DeviceId(0x94);

/// A dimension from the rail and to -K03, a busbar on the rail, and a detail page of it.
fn with_what_refers_to_the_rail() -> (Document, [PanelItemId; 2], ecad_model::PageId) {
    use ecad_model::objects::panel::{Anchor, Axis, Crop, ItemPoint, PanelView};
    let (dimension, busbar, detail) = (PanelItemId(0x91), PanelItemId(0x92), ecad_model::PageId(0x93));
    let mut doc = project();
    let to = footprint_of(&doc, K03).unwrap().rep;
    let page = ecad_electrical::panel::page_of(&doc, ENC).unwrap();
    doc.edit_parts(|p| {
        let item = |kind| PanelItem { enclosure: ENC, face: Face::Plate, kind, note: None, plate: None, in_3d: None };
        let (a, b) = (Anchor::Item { item: RAIL, point: ItemPoint::Start }, Anchor::Footprint { rep: to, point: ItemPoint::Centre });
        p.panel_items
            .insert(dimension, item(PanelItemKind::Dimension { a, b, axis: Axis::Horizontal, offset: ecad_model::geometry::units::Mm(30.0) }));
        let bar = ecad_model::Device { device_type: ecad_model::DeviceType::Busbar(Default::default()), ..Default::default() };
        p.devices.insert(BAR, bar);
        p.panel_items.insert(busbar, {
            use ecad_model::objects::panel::{BusbarEdge, BusbarEnds};
            item(PanelItemKind::Busbar { device: BAR, rail: RAIL, ends: BusbarEnds::Between { from: K01, to: K02 }, edge: BusbarEdge::Top })
        });
        let mut g = p.pages[&page].clone();
        if let PageKind::PanelLayout { view, .. } = &mut g.kind {
            *view = PanelView::part(Face::Plate, Crop::Rail(RAIL));
        }
        p.pages.insert(detail, g);
        p.page_order.push(detail);
    });
    (doc, [dimension, busbar], detail)
}

#[test]
fn a_replaced_rail_takes_along_its_busbar_its_dimension_and_its_detail_page() {
    use ecad_model::objects::panel::{Anchor, Crop};
    let (doc, [dimension, busbar], detail) = with_what_refers_to_the_rail();
    let mut ecad = Ecad::new(doc);
    let mut design = Design::import(ecad.doc());
    design.remove_run(RAIL);
    design.add_rail(THEIRS.0, [40.0, 600.0], 450.0);
    ecad.update(&design.send(), &[]);
    let kind = |i| &ecad.doc().panel_items()[&i].kind;
    assert!(matches!(kind(dimension), PanelItemKind::Dimension { a: Anchor::Item { item: THEIRS, .. }, .. }));
    assert!(matches!(kind(busbar), PanelItemKind::Busbar { rail: THEIRS, .. }));
    assert!(matches!(ecad.doc().pages()[&detail].kind, PageKind::PanelLayout { view, .. } if view.crop() == Some(Crop::Rail(THEIRS))));
}

/// Its busbar goes with it, as when the rail is deleted by hand; one undo brings all of it back.
#[test]
fn a_rail_and_a_device_taken_off_leave_what_referred_to_them_as_a_deletion_by_hand_does() {
    let (doc, [dimension, busbar], detail) = with_what_refers_to_the_rail();
    let mut ecad = Ecad::new(doc);
    let mut design = Design::import(ecad.doc());
    ecad.update(&design.send(), &[]);
    design.remove(K03);
    design.remove_run(RAIL);
    let before = ecad.doc().clone();
    ecad.update(&design.send(), &[]);
    assert!(!ecad.doc().panel_items().contains_key(&busbar));
    assert!(ecad.doc().panel_items().contains_key(&dimension) && ecad.doc().pages().contains_key(&detail));
    ecad.0.undo(Author::User).unwrap();
    assert_eq!((ecad.doc().panel_items(), ecad.doc().representations()), (before.panel_items(), before.representations()));
}

#[test]
fn a_device_given_another_location_in_the_enclosure_keeps_it_and_is_noted() {
    let (mut ecad, design) = linked();
    let door = LocationId(0x11);
    ecad.device(K03, |d| d.location = ecad_model::document::book::Place::Manual(door));
    let f = design.send();
    let notes: Vec<_> = ecad.plan(&f).notes.iter().map(|l| l.said.english()).collect();
    assert_eq!(notes, ["-K03: location +CP1 \u{2192} +CP1+DOOR"]);
    ecad.update(&f, &[]);
    assert_eq!(ecad.doc().devices()[&K03].location, ecad_model::document::book::Place::Manual(door));
}

#[test]
fn a_door_taken_off_in_ecad_stays_off() {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    design.remove(S01);
    design.0["enclosure"]["door"] = json!({"size": [598.0, 798.0], "view": ""});
    ecad.update(&design.send(), &[(Thing::Device(S01), What::Removal, Answer::In3d)]);
    let before = ecad.enclosure().clone();
    assert!(before.door.is_some());
    ecad.commit(vec![Op::ModifyEnclosure { id: ENC, after: Enclosure { door: None, ..before.clone() }, before }]);
    design.move_to(K03, 250.0, 600.0);
    ecad.update(&design.send(), &[]);
    assert_eq!((ecad.enclosure().door, ecad.at(K03)), (None, Some([250.0, 600.0])));
}

/// A picture that comes with a change of its thing is in that line; one with a question comes in whatever is answered.
#[test]
fn what_is_drawn_otherwise_and_named_by_no_change_is_a_picture() {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    let pictures = |p: &Plan| p.pictures.iter().map(|l| l.said.english()).collect::<Vec<_>>();
    let first = design.send();
    assert_eq!(
        pictures(&ecad.plan(&first)),
        ["the plate: new picture", "the door: new picture", "-K01: new picture", "-K02: new picture", "-K03: new picture"]
    );
    ecad.update(&first, &[]);
    assert!(ecad.plan(&first).pictures.is_empty());
    design.import_again(ecad.doc());

    design.move_to(K01, 250.0, 596.5);
    design.resize(K02, [45.0, 98.0, 75.0]);
    for d in [K01, K02] {
        design.device(d)["lines"] = json!([{"line": [0, 2000, 4500, 2000]}]);
    }
    let sent = design.send();
    let p = ecad.plan(&sent);
    assert_eq!((p.changes.len(), p.questions.len(), pictures(&p)), (1, 1, vec!["-K02: new picture".to_string()]));
    let s = ecad.update(&sent, &[(Thing::Device(K02), What::Size, Answer::Ecad)]);
    assert_eq!(s.said.english(), "-K01 moved, -K02: new picture");

    // Taken off the page and put back by hand, it has no picture until the same drawing is taken again.
    let bare = footprint_of(ecad.doc(), K01).unwrap();
    let before = ecad.doc().representations()[&bare.rep].clone();
    let place = PanelPlacement { in_3d: None, ..bare.place };
    ecad.commit(vec![Op::ModifyRepresentation { id: bare.rep, after: Representation { form: Form::Footprint(place), ..before.clone() }, before }]);
    let p = ecad.plan(&sent);
    assert!(p.again && !p.is_nothing_new());
    assert_eq!(pictures(&p), ["-K01: new picture"]);
}
