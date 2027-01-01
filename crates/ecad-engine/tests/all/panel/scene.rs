//! A made-up panel from 3D: devices with their pictures overlapping, turned, off their rail's centre and on the door, beside
//! ones laid out by hand, without a size and with a picture that cannot be used.

use std::collections::BTreeMap;

use ecad_electrical::panel::part_view::PartView;
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::in_3d::{DeviceIn3d, DrawingFingerprint, EnclosureIn3d, LinkTo3d, PART_VIEW_MEDIA, Picture, ShapeIn3d, SheetIn3d};
use ecad_model::objects::panel::{
    Axis, CutOutShape, Datasheet, DeviceSize, Enclosure, Face, FacePt, Mounting, PanelItem, PanelItemKind, PanelPlacement, QuarterTurn, RailProfile,
    Scale, Size2, Size3, TrunkingType,
};
use ecad_model::objects::underlay::{Asset, AssetHash};
use ecad_model::{
    Device, DeviceId, Document, EnclosureId, Form, ListTag, Location, LocationId, Op, Page, PageId, PageKind, PanelItemId, Representation,
    RepresentationId, Role, Subject,
};
use serde_json::{Value, json};

pub(crate) const LOC: LocationId = LocationId(0x3d_10);
pub(crate) const ENC: EnclosureId = EnclosureId(0x3d_20);
pub(crate) const PAGE: PageId = PageId(0x3d_30);
pub(crate) const RAIL: PanelItemId = PanelItemId(0x3d_40);
pub(crate) const DUCT: PanelItemId = PanelItemId(0x3d_41);
/// A cut-out under -Q1.
pub(crate) const FAN: PanelItemId = PanelItemId(0x3d_42);

/// A device of the scene: its number, tag, size and depth, where it stands and its picture.
pub(crate) struct Stands {
    pub(crate) n: u128,
    pub(crate) tag: &'static str,
    pub(crate) size: Option<[f64; 3]>,
    pub(crate) face: Face,
    pub(crate) at: [f64; 2],
    pub(crate) turn: QuarterTurn,
    pub(crate) view: Option<Value>,
    pub(crate) front: f64,
}

pub(crate) fn device(n: u128) -> DeviceId {
    DeviceId(0x3d_1000 + n)
}

pub(crate) fn rep(n: u128) -> RepresentationId {
    RepresentationId(0x3d_2000 + n)
}

/// 45 × 90: a body with a rounded top, two rows of screws, and a lever whose lines are no way round alike.
pub(crate) fn contactor() -> Value {
    let screws = |y: i32| [900, 2250, 3600].map(|x| json!({"circle": [x, y, 300]}));
    let mut lines: Vec<Value> = screws(700).into_iter().chain(screws(8300)).collect();
    lines.push(json!({"line": [0, 1500, 4500, 1500]}));
    lines.push(json!({"line": [0, 7500, 4500, 7500]}));
    lines.push(json!({"path": [[500, 3000], [2500, 3000], [2500, 4000], [500, 4000], [500, 3000]]}));
    lines.push(json!({"arc": [3000, 5000, 3500, 5500, 4000, 5000]}));
    json!({"size": [4500, 9000], "lines": lines, "outline": [{"holes": [],
        "outer": {"path": [[0, 0], [4500, 0], [4500, 8500, 4354, 8854], [4000, 9000], [500, 9000, 146, 8854], [0, 8500]]}}]})
}

/// `w` × `h` with a border line and a cross on it.
pub(crate) fn block(w: i32, h: i32) -> Value {
    json!({"size": [w, h], "lines": [{"line": [0, 0, w, h]}, {"line": [0, h, w, 0]}],
        "outline": [{"holes": [], "outer": {"path": [[0, 0], [w, 0], [w, h], [0, h]]}}]})
}

/// A ring 70 across with a hole 40 across, through which one sees what is behind.
pub(crate) fn ring() -> Value {
    json!({"size": [7000, 7000], "lines": [{"circle": [3500, 3500, 3000]}],
        "outline": [{"holes": [{"circle": [3500, 3500, 2000]}], "outer": {"circle": [3500, 3500, 3500]}}]})
}

fn sheet(w: i32, h: i32, hole: [i32; 3]) -> Value {
    json!({"size": [w, h], "lines": [], "outline": [{"holes": [{"circle": hole}], "outer": {"path": [[0, 0], [w, 0], [w, h], [0, h]]}}]})
}

pub(crate) fn stands() -> Vec<Stands> {
    let on = |n, tag, size: [f64; 3], at, view, front| Stands { n, tag, size: Some(size), face: Face::Plate, at, turn: QuarterTurn::R0, view, front };
    vec![
        // On the rail, 8 mm above its centre.
        on(1, "-K1", [45.0, 90.0, 75.0], [70.0, 608.0], Some(contactor()), 82.0),
        Stands { turn: QuarterTurn::R90, ..on(2, "-K2", [45.0, 90.0, 75.0], [150.0, 600.0], Some(contactor()), 82.0) },
        // A deep block with a ring and a small part before it.
        on(3, "-Q1", [140.0, 160.0, 60.0], [140.0, 260.0], Some(block(14000, 16000)), 60.0),
        on(4, "-T1", [70.0, 70.0, 30.0], [110.0, 290.0], Some(ring()), 95.0),
        on(5, "-F1", [30.0, 60.0, 20.0], [205.0, 215.0], Some(block(3000, 6000)), 110.0),
        // Laid out by hand, one before the other.
        on(6, "-G1", [90.0, 110.0, 50.0], [330.0, 270.0], None, 0.0),
        on(7, "-G2", [50.0, 50.0, 80.0], [385.0, 310.0], None, 0.0),
        Stands { size: None, ..on(8, "-X9", [0.0; 3], [460.0, 160.0], None, 0.0) },
        // Of another size than its picture was made for.
        on(9, "-K9", [45.0, 100.0, 75.0], [300.0, 600.0], Some(contactor()), 82.0),
        Stands { face: Face::DoorOutside, ..on(10, "-S1", [70.0, 70.0, 60.0], [150.0, 560.0], Some(ring()), 25.0) },
        Stands { face: Face::DoorOutside, ..on(11, "-S2", [30.0, 30.0, 50.0], [300.0, 560.0], None, 0.0) },
    ]
}

/// The view `v` as the project's file keeps it, by its name.
pub(crate) fn kept(v: &Value) -> (AssetHash, Asset) {
    let text = PartView::read(&v.to_string()).unwrap().canonical();
    let name = PartView::read(&text).unwrap().name();
    (name, Asset { media: PART_VIEW_MEDIA.into(), bytes: text.into_bytes().into() })
}

/// The project at 1:`scale` and the views its file keeps.
pub(crate) fn scene(scale: Scale) -> (Document, BTreeMap<AssetHash, Asset>) {
    let mut views = BTreeMap::new();
    let mut keep = |v: &Value| {
        let (hash, asset) = kept(v);
        views.insert(hash, asset);
        hash
    };
    let mut doc = Document::default();
    let (plate, door) = (keep(&sheet(53000, 73000, [48000, 68000, 1500])), keep(&sheet(60000, 80000, [45000, 20000, 4000])));
    let devices = stands();
    let pictures: Vec<Option<AssetHash>> = devices.iter().map(|d| d.view.as_ref().map(&mut keep)).collect();
    doc.edit_parts(|p| {
        p.project.locations = vec![Location::new(LOC, ListTag::new("+CP1").unwrap())];
        let mut enc = Enclosure::new(LOC, Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0));
        enc.in_3d = Some(Box::new(EnclosureIn3d {
            link: LinkTo3d::default(),
            taken: DrawingFingerprint(AssetHash([3; 32])),
            size: Size3::new(600.0, 800.0, 250.0),
            plate: SheetIn3d { size: Size2::new(530.0, 730.0), view: plate },
            door: Some(SheetIn3d { size: Size2::new(600.0, 800.0), view: door }),
            room: None,
            left_out: Vec::new(),
        }));
        p.enclosures.insert(ENC, enc);
        let kind = PageKind::PanelLayout { enclosure: ENC, scale, view: Default::default() };
        p.pages.insert(PAGE, Page { kind, ..Page::titled("Panel from 3D").unwrap() });
        p.page_order.push(PAGE);
        let mut item =
            |id, kind| p.panel_items.insert(id, PanelItem { enclosure: ENC, face: Face::Plate, kind, note: None, plate: None, in_3d: None });
        let from = FacePt::new(20.0, 600.0);
        item(RAIL, PanelItemKind::Rail { from, length: Mm(490.0), axis: Axis::Horizontal, profile: RailProfile::Ts35x7_5, part: Default::default() });
        let (width, depth, trunking_type) = (Mm(60.0), Mm(80.0), TrunkingType::Slotted);
        let from = FacePt::new(20.0, 440.0);
        let axis = Axis::Horizontal;
        item(DUCT, PanelItemKind::Trunking { from, length: Mm(490.0), axis, width, depth, trunking_type, part: Default::default() });
        item(FAN, PanelItemKind::CutOut { at: FacePt::new(160.0, 220.0), shape: CutOutShape::Rect { width: Mm(60.0), height: Mm(40.0) } });
        for (d, view) in devices.iter().zip(pictures) {
            let size = d.size.map(|[w, h, t]| DeviceSize::new(w, h, Some(t)));
            let door = d.face == Face::DoorOutside;
            let sheet = Datasheet {
                size,
                mounting: Some(if door { Mounting::Door } else { Mounting::Rail }),
                cut_out: door.then_some(CutOutShape::Round { diameter: Mm(22.5) }),
                ..Datasheet::default()
            };
            let made = Device { location: ecad_model::document::book::Place::manual(Some(LOC)), datasheet: Box::new(sheet), ..Device::default() };
            p.devices.insert(device(d.n), made.with_tag(Some(d.tag), ecad_model::naming::tag::TagState::Fixed));
            let at = FacePt::new(d.at[0], d.at[1]);
            let in_3d = view.map(|view| {
                // -K9's picture was made when it was 90 high.
                let [w, h, t] = if d.n == 9 { [45.0, 90.0, 75.0] } else { d.size.unwrap() };
                let picture = Picture { view, fits: Size2::new(w, h) };
                let size = DeviceSize::new(w, h, Some(t));
                Box::new(DeviceIn3d {
                    face: d.face,
                    at,
                    turn: d.turn,
                    part_no: None,
                    shape: Some(ShapeIn3d { size, front: Mm(d.front), picture, from_left: None }),
                })
            });
            let rail = matches!(d.n, 1 | 2 | 9).then_some(RAIL);
            let place = PanelPlacement { face: d.face, at, turn: d.turn, rail, plate: None, in_3d };
            let footprint = Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Device(device(d.n)),
                page: PAGE,
                form: Form::Footprint(place),
                role: Role::Footprint,
                items: Vec::new(),
                connection_points: Default::default(),
                locked: false,
                draws: Default::default(),
            };
            p.representations.insert(rep(d.n), footprint);
        }
    });
    (doc, views)
}

/// What makes the scene in the project `now` is.
pub(crate) fn ops(now: &Document, doc: &Document) -> Vec<Op> {
    let project = ecad_model::Project { locations: doc.project().locations.clone(), ..now.project().clone() };
    let mut ops = Op::of_project(now.project(), &project);
    ops.push(Op::CreateEnclosure { id: ENC, enclosure: doc.enclosures()[&ENC].clone() });
    ops.push(Op::AddPage { id: PAGE, page: doc.pages()[&PAGE].clone(), index: now.page_order().len() });
    ops.extend(doc.panel_items().iter().map(|(id, it)| Op::CreatePanelItem { id: *id, item: it.clone() }));
    ops.extend(doc.devices().iter().map(|(id, d)| Op::CreateDevice { id: *id, device: d.clone() }));
    ops.extend(doc.representations().iter().map(|(id, r)| Op::LinkRepresentation { id: *id, rep: r.clone() }));
    ops
}
