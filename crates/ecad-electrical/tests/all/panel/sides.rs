//! The sides of an enclosure: where a page puts the views ticked for it, and the check that names a side with something on it that no
//! page shows.

use ecad_electrical::checks::{Check, Fix, Kind};
use ecad_electrical::panel::checks::PanelFix;
use ecad_electrical::panel::{self, layout};
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{CutOutShape, Face, FacePt, PanelItemKind, PanelPlacement, PanelView, QuarterTurn, Scale, Shows, View, ViewSet};
use ecad_model::{Document, EnclosureId, Form, PageKind, PanelItem, PanelItemId, Word};

use super::exchange::project as small;

fn enclosure(doc: &Document) -> EnclosureId {
    *doc.enclosures().keys().next().unwrap()
}

/// The one layout page of `doc` shows whole `faces` at 1:10.
fn showing(doc: &mut Document, faces: &[Face]) {
    let views: ViewSet = faces.iter().map(|f| View::Face(*f)).collect();
    doc.edit_parts(|p| {
        for page in p.pages.values_mut() {
            if let PageKind::PanelLayout { scale, view, .. } = &mut page.kind {
                *scale = Scale::S10;
                *view = PanelView { shows: Shows::Whole { views, overview: true }, ..*view };
            }
        }
    });
}

/// Moves every footprint of `doc` that is on the door to `face`.
fn from_door_to(doc: &mut Document, face: Face) {
    doc.edit_parts(|p| {
        for rep in p.representations.values_mut() {
            if let Form::Footprint(place) = &rep.form
                && place.face == Face::DoorOutside
            {
                rep.form = Form::Footprint(PanelPlacement { face, turn: QuarterTurn::R0, ..place.clone() });
            }
        }
    });
}

fn hole_on(doc: &mut Document, id: u128, face: Face) {
    let e = enclosure(doc);
    let kind = PanelItemKind::CutOut { at: FacePt::new(100.0, 100.0), shape: CutOutShape::Round { diameter: Mm(22.5) } };
    doc.edit_parts(|p| {
        p.panel_items.insert(PanelItemId(id), PanelItem { enclosure: e, face, kind, note: None, plate: None, in_3d: None });
    });
}

fn unseen(doc: &Document) -> Vec<Check> {
    panel::checks::checks(doc).into_iter().filter(|c| c.kind == Kind::FaceNotShown).collect()
}

#[test]
fn views_stand_in_one_order_whatever_order_they_were_ticked_in() {
    let mut doc = small();
    let e = enclosure(&doc);
    let page = panel::page_of(&doc, e).unwrap();
    showing(
        &mut doc,
        &[Face::RightOutside, Face::DoorOutside, Face::RightInside, Face::Plate, Face::LeftInside, Face::BottomOutside, Face::TopOutside],
    );
    let enc = doc.enclosures()[&e].clone();
    let l = layout::layout(&doc, page, &enc).unwrap();
    let middle = |f: Face| {
        let s = enc.face(f).unwrap();
        l.to_page(f, FacePt::new(s.width.0 / 2.0, s.height.0 / 2.0)).unwrap()
    };
    let row = [Face::LeftInside, Face::Plate, Face::RightInside, Face::DoorOutside, Face::RightOutside].map(middle);
    assert!(row.windows(2).all(|w| w[0].x < w[1].x), "left to right: {row:?}");
    assert!(row.iter().all(|p| (p.y - row[0].y).abs() < 1e-9), "their middles on one level: {row:?}");
    let (top, door, bottom) = (middle(Face::TopOutside), middle(Face::DoorOutside), middle(Face::BottomOutside));
    assert!(top.y > door.y && door.y > bottom.y, "the top above the door, the bottom below it");
    assert!((top.x - door.x).abs() < 1e-9 && (bottom.x - door.x).abs() < 1e-9);
    // Every point of a view reads back as that view.
    for f in l.faces() {
        let at = l.to_page(f, FacePt::new(30.0, 40.0)).unwrap();
        let (face, p) = l.from_page(&enc, at).unwrap();
        assert_eq!(face, f);
        assert!((p.x.0 - 30.0).abs() < 1e-6 && (p.y.0 - 40.0).abs() < 1e-6, "{f:?}: {p:?}");
    }
}

/// No two views meet, whichever are ticked, and what a page has room for is inside its drawing area.
#[test]
fn views_never_meet() {
    let mut doc = small();
    let e = enclosure(&doc);
    let page = panel::page_of(&doc, e).unwrap();
    showing(&mut doc, Face::ALL);
    let enc = doc.enclosures()[&e].clone();
    let l = layout::layout(&doc, page, &enc).unwrap();
    let boxes: Vec<_> = l.faces().map(|f| (f, l.shown_box(&enc, f).unwrap())).collect();
    assert_eq!(boxes.len(), Face::ALL.len());
    for (n, (f, a)) in boxes.iter().enumerate() {
        for (g, b) in &boxes[n + 1..] {
            let apart = a.1.x <= b.0.x || b.1.x <= a.0.x || a.1.y <= b.0.y || b.1.y <= a.0.y;
            assert!(apart, "{f:?} meets {g:?}");
        }
    }
}

#[test]
fn a_side_with_something_on_it_that_no_page_shows_has_one_row() {
    let mut doc = small();
    showing(&mut doc, &[Face::Plate, Face::DoorOutside]);
    assert!(unseen(&doc).is_empty(), "{:?}", unseen(&doc));
    from_door_to(&mut doc, Face::RightOutside);
    let rows = unseen(&doc);
    assert_eq!(rows.iter().map(Check::which).collect::<Vec<_>>(), ["+CP1: 1 device on the right side (outside) is on no page"]);
    let page = panel::page_of(&doc, enclosure(&doc)).unwrap();
    assert_eq!(rows[0].fix, Some(Fix::Panel(PanelFix::ShowFace(page, Face::RightOutside))));
    let (cmd, params) = PanelFix::ShowFace(page, Face::RightOutside).command(0).unwrap();
    assert_eq!((cmd, params["show"][0].as_str()), ("pageprops", Some("right-outside")));
    // The inside of the same wall does not show what stands outside.
    showing(&mut doc, &[Face::Plate, Face::DoorOutside, Face::RightInside]);
    assert_eq!(unseen(&doc).len(), 1);
    showing(&mut doc, &[Face::Plate, Face::DoorOutside, Face::RightOutside]);
    assert!(unseen(&doc).is_empty());
}

/// One hole is seen from both sides of a wall, so either view shows it.
#[test]
fn a_hole_is_shown_by_either_side_of_its_wall() {
    let mut doc = small();
    hole_on(&mut doc, 0x90, Face::BottomOutside);
    showing(&mut doc, &[Face::Plate, Face::DoorOutside]);
    assert_eq!(unseen(&doc).iter().map(Check::which).collect::<Vec<_>>(), ["+CP1: 1 item on the bottom (outside) is on no page"]);
    showing(&mut doc, &[Face::Plate, Face::DoorOutside, Face::BottomInside]);
    assert!(unseen(&doc).is_empty(), "{:?}", unseen(&doc));
}

/// A row is known by its side: one more device there is the same finding, and the row of another side is another.
#[test]
fn each_side_is_a_finding_of_its_own() {
    let mut doc = small();
    showing(&mut doc, &[Face::Plate, Face::DoorOutside]);
    hole_on(&mut doc, 0x90, Face::BottomOutside);
    let one = unseen(&doc);
    hole_on(&mut doc, 0x91, Face::BottomOutside);
    hole_on(&mut doc, 0x92, Face::TopOutside);
    let more = unseen(&doc);
    assert_eq!((one.len(), more.len()), (1, 2));
    assert_eq!(more.iter().filter(|c| c.finding() == one[0].finding()).count(), 1);
}

/// `wall` is a mounting of its own: `elsewhere` stays what is not on this enclosure.
#[test]
fn a_device_in_a_wall_has_the_mounting_wall() {
    use ecad_model::objects::panel::Mounting;
    assert_eq!(Mounting::parse("wall"), Some(Mounting::Wall));
    assert_ne!(Mounting::parse("elsewhere"), Some(Mounting::Wall));
}
