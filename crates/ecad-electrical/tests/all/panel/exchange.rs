//! The panel exchange file: one small enclosure written as its golden file, the same bytes and fingerprint
//! every time, a new fingerprint after a change, devices mounted elsewhere left out, and the strict reader.

use ecad_electrical::panel::exchange::{self, ExchangeShape, PanelExchange};
use ecad_model::geometry::units::Mm;
use ecad_model::naming::tag::{TagSlot, TagState};
use ecad_model::objects::devices::PartText;
use ecad_model::objects::panel::{
    Axis, CutOutShape, Datasheet, Face, FacePt, Mounting, PanelItemKind, PanelPlacement, QuarterTurn, RailProfile, Scale, Size2, Size3, TrunkingType,
};
use ecad_model::{
    Device, DeviceId, Document, Enclosure, EnclosureId, Form, ListTag, Location, LocationId, Page, PageId, PageKind, PanelItem, PanelItemId,
    ProjectId, Representation, RepresentationId, Role, Subject,
};

const PROJECT: ProjectId = ProjectId(0x01);
const LOC: LocationId = LocationId(0x10);
const DOOR: LocationId = LocationId(0x11);
const ENC: EnclosureId = EnclosureId(0x20);
const PAGE: PageId = PageId(0x30);
const RAIL: PanelItemId = PanelItemId(0x40);
const DUCT: PanelItemId = PanelItemId(0x41);
const K01: DeviceId = DeviceId(0x51);
const S01: DeviceId = DeviceId(0x52);
const F01: DeviceId = DeviceId(0x53);
const FAN: DeviceId = DeviceId(0x54);

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/all/panel/golden/small.panel.json");

fn device(tag: &str, sheet: Datasheet, part: Option<&str>) -> Device {
    Device {
        tag: TagSlot::of_text(Some(tag), TagState::Fixed),
        main: part
            .map(|p| Box::new(ecad_model::objects::parts::PartLine::one(Some(PartText::new("Maker").unwrap()), Some(PartText::new(p).unwrap())))),
        location: ecad_model::document::book::Place::manual(Some(LOC)),
        datasheet: Box::new(sheet),
        ..Device::default()
    }
}

/// +CP1 with a 600 × 800 × 250 enclosure, a rail and a trunking run on the plate; `-K01` on the rail, `-S01`
/// in the door (`+CP1+DOOR`) with a 22.5 mm cut-out, `-F01` with no size and not in panel yet, and `-E01` mounted
/// elsewhere (left out).
pub(super) fn project() -> Document {
    let mut doc = Document::default();
    doc.edit_parts(|p| {
        p.project.locations = vec![
            Location::new(LOC, ListTag::new("+CP1").unwrap()),
            Location { parent: Some(LOC), ..Location::new(DOOR, ListTag::new("+DOOR").unwrap()) },
        ];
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
                from: FacePt::new(40.0, 600.0),
                length: Mm(450.0),
                axis: Axis::Horizontal,
                profile: RailProfile::Ts35x7_5,
                part: Default::default(),
            }),
        );
        p.panel_items.insert(
            DUCT,
            item(PanelItemKind::Trunking {
                from: FacePt::new(40.0, 660.0),
                length: Mm(450.0),
                axis: Axis::Horizontal,
                width: Mm(60.0),
                depth: Mm(80.0),
                trunking_type: TrunkingType::Slotted,
                part: Default::default(),
            }),
        );
        let rail = Datasheet {
            size: Some(ecad_model::objects::panel::DeviceSize::new(45.0, 90.0, Some(75.0))),
            mounting: Some(Mounting::Rail),
            ..Datasheet::default()
        };
        p.devices.insert(K01, device("-K01", rail, Some("3RT2016-1BB41")));
        let door = Datasheet { mounting: Some(Mounting::Door), cut_out: Some(CutOutShape::Round { diameter: Mm(22.5) }), ..Datasheet::default() };
        p.devices.insert(S01, Device { location: ecad_model::document::book::Place::manual(Some(DOOR)), ..device("-S01", door, None) });
        p.devices.insert(F01, device("-F01", Datasheet::default(), None));
        p.devices.insert(FAN, device("-E01", Datasheet { mounting: Some(Mounting::Elsewhere), ..Datasheet::default() }, None));
        let footprint = |d, face, at, rail| Representation {
            texts: Default::default(),
            description: None,
            subject: Subject::Device(d),
            page: PAGE,
            form: Form::Footprint(PanelPlacement { face, at, turn: QuarterTurn::R0, rail, plate: None, in_3d: None }),
            role: Role::Footprint,
            items: Vec::new(),
            connection_points: Default::default(),
            locked: false,
            draws: Default::default(),
        };
        p.representations.insert(RepresentationId(0x61), footprint(K01, Face::Plate, FacePt::new(62.5, 600.0), Some(RAIL)));
        p.representations.insert(RepresentationId(0x62), footprint(S01, Face::DoorOutside, FacePt::new(300.0, 500.0), None));
    });
    doc
}

fn export(doc: &Document) -> PanelExchange {
    exchange::export(doc, PROJECT, ENC).unwrap()
}

#[test]
fn a_small_enclosure_is_written_as_its_golden_file() {
    let bytes = exchange::canonical(&export(&project())).unwrap();
    if std::env::var_os("ECAD_UPDATE_GOLDEN").is_some() {
        std::fs::write(GOLDEN, &bytes).unwrap();
    }
    let golden = std::fs::read(GOLDEN).expect("the golden file (ECAD_UPDATE_GOLDEN=1 writes it)");
    assert_eq!(String::from_utf8_lossy(&bytes), String::from_utf8_lossy(&golden));
    assert!(bytes.ends_with(b"}\n") && bytes.iter().filter(|b| **b == b'\n').count() == 1, "one line and one newline");
}

#[test]
fn what_is_written_devices_in_tag_order_and_elsewhere_left_out() {
    let x = export(&project());
    let tags: Vec<_> = x.devices.iter().map(|d| d.tag.clone().unwrap_or_default()).collect();
    assert_eq!(tags, ["-F01", "-K01", "-S01"], "tag order; -E01 is mounted elsewhere");
    let k = x.device(&format!("cmp-{}", K01.hex())).unwrap();
    assert_eq!(k.size, Some([45.0, 90.0, 75.0]));
    let place = k.placement.as_ref().unwrap();
    assert_eq!((place.face, place.at, place.turn), (Face::Plate, [62.5, 600.0], 0));
    assert_eq!(place.rail, Some(format!("pni-{}", RAIL.hex())));
    let s = x.device(&format!("cmp-{}", S01.hex())).unwrap();
    assert_eq!(s.cut_out, Some(ExchangeShape::Round(22.5)));
    let f = x.device(&format!("cmp-{}", F01.hex())).unwrap();
    assert!(f.size.is_none() && f.placement.is_none());
    let c = x.counts();
    assert_eq!((c.devices, c.without_size, c.not_in_panel, c.rails, c.trunking), (3, 2, 1, 1, 1));
    assert_eq!((x.enclosure.location.designation.as_str(), x.enclosure.location.id.clone()), ("+CP1", format!("loc-{}", LOC.hex())));
    let at = |x: &exchange::ExchangeDevice| x.location.designation.clone();
    assert_eq!((at(k), at(s), at(f)), ("+CP1".into(), "+CP1+DOOR".into(), "+CP1".into()), "each its own location");
    assert!(x.devices.iter().all(|d| d.enclosure == x.enclosure.id));
    assert_eq!(x.enclosure.id, format!("enc-{}", ENC.hex()));
}

#[test]
fn the_same_project_gives_the_same_bytes_and_a_change_another_fingerprint() {
    let doc = project();
    let a = exchange::canonical(&export(&doc)).unwrap();
    let b = exchange::canonical(&export(&doc)).unwrap();
    assert_eq!(a, b);
    let mut changed = doc.clone();
    changed.edit_parts(|p| {
        if let Some(d) = p.devices.get_mut(&K01) {
            d.datasheet.size = Some(ecad_model::objects::panel::DeviceSize::new(54.0, 90.0, Some(75.0)));
        }
    });
    let before = export(&doc).fingerprint;
    let after = export(&changed).fingerprint;
    assert!(before.is_well_formed() && after.is_well_formed());
    assert_ne!(before, after, "a size change gives another fingerprint");
    // A tag change is a change too: tags are written.
    let mut retagged = doc.clone();
    retagged.edit_parts(|p| {
        if let Some(d) = p.devices.get_mut(&K01) {
            d.tag = TagSlot::of_text(Some("-K09"), TagState::Fixed);
        }
    });
    assert_ne!(before, export(&retagged).fingerprint);
    // Which project it is, by id or title, is written but not fingerprinted.
    let other = exchange::export(&doc, ProjectId(0x02), ENC).unwrap();
    assert_eq!((other.project.id.as_str(), &other.fingerprint), (format!("prj-{:032x}", 2).as_str(), &before));
    // Descriptions are written but not fingerprinted: a drawing does not show them.
    let mut renamed = doc.clone();
    renamed.edit_parts(|p| {
        if let Some(d) = p.devices.get_mut(&K01) {
            d.description = Some("Another description".parse().unwrap());
        }
    });
    assert_ne!(exchange::canonical(&export(&renamed)).unwrap(), a, "written");
    assert_eq!(before, export(&renamed).fingerprint, "not fingerprinted");
}

/// The export says which drawing from 3D the enclosure last took, and taking one does not make a drawing out of date.
#[test]
fn an_export_names_the_drawing_last_taken_outside_its_fingerprint() {
    use ecad_model::objects::panel::Size2;
    use ecad_model::objects::panel::in_3d::{DrawingFingerprint, EnclosureIn3d, LinkTo3d, SheetIn3d};
    use ecad_model::objects::underlay::AssetHash;
    let doc = project();
    let mut took = doc.clone();
    took.edit_parts(|p| {
        if let Some(e) = p.enclosures.get_mut(&ENC) {
            e.in_3d = Some(Box::new(EnclosureIn3d {
                link: LinkTo3d::Follows,
                taken: DrawingFingerprint(AssetHash([0xab; 32])),
                size: e.size,
                plate: SheetIn3d { size: Size2::new(530.0, 730.0), view: AssetHash([1; 32]) },
                door: None,
                room: None,
                left_out: Vec::new(),
            }));
        }
    });
    let x = export(&took);
    assert_eq!((export(&doc).drawing_taken, x.drawing_taken.as_ref().map(|t| t.0.as_str())), (None, Some("ab".repeat(32).as_str())));
    assert_eq!(x.fingerprint, export(&doc).fingerprint, "not fingerprinted");
    assert_eq!(exchange::read(&exchange::canonical(&x).unwrap()).unwrap(), x, "round trip");
}

#[test]
fn the_reader_reads_what_was_written_and_refuses_anything_else_in_words() {
    let x = export(&project());
    let bytes = exchange::canonical(&x).unwrap();
    assert_eq!(exchange::read(&bytes).unwrap(), x, "round trip");
    // Pretty-printed reads the same: the fingerprint is of the content, not the spacing.
    let pretty = serde_json::to_vec_pretty(&x).unwrap();
    assert_eq!(exchange::read(&pretty).unwrap(), x);
    let text = String::from_utf8(bytes).unwrap();
    let cases: &[(String, &str)] = &[
        (text.replace("ecad.panel-exchange", "ecad.panel-other"), "its format is not ecad.panel-exchange"),
        (text.replace("\"version\":5", "\"version\":6"), "only version 5 is read"),
        (text.replace("\"version\":5", "\"version\":4"), "it is version 4 and only version 5 is read: export the panel again"),
        (text.replace("\"id\":\"prj-", "\"id\":\"prj-x"), "is not a project id"),
        (text.replace("\"id\":\"enc-", "\"id\":\"enc-1"), "is in enclosure"),
        (text.replace("\"loc-", "\"here-"), "is not a location's id and designation"),
        (text.replace("\"face\":\"door-outside\"", "\"face\":\"door\""), "door"),
        (text.replace("\"frame\":", "\"colour\":\"red\",\"frame\":"), "unknown field"),
        (text.replace("\"drawing_taken\":null", "\"drawing_taken\":\"9F2C\""), "its drawing_taken is not 64 hex digits"),
        (text.replace("\"drawing_taken\":null,", ""), "missing field `drawing_taken`"),
        (text.replace("\"length\":450.0", "\"length\":1e9"), "a length is not a number within"),
        (text.replace("\"turn\":0", "\"turn\":45"), "has a turn of 45 degrees"),
        (text.replace("\"size\":[45.0,90.0,75.0]", "\"size\":[46.0,90.0,75.0]"), "its fingerprint does not match"),
        ("{".into(), "not one ECAD can read"),
        ("[]".into(), "its format is not"),
    ];
    for (input, words) in cases {
        let e = exchange::read(input.as_bytes()).expect_err(words).to_string();
        assert!(e.starts_with("The panel exchange file is not one ECAD can read: "), "{e}");
        assert!(e.contains(words), "{words}: {e}");
    }
}

/// Nothing is left out for the face it stands on: a device and a run on a wall, a fitted plate with a hole in it, and the room.
#[test]
fn what_stands_on_a_wall_and_a_fitted_plate_are_written() {
    let mut doc = project();
    let (gland, hole) = (PanelItemId(0x70), PanelItemId(0x71));
    doc.edit_parts(|p| {
        p.enclosures.get_mut(&ENC).unwrap().room = Some(Mm(180.0));
        let duct = p.panel_items.get_mut(&DUCT).unwrap();
        duct.face = Face::LeftInside;
        let item = |kind, plate| PanelItem { face: Face::BottomOutside, kind, plate, ..duct.clone() };
        let shape = CutOutShape::Round { diameter: Mm(20.0) };
        let fitted = PanelItemKind::FittedPlate {
            usage: Default::default(),
            at: FacePt::new(300.0, 125.0),
            size: Size2::new(200.0, 100.0),
            part: Default::default(),
        };
        let items = [(gland, item(fitted, None)), (hole, item(PanelItemKind::CutOut { at: FacePt::new(250.0, 125.0), shape }, Some(gland)))];
        p.panel_items.extend(items);
        let on = p.representations.get_mut(&RepresentationId(0x62)).unwrap();
        let Form::Footprint(place) = &mut on.form else { panic!("a footprint") };
        (place.face, place.at, place.plate) = (Face::BottomOutside, FacePt::new(350.0, 125.0), Some(gland));
    });
    doc.check().unwrap();
    let x = export(&doc);
    let id = Some(format!("pni-{}", gland.hex()));
    let place = x.device(&format!("cmp-{}", S01.hex())).unwrap().placement.clone().unwrap();
    assert_eq!((place.face, &place.plate), (Face::BottomOutside, &id));
    assert!(x.runs.iter().any(|r| matches!(r, exchange::ExchangeRun::Trunking { face: Face::LeftInside, plate: None, .. })));
    assert_eq!((x.cut_outs[0].face, &x.cut_outs[0].plate), (Face::BottomOutside, &id));
    let p = &x.fitted_plates[0];
    assert_eq!((Some(&p.id), p.face, p.at, p.size), (id.as_ref(), Face::BottomOutside, [300.0, 125.0], [200.0, 100.0]));
    assert_eq!((x.enclosure.room, x.counts().fitted_plates), (Some(180.0), 1));
    assert_eq!(exchange::read(&exchange::canonical(&x).unwrap()).unwrap(), x, "round trip");
}

/// A trunking type of one's own, an IP code, a stepped device and the order its terminals are printed in. Of these only the type and the shape
/// make a drawing out of date.
#[test]
fn a_type_of_ones_own_a_shape_and_the_printed_terminals_are_written() {
    use ecad_model::objects::device_front::{DeviceEdge, DeviceShape, Seat};
    let doc = project();
    let before = export(&doc);
    let mut changed = doc.clone();
    changed.edit_parts(|p| {
        p.enclosures.get_mut(&ENC).unwrap().ip_rating = Some(serde_json::from_str(r#""IP65""#).unwrap());
        for (n, label, seat) in [(0x81, "A2", Seat::new(DeviceEdge::Bottom, 1, 3)), (0x82, "1/L1", Seat::new(DeviceEdge::Top, 2, 1))] {
            let point = ecad_model::ConnectionPoint {
                owner: K01.into(),
                label: Some(label.parse().unwrap()),
                key: None,
                accepts: Default::default(),
                protective_earth: false,
                role: None,
                test_pulse: None,
                polarity: None,
                not_used: false,
                heading: None,
                seat,
            };
            p.connection_points.insert(ecad_model::ConnectionPointId(n), point);
        }
    });
    let x = export(&changed);
    let k = x.device(&format!("cmp-{}", K01.hex())).unwrap();
    let printed: Vec<_> = k.terminals.iter().map(|t| (t.label.as_str(), t.edge, t.row, t.place)).collect();
    assert_eq!(printed, [("1/L1", DeviceEdge::Top, 2, 1), ("A2", DeviceEdge::Bottom, 1, 3)]);
    assert_eq!((x.enclosure.ip_rating.as_deref(), &x.fingerprint), (Some("IP65"), &before.fingerprint), "a drawing shows neither");
    changed.edit_parts(|p| {
        let PanelItemKind::Trunking { trunking_type, .. } = &mut p.panel_items.get_mut(&DUCT).unwrap().kind else { panic!("trunking") };
        *trunking_type = TrunkingType::parse("custom:Halogen-free").unwrap();
        p.devices.get_mut(&K01).unwrap().datasheet.shape = Some(DeviceShape::Stepped { nose: Some(Mm(45.0)), shoulder: None });
        // With no size there is no shape.
        p.devices.get_mut(&F01).unwrap().datasheet.shape = Some(DeviceShape::Round);
    });
    let x = export(&changed);
    assert_ne!(x.fingerprint, before.fingerprint);
    assert!(x.runs.iter().any(|r| matches!(r, exchange::ExchangeRun::Trunking { trunking_type, .. } if trunking_type.name() == "Halogen-free")));
    let shape = |d: DeviceId| x.device(&format!("cmp-{}", d.hex())).unwrap().shape.clone();
    assert_eq!((shape(K01), shape(F01)), (Some(exchange::ExchangeDeviceShape::Stepped { nose: Some(45.0), shoulder: None }), None));
    let bytes = exchange::canonical(&x).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains(r#""type":{"custom":"Halogen-free"}"#) && text.contains(r#""shape":{"stepped":{"nose":45.0,"shoulder":null}}"#), "{text}");
    assert_eq!(exchange::read(&bytes).unwrap(), x, "round trip");
}

/// A comb busbar is one of the devices, where the devices it lies across put it and as long as they span.
#[test]
fn a_comb_busbar_is_a_device_with_its_worked_out_place() {
    use ecad_model::objects::panel::{BusbarEdge, BusbarEnds, DeviceSize};
    let bar = DeviceId(0x55);
    let mut doc = project();
    doc.edit_parts(|p| {
        p.devices.insert(bar, device("-WB1", Datasheet { size: Some(DeviceSize::new(1000.0, 16.0, Some(30.0))), ..Datasheet::default() }, None));
        let kind = PanelItemKind::Busbar { device: bar, rail: RAIL, ends: BusbarEnds::Between { from: K01, to: K01 }, edge: BusbarEdge::Bottom };
        p.panel_items.insert(PanelItemId(0x72), PanelItem { enclosure: ENC, face: Face::Plate, kind, note: None, plate: None, in_3d: None });
    });
    let x = export(&doc);
    let d = x.device(&format!("cmp-{}", bar.hex())).unwrap();
    let place = d.placement.as_ref().unwrap();
    assert_eq!((d.size, place.at, place.turn, &place.rail), (Some([45.0, 16.0, 30.0]), [62.5, 547.0], 0, &None));
    let k = format!("cmp-{}", K01.hex());
    let ends = exchange::ExchangeEnds::Between { from: k.clone(), to: k };
    assert_eq!(d.across, Some(exchange::ExchangeAcross { rail: format!("pni-{}", RAIL.hex()), ends, edge: BusbarEdge::Bottom }));
    assert_eq!(exchange::read(&exchange::canonical(&x).unwrap()).unwrap(), x, "round trip");
}

/// The depth is the whole one where the device goes through its face, and says how much of it is behind.
#[test]
fn a_through_devices_depth_is_both_parts_of_it() {
    let of = |face, mounting| {
        let mut doc = project();
        doc.edit_parts(|p| {
            let sheet = &mut p.devices.get_mut(&S01).unwrap().datasheet;
            sheet.size = Some(ecad_model::objects::panel::DeviceSize::new(30.0, 30.0, Some(20.0)));
            (sheet.behind, sheet.mounting) = (Some(Mm(48.0)), mounting);
            let on = p.representations.get_mut(&RepresentationId(0x62)).unwrap();
            let Form::Footprint(place) = &mut on.form else { panic!("a footprint") };
            place.face = face;
        });
        let d = export(&doc).device(&format!("cmp-{}", S01.hex())).unwrap().clone();
        (d.size.map(|s| s[2]), d.behind)
    };
    assert_eq!(of(Face::DoorOutside, Some(Mounting::Door)), (Some(68.0), Some(48.0)));
    assert_eq!(of(Face::RightOutside, None), (Some(68.0), Some(48.0)));
    assert_eq!(of(Face::Plate, Some(Mounting::Door)), (Some(20.0), None), "it stands on the plate");
    assert_eq!(of(Face::DoorOutside, Some(Mounting::Plate)), (Some(20.0), None), "it is screwed on");
}

#[test]
fn an_enclosure_that_is_not_there_is_refused() {
    assert_eq!(exchange::export(&project(), PROJECT, EnclosureId(0x99)).unwrap_err().to_string(), "No such enclosure.");
}

#[test]
fn the_reference_doc_example_reads() {
    let doc = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/reference/panel-exchange.md")).unwrap();
    let start = doc.find("<!-- exchange example -->").expect("the doc marks its exchange example");
    let block = &doc[start..];
    let open = block.find("```json\n").unwrap() + "```json\n".len();
    let close = block[open..].find("```").unwrap();
    let x = exchange::read(&block.as_bytes()[open..open + close]).unwrap_or_else(|e| panic!("the doc's example: {e}"));
    assert_eq!(x, export(&project()), "the doc's example is the golden enclosure");
}

/// Deleting an enclosure takes its layout page, and the background drawing on it goes with the page; one on another page stays.
#[test]
fn deleting_the_enclosure_takes_the_background_on_its_layout_page() {
    let doc = project();
    let layout = *doc.pages().iter().find(|(_, p)| p.kind.enclosure() == Some(ENC)).expect("its layout page").0;
    let drawn = PageId(0x31);
    let on = |page| ecad_model::Underlay {
        page,
        source: None,
        dxf: ecad_model::objects::underlay::AssetHash([1; 32]),
        at: ecad_model::Pt::new(0.0, 0.0),
        scale: 1.0,
    };
    let (kept, gone) = (ecad_model::UnderlayId(0x70), ecad_model::UnderlayId(0x71));
    let mut doc = doc;
    doc.edit_parts(|p| {
        p.pages.insert(drawn, Page::titled("1").unwrap());
        p.page_order.insert(0, drawn);
        p.underlays.insert(kept, on(drawn));
        p.underlays.insert(gone, on(layout));
    });
    doc.check().unwrap();
    let plan = ecad_electrical::panel::commands::plan_delete_enclosure(&doc, "+CP1", drawn).unwrap();
    for op in &plan.ops {
        op.apply(&mut doc).unwrap();
    }
    doc.check().unwrap();
    assert_eq!(doc.underlays().keys().copied().collect::<Vec<_>>(), [kept]);
    assert!(doc.enclosures().is_empty());
}

/// A 3D program names them by their place in the list, so that is the order ECAD numbers them in.
#[test]
fn the_runs_are_in_the_order_of_their_numbers() {
    let mut doc = project();
    doc.edit_parts(|p| {
        let rail = p.panel_items[&RAIL].clone();
        let at = |face, y: f64| {
            let mut it = PanelItem { face, ..rail.clone() };
            let PanelItemKind::Rail { from, .. } = &mut it.kind else { panic!("a rail") };
            *from = FacePt::new(40.0, y);
            it
        };
        // Later ids: one above the first rail, one below, and one on the door that is higher than all.
        p.panel_items.insert(PanelItemId(0x47), at(Face::DoorOutside, 700.0));
        p.panel_items.insert(PanelItemId(0x48), at(Face::Plate, 200.0));
        p.panel_items.insert(PanelItemId(0x49), at(Face::Plate, 720.0));
    });
    let (mut rails, mut trunking) = (0, 0);
    let listed: Vec<(String, String)> = export(&doc)
        .runs
        .iter()
        .map(|r| {
            let (id, word, n) = match r {
                exchange::ExchangeRun::Rail { id, .. } => (id, "Rail", &mut rails),
                exchange::ExchangeRun::Trunking { id, .. } => (id, "Trunking", &mut trunking),
            };
            *n += 1;
            (id.clone(), format!("{word} {n}"))
        })
        .collect();
    let ours: Vec<(String, String)> =
        (ecad_electrical::panel::checks::run_numbers(&doc, ENC).into_iter()).map(|(id, name)| (exchange::id_text("pni", &id.hex()), name)).collect();
    assert_eq!(listed, ours);
    assert_eq!(ours.len(), 5);
}
