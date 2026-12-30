//! The symbol that draws a device: what a built-in one says ([`built_in`]), and what a symbol is called.

use ecad_electrical::devices::tags::rep_definition;
use ecad_electrical::symbols::built_in::{BuiltIn, built_in};
use ecad_model::{Document, Representation};

/// What the built-in symbol that `r` shows says.
pub(crate) fn built_in_of(doc: &Document, r: &Representation) -> Option<BuiltIn> {
    built_in(rep_definition(doc, r)?.0)
}

/// What the symbol `r` shows is called: a built-in one by its key, any other by its own key, else by its name.
pub fn symbol_name(doc: &Document, r: &Representation) -> Option<String> {
    let (d, _) = rep_definition(doc, r)?;
    let own = || d.defaults.key.as_ref().map_or_else(|| d.name.to_string(), ToString::to_string);
    Some(built_in(d).map_or_else(own, |s| s.key.to_string()))
}
