//! `libraries` (read): the libraries the project uses, and each thing in it that came from one.
//!
//! # Semantics
//! - A symbol is listed when something in the project is drawn by it. One edited in the project is listed by the symbol it was made from; one
//!   that was made in the project from nothing came from no library.
//! - A terminal type is listed by the copy the project keeps of it, and a ready-made report when it was changed: the project keeps no other.

use std::collections::BTreeMap;

use ecad_model::{DefinitionId, Document, LibraryGroup, LibraryId, Origin, StyleCatalogue, Word};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{report_edited, style_edited};
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;
use crate::symbols::project;

/// The libraries the project uses, with their versions, layers and the groups that are off, and the symbols, terminal types and reports that
/// came from each, edited in the project or not. Read only.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("properties" = {}))]
pub struct LibrariesParams {}

/// What `libraries` answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LibrariesReply {
    /// The layers of the project's standard, the nearest first, then the others by name.
    pub libraries: Vec<LibraryRow>,
    /// What came from a library: symbols, then terminal types, then reports, each by name.
    pub things: Vec<ThingRow>,
}

impl Reply for LibrariesReply {}

/// A library the project uses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LibraryRow {
    /// Its ID, for good.
    pub id: String,
    pub name: String,
    /// The word its files and people call it by; left out for one made in the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    /// Its version when the project last took from it; left out for one made in the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Its place among the layers of the project's standard, 1 the nearest; left out for one that is no layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<usize>,
    /// The ID of the library below it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands_on: Option<String>,
    /// Its groups that are off in the project.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
}

/// What a thing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Thing {
    Symbol,
    TerminalType,
    Report,
}

/// A thing of the project that came from a library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ThingRow {
    pub kind: Thing,
    /// What the project calls it.
    pub name: String,
    /// The ID of its library.
    pub library: String,
    /// Its key there; for a symbol whose library the program does not have, its number there.
    pub key: String,
    /// Whether it was edited in the project.
    pub edited: bool,
}

/// The libraries of `doc`.
fn libraries(doc: &Document) -> Vec<LibraryRow> {
    let layers: BTreeMap<LibraryId, usize> = doc.standard_layers().zip(1..).map(|((id, _), n)| (id, n)).collect();
    let row = |(id, l): (&LibraryId, &ecad_model::Library)| LibraryRow {
        id: id.hex(),
        name: l.name.to_string(),
        short: l.short.as_ref().map(ToString::to_string),
        version: l.version.as_ref().map(ToString::to_string),
        layer: layers.get(id).copied(),
        stands_on: l.stands_on.map(|b| b.hex()),
        off: l.off.iter().map(|g: &LibraryGroup| g.word().to_string()).collect(),
    };
    let mut out: Vec<LibraryRow> = doc.libraries().iter().map(row).collect();
    out.sort_by(|a, b| a.layer.unwrap_or(usize::MAX).cmp(&b.layer.unwrap_or(usize::MAX)).then_with(|| a.name.cmp(&b.name)));
    out
}

/// What of `doc` came from a library.
fn things(doc: &Document) -> Vec<ThingRow> {
    let used = |id: DefinitionId| !doc.items_using(id).is_empty() || !doc.components_using(id).is_empty();
    let symbol = |name: &str, o: &Origin, edited: bool| ThingRow {
        kind: Thing::Symbol,
        name: name.to_string(),
        library: o.library.hex(),
        key: project::starter_of_origin(o).map_or_else(|| o.definition.hex(), |s| s.key.to_string()),
        edited,
    };
    let mut out = Vec::new();
    for (id, d) in doc.definitions().iter().filter(|(id, _)| used(**id)) {
        let from = if project::Version::of(*id, d).is_some() { d.derived_from.as_ref() } else { d.origin.as_ref() };
        out.extend(from.map(|o| symbol(&d.name, o, d.derived_from.is_some())));
    }
    for (id, r) in doc.styles().get(&StyleCatalogue::TerminalType).into_iter().flatten() {
        let Some((o, edited)) = r.origin.as_ref().zip(style_edited(r)) else { continue };
        let name = r.name.as_ref().map_or_else(|| id.text(), ToString::to_string);
        out.push(ThingRow { kind: Thing::TerminalType, name, library: o.library.hex(), key: o.key.to_string(), edited });
    }
    for r in doc.reports().values() {
        let Some((o, edited)) = r.origin.as_ref().zip(report_edited(r)) else { continue };
        out.push(ThingRow { kind: Thing::Report, name: r.name.to_string(), library: o.library.hex(), key: o.key.to_string(), edited });
    }
    out.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| (&a.name, &a.key, a.edited).cmp(&(&b.name, &b.key, b.edited))));
    // Two versions of a symbol are one thing.
    out.dedup();
    out
}

/// `libraries`: what the project uses, and what came from where.
pub enum Libraries {}
impl Request for Libraries {
    const ID: &'static str = "libraries";
    type Params = LibrariesParams;
    type Reply = LibrariesReply;
}

impl Generic for Libraries {
    const TITLE: &'static str = "Libraries";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(_: LibrariesParams, cx: &mut Cx<'_>) -> Result<Outcome<LibrariesReply>, CmdError> {
        Ok(Outcome::answer(LibrariesReply { libraries: libraries(cx.doc), things: things(cx.doc) }))
    }
}
