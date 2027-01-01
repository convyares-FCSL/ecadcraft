//! One enclosure with a rail, a trunking run and placed devices, built as parts, then read through
//! `ecad_electrical::panel`.

use ecad_electrical::checks::{Kind, Severity};
use ecad_electrical::panel::{self, layout};
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{
    Axis, Datasheet, Face, FacePt, Mounting, PanelItemKind, PanelPlacement, QuarterTurn, RailProfile, Scale, Size2, Size3, TrunkingType,
};
use ecad_model::{
    Device, DeviceId, Document, Enclosure, EnclosureId, Form, ListTag, Location, LocationId, Page, PageId, PageKind, PanelItem, PanelItemId,
    Representation, RepresentationId, Role, Subject,
};

const LOC: LocationId = LocationId(0x10);
const OTHER: LocationId = LocationId(0x11);
const ENC: EnclosureId = EnclosureId(0x20);
const PAGE: PageId = PageId(0x30);
const RAIL: PanelItemId = PanelItemId(0x40);
const DUCT: PanelItemId = PanelItemId(0x41);

/// The project: +CP1 with a 600 × 800 enclosure (plate 530 × 730, door 600 × 800) on a 1:4 page, a 500 mm
/// rail from (20, 600) and a vertical 60 × 60 duct from (300, 100), 400 mm long.
fn project() -> Document {
    let mut doc = Document::default();
    doc.edit_parts(|p| {
        p.project.locations = vec![Location::new(LOC, ListTag::new("+CP1").unwrap()), Location::new(OTHER, ListTag::new("+CP2").unwrap())];
        p.enclosures.insert(ENC, Enclosure::new(LOC, Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0)));
        p.pages.insert(
            PAGE,
            Page { kind: PageKind::PanelLayout { enclosure: ENC, scale: Scale::S4, view: Default::default() }, ..Page::titled("Panel").unwrap() },
        );
        p.page_order.push(PAGE);
        let item = |kind| PanelItem { enclosure: ENC, face: Face::Plate, kind, note: None, plate: None, in_3d: None };
        p.panel_items.insert(
            RAIL,
            item(PanelItemKind::Rail {
                from: FacePt::new(20.0, 600.0),
                length: Mm(500.0),
                axis: Axis::Horizontal,
                profile: RailProfile::Ts35x7_5,
                part: Default::default(),
            }),
        );
        p.panel_items.insert(
            DUCT,
            item(PanelItemKind::Trunking {
                from: FacePt::new(300.0, 100.0),
                length: Mm(400.0),
                axis: Axis::Vertical,
                width: Mm(60.0),
                depth: Mm(60.0),
                trunking_type: TrunkingType::Slotted,
                part: Default::default(),
            }),
        );
    });
    doc
}

/// A device at +CP1, `width` × 90 when `width` is given.
fn device(doc: &mut Document, d: DeviceId, width: Option<f64>) {
    doc.edit_parts(|p| {
        let datasheet = Datasheet {
            size: width.map(|w| ecad_model::objects::panel::DeviceSize::new(w, 90.0, Some(75.0))),
            mounting: Some(Mounting::Rail),
            ..Datasheet::default()
        };
        p.devices.insert(
            d,
            Device { location: ecad_model::document::book::Place::manual(Some(LOC)), datasheet: Box::new(datasheet), ..Device::default() },
        );
    });
}

/// Device `d`'s footprint `rep` at `at` on the plate, on `rail`.
fn place(doc: &mut Document, d: DeviceId, rep: RepresentationId, at: FacePt, rail: Option<PanelItemId>) {
    doc.edit_parts(|p| {
        p.representations.insert(
            rep,
            Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Device(d),
                page: PAGE,
                form: Form::Footprint(PanelPlacement { face: Face::Plate, at, turn: QuarterTurn::R0, rail, plate: None, in_3d: None }),
                role: Role::Footprint,
                items: Vec::new(),
                connection_points: Default::default(),
                locked: false,
                draws: Default::default(),
            },
        );
    });
}

fn kinds(doc: &Document) -> Vec<(Kind, String)> {
    panel::checks::checks(doc).into_iter().map(|c| (c.kind, c.which())).collect()
}

#[test]
fn a_footprint_is_its_datasheet_size_or_the_placeholder() {
    let mut doc = project();
    device(&mut doc, DeviceId(1), Some(45.0));
    device(&mut doc, DeviceId(2), None);
    assert_eq!(panel::footprint_size(&doc, DeviceId(1)), panel::FootprintSize { size: Size2::new(45.0, 90.0), placeholder: false });
    assert_eq!(panel::footprint_size(&doc, DeviceId(2)), panel::FootprintSize { size: Size2::new(45.0, 90.0), placeholder: true });
    place(&mut doc, DeviceId(2), RepresentationId(0x51), FacePt::new(400.0, 300.0), None);
    let rows = kinds(&doc);
    assert!(rows.iter().any(|(k, w)| *k == Kind::NoSize && w.contains("has no size; drawn 45 \u{d7} 90")), "{rows:?}");
}

#[test]
fn power_reads_the_enclosure_and_what_is_placed_in_it() {
    let mut doc = project();
    device(&mut doc, DeviceId(1), Some(45.0));
    device(&mut doc, DeviceId(2), Some(45.0));
    device(&mut doc, DeviceId(3), Some(45.0));
    doc.edit_parts(|p| {
        if let Some(d) = p.devices.get_mut(&DeviceId(3)) {
            d.datasheet.mounting = Some(Mounting::Elsewhere);
        }
    });
    place(&mut doc, DeviceId(1), RepresentationId(0x51), FacePt::new(60.0, 600.0), Some(RAIL));
    assert_eq!(panel::enclosures(&doc).map(|(id, _)| id).collect::<Vec<_>>(), vec![ENC]);
    assert_eq!(panel::placed(&doc, ENC), vec![(DeviceId(1), Face::Plate)]);
    assert_eq!(panel::unplaced(&doc, ENC), vec![DeviceId(2), DeviceId(3)]);
    assert_eq!(panel::to_place(&doc, ENC), vec![DeviceId(2)], "a device mounted elsewhere is not to place");
    let rows = kinds(&doc);
    assert!(rows.contains(&(Kind::NotInPanel, "+CP1: 1 device not in panel yet".into())), "{rows:?}");
    // A release gap: info in Checks, a warning in the release check.
    let row = panel::checks::checks(&doc).into_iter().find(|c| c.kind == Kind::NotInPanel).unwrap();
    assert_eq!((row.severity(), row.release_severity()), (Severity::Note, Severity::Warning));
    assert_eq!(row.what(), "+CP1: 1 device not in panel yet");
}

#[test]
fn a_rail_is_full_when_its_footprints_need_more_than_its_length() {
    let mut doc = project();
    for (i, x) in [(1, 60.0), (2, 105.0)] {
        device(&mut doc, DeviceId(i), Some(45.0));
        place(&mut doc, DeviceId(i), RepresentationId(0x50 + i), FacePt::new(x, 600.0), Some(RAIL));
    }
    let u = panel::rail_use(&doc, RAIL).unwrap();
    assert_eq!((u.used, u.length, u.devices, u.is_full()), (90.0, 500.0, 2, false));
    assert!(kinds(&doc).is_empty(), "butted devices do not overlap: {:?}", kinds(&doc));
    // A wide one past the rail's end.
    device(&mut doc, DeviceId(3), Some(100.0));
    place(&mut doc, DeviceId(3), RepresentationId(0x53), FacePt::new(500.0, 600.0), Some(RAIL));
    let u = panel::rail_use(&doc, RAIL).unwrap();
    assert!(u.is_full() && (u.past_end - 30.0).abs() < 1e-9, "{u:?}");
    assert!(kinds(&doc).iter().any(|(k, w)| *k == Kind::RailFull && w == "Rail 1 on +CP1: 190 of 500 mm used"), "{:?}", kinds(&doc));
}

#[test]
fn overlaps_on_a_rail_off_it_and_over_a_run_are_named() {
    let mut doc = project();
    for i in 1..=4 {
        device(&mut doc, DeviceId(i), Some(45.0));
    }
    place(&mut doc, DeviceId(1), RepresentationId(0x51), FacePt::new(60.0, 600.0), Some(RAIL));
    place(&mut doc, DeviceId(2), RepresentationId(0x52), FacePt::new(80.0, 600.0), Some(RAIL));
    place(&mut doc, DeviceId(3), RepresentationId(0x53), FacePt::new(300.0, 300.0), None);
    place(&mut doc, DeviceId(4), RepresentationId(0x54), FacePt::new(520.0, 300.0), None);
    let rows: Vec<Kind> = kinds(&doc).into_iter().map(|(k, _)| k).collect();
    assert!(rows.contains(&Kind::RailOverlap), "{rows:?}");
    assert!(rows.contains(&Kind::FootprintOverlap), "a device over the duct: {rows:?}");
    assert!(rows.contains(&Kind::OffFace), "a device past the plate's right edge: {rows:?}");
}

/// A maker's model is a few thousandths longer than its catalogue says; a device that far past the edge is on the plate.
#[test]
fn a_device_past_the_edge_by_less_than_half_a_millimetre_is_on_the_plate() {
    let off = |past: f64| {
        let mut doc = project();
        device(&mut doc, DeviceId(1), Some(45.0));
        place(&mut doc, DeviceId(1), RepresentationId(0x51), FacePt::new(22.5 - past, 300.0), None);
        kinds(&doc).into_iter().any(|(k, _)| k == Kind::OffFace)
    };
    assert_eq!([0.0, 0.005, 0.4, 0.6].map(off), [false, false, false, true]);
}

#[test]
fn a_footprint_of_a_device_at_another_location_is_named() {
    let mut doc = project();
    device(&mut doc, DeviceId(1), Some(45.0));
    doc.edit_parts(|p| {
        if let Some(d) = p.devices.get_mut(&DeviceId(1)) {
            d.location = ecad_model::document::book::Place::manual(Some(OTHER));
        }
    });
    place(&mut doc, DeviceId(1), RepresentationId(0x51), FacePt::new(400.0, 300.0), None);
    assert!(
        kinds(&doc).iter().any(|(k, w)| *k == Kind::FootprintLocation && w.contains("is in +CP2 but placed on +CP1's panel")),
        "{:?}",
        kinds(&doc)
    );
}

#[test]
fn the_faces_sit_side_by_side_on_the_sheet_at_the_page_scale() {
    let doc = project();
    let enc = doc.enclosures()[&ENC].clone();
    let l = layout::layout(&doc, PAGE, &enc).unwrap();
    assert!(l.fits, "530 + 600 at 1:4 with the gap fits an A3 frame");
    let corner = |f| l.to_page(f, FacePt::new(0.0, 0.0)).unwrap().x;
    assert!((corner(Face::DoorOutside) - corner(Face::Plate) - (530.0 / 4.0 + ecad_electrical::defaults::panel::view_gap(&doc))).abs() < 1e-9);
    // A face point and back.
    let at = l.to_page(Face::DoorOutside, FacePt::new(100.0, 200.0)).unwrap();
    let (face, p) = l.from_page(&enc, at).unwrap();
    assert_eq!(face, Face::DoorOutside);
    assert!((p.x.0 - 100.0).abs() < 1e-6 && (p.y.0 - 200.0).abs() < 1e-6);
    // A floor-standing box does not fit A3 at 1:4; 1:10 does.
    let mut big = doc.clone();
    big.edit_parts(|p| {
        p.enclosures.insert(ENC, Enclosure::new(LOC, Size3::new(800.0, 2000.0, 500.0), Size2::new(730.0, 1930.0)));
    });
    let enc = big.enclosures()[&ENC].clone();
    assert!(!layout::layout(&big, PAGE, &enc).unwrap().fits);
    assert_eq!(layout::scale_that_fits(&big, PAGE, &enc, l.view), Some(Scale::S10));
    assert!(kinds(&big).iter().any(|(k, w)| *k == Kind::PanelTooBig && w.ends_with("use 1:10")), "{:?}", kinds(&big));
}

#[test]
fn a_dimension_that_lost_an_anchor_is_named() {
    use ecad_model::objects::panel::{Anchor, ItemPoint};
    let mut doc = project();
    doc.edit_parts(|p| {
        p.panel_items.insert(
            PanelItemId(0x60),
            PanelItem {
                enclosure: ENC,
                face: Face::Plate,
                note: None,
                kind: PanelItemKind::Dimension {
                    a: Anchor::Face { face: Face::Plate, point: ItemPoint::Left },
                    b: Anchor::Item { item: PanelItemId(0x99), point: ItemPoint::Start },
                    axis: Axis::Horizontal,
                    offset: Mm(-10.0),
                },
                plate: None,
                in_3d: None,
            },
        );
    });
    assert!(kinds(&doc).iter().any(|(k, w)| *k == Kind::DimensionOrphan && w.starts_with("A dimension on")), "{:?}", kinds(&doc));
}

/// A terminal strip whose symbol now declares another type loses its pitch in the same change: only a strip has one.
#[test]
fn a_device_that_stops_being_a_strip_loses_its_pitch() {
    let strip = Device {
        device_type: ecad_model::DeviceType::TerminalStrip(Default::default()),
        datasheet: Box::new(Datasheet { pitch: Some(Mm(5.2)), ..Datasheet::default() }),
        ..Device::default()
    };
    let op = ecad_electrical::devices::retype(DeviceId(0x77), &strip, ecad_model::DefinitionId(0x78), &ecad_model::DeviceType::General).unwrap();
    let ecad_model::Op::ModifyDevice { after, .. } = op else { panic!("a device change") };
    assert_eq!(after.datasheet.pitch, None);
    assert_eq!(after.device_type, ecad_model::DeviceType::General);
}

/// A mounting plate bigger than its enclosure is taken as typed (a check never refuses) and Checks says so; one
/// that fits says nothing.
#[test]
fn a_plate_bigger_than_its_enclosure_is_a_checks_row() {
    let doc = project();
    assert!(kinds(&doc).iter().all(|(k, _)| *k != Kind::PlateTooBig), "530 × 730 fits 600 × 800");
    let mut big = doc.clone();
    big.edit_parts(|p| p.enclosures.get_mut(&ENC).unwrap().plate = Size2::new(700.0, 730.0));
    let rows: Vec<String> = kinds(&big).into_iter().filter(|(k, _)| *k == Kind::PlateTooBig).map(|(_, w)| w).collect();
    assert_eq!(rows, ["+CP1's mounting plate 700 \u{d7} 730 is bigger than the enclosure 600 \u{d7} 800"]);
    assert_eq!(Kind::PlateTooBig.severity(), Severity::Warning);
}

/// Rails and trunking runs are numbered as they lie: the plate's before the door's, top to bottom, then left to
/// right, whatever order they were drawn in.
#[test]
fn runs_are_numbered_top_to_bottom_then_left_to_right() {
    let mut doc = project();
    let rail = |x: f64, y: f64| PanelItemKind::Rail {
        from: FacePt::new(x, y),
        length: Mm(100.0),
        axis: Axis::Horizontal,
        profile: RailProfile::Ts35x7_5,
        part: Default::default(),
    };
    // RAIL (0x40) is at y 600. Drawn later, with higher ids: one lower, one higher, one beside it, one on the door.
    doc.edit_parts(|p| {
        let on = |face, kind| PanelItem { enclosure: ENC, face, kind, note: None, plate: None, in_3d: None };
        p.panel_items.insert(PanelItemId(0x50), on(Face::Plate, rail(20.0, 200.0)));
        p.panel_items.insert(PanelItemId(0x51), on(Face::Plate, rail(20.0, 700.0)));
        p.panel_items.insert(PanelItemId(0x52), on(Face::Plate, rail(400.0, 700.0)));
        p.panel_items.insert(PanelItemId(0x53), on(Face::DoorOutside, rail(20.0, 750.0)));
    });
    let names = panel::checks::run_numbers(&doc, ENC);
    let of = |id: u128| names.iter().find(|(i, _)| *i == PanelItemId(id)).map(|(_, n)| n.as_str()).unwrap_or_default();
    assert_eq!([of(0x51), of(0x52), of(RAIL.0), of(0x50), of(0x53)], ["Rail 1", "Rail 2", "Rail 3", "Rail 4", "Rail 5"], "{names:?}");
}
