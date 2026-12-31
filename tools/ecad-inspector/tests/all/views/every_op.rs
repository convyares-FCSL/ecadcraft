//! The inspector's **Raw** and **Readable** views are what keep a `.ecadproj` file from being a black box. On a project
//! holding every op kind (the list is read from `Op` itself, so a new op without a rendering fails
//! here), every transaction renders in both forms through the protocol: the Tables view's row
//! expand (`row`, raw and readable) and the History log's record (`log` with `detail`).

use std::collections::BTreeSet;
use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::{
    Author, Cable, Color, ConnectionPoint, ConnectionPointDef, Core, Definition, DesignationEntry, Device, Folder, Form, IdAllocator, Item, ItemKind,
    Layer, LayerId, Ledger, LengthUnit, ObjectRef, Op, Page, PageId, Placement, Primitive, ProjectSettings, Pt, Representation, StandardHeader,
    Style, StyleLayer, StyleRecord, StyleRef, Subject, SymbolInstance, Wire,
};
use serde_json::{Value, json};

use crate::common::*;

/// Every `Op` variant's name, read from `Op` itself: serde's derived `Deserialize` hands every
/// variant name to the deserializer, so a new op is in this list without anyone adding it.
fn all_ops() -> BTreeSet<&'static str> {
    use serde::de::{self, Deserialize, Visitor};

    struct Names(Option<&'static [&'static str]>);

    #[derive(Debug)]
    struct Stop;
    impl std::fmt::Display for Stop {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("variant names recorded")
        }
    }
    impl std::error::Error for Stop {}
    impl de::Error for Stop {
        fn custom<T: std::fmt::Display>(_: T) -> Self {
            Stop
        }
    }

    impl<'de> de::Deserializer<'de> for &mut Names {
        type Error = Stop;
        fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Stop> {
            Err(Stop)
        }
        fn deserialize_enum<V: Visitor<'de>>(self, _: &'static str, variants: &'static [&'static str], _: V) -> Result<V::Value, Stop> {
            self.0 = Some(variants);
            Err(Stop)
        }
        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option unit unit_struct
            newtype_struct seq tuple tuple_struct map struct identifier ignored_any
        }
    }

    let mut names = Names(None);
    assert!(Op::deserialize(&mut names).is_err());
    let all: BTreeSet<&'static str> = names.0.unwrap_or_default().iter().copied().collect();
    assert!(all.len() >= 33, "Op's variants: {all:?}");
    all
}

fn style(layer: LayerId) -> Style {
    Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 }
}

fn line(page: PageId, layer: LayerId, x: f64) -> Item {
    Item::new(page, style(layer), ItemKind::Primitive(Primitive::Line { a: Pt::new(x, 0.0), b: Pt::new(x, 10.0) }))
}

/// A valid project holding one of everything, then one transaction per op kind: the op and its
/// inverse together (the end state is valid even where the op alone would break an invariant).
/// The ops are those of `ecad-model`'s `incremental_contracts` (one of each that applies).
fn every_op_ledger() -> Ledger {
    let mut ids = IdAllocator::seeded(0x069);
    let mut ledger = Ledger::new(0x069);
    let page: PageId = ids.fresh();
    let page_v = Page::titled("1").unwrap();
    let layer: LayerId = ids.fresh();
    let layer_v = Layer { name: "0".parse().unwrap() };
    let def: ecad_model::DefinitionId = ids.fresh();
    let def_v = Definition {
        name: "K".parse().unwrap(),
        graphics: vec![Primitive::Circle { center: Pt::new(0.0, 0.0), radius: 2.0 }.into()],
        connection_points: vec![ConnectionPointDef {
            key: "1".parse().unwrap(),
            label: None,
            at: Pt::new(0.0, 2.0),
            accepts: Default::default(),
            polarity: None,
            role: None,
        }],
        ..Definition::new("d".parse().unwrap())
    };
    let comp: ecad_model::DeviceId = ids.fresh();
    let mut comp_v = Device { definition: Some(def), ..Device::default() };
    comp_v.properties.insert("note".into(), "K1".into());
    let term: ecad_model::ConnectionPointId = ids.fresh();
    let point_v = ConnectionPoint {
        owner: comp.into(),
        label: Some("1".parse().unwrap()),
        key: Some("1".parse().unwrap()),
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: false,
        heading: None,
        seat: None,
        test_pulse: None,
        role: None,
    };
    // More connection points of the device, for the wires' other ends.
    let (terminal_block2, terminal_block3, term4): (ecad_model::ConnectionPointId, ecad_model::ConnectionPointId, ecad_model::ConnectionPointId) =
        (ids.fresh(), ids.fresh(), ids.fresh());
    let point = |label: &str| ConnectionPoint {
        owner: comp.into(),
        label: Some(label.parse().unwrap()),
        key: None,
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: false,
        heading: None,
        seat: None,
        test_pulse: None,
        role: None,
    };
    let sym: ecad_model::ItemId = ids.fresh();
    let sym_v = Item::new(page, style(layer), ItemKind::Symbol(SymbolInstance { definition: def, placement: Placement::default() }));
    let item: ecad_model::ItemId = ids.fresh();
    let item_v = line(page, layer, 5.0);
    let rep_sym: ecad_model::RepresentationId = ids.fresh();
    let rep_sym_v = Representation {
        texts: Default::default(),
        description: None,
        subject: Subject::Device(comp),
        page,
        form: Form::Symbol,
        role: ecad_model::Role::Part(ecad_model::PartRole::Other),
        items: vec![sym],
        connection_points: Default::default(),
        locked: false,
    };
    // The wire the route below runs, and a second wire, with no route, on two points of its own
    // (routes are drawn, wires are not; the rewrite keeps a route-less wire whose net no route
    // edit touches).
    let wire: ecad_model::WireId = ids.fresh();
    let wire_v = Wire::new(ids.fresh(), ids.fresh(), term, terminal_block2);
    let wire2: ecad_model::WireId = ids.fresh();
    let wire2_v = Wire::new(ids.fresh(), ids.fresh(), terminal_block3, term4);
    let route: ecad_model::RouteId = ids.fresh();
    let rep_wire: ecad_model::RepresentationId = ids.fresh();
    let rep_wire_v = Representation {
        texts: Default::default(),
        description: None,
        subject: Subject::Route(route),
        page,
        form: Form::Drawn,
        role: ecad_model::Role::Route,
        items: vec![item],
        connection_points: Default::default(),
        locked: false,
    };
    let cable: ecad_model::CableId = ids.fresh();
    let cable_v = Cable { cores: vec![Core::on_wire(wire, None)], ..Cable::default() };
    let folder: ecad_model::FolderId = ids.fresh();
    let folder_v = Folder { name: "F".parse().unwrap(), parent: None, start: None };
    let route_v = ecad_model::Route::new(
        page,
        vec![Pt::new(0.0, 0.0), Pt::new(9.0, 0.0)],
        [ecad_model::RouteEnd::Point(term), ecad_model::RouteEnd::Point(terminal_block2)],
    );
    ledger
        .commit(
            Author::User,
            "base",
            vec![
                Op::AddPage { id: page, page: page_v.clone(), index: 0 },
                Op::AddLayer { id: layer, layer: layer_v.clone() },
                Op::EmbedDefinition { id: def, definition: def_v.clone() },
                Op::CreateDevice { id: comp, device: comp_v.clone() },
                Op::AddConnectionPoint { id: term, connection_point: point_v.clone() },
                Op::AddConnectionPoint { id: terminal_block2, connection_point: point("2") },
                Op::AddConnectionPoint { id: terminal_block3, connection_point: point("3") },
                Op::AddConnectionPoint { id: term4, connection_point: point("4") },
                Op::AddItem { id: sym, item: sym_v },
                Op::AddItem { id: item, item: item_v.clone() },
                Op::LinkRepresentation { id: rep_sym, rep: rep_sym_v.clone() },
                Op::CreateWire { id: wire, wire: wire_v.clone() },
                Op::CreateWire { id: wire2, wire: wire2_v.clone() },
                Op::LinkRepresentation { id: rep_wire, rep: rep_wire_v.clone() },
                Op::CreateCable { id: cable, cable: cable_v.clone() },
                Op::AddFolder { id: folder, folder: folder_v.clone(), index: 0 },
                Op::AddRoute { id: route, route: route_v.clone() },
            ],
        )
        .unwrap();
    ledger
        .commit(Author::User, "bookmark", vec![Op::NameVersion { name: ecad_model::PointName::version("v").unwrap(), at: 1, description: None }])
        .unwrap();
    // Two devices and a link between them.
    let pair: [ecad_model::DeviceId; 2] = [ids.fresh(), ids.fresh()];
    let link = ids.fresh();
    let aid: ecad_model::AidId = ids.fresh();
    let loose: ecad_model::LoosePartId = ids.fresh();
    let rail = |n: u64| {
        ecad_model::objects::loose_part::LoosePart::new(
            ecad_model::objects::parts::PartDescription::new("DIN rail").unwrap(),
            ecad_model::objects::loose_part::Qty(n * 1000),
        )
    };
    let link_v = ecad_model::DeviceLink { kind: ecad_model::LinkKind::MechanicalInterlock, a: pair[0], b: pair[1] };
    let (report, set): (ecad_model::ReportId, ecad_model::OutputSetId) = (ids.fresh(), ids.fresh());
    let wire_list = |name: &str| ecad_model::objects::report::Report {
        name: name.parse().unwrap(),
        ..ecad_model::objects::report::ready_made(ecad_model::objects::report::WIRE_LIST).unwrap()
    };
    let output_set = |name: &str| ecad_model::objects::output_set::OutputSet {
        settings: ecad_model::objects::output_set::OutputSettings {
            name: name.parse().unwrap(),
            format: ecad_model::objects::output_set::OutputFormat::Pdf,
            dxf_version: ecad_model::objects::output_set::DxfVersion::V2018,
            explode: false,
            black: true,
            line_weights: true,
            regular_text: false,
            watermark: false,
            print_date: false,
            without: BTreeSet::new(),
            release: false,
        },
        left_out: Default::default(),
    };
    // The customer's set: DXF in colour, without the wires' numbers.
    let customer = ecad_model::objects::output_set::OutputSettings {
        format: ecad_model::objects::output_set::OutputFormat::Dxf,
        black: false,
        without: [ecad_model::objects::output_set::PrintLayer::WireLabels].into(),
        ..output_set("Customer").settings
    };
    // The site's set leaves out the second sheet of a report's page.
    let site = ecad_model::objects::output_set::OutputSet {
        left_out: [(page, ecad_model::objects::output_set::LeftOut::Sheets([1].into()))].into(),
        ..output_set("Site")
    };
    let linked = vec![
        Op::CreateDevice { id: pair[0], device: ecad_model::Device::default() },
        Op::CreateDevice { id: pair[1], device: ecad_model::Device::default() },
        Op::AddDeviceLink { id: link, link: link_v },
        Op::CreateAid { id: aid, aid: ecad_model::Aid::Box(ecad_model::LocationBox::default()) },
        Op::CreateLoosePart { id: loose, part: rail(2) },
        Op::CreateReport { id: report, report: wire_list("Loom 1") },
        Op::CreateOutputSet { id: set, set: output_set("Workshop") },
    ];
    ledger.commit(Author::User, "linked", linked).unwrap();
    // Two location entries, an enclosure at the first and a rail on its plate.
    use ecad_model::objects::panel::{Axis, Enclosure, Face, FacePt, PanelItem, PanelItemKind, RailProfile, Size2, Size3};
    let (cp1, cp2): (ecad_model::LocationId, ecad_model::LocationId) = (ids.fresh(), ids.fresh());
    let item_group: ecad_model::BomGroupId = ids.fresh();
    let place = |at: &str| ecad_model::objects::item_order::Place::new(at).unwrap();
    let order_on = |manufacturer_part_no: &str, order| Op::SetBomOrder {
        row: Box::new(ecad_model::objects::bom::BomRowId {
            section: ecad_model::objects::bom::Section::Parts,
            group: ecad_model::objects::bom::BomGroup::Location(Some(cp1)),
            part: ecad_model::objects::bom::RowPart::Number {
                manufacturer: Some("acme".parse().unwrap()),
                manufacturer_part_no: manufacturer_part_no.parse().unwrap(),
                description: None,
                counts: ecad_model::objects::bom::RowCounts::Pieces,
            },
        }),
        before: None,
        after: Some(order),
    };
    let (enclosure, panel_rail): (ecad_model::EnclosureId, ecad_model::PanelItemId) = (ids.fresh(), ids.fresh());
    let box_at = |at| Enclosure::new(at, Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0));
    let din = |length: f64| PanelItem {
        enclosure,
        face: Face::Plate,
        note: None,
        kind: PanelItemKind::Rail {
            from: FacePt::new(20.0, 600.0),
            length: ecad_model::geometry::units::Mm(length),
            axis: Axis::Horizontal,
            profile: RailProfile::Ts35x7_5,
            part: Default::default(),
        },
        plate: None,
        in_3d: None,
    };
    // A drawing from 3D on the first page, its DXF kept so the file holds it.
    use ecad_model::objects::underlay::{Asset, AssetHash, DXF_MEDIA};
    let dxf = b"0
EOF
";
    let hash = AssetHash(ecad_file::schema::asset_hash(dxf));
    ledger.keep_asset(hash, Asset { media: DXF_MEDIA.into(), bytes: dxf.as_slice().into() });
    let underlay_id: ecad_model::UnderlayId = ids.fresh();
    let drawing =
        |scale: f64| ecad_model::Underlay { page, source: Some("C:/Plans/room.dxf".parse().unwrap()), dxf: hash, at: Pt::new(0.0, 0.0), scale };
    let project_before = ledger.document().project().clone();
    let mut project_after = project_before.clone();
    project_after.locations.push(ecad_model::Location::new(cp1, ecad_model::ListTag::new("+CP1").unwrap()));
    project_after.locations.push(ecad_model::Location::new(cp2, ecad_model::ListTag::new("+CP2").unwrap()));
    project_after.locations.push(ecad_model::Location::new(ids.fresh(), ecad_model::ListTag::new("+SPARE").unwrap()));
    ledger
        .commit(
            Author::User,
            "panel",
            [
                Op::of_project(&project_before, &project_after),
                vec![
                    Op::CreateEnclosure { id: enclosure, enclosure: box_at(cp1) },
                    Op::CreatePanelItem { id: panel_rail, item: din(500.0) },
                    Op::CreateUnderlay { id: underlay_id, underlay: Box::new(drawing(1.0)) },
                ],
            ]
            .concat(),
        )
        .unwrap();
    // An image, its bytes kept so the file holds them, on the first page.
    let picture = b"a picture's bytes";
    let picture_hash = AssetHash(ecad_file::schema::asset_hash(picture));
    ledger.keep_asset(picture_hash, Asset { media: "image/png".into(), bytes: picture.as_slice().into() });
    let (image_id, placed_id): (ecad_model::ImageId, ecad_model::PlacedImageId) = (ids.fresh(), ids.fresh());
    let image = |name: &str| {
        Box::new(ecad_model::Image {
            name: name.parse().unwrap(),
            hash: picture_hash,
            media: ecad_model::objects::image::ImageMedia::Png,
            px: [300, 100],
            bytes: picture.len() as u64,
            before: None,
        })
    };
    let on_page = |width: f64| {
        Box::new(ecad_model::PlacedImage { image: image_id, page, at: Pt::new(50.0, 50.0), size: [width, 10.0], turn: Default::default(), layer })
    };
    ledger
        .commit(
            Author::User,
            "images",
            vec![Op::CreateImage { id: image_id, image: image("Logo") }, Op::CreatePlacedImage { id: placed_id, placed: on_page(30.0) }],
        )
        .unwrap();
    // Two tests, their files kept too.
    let kept_test = |name: &str| {
        let text = format!(r#"{{"format":"ecad-tests/1","tests":[{{"test":"{name}","steps":[{{"wait_ms":100}}]}}]}}"#);
        let hash = ecad_model::objects::attachment::AssetHash(ecad_file::schema::asset_hash(text.as_bytes()));
        let bytes = text.len() as u64;
        let asset = Asset { media: ecad_model::objects::attachment::MEDIA.into(), bytes: text.into_bytes().into() };
        let kind = ecad_model::objects::attachment::AttachmentKind::Test;
        (Box::new(ecad_model::Attachment { name: name.parse().unwrap(), kind, hash, bytes }), hash, asset)
    };
    let [pump, pump_later, fan, lamp] = ["Pump", "Pump, twice", "Fan", "Lamp"].map(|name| {
        let (kept, hash, asset) = kept_test(name);
        ledger.keep_asset(hash, asset);
        kept
    });
    let (pump_id, fan_id): (ecad_model::AttachmentId, ecad_model::AttachmentId) = (ids.fresh(), ids.fresh());
    let both = vec![Op::CreateAttachment { id: pump_id, attachment: pump.clone() }, Op::CreateAttachment { id: fan_id, attachment: fan.clone() }];
    ledger.commit(Author::User, "tests", both).unwrap();
    let spare_image: ecad_model::ImageId = ids.fresh();
    ledger.commit(Author::User, "spare image", vec![Op::CreateImage { id: spare_image, image: image("Spare") }]).unwrap();
    let moved = line(page, layer, 7.0);
    let mut rep_after = rep_wire_v.clone();
    rep_after.role = ecad_model::Role::Drawn;
    let header = StandardHeader {
        id: ids.fresh(),
        name: ecad_model::objects::styles::StyleName::new("S").unwrap(),
        based_on: ecad_model::objects::styles::BasedOn::Iec,
        origin: None,
    };
    let lists = ledger.document().project().clone();
    let spare = lists.locations.iter().find(|l| l.id != cp1 && l.id != cp2).cloned().unwrap();
    let cp9 = ecad_model::Location { parent: Some(cp1), ..ecad_model::Location::new(ids.fresh(), ecad_model::ListTag::new("+CP9").unwrap()) };
    let ops = vec![
        Op::AddPage { id: ids.fresh(), page: Page::titled("2").unwrap(), index: 1 },
        Op::RemovePage { id: page, page: page_v.clone(), index: 0 },
        // A page changed in place.
        Op::ModifyPage {
            id: page,
            before: page_v.clone(),
            after: Page { number: ecad_model::PageNo::parse("7"), sheet: ecad_model::SheetSpec::parse("A2").ok(), ..page_v.clone() },
        },
        Op::AddLayer { id: ids.fresh(), layer: Layer { name: "x".parse().unwrap() } },
        Op::RemoveLayer { id: layer, layer: layer_v.clone() },
        Op::AddItem { id: ids.fresh(), item: line(page, layer, 1.0) },
        Op::ModifyItem { id: item, before: item_v.clone(), after: moved },
        Op::RemoveItem { id: item, item: item_v.clone() },
        Op::CreateDevice { id: ids.fresh(), device: Device::default() },
        Op::DeleteDevice { id: comp, device: comp_v.clone() },
        Op::ModifyDevice {
            id: comp,
            before: comp_v.clone(),
            after: Device { device_type: ecad_model::DeviceType::of_group(ecad_model::DeviceGroup::Motor), ..comp_v.clone() },
        },
        Op::AddConnectionPoint {
            id: ids.fresh(),
            connection_point: ConnectionPoint {
                owner: comp.into(),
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
        Op::RemoveConnectionPoint { id: term, connection_point: point_v.clone() },
        Op::ModifyConnectionPoint {
            id: term,
            before: point_v.clone(),
            after: ConnectionPoint { role: Some(ecad_model::PointRole::Supply), not_used: true, ..point_v.clone() },
        },
        Op::LinkRepresentation { id: ids.fresh(), rep: rep_wire_v.clone() },
        Op::ModifyRepresentation { id: rep_wire, before: rep_wire_v.clone(), after: rep_after },
        Op::UnlinkRepresentation { id: rep_sym, rep: rep_sym_v.clone() },
        Op::CreateWire { id: ids.fresh(), wire: Wire::new(ids.fresh(), ids.fresh(), term, terminal_block3) },
        Op::DeleteWire { id: wire, wire: wire_v.clone() },
        Op::ModifyWire {
            id: wire2,
            before: wire2_v.clone(),
            after: Wire { size: ecad_model::objects::wire::WireSize::parse("2.5"), ..wire2_v.clone() },
        },
        Op::AddRoute { id: ids.fresh(), route: ecad_model::Route { ends: [ecad_model::RouteEnd::Free; 2], ..route_v.clone() } },
        Op::ModifyRoute {
            id: route,
            before: route_v.clone(),
            after: ecad_model::Route { points: vec![Pt::new(0.0, 0.0), Pt::new(0.0, 9.0)], ..route_v.clone() },
        },
        Op::RemoveRoute { id: route, route: route_v.clone() },
        Op::CreateCable { id: ids.fresh(), cable: cable_v.clone() },
        Op::DeleteCable { id: cable, cable: cable_v.clone() },
        Op::ModifyCable {
            id: cable,
            before: cable_v.clone(),
            after: Cable { cores: vec![Core::on_wire(wire2, ecad_model::CoreLabel::new("2").ok())], ..cable_v.clone() },
        },
        Op::SetProperty { object: ObjectRef::Device(comp), key: "note".parse().unwrap(), before: Some("K1".into()), after: None },
        Op::EmbedDefinition { id: ids.fresh(), definition: def_v.clone() },
        Op::RemoveDefinition { id: def, definition: def_v.clone() },
        Op::SetProjectSettings {
            before: ProjectSettings::default(),
            after: ProjectSettings { length_unit: LengthUnit::Inch, ..ProjectSettings::default() },
        },
        Op::NameVersion { name: ecad_model::PointName::version("w").unwrap(), at: 2, description: None },
        Op::UnnameVersion { name: ecad_model::PointName::version("v").unwrap(), at: 1, description: None },
        Op::SetDeviceDefinition { id: comp, before: Some(def), after: None },
        Op::AddFolder { id: ids.fresh(), folder: Folder { name: "G".parse().unwrap(), parent: Some(folder), start: None }, index: 1 },
        Op::RemoveFolder { id: folder, folder: folder_v.clone(), index: 0 },
        Op::ModifyFolder { id: folder, before: folder_v.clone(), after: Folder { name: "Renamed".parse().unwrap(), parent: None, start: None } },
        Op::SetStyle {
            layer: StyleLayer::Project,
            catalogue: ecad_model::StyleCatalogue::Wire,
            id: StyleRef::Builtin("thin".into()),
            before: None,
            after: Some(StyleRecord::new("Thin", ecad_model::objects::styles::StyleBody::empty(ecad_model::StyleCatalogue::Wire))),
        },
        Op::SetStandard { before: None, after: Some(header) },
        // A project rule for a field: required, under the project's own name.
        Op::SetFieldRule {
            at: ecad_model::objects::fields::RuleLevel::Project,
            field: ecad_model::objects::fields::FieldId::PartOrderCode,
            before: None,
            after: Some(ecad_model::objects::fields::FieldRule {
                required: Some(true),
                name: Some(ecad_model::objects::fields::FieldName::new("Article No").unwrap()),
                ..Default::default()
            }),
        },
        // A check turned off, and a row ignored with its reason.
        Op::SetCheckSwitch {
            at: ecad_model::objects::fields::RuleLevel::Project,
            check: ecad_model::objects::checks::CheckKind::OpenEnd,
            before: None,
            after: Some(false),
        },
        Op::SetIgnore {
            finding: ecad_model::objects::checks::Finding::new(ecad_model::objects::checks::CheckKind::Unnumbered, [], ["12".to_string()]),
            before: None,
            after: Some(ecad_model::objects::checks::Ignore { reason: Some("Numbered on site".parse().unwrap()) }),
        },
        // A group of the parts list, and a part placed in it.
        Op::SetBomGroup {
            id: item_group,
            before: None,
            after: Some(Box::new(ecad_model::objects::item_order::ItemGroup { name: "Enclosure".parse().unwrap(), at: place("P") })),
        },
        Op::SetBomPlace {
            part: Box::new(ecad_model::objects::bom::RowPart::Number {
                manufacturer: Some("acme".parse().unwrap()),
                manufacturer_part_no: "tb-1".parse().unwrap(),
                description: None,
                counts: ecad_model::objects::bom::RowCounts::Pieces,
            }),
            before: None,
            after: Some(Box::new(ecad_model::objects::item_order::ItemPlace { group: Some(item_group), at: place("Q") })),
        },
        // Two orders on the BOM: packs of a size picked, and one typed.
        order_on("tb-1", ecad_model::objects::bom::OrderQty::PacksOf(ecad_model::objects::loose_part::Pack::new(5).unwrap())),
        order_on(
            "tb-2",
            ecad_model::objects::bom::OrderQty::Typed(ecad_model::objects::bom::TypedOrder {
                amount: ecad_model::objects::bom::OrderAmount::parse("14", false).unwrap(),
                typed_for: ecad_model::objects::bom::Total::new(8000),
            }),
        ),
        // A location added under another, one moved under another, one taken out; and the project's default.
        Op::AddDesignation(DesignationEntry::Location(cp9)),
        Op::ModifyDesignation {
            before: DesignationEntry::Location(spare.clone()),
            after: DesignationEntry::Location(ecad_model::Location { parent: Some(cp1), ..spare.clone() }),
        },
        Op::RemoveDesignation(DesignationEntry::Location(spare)),
        Op::ModifyProject { before: lists.clone(), after: ecad_model::Project { location: Some(cp1), ..lists.clone() } },
        // A link made and one removed.
        Op::AddDeviceLink { id: ids.fresh(), link: ecad_model::DeviceLink { kind: ecad_model::LinkKind::AuxiliaryBlock, ..link_v } },
        Op::RemoveDeviceLink { id: link, link: link_v },
        // A drawing aid made, changed and removed.
        Op::CreateAid { id: ids.fresh(), aid: ecad_model::Aid::Continuation { name: None, caption: None, direction: None, link: None } },
        Op::ModifyAid {
            id: aid,
            before: ecad_model::Aid::Box(ecad_model::LocationBox::default()),
            after: ecad_model::Aid::Box(ecad_model::LocationBox {
                panel_temperature: Some(ecad_model::geometry::units::Celsius(40.0)),
                ..Default::default()
            }),
        },
        Op::DeleteAid { id: aid, aid: ecad_model::Aid::Box(ecad_model::LocationBox::default()) },
        // A loose part made, changed and removed.
        Op::CreateLoosePart { id: ids.fresh(), part: rail(1) },
        Op::ModifyLoosePart { id: loose, before: rail(2), after: rail(3) },
        Op::DeleteLoosePart { id: loose, part: rail(2) },
        // A report and an output set made, changed and removed, and a page left out of the set.
        Op::CreateReport { id: ids.fresh(), report: wire_list("Loom 2") },
        Op::ModifyReport { id: report, before: wire_list("Loom 1"), after: wire_list("Loom 3") },
        Op::DeleteReport { id: report, report: wire_list("Loom 1") },
        Op::CreateOutputSet { id: ids.fresh(), set: site },
        Op::ModifyOutputSet { id: set, before: output_set("Workshop").settings, after: customer },
        Op::SetOutputPage { id: set, page, before: None, after: Some(ecad_model::objects::output_set::LeftOut::Page) },
        Op::DeleteOutputSet { id: set, set: output_set("Workshop") },
        // An enclosure and a panel item made, changed and removed.
        Op::CreateEnclosure { id: ids.fresh(), enclosure: box_at(cp2) },
        Op::ModifyEnclosure { id: enclosure, before: box_at(cp1), after: Enclosure { door: None, ..box_at(cp1) } },
        Op::DeleteEnclosure { id: enclosure, enclosure: box_at(cp1) },
        Op::CreatePanelItem { id: ids.fresh(), item: din(300.0) },
        Op::ModifyPanelItem { id: panel_rail, before: din(500.0), after: din(400.0) },
        Op::DeletePanelItem { id: panel_rail, item: din(500.0) },
        // An underlay made, changed and removed.
        Op::CreateUnderlay { id: ids.fresh(), underlay: Box::new(drawing(2.0)) },
        Op::ModifyUnderlay { id: underlay_id, before: Box::new(drawing(1.0)), after: Box::new(drawing(0.5)) },
        Op::DeleteUnderlay { id: underlay_id, underlay: Box::new(drawing(1.0)) },
        // An image and its place on a page, made, changed and removed.
        Op::CreateImage { id: ids.fresh(), image: image("Photo") },
        Op::ModifyImage { id: image_id, before: image("Logo"), after: image("Mark") },
        Op::DeleteImage { id: spare_image, image: image("Spare") },
        Op::CreateAttachment { id: ids.fresh(), attachment: lamp },
        Op::ModifyAttachment { id: pump_id, before: pump, after: pump_later },
        Op::DeleteAttachment { id: fan_id, attachment: fan },
        Op::CreatePlacedImage { id: ids.fresh(), placed: on_page(20.0) },
        Op::ModifyPlacedImage { id: placed_id, before: on_page(30.0), after: on_page(60.0) },
        Op::DeletePlacedImage { id: placed_id, placed: on_page(30.0) },
    ];
    for op in ops {
        let name = op.name();
        let back = op.inverse();
        ledger.commit(Author::User, name, vec![op, back]).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    ledger
}

/// The ops recorded with an old and a new value: each sets one value, not an object.
const ONE_VALUE: [&str; 7] = ["SetBomGroup", "SetBomOrder", "SetBomPlace", "SetCheckSwitch", "SetDeviceDefinition", "SetIgnore", "SetProperty"];

/// Whatever kind of object an op changes, its record holds the fields that changed and not the object, and reads back
/// whole. A new op that records an object before and after fails here.
#[test]
fn every_change_of_an_object_is_recorded_by_its_fields() {
    let ledger = every_op_ledger();
    let mut doc = ecad_model::Document::default();
    let mut changed = BTreeSet::new();
    for tx in ledger.log() {
        let record = ecad_file::record::tx_value(tx).unwrap();
        for op in record["ops"].as_array().unwrap() {
            let name = op["op"].as_str().unwrap();
            assert_eq!(op.get("before").is_some() || op.get("after").is_some(), ONE_VALUE.contains(&name), "{op:#}");
            if let Some(changes) = op["changes"].as_array() {
                assert!(!changes.is_empty(), "{op:#}");
                changed.insert(name.to_string());
            }
        }
        let read = ecad_file::record::decode_tx(&record).unwrap_or_else(|e| panic!("{}: {e:?}", tx.label));
        assert_eq!(&read.apply(&mut doc).unwrap(), tx, "{}", tx.label);
    }
    assert_eq!(&doc, ledger.document());
    let modify = all_ops().into_iter().filter(|n| n.starts_with("Modify")).map(String::from);
    let set = ["SetFieldRule", "SetOutputPage", "SetProjectSettings", "SetStandard", "SetStyle"].map(String::from);
    assert_eq!(changed, modify.chain(set).collect());
}

fn ok(v: &Value) -> &Value {
    assert!(v.get("error").is_none(), "{v:#}");
    &v["ok"]
}

fn ops_of(record: &Value) -> Vec<String> {
    record["ops"].as_array().map(|a| a.iter().filter_map(|o| o["op"].as_str().map(String::from)).collect()).unwrap_or_default()
}

/// Whether Readable says a wire list whole: one of these names, its columns, and what its rows are in order of.
fn wire_list_said(report: &Value, names: &[&str]) -> bool {
    let fields = |list: &str| -> Vec<&str> {
        report["lists"]["wires"][list].as_array().map(|a| a.iter().filter_map(|c| c["field"].as_str()).collect()).unwrap_or_default()
    };
    report["name"].as_str().is_some_and(|n| names.contains(&n))
        && ["wire_number", "from", "to", "cross_section"].iter().all(|c| fields("columns").contains(c))
        && fields("sort") == ["from_location", "from", "to"]
}

#[test]
fn every_op_kind_renders_raw_and_readable() {
    let dir = TempDir::new("lane-069");
    let ledger = every_op_ledger();
    let path = written(&dir, &ledger);
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let all = all_ops();

    // The Tables view: every transactions row, expanded Readable and Raw.
    let rows = ask(s, json!({"op": "rows", "table": "transactions", "count": 1000}));
    let rows = ok(&rows)["rows"].as_array().unwrap().clone();
    // The oldest steps are packed in a block: a row that holds several.
    assert!(rows.len() > 1 && (rows.len() as u64) < ledger.head(), "{} rows", rows.len());
    let mut shown = Vec::new();
    let mut readable_ops = BTreeSet::new();
    let mut field_rule_seen = false;
    let mut choices_seen = BTreeSet::new();
    for r in &rows {
        let key = r["key"].as_str().unwrap();
        let readable = ask(s, json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
        let readable = ok(&readable);
        assert!(readable.get("decode_error").is_none(), "{key}: {readable:#}");
        let decoded = &readable["decoded"];
        let raw = ask(s, json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
        let raw = ok(&raw);
        let hex = raw["hex"].as_str().unwrap();
        assert_eq!(raw["form"], "raw");
        assert!(!hex.is_empty() && hex.len() == 2 * raw["size"].as_u64().unwrap() as usize && raw["truncated"] == false, "{key}: {raw:#}");
        // Raw is the same steps: its bytes unpack to what Readable shows.
        let unpacked = unpack_step(&path, &unhex(key), &unhex(hex)).unwrap_or_else(|e| panic!("{key}: {e}"));
        assert_eq!(&unpacked, decoded, "{key}");
        match decoded["steps"].as_array() {
            Some(steps) => shown.extend(steps.iter().map(|step| step["record"].clone())),
            None => shown.push(decoded["record"].clone()),
        }
    }
    assert_eq!(shown.len() as u64, ledger.head(), "every transaction");
    for (record, made) in shown.iter().zip(ledger.log()) {
        let key = made.seq;
        assert_eq!(record["type"], "tx", "{key}: {record:#}");
        // Readable is the record itself: it decodes back to exactly the transaction in the ledger.
        let tx = ecad_file::record::decode_tx(record).unwrap_or_else(|e| panic!("{key}: {e:?}"));
        assert_eq!(tx, ecad_file::record::recorded(made).unwrap(), "{key}");
        readable_ops.extend(ops_of(record));
        for o in record["ops"].as_array().into_iter().flatten() {
            // Readable names the check, and says off, or ignored and why.
            let said = match o["op"].as_str() {
                Some("SetCheckSwitch") => o["check"] == "open-end" && o["at"] == "project" && (o["after"] == false || o["before"] == false),
                Some("SetIgnore") => {
                    let reason = |side: &str| o[side]["reason"] == "Numbered on site";
                    o["finding"]["check"] == "unnumbered" && o["finding"]["facts"][0] == "12" && (reason("after") || reason("before"))
                }
                // The order as data, with the row it is on.
                Some("SetBomOrder") => {
                    let order = if o["after"].is_null() { &o["before"] } else { &o["after"] };
                    match o["row"]["part"]["number"]["manufacturer_part_no"].as_str() {
                        Some("tb-1") => order["packs_of"] == 5,
                        Some("tb-2") => order["typed"]["amount"]["qty"] == "14" && order["typed"]["typed_for"] == "8",
                        _ => false,
                    }
                }
                // A group by its name, and a part with the group it is in.
                Some(name @ ("SetBomGroup" | "SetBomPlace")) => {
                    let now = if o["after"].is_null() { &o["before"] } else { &o["after"] };
                    now["at"].is_string()
                        && if name == "SetBomGroup" {
                            now["name"] == "Enclosure"
                        } else {
                            now["group"].is_string() && o["part"]["number"]["manufacturer_part_no"] == "tb-1"
                        }
                }
                // An output set by its name, with how it is written and what it leaves out.
                Some("CreateOutputSet" | "DeleteOutputSet") => {
                    let (set, left_out) = (&o["set"]["settings"], &o["set"]["left_out"]);
                    let whole = set["format"] == "pdf" && set["black"] == true && set["line_weights"] == true && set["release"] == false;
                    whole
                        && match set["name"].as_str() {
                            Some("Workshop") => left_out.is_null(),
                            Some("Site") => {
                                left_out.as_object().is_some_and(|pages| pages.len() == 1 && pages.values().all(|p| *p == json!({"sheets": [1]})))
                            }
                            _ => false,
                        }
                }
                // Each field that changed, from what and to what; a side that was not there is left out.
                Some("ModifyOutputSet") => {
                    let to_customer = json!([
                        {"field": ["black"], "from": true, "to": false},
                        {"field": ["format"], "from": "pdf", "to": "dxf"},
                        {"field": ["name"], "from": "Workshop", "to": "Customer"},
                        {"field": ["without"], "to": ["wire_labels"]},
                    ]);
                    let to_workshop = json!([
                        {"field": ["black"], "from": false, "to": true},
                        {"field": ["format"], "from": "dxf", "to": "pdf"},
                        {"field": ["name"], "from": "Customer", "to": "Workshop"},
                        {"field": ["without"], "from": ["wire_labels"]},
                    ]);
                    o["changes"] == to_customer || o["changes"] == to_workshop
                }
                Some("SetOutputPage") => {
                    let (made, undone) = (json!([{"field": [], "to": "page"}]), json!([{"field": [], "from": "page"}]));
                    o["page"].is_string() && (o["changes"] == made || o["changes"] == undone)
                }
                // A report by its name, with its columns and its order.
                Some("CreateReport" | "DeleteReport") => wire_list_said(&o["report"], &["Loom 1", "Loom 2"]),
                Some("ModifyReport") => {
                    let c = &o["changes"][0];
                    o["changes"].as_array().is_some_and(|c| c.len() == 1) && c["field"] == json!(["name"]) && c["from"] != c["to"]
                }
                _ => continue,
            };
            assert!(said, "{key}: {o:#}");
            choices_seen.insert(o["op"].as_str().unwrap().to_string());
        }
        if let Some(rule) = record["ops"].as_array().into_iter().flatten().find(|o| o["op"] == "SetFieldRule") {
            // Readable names the field, the level, and what the rule sets.
            field_rule_seen = true;
            assert!(
                rule["field"] == "part.supplier_part_no"
                    && rule["at"] == "project"
                    && rule["changes"][0]["to"]["required"] == true
                    && rule["changes"][0]["to"]["name"] == "Article No",
                "{key}: {rule:#}"
            );
        }
    }
    let looked_at = [
        "CreateOutputSet",
        "CreateReport",
        "DeleteOutputSet",
        "DeleteReport",
        "ModifyOutputSet",
        "ModifyReport",
        "SetBomGroup",
        "SetBomOrder",
        "SetBomPlace",
        "SetCheckSwitch",
        "SetIgnore",
        "SetOutputPage",
    ];
    assert_eq!(choices_seen, looked_at.map(String::from).into(), "each of these changes is in the table");
    assert!(field_rule_seen, "the field rule's transaction is in the table");
    let readable_ops: BTreeSet<&str> = readable_ops.iter().map(String::as_str).collect();
    assert_eq!(readable_ops, all, "every op kind renders in Readable");
    // The op names follow the code (no "Terminal" op is left).
    assert!(
        readable_ops.contains("AddConnectionPoint")
            && readable_ops.contains("RemoveConnectionPoint")
            && readable_ops.contains("ModifyConnectionPoint"),
        "{readable_ops:?}"
    );
    assert!(!readable_ops.iter().any(|o| o.contains("Terminal")), "{readable_ops:?}");

    // The History log: every transaction's record, as the row expand shows it.
    let log = ask(s, json!({"op": "log", "branch": "main", "from": 0, "count": 1000, "detail": true}));
    let log = ok(&log)["rows"].as_array().unwrap().clone();
    assert_eq!(log.len() as u64, ledger.head());
    let mut logged = BTreeSet::new();
    for r in &log {
        assert_eq!(r["decodes"], true, "{r:#}");
        let tx = ecad_file::record::decode_tx(&r["record"]).unwrap_or_else(|e| panic!("log {}: {e:?}", r["seq"]));
        assert_eq!(tx, ecad_file::record::recorded(&ledger.log()[tx.seq as usize - 1]).unwrap());
        logged.extend(ops_of(&r["record"]));
    }
    let logged: BTreeSet<&str> = logged.iter().map(String::as_str).collect();
    assert_eq!(logged, all, "every op kind renders in the log");
}
