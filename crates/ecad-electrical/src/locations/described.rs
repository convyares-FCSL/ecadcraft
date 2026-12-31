//! A location or function with its description, as a list prints it.

use ecad_model::Document;

use crate::locations::designations::Aspect;

/// The description of the location or function shown as `designation`, if it has one.
fn described(doc: &Document, a: Aspect, designation: &str) -> Option<String> {
    crate::language::description(doc, a, &crate::locations::designations::find(doc, a, designation)?.key)
}

/// Location `tag` with its description, where the list has one: `+CP1 - Control panel`.
pub(crate) fn described_location(doc: &Document, tag: &str) -> String {
    with_description(doc, Aspect::Location, tag)
}

/// The location or function `tag` with its description, where the list has one.
pub(crate) fn with_description(doc: &Document, a: Aspect, tag: &str) -> String {
    described(doc, a, tag).map_or_else(|| tag.to_string(), |d| format!("{tag} - {d}"))
}
