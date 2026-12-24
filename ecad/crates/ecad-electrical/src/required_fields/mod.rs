//! Required fields: which fields a complete object needs and the names fields are shown by, as the
//! project resolves them (its own rules over its standard's over the built-in,
//! [`ecad_model::objects::fields`]). Settings ▸ Checks and the `fieldrule` commands change them; the
//! Checks list's `required-blank` rows, report headings, the CSV and panel labels read them.

pub mod blanks;
pub mod commands;

use ecad_model::Document;
use ecad_model::objects::fields::{self, FieldId, FieldRules, RuleSource};

/// How a field is shown: its own label (an English key, translated where shown) or the name a
/// level gave it (shown as typed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    Own(&'static str),
    Named(String),
}

impl Shown {
    /// The text, untranslated: the label's English or the given name.
    pub fn text(&self) -> &str {
        match self {
            Shown::Own(l) => l,
            Shown::Named(n) => n,
        }
    }
}

fn standard_rules(doc: &Document) -> Option<&FieldRules> {
    doc.standard().map(|s| &s.fields)
}

/// Whether a complete object needs `field` in `doc`, and which level said so.
pub fn required(doc: &Document, field: FieldId) -> (bool, RuleSource) {
    fields::required(standard_rules(doc), &doc.settings().fields, field)
}

/// How `field` is shown in `doc`, and which level named it ([`RuleSource::Builtin`]: its own label).
pub fn shown(doc: &Document, field: FieldId) -> (Shown, RuleSource) {
    match fields::name(standard_rules(doc), &doc.settings().fields, field) {
        Some((n, from)) => (Shown::Named(n.to_string()), from),
        None => (Shown::Own(field.label()), RuleSource::Builtin),
    }
}

/// Whether `field` is one a person can be asked for: everything but a PLC slot's supply, which no command or panel
/// sets. The file still reads its word, so a project with a rule for it opens; the rule says nothing.
pub fn offered(field: FieldId) -> bool {
    field != FieldId::CardSupply
}

/// Every field a level renamed, with the name it is shown by.
pub fn renamed(doc: &Document) -> std::collections::BTreeMap<FieldId, String> {
    FieldId::ALL
        .into_iter()
        .filter_map(|f| match shown(doc, f).0 {
            Shown::Named(n) => Some((f, n)),
            Shown::Own(_) => None,
        })
        .collect()
}

/// The name a level gave `field` in `doc`, when one did.
pub fn name_of(doc: &Document, field: FieldId) -> Option<String> {
    match shown(doc, field).0 {
        Shown::Named(n) => Some(n),
        Shown::Own(_) => None,
    }
}

/// `heading` (a column's own English) as `doc` shows it: the name a level gave `field`, else `heading`.
pub fn heading(doc: &Document, field: FieldId, heading: &str) -> String {
    match shown(doc, field).0 {
        Shown::Named(n) => n,
        Shown::Own(_) => heading.to_string(),
    }
}

/// The word of a source: `builtin`, `standard` or `project`.
pub fn source_word(s: RuleSource) -> &'static str {
    match s {
        RuleSource::Builtin => "builtin",
        RuleSource::Standard => "standard",
        RuleSource::Project => "project",
    }
}
