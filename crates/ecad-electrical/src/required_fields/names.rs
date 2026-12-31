//! The name a field is shown by.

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

pub(super) fn standard_rules(doc: &Document) -> Option<&FieldRules> {
    doc.standard().map(|s| &s.fields)
}

/// How `field` is shown in `doc`, and which level named it ([`RuleSource::Builtin`]: its own label).
pub fn shown(doc: &Document, field: FieldId) -> (Shown, RuleSource) {
    match fields::name(standard_rules(doc), &doc.settings().fields, field) {
        Some((n, from)) => (Shown::Named(n.to_string()), from),
        None => (Shown::Own(field.label()), RuleSource::Builtin),
    }
}

/// The name a level gave `field` in `doc`, when one did.
pub fn name_of(doc: &Document, field: FieldId) -> Option<String> {
    match shown(doc, field).0 {
        Shown::Named(n) => Some(n),
        Shown::Own(_) => None,
    }
}
