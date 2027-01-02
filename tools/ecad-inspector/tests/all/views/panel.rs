//! An enclosure, its panel items (one with a note), its panel layout page, a rail's detail page with labels of its own, a page of a band of two rails and one of two walls, a device's datasheet values and its footprint are shown
//! in the Readable view of their transactions, the Raw view is the stored bytes, and the snapshot holding them
//! (their own `model:enclosure:` and `model:panel_item:` chunks) reads back.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::in_3d::*;
use ecad_model::objects::panel::{
    Axis, CutOutShape, Datasheet, Enclosure, Face, FacePt, Mounting, PanelItem, PanelItemKind, PanelPlacement, PanelView, PlateUse, QuarterTurn,
    RailProfile, Scale, Shows, Size2, Size3, View,
};
use ecad_model::objects::panel_labels::{LabelKey, LabelLook, LabelPlace, LabelShows, Labelled, Offset, PanelLabels};
use ecad_model::objects::underlay::{Asset, AssetHash};
use ecad_model::{
    Author, Color, Device, DeviceId, EnclosureId, FillPattern, Form, IdAllocator, ItemFill, ItemLook, ListTag, Location, LocationId, Op, Page,
    PageId, PageKind, PanelItemId, Representation, RepresentationId, Role, ShapeFill, Subject,
};

use crate::common::*;

const PART_VIEW: &[u8] = br#"{"a device's part view":true}"#;

#[test]
fn panel_records_are_shown_raw_and_readable() {
    let dir = TempDir::new("panel-records");
    let mut l = history();
    let view = AssetHash(ecad_file::schema::asset_hash(PART_VIEW));
    l.keep_asset(view, Asset { media: PART_VIEW_MEDIA.into(), bytes: PART_VIEW.into() });
    let mut ids = IdAllocator::seeded(0x9a10);
    let (loc, e, page, rail, device, fp): (LocationId, EnclosureId, PageId, PanelItemId, DeviceId, RepresentationId) =
        (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    let detail: PageId = ids.fresh();
    let (rail2, band, walls): (PanelItemId, PageId, PageId) = (ids.fresh(), ids.fresh(), ids.fresh());
    let before = l.document().project().clone();
    let mut after = before.clone();
    after.locations.push(Location::new(loc, ListTag::new("+CP1").unwrap()));
    let index = l.document().page_order().len();
    let (gland, hole, plate_page): (PanelItemId, PanelItemId, PageId) = (ids.fresh(), ids.fresh(), ids.fresh());
    let mut labels = PanelLabels { bom_ref: Some(LabelLook::Balloon), ..PanelLabels::default() };
    let fill = ShapeFill { pattern: FillPattern::Dots { spacing: 1.5 }, color: Color::Index(8) };
    let dragged = LabelPlace::ByHand(Offset { x: Mm(12.0), y: Mm(-8.0) });
    labels.set(LabelKey { of: Labelled::Footprint(fp), shows: LabelShows::Tag }, Some((LabelLook::Leader, dragged)));
    l.commit(
        Author::User,
        "panel",
        [
            Op::of_project(&before, &after),
            vec![
                Op::CreateEnclosure {
                    id: e,
                    enclosure: Enclosure {
                        in_3d: Some(Box::new(EnclosureIn3d {
                            link: LinkTo3d::Detached,
                            taken: DrawingFingerprint(AssetHash([0x3D; 32])),
                            size: Size3::new(600.0, 800.0, 260.0),
                            room: Some(Mm(180.0)),
                            plate: SheetIn3d { size: Size2::new(530.0, 730.0), view },
                            door: None,
                            left_out: vec![LeftOut { name: "Earth bar".parse().unwrap(), why: WhyLeftOut::NoDevice }],
                        })),
                        ..Enclosure::new(loc, Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0))
                    },
                },
                Op::AddPage {
                    id: page,
                    page: Page {
                        kind: PageKind::PanelLayout { enclosure: e, scale: Scale::S4, view: Default::default() },
                        ..Page::titled("Panel +CP1").unwrap()
                    },
                    index,
                },
                Op::CreatePanelItem {
                    id: rail,
                    item: PanelItem {
                        enclosure: e,
                        face: Face::Plate,
                        note: Some(ecad_model::objects::panel::ItemNote::new("Motor starters").unwrap()),
                        kind: PanelItemKind::Rail {
                            from: FacePt::new(20.0, 600.0),
                            length: Mm(500.0),
                            axis: Axis::Horizontal,
                            profile: RailProfile::Ts35x7_5,
                            part: Default::default(),
                        },
                        plate: None,
                        in_3d: None,
                    },
                },
                Op::AddPage {
                    id: detail,
                    page: Page {
                        kind: PageKind::PanelLayout {
                            enclosure: e,
                            scale: Scale::S2,
                            view: ecad_model::objects::panel::PanelView {
                                device_detail: ecad_model::objects::panel::DeviceDetail::Off,
                                ..ecad_model::objects::panel::PanelView::part(Face::Plate, ecad_model::objects::panel::Crop::Rail(rail))
                            },
                        },
                        panel_labels: labels,
                        panel_looks: [(hole, ItemLook { fill: ItemFill::Own(fill), order: 4 })].into_iter().collect(),
                        ..Page::titled("Panel +CP1 rail").unwrap()
                    },
                    index: index + 1,
                },
                Op::CreatePanelItem {
                    id: rail2,
                    item: PanelItem {
                        enclosure: e,
                        face: Face::Plate,
                        note: None,
                        kind: PanelItemKind::Rail {
                            from: FacePt::new(20.0, 400.0),
                            length: Mm(500.0),
                            axis: Axis::Horizontal,
                            profile: RailProfile::Ts35x7_5,
                            part: Default::default(),
                        },
                        plate: None,
                        in_3d: None,
                    },
                },
                // A gland plate with a hole in it.
                Op::CreatePanelItem {
                    id: gland,
                    item: PanelItem {
                        enclosure: e,
                        face: Face::BottomOutside,
                        note: None,
                        kind: PanelItemKind::FittedPlate {
                            usage: PlateUse::Gland,
                            at: FacePt::new(150.0, 100.0),
                            size: Size2::new(200.0, 100.0),
                            part: Default::default(),
                        },
                        plate: None,
                        in_3d: None,
                    },
                },
                Op::CreatePanelItem {
                    id: hole,
                    item: PanelItem {
                        enclosure: e,
                        face: Face::BottomOutside,
                        note: None,
                        kind: PanelItemKind::CutOut { at: FacePt::new(150.0, 100.0), shape: CutOutShape::Round { diameter: Mm(20.5) } },
                        plate: Some(gland),
                        in_3d: None,
                    },
                },
                // The plate's drilling drawing.
                Op::AddPage {
                    id: plate_page,
                    page: Page {
                        kind: PageKind::PanelLayout {
                            enclosure: e,
                            scale: Scale::S1,
                            view: PanelView::of_plate(gland, ecad_model::objects::panel::FaceCorner::TopLeft),
                        },
                        ..Page::titled("Panel +CP1 gland plate").unwrap()
                    },
                    index: index + 2,
                },
                // A page of the band holding both rails.
                Op::AddPage {
                    id: band,
                    page: Page {
                        kind: PageKind::PanelLayout {
                            enclosure: e,
                            scale: Scale::S2,
                            view: ecad_model::objects::panel::PanelView::part(
                                Face::Plate,
                                ecad_model::objects::panel::Crop::Rails { first: rail, last: rail2 },
                            ),
                        },
                        ..Page::titled("Panel +CP1 rails 1, 2").unwrap()
                    },
                    index: index + 2,
                },
                Op::AddPage {
                    id: walls,
                    page: Page {
                        kind: PageKind::PanelLayout {
                            enclosure: e,
                            scale: Scale::S4,
                            view: PanelView {
                                shows: Shows::Whole {
                                    views: [Face::RightInside, Face::LeftOutside].into_iter().map(View::Face).collect(),
                                    overview: false,
                                },
                                ..PanelView::default()
                            },
                        },
                        ..Page::titled("Panel +CP1 walls").unwrap()
                    },
                    index: index + 3,
                },
                Op::CreateDevice {
                    id: device,
                    device: Device {
                        datasheet: Box::new(Datasheet {
                            // A size from a front view: no depth.
                            size: Some(ecad_model::objects::panel::DeviceSize::new(45.0, 90.0, None)),
                            shape: None,
                            mounting: Some(Mounting::Door),
                            rail_at: Some(Mm(35.0)),
                            cut_out: Some(CutOutShape::Round { diameter: Mm(22.5) }),
                            behind: Some(Mm(48.0)),
                            pitch: None,
                            power: Default::default(),
                        }),
                        ..Device::default()
                    },
                },
                Op::LinkRepresentation {
                    id: fp,
                    rep: Representation {
                        texts: Default::default(),
                        description: None,
                        subject: Subject::Device(device),
                        page,
                        form: Form::Footprint(PanelPlacement {
                            face: Face::Plate,
                            at: FacePt::new(100.0, 600.0),
                            turn: QuarterTurn::R90,
                            rail: Some(rail),
                            plate: None,
                            in_3d: Some(Box::new(DeviceIn3d {
                                face: Face::Plate,
                                at: FacePt::new(110.0, 596.5),
                                turn: QuarterTurn::R0,
                                part_no: Some("CON-45-A".parse().unwrap()),
                                shape: Some(ShapeIn3d {
                                    size: ecad_model::objects::panel::DeviceSize::new(45.0, 98.0, Some(75.0)),
                                    front: Mm(82.5),
                                    picture: Picture { view, fits: Size2::new(45.0, 90.0) },
                                    from_left: Some(Picture { view, fits: Size2::new(75.0, 45.0) }),
                                }),
                            })),
                        }),
                        role: Role::Footprint,
                        items: Vec::new(),
                        connection_points: Default::default(),
                        locked: false,
                        draws: Default::default(),
                    },
                },
            ],
        ]
        .concat(),
    )
    .unwrap();
    let path = written(&dir, &l);

    let log = run(&[path.to_str().unwrap(), "log", "main", "--last", "1"]).unwrap();
    for want in ["CreateEnclosure", "CreatePanelItem", "LinkRepresentation", "footprint"] {
        assert!(log.contains(want), "{want} in the readable log: {log}");
    }
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in [
        "CreateEnclosure",
        "\"plate\":{\"height\":730,\"width\":530}",
        "panel_layout",
        "\"scale\":\"1:4\"",
        "CreatePanelItem",
        "\"profile\":\"ts35x7.5\"",
        "\"datasheet\"",
        "\"mounting\":\"door\"",
        "\"rail_at\":35",
        // The device's size from a front view: keys are sorted, so a depth would come first.
        "\"size\":{\"height\":90,\"width\":45}",
        "\"footprint\":{\"at\"",
        "\"turn\":\"90\"",
        "\"note\":\"Motor starters\"",
        // What 3D last said, by name.
        "\"in_3d\":{\"at\":{\"x\":110,\"y\":596.5}",
        "\"front\":82.5",
        "\"part_no\":\"CON-45-A\"",
        "\"from_left\":{\"fits\":{\"height\":45,\"width\":75},\"view\":\"",
        "\"picture\":{\"fits\":{\"height\":90,\"width\":45},\"view\":\"",
        "\"link\":\"detached\"",
        "\"left_out\":[{\"name\":\"Earth bar\",\"why\":\"no_device\"}]",
        "\"device_detail\":\"off\"",
        "\"shows\":{\"part\":{\"crop\":{\"rail\"",
        // The gland plate, and the hole that names it.
        "\"fitted_plate\":{\"at\":{\"x\":150,\"y\":100},\"size\":{\"height\":100,\"width\":200},\"use\":\"gland\"}",
        &format!("\"plate\":\"{}\"", gland.hex()),
        // The plate's own page and the corner it is measured from.
        &format!("\"shows\":{{\"plate\":\"{}\"}}", gland.hex()),
        "\"holes_from\":\"top-left\"",
        // A page of two walls.
        "\"shows\":{\"whole\":{\"views\":[\"right-inside\",\"left-outside\"]}}",
        // The page's labels: the rule for each, and the one dragged.
        "\"bom_ref\":\"balloon\"",
        "\"by_hand\":{\"x\":12,\"y\":-8}",
        // How a cut-out looks on it.
        &format!("\"panel_looks\":{{\"{}\":{{\"fill\":{{\"own\"", hole.hex()),
        "\"dots\":{\"spacing\":1.5}",
        "\"order\":4",
        "\"crop\":{\"rail\"",
        &rail.hex(),
        "\"crop\":{\"rails\":{\"first\"",
        &rail2.hex(),
    ] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    // The part view: its media type and its text, and its bytes as they are.
    let assets = ask(s, serde_json::json!({"op": "rows", "table": "assets", "count": 10}));
    let key = assets["ok"]["rows"][0]["key"].as_str().expect("the part view").to_string();
    let readable = ask(s, serde_json::json!({"op": "row", "table": "assets", "key": key, "form": "readable"})).to_string();
    for want in ["application/vnd.ecad.part-view+json", "a device's part view"] {
        assert!(readable.contains(want), "{want} in the readable asset: {readable}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "assets", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw asset");
    let summary = ask(s, serde_json::json!({"op": "summary"}));
    assert!(summary.get("ok").is_some(), "{summary}");
}
