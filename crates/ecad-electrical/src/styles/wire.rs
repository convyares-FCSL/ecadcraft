//! Wire types: the `wire` catalogue.
//!
//! A wire type gives a wire its colours and size (in the label, the reports and the BOM), its
//! insulation, its drawn line (colour, type, weight), its label rule, its BOM part and its ferrule. A type names
//! the potential it is the default for (stored in one direction only).
//!
//! Its records are typed ([`WireType`]); the built-in types and the defaults are our own data,
//! `defaults/wire_types.toml`, read as the same type. [`FIELDS`] is the editor's description of
//! the fields (labels, input rules), not their storage.
//!
//! # A wire's type
//! Its own `wire_type`, else the type whose `potential` is its net's potential, else the
//! registry's `wire.type` (project, then standard), else none (today's look of a wire with no
//! potential). Its colours and size are its own when it has them ("overridden"), else the
//! type's. A cable core takes no type colour: its core is its colour.
//!
//! # What a wire buys
//! A type's part is for wire of the type's size and colours. [`WireDraws::bought_as`] says which type's counts for a wire: every
//! list of what is bought asks it. A ferrule goes by the size alone.
//!
//! This module draws nothing; `wires`, `draw` and `reports` read [`WireDraws`].

use ecad_model::objects::fields::FieldId;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use ecad_model::geometry::units::{Amps, Celsius, Metres, Mm};
use ecad_model::objects::parts::PartLine;
use ecad_model::objects::styles::cable::CableVoltage;
use ecad_model::objects::styles::wire::{AmpsAre, ConductorRating, FERRULE, Insulation, LineColour, WireType};
use ecad_model::objects::styles::wire::{LineType, RouteLabelForm, RouteLabels};
use ecad_model::objects::styles::wire_sizes::{SizeLine, WireSizes};
use ecad_model::objects::wire::{Colours, WireSize};
use ecad_model::{Document, StyleRef, WireId, Word};
use serde::Deserialize;

use crate::CmdError;
use ecad_model::registry::data::Slot;
use ecad_model::registry::styles::{Builtin, Catalogue, Field};
use ecad_model::registry::{Kind, Resolved, Scope, Source, Value};

/// The registry's built-in type choice: no type.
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

fn is_size(s: &str) -> bool {
    WireSize::parse(s).is_some()
}

fn is_voltage(s: &str) -> bool {
    CableVoltage::parse(s).is_some()
}

fn is_colours(s: &str) -> bool {
    Colours::parse(s).is_some()
}

const TEXT24: Kind = Kind::Parsed { max_chars: 24, parse: any_text };
const TEXT64: Kind = Kind::Parsed { max_chars: 64, parse: any_text };

/// Field `i` of the ferrule ([`FERRULE`]).
const fn ferrule_field(i: usize, label: &'static str, kind: Kind) -> Field {
    Field { key: FERRULE[i].0, label, kind, slot: Slot::new(&crate::defaults::data::DATA), over: None }
}

/// The part field that field `key` of a wire type is of its ferrule.
fn of_ferrule(key: &str) -> Option<&'static str> {
    FERRULE.iter().find(|(k, _)| *k == key).map(|(_, part)| *part)
}

/// The ferrule wire type `id` names; blank when it names none.
pub(crate) fn ferrule(doc: &Document, id: &StyleRef) -> PartLine {
    super::part_line(|part| {
        let (key, _) = FERRULE.iter().find(|(_, p)| *p == part)?;
        filled(&ecad_model::registry::styles::field_of(doc, &CATALOGUE, id, key, None)?)
    })
}

/// The fields of a wire type, for the editor and the `style` command.
pub static FIELDS: [Field; 32] = [
    Field { key: "potential", label: "Potential", kind: TEXT24, slot: Slot::new(&crate::defaults::data::DATA), over: None },
    Field {
        key: "size",
        label: "Size",
        kind: Kind::Parsed { max_chars: 24, parse: is_size },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: "colours",
        label: "Colours",
        kind: Kind::Parsed { max_chars: 24, parse: is_colours },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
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
    Field {
        key: "manufacturer_part_no",
        label: FieldId::ManufacturerPartNo.label(),
        kind: TEXT64,
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field { key: "manufacturer", label: FieldId::PartMaker.label(), kind: TEXT64, slot: Slot::new(&crate::defaults::data::DATA), over: None },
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
    // The ferrule at each end of its wires.
    ferrule_field(0, "Ferrule: Manufacturer", TEXT64),
    ferrule_field(1, "Ferrule: Manufacturer Part No", TEXT64),
    ferrule_field(2, "Ferrule: Supplier", TEXT64),
    ferrule_field(3, "Ferrule: Supplier Part No", TEXT64),
    ferrule_field(4, "Ferrule: Description", TEXT64),
    ferrule_field(5, "Ferrule: Datasheet", super::WEB),
    ferrule_field(6, "Ferrule: Link", super::WEB),
    ferrule_field(7, "Ferrule: Pack size", super::PACK),
    // The datasheet rating, shared by the type's wires.
    crate::circuits::fields::RATED_CURRENT,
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

const fn wire_type(id: &'static str, name: &'static str) -> Builtin {
    Builtin { id, name, slot: Slot::new(&crate::defaults::data::DATA) }
}

/// The built-in types, in table order; their values are in
/// `defaults/wire_types.toml`.
static BUILTINS: [Builtin; 12] = [
    wire_type("l", "Power L"),
    wire_type("l1", "Power L1"),
    wire_type("l2", "Power L2"),
    wire_type("l3", "Power L3"),
    wire_type("n", "Neutral"),
    wire_type("pe", "Protective earth"),
    wire_type("ac230_l", "230 V AC L"),
    wire_type("ac230_n", "230 V AC N"),
    wire_type("dc24", "24 V DC"),
    wire_type("dc0", "0 V DC"),
    wire_type("signal", "Signal"),
    wire_type("analogue", "Analogue"),
];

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
fn body<'a>(doc: &'a ecad_model::Document, b: &'a ecad_model::objects::styles::StyleBody, key: &str) -> Option<Value<'a>> {
    match b {
        // Its potential by the row's name in this project.
        ecad_model::objects::styles::StyleBody::Wire(t) if key == "potential" => {
            t.potential.and_then(|id| doc.settings().wiring.by_id(id)).map(|p| Value::Text(p.name.as_str()))
        }
        ecad_model::objects::styles::StyleBody::Wire(t) => get(t, key),
        _ => None,
    }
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

/// Conductors whose resolved wire type is `id` and that have none of their own.
fn implicit(doc: &Document, _: &ecad_model::registry::Entry, id: &StyleRef) -> usize {
    let draws = WireDraws::new(doc);
    doc.wires()
        .iter()
        .filter(|(_, x)| !x.wire_type.as_ref().is_some_and(|t| ecad_model::registry::styles::exists(doc, &CATALOGUE, t)))
        .filter(|(c, _)| draws.wire_type(doc, **c).0.as_ref() == Some(id))
        .count()
}

/// A wire type that is (or becomes, or was) a potential's default reaches every net of that
/// potential, on any page (there is no potential index): every page.
fn reach(doc: &Document, op: &ecad_model::Op, id: &StyleRef) -> ecad_model::registry::styles::Reach {
    use ecad_model::registry::styles::Reach;
    let ecad_model::Op::SetStyle { before, after, .. } = op else { return Reach::Every };
    let names_potential = |r: &Option<ecad_model::StyleRecord>| r.as_ref().and_then(|r| r.body.wire()).is_some_and(|w| w.potential.is_some());
    let default = WireDraws::new(doc).by_potential_ids().any(|x| x == id);
    if default || names_potential(before) || names_potential(after) { Reach::Every } else { Reach::Also(std::collections::BTreeSet::new()) }
}

/// The default potentials table, read once: a built-in wire type names its potential by its row.
fn default_rows() -> &'static [ecad_model::connectivity::wiring::PotentialDef] {
    static ROWS: OnceLock<Vec<ecad_model::connectivity::wiring::PotentialDef>> = OnceLock::new();
    ROWS.get_or_init(ecad_model::connectivity::wiring::default_potentials)
}

#[cfg(test)]
const DATA_FILE: &str = "wire_types.toml";

/// The data's first problem (`wire_types.toml`'s field, value or syntax).
pub(crate) fn read_data(text: &str) -> Result<Data, toml::de::Error> {
    // The file names each type's potential (`24V`); a wire type stores the id the default table gives that name.
    let mut v: toml::Value = toml::from_str(text)?;
    let ids = |t: &mut toml::Value| {
        if let Some(p) = t.get_mut("potential")
            && let Some(name) = p.as_str()
        {
            *p = toml::Value::String(ecad_model::connectivity::wiring::default_potential_id(name).hex());
        }
    };
    if let Some(d) = v.get_mut("defaults") {
        ids(d);
    }
    if let Some(toml::Value::Table(types)) = v.get_mut("types") {
        for (_, t) in types.iter_mut() {
            ids(t);
        }
    }
    v.try_into()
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
        // A built-in's potential by the default table's name (a project's record reads through [`body`]).
        "potential" => text(w.potential.and_then(|id| default_rows().iter().find(|p| p.id == id)).map(|p| p.name.as_str())),
        "size" => w.size.map(Value::Size),
        "colours" => w.colours.as_ref().map(Value::Colours),
        "insulation" => w.insulation.map(|v| Value::Choice(v.word())),
        "line_colour" => w.look.line_colour.map(|v| Value::Text(v.word())),
        "line_type" => w.look.line_type.map(|v| Value::Choice(v.word())),
        "line_weight" => w.look.line_weight.map(|v| Value::Length(v.0)),
        "label_rule" => w.look.label_rule.map(|v| Value::Choice(v.word())),
        "label_form" => w.look.label_form.map(|v| Value::Choice(v.word())),
        "manufacturer_part_no" => text(w.manufacturer_part_no.as_ref().map(|t| t.as_str())),
        "manufacturer" => text(w.manufacturer.as_ref().map(|t| t.as_str())),
        "description" => text(w.description.as_ref().map(|t| t.as_str())),
        "datasheet" => text(w.datasheet.as_ref().map(|t| t.as_str())),
        "link" => text(w.link.as_ref().map(|t| t.as_str())),
        "allowance" => w.allowance.map(|v| Value::Number(v.0)),
        "pack_size" => (!w.pack_size.is_empty()).then_some(Value::Packs(&w.pack_size)),
        "on_bom" => w.on_bom.map(Value::Flag),
        "rated_current" => r.rated_current.map(|v| Value::Number(v.0)),
        "rated_at" => r.rated_at.map(|v| Value::Number(v.0)),
        "max_temperature" => r.max_temperature.map(|v| Value::Number(v.0)),
        "material" => r.material.map(|v| Value::Choice(v.word())),
        "conductor_class" => r.conductor_class.map(|v| Value::Choice(v.word())),
        "rated_voltage" => w.rated_voltage.map(Value::CableVoltage),
        "amps_are" => w.amps_are.map(|v| Value::Choice(v.word())),
        _ => match (w.ferrule.as_ref()?, of_ferrule(key)?) {
            (f, "pack_size") => (!f.pack_size.is_empty()).then_some(Value::Packs(&f.pack_size)),
            (f, part) => text(super::part_text(f, part)),
        },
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
    if let Some(part) = of_ferrule(key) {
        if part != "pack_size" {
            return super::set_part_text(&mut w.ferrule, part, value);
        }
        let line = PartLine { pack_size: super::packs_of(value)?, ..w.ferrule.take().unwrap_or_default() };
        w.ferrule = (!line.is_blank()).then_some(line);
        return Ok(());
    }
    let Some(t) = value else {
        let r: &mut ConductorRating = &mut w.rating;
        match key {
            "potential" => w.potential = None,
            "size" => w.size = None,
            "colours" => w.colours = None,
            "insulation" => w.insulation = None,
            "line_colour" => w.look.line_colour = None,
            "line_type" => w.look.line_type = None,
            "line_weight" => w.look.line_weight = None,
            "label_rule" => w.look.label_rule = None,
            "label_form" => w.look.label_form = None,
            "manufacturer_part_no" => w.manufacturer_part_no = None,
            "manufacturer" => w.manufacturer = None,
            "description" => w.description = None,
            "allowance" => w.allowance = None,
            "rated_current" => r.rated_current = None,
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
        // An id: the style command turns a typed name into its row's id first.
        "potential" => {
            w.potential = Some(
                ecad_model::naming::id::hex_id(t.trim()).map(ecad_model::PotentialId).ok_or_else(|| refused(format!("{t:?} is not a potential")))?,
            )
        }
        "size" => w.size = Some(WireSize::parse(t).ok_or_else(|| refused(format!("{t:?} is not a wire size")))?),
        "colours" => w.colours = Some(Colours::parse(t).ok_or_else(|| refused(format!("{t:?} is not a list of wire colours")))?),
        "insulation" => w.insulation = Some(word(key, t)?),
        "line_colour" => w.look.line_colour = Some(LineColour::parse(t).ok_or_else(|| refused(format!("{t:?} is not a line colour")))?),
        "line_type" => w.look.line_type = Some(word(key, t)?),
        "line_weight" => w.look.line_weight = Some(Mm(number(key, t)?)),
        "label_rule" => w.look.label_rule = Some(word(key, t)?),
        "label_form" => w.look.label_form = Some(word(key, t)?),
        "manufacturer_part_no" => w.manufacturer_part_no = Some(text(t)?),
        "manufacturer" => w.manufacturer = Some(text(t)?),
        "description" => w.description = Some(text(t)?),
        "allowance" => w.allowance = Some(Metres(number(key, t)?)),
        "rated_current" => {
            let a = crate::devices::ratings::parse::current(t).ok_or_else(|| refused(format!("{t:?} is not a current")))?;
            w.rating.rated_current = Some(Amps(a));
        }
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

/// Where a conductor's wire type came from (the inspector's badge).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireTypeFrom {
    /// The conductor's own `wire.type`.
    Own,
    /// The net's potential (`From potential 24V`).
    Potential(String),
    /// The registry's choice at project or standard level.
    Project,
    Standard,
    /// No wire type.
    None,
}

/// A conductor's resolved look.
#[derive(Debug, Clone, PartialEq)]
pub struct WireDraw {
    pub wire_type: Option<StyleRef>,
    pub from: WireTypeFrom,
    /// Its colours and cross-section, with where they come from (`Object` = the conductor's own).
    pub colour: Option<(Colours, Source)>,
    pub cross_section: Option<(String, Source)>,
    /// The potential whose minimum size it is, when its type's is smaller.
    pub raised_by: Option<ecad_model::PotentialId>,
    /// What its route is drawn in: the insulation colour, ink, or one colour.
    pub line_colour: LineColour,
    /// `continuous`, `dashed`, `dashdot`.
    pub line_type: &'static str,
    /// Millimetres.
    pub line_weight: f64,
    /// `net`, `each` or `none` (the project's rule resolved).
    pub label_rule: String,
    /// How its label is drawn: its type's form, else the project's.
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

    /// Its colours in their stored words (`GN/YE`), with where they come from.
    pub fn colour_text(&self) -> Option<(String, Source)> {
        self.colour.as_ref().map(|(c, s)| (c.to_string(), *s))
    }
}

/// A field's text value, `None` for the `none` sentinel.
fn text_of(r: &Resolved<'_>) -> Option<String> {
    let t = r.text();
    (!t.trim().is_empty() && !t.eq_ignore_ascii_case(NONE)).then_some(t)
}

/// A text field with no sentinel (potential, part number, manufacturer, description): `None` when empty.
pub fn filled(r: &Resolved<'_>) -> Option<String> {
    let t = r.text();
    (!t.trim().is_empty()).then_some(t)
}

/// The wire types of a project read once, for many conductors (a page, a report).
#[derive(Debug, Default)]
pub struct WireDraws {
    /// Potential (a row of the table) → the wire type that is its default, the first by ID.
    by_potential: BTreeMap<ecad_model::PotentialId, StyleRef>,
    /// Potentials named by two or more wire types, with all of them (Checks).
    pub twice: BTreeMap<String, Vec<StyleRef>>,
    /// What the project's wire labels show.
    pub label_shows: crate::defaults::wires::LabelShows,
    /// The minimum size of each potential's wires.
    minimums: crate::wires::minimum::Minimums,
    /// The wire type of the project and its standard that each wire is bought by, `None` where several name different parts.
    /// Read when first asked for.
    by_wire: std::sync::OnceLock<BTreeMap<WireOf, Option<StyleRef>>>,
}

/// What tells one wire to buy from another: its size, colours and insulation, each as stored, blank when not set.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct WireOf {
    size: String,
    colours: String,
    insulation: String,
}

impl WireOf {
    /// What wire type `id`'s own wire is.
    fn wire_type(doc: &Document, id: &StyleRef) -> WireOf {
        let field = |key: &str| ecad_model::registry::styles::field_of(doc, &CATALOGUE, id, key, None).and_then(|r| text_of(&r)).unwrap_or_default();
        let colours = Colours::parse(&field("colours")).map(|c| c.to_string()).unwrap_or_default();
        WireOf { size: size_as_stored(&field("size")), colours, insulation: field("insulation") }
    }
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

/// The size of wire type `id`, as the type has it.
pub(crate) fn size_of_type(doc: &Document, id: &StyleRef) -> Option<String> {
    ecad_model::registry::styles::field_of(doc, &CATALOGUE, id, "size", None).and_then(|r| text_of(&r))
}

/// The part wire type `id` names, by manufacturer and part number, whatever their case; blank when it names none.
fn part_named(doc: &Document, id: &StyleRef) -> [String; 2] {
    ["manufacturer", "manufacturer_part_no"].map(|key| {
        let text = ecad_model::registry::styles::field_of(doc, &CATALOGUE, id, key, None).and_then(|r| filled(&r));
        text.map(|t| t.trim().to_lowercase()).unwrap_or_default()
    })
}

/// `size` as every size is written: `2.5`, `18 AWG`; blank when it is none.
pub(crate) fn size_as_stored(size: &str) -> String {
    WireSize::parse(size).map(|s| s.to_string()).unwrap_or_default()
}

impl WireDraws {
    /// Read the wire types of `doc`: one pass over them, so a loop over many wires (a page, a
    /// report, the checks) builds this once and asks it per wire.
    pub fn new(doc: &Document) -> Self {
        let mut all: BTreeMap<String, Vec<StyleRef>> = BTreeMap::new();
        for id in ecad_model::registry::styles::ids(doc, &CATALOGUE) {
            let p = ecad_model::registry::styles::field(doc, &CATALOGUE, &id, &FIELDS[0], None);
            if let Some(name) = filled(&p) {
                all.entry(name.trim().to_lowercase()).or_default().push(id);
            }
        }
        let mut by_potential = BTreeMap::new();
        let mut twice = BTreeMap::new();
        for (p, mut ids) in all {
            ids.sort();
            if let (Some(first), Some(row)) = (ids.first(), doc.settings().wiring.potential(&p)) {
                by_potential.insert(row.id, first.clone());
            }
            if ids.len() > 1 {
                twice.insert(p, ids);
            }
        }
        WireDraws {
            by_potential,
            twice,
            label_shows: crate::defaults::wires::label_shows(doc),
            minimums: crate::wires::minimum::Minimums::new(doc),
            by_wire: Default::default(),
        }
    }

    /// Every wire type that is a potential's default.
    pub fn by_potential_ids(&self) -> impl Iterator<Item = &StyleRef> {
        self.by_potential.values()
    }

    /// The wire type that is the default for potential `id`, if any.
    pub fn for_potential(&self, id: ecad_model::PotentialId) -> Option<&StyleRef> {
        self.by_potential.get(&id)
    }

    /// The wire type of conductor `c` and where it came from.
    pub fn wire_type(&self, doc: &Document, c: WireId) -> (Option<StyleRef>, WireTypeFrom) {
        let own = doc.wires().get(&c).and_then(|x| x.wire_type.clone());
        if let Some(id) = own.filter(|id| ecad_model::registry::styles::exists(doc, &crate::styles::wire::CATALOGUE, id)) {
            return (Some(id), WireTypeFrom::Own);
        }
        let conn = doc.connectivity();
        self.wire_type_on(doc, conn.net_of_conductor(c).and_then(|id| conn.net(id)))
    }

    /// The wire type a wire of `net` with none of its own has, and where it came from.
    pub(crate) fn wire_type_on(&self, doc: &Document, net: Option<&ecad_model::connectivity::NetData>) -> (Option<StyleRef>, WireTypeFrom) {
        let e = &crate::defaults::styles::WIRE_TYPE;
        if let Some(net) = net {
            let pot = ecad_model::connectivity::wiring::net_potential(doc, net);
            if let (Some(p), Some(pid)) = (pot.name, pot.id)
                && let Some(id) = self.for_potential(pid)
            {
                return (Some(id.clone()), WireTypeFrom::Potential(p));
            }
        }
        let r = ecad_model::registry::resolve(doc, e, Scope::project());
        let from = match r.from {
            Source::Project => WireTypeFrom::Project,
            Source::Standard => WireTypeFrom::Standard,
            _ => WireTypeFrom::None,
        };
        match StyleRef::parse(&r.text()).filter(|id| ecad_model::registry::styles::exists(doc, &crate::styles::wire::CATALOGUE, id)) {
            Some(id) => (Some(id), from),
            None => (None, WireTypeFrom::None),
        }
    }

    /// The size of conductor `c`'s wire type, as the type has it.
    pub(crate) fn type_size(&self, doc: &Document, c: WireId) -> Option<String> {
        size_of_type(doc, &self.wire_type(doc, c).0?)
    }

    /// The wire type that a wire drawn as `draw` is bought by. It is the wire's own type while the wire has that type's size
    /// and colours. Any other wire is bought by the type of the project or its standard with the wire's size and colours and
    /// its own type's insulation. With none, or with several that name different parts, it is bought by no type.
    pub fn bought_as(&self, doc: &Document, draw: &WireDraw) -> Option<StyleRef> {
        let own = draw.wire_type.as_ref()?;
        let of_type = WireOf::wire_type(doc, own);
        let wire = WireOf {
            size: draw.cross_section.as_ref().map(|(t, _)| size_as_stored(t)).unwrap_or_default(),
            colours: draw.colour.as_ref().map(|(c, _)| c.to_string()).unwrap_or_default(),
            insulation: of_type.insulation.clone(),
        };
        if wire == of_type {
            return Some(own.clone());
        }
        let by_wire = self.by_wire.get_or_init(|| {
            let mut all: BTreeMap<WireOf, Option<StyleRef>> = BTreeMap::new();
            let rows = ecad_model::registry::styles::rows(doc, &CATALOGUE);
            for row in rows.into_iter().filter(|r| r.overridden || r.layer != ecad_model::registry::styles::Layer::Builtin) {
                all.entry(WireOf::wire_type(doc, &row.id))
                    .and_modify(|one| {
                        if one.as_ref().is_some_and(|id| part_named(doc, id) != part_named(doc, &row.id)) {
                            *one = None;
                        }
                    })
                    .or_insert(Some(row.id));
            }
            all
        });
        by_wire.get(&wire).cloned().flatten()
    }

    /// The look of conductor `c`.
    pub fn draw(&self, doc: &Document, c: WireId) -> WireDraw {
        let (wire_type, from) = self.wire_type(doc, c);
        let wire = doc.wires().get(&c);
        let core = !doc.cables_of(c).is_empty();
        let f =
            |key: &str| wire_type.as_ref().and_then(|id| ecad_model::registry::styles::field_of(doc, &crate::styles::wire::CATALOGUE, id, key, None));
        let from_cat = |key: &str| f(key).and_then(|r| text_of(&r).map(|t| (t, r.from)));
        let own_colours = wire.and_then(|w| w.colours.clone()).map(|c| (c, Source::Object));
        let own_size = wire.and_then(|w| w.size).map(|s| (s.to_string(), Source::Object));
        let type_colours = || f("colours").and_then(|r| text_of(&r).and_then(|t| Colours::parse(&t)).map(|c| (c, r.from)));
        let colour = own_colours.or_else(|| if core { None } else { type_colours() });
        let mut cross_section = own_size.or_else(|| if core { None } else { from_cat("size") });
        // A type's size is no smaller than the minimum of the wire's potential.
        let mut raised_by = None;
        if self.minimums.any()
            && crate::wires::minimum::applies(doc, c)
            && crate::wires::minimum::typed(doc, c).is_none()
            && let Some((size, _)) = &mut cross_section
            && let Some(mm2) = WireSize::parse(size).and_then(WireSize::mm2)
            && let Some(least) = doc.connectivity().net_of_conductor(c).and_then(|n| self.minimums.of_net(doc, n))
            && mm2 < least.size.0
        {
            *size = WireSize::Mm2(least.size).to_string();
            raised_by = Some(least.potential);
        }
        let line_colour = f("line_colour").and_then(|r| LineColour::parse(&r.text())).unwrap_or(LineColour::Wire);
        let line_type = match f("line_type").map(|r| r.word()) {
            Some("dashed") => "dashed",
            Some("dashdot") => "dashdot",
            _ => "continuous",
        };
        let line_weight = f("line_weight").map_or(0.25, |r| r.number());
        let rule = f("label_rule").map_or("project", |r| r.word());
        let label_rule = match rule {
            "project" | "" => crate::wires::label_rule::label_rule_word(doc).to_string(),
            other => other.to_string(),
        };
        // The type's form, else (`project`) the project's.
        // The type's form; `project` (or none) takes the project's.
        let label_form = f("label_form").and_then(|r| ecad_model::Word::parse(r.word())).unwrap_or_else(|| crate::defaults::wires::label_form(doc));
        WireDraw { wire_type, from, colour, cross_section, raised_by, line_colour, line_type, line_weight, label_rule, label_form }
    }
}

/// [`WireDraws::draw`] for one conductor (reads the wire types once): for a reader of a single
/// wire; a loop over wires builds one [`WireDraws`] and asks it.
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

    /// The built-in data reads as typed records, every built-in type has its values
    /// and every type in the data is listed, and the 230 V L/N types are there.
    #[test]
    fn wire_types_data_reads() {
        let data = read_data(DATA).unwrap();
        for b in &BUILTINS {
            assert!(data.types.contains_key(b.id), "{} has no values in {DATA_FILE}", b.id);
        }
        for id in data.types.keys() {
            assert!(BUILTINS.iter().any(|b| b.id == id), "{id} in {DATA_FILE} is not listed");
        }
        for (id, potential) in [("ac230_l", None), ("ac230_n", None), ("pe", Some("PE"))] {
            let t = &data.types[id];
            assert_eq!(t.potential, potential.map(ecad_model::connectivity::wiring::default_potential_id), "{id}");
            assert!(t.size.is_some() && t.colours.is_some(), "{id}");
        }
        assert!(data.defaults.look.line_weight.is_some() && data.defaults.rating.max_temperature.is_some());
        assert!(read_data("[defaults]\ncolour = \"BU\"\n").is_err(), "an unknown field is refused");
    }

    /// Every field's text sets and reads back the same value, and clears.
    #[test]
    fn every_field_sets_reads_and_clears() {
        let samples = [
            ("potential", "L1"),
            ("size", "2.5"),
            ("colours", "GN/YE"),
            ("insulation", "pvc"),
            ("line_colour", "BU"),
            ("line_type", "dashed"),
            ("line_weight", "0.35"),
            ("label_rule", "each"),
            ("label_form", "inline"),
            ("manufacturer_part_no", "H07V-K 2.5"),
            ("manufacturer", "Maker"),
            ("description", "Flexible wire"),
            ("datasheet", "https://example.com/h07v-k.pdf"),
            ("link", "https://example.com/wire"),
            ("allowance", "0.2"),
            ("pack_size", "25, 100"),
            ("on_bom", "yes"),
            ("ferrule_manufacturer", "Crimp Works"),
            ("ferrule_manufacturer_part_no", "FE-2.5"),
            ("ferrule_supplier", "Shop"),
            ("ferrule_supplier_part_no", "S-25"),
            ("ferrule_description", "Ferrule, blue"),
            ("ferrule_datasheet", "https://example.com/fe-2.5.pdf"),
            ("ferrule_link", "https://example.com/ferrule"),
            ("ferrule_pack_size", "100, 500"),
            ("rated_current", "24"),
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
            // A potential is set by its row's id (the style command turns a name into it) and reads as the row's name.
            let given = if key == "potential" { ecad_model::connectivity::wiring::default_potential_id(text).hex() } else { text.to_string() };
            set(&mut w, key, Some(&given)).unwrap();
            let shown = get(&w, key).map(|value| Resolved { value, from: Source::Project }.text());
            assert_eq!(shown.as_deref(), Some(text), "{key}");
        }
        for (key, _) in samples {
            set(&mut w, key, None).unwrap();
        }
        assert_eq!(w, WireType::default());
        assert!(set(&mut w, "colour", Some("BU")).is_err());
        assert!(set(&mut w, "insulation", Some("paper")).is_err());
    }
}
