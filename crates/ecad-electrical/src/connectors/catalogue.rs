//! The `connector` catalogue: what a saved connector type may be called and hold. What one gives a new connector is in
//! [`super::saved`].

use crate::connectors::families;
use ecad_model::objects::styles::{StyleBody, StyleRecord};
use ecad_model::registry::styles::{Catalogue, Refused, no_implicit, no_reach};
use ecad_model::registry::{Entry, Value};
use ecad_model::{Document, StyleCatalogue, StyleRef};

fn choices() -> Vec<&'static Entry> {
    Vec::new()
}

/// The catalogue of saved connector types.
pub static CATALOGUE: Catalogue = Catalogue {
    catalogue: StyleCatalogue::Connector,
    plural: "Connector types",
    one: "Connector type",
    fields: &[],
    builtins: &[],
    choices,
    project_field: None,
    body,
    typed: None,
    adjust: None,
    set,
    implicit: no_implicit,
    reach: no_reach,
};

fn body<'a>(_: &'a Document, _: &'a StyleBody, _: &str) -> Option<Value<'a>> {
    None
}

fn set(b: &mut StyleBody, key: &str, _: Option<&str>) -> Result<(), Refused> {
    match b {
        StyleBody::Connector(_) => {
            Err(Refused(format!("A saved connector type has no field {key:?} to set. Save it again under its name to change it.")))
        }
        other => Err(crate::styles::wrong_body(other, CATALOGUE.one)),
    }
}

/// Whether `text` can be stored as the type first offered: a listed type, a name of one's own, or a saved type's id.
pub(crate) fn storable(text: &str) -> bool {
    families::reads(text) || matches!(StyleRef::parse(text), Some(StyleRef::Own(_)))
}

/// Why `r` may not be a record of this catalogue: a name that is a listed type's, or no pins.
pub(crate) fn refused(r: &StyleRecord) -> Option<String> {
    if let Some(n) = r.name.as_ref().map(|n| n.as_str())
        && (families::reads(n) || crate::styles::custom_word::is_word(n) || n.trim_start().starts_with('#'))
    {
        return Some(format!("{n} is a connector type already; choose another name."));
    }
    let named = r.body.connector()?.pins();
    if named.is_empty() {
        return Some("A connector type has its pins. Save one from the connector builder, or from a connector's Properties.".into());
    }
    crate::connectors::pins::check_list(&named).err().map(|e| e.to_string())
}
