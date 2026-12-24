//! Part types of the project's own: the `parttype` catalogue, what **Save as type** on an accessory keeps for the next
//! one. A type is its name and nothing else; the built-in kinds are [`PartType::BUILT_IN`] and are not listed here.
//!
//! An accessory holds its type itself, by name ([`ecad_model::objects::parts::Accessory::part_type`]), so it reads the
//! same in any project. The list is what is offered: a type renamed or deleted there changes no accessory.

use ecad_model::objects::parts::PartType;
use ecad_model::objects::styles::StyleBody;
use ecad_model::registry::styles::{Catalogue, no_implicit, no_reach, rows};
use ecad_model::registry::{Entry, Value};
use ecad_model::{Document, StyleCatalogue};

use crate::CmdError;

fn choices() -> Vec<&'static Entry> {
    Vec::new()
}

/// The part type catalogue.
pub static CATALOGUE: Catalogue = Catalogue {
    catalogue: StyleCatalogue::PartType,
    plural: "Part types",
    one: "Part type",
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

fn set(b: &mut StyleBody, key: &str, _: Option<&str>) -> Result<(), ecad_model::registry::styles::Refused> {
    match b {
        StyleBody::PartType(_) => Err(ecad_model::registry::styles::Refused(format!("Part types have no field {key:?}."))),
        other => Err(super::wrong_body(other, CATALOGUE.one)),
    }
}

/// The names of the project's own part types, as its list has them.
pub fn names(doc: &Document) -> Vec<String> {
    rows(doc, &CATALOGUE).into_iter().map(|r| r.name).collect()
}

/// The part type `text` says: a built-in's word or name, a type on the project's list by its name, or `custom:` and a
/// name of one's own.
///
/// # Errors
/// Anything else, naming the types there are.
pub(crate) fn read(doc: &Document, text: &str) -> Result<PartType, CmdError> {
    let listed = || names(doc).into_iter().find(|n| n.eq_ignore_ascii_case(text.trim())).and_then(|n| PartType::named(&n).ok());
    PartType::parse(text).or_else(listed).ok_or_else(|| {
        let mut words: Vec<String> = PartType::BUILT_IN.iter().map(|(_, word, _)| (*word).to_string()).collect();
        words.extend(names(doc));
        CmdError::refused(format!("{text:?} is no part type. Use {}, or custom:<name> for one of your own.", words.join(", ")))
    })
}
