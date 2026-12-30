//! Wire types: the `wire` catalogue, and what a wire of the drawing takes from its potential and its wire type.
//!
//! A wire type is the wire on the reel: its insulation, manufacturer, temperatures, drawn line and allowance, and the sizes it
//! is made in ([`size_lines`]), each with its colours, part numbers, figures and ferrule. It names no potential.
//!
//! Its records are typed ([`WireType`]); the built-in type and the defaults are our own data,
//! `defaults/wire_types.toml`, read as the same type. [`FIELDS`] is the editor's description of
//! the fields (labels, input rules), not their storage.
//!
//! # Which one wins
//! - A wire's type, colour and size, each on its own: set by hand on the wire, else its net's potential's, else blank
//!   ([`WireFrom`]).
//! - A net with no potential of its own, such as past a breaker, a fuse or a contact, takes those of the one potential that
//!   feeds it ([`crate::circuits::supply::feeding`]); of none where two do.
//! - A cable core takes no type, colour or size from a potential: its core is its colour.
//! - The look of the line, each part on its own: the potential's, else the wire type's, else the project's.
//!
//! # Figures
//! [`super::figures`] is where calculations and checks read them. They are those of the wire's size in its type ([`size_line`]); a size the type has no line for has none. The part number is
//! the one of the wire's colour in that size.
//!
//! This module draws nothing; `wires`, `draw` and `reports` read [`WireDraws`].

use ecad_model::objects::fields::FieldId;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, OnceLock, PoisonError};

use ecad_model::geometry::units::{Celsius, Metres, Mm};
use ecad_model::objects::styles::cable::CableVoltage;
use ecad_model::objects::styles::wire::{AmpsAre, ConductorRating, Insulation, LineColour, LineLook, WireType};
use ecad_model::objects::styles::wire::{LineType, RouteLabelForm, RouteLabels};
use ecad_model::objects::styles::wire_sizes::{SizeLine, WireSizes};
use ecad_model::objects::wire::{Colours, WireSize};
use ecad_model::{Document, NetKey, PotentialId, StyleRef, WireId, Word};
use serde::Deserialize;

use crate::CmdError;
use ecad_model::registry::data::Slot;
use ecad_model::registry::styles::{Builtin, Catalogue, Field};
use ecad_model::registry::{Kind, Resolved, Value};

/// The word for no type.
pub const NONE: &str = "none";

/// The thicknesses a wire's line may have, in millimetres.
pub(crate) const LINE_WEIGHTS: std::ops::RangeInclusive<f64> = 0.13..=2.11;

fn any_text(_: &str) -> bool {
    true
}

/// `wire` (the insulation colour), `ink`, or one colour in any of its forms.
pub(crate) fn is_line_colour(s: &str) -> bool {
    LineColour::parse(s).is_some()
}

fn is_voltage(s: &str) -> bool {
    CableVoltage::parse(s).is_some()
}

const TEXT64: Kind = Kind::Parsed { max_chars: 64, parse: any_text };

/// The sizes a wire is usually sold in, in mm²: those of IEC 60228 from 0.5 to 50. Any other is typed.
pub const ISO_SERIES: [&str; 12] = ["0.5", "0.75", "1", "1.5", "2.5", "4", "6", "10", "16", "25", "35", "50"];

/// The same in American gauges.
pub const AWG_SERIES: [&str; 16] = [
    "22 AWG", "20 AWG", "18 AWG", "16 AWG", "14 AWG", "12 AWG", "10 AWG", "8 AWG", "6 AWG", "4 AWG", "3 AWG", "2 AWG", "1 AWG", "1/0 AWG", "2/0 AWG",
    "3/0 AWG",
];

/// The fields of a wire type, for the editor and the `style` command.
pub static FIELDS: [Field; 20] = [
    Field {
        key: "insulation",
        label: "Insulation",
        kind: Kind::Choice(<Insulation as Word>::WORDS),
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: "line_colour",
        label: "Line colour",
        kind: Kind::Parsed { max_chars: 16, parse: is_line_colour },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: "line_type",
        label: "Line type",
        kind: Kind::Choice(<LineType as Word>::WORDS),
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: "line_weight",
        label: "Line weight",
        kind: Kind::Length { min: *LINE_WEIGHTS.start(), max: *LINE_WEIGHTS.end() },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: "label_rule",
        label: "Label rule",
        kind: Kind::Choice(<RouteLabels as Word>::WORDS),
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: "label_form",
        label: "Label form",
        kind: Kind::Choice(<RouteLabelForm as Word>::WORDS),
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field { key: "manufacturer", label: FieldId::PartMaker.label(), kind: TEXT64, slot: Slot::new(&crate::defaults::data::DATA), over: None },
    Field { key: "supplier", label: FieldId::PartSupplier.label(), kind: TEXT64, slot: Slot::new(&crate::defaults::data::DATA), over: None },
    Field { key: "description", label: "Description", kind: TEXT64, slot: Slot::new(&crate::defaults::data::DATA), over: None },
    Field {
        key: "allowance",
        label: "Allowance (m per wire)",
        kind: Kind::Number { min: 0.0, max: 100.0 },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    super::datasheet_field(),
    super::link_field(),
    super::pack_field(),
    super::on_bom_field(),
    // What its wires stand, whatever their size.
    crate::circuits::fields::RATED_AT,
    crate::circuits::fields::MAX_TEMPERATURE,
    crate::circuits::fields::MATERIAL,
    crate::circuits::fields::CONDUCTOR_CLASS,
    Field {
        key: "rated_voltage",
        label: "Rated voltage",
        kind: Kind::Parsed { max_chars: 24, parse: is_voltage },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: "amps_are",
        label: "Amps are for",
        kind: Kind::Choice(<AmpsAre as Word>::WORDS),
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
];

/// The built-in type: a panel wire with no figures; its values are in `defaults/wire_types.toml`.
static BUILTINS: [Builtin; 1] =
    [Builtin { id: ecad_model::connectivity::wiring::PANEL_WIRE, name: "Panel wire", slot: Slot::new(&crate::defaults::data::DATA) }];

fn choices() -> Vec<&'static ecad_model::registry::Entry> {
    vec![&crate::defaults::styles::WIRE_TYPE]
}

/// The wire type catalogue.
pub static CATALOGUE: Catalogue = Catalogue {
    catalogue: ecad_model::StyleCatalogue::Wire,
    plural: "Wire types",
    one: "Wire type",
    fields: &FIELDS,
    builtins: &BUILTINS,
    choices,
    project_field: None,
    body,
    typed: Some(ecad_model::registry::styles::Typed { field: typed_field, values: typed_values }),
    adjust: None,
    set: set_body,
    implicit,
    reach,
};

/// The value field `key` of a wire type record holds.
fn body<'a>(_: &'a ecad_model::Document, b: &'a ecad_model::objects::styles::StyleBody, key: &str) -> Option<Value<'a>> {
    get(b.wire()?, key)
}

/// A wire type field's built-in: the defaults' typed record. A field the defaults leave unset has no
/// value (an empty text), never a guessed word.
fn typed_field(f: &ecad_model::registry::styles::Field) -> Value<'static> {
    get(defaults(), f.key).unwrap_or(Value::Text(""))
}

/// A built-in wire type's field values, from its typed record.
fn typed_values(b: &ecad_model::registry::styles::Builtin) -> Vec<(&'static str, Value<'static>)> {
    let Some(w) = builtin_type(b.id) else { return Vec::new() };
    CATALOGUE.fields.iter().filter_map(|f| get(w, f.key).map(|v| (f.key, v))).collect()
}

/// The built-in data's text.
pub(crate) const DATA: &str = include_str!("../../defaults/wire_types.toml");

/// The built-in data, read as typed records.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub defaults: WireType,
    #[serde(default)]
    pub types: BTreeMap<String, WireType>,
}

/// Read the built-in data.
///
/// # Errors
/// [`set`] on a record body of this catalogue.
fn set_body(b: &mut ecad_model::objects::styles::StyleBody, key: &str, value: Option<&str>) -> Result<(), ecad_model::registry::styles::Refused> {
    match b {
        ecad_model::objects::styles::StyleBody::Wire(x) => set(x, key, value).map_err(|e| ecad_model::registry::styles::Refused(e.to_string())),
        other => Err(crate::styles::wrong_body(other, CATALOGUE.one)),
    }
}

/// Wires whose resolved wire type is `id` and that have none of their own.
fn implicit(doc: &Document, _: &ecad_model::registry::Entry, id: &StyleRef) -> usize {
    of_type(doc, id).filter(|w| doc.wires().get(w).is_some_and(|x| x.wire_type.is_none())).count()
}

/// The wires whose wire type is `id`, their own or their potential's.
fn of_type<'a>(doc: &'a Document, id: &'a StyleRef) -> impl Iterator<Item = WireId> + 'a {
    let draws = WireDraws::new(doc);
    doc.wires().keys().copied().filter(move |w| draws.wire_type(doc, *w).0.as_ref() == Some(id))
}

/// A wire type reaches the wires that are of it, their own type or their potential's: the pages they are on.
fn reach(doc: &Document, _: &ecad_model::Op, id: &StyleRef) -> ecad_model::registry::styles::Reach {
    ecad_model::registry::styles::Reach::Only(of_type(doc, id).flat_map(|w| crate::wires::routes::wire_pages(doc, w)).collect())
}

#[cfg(test)]
const DATA_FILE: &str = "wire_types.toml";

/// The data's first problem (`wire_types.toml`'s field, value or syntax).
pub(crate) fn read_data(text: &str) -> Result<Data, toml::de::Error> {
    toml::from_str(text)
}

fn data() -> &'static Data {
    static DATA_READ: OnceLock<Data> = OnceLock::new();
    // A damaged built-in file gives no built-in values (each field's safe value); the test
    // `wire_types_data_reads` keeps it from shipping.
    DATA_READ.get_or_init(|| read_data(DATA).unwrap_or_default())
}

/// The catalogue's defaults: what a field takes when nothing else sets it.
pub fn defaults() -> &'static WireType {
    &data().defaults
}

/// Built-in type `id`'s values.
pub(crate) fn builtin_type(id: &str) -> Option<&'static WireType> {
    data().types.get(id)
}

/// The value of field `key` that `w` sets, if it sets one.
pub fn get<'a>(w: &'a WireType, key: &str) -> Option<Value<'a>> {
    let r = &w.rating;
    let text = |t: Option<&'a str>| t.map(Value::Text);
    match key {
        "insulation" => w.insulation.map(|v| Value::Choice(v.word())),
        "line_colour" => w.look.line_colour.map(|v| Value::Text(v.word())),
        "line_type" => w.look.line_type.map(|v| Value::Choice(v.word())),
        "line_weight" => w.look.line_weight.map(|v| Value::Length(v.0)),
        "label_rule" => w.look.label_rule.map(|v| Value::Choice(v.word())),
        "label_form" => w.look.label_form.map(|v| Value::Choice(v.word())),
        "manufacturer" => text(w.manufacturer.as_ref().map(|t| t.as_str())),
        "supplier" => text(w.supplier.as_ref().map(|t| t.as_str())),
        "description" => text(w.description.as_ref().map(|t| t.as_str())),
        "datasheet" => text(w.datasheet.as_ref().map(|t| t.as_str())),
        "link" => text(w.link.as_ref().map(|t| t.as_str())),
        "allowance" => w.allowance.map(|v| Value::Number(v.0)),
        "pack_size" => (!w.pack_size.is_empty()).then_some(Value::Packs(&w.pack_size)),
        "on_bom" => w.on_bom.map(Value::Flag),
        "rated_at" => r.rated_at.map(|v| Value::Number(v.0)),
        "max_temperature" => r.max_temperature.map(|v| Value::Number(v.0)),
        "material" => r.material.map(|v| Value::Choice(v.word())),
        "conductor_class" => r.conductor_class.map(|v| Value::Choice(v.word())),
        "rated_voltage" => w.rated_voltage.map(Value::CableVoltage),
        "amps_are" => w.amps_are.map(|v| Value::Choice(v.word())),
        _ => None,
    }
}

fn refused(why: String) -> CmdError {
    CmdError::refused(why)
}

fn number(key: &str, t: &str) -> Result<f64, CmdError> {
    t.trim().parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| refused(format!("{key} takes a number, not {t:?}")))
}

fn word<W: Word>(key: &str, t: &str) -> Result<W, CmdError> {
    W::parse(t).ok_or_else(|| refused(format!("{key} takes {}, not {t:?}", W::WORDS.join(", "))))
}

fn text<const N: usize>(t: &str) -> Result<ecad_model::naming::text::Text<N>, CmdError> {
    ecad_model::naming::text::Text::new(t).map_err(|e| refused(e.to_string()))
}

fn no_field(key: &str) -> CmdError {
    refused(format!("Wire types have no field {key:?}."))
}

/// Set (`Some`) or clear (`None`) field `key` of `w` from its text, as the `style` command
/// checked it.
///
/// # Errors
/// An unknown field, or text the field does not take, in words.
pub fn set(w: &mut WireType, key: &str, value: Option<&str>) -> Result<(), CmdError> {
    match key {
        "pack_size" => {
            w.pack_size = super::packs_of(value)?;
            return Ok(());
        }
        "on_bom" => {
            w.on_bom = super::include_of(value)?;
            return Ok(());
        }
        "datasheet" => {
            w.datasheet = crate::reports::commands::parts::web_address(ecad_model::objects::parts::DATASHEET, value)?;
            return Ok(());
        }
        "link" => {
            w.link = crate::reports::commands::parts::web_address(ecad_model::objects::parts::LINK, value)?;
            return Ok(());
        }
        _ => {}
    }
    let Some(t) = value else {
        let r: &mut ConductorRating = &mut w.rating;
        match key {
            "insulation" => w.insulation = None,
            "line_colour" => w.look.line_colour = None,
            "line_type" => w.look.line_type = None,
            "line_weight" => w.look.line_weight = None,
            "label_rule" => w.look.label_rule = None,
            "label_form" => w.look.label_form = None,
            "manufacturer" => w.manufacturer = None,
            "supplier" => w.supplier = None,
            "description" => w.description = None,
            "allowance" => w.allowance = None,
            "rated_at" => r.rated_at = None,
            "max_temperature" => r.max_temperature = None,
            "material" => r.material = None,
            "conductor_class" => r.conductor_class = None,
            "rated_voltage" => w.rated_voltage = None,
            "amps_are" => w.amps_are = None,
            _ => return Err(no_field(key)),
        }
        return Ok(());
    };
    match key {
        "insulation" => w.insulation = Some(word(key, t)?),
        "line_colour" => w.look.line_colour = Some(LineColour::parse(t).ok_or_else(|| refused(format!("{t:?} is not a line colour")))?),
        "line_type" => w.look.line_type = Some(word(key, t)?),
        "line_weight" => w.look.line_weight = Some(Mm(number(key, t)?)),
        "label_rule" => w.look.label_rule = Some(word(key, t)?),
        "label_form" => w.look.label_form = Some(word(key, t)?),
        "manufacturer" => w.manufacturer = Some(text(t)?),
        "supplier" => w.supplier = Some(text(t)?),
        "description" => w.description = Some(text(t)?),
        "allowance" => w.allowance = Some(Metres(number(key, t)?)),
        "rated_at" => w.rating.rated_at = Some(Celsius(number(key, t)?)),
        "max_temperature" => w.rating.max_temperature = Some(Celsius(number(key, t)?)),
        "material" => w.rating.material = Some(word(key, t)?),
        "conductor_class" => w.rating.conductor_class = Some(word(key, t)?),
        "rated_voltage" => {
            w.rated_voltage = Some(CableVoltage::parse(t).ok_or_else(|| refused(format!("{t:?} is not a rated voltage, such as 450/750 V")))?);
        }
        "amps_are" => w.amps_are = Some(word(key, t)?),
        _ => return Err(no_field(key)),
    }
    Ok(())
}

/// Where a wire's type, colour or size comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireFrom {
    /// Set by hand on the wire.
    Hand,
    /// Its net's potential's (`from 24V`).
    Potential(PotentialId),
    /// That of the one potential that feeds its net, which has none of its own (`from L1, which feeds it`).
    FedBy(PotentialId),
}

/// A conductor's resolved look.
#[derive(Debug, Clone, PartialEq)]
pub struct WireDraw {
    pub wire_type: Option<StyleRef>,
    /// Where its type comes from; `None` with no type.
    pub from: Option<WireFrom>,
    /// Its colours and its size, each with where it comes from.
    pub colour: Option<(Colours, WireFrom)>,
    pub cross_section: Option<(WireSize, WireFrom)>,
    /// What its route is drawn in: the insulation colour, ink, or one colour.
    pub line_colour: LineColour,
    /// `continuous`, `dashed`, `dashdot`.
    pub line_type: &'static str,
    /// Millimetres.
    pub line_weight: f64,
    /// `net`, `each` or `none` (the project's rule resolved).
    pub label_rule: String,
    /// How its label is drawn: its potential's form, else its type's, else the project's.
    pub label_form: ecad_model::connectivity::wiring::LabelForm,
}

impl WireDraw {
    /// The colours a route is drawn in: the insulation colours for `wire`, none for `ink`, else the
    /// line colour.
    pub fn route_code(&self) -> Option<Colours> {
        match self.line_colour {
            LineColour::Wire => self.colour.as_ref().map(|c| c.0.clone()),
            LineColour::Ink => None,
            LineColour::Colour(c) => Colours::new(vec![c]),
        }
    }

    /// Its colours in their stored words (`GN/YE`).
    pub fn colour_text(&self) -> Option<String> {
        self.colour.as_ref().map(|(c, _)| c.to_string())
    }

    /// Its size as stored (`2.5`, `18 AWG`).
    pub fn size_text(&self) -> Option<String> {
        self.cross_section.map(|(s, _)| s.to_string())
    }

    /// The part number of its size and colour in its wire type; `None` when the type gives none.
    pub(crate) fn part_no(&self, doc: &Document) -> Option<String> {
        self.of_colour(&self.line(doc)?)?.manufacturer_part_no.as_ref().map(ToString::to_string)
    }

    /// What `line`, the line of its size, says of its colour.
    pub(crate) fn of_colour<'a>(&self, line: &'a SizeLine) -> Option<&'a ecad_model::objects::styles::wire_sizes::SizeColour> {
        line.colour(&self.colour.as_ref()?.0)
    }

    /// The line of its size in its wire type; `None` when it has no type or no size, or the type has no such line.
    pub(crate) fn line(&self, doc: &Document) -> Option<SizeLine> {
        size_line(doc, self.wire_type.as_ref()?, self.cross_section?.0)
    }
}

/// A text field (manufacturer, description): `None` when empty.
pub fn filled(r: &Resolved<'_>) -> Option<String> {
    let t = r.text();
    (!t.trim().is_empty()).then_some(t)
}

/// The sizes wire type `id` is made in, in list order: a size's line is the project's, else its standard's, else the
/// built-in type's.
pub fn size_lines(doc: &Document, id: &StyleRef) -> Vec<SizeLine> {
    let mut all = WireSizes::default();
    for lines in layers(doc, id).into_iter().rev() {
        for l in lines.lines() {
            // Each layer's lines are well formed and few.
            let _ = all.put(l.clone());
        }
    }
    all.into()
}

/// The line of `size` in wire type `id`; `None` when the type has none.
pub fn size_line(doc: &Document, id: &StyleRef, size: WireSize) -> Option<SizeLine> {
    layers(doc, id).into_iter().find_map(|l| l.line(size)).cloned()
}

/// Whether wire type `id` gives amps for any size.
pub(crate) fn gives_amps(doc: &Document, id: &StyleRef) -> bool {
    layers(doc, id).iter().any(|l| l.lines().iter().any(|l| l.amps.is_some()))
}

/// Whether wire type `id` has a part number to buy, in any size and colour.
pub(crate) fn has_part(doc: &Document, id: &StyleRef) -> bool {
    layers(doc, id).iter().flat_map(|l| l.lines()).any(|l| l.colours.iter().any(|c| c.manufacturer_part_no.is_some() || c.supplier_part_no.is_some()))
}

/// The sizes each layer gives wire type `id`, the one that counts first: the project's, the standard's, the built-in's.
fn layers<'a>(doc: &'a Document, id: &StyleRef) -> Vec<&'a WireSizes> {
    let record = |layer| {
        let r = ecad_model::registry::styles::record(doc, layer, ecad_model::StyleCatalogue::Wire, id)?;
        r.body.wire().map(|w| &w.sizes)
    };
    let builtin = match id {
        StyleRef::Builtin(word) => builtin_type(word).map(|w| &w.sizes),
        StyleRef::Own(_) => None,
    };
    [record(ecad_model::StyleLayer::Project), record(ecad_model::StyleLayer::Standard), builtin].into_iter().flatten().collect()
}

/// The cross-section of `size` in mm²: a gauge's own, which is no mm² size.
pub(crate) fn area(size: WireSize) -> Option<f64> {
    crate::devices::ratings::parse::cross_section(&size.to_string())
}

/// What the wires of a project take from their potentials, for many of them (a page, a report): what feeds a net is worked out
/// once, when first asked for.
#[derive(Debug, Default)]
pub struct WireDraws {
    /// What the project's wire labels show.
    pub label_shows: crate::defaults::wires::LabelShows,
    /// The potential each net asked for takes its wire from.
    nets: Mutex<BTreeMap<NetKey, Option<WireFrom>>>,
}

/// Where the wires of net `n` take what is not set by hand: its own potential, else the one potential that feeds it, and the
/// nets read to tell that (none for a net with a potential of its own).
pub(crate) fn taken_from(doc: &Document, n: NetKey) -> (Option<WireFrom>, BTreeSet<NetKey>) {
    let Some(net) = doc.connectivity().net(n) else { return (None, BTreeSet::new()) };
    if let Some(id) = ecad_model::connectivity::wiring::net_potential(doc, net).id {
        return (Some(WireFrom::Potential(id)), BTreeSet::new());
    }
    let (potentials, mut passed) = crate::circuits::supply::feeding(&crate::circuits::paths::Paths::new(doc), n);
    passed.remove(&n);
    let mut all = potentials.into_iter();
    let one = all.next().filter(|_| all.next().is_none());
    (one.map(WireFrom::FedBy), passed)
}

impl WireFrom {
    /// The potential it names; none for a value set by hand.
    pub fn potential(self) -> Option<PotentialId> {
        match self {
            WireFrom::Hand => None,
            WireFrom::Potential(id) | WireFrom::FedBy(id) => Some(id),
        }
    }

    /// `value` as shown, with where it comes from when that is not the wire itself: `2.5 (from L1, which feeds it)`.
    pub(crate) fn said(self, doc: &Document, value: String) -> crate::checks::Sentence {
        use crate::checks::Sentence;
        let said = match self {
            WireFrom::Hand => return Sentence::new("{value}").with("value", value),
            WireFrom::Potential(_) => Sentence::new("{value} (from {potential})"),
            WireFrom::FedBy(_) => Sentence::new("{value} (from {potential}, which feeds it)"),
        };
        said.with("value", value).with("potential", self.row(doc).map(|p| p.name.to_string()).unwrap_or_default())
    }

    /// The row of the potential it names; none for a value set by hand.
    fn row(self, doc: &Document) -> Option<&ecad_model::connectivity::wiring::PotentialDef> {
        doc.settings().wiring.by_id(self.potential()?)
    }
}

impl WireDraws {
    /// For the wires of `doc`, so a loop over many (a page, a report, the checks) builds this once and asks it per wire.
    pub fn new(doc: &Document) -> Self {
        WireDraws::of(doc, BTreeMap::new())
    }

    /// As [`WireDraws::new`], where `nets` is known to take from.
    pub(crate) fn of(doc: &Document, nets: BTreeMap<NetKey, Option<WireFrom>>) -> Self {
        WireDraws { label_shows: crate::defaults::wires::label_shows(doc), nets: Mutex::new(nets) }
    }

    /// Where wire `c` takes from what is not set by hand on it.
    pub fn given(&self, doc: &Document, c: WireId) -> Option<WireFrom> {
        self.of_net(doc, doc.connectivity().net_of_conductor(c)?)
    }

    /// Where the wires of net `n` take what is not set by hand ([`taken_from`]).
    fn of_net(&self, doc: &Document, n: NetKey) -> Option<WireFrom> {
        let kept = || self.nets.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = kept().get(&n) {
            return *known;
        }
        let found = taken_from(doc, n).0;
        kept().insert(n, found);
        found
    }

    /// The potential wire `c` takes its type, colour and size from when it has none of its own.
    pub(crate) fn potential_of(&self, doc: &Document, c: WireId) -> Option<PotentialId> {
        self.given(doc, c)?.potential()
    }

    /// The wire type of conductor `c` and where it came from.
    pub fn wire_type(&self, doc: &Document, c: WireId) -> (Option<StyleRef>, Option<WireFrom>) {
        let own = doc.wires().get(&c).and_then(|x| x.wire_type.clone());
        if let Some(id) = own.filter(|id| ecad_model::registry::styles::exists(doc, &CATALOGUE, id)) {
            return (Some(id), Some(WireFrom::Hand));
        }
        if !doc.cables_of(c).is_empty() {
            return (None, None);
        }
        self.wire_type_on(doc, doc.connectivity().net_of_conductor(c))
    }

    /// The wire type a wire of `net` with none of its own has, and where it came from.
    pub(crate) fn wire_type_on(&self, doc: &Document, net: Option<NetKey>) -> (Option<StyleRef>, Option<WireFrom>) {
        let from = net.and_then(|n| self.of_net(doc, n));
        let id = from.and_then(|f| f.row(doc)).and_then(|p| p.wire_type.clone());
        match id.filter(|id| ecad_model::registry::styles::exists(doc, &CATALOGUE, id)) {
            Some(id) => (Some(id), from),
            None => (None, None),
        }
    }

    /// The look of conductor `c`.
    pub fn draw(&self, doc: &Document, c: WireId) -> WireDraw {
        let (wire_type, from) = self.wire_type(doc, c);
        let wire = doc.wires().get(&c);
        let core = !doc.cables_of(c).is_empty();
        let given = self.given(doc, c);
        let row = given.and_then(|g| g.row(doc));
        // A core takes the look of its potential's lines, and nothing else of it.
        let wired = row.zip(given).filter(|_| !core);
        let own_colours = wire.and_then(|w| w.colours.clone()).map(|c| (c, WireFrom::Hand));
        let of_core = || crate::styles::cable::own_core_size(doc, c);
        let own_size = wire.and_then(|w| w.size).or_else(of_core).map(|s| (s, WireFrom::Hand));
        let colour = own_colours.or_else(|| wired.and_then(|(p, g)| Some((p.colours.clone()?, g))));
        let cross_section = own_size.or_else(|| wired.and_then(|(p, g)| Some((p.smallest_size?, g))));
        let none = LineLook::default();
        let line = LineShown::of(doc, wire_type.as_ref(), row.map_or(&none, |p| &p.look));
        let LineShown { line_colour: (line_colour, _), line_type: (line_type, _), line_weight: (line_weight, _), .. } = line;
        let (label_rule, label_form) = (line.label_rule.0, line.label_form.0);
        WireDraw { wire_type, from, colour, cross_section, line_colour, line_type, line_weight, label_rule, label_form }
    }
}

/// Where a part of a line's look comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookFrom {
    /// The potential says it.
    Potential,
    /// The wire type, or what every wire type has until it says otherwise.
    WireType,
    /// The project's rule for wire labels.
    Project,
    /// There is no wire type: ECAD's own.
    Builtin,
}

/// How a line is drawn and labelled, each part with where it comes from: the potential's, else the wire type's, else the
/// project's.
#[derive(Debug, Clone, PartialEq)]
pub struct LineShown {
    pub line_colour: (LineColour, LookFrom),
    /// `continuous`, `dashed`, `dashdot`.
    pub line_type: (&'static str, LookFrom),
    /// Millimetres.
    pub line_weight: (f64, LookFrom),
    /// `net`, `each` or `none`.
    pub label_rule: (String, LookFrom),
    pub label_form: (ecad_model::connectivity::wiring::LabelForm, LookFrom),
}

impl LineShown {
    /// The line of a potential that says `look`, with wires of type `wire_type`.
    pub fn of(doc: &Document, wire_type: Option<&StyleRef>, look: &LineLook) -> LineShown {
        let of_type = |key: &str| wire_type.and_then(|id| ecad_model::registry::styles::field_of(doc, &CATALOGUE, id, key, None));
        // The potential's value, else the wire type's; none where neither says one.
        fn first<T>(own: Option<T>, of_type: Option<T>) -> Option<(T, LookFrom)> {
            own.map(|v| (v, LookFrom::Potential)).or_else(|| of_type.map(|v| (v, LookFrom::WireType)))
        }
        let line_colour = first(look.line_colour, of_type("line_colour").and_then(|r| LineColour::parse(&r.text())));
        let line_type = first(look.line_type.map(Word::word), of_type("line_type").map(|r| r.word()));
        let line_type = line_type.map_or(("continuous", LookFrom::Builtin), |(word, from)| match word {
            "dashed" => ("dashed", from),
            "dashdot" => ("dashdot", from),
            _ => ("continuous", from),
        });
        let line_weight = first(look.line_weight.map(|w| w.0), of_type("line_weight").map(|r| r.number()));
        // `project` (or none) takes the project's.
        let rule = first(look.label_rule.map(Word::word), of_type("label_rule").map(|r| r.word())).filter(|(w, _)| !matches!(*w, "project" | ""));
        let form = first(look.label_form.map(Word::word), of_type("label_form").map(|r| r.word()));
        LineShown {
            line_colour: line_colour.unwrap_or((LineColour::Wire, LookFrom::Builtin)),
            line_type,
            line_weight: line_weight.unwrap_or((0.25, LookFrom::Builtin)),
            label_rule: rule
                .map_or_else(|| (crate::wires::label_rule::label_rule_word(doc).to_string(), LookFrom::Project), |(w, from)| (w.to_string(), from)),
            label_form: form
                .and_then(|(w, from)| Some((Word::parse(w)?, from)))
                .unwrap_or_else(|| (crate::defaults::wires::label_form(doc), LookFrom::Project)),
        }
    }
}

/// [`WireDraws::draw`] for one conductor: for a reader of a single wire; a loop over wires builds one [`WireDraws`] and
/// asks it.
pub fn wire_draw(doc: &Document, c: WireId) -> WireDraw {
    WireDraws::new(doc).draw(doc, c)
}

/// The canvas linetype of a `line_type` word.
pub fn linetype(word: &str) -> &'static str {
    match word {
        "dashed" => ecad_model::palette::line::DASHED,
        "dashdot" => ecad_model::palette::line::DASHDOT,
        _ => "CONTINUOUS",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The built-in data reads as typed records: the one built-in type, which says nothing, and the look of any wire.
    #[test]
    fn wire_types_data_reads() {
        let data = read_data(DATA).unwrap();
        assert!(BUILTINS.iter().map(|b| b.id).eq(data.types.keys().map(String::as_str)), "{DATA_FILE} and the list differ");
        assert_eq!(data.types.values().next(), Some(&WireType::default()), "no figure is made up");
        assert!(data.defaults.look.line_weight.is_some() && data.defaults.rating.is_empty(), "nothing is assumed of a wire");
        assert!(read_data("[defaults]\ncolour = \"BU\"\n").is_err(), "an unknown field is refused");
    }

    /// Every field's text sets and reads back the same value, and clears.
    #[test]
    fn every_field_sets_reads_and_clears() {
        let samples = [
            ("insulation", "pvc"),
            ("line_colour", "BU"),
            ("line_type", "dashed"),
            ("line_weight", "0.35"),
            ("label_rule", "each"),
            ("label_form", "inline"),
            ("manufacturer", "Maker"),
            ("supplier", "Dealer"),
            ("description", "Flexible wire"),
            ("datasheet", "https://example.com/h07v-k.pdf"),
            ("link", "https://example.com/wire"),
            ("allowance", "0.2"),
            ("pack_size", "25, 100"),
            ("on_bom", "yes"),
            ("rated_at", "30"),
            ("max_temperature", "70"),
            ("material", "cu"),
            ("conductor_class", "5"),
            ("rated_voltage", "450/750 V"),
            ("amps_are", "continuous"),
        ];
        assert_eq!(samples.len(), FIELDS.len());
        let mut w = WireType::default();
        for (key, text) in samples {
            assert!(FIELDS.iter().any(|f| f.key == key), "{key}");
            set(&mut w, key, Some(text)).unwrap();
            let shown = get(&w, key).map(|value| Resolved { value, from: ecad_model::registry::Source::Project }.text());
            assert_eq!(shown.as_deref(), Some(text), "{key}");
        }
        for (key, _) in samples {
            set(&mut w, key, None).unwrap();
        }
        assert_eq!(w, WireType::default());
        assert!(set(&mut w, "size", Some("2.5")).is_err());
        assert!(set(&mut w, "insulation", Some("paper")).is_err());
    }
}
