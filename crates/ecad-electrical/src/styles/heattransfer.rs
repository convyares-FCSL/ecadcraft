//! Heat transfer: the `heattransfer` catalogue.
//!
//! An entry is what one square metre of an enclosure's surface loses per kelvin (W/m²K), typed by the
//! user from the enclosure manufacturer's data, with where the value comes from. It lives in the project or in
//! a standard, like any style. There are **no built-in entries, and ECAD ships no values**. An enclosure
//! chooses one in its heat conditions; nothing chooses one project-wide.
//!
//! Fields: [`K`] (0.1–100 W/m²K) and [`SOURCE`].

use ecad_model::objects::styles::{HeatTransferEntry, StyleBody, heat::COEFFICIENTS};
use ecad_model::{Document, StyleRef};

use crate::CmdError;
use ecad_model::registry::Kind;
use ecad_model::registry::Value;
use ecad_model::registry::data::Slot;
use ecad_model::registry::styles::{Catalogue, Field};

/// The field holding the coefficient, W/m²K.
pub const K: &str = "k";
/// The field holding the source.
pub const SOURCE: &str = "source";
/// The longest source text.
const MAX_SOURCE_CHARS: usize = 200;

fn any_text(_: &str) -> bool {
    true
}

/// The coefficient `s` gives (`5.5`, `5.5 W/m²K`), when it reads and is in range.
pub fn read_k(s: &str) -> Option<f64> {
    s.trim().trim_end_matches("W/m²K").trim().parse::<f64>().ok().filter(|k| k.is_finite() && COEFFICIENTS.contains(k))
}

fn is_k(s: &str) -> bool {
    read_k(s).is_some()
}

pub(crate) static FIELDS: [Field; 2] = [
    Field { key: K, label: "W/m²K", kind: Kind::Parsed { max_chars: 16, parse: is_k }, slot: Slot::new(&crate::defaults::data::DATA), over: None },
    Field {
        key: SOURCE,
        label: "Source",
        kind: Kind::Parsed { max_chars: MAX_SOURCE_CHARS, parse: any_text },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
];

fn choices() -> Vec<&'static ecad_model::registry::Entry> {
    Vec::new()
}

/// The heat-transfer catalogue: no built-in entries.
pub static CATALOGUE: Catalogue = Catalogue {
    catalogue: ecad_model::StyleCatalogue::HeatTransfer,
    plural: "Heat transfer",
    one: "Heat-transfer entry",
    fields: &FIELDS,
    builtins: &[],
    choices,
    project_field: None,
    body,
    typed: None,
    adjust: None,
    set: set_body,
    implicit: ecad_model::registry::styles::no_implicit,
    reach: ecad_model::registry::styles::no_reach,
};

/// The value field `key` of a heattransfer style record holds.
fn body<'a>(_: &'a Document, b: &'a StyleBody, key: &str) -> Option<Value<'a>> {
    match b {
        StyleBody::HeatTransfer(t) => get(t, key),
        _ => None,
    }
}

/// The value of field `key` that `t` sets, if it sets one.
pub fn get<'a>(t: &'a HeatTransferEntry, key: &str) -> Option<Value<'a>> {
    match key {
        K => t.coefficient().map(Value::Number),
        SOURCE => t.source.as_ref().map(|v| Value::Text(v.as_str())),
        _ => None,
    }
}

/// Set (`Some`) or clear (`None`) field `key` of `t` from its text.
///
/// # Errors
/// An unknown field, a coefficient that does not read or is out of range, or text the field does not
/// take, in words.
pub fn set(t: &mut HeatTransferEntry, key: &str, value: Option<&str>) -> Result<(), CmdError> {
    match (key, value) {
        (K, None) => t.k = None,
        (SOURCE, None) => t.source = None,
        (K, Some(v)) => {
            t.k = Some(read_k(v).ok_or_else(|| {
                CmdError::refused(format!("k: give W/m²K from {} to {}, not {:?}.", COEFFICIENTS.start(), COEFFICIENTS.end(), v.trim()))
            })?);
        }
        (SOURCE, Some(v)) => {
            t.source = Some(ecad_model::naming::text::Text::new(v).map_err(|e| CmdError::refused(format!("source: {e}")))?);
        }
        _ => return Err(CmdError::refused(format!("Heat-transfer entries have no field {key:?}."))),
    }
    Ok(())
}

/// [`set`] on a record body of this catalogue.
fn set_body(b: &mut StyleBody, key: &str, value: Option<&str>) -> Result<(), ecad_model::registry::styles::Refused> {
    match b {
        StyleBody::HeatTransfer(x) => set(x, key, value).map_err(|e| ecad_model::registry::styles::Refused(e.to_string())),
        other => Err(crate::styles::wrong_body(other, CATALOGUE.one)),
    }
}

/// Entry `id`'s coefficient (W/m²K), from the project's record, else the standard's; `None` when the
/// entry is gone or has none typed.
pub fn coefficient(doc: &Document, id: &StyleRef) -> Option<f64> {
    ecad_model::registry::styles::field_of(doc, &CATALOGUE, id, K, None).and_then(|r| match (r.value, r.from) {
        (_, ecad_model::registry::Source::Builtin) => None,
        (Value::Number(k), _) => Some(k),
        _ => None,
    })
}

/// Entry `id`'s name and source text, for words.
pub fn shown(doc: &Document, id: &StyleRef) -> (String, String) {
    let source = ecad_model::registry::styles::field_of(doc, &CATALOGUE, id, SOURCE, None).map(|r| r.text()).unwrap_or_default();
    (ecad_model::registry::styles::name(doc, &CATALOGUE, id), source)
}

/// The name of every entry of the project's table, as an enclosure chooses one.
pub fn names(doc: &Document) -> Vec<String> {
    let mut out: Vec<String> = ecad_model::registry::styles::rows(doc, &CATALOGUE).into_iter().map(|r| r.name).collect();
    out.sort_by_key(|n| n.to_lowercase());
    out
}
