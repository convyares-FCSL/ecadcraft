//! A deterministic project history exercising every kind of record value: awkward numbers,
//! non-ASCII property keys, embedded definitions (two instances of one, a second version), one
//! device of every device type with each field set, conductors (a busbar run among them), PLC channel points, a panel busbar, a page of a band of rails, cables, settings, a named version,
//! undo and redo.

#![allow(dead_code)]

use ecad_model::*;

pub(crate) const SEED: u64 = 0x5EED_0001;
pub(crate) const PROJECT: ProjectId = ProjectId(0x0123_4567_89ab_cdef_0011_2233_4455_6677);
pub(crate) const LIBRARY: LibraryId = LibraryId(0x00aa_00bb_00cc_00dd_00ee_00ff_0011_0022);
pub(crate) const WRITER: &str = "ecad-file tests";

pub(crate) struct Fixture {
    pub ledger: Ledger,
    pub ids: IdAllocator,
    pub page: PageId,
    pub layer: LayerId,
    pub d1: DefinitionId,
    pub d2: DefinitionId,
    pub c1: DeviceId,
    pub c2: DeviceId,
    pub c3: DeviceId,
    pub t: Vec<ConnectionPointId>,
    pub time: u64,
}

pub(crate) fn style(layer: LayerId) -> Style {
    Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 }
}

pub(crate) fn coil(graphics_scale: f64) -> Definition {
    Definition {
        bridges: Vec::new(),
        name: "Coil".parse().unwrap(),
        origin: None,
        graphics: vec![
            Primitive::Polyline {
                vertices: vec![Pt::new(-5.0, -10.0), Pt::new(5.0, -10.0), Pt::new(5.0, 10.0), Pt::new(-5.0, 10.0)],
                closed: true,
                bulges: ecad_model::Bulges::STRAIGHT,
            }
            .into(),
            Primitive::Circle { center: Pt::new(0.0, 0.0), radius: graphics_scale }.into(),
        ],
        connection_points: vec![
            ConnectionPointDef {
                key: "A1".parse().unwrap(),
                label: Some("A1".parse().unwrap()),
                at: Pt::new(0.0, 10.0),
                accepts: Default::default(),
                polarity: None,
                role: None,
                earth: None,
            },
            ConnectionPointDef {
                key: "A2".parse().unwrap(),
                label: Some("A2".parse().unwrap()),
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

/// A definition as embedded from library `LIBRARY`, version `seq`.
pub(crate) fn from_library(mut d: Definition, def: DefinitionId, seq: u64) -> Definition {
    let hash = ecad_file::definition_hash(&d).unwrap();
    d.origin = Some(Origin { library: LIBRARY, definition: def, library_seq: seq, content_hash: hash });
    d
}

impl Fixture {
    pub(crate) fn commit(&mut self, label: &str, ops: Vec<Op>) {
        self.time += 1000;
        self.ledger.commit_at(Author::User, label, ops, Some(self.time)).unwrap();
    }

    /// Place an instance of `def` as component with two terminals; returns (component, terminals).
    pub(crate) fn place(&mut self, def: DefinitionId, at: Pt, rotation: f64) -> (DeviceId, [ConnectionPointId; 2]) {
        let (c, t1, t2, item, rep): (DeviceId, ConnectionPointId, ConnectionPointId, ItemId, RepresentationId) =
            (self.ids.fresh(), self.ids.fresh(), self.ids.fresh(), self.ids.fresh(), self.ids.fresh());
        let ops = vec![
            Op::CreateDevice { id: c, device: Device { definition: Some(def), ..Device::default() } },
            Op::AddConnectionPoint {
                id: t1,
                connection_point: ConnectionPoint {
                    owner: c.into(),
                    label: Some("A1".parse().unwrap()),
                    key: Some("A1".parse().unwrap()),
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
            Op::AddConnectionPoint {
                id: t2,
                connection_point: ConnectionPoint {
                    owner: c.into(),
                    label: Some("A2".parse().unwrap()),
                    key: Some("A2".parse().unwrap()),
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
            Op::AddItem {
                id: item,
                item: Item::new(
                    self.page,
                    style(self.layer),
                    ItemKind::Symbol(SymbolInstance {
                        definition: def,
                        placement: Placement { origin: at, rotation: ecad_model::geometry::units::Radians(rotation), mirror: false, scale: 1.0 },
                    }),
                ),
            },
            Op::LinkRepresentation {
                id: rep,
                rep: Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Device(c),
                    page: self.page,
                    form: Form::Symbol,
                    role: ecad_model::Role::Part(ecad_model::PartRole::Other),
                    items: vec![item],
                    connection_points: Default::default(),
                    locked: false,
                    draws: Default::default(),
                },
            },
        ];
        self.commit("Place symbol", ops);
        (c, [t1, t2])
    }
}

/// Labels of a panel layout page: both rules, one label dragged and one deleted.
fn labels(rail: PanelItemId) -> ecad_model::PanelLabels {
    use ecad_model::objects::panel_labels::*;
    let mut l = PanelLabels { tag: Some(LabelLook::Leader), bom_ref: Some(LabelLook::Balloon), ..PanelLabels::default() };
    let bom_ref = |of| LabelKey { of, shows: LabelShows::BomRef };
    let place = LabelPlace::ByHand(Offset { x: ecad_model::geometry::units::Mm(12.5), y: ecad_model::geometry::units::Mm(-20.0) });
    l.set(bom_ref(Labelled::Item(rail)), Some((LabelLook::Balloon, place)));
    l.set(bom_ref(Labelled::Enclosure), None);
    l
}

pub(crate) fn fixture() -> Fixture {
    let mut ids = IdAllocator::seeded(SEED ^ 0xA11C);
    let (page, layer, d1, d2): (PageId, LayerId, DefinitionId, DefinitionId) = (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    let mut f = Fixture {
        ledger: Ledger::new(SEED),
        ids,
        page,
        layer,
        d1,
        d2,
        c1: DeviceId(0),
        c2: DeviceId(0),
        c3: DeviceId(0),
        t: Vec::new(),
        time: 1_760_000_000_000,
    };
    f.commit(
        "New project",
        vec![
            Op::AddPage { id: page, page: Page::titled("1").unwrap(), index: 0 },
            Op::AddLayer { id: layer, layer: Layer { name: "0".parse().unwrap() } },
            Op::SetProjectSettings {
                before: ProjectSettings::default(),
                after: ProjectSettings { length_unit: LengthUnit::Millimetre, wiring: supplied(), ..ProjectSettings::default() },
            },
        ],
    );
    // Awkward numbers: 0.1, -0.0, 1e-7, a large value, a negative.
    let line: ItemId = f.ids.fresh();
    f.commit(
        "LINE",
        vec![Op::AddItem {
            id: line,
            item: Item::new(
                page,
                Style { color: Color::Rgb(0xFF8800), lineweight: 25, ..style(layer) },
                ItemKind::Primitive(Primitive::Line { a: Pt::new(0.1, -0.0), b: Pt::new(1e-7, 123456.789) }),
            ),
        }],
    );
    let text: ItemId = f.ids.fresh();
    f.commit(
        "TEXT",
        vec![Op::AddItem {
            id: text,
            item: Item::new(
                page,
                Style { color: Color::Index(3), ..style(layer) },
                ItemKind::Primitive(Primitive::Text {
                    at: Pt::new(-2.5, 1e21),
                    height: 2.5,
                    rotation: ecad_model::geometry::units::Radians(std::f64::consts::FRAC_PI_2),
                    value: "K1 \"quoted\" \\ tab\t ünï 😀".into(),
                    halign: Default::default(),
                    valign: Default::default(),
                    width: None,
                }),
            ),
        }],
    );
    let embedded = from_library(coil(3.0), DefinitionId(0x77), 7);
    f.commit("Embed", vec![Op::EmbedDefinition { id: d1, definition: embedded }]);
    let (c1, t1) = f.place(d1, Pt::new(100.0, 0.0), std::f64::consts::FRAC_PI_2);
    let (c2, t2) = f.place(d1, Pt::new(150.0, 0.0), 0.0);
    let mut newer_def = coil(4.0);
    newer_def.defaults.family = Some(ecad_model::SymbolFamily::Contacts);
    newer_def.connection_points[1].role = Some(PointRole::Output);
    let newer = from_library(newer_def, DefinitionId(0x77), 9);
    f.commit("Embed newer", vec![Op::EmbedDefinition { id: d2, definition: newer }]);
    let (c3, t3) = f.place(d2, Pt::new(200.0, 0.0), std::f64::consts::PI);
    f.c1 = c1;
    f.c2 = c2;
    f.c3 = c3;
    f.t = vec![t1[0], t1[1], t2[0], t2[1], t3[0], t3[1]];
    // A route between the two points: the rewrite keeps the wire made with it.
    let (w, net, conductor, route, item, rep): (WireId, NetId, ConductorId, RouteId, ItemId, RepresentationId) =
        (f.ids.fresh(), f.ids.fresh(), f.ids.fresh(), f.ids.fresh(), f.ids.fresh(), f.ids.fresh());
    let points = vec![Pt::new(90.0, 0.0), Pt::new(120.0, 0.0), Pt::new(150.0, 10.0)];
    f.commit(
        "WIRE",
        vec![
            // Its wire label placed 20 mm along it, its cable's length 30 mm along it.
            Op::AddRoute {
                id: route,
                route: Route {
                    label_at: vec![20.0],
                    label_form: Some(ecad_model::connectivity::wiring::LabelForm::Inline),
                    length_at: Some(30.0),
                    ..Route::new(page, points.clone(), [RouteEnd::Point(t1[0]), RouteEnd::Point(t2[0])])
                },
            },
            Op::AddItem {
                id: item,
                item: Item::new(
                    page,
                    style(layer),
                    ItemKind::Primitive(Primitive::Polyline { vertices: points, closed: false, bulges: ecad_model::Bulges::STRAIGHT }),
                ),
            },
            Op::LinkRepresentation {
                id: rep,
                rep: Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Route(route),
                    page,
                    form: Form::Drawn,
                    role: ecad_model::Role::Route,
                    items: vec![item],
                    connection_points: Default::default(),
                    locked: false,
                    draws: Default::default(),
                },
            },
            // Its run length: a typed field (12.5 m).
            Op::CreateWire {
                id: w,
                wire: Wire { length: Some(ecad_model::objects::loose_part::Qty(12_500)), ..Wire::new(net, conductor, t1[0], t2[0]) },
            },
        ],
    );
    let cable: CableId = f.ids.fresh();
    // With it, a screened cable with a drain core.
    let screened: CableId = f.ids.fresh();
    let drain = Core { purpose: ecad_model::Purpose::Drain, ..Core::unplaced(ecad_model::CoreLabel::new("SLD").ok()) };
    // A slash across the wire, with the core it shows.
    let core = Core { line: Some(route), ..Core::on_wire(w, ecad_model::CoreLabel::new("1").ok()) };
    let shows = Form::Slash { cores: [core.id].into() };
    let (slash, slash_rep): (ItemId, RepresentationId) = (f.ids.fresh(), f.ids.fresh());
    f.commit(
        "Cable",
        vec![
            Op::CreateCable {
                id: cable,
                cable: Cable {
                    cores: vec![core],
                    from_end: Some(f.c1),
                    // Drawn as text: a typed field.
                    form: Some(ecad_model::CableForm::Text),
                    // Bought ready made, in place of what its type says.
                    supplied: Some(ecad_model::objects::styles::cable::Supplied::Premade),
                    ..Cable::default()
                },
            },
            Op::CreateCable {
                id: screened,
                // Its From end's gland, its shield connected inside, and no gland at the other: typed fields.
                cable: Cable {
                    cores: vec![drain],
                    shield: Some(ecad_model::objects::styles::cable::Shield::Overall),
                    offer: Some(ecad_model::objects::styles::cable::CoreOffer::Counted {
                        n: 7,
                        earth: ecad_model::objects::styles::cable::Earth::With,
                        size: ecad_model::objects::wire::WireSize::parse("1.5"),
                    }),
                    ends: Box::new(ecad_model::CableEnds {
                        from: ecad_model::document::doc::cable::EndPlan {
                            gland: ecad_model::document::doc::cable::EndGland::Type(ecad_model::objects::styles::StyleRef::Builtin("m20".into())),
                            shield_inside: true,
                            shield_earthed: Some(ecad_model::objects::styles::cable::Shield::Overall),
                            ..Default::default()
                        },
                        to: ecad_model::document::doc::cable::EndPlan {
                            gland: ecad_model::document::doc::cable::EndGland::None,
                            ..Default::default()
                        },
                    }),
                    ..Cable::default()
                },
            },
            Op::AddItem {
                id: slash,
                item: Item::new(page, style(layer), ItemKind::Primitive(Primitive::Line { a: Pt::new(104.0, -3.0), b: Pt::new(106.0, 3.0) })),
            },
            Op::LinkRepresentation {
                id: slash_rep,
                rep: Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Cable(cable),
                    page,
                    form: shows,
                    role: ecad_model::Role::Slash,
                    items: vec![slash],
                    connection_points: Default::default(),
                    locked: false,
                    draws: Default::default(),
                },
            },
        ],
    );
    let ops = device_types(&mut f);
    f.commit("Device types", ops);
    let ops = panel(&mut f);
    f.commit("Panel layout", ops);
    let ops = underlay(&mut f);
    f.commit("Underlay", ops);
    let mut ops = images(&mut f);
    ops.extend(tests(&mut f));
    f.commit("Images and tests", ops);
    // A terminal's point on one side of its circle.
    let edge: ConnectionPointId = f.ids.fresh();
    f.commit(
        "Terminal side",
        vec![Op::AddConnectionPoint {
            id: edge,
            connection_point: ConnectionPoint {
                owner: c2.into(),
                label: Some("1".parse().unwrap()),
                key: Some(ecad_model::PointKey::Edge(ecad_model::Compass::N)),
                accepts: Default::default(),
                polarity: None,
                protective_earth: false,
                not_used: false,
                heading: None,
                seat: None,
                test_pulse: None,
                role: None,
            },
        }],
    );
    // A symbol's text places: an anchored tag, a hidden label at a point, a hidden rating at an anchor and a reference
    // above.
    let (rid, before) = f
        .ledger
        .document()
        .representations_of(Subject::Device(c1))
        .find(|(_, r)| r.form == Form::Symbol)
        .map(|(id, r)| (id, r.clone()))
        .expect("c1's symbol");
    let mut after = before.clone();
    after.texts.tag = Some(TextPlace { place: Some(Place::Anchor(Compass8::Ne)), shown: true, rotation: ecad_model::TextTurn::Quarter });
    after.texts.rating = Some(TextPlace { place: Some(Place::Anchor(Compass8::Sw)), shown: false, ..TextPlace::default() });
    after.texts.reference = Some(TextPlace { place: Some(Place::Anchor(Compass8::N)), ..TextPlace::default() });
    after.texts.labels.insert(
        PointKey::def("A1"),
        TextPlace { place: Some(Place::At { at: Pt::new(3.0, -4.0), justify: Justify::RightTop }), shown: false, ..TextPlace::default() },
    );
    f.commit("Text places", vec![Op::ModifyRepresentation { id: rid, before, after }]);
    // A location box whose label runs up its right edge.
    let boxed: ecad_model::AidId = f.ids.fresh();
    let label = ecad_model::BoxLabel { anchor: Compass8::E, rotation: ecad_model::TextTurn::Quarter, outside: false };
    let values =
        ecad_model::LocationBox { label: Some(label), shows: Some(ecad_model::objects::aid::BoxShows::Tag), ..ecad_model::LocationBox::default() };
    f.commit("Location box label", vec![Op::CreateAid { id: boxed, aid: ecad_model::Aid::Box(values) }]);
    // The outline of a device, and in the same step:
    let outline = ecad_model::objects::aid::DeviceOutline { device: c1, label: Some(label) };
    let outlined: ecad_model::AidId = f.ids.fresh();
    // A PLC node's overview, one point on the page.
    let (shown, overview, corner): (ecad_model::AidId, ecad_model::RepresentationId, ecad_model::ItemId) =
        (f.ids.fresh(), f.ids.fresh(), f.ids.fresh());
    let of_symbol = f.ledger.document().representations().get(&rid).and_then(|r| f.ledger.document().items().get(r.items.first()?)).unwrap();
    let point = ecad_model::ItemKind::Primitive(ecad_model::Primitive::Point { at: Pt::new(30.0, 250.0) });
    let point = ecad_model::Item::new(of_symbol.page, of_symbol.style.clone(), point);
    let leads_point = point.clone();
    let drawn = ecad_model::Representation {
        texts: Default::default(),
        description: None,
        subject: Subject::Aid(shown),
        page: point.page,
        form: Form::Drawn,
        role: ecad_model::Role::NodeOverview,
        items: vec![corner],
        connection_points: Default::default(),
        locked: false,
        draws: Default::default(),
    };
    // A cable's reference end, with where it leads.
    let (leads, leads_at): (ecad_model::RepresentationId, ecad_model::ItemId) = (f.ids.fresh(), f.ids.fresh());
    let of = *f.ledger.document().cables().keys().next().expect("a cable");
    let end = ecad_model::Representation {
        description: Some("TO PSU".parse().unwrap()),
        subject: Subject::Cable(of),
        form: Form::CableEnd { direction: ecad_model::objects::aid::ReferenceDirection::To, link: None },
        role: ecad_model::Role::Reference,
        items: vec![leads_at],
        ..drawn.clone()
    };
    // Two reference arrows joined with each other.
    let ends: [ecad_model::AidId; 2] = [f.ids.fresh(), f.ids.fresh()];
    let arrow = |direction, link| ecad_model::Aid::Continuation { name: None, caption: None, direction: Some(direction), link: Some(link) };
    use ecad_model::objects::aid::ReferenceDirection::{From, To};
    let text = |object, key, value: &str| Op::SetProperty { object, key, before: None, after: Some(value.into()) };
    // The symbol of one, with a slot for each of its three texts.
    let head: DefinitionId = f.ids.fresh();
    let slots = ecad_model::SlotText::ARROW.map(|text| ecad_model::TextSlot {
        text,
        at: Pt::new(-0.75, 0.0),
        h: Default::default(),
        v: Default::default(),
        rotation: Default::default(),
    });
    let symbol = ecad_model::Definition {
        texts: slots.to_vec(),
        defaults: ecad_model::SymbolDefaults { family: Some(ecad_model::SymbolFamily::References), ..Default::default() },
        ..ecad_model::Definition::new("Our arrow".parse().unwrap())
    };
    // A single-line page's five things: a device's symbol, a busbar with its name and supply, a feed between them that stands for a
    // cable, the incoming supply, and a way with its load.
    let single: [(ecad_model::AidId, ecad_model::RepresentationId, ecad_model::ItemId); 5] =
        std::array::from_fn(|_| (f.ids.fresh(), f.ids.fresh(), f.ids.fresh()));
    let [symbol_of, bar_of, ..] = single.map(|s| s.0);
    let sl = f.ids.fresh();
    let one_line =
        ecad_model::Definition { drawn_for: ecad_model::DrawnFor::SingleLine, ..ecad_model::Definition::new("Our single line".parse().unwrap()) };
    let along = |a: (f64, f64), b: (f64, f64)| ecad_model::Primitive::Line { a: Pt::new(a.0, a.1), b: Pt::new(b.0, b.1) };
    let at = ecad_model::Placement { origin: Pt::new(40.0, 180.0), ..Default::default() };
    let kinds = [
        ecad_model::ItemKind::Symbol(ecad_model::SymbolInstance { definition: sl, placement: at }),
        ecad_model::ItemKind::Primitive(along((20.0, 200.0), (120.0, 200.0))),
        ecad_model::ItemKind::Primitive(along((40.0, 200.0), (40.0, 180.0))),
        ecad_model::ItemKind::Symbol(ecad_model::SymbolInstance { definition: sl, placement: at }),
        ecad_model::ItemKind::Symbol(ecad_model::SymbolInstance { definition: sl, placement: at }),
    ];
    let supply = {
        use ecad_model::geometry::units::{Hertz, Volts};
        let (line_to_neutral, frequency) = (Some(Volts(230.0)), Some(Hertz(50.0)));
        ecad_model::connectivity::supply::Supply::Ac3 { line_to_line: Volts(400.0), line_to_neutral, frequency }
    };
    let feed = ecad_model::SingleLineLine {
        ends: [
            ecad_model::SingleLineEnd::Busbar { busbar: bar_of, along: 20.0 },
            ecad_model::SingleLineEnd::Symbol { symbol: symbol_of, point: PointKey::def("1") },
        ],
        cable: Some(of),
        conductors: Some(ecad_model::objects::single_line::Conductors { lines: 3, neutral: true, earth: true }),
    };
    let what = [
        ecad_model::SingleLine::Symbol(ecad_model::SingleLineSymbol { device: c1 }),
        ecad_model::SingleLine::Busbar(ecad_model::SingleLineBusbar {
            name: Some("Main busbar".parse().unwrap()),
            supply: Some(supply),
            rated_current: Some(ecad_model::geometry::units::Amps(250.0)),
        }),
        ecad_model::SingleLine::Line(feed),
        ecad_model::SingleLine::Supply(ecad_model::SingleLineSupply {
            name: Some("Grid".parse().unwrap()),
            fault_level: ecad_model::objects::single_line::FaultLevel::parse("500 MVA"),
        }),
        ecad_model::SingleLine::Way(ecad_model::SingleLineWay {
            name: Some("Workshop".parse().unwrap()),
            power: Some(ecad_model::geometry::units::Watts(15_000.0)),
            current: Some(ecad_model::geometry::units::Amps(32.0)),
            spare: true,
        }),
    ];
    let of_page = ecad_model::Item { kind: kinds[1].clone(), ..point.clone() };
    let on_the_page = single.into_iter().zip(kinds).zip(what).flat_map(|(((id, rep, item), kind), what)| {
        let form = if matches!(kind, ecad_model::ItemKind::Symbol(_)) { Form::Symbol } else { Form::Drawn };
        let role = ecad_model::Role::SingleLine;
        [
            Op::CreateAid { id, aid: ecad_model::Aid::SingleLine(what) },
            Op::AddItem { id: item, item: ecad_model::Item { kind, ..of_page.clone() } },
            Op::LinkRepresentation {
                id: rep,
                rep: ecad_model::Representation { subject: Subject::Aid(id), form, role, items: vec![item], ..drawn.clone() },
            },
        ]
    });
    let single_line: Vec<Op> = std::iter::once(Op::EmbedDefinition { id: sl, definition: one_line }).chain(on_the_page).collect();
    f.commit(
        "Device outline, node overview, linked references and a single line",
        vec![
            Op::CreateAid { id: outlined, aid: ecad_model::Aid::Outline(outline) },
            Op::CreateAid { id: shown, aid: ecad_model::Aid::Overview(ecad_model::NodeOverview { node: c1 }) },
            Op::AddItem { id: corner, item: point },
            Op::LinkRepresentation { id: overview, rep: drawn },
            Op::AddItem { id: leads_at, item: leads_point },
            Op::LinkRepresentation { id: leads, rep: end },
            // How far the texts of one symbol stand off, and a user field shown there.
            text(ObjectRef::Device(c1), ecad_model::registry::symbol_key("text.offset", rid), "4"),
            text(ObjectRef::Device(c1), ecad_model::registry::symbol_key("text.user_1.show", rid), "yes"),
            Op::CreateAid { id: ends[0], aid: arrow(To, ends[1]) },
            Op::CreateAid { id: ends[1], aid: arrow(From, ends[0]) },
            Op::EmbedDefinition { id: head, definition: symbol },
        ]
        .into_iter()
        .chain(single_line)
        .collect(),
    );
    // A sub-part: a device named by its parent, with no tag of its own.
    let sub: DeviceId = f.ids.fresh();
    let part_of = ecad_model::objects::sub_part::PartOf { device: c1, name: ecad_model::objects::sub_part::sub_name("X01").unwrap() };
    f.commit("Sub-part", vec![Op::CreateDevice { id: sub, device: Device { part_of: Some(Box::new(part_of)), ..Device::default() } }]);
    // A supplier on a device's main part, and an item bought in packs from a supplier.
    let supplied: DeviceId = f.ids.fresh();
    let item: ecad_model::LoosePartId = f.ids.fresh();
    let mut packed = ecad_model::objects::loose_part::LoosePart::new(
        ecad_model::objects::parts::PartDescription::new("Cable ties").unwrap(),
        ecad_model::objects::loose_part::Qty(2000),
    );
    packed.part.supplier = Some("Example Supplies".parse().unwrap());
    packed.part.supplier_part_no = None;
    packed.part.pack_size = ecad_model::objects::bom::PackSizes::parse("1, 100").unwrap();
    packed.part.on_bom = Some(ecad_model::objects::parts::OnBom::Consumables);
    // A rail cut from pieces of 2 m.
    let cut: ecad_model::LoosePartId = f.ids.fresh();
    let mut rail = ecad_model::objects::loose_part::LoosePart::new(
        ecad_model::objects::parts::PartDescription::new("DIN rail").unwrap(),
        ecad_model::objects::loose_part::Qty(1200),
    );
    rail.tag = "-WD1".parse().ok();
    rail.part.unit = Some(ecad_model::objects::loose_part::ItemUnit::Metres);
    rail.part.stock_length = Some(ecad_model::objects::loose_part::Qty(2000));
    f.commit(
        "Supplier",
        vec![
            // A main part made by one company and bought from another, and an accessory of each form of part type.
            Op::CreateDevice {
                id: supplied,
                device: Device {
                    // On two networks: one with every field, one with its type alone.
                    network_connections: vec![
                        ecad_model::objects::network::NetworkConnection {
                            network: Some(ecad_model::objects::network::NetworkType::Profinet),
                            name: Some("plant".parse().unwrap()),
                            address: ecad_model::objects::network::NetAddress::parse("192.168.0.10"),
                            ports: vec!["X1 P1".parse().unwrap(), "X1 P2".parse().unwrap()],
                            connected_by: Some(ecad_model::objects::network::ConnectedBy::Rj45),
                        },
                        ecad_model::objects::network::NetworkConnection {
                            network: Some(ecad_model::objects::network::NetworkType::Profibus),
                            ..Default::default()
                        },
                    ],
                    accessories: vec![
                        typed_part("AB-1", ecad_model::objects::parts::PartType::ContactBlock),
                        typed_part("BR-1", ecad_model::objects::parts::PartType::named("Brake").unwrap()),
                        typed_part("BR-2", ecad_model::objects::parts::PartType::Listed(ecad_model::objects::styles::StyleRef::Own(0x9a47))),
                    ],
                    main: Some(Box::new(ecad_model::objects::parts::PartLine {
                        contacts: ecad_model::objects::devices::ContactSet::new(vec![ecad_model::objects::devices::ContactEntry {
                            poles: ecad_model::objects::devices::ContactPoles::Count(std::num::NonZeroU8::new(3).unwrap()),
                            kind: ecad_model::objects::devices::PoleKind::No,
                            power: true,
                            delayed: false,
                        }]),
                        supplier: Some("Example Supplies".parse().unwrap()),
                        supplier_part_no: Some("ES-1".parse().unwrap()),
                        ..ecad_model::objects::parts::PartLine::one(Some("Maker".parse().unwrap()), Some("CT-9A".parse().unwrap()))
                    })),
                    ..Device::default()
                },
            },
            Op::CreateLoosePart { id: item, part: packed },
            Op::CreateLoosePart { id: cut, part: rail },
        ],
    );
    // A wire type that draws its labels inline.
    let inline = ecad_model::objects::styles::StyleRecord::new(
        "Inline labels",
        ecad_model::objects::styles::StyleBody::Wire(ecad_model::objects::styles::wire::WireType {
            look: ecad_model::objects::styles::wire::LineLook {
                label_form: Some(ecad_model::objects::styles::wire::RouteLabelForm::Inline),
                ..Default::default()
            },
            // Two sizes, one of them AWG: every figure of a size, and its ferrule.
            rated_voltage: ecad_model::objects::styles::cable::CableVoltage::parse("300/500 V"),
            amps_are: Some(ecad_model::objects::styles::wire::AmpsAre::Continuous),
            sizes: wire_sizes(),
            // On the BOM, and sold in reels.
            pack_size: ecad_model::objects::bom::PackSizes::parse("25, 100").unwrap(),
            on_bom: Some(true),
            ..Default::default()
        }),
    );
    f.commit(
        "Wire type",
        vec![
            Op::SetStyle {
                layer: ecad_model::objects::styles::StyleLayer::Project,
                catalogue: ecad_model::objects::styles::StyleCatalogue::Wire,
                id: ecad_model::objects::styles::StyleRef::Own(0x1abe1),
                before: None,
                after: Some(inline),
            },
            // With it, a cable type ordered from a supplier.
            Op::SetStyle {
                layer: ecad_model::objects::styles::StyleLayer::Project,
                catalogue: ecad_model::objects::styles::StyleCatalogue::Cable,
                id: ecad_model::objects::styles::StyleRef::Own(0xcab1e),
                before: None,
                after: Some(ecad_model::objects::styles::StyleRecord::new(
                    "Supplied cable",
                    ecad_model::objects::styles::StyleBody::Cable(ecad_model::objects::styles::cable::CableType {
                        // Bought from a supplier, its maker not given yet.
                        part: Some(ecad_model::objects::parts::PartLine {
                            supplier: Some("Cable Shop".parse().unwrap()),
                            supplier_part_no: Some("CS-1".parse().unwrap()),
                            // Not on the BOM: the installer brings it.
                            on_bom: Some(ecad_model::objects::parts::OnBom::LeftOut),
                            ..Default::default()
                        }),
                        armoured: Some(true),
                        rated_voltage: ecad_model::objects::styles::cable::CableVoltage::parse("0.6/1 kV"),
                        sheath: Some("PVC".parse().unwrap()),
                        approval: Some("VDE".parse().unwrap()),
                        supplied: Some(ecad_model::objects::styles::cable::Supplied::Reel),
                        ..Default::default()
                    }),
                )),
            },
            // A saved connector type with every field: a pattern, so its pins are named and nothing in it is an id.
            Op::SetStyle {
                layer: ecad_model::objects::styles::StyleLayer::Project,
                catalogue: ecad_model::objects::styles::StyleCatalogue::Connector,
                id: ecad_model::objects::styles::StyleRef::Own(0xc0a7),
                before: None,
                after: Some(ecad_model::objects::styles::StyleRecord::new(
                    "CAN bus",
                    ecad_model::objects::styles::StyleBody::Connector(Box::new(ecad_model::objects::styles::SavedConnector {
                        connector: ecad_model::objects::devices::Connector {
                            pin_names: ["1", "H", "L"].into_iter().map(|n| n.parse().unwrap()).collect(),
                            pin_descriptions: [("H", "CAN H"), ("L", "CAN L")]
                                .into_iter()
                                .map(|(pin, text)| (pin.parse().unwrap(), text.parse().unwrap()))
                                .collect(),
                            mating: true,
                            ..Default::default()
                        },
                        part: ecad_model::objects::parts::PartLine {
                            manufacturer: Some("Example Works".parse().unwrap()),
                            manufacturer_part_no: Some("EX-CAN".parse().unwrap()),
                            ..Default::default()
                        },
                        accessories: vec![ecad_model::objects::parts::Accessory {
                            part_type: Some(ecad_model::objects::parts::PartType::Cover),
                            half: Some(ecad_model::objects::parts::Half::Plug),
                            ..ecad_model::objects::parts::Accessory::of(ecad_model::objects::parts::PartLine {
                                description: Some("Hood".parse().unwrap()),
                                ..Default::default()
                            })
                        }],
                        layout: Some(ecad_model::objects::styles::ConnectorLayout::Row),
                    })),
                )),
            },
            // With it, a gland type with every field.
            Op::SetStyle {
                layer: ecad_model::objects::styles::StyleLayer::Project,
                catalogue: ecad_model::objects::styles::StyleCatalogue::Gland,
                id: ecad_model::objects::styles::StyleRef::Own(0x91a4d),
                before: None,
                after: Some(ecad_model::objects::styles::StyleRecord::new(
                    "Shield gland",
                    ecad_model::objects::styles::StyleBody::Gland(ecad_model::objects::styles::GlandType {
                        size: Some("M20".parse().unwrap()),
                        diameter_from: Some(ecad_model::geometry::units::Mm(7.5)),
                        diameter_to: Some(ecad_model::geometry::units::Mm(13.0)),
                        for_shielded: Some(true),
                        for_armoured: Some(false),
                        part: Some(ecad_model::objects::parts::PartLine {
                            manufacturer: Some("Gland Works".parse().unwrap()),
                            manufacturer_part_no: Some("GW-20".parse().unwrap()),
                            ..Default::default()
                        }),
                    }),
                )),
            },
            // A part type on the list: its name alone.
            Op::SetStyle {
                layer: ecad_model::objects::styles::StyleLayer::Project,
                catalogue: ecad_model::objects::styles::StyleCatalogue::PartType,
                id: ecad_model::objects::styles::StyleRef::Own(0x9a47),
                before: None,
                after: Some(ecad_model::objects::styles::StyleRecord::new(
                    "Brake",
                    ecad_model::objects::styles::StyleBody::empty(ecad_model::objects::styles::StyleCatalogue::PartType),
                )),
            },
            // What the project keeps of a PLC part: its terminals.
            Op::SetStyle {
                layer: ecad_model::objects::styles::StyleLayer::Project,
                catalogue: ecad_model::objects::styles::StyleCatalogue::PlcPart,
                id: ecad_model::objects::styles::StyleRef::Own(0x9a48),
                before: None,
                after: Some(ecad_model::objects::styles::StyleRecord::new(
                    "EX-SDI2",
                    ecad_model::objects::styles::StyleBody::PlcPart(ecad_model::objects::slot_terminals::PlcPart {
                        manufacturer: Some("Example Works".parse().unwrap()),
                        terminals: Some(slot_terminals()),
                    }),
                )),
            },
            // What the project keeps of a part that it took from a library.
            Op::SetStyle {
                layer: ecad_model::objects::styles::StyleLayer::Project,
                catalogue: ecad_model::objects::styles::StyleCatalogue::Part,
                id: ecad_model::objects::kept_part::part_ref(Some("Example Works"), "EX-09"),
                before: None,
                after: Some(kept_part()),
            },
            // What the project keeps of a terminal type, with the library it came from.
            Op::SetStyle {
                layer: ecad_model::objects::styles::StyleLayer::Project,
                catalogue: ecad_model::objects::styles::StyleCatalogue::TerminalType,
                id: ecad_model::objects::devices::TerminalTypeRef::of(ecad_model::LibraryId(0x11), "terminal_block").style(),
                before: None,
                after: Some(terminal_type()),
            },
            // Values typed for one object: a record that says it is on no list.
            Op::SetStyle {
                layer: ecad_model::objects::styles::StyleLayer::Project,
                catalogue: ecad_model::objects::styles::StyleCatalogue::Wire,
                id: ecad_model::objects::styles::StyleRef::Own(0x91a4e),
                before: None,
                after: Some(ecad_model::objects::styles::StyleRecord::custom(ecad_model::objects::styles::StyleBody::Wire(Default::default()))),
            },
        ],
    );
    // An additional main symbol of c1: its symbol drawn again, showing its point A1 there.
    let (extra_rep, extra_item): (ecad_model::RepresentationId, ecad_model::ItemId) = (f.ids.fresh(), f.ids.fresh());
    let (instance, main) = {
        let doc = f.ledger.document();
        let (_, r) = doc.representations_of(Subject::Device(c1)).find(|(_, r)| r.form == Form::Symbol).expect("c1's symbol");
        (doc.items()[&r.items[0]].clone(), r.clone())
    };
    let mut drawn = instance.clone();
    if let ItemKind::Symbol(s) = &mut drawn.kind {
        s.placement.origin = Pt::new(100.0, 60.0);
    }
    f.commit(
        "Additional main symbol",
        vec![
            Op::AddItem { id: extra_item, item: drawn },
            Op::LinkRepresentation {
                id: extra_rep,
                rep: Representation {
                    role: ecad_model::Role::Part(ecad_model::PartRole::Additional),
                    items: vec![extra_item],
                    connection_points: [(t1[0], Pt::new(0.0, 0.0))].into_iter().collect(),
                    texts: Default::default(),
                    description: None,
                    ..main
                },
            },
        ],
    );
    // A busbar and one run of it: a wire whose busbar is the busbar device.
    let (bar, run, run_net, run_conductor): (DeviceId, WireId, NetId, ConductorId) = (f.ids.fresh(), f.ids.fresh(), f.ids.fresh(), f.ids.fresh());
    let busbar = ecad_model::objects::devices::Busbar {
        poles: Some(ecad_model::objects::devices::Poles::Three),
        rated_current: Some(ecad_model::geometry::units::Amps(63.0)),
    };
    f.commit(
        "Busbar",
        vec![
            Op::CreateDevice { id: bar, device: Device { device_type: DeviceType::Busbar(busbar), ..Device::default() } },
            Op::CreateWire { id: run, wire: Wire { busbar: Some(bar), ..Wire::new(run_net, run_conductor, t2[1], t3[0]) } },
        ],
    );
    // A revision cloud: a closed polyline whose segments bulge.
    let cloud: ItemId = f.ids.fresh();
    let outline = vec![Pt::new(10.0, 40.0), Pt::new(60.0, 40.0), Pt::new(60.0, 70.0), Pt::new(10.0, 70.0)];
    let bulges = ecad_model::Bulges::from_values([0.52, 0.52, 0.52, -0.52]);
    f.commit(
        "REVCLOUD",
        vec![Op::AddItem {
            id: cloud,
            item: Item::new(page, style(layer), ItemKind::Primitive(Primitive::Polyline { vertices: outline, closed: true, bulges })),
        }],
    );
    // An analogue input slot's channel 0, with the voltage input, its return and the sensor supply.
    let ai: DeviceId = f.ids.fresh();
    let module = {
        use ecad_model::objects::plc::*;
        PlcSlot::new(PlcType::AnalogIn, vec![ChannelGroup::new(Signal::AnalogIn(AnalogSignal::Voltage0To10), 1)])
    };
    let mut ops = vec![Op::CreateDevice { id: ai, device: Device { device_type: DeviceType::PlcSlot(module), ..Device::default() } }];
    for (n, role) in [
        ecad_model::ChannelRole::VoltagePlus,
        ecad_model::ChannelRole::VoltageMinus,
        ecad_model::ChannelRole::SensorSupply,
        ecad_model::ChannelRole::CurrentPlus,
    ]
    .into_iter()
    .enumerate()
    {
        ops.push(Op::AddConnectionPoint {
            id: f.ids.fresh(),
            connection_point: ConnectionPoint {
                owner: ai.into(),
                label: Some((n + 1).to_string().parse().unwrap()),
                key: Some(ecad_model::PointKey::Channel { index: 0, role }),
                accepts: Default::default(),
                polarity: None,
                protective_earth: false,
                not_used: false,
                heading: None,
                seat: None,
                test_pulse: None,
                role: None,
            },
        });
    }
    f.commit("AI channel points", ops);
    // Required fields: the company's rule in a standard, the project's over it.
    {
        use ecad_model::objects::fields::{FieldId, FieldName, FieldRule, RuleLevel};
        let mut ops = ecad_model::objects::library::fixture(ecad_model::LibraryId(0x5a1), "House".parse().unwrap());
        // The standard below has everything a library of a project can have.
        if let Some(Op::SetLibrary { after: Some(library), .. }) = ops.get_mut(1) {
            (library.short, library.version) = (Some("iso".parse().unwrap()), Some("1".parse().unwrap()));
            library.off.insert(ecad_model::LibraryGroup::Panel);
            let copy = library.copy.as_mut().unwrap();
            copy.values.insert("symbol.coil.prefix".into(), "K".into());
            copy.field_values.entry(ecad_model::StyleCatalogue::Text).or_default().insert("height".into(), "2.5".into());
            let row = [("name", "L1"), ("prefix", "L1-")].map(|(k, v)| (k.to_string(), v.to_string()));
            let coil = ecad_model::objects::library::StandIn { key: "wide_coil".parse().unwrap(), symbol: ecad_model::DefinitionId(0x5a2) };
            copy.replaces.insert("coil".parse().unwrap(), coil);
            copy.lists.entry(ecad_model::LayerList::Potentials).or_default().insert("L1".parse().unwrap(), row.into());
        }
        let company = FieldRule { required: Some(true), ..FieldRule::default() };
        let project = FieldRule { required: Some(false), name: Some(FieldName::new("Article No").unwrap()), ..FieldRule::default() };
        ops.extend([
            Op::SetFieldRule { at: RuleLevel::Standard, field: FieldId::PartSupplier, before: None, after: Some(company) },
            Op::SetFieldRule { at: RuleLevel::Project, field: FieldId::PartOrderCode, before: None, after: Some(project) },
        ]);
        f.commit("Field rules", ops);
    }
    // A user field of a device named by the project, and a value in one of each type's.
    {
        use ecad_model::UserFieldKind;
        use ecad_model::objects::fields::{FieldId, FieldName, FieldRule, Object, RuleLevel};
        let doc = f.ledger.document();
        let user = ecad_model::UserValues::from([(ecad_model::UserFieldNo::One, "3".parse().unwrap())]);
        let name = |name: &str| FieldRule { name: Some(FieldName::new(name).unwrap()), ..FieldRule::default() };
        let mut ops = vec![Op::SetFieldRule {
            at: RuleLevel::Project,
            field: FieldId::User(Object::Device, ecad_model::UserFieldNo::One),
            before: None,
            after: Some(name("Panel row")),
        }];
        // One of each kind: a number that prints in the project, a list in the standard.
        let number = FieldRule { kind: Some(UserFieldKind::Number), prints: Some(true), ..name("Torque, Nm") };
        ops.push(Op::SetFieldRule {
            at: RuleLevel::Project,
            field: FieldId::User(Object::TerminalBlock, ecad_model::UserFieldNo::One),
            before: None,
            after: Some(number),
        });
        let list = UserFieldKind::List(vec!["Shop".parse().unwrap(), "Site".parse().unwrap()]);
        let list = FieldRule { kind: Some(list), prints: Some(false), ..name("Fitted") };
        ops.push(Op::SetFieldRule {
            at: RuleLevel::Standard,
            field: FieldId::User(Object::Wire, ecad_model::UserFieldNo::One),
            before: None,
            after: Some(list),
        });
        let (id, before) = doc.wires().iter().next().map(|(id, x)| (*id, x.clone())).unwrap();
        ops.push(Op::ModifyWire { id, before: before.clone(), after: ecad_model::Wire { user: user.clone(), ..before } });
        let strip = |d: &ecad_model::Device| matches!(&d.device_type, ecad_model::DeviceType::TerminalStrip(s) if s.blocks().next().is_some());
        let (id, before) = doc.devices().iter().find(|(id, d)| **id != f.c1 && strip(d)).map(|(id, d)| (*id, d.clone())).unwrap();
        let mut after = before.clone();
        if let ecad_model::DeviceType::TerminalStrip(s) = &mut after.device_type {
            s.blocks_mut().next().unwrap().user = user.clone();
        }
        ops.push(Op::ModifyDevice { id, before, after });
        let before = doc.project().locations.first().unwrap().clone();
        let after = ecad_model::ListEntry { user: user.clone(), ..before.clone() };
        ops.push(Op::ModifyDesignation {
            before: ecad_model::DesignationEntry::Location(before),
            after: ecad_model::DesignationEntry::Location(after),
        });
        let before = doc.devices()[&f.c1].clone();
        ops.push(Op::ModifyDevice { id: f.c1, before: before.clone(), after: ecad_model::Device { user: user.clone(), ..before } });
        let (id, before) = doc.cables().iter().next().map(|(id, x)| (*id, x.clone())).unwrap();
        ops.push(Op::ModifyCable { id, before: before.clone(), after: ecad_model::Cable { user: user.clone(), ..before } });
        let (id, before) = doc.enclosures().iter().next().map(|(id, x)| (*id, x.clone())).unwrap();
        ops.push(Op::ModifyEnclosure { id, before: before.clone(), after: ecad_model::Enclosure { user: user.clone(), ..before } });
        let (id, before) = doc.loose_parts().iter().next().map(|(id, x)| (*id, x.clone())).unwrap();
        ops.push(Op::ModifyLoosePart {
            id,
            before: before.clone(),
            after: ecad_model::objects::loose_part::LoosePart { user: user.clone(), ..before },
        });
        let before = doc.pages()[&f.page].clone();
        ops.push(Op::ModifyPage { id: f.page, before: before.clone(), after: ecad_model::Page { user, ..before } });
        f.commit("User fields", ops);
    }
    // A check off in the standard and on in the project, and two rows ignored: one about a device, one a count.
    {
        use ecad_model::objects::checks::{About, CheckKind, Finding, Ignore};
        use ecad_model::objects::fields::RuleLevel;
        let ignored = |finding: Finding, reason: Option<&str>| Op::SetIgnore {
            finding,
            before: None,
            after: Some(Ignore { reason: reason.map(|r| r.parse().unwrap()) }),
        };
        f.commit(
            "Checks",
            vec![
                Op::SetCheckSwitch { at: RuleLevel::Standard, check: CheckKind::OpenEnd, before: None, after: Some(false) },
                Op::SetCheckSwitch { at: RuleLevel::Project, check: CheckKind::OpenEnd, before: None, after: Some(true) },
                ignored(Finding::new(CheckKind::LoadShorted, [About::Device(c1)], ["A1".into(), "A2".into()]), Some("As built")),
                ignored(Finding::new(CheckKind::Unnumbered, [], ["12".into()]), None),
            ],
        );
    }
    // Orders on the BOM: a pack size picked at a location, a quantity typed for the whole project, and one in words. Its own
    // order: a group, a part placed in it and moved, and one placed among those waiting.
    {
        use ecad_model::objects::bom::{BomGroup, BomRowId, OrderAmount, OrderQty, RowCounts, RowOwner, RowPart, Section, Total, TypedOrder};
        use ecad_model::objects::item_order::{ItemGroup, ItemPlace, Place};
        let at = f.ledger.document().project().locations.first().map(|l| l.id);
        let number = |pn: &str, counts| RowPart::Number {
            manufacturer: Some("acme".parse().unwrap()),
            manufacturer_part_no: pn.parse().unwrap(),
            description: None,
            counts,
        };
        let kept =
            |section, group, part, order| Op::SetBomOrder { row: Box::new(BomRowId { section, group, part }), before: None, after: Some(order) };
        let typed = |text: &str, metres, typed_for| OrderQty::Typed(TypedOrder { amount: OrderAmount::parse(text, metres).unwrap(), typed_for });
        let pack_size = OrderQty::PacksOf(ecad_model::objects::loose_part::Pack::new(5).unwrap());
        let wire =
            RowPart::Wire { manufacturer: None, manufacturer_part_no: "w-1".parse().unwrap(), size: Some("1.5".parse().unwrap()), colour: None };
        let own = RowPart::Of { owner: RowOwner::Device(c1), description: None };
        let id: ecad_model::BomGroupId = f.ids.fresh();
        let group = |name: &str| Some(Box::new(ItemGroup { name: name.parse().unwrap(), at: Place::new("P").unwrap() }));
        let at_place = |group, at: &str| Some(Box::new(ItemPlace { group, at: Place::new(at).unwrap() }));
        let placed = Box::new(number("tb-1", RowCounts::Pieces));
        f.commit(
            "BOM orders",
            vec![
                kept(Section::Parts, BomGroup::Location(at), number("tb-1", RowCounts::Pieces), pack_size),
                Op::SetBomGroup { id, before: None, after: group("Enclosure") },
                Op::SetBomPlace { part: placed.clone(), before: None, after: at_place(Some(id), "P") },
                Op::SetBomPlace { part: Box::new(own.clone()), before: None, after: at_place(None, "Pa~") },
                Op::SetBomPlace { part: placed, before: at_place(Some(id), "P"), after: at_place(Some(id), "R") },
                Op::SetBomGroup { id, before: group("Enclosure"), after: group("Box") },
                kept(Section::Parts, BomGroup::Project, own, typed("2", false, Total::new(1000))),
                kept(Section::WiresAndCables, BomGroup::Project, wire, typed("1 x 25 m reel", true, None)),
            ],
        );
    }
    // Output sets: one made, its settings changed and a page and a report's sheets taken out, and one made and removed.
    {
        use ecad_model::objects::output_set::*;
        let pages = f.ledger.document().page_order();
        let set = |name: &str| OutputSet {
            settings: OutputSettings {
                name: name.parse().unwrap(),
                format: OutputFormat::Pdf,
                dxf_version: DxfVersion::V2018,
                explode: false,
                black: true,
                line_weights: true,
                regular_text: false,
                watermark: false,
                print_date: true,
                without: Default::default(),
                release: false,
            },
            left_out: Default::default(),
        };
        let (id, gone): (OutputSetId, OutputSetId) = (f.ids.fresh(), f.ids.fresh());
        let (customer, site) = (set("Customer"), set("Site"));
        let before = customer.settings.clone();
        let after = OutputSettings {
            format: OutputFormat::Dxf,
            dxf_version: DxfVersion::V2013,
            explode: true,
            without: PrintLayer::ALL.iter().copied().collect(),
            release: true,
            ..before.clone()
        };
        let out = |page, what| Op::SetOutputPage { id, page, before: None, after: Some(what) };
        f.commit(
            "Output sets",
            vec![
                Op::CreateOutputSet { id, set: customer },
                Op::CreateOutputSet { id: gone, set: site.clone() },
                Op::ModifyOutputSet { id, before, after },
                out(pages[0], LeftOut::Page),
                out(pages[1], LeftOut::Sheets([1, 2].into())),
                Op::DeleteOutputSet { id: gone, set: site },
            ],
        );
    }
    // Reports: the ready-made wire list changed, one with every choice made, and one made and removed.
    {
        use ecad_model::objects::report::*;
        let shipped = ready_made(WIRE_LIST).unwrap();
        let line = |field, test| FilterLine { field: Some(field), test };
        let value = |v: &str| FilterValue::new(v).unwrap();
        let every = Report {
            name: "Panel wires".parse().unwrap(),
            lists: Lists::Wires(Choices {
                columns: vec![
                    ReportColumn { field: WireColumn::WireNumber, heading: None },
                    ReportColumn { field: WireColumn::From, heading: Some("Start".parse().unwrap()) },
                ],
                filter: vec![
                    line(WireColumn::CrossSection, Test::Is(value("0.75"))),
                    line(WireColumn::Colour, Test::IsNot(value("BU"))),
                    line(WireColumn::To, Test::Contains(value("-X"))),
                    line(WireColumn::Cable, Test::IsBlank),
                    line(WireColumn::WireNumber, Test::IsNotBlank),
                    FilterLine { field: None, test: Test::Contains(value("K1")) },
                ],
                sort: vec![SortLine { field: WireColumn::From, descending: true }],
                group: Some(GroupLine { field: WireColumn::FromDevice, new_sheet: true }),
            }),
            place: Place::Location(LocationId(77)),
            roll_up: RollUp::Two,
            join: true,
            form: ecad_model::objects::report::Form::Ruled,
            release: Some(true),
            origin: Some(origin_of("wire_list")),
        };
        let between = Report { place: Place::BetweenCabinets, ..every.clone() };
        let (id, gone): (ReportId, ReportId) = (f.ids.fresh(), f.ids.fresh());
        f.commit(
            "Reports",
            vec![
                Op::CreateReport { id: WIRE_LIST, report: Report { roll_up: RollUp::One, ..shipped } },
                Op::CreateReport { id, report: between.clone() },
                Op::ModifyReport { id, before: between.clone(), after: every },
                Op::CreateReport { id: gone, report: between.clone() },
                Op::DeleteReport { id: gone, report: between },
            ],
        );
    }
    // A symbol link: c1 drawn a second time beside its symbol, the two joined, the first leading.
    {
        let doc = f.ledger.document();
        let (lead, r) = doc.representations_of(Subject::Device(c1)).find(|(_, r)| r.form == Form::Symbol).map(|(id, r)| (id, r.clone())).unwrap();
        let mut item = doc.items()[&r.items[0]].clone();
        if let ItemKind::Symbol(s) = &mut item.kind {
            s.placement.origin = Pt::new(s.placement.origin.x + 20.0, s.placement.origin.y);
        }
        let before = doc.devices()[&c1].clone();
        let (second, item_id): (RepresentationId, ItemId) = (f.ids.fresh(), f.ids.fresh());
        let rep = Representation { items: vec![item_id], texts: Default::default(), description: None, ..r };
        let after = Device {
            symbol_links: vec![ecad_model::objects::symbol_link::SymbolLink { symbols: vec![lead, second] }],
            has_polarity: Some(true),
            ..before.clone()
        };
        f.commit(
            "Symbol link",
            vec![Op::AddItem { id: item_id, item }, Op::LinkRepresentation { id: second, rep }, Op::ModifyDevice { id: c1, before, after }],
        );
    }
    // A cable mark: a twist drawn on the text cable's core, a symbol with no connection points.
    {
        let doc = f.ledger.document();
        let r = doc.representations_of(Subject::Device(c1)).find(|(_, r)| r.form == Form::Symbol).map(|(_, r)| r.clone()).unwrap();
        let style = doc.items()[&r.items[0]].style.clone();
        let mut twist = Definition::new(DefinitionName::new("Twisted pair").unwrap());
        twist.graphics = vec![
            Primitive::Line { a: Pt::new(-2.5, -3.0), b: Pt::new(2.5, 3.0) }.into(),
            Primitive::Line { a: Pt::new(2.5, -3.0), b: Pt::new(-2.5, 3.0) }.into(),
        ];
        let (def, item, rep): (DefinitionId, ItemId, RepresentationId) = (f.ids.fresh(), f.ids.fresh(), f.ids.fresh());
        let placement = Placement { origin: Pt::new(60.0, 40.0), rotation: geometry::units::Radians(0.0), mirror: false, scale: 1.0 };
        f.commit(
            "Cable mark",
            vec![
                Op::EmbedDefinition { id: def, definition: twist },
                Op::AddItem { id: item, item: Item::new(r.page, style, ItemKind::Symbol(SymbolInstance { definition: def, placement })) },
                Op::LinkRepresentation {
                    id: rep,
                    rep: Representation {
                        texts: Default::default(),
                        description: None,
                        subject: Subject::Cable(cable),
                        page: r.page,
                        form: Form::Symbol,
                        role: Role::CableMark,
                        items: vec![item],
                        connection_points: Default::default(),
                        locked: false,
                        draws: Default::default(),
                    },
                },
            ],
        );
    }
    // An IO-Link port's points: C, RES, US, M.
    {
        let iol: DeviceId = f.ids.fresh();
        let module = {
            use ecad_model::objects::plc::*;
            PlcSlot::new(PlcType::IoLink, vec![ChannelGroup::new(Signal::IoLink, 1)])
        };
        let mut ops = vec![Op::CreateDevice { id: iol, device: Device { device_type: DeviceType::PlcSlot(module), ..Device::default() } }];
        for (n, role) in
            [ecad_model::ChannelRole::Comm, ecad_model::ChannelRole::Reserved, ecad_model::ChannelRole::PortSupply, ecad_model::ChannelRole::Ground]
                .into_iter()
                .enumerate()
        {
            ops.push(Op::AddConnectionPoint {
                id: f.ids.fresh(),
                connection_point: ConnectionPoint {
                    owner: iol.into(),
                    label: Some((4 * n + 1).to_string().parse().unwrap()),
                    key: Some(ecad_model::PointKey::Channel { index: 0, role }),
                    accepts: Default::default(),
                    polarity: None,
                    protective_earth: false,
                    not_used: false,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                    role: None,
                },
            });
        }
        f.commit("IO-Link port points", ops);
    }
    // The busbar laid across the device on the rail (one device: at both ends), with a note.
    {
        let doc = f.ledger.document();
        let (rail, enclosure) = doc.panel_items().iter().find(|(_, it)| it.is_rail()).map(|(id, it)| (*id, it.enclosure)).unwrap();
        let device = doc
            .representations()
            .values()
            .find_map(|r| match (&r.form, r.subject) {
                (Form::Footprint(_), Subject::Device(d)) => Some(d),
                _ => None,
            })
            .unwrap();
        let item = PanelItem {
            enclosure,
            face: ecad_model::objects::panel::Face::Plate,
            kind: ecad_model::objects::panel::PanelItemKind::Busbar {
                device: bar,
                rail,
                ends: ecad_model::objects::panel::BusbarEnds::Between { from: device, to: device },
                edge: ecad_model::objects::panel::BusbarEdge::Bottom,
            },
            note: Some("Busbar".parse().unwrap()),
            plate: None,
            in_3d: None,
        };
        let id = f.ids.fresh();
        f.commit("Busbar", vec![Op::CreatePanelItem { id, item }]);
    }
    // A second rail and a page of the band holding both rails.
    {
        use ecad_model::geometry::units::Mm;
        use ecad_model::objects::panel::{Axis, Crop, Face, FacePt, PanelView, RailProfile, Scale, Shows, View};
        let doc = f.ledger.document();
        let (rail, enclosure) = doc.panel_items().iter().find(|(_, it)| it.is_rail()).map(|(id, it)| (*id, it.enclosure)).unwrap();
        let index = doc.page_order().len();
        let (second, band): (PanelItemId, PageId) = (f.ids.fresh(), f.ids.fresh());
        let item = PanelItem {
            enclosure,
            face: ecad_model::objects::panel::Face::Plate,
            kind: ecad_model::objects::panel::PanelItemKind::Rail {
                from: FacePt::new(20.0, 400.0),
                length: Mm(500.0),
                axis: Axis::Horizontal,
                profile: RailProfile::Ts35x7_5,
                part: Default::default(),
            },
            note: None,
            plate: None,
            in_3d: None,
        };
        let view = PanelView {
            shows: Shows::Part { face: Face::Plate, crop: Crop::Rails { first: rail, last: second } },
            cable_entry: Default::default(),
            device_detail: Default::default(),
            holes_from: None,
        };
        let page = Page { kind: PageKind::PanelLayout { enclosure, scale: Scale::S2, view }, ..Page::titled("Panel +CP1 rails 1, 2").unwrap() };
        f.commit("Rail band page", vec![Op::CreatePanelItem { id: second, item }, Op::AddPage { id: band, page, index }]);
        // The side walls on a page of their own, with a hole in one of them.
        let (walls, hole): (PageId, PanelItemId) = (f.ids.fresh(), f.ids.fresh());
        let views = [View::Face(Face::LeftOutside), View::Face(Face::RightInside)].into_iter().collect();
        let view = PanelView { shows: Shows::Whole { views, overview: false }, ..Default::default() };
        let page = Page { kind: PageKind::PanelLayout { enclosure, scale: Scale::S5, view }, ..Page::titled("Panel +CP1 views").unwrap() };
        let kind = ecad_model::objects::panel::PanelItemKind::CutOut {
            at: FacePt::new(80.0, 300.0),
            shape: ecad_model::objects::panel::CutOutShape::Round { diameter: Mm(22.5) },
        };
        let item = PanelItem { enclosure, face: Face::RightOutside, kind, note: None, plate: None, in_3d: None };
        f.commit("Side walls page", vec![Op::CreatePanelItem { id: hole, item }, Op::AddPage { id: walls, page, index: index + 1 }]);
        // A gland plate in the bottom with a hole in it, and the drilling pages of that side and of the plate by itself.
        use ecad_model::objects::panel::{CutOutShape, FaceCorner, PanelItemKind, PlateUse, Size2};
        let (plate, gland, drilling, own): (PanelItemId, PanelItemId, PageId, PageId) = (f.ids.fresh(), f.ids.fresh(), f.ids.fresh(), f.ids.fresh());
        let on_bottom = |on, kind| PanelItem { enclosure, face: Face::BottomOutside, kind, note: None, plate: on, in_3d: None };
        let at = FacePt::new(150.0, 100.0);
        let part = ecad_model::objects::parts::PartLine { manufacturer_part_no: Some("GP-1".parse().unwrap()), ..Default::default() };
        let fitted = PanelItemKind::FittedPlate { usage: PlateUse::Gland, at, size: Size2::new(200.0, 100.0), part };
        let seen = ecad_model::objects::panel::in_3d::ItemIn3d::FittedPlate {
            face: Face::BottomOutside,
            at,
            size: Size2::new(200.0, 110.0),
            part_no: Some("GP-1".parse().unwrap()),
        };
        let entry = PanelItemKind::CutOut { at, shape: CutOutShape::Round { diameter: Mm(20.5) } };
        let shows = Shows::Whole { views: [View::Face(Face::BottomOutside)].into_iter().collect(), overview: false };
        let view = PanelView { shows, holes_from: Some(FaceCorner::BottomLeft), ..Default::default() };
        let page = Page { kind: PageKind::PanelLayout { enclosure, scale: Scale::S5, view }, ..Page::titled("Panel +CP1 drilling").unwrap() };
        let view = PanelView::of_plate(plate, FaceCorner::TopLeft);
        let by_itself = Page { kind: PageKind::PanelLayout { enclosure, scale: Scale::S1, view }, ..Page::titled("Panel +CP1 gland plate").unwrap() };
        f.commit(
            "Gland plate and its drilling page",
            vec![
                Op::CreatePanelItem { id: plate, item: PanelItem { in_3d: Some(seen), ..on_bottom(None, fitted) } },
                Op::CreatePanelItem { id: gland, item: on_bottom(Some(plate), entry) },
                Op::AddPage { id: drilling, page, index: index + 2 },
                Op::AddPage { id: own, page: by_itself, index: index + 3 },
            ],
        );
    }
    // Keys whose UTF-8 and UTF-16 orders differ (U+FF5E sorts before U+1F600 in UTF-8 only).
    for (key, value) in [("note", "-K1"), ("\u{FF5E}wave", "w"), ("\u{1F600}smile", "s"), ("Bezeichnung-ä", "ä")] {
        f.commit("Set property", vec![Op::SetProperty { object: ObjectRef::Device(c1), key: key.into(), before: None, after: Some(value.into()) }]);
    }
    // The language its pages print in, not the default.
    let german = Op::SetProperty { object: ObjectRef::Project, key: "print.language".into(), before: None, after: Some("german".into()) };
    f.commit("Drawing language", vec![german]);
    let ops = ratings(f.ledger.document());
    f.commit("Rating", ops);
    // A change, and a Restore of the state before it.
    let note = |before: Option<&str>, after: Option<&str>| Op::SetProperty {
        object: ObjectRef::Device(c1),
        key: "note2".into(),
        before: before.map(Into::into),
        after: after.map(Into::into),
    };
    f.commit("Set property", vec![note(None, Some("later"))]);
    f.time += 1000;
    f.ledger.commit_restore(Author::User, "Restore \"Rating\"", vec![note(Some("later"), None)], Some(f.time), Passes::default()).unwrap();
    let at = f.ledger.head();
    f.commit("Name version", vec![Op::NameVersion { name: ecad_model::PointName::version("review-1").unwrap(), at, description: None }]);
    f.time += 1000;
    f.ledger.undo_at(Author::User, Some(f.time)).unwrap();
    f.time += 1000;
    f.ledger.redo_at(Author::Agent("assistant".into()), Some(f.time)).unwrap();
    f
}

/// One device of every device type (and of every power-supply, protection and switching kind), each field set;
/// `the_fixture_holds_every_device_group_and_kind` checks it holds them all.
/// A device's type is the model's own `DeviceType`, stored as it is (no mirror in the records):
/// these literals list every field with no `..`, so a field added to a device type does not
/// compile until it is named here, and the pinned head hash then shows the format changed.
fn device_types(f: &mut Fixture) -> Vec<Op> {
    use ecad_model::geometry::units::{Amps, Current, KiloAmps, MilliAmps, Percent, RatedVoltage, VoltAmps, Volts, Watts};
    use ecad_model::naming::text::Text;
    use ecad_model::objects::devices::*;
    use ecad_model::objects::plc::*;
    use ecad_model::objects::signal_range::SignalRange;
    let v = |volts: f64, current: Current| Some(RatedVoltage { volts: Volts(volts), current });
    let contacts = || {
        ContactSet::new(vec![
            ContactEntry { poles: ContactPoles::Count(std::num::NonZeroU8::new(3).unwrap()), kind: PoleKind::No, power: true, delayed: false },
            ContactEntry {
                poles: ContactPoles::Labels([ContactLabel::new("21").unwrap(), ContactLabel::new("22").unwrap()]),
                kind: PoleKind::Nc,
                power: false,
                delayed: false,
            },
            // A delayed change-over with its three labels (common, NC side, NO side).
            ContactEntry {
                poles: ContactPoles::Changeover([
                    ContactLabel::new("31").unwrap(),
                    ContactLabel::new("32").unwrap(),
                    ContactLabel::new("34").unwrap(),
                ]),
                kind: PoleKind::Co,
                power: false,
                delayed: true,
            },
        ])
    };
    let fuse =
        || Fuse { rated_current: Some(Amps(10.0)), class: Some(FuseClass::Gg), size: None, breaking: Some(KiloAmps(50.0)), rated_voltage: None };
    let (node, cpu): (DeviceId, DeviceId) = (f.ids.fresh(), f.ids.fresh());
    let types = vec![
        (cpu, DeviceType::PlcNode(PlcNode::default())),
        (
            node,
            DeviceType::PlcNode(PlcNode {
                cpu: Some(cpu),
                address_style: Some(AddressStyle::ByteBit),
                slots: Some(12),
                first_slot: Some(ecad_model::objects::plc::FirstNumber::Zero),
                start: ecad_model::objects::plc::IoStart { input: Some(0), output: Some(256) },
            }),
        ),
        (
            f.ids.fresh(),
            DeviceType::PlcSlot(PlcSlot {
                node: Some(node),
                slot_number: Some(2),
                plc_type: PlcType::Drive(Drive { kind: DriveKind::Servo, axes: 2 }),
                groups: Vec::new(),
                attributes: SlotAttributes { safety_rated: true, intrinsically_safe: true, calibration_certificate: true },
                address: AddressPin { start: ecad_model::objects::plc::IoStart { input: Some(4), output: Some(16) }, size: Some(8) },
                supply: v(24.0, Current::Dc),
                power: Some(Watts(12.0)),
                backplane_capacity: Some(MilliAmps(1500.0)),
                backplane_current_drawn: None,
                first_channel: Some(ecad_model::objects::plc::FirstNumber::One),
                pins: Some(ecad_model::objects::plc::PinLayout::Channel),
                channel_bytes: Some(4),
                address_style: Some(ecad_model::objects::plc::AddressStyle::Slot),
                terminals: Some(slot_terminals()),
            }),
        ),
        (
            f.ids.fresh(),
            DeviceType::PlcSlot(PlcSlot::new(
                PlcType::Cpu(ecad_model::objects::plc::Cpu { family: Some(Text::new("S7-1500").unwrap()) }),
                Vec::new(),
            )),
        ),
        (f.ids.fresh(), DeviceType::PlcSlot(PlcSlot::new(PlcType::Coupler, Vec::new()))),
        // A mixed slot: digital inputs, one of them reading a thermocouple over its range and stated to be an ordinary channel, and an output that is not used.
        (f.ids.fresh(), {
            let mut m = PlcSlot::new(
                PlcType::Mixed,
                vec![ChannelGroup::new(Signal::DigitalIn(DigitalSignal::Dc24v), 2), ChannelGroup::new(Signal::DigitalOut(DigitalSignal::Relay), 1)],
            );
            m.backplane_current_drawn = Some(MilliAmps(0.0));
            m.edit_channel(1, |c| {
                c.signal = Some(Signal::AnalogIn(AnalogSignal::ThermocoupleK));
                c.range = SignalRange::parse("-50..1200 °C").ok();
                c.safety = Some(ChannelSafety::Standard);
                c.test_pulse = Some(ecad_model::objects::test_pulse::PointPulse {
                    pulse_use: ecad_model::objects::test_pulse::PulseUse::Gives,
                    name: "T1".parse().unwrap(),
                    from: None,
                });
            });
            m.edit_channel(2, |c| c.not_used = true);
            DeviceType::PlcSlot(m)
        }),
        (
            f.ids.fresh(),
            DeviceType::PowerSupply(PowerSupply::Psu(Psu {
                input: v(230.0, Current::Ac),
                output: v(24.0, Current::Dc),
                output_current: Some(Amps(5.0)),
                output_power: Some(Watts(120.0)),
                rated_frequency: None,
                input_current: None,
                efficiency: None,
            })),
        ),
        (
            f.ids.fresh(),
            DeviceType::PowerSupply(PowerSupply::Transformer(Transformer {
                input: v(11_000.0, Current::Ac),
                output: v(400.0, Current::Ac),
                rated_power: Some(VoltAmps(630_000.0)),
                output_current: Some(Amps(909.0)),
                phases: Some(Phases::Three),
                rated_frequency: None,
                impedance_voltage: None,
                vector_group: ecad_model::objects::devices::VectorGroup::parse("Dyn11"),
            })),
        ),
        (f.ids.fresh(), DeviceType::Protection(Protection::Fuse(SingleFuse { rating: fuse(), serves: None }))),
        (
            f.ids.fresh(),
            DeviceType::Protection(Protection::FuseTerminalBlock(SingleFuse {
                rating: fuse(),
                serves: Some(ecad_model::objects::devices::protection::Serves::new("PLC supply").unwrap()),
            })),
        ),
        (
            f.ids.fresh(),
            DeviceType::Protection(Protection::Mcb(Breaker {
                rated_current: Some(Amps(16.0)),
                curve: Some(TripCurve::C),
                breaking: Some(KiloAmps(6.0)),
                poles: Some(Poles::Three),
                rated_voltage: None,
                contacts: contacts(),
                contact_table: None,
                contact_table_descriptions: None,
                contact_table_rows: None,
            })),
        ),
        (
            f.ids.fresh(),
            DeviceType::Protection(Protection::Rcd(Rcd {
                rated_current: Some(Amps(40.0)),
                residual: Some(MilliAmps(30.0)),
                residual_type: None,
                conditional_short_circuit: None,
                poles: Some(Poles::Four),
                rated_voltage: None,
                contacts: contacts(),
                contact_table: None,
                contact_table_descriptions: None,
                contact_table_rows: None,
            })),
        ),
        (
            f.ids.fresh(),
            DeviceType::Protection(Protection::Rcbo(Rcbo {
                rated_current: Some(Amps(20.0)),
                curve: Some(TripCurve::B),
                residual: Some(MilliAmps(30.0)),
                residual_type: None,
                breaking: Some(KiloAmps(10.0)),
                poles: Some(Poles::OneN),
                rated_voltage: None,
                contacts: contacts(),
                contact_table: None,
                contact_table_descriptions: None,
                contact_table_rows: None,
            })),
        ),
        (
            f.ids.fresh(),
            DeviceType::Protection(Protection::FuseBank(FuseBank {
                ways: 2,
                outputs: [(1, fuse()), (2, fuse())].into_iter().collect(),
                // What output 1 supplies.
                serves: [(1, "PLC supply".parse().unwrap())].into_iter().collect(),
                // Output 1's own designation.
                marks: [(1, "F01".parse().unwrap())].into_iter().collect(),
            })),
        ),
        (
            f.ids.fresh(),
            DeviceType::Protection(Protection::MotorBreaker(MotorBreaker {
                rated_current: None,
                current_range: Some(CurrentRange { low: Amps(2.5), high: Amps(4.0) }),
                trip_class: None,
                breaking: Some(KiloAmps(50.0)),
                poles: None,
                rated_voltage: None,
                contacts: contacts(),
                contact_table: Some(ContactTable::Right),
                contact_table_descriptions: Some(TableDescriptions::Shown),
                contact_table_rows: Some(TableRows::All),
            })),
        ),
        (
            f.ids.fresh(),
            DeviceType::Protection(Protection::Overload(Overload {
                current_range: Some(CurrentRange { low: Amps(2.5), high: Amps(4.0) }),
                trip_class: Some(TripClass::Class10),
                contacts: contacts(),
                contact_table: None,
                contact_table_descriptions: None,
                contact_table_rows: None,
            })),
        ),
        (
            f.ids.fresh(),
            DeviceType::Protection(Protection::ElectronicProtector(ElectronicProtector {
                channels: 4,
                settings: [(1, Amps(4.0)), (2, Amps(6.0))].into(),
                current_range: Some(CurrentRange { low: Amps(1.0), high: Amps(10.0) }),
                poles: None,
                rated_voltage: None,
                contacts: contacts(),
                contact_table: None,
                contact_table_descriptions: None,
                contact_table_rows: None,
            })),
        ),
        (
            f.ids.fresh(),
            DeviceType::Switching(Switching {
                operator: Operator::Coil(Control { voltage: v(24.0, Current::Dc), power: Some(Watts(3.5)) }),
                ac3_current: Some(Amps(12.0)),
                ac3_power: Some(Watts(5500.0)),
                operational_voltage: None,
                thermal_current: None,
                insulation_voltage: None,
                contacts: contacts(),
                contact_table: Some(ContactTable::At { dx: 12.5, dy: -4.0 }),
                contact_table_descriptions: Some(TableDescriptions::Hidden),
                contact_table_rows: Some(TableRows::Used),
            }),
        ),
        (
            f.ids.fresh(),
            DeviceType::Switching(Switching {
                operator: Operator::SolidState(Control { voltage: v(24.0, Current::Dc), power: None }),
                ac3_current: None,
                ac3_power: None,
                operational_voltage: Some(Volts(230.0)),
                thermal_current: Some(Amps(25.0)),
                insulation_voltage: None,
                contacts: contacts(),
                contact_table: None,
                contact_table_descriptions: None,
                contact_table_rows: None,
            }),
        ),
        (
            f.ids.fresh(),
            DeviceType::Switching(Switching {
                operator: Operator::Manual,
                ac3_current: Some(Amps(32.0)),
                ac3_power: None,
                operational_voltage: Some(Volts(400.0)),
                thermal_current: None,
                insulation_voltage: Some(Volts(690.0)),
                contacts: contacts(),
                contact_table: Some(ContactTable::Off),
                contact_table_descriptions: None,
                contact_table_rows: None,
            }),
        ),
        (
            f.ids.fresh(),
            DeviceType::Sensor(Box::new(Sensor {
                sensing: Sensing::Proximity,
                output: Output::Pnp,
                signal: Some(ecad_model::objects::plc::Signal::AnalogIn(ecad_model::objects::plc::AnalogSignal::Current4To20)),
                range: ecad_model::objects::signal_range::SignalRange::parse("0..10 bar").ok(),
                safety: Some(ecad_model::objects::plc::ChannelSafety::Safety),
                supply: v(24.0, Current::Dc),
                contacts: contacts(),
                output_current: None,
                no_load_current: None,
                ratio: None,
                ip_rating: None,
            })),
        ),
        (
            f.ids.fresh(),
            DeviceType::Motor(Motor {
                kind: ecad_model::objects::devices::MotorKind::ThreePhase,
                rated_power: Some(Watts(7500.0)),
                rated_voltage: Some(ecad_model::geometry::units::Volts(400.0)),
                rated_current: Some(Amps(15.2)),
                rated_frequency: Some(ecad_model::objects::devices::RatedFrequency::One(ecad_model::geometry::units::Hertz(50.0))),
                rated_speed: None,
                power_factor: Some(0.85),
                efficiency: Some(Percent(91.0)),
                efficiency_class: None,
                connection: None,
                duty: None,
                insulation_class: None,
                ip_rating: None,
                starting: Some(Starting::StarDelta),
            }),
        ),
        (f.ids.fresh(), DeviceType::Load(Load { rated_power: Some(Watts(2000.0)), rated_voltage: None, rated_current: None, phases: None })),
        (
            f.ids.fresh(),
            DeviceType::Indicator(Indicator {
                signal: SignalType::Flashing,
                colour: Some(IndicatorColour::Green),
                rated_voltage: v(24.0, Current::Dc),
                power: Some(Watts(1.2)),
                rated_current: None,
                ratio: Some(ecad_model::objects::devices::CurrentRatio { primary: Amps(400.0), secondary: Amps(5.0) }),
                ip_rating: None,
            }),
        ),
        (
            f.ids.fresh(),
            DeviceType::TerminalStrip({
                let mut s = typed_strip();
                s.block_mut("3").unwrap().function = ecad_model::objects::devices::BlockFunction::Fuse(fuse());
                s
            }),
        ),
        (
            f.ids.fresh(),
            DeviceType::Connector(Box::new(Connector {
                family: ConnectorFamily::listed("dsub"),
                pins: Some(std::num::NonZeroU8::new(9).unwrap()),
                pin_names: vec![PinName::new("TX").unwrap(), PinName::new("RX").unwrap()],
                pin_descriptions: [(PinName::new("TX").unwrap(), "Transmit".parse().unwrap())].into(),
                socket: ecad_model::objects::parts::PartLine {
                    supplier: Some("Shop".parse().unwrap()),
                    supplier_part_no: Some("S-9-X".parse().unwrap()),
                    description: Some("socket".parse().unwrap()),
                    pack_size: ecad_model::objects::bom::PackSizes::parse("1, 5").unwrap(),
                    ..ecad_model::objects::parts::PartLine::one(Some("manufacturer".parse().unwrap()), Some("S-9".parse().unwrap()))
                },
                plug: ecad_model::objects::parts::PartLine {
                    supplier: Some("Shop".parse().unwrap()),
                    supplier_part_no: Some("P-9-X".parse().unwrap()),
                    description: Some("plug".parse().unwrap()),
                    pack_size: ecad_model::objects::bom::PackSizes::parse("1, 5").unwrap(),
                    ..ecad_model::objects::parts::PartLine::one(Some("manufacturer".parse().unwrap()), Some("P-9".parse().unwrap()))
                },
                mating: true,
                rated_current: None,
                rated_voltage: None,
                ip_rating: None,
                cross_section_max: None,
            })),
        ),
        (f.ids.fresh(), DeviceType::General),
    ];
    types.into_iter().map(|(id, device_type)| Op::CreateDevice { id, device: Device { device_type, ..Device::default() } }).collect()
}

/// Write `ledger`'s whole history as a new project file in memory and open it again from its
/// bytes (the real format, no disk). The ledger is marked persisted.
pub(crate) fn reopened(ledger: &mut Ledger) -> ecad_file::Opened {
    ecad_file::Project::open(ecad_file::Store::from_bytes(written(ledger)).unwrap(), SEED, WRITER).unwrap()
}

/// The bytes of a new project file in memory holding `ledger`'s whole history.
pub(crate) fn written(ledger: &mut Ledger) -> Vec<u8> {
    let backend = ecad_store::MemoryBackend::new();
    let store = ecad_file::Store::with_backend(backend.clone()).unwrap();
    let (p, _) = ecad_file::Project::create(store, PROJECT, ledger, Some(1_760_000_000_000), WRITER, 16).unwrap();
    drop(p);
    ledger.mark_persisted(ledger.head()).unwrap();
    backend.bytes()
}

/// The default wiring with a supply on L1 (400/230 V 3~ 50 Hz) and on 24V (DC), and a neutral and earth bond marked.
fn supplied() -> ecad_model::connectivity::wiring::WiringSettings {
    use ecad_model::connectivity::supply::Supply;
    use ecad_model::geometry::units::{Hertz, Volts};
    let mut w = ecad_model::connectivity::wiring::WiringSettings::default();
    for p in &mut w.potentials {
        p.name_at_ends = p.name.as_str() == "24V";
        p.supply = match p.name.as_str() {
            "L1" => Some(Supply::Ac3 { line_to_line: Volts(400.0), line_to_neutral: Some(Volts(230.0)), frequency: Some(Hertz(50.0)) }),
            "24V" => Some(Supply::Dc { nominal: Volts(24.0) }),
            _ => None,
        };
    }
    w.neutral_earth_bond = Some(ecad_model::ConnectionPointId(0xB04D));
    w
}

/// The bytes of the fixture's kept DXF.
pub(crate) const DXF: &[u8] = b"0
SECTION
2
ENTITIES
0
LINE
8
0
10
0
20
0
11
100
21
50
0
ENDSEC
0
EOF
";

/// A background drawing on the first page, with its kept DXF: every field written out.
fn underlay(f: &mut Fixture) -> Vec<Op> {
    use ecad_model::objects::underlay::*;
    let hash = AssetHash(ecad_file::schema::asset_hash(DXF));
    f.ledger.keep_asset(hash, Asset { media: DXF_MEDIA.into(), bytes: DXF.into() });
    let source = Some("C:/Plans/room.dxf".parse().unwrap());
    vec![Op::CreateUnderlay {
        id: f.ids.fresh(),
        underlay: Box::new(Underlay { page: f.page, source, dxf: hash, at: Pt::new(10.0, 10.0), scale: 0.5 }),
    }]
}

/// What stands for a test's file and for that of the shared setup: the file layer reads none.
pub(crate) const TEST: &[u8] = br#"{"a test":true}"#;
pub(crate) const TEST_SETUP: &[u8] = br#"{"a setup":true}"#;

/// A test, and the setup that tests share.
fn tests(f: &mut Fixture) -> Vec<Op> {
    use ecad_model::objects::attachment::{AssetHash, AttachmentKind, MEDIA};
    let kept = [("Pump starts", AttachmentKind::Test, TEST), ("Simulation setup", AttachmentKind::SimulationSetup, TEST_SETUP)];
    kept.into_iter()
        .map(|(name, kind, file)| {
            let hash = AssetHash(ecad_file::schema::asset_hash(file));
            f.ledger.keep_asset(hash, ecad_model::objects::underlay::Asset { media: MEDIA.into(), bytes: file.into() });
            let attachment = ecad_model::Attachment { name: name.parse().unwrap(), kind, hash, bytes: file.len() as u64 };
            Op::CreateAttachment { id: f.ids.fresh(), attachment: Box::new(attachment) }
        })
        .collect()
}

/// What stands for a picture's bytes: the file layer reads none.
pub(crate) const PICTURE: &[u8] = b"not a picture, only its bytes";

/// An image on the first page and on a device, and one kept as its file was that nothing uses: every field written out.
fn images(f: &mut Fixture) -> Vec<Op> {
    use ecad_model::objects::image::{AssetHash, Before, ImageMedia};
    let hash = AssetHash(ecad_file::schema::asset_hash(PICTURE));
    f.ledger.keep_asset(hash, ecad_model::objects::underlay::Asset { media: "image/jpeg".into(), bytes: PICTURE.into() });
    let photo = ecad_model::Image {
        name: "Nameplate".parse().unwrap(),
        hash,
        media: ImageMedia::Jpeg,
        px: [2000, 1500],
        bytes: PICTURE.len() as u64,
        before: Some(Before { media: ImageMedia::Png, px: [4000, 3000], bytes: 9_000_000 }),
    };
    let same = ecad_model::Image { name: "Nameplate 2".parse().unwrap(), before: None, ..photo.clone() };
    let id: ecad_model::ImageId = f.ids.fresh();
    let doc = f.ledger.document();
    let layer = *doc.layers().keys().next().expect("a layer");
    let (device, before) = doc.devices().iter().next().map(|(k, d)| (*k, d.clone())).expect("a device");
    let after = ecad_model::Device { images: vec![id], ..before.clone() };
    let placed = ecad_model::PlacedImage {
        image: id,
        page: f.page,
        at: ecad_model::Pt::new(100.0, 60.0),
        size: [40.0, 30.0],
        turn: ecad_model::objects::panel::QuarterTurn::R90,
        layer,
    };
    vec![
        Op::CreateImage { id, image: Box::new(photo) },
        Op::CreateImage { id: f.ids.fresh(), image: Box::new(same) },
        Op::CreatePlacedImage { id: f.ids.fresh(), placed: Box::new(placed) },
        Op::ModifyDevice { id: device, before, after },
    ]
}

/// What stands for the bytes of a device's part view, and of the plate's and the door's: the file layer reads none.
pub(crate) const DEVICE_VIEW: &[u8] = br#"{"a device's part view":true}"#;
pub(crate) const PLATE_VIEW: &[u8] = br#"{"a plate's part view":true}"#;
pub(crate) const DOOR_VIEW: &[u8] = br#"{"a door's part view":true}"#;

/// An enclosure at a location entry with its panel layout page, one panel item of each kind, a datasheet on the
/// first device and its footprint on the rail: every panel record with every field written out.
fn panel(f: &mut Fixture) -> Vec<Op> {
    use ecad_model::geometry::units::{Amps, Celsius, Mm, Percent, Watts};
    use ecad_model::objects::panel::in_3d::*;
    use ecad_model::objects::panel::*;
    use ecad_model::objects::underlay::{Asset, AssetHash};
    let [device_view, plate_view, door_view] = [DEVICE_VIEW, PLATE_VIEW, DOOR_VIEW].map(|bytes| {
        let hash = AssetHash(ecad_file::schema::asset_hash(bytes));
        f.ledger.keep_asset(hash, Asset { media: PART_VIEW_MEDIA.into(), bytes: bytes.into() });
        hash
    });
    let (loc, e, page, rail, duct, cut, dim, fp): (
        LocationId,
        EnclosureId,
        PageId,
        PanelItemId,
        PanelItemId,
        PanelItemId,
        PanelItemId,
        RepresentationId,
    ) = (f.ids.fresh(), f.ids.fresh(), f.ids.fresh(), f.ids.fresh(), f.ids.fresh(), f.ids.fresh(), f.ids.fresh(), f.ids.fresh());
    // A detail page of the rail: a view of the plate cropped round it.
    let detail: PageId = f.ids.fresh();
    let part = || ecad_model::objects::parts::PartLine {
        manufacturer: Some("Maker".parse().unwrap()),
        manufacturer_part_no: Some("NSYS3D8625".parse().unwrap()),
        supplier: None,
        supplier_part_no: Some("A-1".parse().unwrap()),
        ..Default::default()
    };
    let doc = f.ledger.document();
    let before = doc.project().clone();
    let mut after = before.clone();
    // The panel is in a room: two levels.
    let room: LocationId = f.ids.fresh();
    after.locations.push(Location::new(room, ListTag::new("+ROOM").unwrap()));
    // Described in two languages.
    let described = [(ecad_model::Language::English, "Pump frame"), (ecad_model::Language::German, "Pumpenrahmen")];
    let descriptions = described.into_iter().map(|(l, d)| (l, d.parse().unwrap())).collect();
    after.locations.push(Location { parent: Some(room), descriptions, ..Location::new(loc, ListTag::new("+CP1").unwrap()) });
    // A tag high-water mark, as a renumber writes it.
    after.numbering_high.insert("K".parse().unwrap(), ecad_model::HighMark { mark: 5, was: 3, generation: 1 });
    // A scheme of two stages, with an issued revision in the second: P01 …, then letters with a dash first and
    // no Z.
    after.rev_scheme = ecad_model::RevScheme::new(vec![
        ecad_model::RevStage::numbers(2, 1).with_prefix(ecad_model::RevPrefix::new("P").ok()),
        ecad_model::RevStage {
            prefix: None,
            kind: ecad_model::RevKind::Letters { dash_first: true, skip: ecad_model::LetterSet::parse("IOZ").unwrap() },
        },
    ])
    .unwrap();
    // Issued, with the dates it was drawn, checked and approved.
    after.revisions = vec![ecad_model::Revision {
        rev: Some(ecad_model::Rev { stage: 1, n: 1 }),
        issued: true,
        drawn_date: ecad_model::document::project::parse_date("2026-03-10").ok(),
        checked_date: ecad_model::document::project::parse_date("2026-03-11").ok(),
        approved_date: ecad_model::document::project::parse_date("2026-03-12").ok(),
        ..Default::default()
    }];
    // A device of the device-types commit: tests delete c1 and c2 with their drawings.
    let placed = doc.devices().keys().copied().find(|d| *d != f.c1 && *d != f.c2).expect("a device of each type");
    let device = doc.devices()[&placed].clone();
    // A diversity group and the 24V potential fed by that device: every power field of the project.
    // One of its points marked as an output and not used: a connection point's role, polarity, mark and place on the front, and the op that sets them.
    let (role_point, point_before) = doc
        .connection_points()
        .iter()
        .find(|(_, x)| x.device().is_some_and(|d| d != f.c1 && d != f.c2))
        .map(|(t, x)| (*t, x.clone()))
        .expect("a device's point");
    let point_after = ConnectionPoint {
        role: Some(PointRole::Output),
        polarity: Some(Polarity::Plus),
        not_used: true,
        seat: Seat::new(DeviceEdge::Bottom, 2, 3),
        test_pulse: Some(ecad_model::objects::test_pulse::PointPulse {
            pulse_use: ecad_model::objects::test_pulse::PulseUse::Expects,
            name: "T1".parse().unwrap(),
            from: Some(placed),
        }),
        ..point_before.clone()
    };
    let settings_before = doc.settings().clone();
    let mut settings = settings_before.clone();
    settings
        .power
        .groups
        .push(ecad_model::objects::power::DiversityGroup { name: "Valves".parse().unwrap(), on: ecad_model::objects::power::OnAtOnce::Count(4) });
    if let Some(p) = settings.wiring.potentials.iter_mut().find(|p| p.name.as_str() == "24V") {
        p.fed_by = Some(placed);
        p.description = ecad_model::connectivity::wiring::PotentialText::new("Valves, after the relay").ok();
        p.wire_type = Some(ecad_model::StyleRef::Own(0x1abe1));
        p.colours = ecad_model::objects::wire::Colours::parse("BU");
        p.smallest_size = ecad_model::objects::wire::WireSize::parse("0.5");
        p.look.line_type = Some(ecad_model::objects::styles::wire::LineType::Dashed);
        p.test_pulse = Some(ecad_model::objects::test_pulse::TestPulse { name: "T2".parse().unwrap(), from: Some(placed) });
    }
    settings.busbar_prefix = ecad_model::naming::prefix::TagPrefix::stored("WS");
    settings.letter_words.extend(ecad_model::naming::prefix::TagPrefix::stored("K").map(|k| (k, "Contactors and relays".parse().unwrap())));
    let sized = Device {
        datasheet: Box::new(Datasheet {
            size: Some(ecad_model::objects::panel::DeviceSize::new(45.0, 90.0, None)),
            shape: Some(DeviceShape::Custom {
                blocks: vec![ShapeBlock::read("45x90 depth 44").unwrap(), ShapeBlock::read("45x45 at 0,22.5").unwrap()],
            }),
            mounting: Some(Mounting::Rail),
            rail_at: None,
            cut_out: Some(CutOutShape::Rect { width: Mm(92.0), height: Mm(92.0) }),
            behind: Some(Mm(48.0)),
            pitch: None,
            power: ecad_model::objects::power::PowerValues {
                heat_loss: Some(Watts(12.0)),
                inrush: Some(Amps(1.2)),
                derating: Some(ecad_model::objects::power::Derating { from: Celsius(40.0), slope: Percent(2.5) }),
                climate: Some(ecad_model::objects::power::Climate::Fan { airflow: Some(100.0) }),
                diversity_group: Some("Valves".parse().unwrap()),
                ..Default::default()
            },
        }),
        ..device.clone()
    };
    // A second device with a heater, a current drawn and a boost; a group counted by a factor; a
    // heat-transfer entry the enclosure then uses, with its inside limit and a free-standing installation:
    // the power shapes the first ops leave out.
    let other = doc.devices().keys().copied().find(|d| *d != f.c1 && *d != f.c2 && *d != placed).expect("a second device");
    let other_before = doc.devices()[&other].clone();
    let mut other_after = other_before.clone();
    // A part of it set apart at +CP1.
    other_after.part_locations.insert(ecad_model::PartPlace::Role(ecad_model::PartRole::Contact), loc);
    other_after.datasheet.power = ecad_model::objects::power::PowerValues {
        current_drawn: Some(Amps(0.2)),
        boost: Some(Amps(3.0)),
        climate: Some(ecad_model::objects::power::Climate::Heater { power: Some(Watts(150.0)) }),
        ..Default::default()
    };
    // The same device as each other kind of cooler, one after the other, with every figure it has.
    let coolers = {
        use ecad_model::objects::power::{Climate, CoolingPower};
        let cooling = CoolingPower { power: Some(Watts(800.0)), inside: Some(Celsius(35.0)), ambient: Some(Celsius(50.0)) };
        [
            Climate::FilterFan { airflow: Some(55.0) },
            Climate::AirConditioner { cooling },
            Climate::HeatExchanger { per_kelvin: Some(12.5) },
            Climate::Custom { name: Some("Water cooler".parse().unwrap()), per_kelvin: Some(4.0), cooling },
        ]
    };
    let mut cooler_ops = Vec::new();
    let mut last = other_after.clone();
    for is in coolers {
        let mut next = last.clone();
        next.datasheet.power.climate = Some(is);
        cooler_ops.push(Op::ModifyDevice { id: other, before: last, after: next.clone() });
        last = next;
    }
    let mut settings_factor = settings.clone();
    settings_factor.strips.bar_length = Some(8);
    settings_factor.strips.parts.insert(ecad_model::objects::devices::StripPart::Partition, strip_part("TP-1"));
    settings_factor.power.groups.push(ecad_model::objects::power::DiversityGroup {
        name: "Lamps".parse().unwrap(),
        on: ecad_model::objects::power::OnAtOnce::Factor(Percent(70.0)),
    });
    let steel = ecad_model::objects::styles::StyleRef::Own(0x5ee1);
    let steel_record = ecad_model::objects::styles::StyleRecord::new(
        "Test steel (made up)",
        ecad_model::objects::styles::StyleBody::HeatTransfer(ecad_model::objects::styles::HeatTransferEntry {
            k: Some(5.5),
            source: Some("made up".parse().unwrap()),
        }),
    );
    let enclosure = Enclosure {
        location: loc,
        size: Size3::new(600.0, 800.0, 250.0),
        plate: Size2::new(530.0, 730.0),
        door: Some(Size2::new(600.0, 800.0)),
        room: Some(Mm(180.0)),
        ip_rating: ecad_model::objects::devices::IpCode::parse("IP65"),
        part: part(),
        heat: Some(ecad_model::objects::power::EnclosureHeat {
            ambient: Some(Celsius(35.0)),
            transfer: Some(ecad_model::objects::power::HeatTransfer::Typed(11.9)),
            heater: Some(ecad_model::objects::power::HeaterNeed { min_ambient: Celsius(-10.0), min_inside: Celsius(5.0) }),
            other_loads: vec![
                ecad_model::objects::power::OtherLoad { what: Some("Modem".parse().unwrap()), heat_loss: Watts(40.0) },
                ecad_model::objects::power::OtherLoad { what: None, heat_loss: Watts(2.5) },
            ],
            ..Default::default()
        }),
        user: Default::default(),
        in_3d: None,
    };
    let mut enclosure_entry = enclosure.clone();
    enclosure_entry.in_3d = Some(Box::new(EnclosureIn3d {
        link: LinkTo3d::Detached,
        taken: DrawingFingerprint(AssetHash([0x3D; 32])),
        size: Size3::new(600.0, 800.0, 260.0),
        room: Some(Mm(180.0)),
        plate: SheetIn3d { size: Size2::new(530.0, 730.0), view: plate_view },
        door: Some(SheetIn3d { size: Size2::new(598.0, 798.0), view: door_view }),
        left_out: vec![
            LeftOut { name: "Earth bar".parse().unwrap(), why: WhyLeftOut::NoDevice },
            LeftOut { name: "-F9".parse().unwrap(), why: WhyLeftOut::OffFace },
        ],
    }));
    if let Some(h) = enclosure_entry.heat.as_mut() {
        h.transfer = Some(ecad_model::objects::power::HeatTransfer::Entry(steel.clone()));
        h.inside_limit = Some(Celsius(40.0));
        h.installation = ecad_model::objects::power::Installation {
            stand: ecad_model::objects::power::Stand::FreeStanding,
            left: ecad_model::objects::power::SideFit::Against,
            right: ecad_model::objects::power::SideFit::Free,
        };
    }
    let at = |kind| PanelItem { enclosure: e, face: Face::Plate, kind, note: None, plate: None, in_3d: None };
    let index = doc.page_order().len();
    let (cable_types, fuses): (PageId, PageId) = (f.ids.fresh(), f.ids.fresh());
    let mut ops = Op::of_project(&before, &after);
    ops.extend([
        Op::SetProjectSettings { before: settings_before, after: settings.clone() },
        Op::SetProjectSettings { before: settings, after: settings_factor },
        Op::ModifyDevice { id: other, before: other_before, after: other_after },
    ]);
    ops.extend(cooler_ops);
    ops.extend([
        Op::SetStyle {
            layer: ecad_model::objects::styles::StyleLayer::Project,
            catalogue: ecad_model::objects::styles::StyleCatalogue::HeatTransfer,
            id: steel,
            before: None,
            after: Some(steel_record),
        },
        Op::ModifyConnectionPoint { id: role_point, before: point_before, after: point_after },
        Op::CreateEnclosure { id: e, enclosure: enclosure.clone() },
        Op::ModifyEnclosure { id: e, before: enclosure, after: enclosure_entry },
        Op::AddPage {
            id: page,
            page: Page {
                kind: PageKind::PanelLayout { enclosure: e, scale: Scale::S4, view: Default::default() },
                ..Page::titled("Panel +CP1").unwrap()
            },
            index,
        },
        // The cable-type list and the fuse list.
        Op::AddPage {
            id: cable_types,
            page: Page { kind: PageKind::Report { report: ecad_model::objects::report::CABLE_TYPES }, ..Page::titled("Cable types").unwrap() },
            index: index + 1,
        },
        Op::AddPage {
            id: fuses,
            page: Page { kind: PageKind::Report { report: ecad_model::objects::report::FUSES }, ..Page::titled("Fuses").unwrap() },
            index: index + 2,
        },
        Op::CreatePanelItem {
            id: rail,
            item: PanelItem {
                in_3d: Some(ItemIn3d::Rail {
                    face: Face::Plate,
                    from: FacePt::new(20.0, 600.0),
                    axis: Axis::Horizontal,
                    length: Mm(480.0),
                    profile: RailProfile::Ts35x7_5,
                    part_no: Some("RAIL-35".parse().unwrap()),
                }),
                ..at(PanelItemKind::Rail {
                    from: FacePt::new(20.0, 600.0),
                    length: Mm(500.0),
                    axis: Axis::Horizontal,
                    profile: RailProfile::Ts35x15,
                    part: part(),
                })
            },
        },
        Op::AddPage {
            id: detail,
            page: Page {
                kind: PageKind::PanelLayout {
                    enclosure: e,
                    scale: Scale::S2,
                    view: PanelView {
                        shows: Shows::Part { face: Face::Plate, crop: Crop::Rail(rail) },
                        cable_entry: ecad_model::objects::panel::CableEntry::Hidden,
                        device_detail: DeviceDetail::Off,
                        holes_from: None,
                    },
                },
                panel_labels: labels(rail),
                panel_looks: [(
                    duct,
                    ItemLook {
                        fill: ItemFill::Own(ShapeFill { pattern: FillPattern::Lines { spacing: 2.5 }, color: Color::Rgb(0x80_8080) }),
                        order: 1,
                    },
                )]
                .into_iter()
                .collect(),
                ..Page::titled("Panel +CP1 rail").unwrap()
            },
            index: index + 1,
        },
        Op::CreatePanelItem {
            id: duct,
            item: PanelItem {
                in_3d: Some(ItemIn3d::Trunking {
                    face: Face::Plate,
                    from: FacePt::new(20.0, 500.5),
                    axis: Axis::Vertical,
                    length: Mm(640.0),
                    width: Mm(40.0),
                    depth: Mm(80.0),
                    trunking_type: TrunkingType::Slotted,
                    part_no: Some("TR-40-80".parse().unwrap()),
                }),
                ..at(PanelItemKind::Trunking {
                    from: FacePt::new(20.0, 500.5),
                    length: Mm(640.0),
                    axis: Axis::Vertical,
                    width: Mm(60.0),
                    depth: Mm(80.0),
                    trunking_type: TrunkingType::parse("custom:Halogen-free").unwrap(),
                    part: part(),
                })
            },
        },
        Op::CreatePanelItem {
            id: cut,
            item: PanelItem {
                enclosure: e,
                face: Face::DoorOutside,
                note: Some(ItemNote::new("Fan").unwrap()),
                kind: PanelItemKind::CutOut { at: FacePt::new(300.0, 400.0), shape: CutOutShape::Round { diameter: Mm(22.5) } },
                plate: None,
                in_3d: Some(ItemIn3d::CutOut {
                    face: Face::DoorOutside,
                    at: FacePt::new(301.0, 400.0),
                    shape: CutOutShape::Rect { width: Mm(22.5), height: Mm(30.0) },
                }),
            },
        },
        Op::CreatePanelItem {
            id: dim,
            item: at(PanelItemKind::Dimension {
                a: Anchor::Face { face: Face::Plate, point: ItemPoint::BottomLeft },
                b: Anchor::Footprint { rep: fp, point: ItemPoint::Centre },
                axis: Axis::Horizontal,
                offset: Mm(-15.0),
            }),
        },
        Op::ModifyDevice { id: placed, before: device, after: sized },
        Op::LinkRepresentation {
            id: fp,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Device(placed),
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
                        turn: QuarterTurn::R90,
                        part_no: Some("CON-45-A".parse().unwrap()),
                        shape: Some(ShapeIn3d {
                            size: DeviceSize::new(45.0, 98.0, Some(75.0)),
                            front: Mm(82.5),
                            picture: Picture { view: device_view, fits: Size2::new(45.0, 90.0) },
                            from_left: None,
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
    ]);
    ops
}

/// A wire with every rating input of its own, protected by a strip's fuse terminal, and a cable with its own, protected by
/// a fuse of a bank.
fn ratings(doc: &Document) -> Vec<Op> {
    use ecad_model::geometry::units::{Amps, Celsius, Percent, Volts};
    use ecad_model::objects::devices::ProtectionKind;
    use ecad_model::objects::wire::{Basis, Bundling, CableInputs, FuseOf, InstallMethod, ProtectedBy, SupplySystem, WireInputs};
    let the = |is: &dyn Fn(&DeviceType) -> bool| *doc.devices().iter().find(|(_, d)| is(&d.device_type)).unwrap().0;
    let strip = the(&|t| t.as_strip().is_some_and(|s| s.block("3").is_some()));
    let bank = the(&|t| matches!(t, DeviceType::Protection(p) if p.kind() == ProtectionKind::FuseBank));
    let (wire, before) = doc.wires().first_key_value().unwrap();
    let after = Wire {
        rating: WireInputs { basis: Some(Basis::Manual), manual: Some(Amps(16.0)), bundling: Some(Bundling::Circuits(3)) },
        protected_by: Some(ProtectedBy { device: strip, fuse: Some(FuseOf::Terminal(ecad_model::StripItemId(3))) }),
        ..before.clone()
    };
    let mut ops = vec![Op::ModifyWire { id: *wire, before: before.clone(), after }];
    let (cable, before) = doc.cables().first_key_value().unwrap();
    let after = Cable {
        rating: CableInputs {
            basis: Some(Basis::Table),
            manual: Some(Amps(20.0)),
            method: Some(InstallMethod::E),
            ambient: Some(Celsius(35.0)),
            grouped: Some(3),
            voltage: Some(Volts(400.0)),
            system: Some(SupplySystem::Ac3),
            vd_limit: Some(Percent(4.0)),
        },
        protected_by: Some(ProtectedBy { device: bank, fuse: Some(FuseOf::Output(3.try_into().unwrap())) }),
        ..before.clone()
    };
    ops.extend(Op::modify_cable(*cable, before, after));
    ops
}

/// An accessory of part number `n`, which is a `part_type`.
/// Terminals of every role, one drawn at a point of its own, in two supply groups.
fn slot_terminals() -> ecad_model::objects::slot_terminals::SlotTerminals {
    use ecad_model::objects::slot_terminals::{SlotTerminal, SlotTerminals, SupplyGroup, TerminalRole as R};
    let t = |name: &str, role, channels: &[u16], point| SlotTerminal { name: name.parse().unwrap(), role, channels: channels.to_vec(), point };
    let terminals = vec![
        t("1", R::Signal, &[0], None),
        t("2", R::SupplyOut, &[0], Some(ecad_model::ChannelRole::SupplyPlus)),
        t("3", R::Signal, &[1], None),
        t("9", R::Common, &[0, 1], None),
        t("10", R::Shield, &[0], None),
        t("A1", R::SupplyIn, &[], None),
        t("B1", R::SupplyIn, &[], None),
    ];
    let group = |name: &str, terminal: &str, channel| SupplyGroup {
        name: name.parse().unwrap(),
        terminals: vec![terminal.parse().unwrap()],
        channels: vec![channel],
    };
    SlotTerminals::new(terminals, vec![group("A", "A1", 0), group("B", "B1", 1)]).unwrap()
}

fn typed_part(n: &str, part_type: ecad_model::objects::parts::PartType) -> ecad_model::objects::parts::Accessory {
    ecad_model::objects::parts::Accessory { part_type: Some(part_type), ..ecad_model::objects::parts::Accessory::of(strip_part(n)) }
}

/// A part line with only a part number.
pub(crate) fn strip_part(n: &str) -> ecad_model::objects::parts::PartLine {
    ecad_model::objects::parts::PartLine::one(None, Some(n.parse().unwrap()))
}

/// A terminal strip with each kind of typed data set: on its rail seven blocks (one of each function, one marked with its
/// own numbering and a level's label) with an end stop before them, a partition after the fourth and an end plate the
/// rule placed that closes the strip; a jumper bar with its own part, a hidden one on level 2, clamp 2; an accessory part, a terminal
/// type's offer and part, and both sizes.
pub(crate) fn typed_strip() -> ecad_model::objects::devices::TerminalStrip {
    use ecad_model::StripItemId;
    use ecad_model::connectivity::jumper_bars::{BarEnd, JumperBar};
    use ecad_model::objects::devices::{
        Accessory, BlockFunction, Fuse, GapItem, LevelLabel, PositionLabel, StripItem, StripItemKind, StripPart, TerminalBlock, TerminalNumbering,
        TerminalStrip, TerminalTypeRef, TypeCount, TypePart,
    };
    let t = TerminalTypeRef::of(ecad_model::LibraryId(0x11), "terminal_block");
    let mut s = TerminalStrip { items: vec![StripItem::accessory(StripItemId(0x100), GapItem::EndStop, false)], ..TerminalStrip::default() };
    for n in 1..=7u128 {
        let mut b = TerminalBlock::new(PositionLabel::new(&n.to_string()).unwrap(), t);
        match n {
            2 => {
                b.marker = true;
                b.numbering = Some(TerminalNumbering::NewNumber);
                b.levels.insert(1, LevelLabel::new("2L").unwrap());
            }
            3 => b.new_sheet = true,
            4 => b.part = Some(Box::new(strip_part("WDU-4"))),
            5 => b.function = BlockFunction::ProtectiveEarth,
            6 => b.function = BlockFunction::Disconnect,
            7 => b.function = BlockFunction::Fuse(Fuse::default()),
            _ => {}
        }
        s.items.push(StripItem::block(StripItemId(n), b));
        if n == 4 {
            s.items.push(StripItem::accessory(StripItemId(0x101), GapItem::Partition, false));
            s.items.push(StripItem::accessory(StripItemId(0x103), GapItem::parse("custom:Cable foot").unwrap(), false));
        }
    }
    let by_rule = Accessory { item: GapItem::EndPlate, closes: true, by_rule: true };
    s.items.push(StripItem { id: StripItemId(0x102), kind: StripItemKind::Accessory(by_rule) });
    let bar = |blocks: std::ops::RangeInclusive<u128>, level: u8, clamp: u8| {
        JumperBar::of(blocks.map(|n| BarEnd { item: StripItemId(n), level, clamp }).collect())
    };
    s.jumper_bars.insert(1, JumperBar { part: Some(strip_part("JB-1")), ..bar(1..=4, 1, 1) });
    s.jumper_bars.insert(2, JumperBar { shown: false, ..bar(6..=7, 2, 2) });
    s.parts.insert(StripPart::EndStop, strip_part("ES-1"));
    s.parts.insert(StripPart::parse("custom:Cable foot").unwrap(), strip_part("CF-1"));
    s.offer = vec![TypeCount { terminal_type: t, count: 12 }];
    s.terminal_parts = vec![TypePart { terminal_type: t, part: strip_part("PE-4") }];
    s.bar_length = Some(10);
    s.marker_card = Some(10);
    s
}

/// The record of `op`, as JSON.
pub(crate) fn op_record(op: &Op) -> serde_json::Value {
    serde_json::to_value(ecad_file::records::Op::of(op).unwrap()).unwrap()
}

/// The op the record `v` gives on `doc`, the state just before it.
pub(crate) fn read_op(v: &serde_json::Value, doc: &Document) -> std::result::Result<Op, String> {
    let rec: ecad_file::records::Op = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
    rec.recorded().map_err(|e| e.to_string())?.into_op(doc, OpSide::Before).map_err(|e| e.to_string())
}

/// `log` as the file records it.
pub(crate) fn recorded(log: &[Transaction]) -> Vec<RecordedTx> {
    log.iter().map(|t| ecad_file::record::recorded(t).unwrap()).collect()
}

/// The steps of `branch` in the file `p` each in a row of its own, as they are before they are packed: a test that changes
/// one step by its key needs them so.
pub(crate) fn unpack_steps(p: &std::path::Path, branch: ecad_file::schema::BranchId) {
    use ecad_file::schema::{TRANSACTIONS, tx_key, tx_value};
    let steps = ecad_file::Store::open(p, false).unwrap().reader().unwrap().stored_steps(branch, 1..=u64::MAX).unwrap();
    let db = redb::Database::open(p).unwrap();
    let w = db.begin_write().unwrap();
    for step in steps {
        let step = step.unwrap();
        let (flag, body) = ecad_file::pack::pack(&step.record);
        w.open_table(TRANSACTIONS).unwrap().insert(tx_key(branch, step.seq), tx_value(flag, &step.chain, &body).as_slice()).unwrap();
    }
    w.commit().unwrap();
}

/// The records of `txs` as a project file of theirs stores them, the names of the first numbered from none.
pub(crate) fn records_of(txs: &[Transaction]) -> Vec<Vec<u8>> {
    let mut names = ecad_file::compact::Names::default();
    txs.iter().map(|tx| ecad_file::record::bytes(tx, &mut names).unwrap()).collect()
}

/// The body of a snapshot chunk as JSON text.
pub(crate) fn chunk_json(body: &[u8]) -> String {
    ecad_file::compact::read::<serde_json::Value>(body, &ecad_file::compact::Names::default()).unwrap().to_string()
}

/// The body of a snapshot chunk that holds what the JSON `text` says.
pub(crate) fn chunk_of_json(text: &str) -> Vec<u8> {
    let value: serde_json::Value = serde_json::from_str(text).unwrap();
    ecad_file::compact::write(&value, &mut ecad_file::compact::Names::default(), 0).unwrap()
}

/// Two sizes of a wire type, with every figure a size can have.
fn wire_sizes() -> ecad_model::objects::styles::wire_sizes::WireSizes {
    use ecad_model::geometry::units::{Amps, KgPerKm, Mm, OhmsPerKm};
    use ecad_model::objects::styles::wire_sizes::{SizeColour, SizeLine, WireSizes};
    use ecad_model::objects::wire::{Colours, WireSize};
    let colour = |c: &str, no: &str| SizeColour {
        manufacturer_part_no: Some(no.parse().unwrap()),
        supplier_part_no: Some(format!("S-{no}").parse().unwrap()),
        ..SizeColour::new(Colours::parse(c).unwrap())
    };
    let mut all = WireSizes::default();
    all.put(SizeLine {
        colours: vec![colour("BU", "W-05-BU"), colour("BK", "W-05-BK")],
        amps: Some(Amps(5.0)),
        resistance: Some(OhmsPerKm(39.0)),
        outside_diameter: Some(Mm(2.1)),
        weight: Some(KgPerKm(9.0)),
        copper: Some(KgPerKm(4.8)),
        datasheet: Some(ecad_model::naming::web::WebAddress::new("https://example.com/w-05.pdf").unwrap()),
        ferrule: Some(ecad_model::objects::parts::PartLine {
            manufacturer: Some("Crimp Works".parse().unwrap()),
            manufacturer_part_no: Some("FE-05".parse().unwrap()),
            wire_sizes: ecad_model::objects::wire_range::WireRange::parse("0.5-1, 20-18 AWG"),
            pack_size: ecad_model::objects::bom::PackSizes::parse("100").unwrap(),
            ..Default::default()
        }),
        ..SizeLine::new(WireSize::parse("0.5").unwrap())
    })
    .unwrap();
    all.put(SizeLine::new(WireSize::parse("14 AWG").unwrap())).unwrap();
    all
}

/// Where a copy of `key` of a library came from.
fn origin_of(key: &str) -> ecad_model::objects::library::LibraryOrigin {
    ecad_model::objects::library::LibraryOrigin {
        library: ecad_model::LibraryId(0x11),
        key: key.parse().unwrap(),
        hash: ecad_model::ContentHash([0xab; 32]),
    }
}

/// A part a project keeps, with every field said.
pub(crate) fn kept_part() -> ecad_model::StyleRecord {
    use ecad_model::geometry::point::PointKey;
    use ecad_model::naming::prefix::SymbolId;
    use ecad_model::objects::device_front::{DeviceEdge, Seat};
    use ecad_model::objects::kept_part::{KeptPart, PartPoint};
    use ecad_model::objects::styles::StyleBody;
    let point = |label: &str, point: Option<&str>, seat| PartPoint {
        label: ecad_model::PointLabel::new(label).unwrap(),
        point: point.map(|k| PointKey::parse(k).unwrap()),
        seat,
    };
    let body = KeptPart {
        line: ecad_model::objects::parts::PartLine {
            manufacturer: Some("Example Works".parse().unwrap()),
            description: Some("Contactor, 9 A".parse().unwrap()),
            ..Default::default()
        },
        device_type: Some(serde_json::from_value(serde_json::json!({"switching": {"operator": {"coil": {}}}})).unwrap()),
        symbol: Some(SymbolId { library: ecad_model::LibraryId(0x11), definition: ecad_model::DefinitionId(0x22) }),
        datasheet: ecad_model::objects::panel::Datasheet {
            size: Some(ecad_model::objects::panel::DeviceSize::new(45.0, 75.0, Some(80.0))),
            ..Default::default()
        },
        comes_with: vec!["EX-S2".parse().unwrap()],
        points: vec![point("A1", Some("A1"), Seat::new(DeviceEdge::Top, 1, 1)), point("13", None, None)],
    };
    ecad_model::StyleRecord { origin: Some(origin_of("EX-09")), ..ecad_model::StyleRecord::new("EX-09", StyleBody::Part(Box::new(body))) }
}

/// A terminal type a project keeps, with every field said.
pub(crate) fn terminal_type() -> ecad_model::StyleRecord {
    use ecad_model::naming::prefix::SymbolId;
    use ecad_model::objects::styles::{StyleBody, TerminalType};
    let body = TerminalType {
        short_name: Some("two-level".parse().unwrap()),
        code: Some("2L".parse().unwrap()),
        symbol: Some(SymbolId { library: ecad_model::LibraryId(0x11), definition: ecad_model::DefinitionId(0x22) }),
        levels: vec!["1".parse().unwrap(), "PE".parse().unwrap()],
        decks: Some(2),
        bridged: vec![vec![1, 3], vec![2, 4]],
        breaks: true,
        pe_level: Some(2),
        order: Some(3),
        rated_current: Some(ecad_model::geometry::units::Amps(32.0)),
        rated_voltage: Some(ecad_model::geometry::units::Volts(800.0)),
        wire_sizes: ecad_model::objects::wire_range::WireRange::parse("0.14-4, 26-12 AWG"),
    };
    ecad_model::StyleRecord {
        origin: Some(origin_of("terminal_block")),
        ..ecad_model::StyleRecord::new("Two-level terminal", StyleBody::TerminalType(body))
    }
}
