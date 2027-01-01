//! Panel layout records: enclosures, panel items, panel layout pages, footprints and datasheet values.
//! Each op is undone by its inverse, the invariants hold the records together, and every stored form is read
//! strictly.

use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{
    Anchor, Axis, CutOutShape, Datasheet, Enclosure, Face, FacePt, ItemPoint, Mounting, PanelItem, PanelItemKind, PanelPlacement, PanelView,
    PlateUse, QuarterTurn, RailProfile, Scale, Shows, Size2, Size3, TrunkingType, View, ViewSet,
};
use ecad_model::{
    Author, Device, DeviceId, DeviceType, Document, EnclosureId, Form, IdAllocator, Ledger, ListTag, Location, LocationId, Op, Page, PageId,
    PageKind, PanelItemId, Representation, RepresentationId, Role, Subject,
};

/// A project with location entries `+CP1` and `+CP2`, a schematic page and two devices.
struct Fx {
    l: Ledger,
    ids: IdAllocator,
    cp1: LocationId,
    cp2: LocationId,
    schematic: PageId,
    k1: DeviceId,
    k2: DeviceId,
}

fn fx(seed: u64) -> Fx {
    let mut ids = IdAllocator::seeded(seed);
    let mut l = Ledger::new(seed);
    let (cp1, cp2, schematic, k1, k2): (LocationId, LocationId, PageId, DeviceId, DeviceId) =
        (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    let before = l.document().project().clone();
    let mut after = before.clone();
    after.locations.push(Location::new(cp1, ListTag::new("+CP1").unwrap()));
    after.locations.push(Location::new(cp2, ListTag::new("+CP2").unwrap()));
    l.commit(
        Author::User,
        "setup",
        [
            Op::of_project(&before, &after),
            vec![
                Op::AddPage { id: schematic, page: Page::titled("1").unwrap(), index: 0 },
                Op::CreateDevice { id: k1, device: Device::default() },
                Op::CreateDevice { id: k2, device: Device::default() },
            ],
        ]
        .concat(),
    )
    .unwrap();
    Fx { l, ids, cp1, cp2, schematic, k1, k2 }
}

fn enclosure(at: LocationId) -> Enclosure {
    Enclosure::new(at, Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0))
}

fn panel_page(e: EnclosureId) -> Page {
    Page { kind: PageKind::PanelLayout { enclosure: e, scale: Scale::S4, view: Default::default() }, ..Page::titled("Panel +CP1").unwrap() }
}

fn rail(e: EnclosureId, face: Face) -> PanelItem {
    PanelItem {
        enclosure: e,
        face,
        note: None,
        kind: PanelItemKind::Rail {
            from: FacePt::new(20.0, 600.0),
            length: Mm(500.0),
            axis: Axis::Horizontal,
            profile: RailProfile::Ts35x7_5,
            part: ecad_model::objects::parts::PartLine::default(),
        },
        plate: None,
        in_3d: None,
    }
}

fn footprint(device: DeviceId, page: PageId, face: Face, rail: Option<PanelItemId>) -> Representation {
    Representation {
        texts: Default::default(),
        description: None,
        subject: Subject::Device(device),
        page,
        form: Form::Footprint(PanelPlacement { face, at: FacePt::new(100.0, 600.0), turn: QuarterTurn::R0, rail, plate: None, in_3d: None }),
        role: Role::Footprint,
        items: Vec::new(),
        connection_points: Default::default(),
        locked: false,
        draws: Default::default(),
    }
}

/// An enclosure with its page and one rail on the plate.
fn with_panel(f: &mut Fx) -> (EnclosureId, PageId, PanelItemId) {
    let (e, p, r): (EnclosureId, PageId, PanelItemId) = (f.ids.fresh(), f.ids.fresh(), f.ids.fresh());
    f.l.commit(
        Author::User,
        "panel",
        vec![
            Op::CreateEnclosure { id: e, enclosure: enclosure(f.cp1) },
            Op::AddPage { id: p, page: panel_page(e), index: 1 },
            Op::CreatePanelItem { id: r, item: rail(e, Face::Plate) },
        ],
    )
    .unwrap();
    (e, p, r)
}

fn err(l: &mut Ledger, ops: Vec<Op>) -> String {
    let before = l.document().clone();
    let e = l.commit(Author::User, "refused", ops).unwrap_err().to_string();
    assert_eq!(l.document(), &before, "a refused transaction changes nothing");
    e
}

/// Every new op applied and then its inverse leaves the document as it was, and the inverse of the inverse is
/// the op.
#[test]
fn every_panel_op_is_undone_by_its_inverse() {
    let mut f = fx(0x9a01);
    let (e, p, r) = with_panel(&mut f);
    let (t, c, d, fp): (PanelItemId, PanelItemId, PanelItemId, RepresentationId) = (f.ids.fresh(), f.ids.fresh(), f.ids.fresh(), f.ids.fresh());
    let trunking = PanelItem {
        enclosure: e,
        face: Face::Plate,
        note: None,
        kind: PanelItemKind::Trunking {
            from: FacePt::new(20.0, 500.0),
            length: Mm(640.0),
            axis: Axis::Horizontal,
            width: Mm(60.0),
            depth: Mm(80.0),
            trunking_type: TrunkingType::Slotted,
            part: ecad_model::objects::parts::PartLine::default(),
        },
        plate: None,
        in_3d: None,
    };
    let cut = PanelItem {
        enclosure: e,
        face: Face::DoorOutside,
        note: None,
        kind: PanelItemKind::CutOut { at: FacePt::new(300.0, 400.0), shape: CutOutShape::Round { diameter: Mm(22.5) } },
        plate: None,
        in_3d: None,
    };
    let dim = PanelItem {
        enclosure: e,
        face: Face::DoorOutside,
        note: None,
        kind: PanelItemKind::Dimension {
            a: Anchor::Face { face: Face::DoorOutside, point: ItemPoint::Left },
            b: Anchor::Item { item: c, point: ItemPoint::Centre },
            axis: Axis::Horizontal,
            offset: Mm(-20.0),
        },
        plate: None,
        in_3d: None,
    };
    let bigger = Enclosure { size: Size3::new(800.0, 1000.0, 300.0), ..enclosure(f.cp1) };
    let mut moved = rail(e, Face::Plate);
    if let PanelItemKind::Rail { length, .. } = &mut moved.kind {
        *length = Mm(400.0);
    }
    let fp_rep = footprint(f.k1, p, Face::Plate, Some(r));
    let page_before = f.l.document().pages()[&p].clone();
    let page_after = Page { kind: PageKind::PanelLayout { enclosure: e, scale: Scale::S5, view: Default::default() }, ..page_before.clone() };
    let device_before = f.l.document().devices()[&f.k1].clone();
    let device_after = Device {
        datasheet: Box::new(Datasheet {
            size: Some(ecad_model::objects::panel::DeviceSize::new(45.0, 90.0, Some(75.0))),
            mounting: Some(Mounting::Rail),
            ..Datasheet::default()
        }),
        ..device_before.clone()
    };
    let ops = vec![
        Op::ModifyEnclosure { id: e, before: enclosure(f.cp1), after: bigger },
        Op::CreatePanelItem { id: t, item: trunking },
        Op::CreatePanelItem { id: c, item: cut },
        Op::CreatePanelItem { id: d, item: dim },
        Op::ModifyPanelItem { id: r, before: rail(e, Face::Plate), after: moved },
        Op::LinkRepresentation { id: fp, rep: fp_rep },
        Op::ModifyPage { id: p, before: page_before, after: page_after },
        Op::ModifyDevice { id: f.k1, before: device_before, after: device_after },
    ];
    for op in ops {
        let before = f.l.document().clone();
        assert_eq!(op.inverse().inverse(), op, "{}", op.name());
        f.l.commit(Author::User, op.name(), vec![op.clone()]).unwrap();
        assert_ne!(f.l.document(), &before, "{} changes the document", op.name());
        f.l.undo(Author::User).unwrap();
        assert_eq!(f.l.document(), &before, "undoing {} restores the document", op.name());
        f.l.redo(Author::User).unwrap();
        f.l.document().check().unwrap();
        f.l.document().check_index().unwrap();
    }
    // Deleting the enclosure takes its page, items and footprints in the same transaction; one undo puts all back.
    let doc = f.l.document().clone();
    let mut ops: Vec<Op> = doc
        .representations()
        .iter()
        .filter(|(_, x)| x.role == Role::Footprint)
        .map(|(id, rep)| Op::UnlinkRepresentation { id: *id, rep: rep.clone() })
        .collect();
    ops.extend(doc.panel_items().iter().map(|(id, item)| Op::DeletePanelItem { id: *id, item: item.clone() }));
    ops.push(Op::RemovePage { id: p, page: doc.pages()[&p].clone(), index: 1 });
    ops.push(Op::DeleteEnclosure { id: e, enclosure: doc.enclosures()[&e].clone() });
    f.l.commit(Author::User, "delete enclosure", ops).unwrap();
    assert!(f.l.document().enclosures().is_empty() && f.l.document().panel_items().is_empty());
    f.l.undo(Author::User).unwrap();
    assert_eq!(f.l.document(), &doc);
}

/// A thing stands on a fitted plate of its own enclosure and face, a device on a rail names the rail alone, and a file says
/// nothing of plates where there are none.
#[test]
fn a_thing_stands_on_a_plate_of_its_own_face() {
    let mut f = fx(0x9a07);
    let (e, page, r) = with_panel(&mut f);
    let (plate, hole, fp): (PanelItemId, PanelItemId, RepresentationId) = (f.ids.fresh(), f.ids.fresh(), f.ids.fresh());
    let at = FacePt::new(100.0, 100.0);
    let kind = PanelItemKind::FittedPlate { usage: PlateUse::Gland, at, size: Size2::new(200.0, 100.0), part: Default::default() };
    let item = |face, plate, kind| PanelItem { enclosure: e, face, note: None, kind, plate, in_3d: None };
    let cut = PanelItemKind::CutOut { at, shape: CutOutShape::Round { diameter: Mm(20.0) } };
    f.l.commit(Author::User, "plate", vec![Op::CreatePanelItem { id: plate, item: item(Face::BottomOutside, None, kind.clone()) }]).unwrap();

    let make = |face, on| vec![Op::CreatePanelItem { id: hole, item: item(face, Some(on), cut.clone()) }];
    err(&mut f.l, make(Face::BottomInside, plate));
    err(&mut f.l, make(Face::Plate, r));
    let on_both = |plate| {
        let mut rep = footprint(f.k1, page, Face::Plate, Some(r));
        if let Form::Footprint(p) = &mut rep.form {
            p.plate = plate;
        }
        vec![Op::LinkRepresentation { id: fp, rep }]
    };
    err(&mut f.l, on_both(Some(plate)));
    f.l.commit(Author::User, "hole", make(Face::BottomOutside, plate)).unwrap();
    err(&mut f.l, vec![Op::DeletePanelItem { id: plate, item: item(Face::BottomOutside, None, kind.clone()) }]);

    let written = serde_json::to_value(item(Face::BottomOutside, None, kind)).unwrap();
    assert_eq!(written["kind"]["fitted_plate"]["use"], "gland", "{written}");
    assert!(written.get("plate").is_none() && serde_json::to_value(rail(e, Face::Plate)).unwrap().get("plate").is_none(), "{written}");
    let held = serde_json::to_value(&f.l.document().panel_items()[&hole]).unwrap();
    assert_eq!(serde_json::from_value::<PanelItem>(held).unwrap(), f.l.document().panel_items()[&hole]);
}

/// An enclosure names a listed location entry, one enclosure per entry, and is the size of something.
#[test]
fn an_enclosure_is_at_one_location_entry_of_its_own() {
    let mut f = fx(0x9a02);
    let (a, b): (EnclosureId, EnclosureId) = (f.ids.fresh(), f.ids.fresh());
    let missing: LocationId = f.ids.fresh();
    let e = err(&mut f.l, vec![Op::CreateEnclosure { id: a, enclosure: enclosure(missing) }]);
    assert!(e.contains("does not list"), "{e}");
    f.l.commit(Author::User, "one", vec![Op::CreateEnclosure { id: a, enclosure: enclosure(f.cp1) }]).unwrap();
    let e = err(&mut f.l, vec![Op::CreateEnclosure { id: b, enclosure: enclosure(f.cp1) }]);
    assert!(e.contains("another enclosure"), "{e}");
    f.l.commit(Author::User, "two", vec![Op::CreateEnclosure { id: b, enclosure: enclosure(f.cp2) }]).unwrap();
    let flat = Enclosure { plate: Size2::new(0.0, 730.0), ..enclosure(f.cp1) };
    let e = err(&mut f.l, vec![Op::ModifyEnclosure { id: a, before: enclosure(f.cp1), after: flat }]);
    assert!(e.contains("plate"), "{e}");
    // Removing a location entry that has an enclosure is refused while the enclosure exists.
    let before = f.l.document().project().clone();
    let mut after = before.clone();
    after.locations.retain(|x| x.id != f.cp2);
    let e = err(&mut f.l, Op::of_project(&before, &after));
    assert!(e.contains("does not list"), "{e}");
}

/// A panel layout page shows an existing enclosure, one overview per enclosure and any number of well-formed views;
/// only its scale and view may change.
#[test]
fn an_enclosure_has_one_panel_layout_overview_and_any_views() {
    let mut f = fx(0x9a03);
    let (e, p, _) = with_panel(&mut f);
    let q: PageId = f.ids.fresh();
    let msg = err(&mut f.l, vec![Op::AddPage { id: q, page: panel_page(e), index: 2 }]);
    assert!(msg.contains("more than one panel layout overview page"), "{msg}");
    // A view of one face cropped round a rail is a page of its own, and so is one of further views; one of no view is not well formed.
    let of = |view| Page { kind: PageKind::PanelLayout { enclosure: e, scale: Scale::S2, view }, ..panel_page(e) };
    let whole = |views: ViewSet| PanelView { shows: Shows::Whole { views, overview: false }, ..Default::default() };
    let msg = err(&mut f.l, vec![Op::AddPage { id: q, page: of(whole(ViewSet::default())), index: 2 }]);
    assert!(msg.contains("at least one view"), "{msg}");
    let (d, walls): (PageId, PageId) = (f.ids.fresh(), f.ids.fresh());
    let detail = of(PanelView::part(Face::Plate, ecad_model::objects::panel::Crop::Rail(PanelItemId(77))));
    let sides = of(whole([View::Face(Face::LeftOutside), View::Face(Face::RightOutside)].into_iter().collect()));
    f.l.commit(Author::User, "detail", vec![Op::AddPage { id: d, page: detail, index: 2 }, Op::AddPage { id: walls, page: sides, index: 3 }])
        .unwrap();
    let gone: EnclosureId = f.ids.fresh();
    let msg = err(&mut f.l, vec![Op::AddPage { id: q, page: panel_page(gone), index: 2 }]);
    assert!(msg.contains("missing enclosure"), "{msg}");
    // The page's enclosure is fixed; its scale is not.
    let page = f.l.document().pages()[&p].clone();
    let other = Page { kind: PageKind::PanelLayout { enclosure: gone, scale: Scale::S4, view: Default::default() }, ..page.clone() };
    let msg = err(&mut f.l, vec![Op::ModifyPage { id: p, before: page.clone(), after: other }]);
    assert!(msg.contains("kind is set when it is made"), "{msg}");
    let schematic = Page { kind: PageKind::Drawn, ..page.clone() };
    assert!(f.l.commit(Author::User, "kind", vec![Op::ModifyPage { id: p, before: page.clone(), after: schematic }]).is_err());
    let scaled = Page { kind: PageKind::PanelLayout { enclosure: e, scale: Scale::S10, view: Default::default() }, ..page.clone() };
    f.l.commit(Author::User, "scale", vec![Op::ModifyPage { id: p, before: page, after: scaled }]).unwrap();
    // An enclosure cannot go while its page or items remain.
    let doc = f.l.document().clone();
    let msg = err(&mut f.l, vec![Op::DeleteEnclosure { id: e, enclosure: doc.enclosures()[&e].clone() }]);
    assert!(msg.contains("missing enclosure"), "{msg}");
}

/// A footprint is a device's, on a panel layout page, at most one per device, on a rail of its own face.
#[test]
fn a_footprint_belongs_on_its_enclosures_page() {
    let mut f = fx(0x9a04);
    let (e, p, r) = with_panel(&mut f);
    let (a, b, door_rail): (RepresentationId, RepresentationId, PanelItemId) = (f.ids.fresh(), f.ids.fresh(), f.ids.fresh());
    let msg = err(&mut f.l, vec![Op::LinkRepresentation { id: a, rep: footprint(f.k1, f.schematic, Face::Plate, None) }]);
    assert!(msg.contains("not on a panel layout page"), "{msg}");
    f.l.commit(Author::User, "door rail", vec![Op::CreatePanelItem { id: door_rail, item: rail(e, Face::DoorOutside) }]).unwrap();
    let msg = err(&mut f.l, vec![Op::LinkRepresentation { id: a, rep: footprint(f.k1, p, Face::Plate, Some(door_rail)) }]);
    assert!(msg.contains("not a rail of its enclosure on the same face"), "{msg}");
    f.l.commit(Author::User, "place", vec![Op::LinkRepresentation { id: a, rep: footprint(f.k1, p, Face::Plate, Some(r)) }]).unwrap();
    let msg = err(&mut f.l, vec![Op::LinkRepresentation { id: b, rep: footprint(f.k1, p, Face::DoorOutside, None) }]);
    assert!(msg.contains("at most one"), "{msg}");
    // The role and the form go together, and a footprint holds nothing.
    let wrong_role = Representation { role: Role::Drawn, ..footprint(f.k2, p, Face::Plate, None) };
    assert!(err(&mut f.l, vec![Op::LinkRepresentation { id: b, rep: wrong_role }]).contains("not footprint"));
    let wrong_form = Representation { form: Form::Drawn, ..footprint(f.k2, p, Face::Plate, None) };
    assert!(err(&mut f.l, vec![Op::LinkRepresentation { id: b, rep: wrong_form }]).contains("footprint role"));
    let mut far = footprint(f.k2, p, Face::Plate, None);
    far.form = Form::Footprint(PanelPlacement { at: FacePt::new(f64::NAN, 0.0), ..PanelPlacement::default() });
    assert!(err(&mut f.l, vec![Op::LinkRepresentation { id: b, rep: far }]).contains("invalid placement"));
    // A rail goes only when no footprint sits on it: removing it clears their rail in the same transaction.
    let item = f.l.document().panel_items()[&r].clone();
    let msg = err(&mut f.l, vec![Op::DeletePanelItem { id: r, item: item.clone() }]);
    assert!(msg.contains("not a rail"), "{msg}");
    let on = footprint(f.k1, p, Face::Plate, Some(r));
    let off = footprint(f.k1, p, Face::Plate, None);
    f.l.commit(Author::User, "remove rail", vec![Op::ModifyRepresentation { id: a, before: on, after: off }, Op::DeletePanelItem { id: r, item }])
        .unwrap();
}

/// Datasheet values are well formed, and only a terminal strip has a pitch.
#[test]
fn datasheet_values_are_numbers_and_a_pitch_is_a_strips() {
    let mut f = fx(0x9a05);
    let before = f.l.document().devices()[&f.k1].clone();
    let with = |d: Datasheet| Device { datasheet: Box::new(d), ..before.clone() };
    let bad = with(Datasheet { size: Some(ecad_model::objects::panel::DeviceSize::new(45.0, -1.0, Some(75.0))), ..Datasheet::default() });
    assert!(err(&mut f.l, vec![Op::ModifyDevice { id: f.k1, before: before.clone(), after: bad }]).contains("datasheet"));
    let pitched = with(Datasheet { pitch: Some(Mm(5.2)), ..Datasheet::default() });
    assert!(err(&mut f.l, vec![Op::ModifyDevice { id: f.k1, before: before.clone(), after: pitched.clone() }]).contains("only a terminal strip"));
    let strip = Device { device_type: DeviceType::TerminalStrip(Default::default()), ..pitched };
    f.l.commit(Author::User, "strip", vec![Op::ModifyDevice { id: f.k1, before, after: strip }]).unwrap();
}

/// Every new record reads only in the form it is written in.
#[test]
fn panel_records_are_read_strictly() {
    let e = EnclosureId(1);
    let r = PanelItemId(2);
    let item = |kind| PanelItem { enclosure: e, face: Face::Plate, kind, note: None, plate: None, in_3d: None };
    let cases: Vec<(String, PanelItem)> = vec![
        (
            format!(
                r#"{{"enclosure":"{}","face":"door-outside","kind":{{"cut_out":{{"at":{{"x":300.0,"y":400.0}},"shape":{{"round":{{"diameter":22.5}}}}}}}},"note":"Fan"}}"#,
                e.hex()
            ),
            PanelItem {
                enclosure: e,
                face: Face::DoorOutside,
                note: Some(ecad_model::objects::panel::ItemNote::new("Fan").unwrap()),
                kind: PanelItemKind::CutOut { at: FacePt::new(300.0, 400.0), shape: CutOutShape::Round { diameter: Mm(22.5) } },
                plate: None,
                in_3d: None,
            },
        ),
        (
            format!(
                r#"{{"enclosure":"{}","face":"plate","kind":{{"trunking":{{"from":{{"x":0.0,"y":0.0}},"length":640.0,"axis":"vertical","width":60.0,"depth":80.0,"type":"tray"}}}}}}"#,
                e.hex()
            ),
            item(PanelItemKind::Trunking {
                from: FacePt::new(0.0, 0.0),
                length: Mm(640.0),
                axis: Axis::Vertical,
                width: Mm(60.0),
                depth: Mm(80.0),
                trunking_type: TrunkingType::Tray,
                part: ecad_model::objects::parts::PartLine::default(),
            }),
        ),
        (
            format!(
                r#"{{"enclosure":"{}","face":"plate","kind":{{"dimension":{{"a":{{"face":{{"face":"plate","point":"bottom-left"}}}},"b":{{"item":{{"item":"{}","point":"end"}}}},"axis":"horizontal","offset":-15.0}}}}}}"#,
                e.hex(),
                r.hex()
            ),
            item(PanelItemKind::Dimension {
                a: Anchor::Face { face: Face::Plate, point: ItemPoint::BottomLeft },
                b: Anchor::Item { item: r, point: ItemPoint::End },
                axis: Axis::Horizontal,
                offset: Mm(-15.0),
            }),
        ),
    ];
    for (text, it) in &cases {
        assert_eq!(&serde_json::from_str::<PanelItem>(text).unwrap(), it, "{text}");
        assert_eq!(&serde_json::to_string(it).unwrap(), text);
    }
    let rail_json = serde_json::to_string(&rail(e, Face::Plate)).unwrap();
    for not_stored in [
        rail_json.replace("ts35x7.5", "ts32"),
        rail_json.replace("\"plate\"", "\"roof\""),
        rail_json.replace("\"horizontal\"", "\"diagonal\""),
        rail_json.replace("\"length\"", "\"len\""),
        rail_json.replace("}}}", "},\"colour\":\"red\"}}"),
    ] {
        assert!(serde_json::from_str::<PanelItem>(&not_stored).is_err(), "{not_stored}");
    }
    let placed =
        PanelPlacement { face: Face::DoorOutside, at: FacePt::new(10.0, 20.0), turn: QuarterTurn::R90, rail: None, plate: None, in_3d: None };
    let text = serde_json::to_string(&Form::Footprint(placed)).unwrap();
    assert_eq!(text, r#"{"Footprint":{"face":"door-outside","at":{"x":10.0,"y":20.0},"turn":"90"}}"#);
    assert!(serde_json::from_str::<Form>(&text.replace("\"90\"", "\"45\"")).is_err());
    let page = PageKind::PanelLayout { enclosure: e, scale: Scale::S2_5, view: Default::default() };
    let text = serde_json::to_string(&page).unwrap();
    assert_eq!(text, format!(r#"{{"panel_layout":{{"enclosure":"{}","scale":"1:2.5"}}}}"#, e.hex()));
    assert!(serde_json::from_str::<PageKind>(&text.replace("1:2.5", "1:3")).is_err());
    assert!(serde_json::from_str::<Datasheet>(r#"{"mounting":"ceiling"}"#).is_err());
    assert!(serde_json::from_str::<Datasheet>(r#"{"heat_loss":3.0}"#).is_err());
    assert_eq!(serde_json::to_string(&Role::Footprint).unwrap(), r#""footprint""#);
}

/// The ops of a panel edit are classified once: the touched sets name the enclosure and panel items, and the
/// diff between two states gives ops that make one from the other.
#[test]
fn panel_ops_are_touched_and_diffed() {
    let mut f = fx(0x9a06);
    let start: Document = f.l.document().clone();
    let (e, _, r) = with_panel(&mut f);
    let t = ecad_model::Touched::of(&f.l.log().last().unwrap().ops);
    assert!(t.panel && t.enclosures.contains(&e) && t.panel_items.contains(&r));
    let ops = ecad_model::document::diff::ops_between(&start, f.l.document(), &|_| true);
    let mut doc = start.clone();
    for op in &ops {
        op.apply(&mut doc).unwrap();
    }
    assert_eq!(&doc, f.l.document());
}

/// A panel layout page with no page type of its own takes the built-in `panel` type (rule 2: from its kind).
#[test]
fn a_panel_layout_page_is_of_type_panel() {
    let kind = PageKind::PanelLayout { enclosure: EnclosureId(1), scale: Scale::S4, view: Default::default() };
    assert_eq!(ecad_model::document::sheet::derived_page_type(kind), "panel");
    assert_eq!(kind.enclosure(), Some(EnclosureId(1)));
    assert_eq!(kind.generated_kind(), None);
    assert!(kind.same_kind(PageKind::PanelLayout { enclosure: EnclosureId(1), scale: Scale::S20, view: Default::default() }));
    assert!(!kind.same_kind(PageKind::PanelLayout { enclosure: EnclosureId(2), scale: Scale::S4, view: Default::default() }));
    assert_eq!(Scale::S2_5.n(), 2.5);
}
