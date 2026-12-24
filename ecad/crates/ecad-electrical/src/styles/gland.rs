//! Gland types: the `gland` catalogue.
//!
//! A gland type holds what a cable end needs to know of a gland: its size, the outer diameters it takes, whether it is
//! for a shielded or an armoured cable, and the part it is bought as. The **standard sizes** are built in, with the
//! diameters every manufacturer compared takes (`defaults/glands.toml`); they have no part. A project or a standard adds
//! its own, or gives a standard size a part.
//!
//! Which gland type an end has is [`crate::cables::glands`].

use ecad_model::geometry::units::Mm;
use ecad_model::objects::fields::FieldId;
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

static FIELDS: [Field; 10] = [
    field(SIZE, "Gland size", Kind::Parsed { max_chars: ecad_model::objects::styles::gland::MAX_SIZE, parse: is_size }),
    field(DIAMETER_FROM, "Cable diameter from (mm)", DIAMETER),
    field(DIAMETER_TO, "Cable diameter to (mm)", DIAMETER),
    field(FOR_SHIELDED, "For shielded cable", Kind::Flag),
    field(FOR_ARMOURED, "For armoured cable", Kind::Flag),
    field("maker", FieldId::TypeMaker.label(), TEXT64),
    field("part_number", FieldId::TypeNumber.label(), TEXT64),
    field("supplier", FieldId::TypeSupplier.label(), TEXT64),
    field("article_number", FieldId::TypeOrderCode.label(), TEXT64),
    field("description", FieldId::TypeDescription.label(), TEXT64),
];

const fn standard(id: &'static str, name: &'static str) -> Builtin {
    Builtin { id, name, slot: Slot::new(&crate::defaults::data::DATA) }
}

/// How many of [`BUILTINS`], from the first, are metric: the sizes ECAD chooses from. The PG sizes after them are the
/// older thread, picked by hand.
const METRIC: usize = 8;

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

/// Whether ECAD may choose type `id` by itself: a metric standard size, or any type the project or its standard holds a
/// record of.
pub(crate) fn may_be_chosen(doc: &Document, id: &StyleRef) -> bool {
    let metric = |w: &str| BUILTINS.iter().take(METRIC).any(|b| b.id == w);
    match id {
        StyleRef::Own(_) => true,
        StyleRef::Builtin(w) => {
            metric(w)
                || [ecad_model::StyleLayer::Project, ecad_model::StyleLayer::Standard]
                    .into_iter()
                    .any(|l| ecad_model::registry::styles::record(doc, l, CATALOGUE.catalogue, id).is_some())
        }
    }
}

/// The value field `key` of a gland style record holds.
fn body<'a>(_: &'a Document, b: &'a StyleBody, key: &str) -> Option<Value<'a>> {
    match b {
        StyleBody::Gland(t) => get(t, key),
        _ => None,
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
