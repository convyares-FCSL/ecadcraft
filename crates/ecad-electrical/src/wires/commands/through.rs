//! What a drawing command answers of the symbols its lines run through ([`crate::wires::in_line`]).

use ecad_model::{RepresentationId, RouteId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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
