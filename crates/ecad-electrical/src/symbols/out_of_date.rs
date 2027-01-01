//! The built-in symbols a project embeds in another version than the library's current one.

use ecad_model::{DefinitionId, Document};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::symbols::{STARTER_LIBRARY, catalogue};

/// One embedded built-in that is not the library's current version.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct Stale {
    /// The built-in symbol's key (`terminal_block`).
    pub key: String,
    /// The embedded version's content hash.
    pub from: String,
    /// The library's current content hash.
    pub to: String,
    /// How many placed copies show the embedded version.
    pub copies: usize,
    /// The embedded version (its definition ID).
    pub definition: DefinitionId,
}

/// The embedded built-ins that differ from the library, in key order.
pub fn stale(doc: &Document) -> Vec<Stale> {
    let mut out: Vec<Stale> = doc.definitions().keys().filter_map(|id| stale_one(doc, *id)).collect();
    out.sort_by(|a, b| a.key.cmp(&b.key).then(a.from.cmp(&b.from)));
    out
}

/// Embedded version `id`, when it is a built-in that is used and differs from the library's.
pub(crate) fn stale_one(doc: &Document, id: DefinitionId) -> Option<Stale> {
    let d = doc.definitions().get(&id)?;
    let o = d.origin.as_ref().filter(|o| o.library == STARTER_LIBRARY)?;
    let s = catalogue::of_definition(d)?;
    let now = s.definition().ok()?.origin.as_ref()?.content_hash;
    let copies = doc.items_using(id).len();
    let used = copies > 0 || !doc.components_using(id).is_empty();
    (used && o.content_hash != now).then(|| Stale { key: s.key.to_string(), from: o.content_hash.hex(), to: now.hex(), copies, definition: id })
}
