//! The kind each symbol is listed under in the symbol lists, by what the symbol says of itself.

use ecad_model::{Definition, SymbolFamily, Word as _};

use super::catalogue::of_definition;
use super::project::starter_of_origin;

/// The kind of definition `d`: its own, else that of the built-in it is or was drawn from; `Other` for a project's symbol
/// that says nothing of its kind.
pub fn family_of(d: &Definition) -> SymbolFamily {
    let from = || d.derived_from.as_ref().and_then(starter_of_origin).or_else(|| of_definition(d)).map(|s| s.group);
    d.defaults.family.or_else(from).unwrap_or(SymbolFamily::Other)
}

/// Whether lower-case text `q` is in the word of kind `f`: how a search finds a whole group.
pub(crate) fn said_by(f: SymbolFamily, q: &str) -> bool {
    f.word().contains(q)
}
