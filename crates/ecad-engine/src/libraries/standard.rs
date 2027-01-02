//! The standard of a project out of the libraries of this computer: which can be picked, what comes with one, and the commands
//! `librarystandard` and `librarygroup`.
//!
//! # Semantics
//! - A library can be picked when it says what it stands on, everything below it is open here or built in, and a standard among them gives
//!   each value that the base does not. One that lacks some says which: nothing else answers for them, and ISO's are not taken in their place.
//!   What it stands on comes with it ([`Shelf::standard`]), each layer as a copy of the project's own.
//! - Each change is one step with one undo. With `preview` nothing is changed, and what it would do is answered ([`Reach`]).
//! - A library is read here to pick it, and never again: the project has its copies.
//!
//! Excluded: which ops a change is and what it reaches (`ecad_electrical::libraries`).

use ecad_canvas::{CommandSpec, Session};
use ecad_drawing_style::REGISTRY;
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::libraries::{self as rules, says};
use ecad_model::{Document, Library, LibraryGroup, LibraryId, Op, Word};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Layer, Listed, Shelf};
use crate::commands::in_any_page;
use crate::commands::input::{Command, Typed, typed};
use crate::{Project, ProjectError};

pub use ecad_electrical::libraries::says::{Change, Reach, Said, What};

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Librarystandard>(), Typed::of::<Librarygroup>()];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new(Librarystandard::ID, "Pick Standard", typed::<Librarystandard>).noundo(),
        CommandSpec::new(Librarygroup::ID, "Use Group of Standard", typed::<Librarygroup>).noundo(),
    ]
}

/// A library of this computer that says what it stands on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub id: LibraryId,
    pub name: String,
    pub version: String,
    /// Why it can't be picked now.
    pub why_not: Option<String>,
}

impl Shelf {
    /// The libraries that can be a project's standard, ISO first. One that lacks what it stands on is there with the reason.
    #[must_use]
    pub fn standards(&self) -> Vec<Choice> {
        let listed = self.listed();
        let choice = |l: &Listed| {
            let h = l.header().filter(|h| h.stands_on.is_some())?;
            let why_not = chain(&listed, h.id).err().map(|e| e.to_string());
            Some(Choice { id: h.id, name: h.name.clone(), version: h.version.to_string(), why_not })
        };
        listed.iter().filter_map(choice).collect()
    }

    /// The library `id` and what it stands on, the nearest first, each as a project takes it.
    ///
    /// # Errors
    /// It is not open here, can't be a standard, or something below it is not open.
    pub fn standard(&self, id: LibraryId) -> Result<Vec<(LibraryId, Library)>, ProjectError> {
        Ok(chain(&self.listed(), id)?.into_iter().map(|l| (l.id, l.library.clone())).collect())
    }
}

/// Why `l` can't be in a standard, with the first of the values it lacks.
fn lacking(l: &Layer) -> String {
    /// The most that are named. The check of the library names every one.
    const NAMED: usize = 8;
    let more = match l.lacks.len().saturating_sub(NAMED) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    let named = l.lacks.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
    format!("{} can't be a standard: it gives no value for {named}{more}, and neither does what it stands on.", l.library.name)
}

/// The layers from library `id` down to the one that stands on nothing.
fn chain(listed: &[Listed], id: LibraryId) -> Result<Vec<&Layer>, ProjectError> {
    let layer = |id: LibraryId| listed.iter().filter_map(|l| l.read.as_ref()).flat_map(|r| &r.layers).find(|l| l.id == id);
    let first = layer(id).ok_or_else(|| ProjectError::refused("That library is not open on this computer."))?;
    let name = &first.library.name;
    if first.library.stands_on.is_none() {
        return Err(ProjectError::refused(format!("{name} does not say what it stands on, so it is only picked from.")));
    }
    let mut out: Vec<&Layer> = vec![first];
    while let Some((above, id)) = out.last().and_then(|l| Some((&l.library.name, l.library.stands_on?))) {
        if out.len() >= ecad_model::objects::library::MAX_LAYERS || out.iter().any(|l| l.id == id) {
            return Err(ProjectError::refused(format!("{name} stands on too many libraries, or on itself.")));
        }
        let missing = || {
            ProjectError::refused(format!("{above} stands on a library that is not open on this computer. Open it first. Its ID is {}.", id.hex()))
        };
        out.push(layer(id).ok_or_else(missing)?);
    }
    if let Some(l) = out.iter().find(|l| !l.lacks.is_empty()) {
        return Err(ProjectError::refused(lacking(l)));
    }
    Ok(out)
}

/// The ops that pick library `id` of the shelf of `p`, and the words of the step; no ops when it is picked already.
///
/// # Errors
/// As [`Shelf::standard`].
pub fn picking(p: &Project, id: LibraryId) -> Result<(Vec<Op>, String), ProjectError> {
    let layers = p.display.libraries.standard(id)?;
    let name = layers.first().map(|(_, l)| l.name.to_string()).unwrap_or_default();
    Ok((rules::picking(p.ledger.document(), &layers), format!("Standard {name}")))
}

/// The op that lets `group` of layer `id` count or not, and the words of the step; no op when it is so already.
///
/// # Errors
/// `id` is no layer of the standard, or its lowest.
pub fn counting(doc: &Document, id: LibraryId, group: LibraryGroup, on: bool) -> Result<(Vec<Op>, String), ProjectError> {
    let op = rules::counting(doc, id, group, on)?;
    let name = doc.libraries().get(&id).map(|l| l.name.to_string()).unwrap_or_default();
    let group = group.word().replace('_', " ");
    Ok((op.into_iter().collect(), if on { format!("Use {group} of {name}") } else { format!("Do without {group} of {name}") }))
}

/// What `ops` would change of what the standard of `doc` says.
///
/// # Errors
/// They can't be made in it.
pub fn reach(doc: &Document, ops: &[Op]) -> Result<Reach, ProjectError> {
    let mut after = doc.clone();
    for op in ops {
        op.apply(&mut after).map_err(|e| ProjectError::refused(e.to_string()))?;
    }
    Ok(says::reach(&REGISTRY, doc, &after))
}

/// A value of the standard that becomes another one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChangeRow {
    /// What it is: `symbol.coil.prefix`, `styles.text.tag.height`.
    pub key: String,
    /// Its value now; left out when neither a library nor the program has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<String>,
    /// Its value after; left out likewise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// The name of the library that says it then; left out for the program's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

/// What a change of the standard did, or would do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StandardReply {
    /// Whether the project was changed.
    pub changed: bool,
    /// The layers of the standard, the nearest first, by name and version: as they are after it.
    pub layers: Vec<String>,
    /// The values that become others; the first 500 of them.
    pub changes: Vec<ChangeRow>,
    /// How many there are.
    pub change_count: usize,
    /// How many values come from another library and stay the same.
    pub same: usize,
    /// How many would change, and stay as the project itself sets them.
    pub kept: usize,
}
impl Reply for StandardReply {}

/// The most changes a reply names.
const NAMED: usize = 500;

/// Makes the change that `plan` gives in the project, or says with `preview` what it would do.
fn run(
    s: &mut Session, preview: bool, command: &str, plan: impl FnOnce(&Project) -> Result<(Vec<Op>, String), ProjectError>,
) -> Result<StandardReply, CmdError> {
    in_any_page(s, |p, pg| {
        let (ops, label) = plan(p).map_err(CmdError::from)?;
        let now = p.ledger.document();
        let mut after = now.clone();
        for op in &ops {
            op.apply(&mut after)?;
        }
        let Reach { changes, same, kept } = says::reach(&REGISTRY, now, &after);
        let name = |id: LibraryId| after.libraries().get(&id).map(|l| l.name.to_string());
        let row = |c: &Change| ChangeRow { key: c.what.key(), now: c.now.clone(), after: c.after.clone(), from: c.from.and_then(name) };
        let reply = StandardReply {
            changed: !preview && !ops.is_empty(),
            layers: after.standard_layers().map(|(_, l)| l.named()).collect(),
            changes: changes.iter().take(NAMED).map(row).collect(),
            change_count: changes.len(),
            same,
            kept,
        };
        if reply.changed {
            p.apply_edit(pg, command, &label, ops)?;
        }
        Ok(reply)
    })
}

/// Pick the project's standard from the libraries of this computer, as Settings ▸ Standard does. What it stands on comes with it. Symbols
/// that are drawn already and what the project sets itself stay as they are. One step, one undo.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibrarystandardParams {
    /// The library: its ID, its short name or its name.
    pub library: String,
    /// Change nothing, and answer what would change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<bool>,
}

/// `librarystandard`: the project's standard.
pub enum Librarystandard {}
impl Request for Librarystandard {
    const ID: &'static str = "librarystandard";
    type Params = LibrarystandardParams;
    type Reply = StandardReply;
}
impl Command for Librarystandard {
    fn run(params: LibrarystandardParams, s: &mut Session) -> Result<StandardReply, CmdError> {
        run(s, params.preview.unwrap_or(false), Librarystandard::ID, |p| {
            let found = p.display.libraries.library(&params.library)?;
            let id = found.header().map(|h| h.id).ok_or_else(|| ProjectError::refused(format!("The library {} can't be used now.", found.name())))?;
            picking(p, id)
        })
    }
}

/// Let a group of a layer of the project's standard count in the project, or not, as Library ▸ Libraries ▸ In this project does. With it off
/// the layer below answers. Nothing that is drawn changes or goes. One step, one undo.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibrarygroupParams {
    /// The layer: the ID or the name of a library that `libraries` lists.
    pub library: String,
    /// The group: `symbols`, `tags`, `rules`, `wires`, `terminals`, `plc`, `pages`, `text`, `panel`, `reports` or `company`.
    pub group: String,
    /// Whether it counts.
    pub on: bool,
    /// Change nothing, and answer what would change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<bool>,
}

/// `librarygroup`: which groups of the standard count.
pub enum Librarygroup {}
impl Request for Librarygroup {
    const ID: &'static str = "librarygroup";
    type Params = LibrarygroupParams;
    type Reply = StandardReply;
}
impl Command for Librarygroup {
    fn run(params: LibrarygroupParams, s: &mut Session) -> Result<StandardReply, CmdError> {
        let words = || LibraryGroup::ALL.iter().map(|g| g.word()).collect::<Vec<_>>().join(", ");
        let group =
            LibraryGroup::parse(&params.group).ok_or_else(|| CmdError::input(format!("`group` is one of {}, not {:?}", words(), params.group)))?;
        run(s, params.preview.unwrap_or(false), Librarygroup::ID, |p| {
            let doc = p.ledger.document();
            let named = params.library.trim();
            let is = |(id, l): &(LibraryId, &Library)| {
                id.hex() == named.to_ascii_lowercase()
                    || l.name.as_str().eq_ignore_ascii_case(named)
                    || l.short.as_ref().is_some_and(|s| s.as_str().eq_ignore_ascii_case(named))
            };
            let found: Vec<LibraryId> = doc.standard_layers().filter(is).map(|(id, _)| id).collect();
            match found.as_slice() {
                [one] => counting(doc, *one, group, params.on),
                [] => Err(ProjectError::refused(format!("No layer of this project's standard is called \"{named}\"."))),
                _ => Err(ProjectError::refused(format!("More than one layer is called \"{named}\": name it by its ID."))),
            }
        })
    }
}
