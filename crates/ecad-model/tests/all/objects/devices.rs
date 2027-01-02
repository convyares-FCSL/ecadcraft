//! At the model level: one device drawn by several symbols of different definitions
//! and the tag index.

use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::{
    Author, Color, ConnectionPoint, ConnectionPointDef, ConnectionPointId, Definition, DefinitionId, Device, DeviceId, IdAllocator, Item, ItemId,
    ItemKind, Layer, Ledger, Op, Page, PageId, Placement, Primitive, Pt, Representation, Style, Subject, SymbolInstance,
};

struct Fx {
    ids: IdAllocator,
    l: Ledger,
    page: PageId,
    layer: ecad_model::LayerId,
    coil: DefinitionId,
    contact: DefinitionId,
    k1: DeviceId,
}

fn def(name: &str, keys: [&str; 2]) -> Definition {
    Definition {
        bridges: Vec::new(),
        name: name.parse().unwrap(),
        origin: None,
        graphics: vec![Primitive::Line { a: Pt::new(0.0, 10.0), b: Pt::new(0.0, -10.0) }.into()],
        connection_points: vec![
            ConnectionPointDef {
                key: keys[0].parse().unwrap(),
                label: Some(keys[0].parse().unwrap()),
                at: Pt::new(0.0, 10.0),
                accepts: Default::default(),
                polarity: None,
                role: None,
                earth: None,
            },
            ConnectionPointDef {
                key: keys[1].parse().unwrap(),
                label: Some(keys[1].parse().unwrap()),
                at: Pt::new(0.0, -10.0),
                accepts: Default::default(),
                polarity: None,
                role: None,
                earth: None,
            },
        ],
        ..Definition::new("d".parse().unwrap())
    }
}

fn symbol(fx: &Fx, definition: DefinitionId, at: Pt) -> Item {
    Item::new(
        fx.page,
        Style { layer: fx.layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 },
        ItemKind::Symbol(SymbolInstance {
            definition,
            placement: Placement { origin: at, rotation: ecad_model::geometry::units::Radians(0.0), mirror: false, scale: 1.0 },
        }),
    )
}

fn fixture() -> Fx {
    let mut ids = IdAllocator::seeded(18);
    let mut l = Ledger::new(18);
    let (page, layer, coil, contact, k1) = (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    l.commit(
        Author::User,
        "setup",
        vec![
            Op::AddPage { id: page, page: Page::titled("1").unwrap(), index: 0 },
            Op::AddLayer { id: layer, layer: Layer { name: "0".parse().unwrap() } },
            Op::EmbedDefinition { id: coil, definition: def("coil", ["A1", "A2"]) },
            Op::EmbedDefinition { id: contact, definition: def("no", ["13", "14"]) },
            Op::CreateDevice {
                id: k1,
                device: Device { definition: Some(coil), ..Device::default() }.with_tag(Some("-K01"), ecad_model::naming::tag::TagState::Automatic),
            },
        ],
    )
    .unwrap();
    Fx { ids, l, page, layer, coil, contact, k1 }
}

/// Ops adding a symbol of `definition` at `at` as a representation of K1 with two new terminals
/// labelled `labels`, with connection points (local frame) when `cps`.
fn contact_ops(fx: &mut Fx, definition: DefinitionId, at: Pt, labels: [&str; 2], cps: bool) -> (Vec<Op>, [ConnectionPointId; 2]) {
    let (t1, t2, item, rep): (ConnectionPointId, ConnectionPointId, ItemId, ecad_model::RepresentationId) =
        (fx.ids.fresh(), fx.ids.fresh(), fx.ids.fresh(), fx.ids.fresh());
    let mut connection_points = std::collections::BTreeMap::new();
    if cps {
        connection_points.insert(t1, Pt::new(0.0, 10.0));
        connection_points.insert(t2, Pt::new(0.0, -10.0));
    }
    let k1 = fx.k1;
    let term = |l: &str| ConnectionPoint {
        owner: k1.into(),
        label: Some(l.parse().unwrap()),
        key: Some(l.parse().unwrap()),
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: false,
        heading: None,
        seat: None,
        test_pulse: None,
        role: None,
    };
    let ops = vec![
        Op::AddConnectionPoint { id: t1, connection_point: term(labels[0]) },
        Op::AddConnectionPoint { id: t2, connection_point: term(labels[1]) },
        Op::AddItem { id: item, item: symbol(fx, definition, at) },
        Op::LinkRepresentation {
            id: rep,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Device(fx.k1),
                page: fx.page,
                form: ecad_model::Form::Symbol,
                role: ecad_model::Role::Part(ecad_model::PartRole::Contact),
                items: vec![item],
                connection_points,
                locked: false,
                draws: Default::default(),
            },
        },
    ];
    (ops, [t1, t2])
}

#[test]
fn a_contact_needs_its_own_definition_or_connection_points() {
    // (definition shown, connection points, accepted)
    let rows = [
        ("own definition, keys", true, false, true),
        ("other definition, no points", false, false, false),
        ("other definition, points", false, true, true),
    ];
    for (case, own, cps, ok) in rows {
        let mut fx = fixture();
        let d = if own { fx.coil } else { fx.contact };
        let labels = if own { ["A1", "A2"] } else { ["23", "24"] };
        let (ops, _) = contact_ops(&mut fx, d, Pt::new(50.0, 0.0), labels, cps);
        let r = fx.l.commit(Author::User, case, ops);
        assert_eq!(r.is_ok(), ok, "{case}: {r:?}");
        fx.l.document().check().unwrap();
    }
}

#[test]
fn connection_points_of_a_symbol_follow_its_placement() {
    let mut fx = fixture();
    let contact = fx.contact;
    let (ops, [t1, t2]) = contact_ops(&mut fx, contact, Pt::new(50.0, 0.0), ["23", "24"], true);
    fx.l.commit(Author::User, "join", ops).unwrap();
    let doc = fx.l.document();
    let shown = connection_point_positions(doc, fx.page);
    assert!(shown.iter().any(|(t, _, p)| *t == t1 && p.near(Pt::new(50.0, 10.0), 1e-9)));
    assert!(shown.iter().any(|(t, _, p)| *t == t2 && p.near(Pt::new(50.0, -10.0), 1e-9)));
    // Moving the instance moves its terminals, with no change to the representation.
    let (item, before) = doc
        .items()
        .iter()
        .find(|(_, i)| matches!(&i.kind, ItemKind::Symbol(s) if s.definition == fx.contact))
        .map(|(id, i)| (*id, i.clone()))
        .unwrap();
    let after = symbol(&fx, fx.contact, Pt::new(80.0, 5.0));
    fx.l.commit(Author::User, "move", vec![Op::ModifyItem { id: item, before, after }]).unwrap();
    let shown = connection_point_positions(fx.l.document(), fx.page);
    assert!(shown.iter().any(|(t, _, p)| *t == t1 && p.near(Pt::new(80.0, 15.0), 1e-9)));
}

#[test]
fn connection_points_must_name_the_components_own_connection_points() {
    let mut fx = fixture();
    let other: DeviceId = fx.ids.fresh();
    let foreign: ConnectionPointId = fx.ids.fresh();
    fx.l.commit(
        Author::User,
        "other",
        vec![
            Op::CreateDevice { id: other, device: Device::default() },
            Op::AddConnectionPoint {
                id: foreign,
                connection_point: ConnectionPoint {
                    owner: other.into(),
                    label: None,
                    key: None,
                    accepts: Default::default(),
                    polarity: None,
                    protective_earth: false,
                    not_used: false,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                    role: None,
                },
            },
        ],
    )
    .unwrap();
    let contact = fx.contact;
    let (mut ops, [t1, _]) = contact_ops(&mut fx, contact, Pt::new(50.0, 0.0), ["13", "14"], true);
    if let Some(Op::LinkRepresentation { rep, .. }) = ops.last_mut() {
        let p = rep.connection_points.remove(&t1).unwrap();
        rep.connection_points.insert(foreign, p);
    }
    assert!(fx.l.commit(Author::User, "foreign", ops).is_err());
}

#[test]
fn the_tag_index_finds_one_tag_however_it_is_written() {
    let mut fx = fixture();
    for written in ["-K01", "k1", "-K001", "K01"] {
        assert_eq!(fx.l.document().components_tagged(written), vec![fx.k1], "{written}");
    }
    assert!(fx.l.document().components_tagged("-K10").is_empty());
    let k1 = fx.l.document().devices()[&fx.k1].clone();
    let rename = |before: &str, after: &str| Op::ModifyDevice {
        id: fx.k1,
        before: k1.with_tag(Some(before), ecad_model::naming::tag::TagState::Automatic),
        after: k1.with_tag(Some(after), ecad_model::naming::tag::TagState::Automatic),
    };
    fx.l.commit(Author::User, "Set tag", vec![rename("-K01", "-K05")]).unwrap();
    let doc = fx.l.document();
    assert!(doc.components_tagged("-K1").is_empty());
    assert_eq!(doc.components_tagged("K5"), vec![fx.k1]);
    doc.check_index().unwrap();
    fx.l.undo(Author::User).unwrap();
    assert_eq!(fx.l.document().components_tagged("-K01"), vec![fx.k1]);
    fx.l.document().check_index().unwrap();
    // Deleting the component takes its tag out of the index.
    let c = fx.l.document().devices().get(&fx.k1).cloned().unwrap();
    fx.l.commit(Author::User, "Delete", vec![Op::DeleteDevice { id: fx.k1, device: c }]).unwrap();
    assert!(fx.l.document().components_tagged("-K01").is_empty());
    fx.l.document().check_index().unwrap();
}
