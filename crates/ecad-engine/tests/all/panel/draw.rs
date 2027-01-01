//! The panel layout page drawn from its records: faces with captions and overall sizes, runs, cut-outs,
//! dimensions and footprints at the page's scale; a typed size or a new scale redraws with nothing else
//! recorded; the drawing is on a locked layer and maps back to what it draws.

use crate::common::H;

use ecad_canvas::doc::EntityKind;
use ecad_engine::Mapped;
use ecad_engine::panel::draw::{LAYER, PanelObject, PanelPart, Tone, parts_on_page};
use ecad_engine::panel::views::Views;
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{
    Anchor, Axis, CutOutShape, Datasheet, Enclosure, Face, FacePt, ItemPoint, Mounting, PanelItem, PanelItemKind, PanelPlacement, QuarterTurn,
    RailProfile, Scale, Size2, Size3, TrunkingType,
};
use ecad_model::{
    Device, DeviceId, Document, EnclosureId, Form, ListTag, Location, LocationId, Op, Page, PageId, PageKind, PanelItemId, Representation,
    RepresentationId, Role, Subject,
};

const LOC: LocationId = LocationId(0x5d_10);
const ENC: EnclosureId = EnclosureId(0x5d_20);
const PAGE: PageId = PageId(0x5d_30);
const RAIL: PanelItemId = PanelItemId(0x5d_40);
const DUCT: PanelItemId = PanelItemId(0x5d_41);
const CUT: PanelItemId = PanelItemId(0x5d_42);
const DIM: PanelItemId = PanelItemId(0x5d_43);
const K1: DeviceId = DeviceId(0x5d_01);
const K2: DeviceId = DeviceId(0x5d_02);
const S1: DeviceId = DeviceId(0x5d_03);
const F1: RepresentationId = RepresentationId(0x5d_51);
const F2: RepresentationId = RepresentationId(0x5d_52);
const F3: RepresentationId = RepresentationId(0x5d_53);

fn item(face: Face, kind: PanelItemKind) -> PanelItem {
    PanelItem { enclosure: ENC, face, kind, note: None, plate: None, in_3d: None }
}

fn footprint(d: DeviceId, face: Face, at: FacePt, rail: Option<PanelItemId>) -> Representation {
    Representation {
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
    }
}

/// +CP1: a 600 × 800 enclosure (plate 530 × 730) on a 1:4 page; a rail, a duct and a fan cut-out on the plate,
/// a dimension from the door's left edge to the push button; -K1 (45 × 90, part CT-9A) on the rail, -K2 with
/// no size, -S1 (a door device with a 22.5 mm round cut-out) on the door.
fn project() -> Document {
    let mut doc = Document::default();
    doc.edit_parts(|p| {
        p.project.locations = vec![Location::new(LOC, ListTag::new("+CP1").unwrap())];
        p.enclosures.insert(ENC, Enclosure::new(LOC, Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0)));
        p.pages.insert(
            PAGE,
            Page { kind: PageKind::PanelLayout { enclosure: ENC, scale: Scale::S4, view: Default::default() }, ..Page::titled("Panel").unwrap() },
        );
        p.page_order.push(PAGE);
        let rail = PanelItemKind::Rail {
            from: FacePt::new(20.0, 600.0),
            length: Mm(500.0),
            axis: Axis::Horizontal,
            profile: RailProfile::Ts35x7_5,
            part: Default::default(),
        };
        p.panel_items.insert(RAIL, item(Face::Plate, rail));
        let duct = PanelItemKind::Trunking {
            from: FacePt::new(20.0, 500.0),
            length: Mm(490.0),
            axis: Axis::Horizontal,
            width: Mm(60.0),
            depth: Mm(80.0),
            trunking_type: TrunkingType::Slotted,
            part: Default::default(),
        };
        p.panel_items.insert(DUCT, item(Face::Plate, duct));
        let fan = PanelItemKind::CutOut { at: FacePt::new(265.0, 100.0), shape: CutOutShape::Rect { width: Mm(120.0), height: Mm(120.0) } };
        p.panel_items.insert(CUT, item(Face::Plate, fan));
        let dim = PanelItemKind::Dimension {
            a: Anchor::Face { face: Face::DoorOutside, point: ItemPoint::Left },
            b: Anchor::Footprint { rep: F3, point: ItemPoint::Centre },
            axis: Axis::Horizontal,
            offset: Mm(60.0),
        };
        p.panel_items.insert(DIM, item(Face::DoorOutside, dim));
        let dev = |size: Option<Size3>, mounting, cut_out| Device {
            location: ecad_model::document::book::Place::manual(Some(LOC)),
            datasheet: Box::new(Datasheet {
                size: size.map(|s: Size3| ecad_model::objects::panel::DeviceSize::new(s.width.0, s.height.0, Some(s.depth.0))),
                mounting: Some(mounting),
                cut_out,
                ..Datasheet::default()
            }),
            ..Device::default()
        };
        let k1 = dev(Some(Size3::new(45.0, 90.0, 75.0)), Mounting::Rail, None);
        let main = ecad_model::objects::parts::PartLine::one(Some("Maker".parse().unwrap()), Some("CT-9A".parse().unwrap()));
        p.devices.insert(K1, Device { main: Some(Box::new(main)), ..k1 });
        p.devices.insert(K2, dev(None, Mounting::Rail, None));
        p.devices.insert(S1, dev(Some(Size3::new(30.0, 30.0, 50.0)), Mounting::Door, Some(CutOutShape::Round { diameter: Mm(22.5) })));
        p.representations.insert(F1, footprint(K1, Face::Plate, FacePt::new(62.5, 600.0), Some(RAIL)));
        p.representations.insert(F2, footprint(K2, Face::Plate, FacePt::new(300.0, 300.0), None));
        p.representations.insert(F3, footprint(S1, Face::DoorOutside, FacePt::new(100.0, 400.0), None));
    });
    doc
}

fn parts(doc: &Document) -> Vec<PanelPart> {
    parts_on_page(doc, PAGE, &DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER), &Views::default(), None)
}

fn texts(parts: &[PanelPart]) -> Vec<String> {
    parts
        .iter()
        .filter_map(|p| match &p.kind {
            EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect()
}

/// The width of what `of` draws as its first closed outline, drawing units.
fn width_of(parts: &[PanelPart], of: PanelObject) -> f64 {
    parts
        .iter()
        .filter(|p| p.of == of)
        .find_map(|p| match &p.kind {
            EntityKind::LwPolyline(pl) => {
                let xs: Vec<f64> = pl.vertices.iter().map(|v| v.p.x).collect();
                Some(xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min))
            }
            _ => None,
        })
        .unwrap_or(0.0)
}

#[test]
fn the_page_draws_faces_runs_cut_outs_dimensions_and_footprints() {
    let doc = project();
    let p = parts(&doc);
    let t = texts(&p);
    for want in ["Mounting plate 530 \u{d7} 730", "Door (outside) 600 \u{d7} 800", "530", "730", "600", "800", "60\u{d7}80", "size?", "100"] {
        assert!(t.iter().any(|x| x == want), "{want} not drawn: {t:?}");
    }
    assert!(!t.iter().any(|x| x == "CT-9A"), "-K1's part number is on the BOM, not on the panel: {t:?}");
    for of in [
        PanelObject::Face(ENC, Face::Plate),
        PanelObject::Face(ENC, Face::DoorOutside),
        PanelObject::Item(RAIL),
        PanelObject::Item(DUCT),
        PanelObject::Item(CUT),
        PanelObject::Item(DIM),
        PanelObject::Footprint(F1),
        PanelObject::Footprint(F2),
        PanelObject::Footprint(F3),
    ] {
        assert!(p.iter().any(|x| x.of == of), "{of:?} not drawn");
    }
    // The plate is 530 mm wide at 1:4 on paper, -K1 45 mm.
    assert!((width_of(&p, PanelObject::Face(ENC, Face::Plate)) - 530.0 / 4.0).abs() < 1e-9);
    assert!((width_of(&p, PanelObject::Footprint(F1)) - 45.0 / 4.0).abs() < 1e-9);
    // A rail's centre line is dash-dot, a cut-out dashed; the duct is hatched.
    assert!(p.iter().any(|x| x.of == PanelObject::Item(RAIL) && x.linetype == ecad_model::palette::line::DASHDOT));
    assert!(p.iter().any(|x| x.of == PanelObject::Item(CUT) && x.linetype == ecad_model::palette::line::DASHED));
    assert!(p.iter().filter(|x| x.of == PanelObject::Item(DUCT) && matches!(x.kind, EntityKind::Line(_))).count() > 5, "hatch");
    // The footprint with no size is dashed in the missing-data colour.
    assert!(p.iter().any(|x| x.of == PanelObject::Footprint(F2) && x.linetype == ecad_model::palette::line::DASHED && x.tone == Tone::Missing));
    // The door device's cut-out is a dashed circle under it.
    assert!(
        p.iter().any(|x| x.of == PanelObject::Footprint(F3)
            && x.linetype == ecad_model::palette::line::DASHED
            && matches!(x.kind, EntityKind::Circle(_)))
    );
    // Nothing is in the orphan colour while every anchor is there.
    assert!(p.iter().all(|x| x.tone != Tone::Orphan));
}

/// Words typed over a dimension are printed on its line in place of the length, take no margin, and cleared give it back.
#[test]
fn a_dimension_prints_the_words_typed_over_it() {
    let mut doc = project();
    let box_of = |doc: &Document| width_of(&parts(doc), PanelObject::Face(ENC, Face::Plate));
    let drawn = |doc: &Document| -> Vec<String> {
        let p: Vec<_> = parts(doc).into_iter().filter(|x| x.of == PanelObject::Item(DIM)).collect();
        texts(&p)
    };
    assert_eq!(drawn(&doc), ["100"]);
    let (before, all) = (box_of(&doc), texts(&parts(&doc)).len());
    doc.edit_parts(|p| {
        if let Some(d) = p.panel_items.get_mut(&DIM) {
            d.note = "100 to the hinge".parse().ok();
        }
    });
    assert_eq!(drawn(&doc), ["100 to the hinge"]);
    assert_eq!(box_of(&doc), before);
    assert_eq!(texts(&parts(&doc)).len(), all, "printed once, on the line: no note beside the view");
}

#[test]
fn a_typed_size_and_a_new_scale_redraw_and_a_lost_anchor_shows_a_question_mark() {
    let mut doc = project();
    doc.edit_parts(|p| {
        if let Some(d) = p.devices.get_mut(&K1) {
            d.datasheet.size = Some(ecad_model::objects::panel::DeviceSize::new(90.0, 90.0, Some(75.0)));
        }
    });
    assert!((width_of(&parts(&doc), PanelObject::Footprint(F1)) - 90.0 / 4.0).abs() < 1e-9);
    doc.edit_parts(|p| {
        if let Some(x) = p.pages.get_mut(&PAGE) {
            x.kind = PageKind::PanelLayout { enclosure: ENC, scale: Scale::S5, view: Default::default() };
        }
    });
    let p = parts(&doc);
    assert!((width_of(&p, PanelObject::Face(ENC, Face::Plate)) - 530.0 / 5.0).abs() < 1e-9);
    assert!((width_of(&p, PanelObject::Footprint(F1)) - 90.0 / 5.0).abs() < 1e-9);
    doc.edit_parts(|p| {
        p.representations.remove(&F3);
    });
    let p = parts(&doc);
    let dim: Vec<&PanelPart> = p.iter().filter(|x| x.of == PanelObject::Item(DIM)).collect();
    assert_eq!(dim.len(), 1, "{dim:?}");
    assert_eq!(dim[0].tone, Tone::Orphan);
    assert_eq!(texts(&p).iter().filter(|t| *t == "?").count(), 1);
}

/// Through the engine: the drawing is on the locked layer, each part maps to what it draws, a go-to from a
/// Checks row finds a footprint's outline and an enclosure's faces, and a size typed on the device records
/// only its `ModifyDevice`.
#[test]
fn the_projected_page_maps_its_parts_and_redraws_from_the_device() {
    let mut h = H::new(0x5d_01);
    let doc = project();
    let now = h.doc();
    let project = ecad_model::Project { locations: doc.project().locations.clone(), ..now.project().clone() };
    let mut ops = Op::of_project(now.project(), &project);
    ops.push(Op::CreateEnclosure { id: ENC, enclosure: doc.enclosures()[&ENC].clone() });
    ops.push(Op::AddPage { id: PAGE, page: doc.pages()[&PAGE].clone(), index: now.page_order().len() });
    for (id, it) in doc.panel_items() {
        ops.push(Op::CreatePanelItem { id: *id, item: it.clone() });
    }
    for (id, d) in doc.devices() {
        ops.push(Op::CreateDevice { id: *id, device: d.clone() });
    }
    for (id, r) in doc.representations() {
        ops.push(Op::LinkRepresentation { id: *id, rep: r.clone() });
    }
    h.project.apply_ops(&mut h.s, "Panel", ops).unwrap();
    h.activate(PAGE);
    let handles = h.p(|p| ecad_engine::checks::handles_of(p, PAGE, ecad_electrical::checks::Object::Device(K1)));
    assert!(!handles.is_empty());
    for x in &handles {
        assert_eq!(h.mapped(PAGE, *x), Some(Mapped::Panel(PanelObject::Footprint(F1))));
    }
    let on_layer = h.pv(|p, pg| pg.entities_of(p, PAGE)).iter().filter(|e| e.common.layer == LAYER).count();
    assert!(on_layer > 20, "{on_layer}");
    let enc = h.p(|p| ecad_engine::checks::handles_of(p, PAGE, ecad_electrical::checks::Object::Enclosure(ENC)));
    assert!(!enc.is_empty());
    // A typed size: one ModifyDevice, and the outline redraws.
    let before = h.doc().devices()[&K1].clone();
    let after = Device {
        datasheet: Box::new(Datasheet {
            size: Some(ecad_model::objects::panel::DeviceSize::new(90.0, 90.0, Some(75.0))),
            ..(*before.datasheet).clone()
        }),
        ..before.clone()
    };
    let head = h.head();
    h.project.apply_ops(&mut h.s, "Size", vec![Op::ModifyDevice { id: K1, before, after }]).unwrap();
    assert_eq!(h.head(), head + 1);
    let widths: Vec<f64> = h
        .pv(|p, pg| pg.entities_of(p, PAGE))
        .iter()
        .filter(|e| e.common.layer == LAYER)
        .filter_map(|e| match &e.kind {
            EntityKind::LwPolyline(pl) => {
                let xs: Vec<f64> = pl.vertices.iter().map(|v| v.p.x).collect();
                Some(xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min))
            }
            _ => None,
        })
        .collect();
    assert!(widths.iter().any(|w| (w - 90.0 / 4.0).abs() < 1e-9), "{widths:?}");
}

/// A plate that fills a 1:5 page's height (with room for its caption) keeps its caption and overall dimensions in
/// the drawing area, above the title block's keep-out.
#[test]
fn a_full_height_plate_keeps_its_caption_out_of_the_title_block() {
    use ecad_model::document::sheet::{keep_out, margins_of, sheet_of};
    let mut doc = project();
    let spec = sheet_of(&doc, PAGE);
    let m = margins_of(&doc, PAGE);
    let bottom = m.bottom + keep_out(&doc, PAGE);
    let top = f64::from(spec.height) - m.top;
    // As tall as the drawing area takes at 1:5 once the caption's room is kept.
    let plate_h = (top - bottom - ecad_electrical::panel::layout::BELOW_FACES - 1.0) * 5.0;
    doc.edit_parts(|p| {
        let e = p.enclosures.get_mut(&ENC).unwrap();
        e.plate = Size2::new(530.0, plate_h);
        e.size = Size3::new(600.0, plate_h + 70.0, 250.0);
        e.door = None;
        p.pages.get_mut(&PAGE).unwrap().kind = PageKind::PanelLayout { enclosure: ENC, scale: Scale::S5, view: Default::default() };
    });
    let enc = doc.enclosures()[&ENC].clone();
    assert!(ecad_electrical::panel::layout::layout(&doc, PAGE, &enc).unwrap().fits, "it fits at 1:5");
    let p = parts(&doc);
    let face_texts: Vec<(String, f64)> = p
        .iter()
        .filter(|x| matches!(x.of, PanelObject::Face(..)))
        .filter_map(|x| match &x.kind {
            EntityKind::Text(t) => Some((t.value.clone(), t.align_pt.unwrap_or(t.insert).y.min(t.insert.y) - t.height)),
            _ => None,
        })
        .collect();
    assert!(face_texts.iter().any(|(v, _)| v.starts_with("Mounting plate")), "{face_texts:?}");
    for (v, low) in &face_texts {
        assert!(*low >= bottom - 1e-6, "`{v}` reaches {low:.1}, below the drawing area's bottom {bottom:.1}");
    }
}

/// A device with no size is drawn dashed at the placeholder size and marked `size?`; while the page has one, a line
/// under the plate's caption says what that means. Once every placed device has its size the line goes.
#[test]
fn a_legend_explains_the_boxes_with_no_size_while_there_are_any() {
    let legend = |t: &[String]| t.iter().any(|x| x.starts_with("Dashed, size?: no size yet, drawn 45 \u{d7} 90."));
    let mut doc = project();
    assert!(legend(&texts(&parts(&doc))), "a box with no size: the legend says what it is");
    doc.edit_parts(|p| {
        for d in p.devices.values_mut() {
            if d.datasheet.size.is_none() {
                d.datasheet.size = Some(ecad_model::objects::panel::DeviceSize::new(22.0, 45.0, Some(60.0)));
            }
        }
    });
    assert!(!legend(&texts(&parts(&doc))), "every box has its size: no legend");
}
