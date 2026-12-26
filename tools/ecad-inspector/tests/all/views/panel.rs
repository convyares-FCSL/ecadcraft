//! An enclosure, its panel items (one with a note), its panel layout page, a rail's detail page with labels of its own and a page of a band of two rails, a device's datasheet values and its footprint are shown
//! in the Readable view of their transactions, the Raw view is the stored bytes, and the snapshot holding them
//! (their own `model:enclosure:` and `model:panel_item:` chunks) reads back.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{
    Axis, CutOutShape, Datasheet, Enclosure, Face, FacePt, Mounting, PanelItem, PanelItemKind, PanelPlacement, QuarterTurn, RailProfile, Scale,
    Size2, Size3,
};
use ecad_model::objects::panel_labels::{LabelKey, LabelLook, LabelPlace, LabelShows, Labelled, Offset, PanelLabels};
use ecad_model::{
    Author, Device, DeviceId, EnclosureId, Form, IdAllocator, ListCode, Location, LocationId, Op, Page, PageId, PageKind, PanelItemId,
    Representation, RepresentationId, Role, Subject,
};

use crate::common::*;

#[test]
fn panel_records_are_shown_raw_and_readable() {
    let dir = TempDir::new("panel-records");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x9a10);
    let (loc, e, page, rail, device, fp): (LocationId, EnclosureId, PageId, PanelItemId, DeviceId, RepresentationId) =
        (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    let detail: PageId = ids.fresh();
    let (rail2, band): (PanelItemId, PageId) = (ids.fresh(), ids.fresh());
    let before = l.document().project().clone();
    let mut after = before.clone();
    after.locations.push(Location::new(loc, ListCode::new("+CP1").unwrap()));
    let index = l.document().page_order().len();
    let mut labels = PanelLabels { bom_ref: Some(LabelLook::Balloon), ..PanelLabels::default() };
    let dragged = LabelPlace::ByHand(Offset { x: Mm(12.0), y: Mm(-8.0) });
    labels.set(LabelKey { of: Labelled::Footprint(fp), shows: LabelShows::Tag }, Some((LabelLook::Leader, dragged)));
    l.commit(
        Author::User,
        "panel",
        [
            Op::of_project(&before, &after),
            vec![
                Op::CreateEnclosure { id: e, enclosure: Enclosure::new(loc, Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0)) },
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
                    },
                },
                Op::AddPage {
                    id: detail,
                    page: Page {
                        kind: PageKind::PanelLayout {
                            enclosure: e,
                            scale: Scale::S2,
                            view: ecad_model::objects::panel::PanelView {
                                faces: ecad_model::objects::panel::ViewFaces::Plate,
                                crop: ecad_model::objects::panel::Crop::Rail(rail),
                                ..Default::default()
                            },
                        },
                        panel_labels: labels,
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
                    },
                },
                // A page of the band holding both rails.
                Op::AddPage {
                    id: band,
                    page: Page {
                        kind: PageKind::PanelLayout {
                            enclosure: e,
                            scale: Scale::S2,
                            view: ecad_model::objects::panel::PanelView {
                                faces: ecad_model::objects::panel::ViewFaces::Plate,
                                crop: ecad_model::objects::panel::Crop::Rails { first: rail, last: rail2 },
                                ..Default::default()
                            },
                        },
                        ..Page::titled("Panel +CP1 rails 1, 2").unwrap()
                    },
                    index: index + 2,
                },
                Op::CreateDevice {
                    id: device,
                    device: Device {
                        datasheet: Box::new(Datasheet {
                            // A size from a front view: no depth.
                            size: Some(ecad_model::objects::panel::DeviceSize::new(45.0, 90.0, None)),
                            mounting: Some(Mounting::Door),
                            cut_out: Some(CutOutShape::Round { diameter: Mm(22.5) }),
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
                        }),
                        role: Role::Footprint,
                        items: Vec::new(),
                        connection_points: Default::default(),
                        locked: false,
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
        // The device's size from a front view: keys are sorted, so a depth would come first.
        "\"size\":{\"height\":90,\"width\":45}",
        "\"footprint\":{\"at\"",
        "\"turn\":\"90\"",
        "\"note\":\"Motor starters\"",
        "\"faces\":\"plate\"",
        // The page's labels: the rule for each, and the one dragged.
        "\"bom_ref\":\"balloon\"",
        "\"by_hand\":{\"x\":12,\"y\":-8}",
        "\"crop\":{\"rail\"",
        &rail.hex(),
        "\"crop\":{\"rails\":{\"first\"",
        &rail2.hex(),
    ] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    let summary = ask(s, serde_json::json!({"op": "summary"}));
    assert!(summary.get("ok").is_some(), "{summary}");
}
