//! The cable planning model: the fields a cable stores, their
//! bounds, and the reads over them (planned ends, glands, shield, part values, drawn pages and
//! ends, off-plan ends and value checks). Pure rules over the document; the commands that write
//! them are `ecad_engine::commands::cable`.

pub mod apart;
pub mod asked;
pub(crate) mod by_size;
pub mod cable_marks;
pub mod commands;
pub mod cores;
pub mod ends;
pub mod glands;
pub mod hover;
pub mod layout;
pub mod marks;
pub mod shields;
pub mod slash;
pub mod type_cores;
pub(crate) mod typed_sizes;
pub mod words;
use ecad_model::objects::fields::FieldId;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{CableId, CorePosition, Document, ItemKind, PageId, Primitive, StyleRef, Subject};

pub use crate::cables::ends::{Ends, ends};
use crate::checks::{Check, Fill, Fix, Kind, Object, Sentence};
use crate::locations::designations::{self, Aspect};
use crate::styles::cable;
use crate::wires::words::wire_name;
use ecad_model::objects::parts::{PartField, PartLine};
use ecad_model::objects::styles::cable::CoreOffer;

/// The pages a cable core is drawn on: its wire's pages, or its line's page while it has no wire.
pub(crate) fn member_pages(doc: &Document, m: &ecad_model::Core) -> BTreeSet<PageId> {
    match m.position {
        ecad_model::CorePosition::Wire(w) => crate::wires::routes::wire_pages(doc, w),
        ecad_model::CorePosition::Route { route, .. } => doc.routes().get(&route).map(|r| r.page).into_iter().collect(),
        ecad_model::CorePosition::Unplaced => BTreeSet::new(),
    }
}

/// A cable end, in the order the cable is drawn ([`ends`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    From,
    To,
}

impl Side {
    /// Both ends, From first.
    pub const BOTH: [Side; 2] = [Side::From, Side::To];

    /// `from`, `to`: the JSON word and the stored key's part.
    pub fn word(self) -> &'static str {
        match self {
            Side::From => "from",
            Side::To => "to",
        }
    }

    /// `From end`, `To end`, in words.
    pub fn words(self) -> &'static str {
        match self {
            Side::From => "From end",
            Side::To => "To end",
        }
    }
}

impl Side {
    /// What this end of a cable is planned to be.
    pub fn plan(self, ends: &ecad_model::CableEnds) -> &ecad_model::document::doc::cable::EndPlan {
        match self {
            Side::From => &ends.from,
            Side::To => &ends.to,
        }
    }
}

/// A cable field the manager edits; [`CableField::key`] is its stored property (its input word for
/// the typed fields: the cable type and the shield).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CableField {
    Tag,
    CableType,
    Cores,
    Length,
    Gland(Side),
    ShieldInside(Side),
    /// Which of its shields are earthed at that end.
    ShieldEarthed(Side),
    Shield,
    Manufacturer,
    ManufacturerPartNo,
    Supplier,
    SupplierPartNo,
    Description,
    /// The web address of the manufacturer's page or document about it.
    Datasheet,
    /// The web address of the company's own place for it.
    Link,
    /// The sizes it is sold in: metres on a reel, or pieces of a premade cable.
    PackSize,
    /// How it is supplied: cut from a reel, or premade.
    Supplied,
    /// Whether the BOM lists it.
    OnBom,
    EndLocation(Side),
    EndFunction(Side),
}

impl CableField {
    /// Every field, in the Details pane's order.
    pub const ALL: [CableField; 25] = [
        CableField::Tag,
        CableField::CableType,
        CableField::Cores,
        CableField::Shield,
        CableField::Manufacturer,
        CableField::ManufacturerPartNo,
        CableField::Supplier,
        CableField::SupplierPartNo,
        CableField::Description,
        CableField::Datasheet,
        CableField::Link,
        CableField::PackSize,
        CableField::Supplied,
        CableField::OnBom,
        CableField::Length,
        CableField::EndFunction(Side::From),
        CableField::EndLocation(Side::From),
        CableField::Gland(Side::From),
        CableField::ShieldInside(Side::From),
        CableField::ShieldEarthed(Side::From),
        CableField::EndFunction(Side::To),
        CableField::EndLocation(Side::To),
        CableField::Gland(Side::To),
        CableField::ShieldInside(Side::To),
        CableField::ShieldEarthed(Side::To),
    ];

    /// The stored property key.
    pub fn key(self) -> &'static str {
        match self {
            CableField::Tag => ecad_model::naming::tag::TAG_KEY,
            CableField::CableType => cable::CABLE_TYPE,
            CableField::Cores => crate::cables::cores::CORES_KEY,
            CableField::Length => "length",
            CableField::Gland(Side::From) => "gland.from",
            CableField::Gland(Side::To) => "gland.to",
            CableField::ShieldInside(Side::From) => "end.from.shield_inside",
            CableField::ShieldEarthed(Side::From) => "end.from.shield_earthed",
            CableField::ShieldInside(Side::To) => "end.to.shield_inside",
            CableField::ShieldEarthed(Side::To) => "end.to.shield_earthed",
            CableField::Shield => "shield",
            CableField::Manufacturer => "manufacturer",
            CableField::Supplier => "supplier",
            CableField::SupplierPartNo => ecad_model::objects::devices::SUPPLIER_PART_NO_KEY,
            CableField::ManufacturerPartNo => "manufacturer_part_no",
            CableField::Description => "description",
            CableField::Datasheet => ecad_model::objects::devices::DATASHEET_KEY,
            CableField::Link => ecad_model::objects::devices::LINK_KEY,
            CableField::PackSize => "pack_size",
            CableField::Supplied => "supplied",
            CableField::OnBom => "on_bom",
            CableField::EndLocation(Side::From) => "end.from.location",
            CableField::EndLocation(Side::To) => "end.to.location",
            CableField::EndFunction(Side::From) => "end.from.function",
            CableField::EndFunction(Side::To) => "end.to.function",
        }
    }

    /// The field a stored key names.
    pub fn parse(key: &str) -> Option<CableField> {
        CableField::ALL.into_iter().find(|f| f.key() == key)
    }

    /// The field's name in words (`Length`, `Gland, To end`).
    pub fn label(self) -> String {
        match self {
            CableField::Tag => "Tag".into(),
            CableField::CableType => FieldId::CableType.label().into(),
            CableField::Cores => "Cores".into(),
            CableField::Length => "Length".into(),
            CableField::Shield => "Shield".into(),
            CableField::Manufacturer => FieldId::CableMaker.label().into(),
            CableField::Supplier => FieldId::CableSupplier.label().into(),
            CableField::SupplierPartNo => FieldId::CableOrderCode.label().into(),
            CableField::ManufacturerPartNo => FieldId::CableNumber.label().into(),
            CableField::Description => "Description".into(),
            CableField::Datasheet => ecad_model::objects::parts::DATASHEET.into(),
            CableField::Link => ecad_model::objects::parts::LINK.into(),
            CableField::PackSize => FieldId::PartPack.label().into(),
            CableField::Supplied => "Supplied".into(),
            CableField::OnBom => ecad_model::objects::parts::INCLUDE.into(),
            CableField::Gland(s) => format!("Gland, {}", s.words()),
            CableField::ShieldInside(s) => format!("Shield connected inside, {}", s.words()),
            CableField::ShieldEarthed(s) => format!("Shield earthed, {}", s.words()),
            CableField::EndLocation(s) => format!("Planned location, {}", s.words()),
            CableField::EndFunction(s) => format!("Planned function, {}", s.words()),
        }
    }

    /// The field's name in the middle of a sentence (`length`, `gland, To end`), as a value the catalog
    /// translates when shown.
    pub fn phrase(self) -> Fill {
        let side = |s: Side| Fill::Word(s.words());
        // A part's field reads by its own name wherever it is said.
        let named = |f: FieldId| Fill::from(Sentence::new(f.label()));
        match self {
            CableField::Tag => Fill::Word("tag"),
            CableField::CableType => Fill::Word("cable type"),
            CableField::Cores => Fill::Word("cores"),
            CableField::Length => Fill::Word("length"),
            CableField::Shield => Fill::Word("shield"),
            CableField::Manufacturer => named(FieldId::CableMaker),
            CableField::Supplier => named(FieldId::CableSupplier),
            CableField::SupplierPartNo => named(FieldId::CableOrderCode),
            CableField::ManufacturerPartNo => named(FieldId::CableNumber),
            CableField::Description => Fill::Word("description"),
            CableField::Datasheet => Sentence::new(ecad_model::objects::parts::DATASHEET).into(),
            CableField::Link => Sentence::new(ecad_model::objects::parts::LINK).into(),
            CableField::PackSize => named(FieldId::PartPack),
            CableField::Supplied => Fill::Word("Supplied"),
            CableField::OnBom => Sentence::new(ecad_model::objects::parts::INCLUDE).into(),
            CableField::Gland(s) => Sentence::new("gland, {side}").with("side", side(s)).into(),
            CableField::ShieldInside(s) => Sentence::new("shield connected inside, {side}").with("side", side(s)).into(),
            CableField::ShieldEarthed(s) => Sentence::new("shield earthed, {side}").with("side", side(s)).into(),
            CableField::EndLocation(s) => Sentence::new("planned location, {side}").with("side", side(s)).into(),
            CableField::EndFunction(s) => Sentence::new("planned function, {side}").with("side", side(s)).into(),
        }
    }
}

use ecad_model::objects::styles::cable::Shield;

pub use crate::cables::cores::clip;

/// Where a shown value comes from: the hint `set here`, `from type`,
/// `chosen by rule`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Here,
    Type,
    Rule,
}

impl Source {
    pub fn hint(self) -> &'static str {
        match self {
            Source::Here => "set here",
            Source::Type => "from type",
            Source::Rule => "chosen by rule",
        }
    }
}

/// Most characters of a whole refusal.
pub(crate) const MAX_WORDS: usize = 400;
/// Most wires one cable may hold (input-derived sizes are capped, never trusted).
pub const MAX_CABLE_MEMBERS: usize = 10_000;

/// Shortest and longest cable length stored, in metres.
pub(crate) const MIN_LENGTH: f64 = 0.1;

pub(crate) const MAX_LENGTH: f64 = 10_000.0;

/// Longest text stored (manufacturer, part number, description).
pub const MAX_TEXT: usize = 64;

/// A length read from text: metres, within bounds.
pub(crate) fn length_of(text: &str) -> Option<f64> {
    // Metres (`12`, `12 m`), or another unit the rating reads (`12000 mm`).
    let t = text.trim();
    let plain = t.strip_suffix('m').map_or(t, str::trim_end).parse::<f64>().ok();
    plain.or_else(|| crate::devices::ratings::parse::length_m(t)).filter(|v| v.is_finite() && (MIN_LENGTH..=MAX_LENGTH).contains(v))
}

fn text_ok(t: &str, max: usize) -> bool {
    ecad_model::naming::text::check(t, max).is_ok()
}

/// A stored value of cable `k` that ECAD reads: its property for `field`, when within bounds.
/// Entry keys (planned ends) and the cable type are given as stored; tags as stored.
pub fn read(doc: &Document, k: CableId, field: CableField) -> Option<String> {
    let c = doc.cables().get(&k)?;
    if field == CableField::Shield {
        return c.shield.map(|s| ecad_model::naming::words::Word::word(s).to_string());
    }
    if field == CableField::Supplied {
        return c.supplied.map(|s| ecad_model::naming::words::Word::word(s).to_string());
    }
    if let CableField::PackSize | CableField::OnBom = field {
        let line = c.part.as_deref()?;
        return bom_text(line, field);
    }
    if field == CableField::Cores {
        return c.offer.as_ref().map(ToString::to_string);
    }
    if let CableField::Gland(_) | CableField::ShieldInside(_) | CableField::ShieldEarthed(_) = field {
        return c.value(field.key());
    }
    if field == CableField::CableType {
        return c
            .cable_type
            .as_ref()
            .filter(|id| ecad_model::registry::styles::exists(doc, &crate::styles::cable::CATALOGUE, id))
            .map(StyleRef::text);
    }
    if field == CableField::Length {
        return c.length.map(|l| l.to_string());
    }
    let v = c.value(field.key())?;
    valid(doc, field, &v).then(|| v.trim().to_string())
}

/// The pack sizes (`50, 100`) or the BOM tick (`yes`, `no`) of a cable's part line, as text.
fn bom_text(line: &PartLine, field: CableField) -> Option<String> {
    use ecad_model::objects::parts::OnBom;
    match field {
        CableField::PackSize => (!line.pack_size.is_empty()).then(|| line.pack_size.to_string()),
        _ => line.on_bom.map(|b| ecad_model::naming::words::flag_word(b != OnBom::LeftOut).to_string()),
    }
}

/// How cable `k` is supplied: its own, else its cable type's, else cut from a reel.
pub fn supplied(doc: &Document, k: CableId) -> (ecad_model::objects::styles::cable::Supplied, Source) {
    match doc.cables().get(&k).and_then(|c| c.supplied) {
        Some(s) => (s, Source::Here),
        None => (supplied_by_type(doc, k), Source::Type),
    }
}

/// How cable `k`'s cable type is supplied, whatever the cable says itself; cut from a reel when that is not said.
pub fn supplied_by_type(doc: &Document, k: CableId) -> ecad_model::objects::styles::cable::Supplied {
    use ecad_model::naming::words::Word;
    let word = type_of(doc, k).and_then(|id| cable::type_text(doc, &id, cable::TYPE_SUPPLIED));
    word.and_then(|t| Word::parse(&t)).unwrap_or_default()
}

/// Whether a stored value of `field` is within bounds.
fn valid(doc: &Document, field: CableField, v: &str) -> bool {
    match field {
        CableField::Length => length_of(v).is_some(),
        // Typed fields: what they hold is a value.
        CableField::Gland(_) | CableField::ShieldInside(_) | CableField::ShieldEarthed(_) => true,
        CableField::PackSize | CableField::Supplied | CableField::OnBom => true,
        CableField::Datasheet | CableField::Link => ecad_model::naming::web::WebAddress::new(v).is_ok(),
        CableField::Shield => <Shield as ecad_model::naming::words::Word>::parse(v).is_some(),
        CableField::Manufacturer | CableField::ManufacturerPartNo | CableField::Supplier | CableField::SupplierPartNo | CableField::Description => {
            text_ok(v, MAX_TEXT)
        }
        CableField::Cores => crate::cables::cores::parse_core_offer(v).is_ok(),
        CableField::EndLocation(_) => designations::designation_of(doc, Aspect::Location, v.trim()).is_some(),
        CableField::EndFunction(_) => designations::designation_of(doc, Aspect::Function, v.trim()).is_some(),
        CableField::CableType => {
            StyleRef::parse(v).is_some_and(|id| ecad_model::registry::styles::exists(doc, &crate::styles::cable::CATALOGUE, &id))
        }
        CableField::Tag => !v.trim().is_empty(),
    }
}

/// The fields a file holds out of bounds (a file made elsewhere): `cable-bad-value`.
pub(crate) fn bad_values(doc: &Document, k: CableId) -> Vec<(CableField, String)> {
    let Some(c) = doc.cables().get(&k) else { return Vec::new() };
    let checked = [
        CableField::Length,
        CableField::Manufacturer,
        CableField::ManufacturerPartNo,
        CableField::Supplier,
        CableField::SupplierPartNo,
        CableField::Description,
        CableField::EndLocation(Side::From),
        CableField::EndLocation(Side::To),
        CableField::EndFunction(Side::From),
        CableField::EndFunction(Side::To),
    ];
    checked
        .into_iter()
        .filter_map(|f| {
            let v = c.value(f.key())?;
            (!valid(doc, f, &v)).then(|| (f, v.chars().take(24).filter(|c| !c.is_control()).collect()))
        })
        .collect()
}

/// Whether cable `k` is drawn: a core on a line, or a representation. Its stored unplaced
/// cores do not draw it.
pub fn is_drawn(doc: &Document, k: CableId) -> bool {
    doc.cables().get(&k).is_some_and(|c| c.cores.iter().any(|m| m.position != ecad_model::CorePosition::Unplaced))
        || doc.representations_of(Subject::Cable(k)).next().is_some()
}

/// The cables not drawn yet, in tag order. O(cables): the pickers build it once when opened.
pub fn not_drawn(doc: &Document) -> Vec<CableId> {
    let mut v: Vec<(String, CableId)> =
        doc.cables().keys().filter(|k| !is_drawn(doc, **k)).map(|k| (crate::cables::cable_title(doc, *k), *k)).collect();
    v.sort_by(|a, b| crate::locations::natural_cmp(&a.0, &b.0));
    v.into_iter().map(|(_, k)| k).collect()
}

/// The cables whose planned ends store entry `key` (a rename shows the new tag there).
/// O(cables), on a rename of the project's list only.
pub fn planning(doc: &Document, key: &str) -> Vec<CableId> {
    doc.cables().iter().filter(|(_, c)| planned_fields().iter().any(|(_, f)| c.value(f).is_some_and(|v| v == key))).map(|(k, _)| *k).collect()
}

/// The fields that say where a cable is planned to end, each with the aspect it names.
pub(crate) fn planned_fields() -> [(Aspect, &'static str); 4] {
    [
        (Aspect::Location, CableField::EndLocation(Side::From).key()),
        (Aspect::Function, CableField::EndFunction(Side::From).key()),
        (Aspect::Location, CableField::EndLocation(Side::To).key()),
        (Aspect::Function, CableField::EndFunction(Side::To).key()),
    ]
}

/// Cable `k`'s planned tag of `aspect` at `side` (`+CAB1`), when it names an entry.
pub fn planned(doc: &Document, k: CableId, side: Side, aspect: Aspect) -> Option<String> {
    let field = match aspect {
        Aspect::Location => CableField::EndLocation(side),
        Aspect::Function => CableField::EndFunction(side),
    };
    let key = doc.cables().get(&k)?.value(field.key())?;
    designations::designation_of(doc, aspect, &key)
}

/// Cable `k`'s plan at `side` in words (`=PUMP +CAB1`), when it has one.
pub fn plan_words(doc: &Document, k: CableId, side: Side) -> Option<String> {
    let parts: Vec<String> = [Aspect::Function, Aspect::Location].into_iter().filter_map(|a| planned(doc, k, side, a)).collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// Cable `k`'s cable type, when it names one that exists.
pub(crate) fn type_of(doc: &Document, k: CableId) -> Option<StyleRef> {
    cable::of(doc, k)
}

/// Cable `k`'s gland at `side` by name, and whether it was picked there or chosen by the rule ([`glands`]).
pub fn gland(doc: &Document, k: CableId, side: Side) -> Option<(String, Source)> {
    match glands::at(doc, k, side)? {
        glands::AtEnd::Picked(id) => Some((glands::name(doc, &id), Source::Here)),
        glands::AtEnd::Chosen(id) => Some((glands::name(doc, &id), Source::Rule)),
        glands::AtEnd::None | glands::AtEnd::NotChosen(_) => None,
    }
}

/// Cable `k`'s outer diameter in millimetres, from its cable type.
fn outer_diameter(doc: &Document, k: CableId) -> Option<f64> {
    cable::type_text(doc, &type_of(doc, k)?, cable::TYPE_OUTER_DIAMETER).and_then(|d| cable::outer_diameter(&d))
}

/// The voltage cable `k`'s type is made for.
pub(crate) fn rated_voltage(doc: &Document, k: CableId) -> Option<ecad_model::objects::styles::cable::CableVoltage> {
    cable::type_text(doc, &type_of(doc, k)?, cable::TYPE_RATED_VOLTAGE).and_then(|t| ecad_model::objects::styles::cable::CableVoltage::parse(&t))
}

/// Whether cable `k` is armoured, from its cable type.
fn armoured(doc: &Document, k: CableId) -> bool {
    let flag = |id| cable::type_text(doc, &id, cable::TYPE_ARMOURED).and_then(|t| ecad_model::naming::words::flag(&t));
    type_of(doc, k).and_then(flag).unwrap_or(false)
}

/// Cable `k`'s shield: its own field, else its cable type's.
pub fn shield(doc: &Document, k: CableId) -> Option<(Shield, Source)> {
    if let Some(s) = doc.cables().get(&k)?.shield {
        return Some((s, Source::Here));
    }
    let id = type_of(doc, k)?;
    cable::type_text(doc, &id, cable::TYPE_SHIELD).and_then(|w| <Shield as ecad_model::naming::words::Word>::parse(&w)).map(|s| (s, Source::Type))
}

/// Cable type `id`'s part, each field as the type gives it (its record, else the standard's or the built-in's).
pub fn type_part(doc: &Document, id: &StyleRef) -> PartLine {
    crate::styles::part_line(|key| cable::type_text(doc, id, key))
}

/// Cable `cab`'s part as shown, over its cable type's ([`PartLine::over`]), and the fields that came from the
/// type. `cab` may be one about to be written (a command's answer reads the cable after its edit).
pub fn part_of(doc: &Document, cab: &ecad_model::Cable) -> (PartLine, Vec<PartField>) {
    let own = cab.part.as_deref().cloned().unwrap_or_default();
    let ty = cab.cable_type.as_ref().filter(|id| ecad_model::registry::styles::exists(doc, &cable::CATALOGUE, id));
    match ty.map(|id| type_part(doc, id)) {
        Some(d) => (own.over(&d), own.inherits(&d)),
        None => (own, Vec::new()),
    }
}

/// The part field a cable field shows, when it is one.
fn part_field(field: CableField) -> Option<PartField> {
    Some(match field {
        CableField::Manufacturer => PartField::Manufacturer,
        CableField::ManufacturerPartNo => PartField::ManufacturerPartNo,
        CableField::Description => PartField::Description,
        CableField::Datasheet => PartField::Datasheet,
        CableField::Link => PartField::Link,
        CableField::Supplier => PartField::Supplier,
        CableField::SupplierPartNo => PartField::SupplierPartNo,
        CableField::PackSize => PartField::PackSize,
        CableField::OnBom => PartField::OnBom,
        _ => return None,
    })
}

/// Cable `k`'s manufacturer, part number, supplier, supplier part number or description, as [`part_of`] reads it: its own
/// (`Here`), else inherited from its cable type (`Type`).
pub fn part_value(doc: &Document, k: CableId, field: CableField) -> Option<(String, Source)> {
    let Some(f) = part_field(field) else {
        return read(doc, k, field).map(|v| (v, Source::Here));
    };
    let (line, inherited) = part_of(doc, doc.cables().get(&k)?);
    let from = if inherited.contains(&f) { Source::Type } else { Source::Here };
    if let PartField::PackSize | PartField::OnBom = f {
        return bom_text(&line, field).map(|v| (v, from));
    }
    let v = match f {
        PartField::Manufacturer => line.manufacturer(),
        PartField::ManufacturerPartNo => line.manufacturer_part_no(),
        PartField::Supplier => line.supplier(),
        PartField::SupplierPartNo => line.supplier_part_no(),
        PartField::Datasheet => line.datasheet(),
        PartField::Link => line.link(),
        _ => line.description.as_ref().map(|t| t.as_str()),
    }?;
    Some((v.to_string(), from))
}

/// Cable `k`'s supplier and its number there (Supplier Part No): its own, else its cable type's; empty when unknown.
pub fn supplier_of(doc: &Document, k: CableId) -> (String, String) {
    let v = |f: CableField| part_value(doc, k, f).map(|(v, _)| v).unwrap_or_default();
    (v(CableField::Supplier), v(CableField::SupplierPartNo))
}

/// Cable `k`'s cores as written (`4G`, `BN,BK,GY`, `4G2.5+2x1.5`) and where they come from: cores with sizes of their own are the cable's.
pub fn cores_shown(doc: &Document, k: CableId) -> Option<(String, Source)> {
    let (text, src) = by_size::shown(doc, doc.cables().get(&k)?)?;
    Some((
        text,
        match src {
            crate::cables::cores::OfferSource::Cores => Source::Here,
            crate::cables::cores::OfferSource::Type => Source::Type,
        },
    ))
}

/// The place of a cable's drawing `r` (`2/D1`): its first item's, else its page's number.
fn place_words(doc: &Document, r: &ecad_model::Representation) -> String {
    let at = r.items.first().and_then(|i| doc.items().get(i)).and_then(|i| match &i.kind {
        ItemKind::Primitive(Primitive::Line { a, .. }) => Some(*a),
        ItemKind::Primitive(Primitive::Point { at }) => Some(*at),
        ItemKind::Primitive(Primitive::Polyline { vertices, .. }) => vertices.first().copied(),
        _ => None,
    });
    at.and_then(|a| ecad_model::connectivity::wiring::place(doc, r.page, a))
        .map_or_else(|| crate::references::cables::page_number(doc, r.page), |p| p.text(doc.settings().reference_style()))
}

/// The pages cable `k` is drawn on, with the place of its slash (`2/D1`), in book order: its
/// representations' pages, else its members' route pages.
pub fn drawn_pages(doc: &Document, k: CableId) -> Vec<(PageId, String)> {
    let mut out: BTreeMap<PageId, String> = BTreeMap::new();
    for (_, r) in doc.representations_of(Subject::Cable(k)) {
        let words = place_words(doc, r);
        out.entry(r.page).or_insert(words);
    }
    if out.is_empty()
        && let Some(c) = doc.cables().get(&k)
    {
        for m in c.cores.iter().take(MAX_CABLE_MEMBERS) {
            for p in member_pages(doc, m) {
                out.entry(p).or_insert_with(|| crate::references::cables::page_number(doc, p));
            }
        }
    }
    let mut v: Vec<(PageId, String)> = out.into_iter().collect();
    v.sort_by_key(|(p, _)| doc.page_order().iter().position(|x| x == p).unwrap_or(usize::MAX));
    v
}

/// Where cable `k` is drawn, in book order: each slash with the cores it shows (`2/D1: 1, 2`), and each page it is on
/// with none.
pub fn drawn_at(doc: &Document, k: CableId) -> Vec<(PageId, String)> {
    let slashes = slash::slashes(doc, k);
    let mut out = Vec::new();
    for (page, words) in drawn_pages(doc, k) {
        let here = slashes.iter().filter(|s| s.page == page);
        let shown: Vec<_> =
            here.map(|s| (page, if s.cores.is_empty() { s.at.clone() } else { format!("{}: {}", s.at, s.cores.join(", ")) })).collect();
        if shown.is_empty() { out.push((page, words)) } else { out.extend(shown) }
    }
    out
}

/// One end of a drawn cable as drawn: the functions and locations (tags) of the devices at that
/// end of its cores, as [`ends`] places them. Wire-only items (`wires::kind_of`) do not count.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DrawnEnd {
    pub locations: BTreeSet<String>,
    pub functions: BTreeSet<String>,
    /// A device there has no location (or no function): that aspect is not compared.
    pub no_location: bool,
    pub no_function: bool,
}

impl DrawnEnd {
    /// `=FAN +JB1`, as the end is drawn.
    pub fn words(&self) -> String {
        let f: Vec<&str> = self.functions.iter().map(String::as_str).collect();
        let l: Vec<&str> = self.locations.iter().map(String::as_str).collect();
        [f.join(", "), l.join(", ")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")
    }
}

/// Cable `k`'s two ends as drawn, From then To (see [`DrawnEnd`] and [`ends`]). Bounded by the cable's member bound.
pub(crate) fn drawn_ends(doc: &Document, k: CableId) -> [DrawnEnd; 2] {
    let mut out = [DrawnEnd::default(), DrawnEnd::default()];
    for (c, side) in ends(doc, k).side {
        let slot = &mut out[side.slot()];
        match crate::locations::resolve(doc, c).value {
            Some(l) => {
                slot.locations.insert(l);
            }
            None => slot.no_location = true,
        }
        match crate::locations::resolve_function(doc, c).value {
            Some(x) => {
                slot.functions.insert(x);
            }
            None => slot.no_function = true,
        }
    }
    out
}

/// A drawn end away from that same end's plan.
#[derive(Debug, Clone, PartialEq)]
pub struct OffPlan {
    pub side: Side,
    pub drawn: DrawnEnd,
}

/// The ends of drawn cable `k` drawn away from that same end's plan: a planned location or
/// function that the devices at that end do not have. The two ends differing from each other is
/// normal and never raises; an end with no plan, or with no device drawn there, raises nothing.
pub fn off_plan(doc: &Document, k: CableId) -> Vec<OffPlan> {
    if doc.cables().get(&k).is_none_or(|c| c.cores.iter().all(|m| m.position == ecad_model::CorePosition::Unplaced)) {
        return Vec::new();
    }
    let ends = drawn_ends(doc, k);
    let mut out = Vec::new();
    for (side, end) in Side::BOTH.into_iter().zip(ends) {
        let differs = |aspect: Aspect, have: &BTreeSet<String>| {
            let Some(tag) = planned(doc, k, side, aspect) else { return false };
            !have.is_empty() && !have.iter().any(|d| d.eq_ignore_ascii_case(&tag))
        };
        if differs(Aspect::Location, &end.locations) || differs(Aspect::Function, &end.functions) {
            out.push(OffPlan { side, drawn: end });
        }
    }
    out
}

/// The value rows of cable `k`: `cable-bad-value`, `cable-drain-unshielded` and `gland-unsuited` always; `cable-end-off-plan` and
/// `no-gland` once drawn.
pub(crate) fn value_checks(places: &mut ecad_model::naming::numbering::Places<'_>, k: CableId, drawn: bool) -> Vec<Check> {
    let doc = places.doc();
    let mut out = Vec::new();
    if !doc.cables().contains_key(&k) {
        return out;
    }
    let name = crate::cables::cable_title(doc, k);
    let (page, at) = ecad_model::naming::numbering::rep_anchor_in(places, Subject::Cable(k)).unzip();
    for (field, v) in bad_values(doc, k) {
        let what = match field {
            CableField::Length => Sentence::new("{name}'s length {value} is not a number of metres; it is ignored."),
            _ => Sentence::new("{name}'s {field} {value} is not a value ECAD reads; it is ignored.").with("field", field.phrase()),
        }
        .with("name", Fill::own(name.clone()))
        .with("value", format!("\"{v}\""));
        out.push(Check { kind: Kind::CableBadValue, page, at, object: Object::Cable(k), said: what, fix: Some(Fix::ShowCableField(k, field)) });
    }
    let drains: Vec<String> = doc.cables().get(&k).map_or_else(Vec::new, |c| {
        c.cores
            .iter()
            .enumerate()
            .filter(|(_, m)| m.is_drain())
            .map(|(i, m)| m.label_str().map_or_else(|| (i + 1).to_string(), str::to_string))
            .collect()
    });
    // A cable with values of its own that do not say its shield is not judged on it.
    let unsaid = || crate::styles::custom::shield_unsaid(doc, k);
    if !drains.is_empty() && shield(doc, k).is_none_or(|(s, _)| s == Shield::None) && !unsaid() {
        out.push(Check {
            kind: Kind::CableDrainUnshielded,
            page,
            at,
            object: Object::Cable(k),
            said: Sentence::new("{name}'s core {cores} is its drain, but the cable has no shield.")
                .with("name", Fill::own(name.clone()))
                .with("cores", drains.join(", ")),
            fix: Some(Fix::ShowCableField(k, CableField::Shield)),
        });
    }
    // A gland picked by hand that does not suit the cable as it is now: glands are ordered from the list, so a cable not
    // drawn yet has its rows too.
    for side in Side::BOTH {
        for said in glands::unsuited(doc, k, side) {
            let fix = Some(Fix::ShowCableField(k, CableField::Gland(side)));
            out.push(Check { kind: Kind::GlandUnsuited, page, at, object: Object::Cable(k), said, fix });
        }
    }
    if !drawn {
        return out;
    }
    let placed = ends(doc, k);
    let split = || {
        let places: BTreeSet<String> = Side::BOTH.into_iter().flat_map(|side| placed.places(doc, side)).collect();
        Side::BOTH.into_iter().any(|side| placed.places(doc, side).len() > 1).then(|| {
            Sentence::new("{name}'s cores do not all run between the same two places: {places}.").with("name", Fill::own(name.clone())).with(
                "places",
                Fill::names(designations::about(doc, Aspect::Location, &places), places.iter().cloned().collect::<Vec<_>>().join(", ")),
            )
        })
    };
    let kind = Kind::CableEndPlaces;
    if let Some(core) = apart::odd(doc, k) {
        out.push(Check { kind, page: core.page, at: core.at, object: Object::Cable(k), said: core.said, fix: None });
    } else if let Some(said) = split() {
        out.push(Check { kind, page, at, object: Object::Cable(k), said, fix: None });
    }
    for o in off_plan(doc, k) {
        let side = o.side;
        let entries = |fs: &BTreeSet<String>, ls: &BTreeSet<String>| {
            let mut out = designations::about(doc, Aspect::Function, fs);
            out.extend(designations::about(doc, Aspect::Location, ls));
            out
        };
        let planned_of = |a| planned(doc, k, side, a).into_iter().collect::<BTreeSet<String>>();
        let plan = plan_words(doc, k, side).unwrap_or_default();
        out.push(Check {
            kind: Kind::CableEndOffPlan,
            page,
            at,
            object: Object::Cable(k),
            said: Sentence::new("{name}'s {end} is planned {plan} but drawn at {drawn}.")
                .with("name", Fill::own(name.clone()))
                .with("end", Fill::Word(side.words()))
                .with("plan", Fill::names(entries(&planned_of(Aspect::Function), &planned_of(Aspect::Location)), plan))
                .with("drawn", Fill::names(entries(&o.drawn.functions, &o.drawn.locations), o.drawn.words())),
            fix: Some(Fix::UseDrawing(k, side)),
        });
    }
    // A drawn end with no gland, where the cable's diameter is known and there are glands to choose from; an end marked as having none is right.
    for side in Side::BOTH {
        if let Some(glands::AtEnd::NotChosen(why @ glands::NotChosen::NoneSuits(..))) = glands::at(doc, k, side)
            && let Some(why) = why.said()
        {
            out.push(Check {
                kind: Kind::NoGland,
                page,
                at,
                object: Object::Cable(k),
                said: Sentence::new("{name} has no gland at the {end}: {why}.")
                    .with("name", Fill::own(name.clone()))
                    .with("end", Fill::Word(side.words()))
                    .with("why", why),
                fix: Some(Fix::ShowCableField(k, CableField::Gland(side))),
            });
        }
    }
    out
}

/// What cable `k` is, in a few words, beside its slash and where one is picked: its cable type's name when that
/// carries a core notation (`H07RN-F 4G1.5`), else its core offer with the cross-section (`4G1.5`), else the type's
/// name; `None` for a cable that has none of them. Cores with sizes of their own are said by size (`4G2.5+2x1.5`).
pub fn kind_words(doc: &Document, k: CableId) -> Option<String> {
    let cab = doc.cables().get(&k)?;
    let ty = type_of(doc, k);
    let name = ty.as_ref().map(|id| ecad_model::registry::styles::name(doc, &cable::CATALOGUE, id));
    let kind = kind_of(doc, ty, cable::offer_value(doc, cab));
    // A type's name stays; cores and a size alone give way to the cores by size.
    cable::with_sizes(doc, cab, kind.clone().filter(|_| kind == name)).or(kind)
}

/// What a cable of type `ty` with the cores `offer` is, as [`kind_words`] says it.
pub(crate) fn kind_of(doc: &Document, ty: Option<StyleRef>, offer: Option<(CoreOffer, crate::cables::cores::OfferSource)>) -> Option<String> {
    let cat = &crate::styles::cable::CATALOGUE;
    let name = ty.as_ref().filter(|id| !ecad_model::registry::styles::is_custom(doc, cat, id));
    let name = name.map(|id| ecad_model::registry::styles::name(doc, cat, id));
    if name.as_deref().is_some_and(|n| crate::cables::cores::type_offer(n).is_some()) {
        return name;
    }
    let Some((cores, from)) = offer else { return name };
    let size = ty.filter(|_| from == crate::cables::cores::OfferSource::Type && cores.size().is_none() && !matches!(cores, CoreOffer::BySize(_)));
    let size = size.and_then(|id| cable::type_text(doc, &id, "size")).unwrap_or_default();
    Some(format!("{cores}{size}"))
}

/// A cable after the word "Cable" in messages: its tag, else `(no tag)`.
pub fn cable_title(doc: &Document, cable: CableId) -> String {
    doc.cables().get(&cable).and_then(|c| c.tag_shown()).unwrap_or_else(|| "(no tag)".into())
}

/// The colour of core `core`, the `i`th of cable `k`: its own, else the one its label or its cable type says.
pub(crate) fn colour_of_core(doc: &Document, k: CableId, i: usize, core: &ecad_model::Core) -> Option<String> {
    match &core.colours {
        Some(c) => Some(c.to_string()),
        None => crate::cables::words::core_colour(core.label_str().unwrap_or_default(), i, &crate::styles::cable::core_colours(doc, k)),
    }
}

/// The text a core of a cable drawn as text reads along it: the cable's tag as drawn, the core's mark (its colour and
/// label run together when both are known and differ, `BN1`; else whichever is known) and its size, joined by ` / `
/// (`-W01 / BN1 / 1.5`), a missing part left out with its slash. `None` when `w` is no core of `k`.
pub fn core_line(doc: &Document, k: CableId, w: ecad_model::WireId) -> Option<String> {
    let cab = doc.cables().get(&k)?;
    let (i, core) = cab.cores.iter().enumerate().find(|(_, m)| m.wire() == Some(w))?;
    let mut parts: Vec<String> = Vec::new();
    parts.extend(cab.tag_shown());
    let label = core.label_str().unwrap_or_default().trim().to_string();
    // The same colour written another way (`GNYE` for `GN/YE`) says nothing more.
    let same = |c: &str| label.eq_ignore_ascii_case(c) || words::read_code(&label).is_some_and(|l| Some(l) == words::read_code(c));
    let mark = match colour_of_core(doc, k, i, core) {
        Some(c) if !label.is_empty() && !same(&c) => format!("{c}{label}"),
        Some(c) => c,
        None => label,
    };
    if !mark.is_empty() {
        parts.push(mark);
    }
    if crate::defaults::wires::core_size_shown(doc) {
        parts.extend(crate::styles::cable::core_size(doc, cab, core).map(|s| s.to_string()));
    }
    Some(parts.join(" / "))
}

/// A member's core label, shortened for a hover; `None` when it has none.
pub(crate) fn member_core(m: &ecad_model::Core) -> Option<String> {
    let core = m.label_str()?;
    (!core.trim().is_empty()).then(|| crate::cables::words::shorten(core, crate::cables::words::MAX_CORE_CHARS))
}

/// The op drawing cable `k` as `form`: its own form set, or left to the project's when that is `form` already; none
/// when it is drawn so now.
pub fn form_ops(doc: &ecad_model::Document, k: ecad_model::CableId, form: ecad_model::CableForm) -> Vec<ecad_model::Op> {
    let Some(before) = doc.cables().get(&k) else { return Vec::new() };
    if crate::defaults::wires::cable_form(doc, k) == form {
        return Vec::new();
    }
    let project = ecad_model::registry::resolve(doc, &crate::defaults::wires::CABLE_FORM, ecad_model::registry::Scope::project())
        .choice::<ecad_model::CableForm>()
        .unwrap_or_default();
    let mut after = before.clone();
    after.form = (project != form).then_some(form);
    vec![ecad_model::Op::ModifyCable { id: k, before: before.clone(), after }]
}

/// A core's place by name: its wire's name, else its line with no wire yet: `line from -K1:A1`, or the page it is on.
pub fn position_name(doc: &Document, p: CorePosition) -> String {
    match p {
        CorePosition::Wire(w) => wire_name(doc, w),
        CorePosition::Route { landed: Some(t), .. } => format!("line from {}", crate::wires::words::point_words(doc, t)),
        CorePosition::Route { route, .. } => match doc.routes().get(&route) {
            Some(r) => format!("line on {}", crate::references::cables::page_number_words(doc, r.page)),
            None => "a line".into(),
        },
        CorePosition::Unplaced => "an unplaced core".into(),
    }
}

/// A cable's name: its tag, else `cable (no tag)`.
pub(crate) fn cable_name(doc: &Document, k: CableId) -> String {
    match doc.cables().get(&k).and_then(|x| x.tag_shown()) {
        Some(t) => t,
        None => "cable (no tag)".into(),
    }
}
