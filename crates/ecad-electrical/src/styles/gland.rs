//! Gland types: the `gland` catalogue.
//!
//! A gland type holds what a cable end needs to know of a gland: its size, the outer diameters it takes, whether it is
//! for a shielded or an armoured cable, and the part it is bought as. The **standard sizes** are built in, as a size and
//! nothing else (`library/iso/defaults.toml`): the diameters are a manufacturer's, so a project or a standard gives a size its
//! part and diameters, or adds types of its own.
//!
//! Which gland type an end has is [`crate::cables::glands`].

use ecad_model::geometry::units::Mm;
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::parts::OnBom;
use ecad_model::objects::styles::{GlandType, StyleBody};
use ecad_model::registry::data::Slot;
use ecad_model::registry::styles::{Builtin, Catalogue, Field};
use ecad_model::registry::{Entry, Kind, Value};
use ecad_model::{Document, StyleRef};

use crate::CmdError;

/// The index key of the gland types picked on cable ends.
pub(crate) const PICKED: &str = ecad_model::document::doc::cable::GLAND_KEY;

pub const SIZE: &str = "size";
pub const DIAMETER_FROM: &str = "diameter_from";
pub const DIAMETER_TO: &str = "diameter_to";
pub const FOR_SHIELDED: &str = "for_shielded";
pub const FOR_ARMOURED: &str = "for_armoured";
/// Its two ticks are one choice, where the BOM lists it ([`OnBom`]): listed or left out, and listed with the Consumables.
pub const ON_BOM: &str = "on_bom";
pub const CONSUMABLE: &str = "consumable";

fn is_size(s: &str) -> bool {
    ecad_model::naming::text::check(s, ecad_model::objects::styles::gland::MAX_SIZE).is_ok()
}

fn is_diameter(s: &str) -> bool {
    super::cable::outer_diameter(s).is_some()
}

const fn field(key: &'static str, label: &'static str, kind: Kind) -> Field {
    Field { key, label, kind, slot: Slot::new(&crate::defaults::data::DATA), over: None }
}

const DIAMETER: Kind = Kind::Parsed { max_chars: 16, parse: is_diameter };
const TEXT64: Kind = Kind::Parsed { max_chars: 64, parse: |_| true };

static FIELDS: [Field; 14] = [
    field(SIZE, "Gland size", Kind::Parsed { max_chars: ecad_model::objects::styles::gland::MAX_SIZE, parse: is_size }),
    field(DIAMETER_FROM, "Cable diameter from (mm)", DIAMETER),
    field(DIAMETER_TO, "Cable diameter to (mm)", DIAMETER),
    field(FOR_SHIELDED, "For shielded cable", Kind::Flag),
    field(FOR_ARMOURED, "For armoured cable", Kind::Flag),
    field("manufacturer", FieldId::TypeMaker.label(), TEXT64),
    field("manufacturer_part_no", FieldId::TypeNumber.label(), TEXT64),
    field("supplier", FieldId::TypeSupplier.label(), TEXT64),
    field("supplier_part_no", FieldId::TypeOrderCode.label(), TEXT64),
    field("description", FieldId::TypeDescription.label(), TEXT64),
    super::datasheet_field(),
    super::link_field(),
    super::on_bom_field(),
    field(CONSUMABLE, ecad_model::objects::parts::CONSUMABLE, Kind::Flag),
];

const fn standard(id: &'static str, name: &'static str) -> Builtin {
    Builtin { id, name, slot: Slot::new(&crate::defaults::data::DATA) }
}

/// The standard sizes, metric then PG.
static BUILTINS: [Builtin; 18] = [
    standard("m12", "M12"),
    standard("m16", "M16"),
    standard("m20", "M20"),
    standard("m25", "M25"),
    standard("m32", "M32"),
    standard("m40", "M40"),
    standard("m50", "M50"),
    standard("m63", "M63"),
    standard("pg7", "PG7"),
    standard("pg9", "PG9"),
    standard("pg11", "PG11"),
    standard("pg13_5", "PG13.5"),
    standard("pg16", "PG16"),
    standard("pg21", "PG21"),
    standard("pg29", "PG29"),
    standard("pg36", "PG36"),
    standard("pg42", "PG42"),
    standard("pg48", "PG48"),
];

fn choices() -> Vec<&'static Entry> {
    Vec::new()
}

/// The gland type catalogue.
pub static CATALOGUE: Catalogue = Catalogue {
    catalogue: ecad_model::StyleCatalogue::Gland,
    plural: "Gland types",
    one: "Gland type",
    fields: &FIELDS,
    builtins: &BUILTINS,
    choices,
    project_field: None,
    body,
    typed: None,
    adjust: None,
    set: set_body,
    implicit: ecad_model::registry::styles::no_implicit,
    reach: ecad_model::registry::styles::no_reach,
};

/// The value field `key` of a gland style record holds.
fn body<'a>(_: &'a Document, b: &'a StyleBody, key: &str) -> Option<Value<'a>> {
    match b {
        StyleBody::Gland(t) => get(t, key),
        _ => None,
    }
}

/// Where the BOM lists it, when that was chosen.
fn on_bom(t: &GlandType) -> Option<OnBom> {
    t.part.as_ref().and_then(|p| p.on_bom)
}

/// Where the BOM lists it once tick `key` is set to `on` (`None`: cleared): each tick leaves the other's choice as it is.
fn ticked(now: Option<OnBom>, key: &str, on: Option<bool>) -> Option<OnBom> {
    match (key, on) {
        (ON_BOM, Some(false)) => Some(OnBom::LeftOut),
        (ON_BOM, Some(true)) => now.filter(|n| *n == OnBom::Consumables).or(Some(OnBom::Listed)),
        (ON_BOM, None) => now.filter(|n| *n == OnBom::Consumables),
        (_, Some(true)) => Some(OnBom::Consumables),
        (_, Some(false)) => now.filter(|n| *n == OnBom::LeftOut).or(Some(OnBom::Listed)),
        (_, None) => now.filter(|n| *n == OnBom::LeftOut),
    }
}

/// The value of field `key` that `t` sets, if it sets one.
fn get<'a>(t: &'a GlandType, key: &str) -> Option<Value<'a>> {
    match key {
        SIZE => t.size.as_ref().map(|v| Value::Text(v.as_str())),
        DIAMETER_FROM => t.diameter_from.map(|v| Value::Number(v.0)),
        DIAMETER_TO => t.diameter_to.map(|v| Value::Number(v.0)),
        FOR_SHIELDED => t.for_shielded.map(Value::Flag),
        FOR_ARMOURED => t.for_armoured.map(Value::Flag),
        ON_BOM => on_bom(t).map(|on| Value::Flag(on != OnBom::LeftOut)),
        CONSUMABLE => on_bom(t).filter(|on| *on != OnBom::LeftOut).map(|on| Value::Flag(on == OnBom::Consumables)),
        _ => t.part.as_ref().and_then(|p| super::part_text(p, key)).map(Value::Text),
    }
}

/// Set (`Some`) or clear (`None`) field `key` of `t` from its text.
///
/// # Errors
/// An unknown field, or text the field does not take, in words.
fn set(t: &mut GlandType, key: &str, value: Option<&str>) -> Result<(), CmdError> {
    let diameter = |v: Option<&str>| {
        v.map(|v| super::cable::outer_diameter(v).map(Mm).ok_or_else(|| CmdError::refused(format!("{key} takes 1 to 200 mm, not {v:?}."))))
            .transpose()
    };
    let flag = |v: Option<&str>| {
        v.map(|v| ecad_model::naming::words::flag(v).ok_or_else(|| CmdError::refused(format!("{key} is yes or no, not {v:?}.")))).transpose()
    };
    match key {
        SIZE => {
            t.size = value.map(ecad_model::naming::text::Text::new).transpose().map_err(|e| CmdError::refused(format!("{key}: {e}")))?;
        }
        DIAMETER_FROM => t.diameter_from = diameter(value)?,
        DIAMETER_TO => t.diameter_to = diameter(value)?,
        FOR_SHIELDED => t.for_shielded = flag(value)?,
        FOR_ARMOURED => t.for_armoured = flag(value)?,
        ON_BOM | CONSUMABLE => {
            let to = ticked(on_bom(t), key, flag(value)?);
            let mut line = t.part.take().unwrap_or_default();
            line.on_bom = to;
            t.part = (!line.is_blank()).then_some(line);
        }
        _ if super::PART_KEYS.contains(&key) => super::set_part_text(&mut t.part, key, value)?,
        _ => return Err(CmdError::refused(format!("Gland types have no field {key:?}."))),
    }
    Ok(())
}

/// [`set`] on a record body of this catalogue.
fn set_body(b: &mut StyleBody, key: &str, value: Option<&str>) -> Result<(), ecad_model::registry::styles::Refused> {
    match b {
        StyleBody::Gland(x) => set(x, key, value).map_err(|e| ecad_model::registry::styles::Refused(e.to_string())),
        other => Err(super::wrong_body(other, CATALOGUE.one)),
    }
}

/// The text of gland type `id`'s field `key`, when set.
pub(crate) fn text(doc: &Document, id: &StyleRef, key: &str) -> Option<String> {
    let r = ecad_model::registry::styles::field_of(doc, &CATALOGUE, id, key, None)?;
    Some(r.text().trim().to_string()).filter(|t| !t.is_empty())
}

/// Why a gland type's diameters are refused as they would be after an edit: the first above the second.
pub(crate) fn wrong_range(from: Option<f64>, to: Option<f64>) -> Option<String> {
    let (from, to) = (from?, to?);
    (from > to).then(|| format!("Cable diameter from ({from} mm) is more than to ({to} mm)."))
}
