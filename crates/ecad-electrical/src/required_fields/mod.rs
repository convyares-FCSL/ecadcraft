//! Required fields: which fields a complete object needs and the names fields are shown by, as the
//! project resolves them (its own rules over its standard's over the built-in,
//! [`ecad_model::objects::fields`]). Settings ▸ Checks and the `fieldrule` commands change them; the
//! Checks list's `required-blank` rows, report headings, the CSV and panel labels read them.

pub mod blanks;
pub mod commands;
mod names;

pub use names::{Shown, heading, name_of, renamed, shown};

use ecad_model::Document;
use ecad_model::objects::fields::{self, FieldId, RuleSource};

use names::standard_rules;

/// Whether a complete object needs `field` in `doc`, and which level said so.
pub fn required(doc: &Document, field: FieldId) -> (bool, RuleSource) {
    fields::required(standard_rules(doc), &doc.settings().fields, field)
}

/// The word of a source: `builtin`, `standard` or `project`.
pub fn source_word(s: RuleSource) -> &'static str {
    match s {
        RuleSource::Builtin => "builtin",
        RuleSource::Standard => "standard",
        RuleSource::Project => "project",
    }
}
