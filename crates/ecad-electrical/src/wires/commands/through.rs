//! What a drawing command answers of the symbols its lines run through ([`crate::wires::in_line`]).

use ecad_model::{Document, RepresentationId, RouteId, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::wires::dropped::Joined;

/// A symbol a line just drawn runs through, now wired to its two sides.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct ThroughSymbol {
    /// The line, as it was drawn: it keeps the part up to the symbol.
    pub route: RouteId,
    /// The symbol.
    pub representation: RepresentationId,
    /// Its device's tag.
    pub tag: String,
}

/// What lines just drawn did at the symbols they run through.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq, Eq)]
pub struct Through {
    /// The symbols the lines run through and are wired to on both sides.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub through: Vec<ThroughSymbol>,
    /// Why the lines are not wired to a symbol they run through.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_through: Vec<String>,
}

/// What lines just drawn did at the symbols they run through; `doc` is the document after the edit.
pub fn through(doc: &Document, joined: &Joined) -> Through {
    let tag = |rep| match doc.representations().get(&rep).map(|r| r.subject) {
        Some(Subject::Device(c)) => crate::devices::tags::tag_words(doc, c),
        _ => String::new(),
    };
    Through {
        through: joined.cut.iter().map(|(route, rep)| ThroughSymbol { route: *route, representation: *rep, tag: tag(*rep) }).collect(),
        not_through: joined.not_cut.iter().map(|(rep, _, why)| format!("{} ({}).", why.words(), tag(*rep))).collect(),
    }
}

/// `through` in lines for the person.
pub fn through_said(t: &Through) -> Vec<String> {
    let mut tags: Vec<&str> = t.through.iter().map(|x| x.tag.as_str()).collect();
    tags.sort_unstable();
    tags.dedup();
    let wired = (!tags.is_empty()).then(|| format!("Wired to both sides of {}.", tags.join(", ")));
    wired.into_iter().chain(t.not_through.iter().cloned()).collect()
}
