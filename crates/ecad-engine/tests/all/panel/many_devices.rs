//! A panel with many devices: the work of drawing its page grows with the devices on it, not with their square.

use std::collections::BTreeMap;

use super::scene::{ENC, LOC, PAGE, contactor, device, kept, rep};
use ecad_canvas::doc::PictureFiles;
use ecad_engine::panel::draw::{PanelPart, parts_on_page};
use ecad_engine::panel::views::Views;
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::in_3d::{DeviceIn3d, Picture, ShapeIn3d};
use ecad_model::objects::panel::{
    Axis, Datasheet, DeviceSize, Enclosure, Face, FacePt, Mounting, PanelItem, PanelItemKind, PanelPlacement, QuarterTurn, RailProfile, Scale, Size2,
    Size3, TrunkingStyle,
};
use ecad_model::objects::panel_labels::{LabelKey, LabelLook, LabelPlace, LabelShows, Labelled, Offset};
use ecad_model::{Device, Document, Form, ListCode, Location, Page, PageKind, PanelItemId, Representation, Role, Subject};
use serde_json::{Value, json};

/// Devices in a row.
const ACROSS: u32 = 10;

/// 45 × 90 with a line every 2 mm: no tag has room on it.
fn busy() -> Value {
    let lines: Vec<Value> = (1..45).map(|i| json!({"line": [0, i * 200, 4500, i * 200]})).collect();
    json!({"size": [4500, 9000], "lines": lines, "outline": [{"holes": [], "outer": {"path": [[0, 0], [4500, 0], [4500, 9000], [0, 9000]]}}]})
}

/// `rows` rows of devices on rails with trunking between them: with a busy picture, with one that has room for a tag, a rectangle, and
/// one before its neighbour; some tags placed by hand.
fn panel(rows: u32, scale: Scale) -> (Document, PictureFiles) {
    let pictures = [Some(kept(&busy())), Some(kept(&contactor())), None, Some(kept(&contactor()))];
    let files = pictures.iter().flatten().map(|(h, a)| (h.0, a.bytes.clone())).collect::<BTreeMap<_, _>>();
    let (wide, high) = (f64::from(ACROSS) * 50.0 + 60.0, f64::from(rows) * 170.0 + 80.0);
    let mut doc = Document::default();
    doc.edit_parts(|p| {
        p.project.locations = vec![Location::new(LOC, ListCode::new("+CP1").unwrap())];
        p.enclosures.insert(ENC, Enclosure::new(LOC, Size3::new(wide + 70.0, high + 70.0, 250.0), Size2::new(wide, high)));
        let mut page = Page { kind: PageKind::PanelLayout { enclosure: ENC, scale, view: Default::default() }, ..Page::titled("Panel").unwrap() };
        for row in 0..rows {
            let level = 125.0 + f64::from(row) * 170.0;
            let mut item = |id: u32, kind| {
                p.panel_items.insert(
                    PanelItemId(0x3d_8000 + u128::from(id)),
                    PanelItem { enclosure: ENC, face: Face::Plate, kind, note: None, plate: None, in_3d: None },
                )
            };
            let (length, axis) = (Mm(wide - 40.0), Axis::Horizontal);
            let from = FacePt::new(20.0, level);
            item(2 * row, PanelItemKind::Rail { from, length, axis, profile: RailProfile::Ts35x7_5, part: Default::default() });
            let (from, width, depth) = (FacePt::new(20.0, level - 85.0), Mm(40.0), Mm(80.0));
            let style = TrunkingStyle::Slotted;
            item(2 * row + 1, PanelItemKind::Trunking { from, length, axis, width, depth, style, part: Default::default() });
            for col in 0..ACROSS {
                let n = u128::from(row * ACROSS + col);
                let which = (col % 4) as usize;
                let datasheet =
                    Datasheet { size: Some(DeviceSize::new(45.0, 90.0, Some(75.0))), mounting: Some(Mounting::Rail), ..Datasheet::default() };
                let made =
                    Device { location: ecad_model::document::book::Place::manual(Some(LOC)), datasheet: Box::new(datasheet), ..Device::default() };
                p.devices.insert(device(n), made.with_tag(Some(&format!("-K{n}")), ecad_model::naming::tag::TagState::Fixed));
                let at = FacePt::new(55.0 + f64::from(col) * 50.0 - if which == 3 { 20.0 } else { 0.0 }, level);
                let shape = pictures[which].as_ref().map(|(view, _)| ShapeIn3d {
                    size: DeviceSize::new(45.0, 90.0, Some(75.0)),
                    front: Mm(if which == 3 { 95.0 } else { 82.0 }),
                    picture: Picture { view: *view, fits: Size2::new(45.0, 90.0) },
                });
                let in_3d = shape.map(|s| Box::new(DeviceIn3d { face: Face::Plate, at, turn: QuarterTurn::R0, part_no: None, shape: Some(s) }));
                let footprint = Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Device(device(n)),
                    page: PAGE,
                    form: Form::Footprint(PanelPlacement { face: Face::Plate, at, turn: QuarterTurn::R0, rail: None, plate: None, in_3d }),
                    role: Role::Footprint,
                    items: Vec::new(),
                    connection_points: Default::default(),
                    locked: false,
                };
                p.representations.insert(rep(n), footprint);
                if n % 7 == 0 {
                    let key = LabelKey { of: Labelled::Footprint(rep(n)), shows: LabelShows::Tag };
                    let place = LabelPlace::ByHand(Offset { x: Mm(4.0), y: Mm(12.0) });
                    page.panel_labels.set(key, Some((LabelLook::Inline, place)));
                }
            }
        }
        p.pages.insert(PAGE, page);
        p.page_order.push(PAGE);
    });
    (doc, files.into_iter().collect())
}

fn parts(doc: &Document, files: &PictureFiles) -> Vec<PanelPart> {
    parts_on_page(doc, PAGE, &DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER), &Views::of(doc, PAGE, files), None)
}

#[test]
fn twice_the_devices_is_about_twice_the_work() {
    for scale in [Scale::S5, Scale::S10] {
        let work = |rows: u32| {
            let (doc, files) = panel(rows, scale);
            let before = ecad_electrical::dev::boxes_compared();
            assert!(!parts(&doc, &files).is_empty());
            ecad_electrical::dev::boxes_compared() - before
        };
        // On a smaller panel most labels stand near an edge, with fewer places to try.
        let (one, two) = (work(32), work(64));
        assert!(two < one * 5 / 2, "{scale:?}: {one} comparisons for 320 devices, {two} for 640");
    }
}
