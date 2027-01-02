//! The symbol that a project draws for a key: the one place that says which library it comes from.
//!
//! # Semantics
//! - The code knows a symbol by its key (`coil`, `no`, `terminal_block`), whatever library draws it. Which drawing that is depends on the
//!   project: [`drawn`] gives the project's own copy, else the symbol of its standard, else the one of the layer below it. ISO's is the last of
//!   them in a project that stands on ISO.
//! - **A standard that has no symbol for a key says so.** ISO's is drawn in a project that does not stand on ISO only where a person turned
//!   ISO's symbols on. Nothing is drawn with it silently.
//! - A symbol of the standard that no project has used yet is read from its library, which has to be open on this computer
//!   ([`ecad_model::SymbolsHere`]). In a project that stands on ISO, ISO's is drawn while it is not.
//! - A thing that is drawn already is measured by the definition it was placed with, never by this.
//!
//! Excluded: what is told by the key alone ([`Starter`]), and ISO's own drawings ([`Starter::iso_definition`]).

use std::collections::BTreeMap;
use std::ops::Deref;
use std::sync::Arc;

use ecad_model::{Definition, DefinitionId, DeviceType, Document, IdAllocator, Library, Op, StandIn};

use super::project::{Version, versions_of, with_free_key};
use super::{Kind, Starter, StarterKey, bounds, catalogue, cells, labels_of_definition};
use crate::CmdError;

/// The symbol a project draws for a key: a [`Definition`], and where it is.
#[derive(Debug, Clone)]
pub enum Drawn<'d> {
    /// The project's own copy.
    Held(DefinitionId, &'d Definition),
    /// A symbol of a library of this computer, that the project has no copy of.
    Here(Arc<Definition>),
    /// ISO's.
    Iso(&'static Definition),
}

impl Deref for Drawn<'_> {
    type Target = Definition;

    fn deref(&self) -> &Definition {
        match self {
            Drawn::Held(_, d) => d,
            Drawn::Here(d) => d,
            Drawn::Iso(d) => d,
        }
    }
}

impl Drawn<'_> {
    /// The labels of its terminals, one for each, as the symbol has them.
    #[must_use]
    pub fn labels(&self) -> Vec<String> {
        labels_of_definition(self)
    }

    /// Its box (width, height) in millimetres, drawn as `s`; a PLC channel cell is as wide as its cell.
    #[must_use]
    pub fn size(&self, s: &Starter) -> (f64, f64) {
        let (lo, hi) = bounds(self);
        (cells::cell_width(s).unwrap_or((hi.x - lo.x).max(0.0)), (hi.y - lo.y).max(0.0))
    }

    /// Itself, for work that outlives the document it was asked of.
    #[must_use]
    pub fn shared(&self) -> Arc<Definition> {
        match self {
            Drawn::Here(d) => d.clone(),
            Drawn::Held(_, d) => Arc::new((*d).clone()),
            Drawn::Iso(d) => Arc::new((*d).clone()),
        }
    }
}

/// The symbol of the project's standard for the built-in key of `s`, with its library. A contact, a terminal, a channel or a half is numbered
/// and joined by what it is, so only a symbol with the same key stands in for one of those.
#[must_use]
pub fn stand_in<'d>(doc: &'d Document, s: &Starter) -> Option<(&'d Library, &'d StandIn)> {
    let key = ecad_model::Word::word(s.key);
    doc.stand_in(key).filter(|(_, by)| matches!(s.kind, Kind::Fixed { .. }) || by.key.as_str() == key)
}

/// The project's own copy of the symbol that `by` names for `s`: its newest version that is still that symbol, else the newest.
fn held<'d>(doc: &'d Document, s: &Starter, by: &StandIn) -> Option<Version<'d>> {
    let all = versions_of(doc, by.symbol);
    let same = all.iter().rev().find(|v| catalogue::drawn_from(v.def).is_some_and(|x| x.key == s.key)).copied();
    same.or_else(|| all.last().copied().filter(|_| matches!(s.kind, Kind::Fixed { .. })))
}

/// Whether `doc` draws the key of `s` with a symbol that is another thing to the code: one that its library says replaces it, or that was
/// given a key of its own in the project. That one is placed as a symbol of the project.
#[must_use]
pub fn is_another(doc: &Document, s: &Starter) -> bool {
    let same = |d: &Definition| catalogue::drawn_from(d).is_some_and(|x| x.key == s.key);
    let other_key = |by: &StandIn| by.key.as_str() != ecad_model::Word::word(s.key);
    stand_in(doc, s).is_some_and(|(_, by)| other_key(by) || held(doc, s, by).is_some_and(|v| !same(v.def)))
}

/// The symbol that `doc` draws for the key of `s`: its own copy, else its standard's, else the one of the layer below.
///
/// # Errors
/// The standard has no symbol for it, or has one that is neither in the project nor on this computer. Both are said by name.
pub fn drawn<'d>(doc: &'d Document, s: &Starter) -> Result<Drawn<'d>, CmdError> {
    let here = doc.symbols_here();
    if let Some((library, by)) = stand_in(doc, s) {
        if let Some(v) = held(doc, s, by) {
            return Ok(Drawn::Held(v.id, v.def));
        }
        if let Some(d) = here.and_then(|h| h.symbol(by.symbol)) {
            return Ok(Drawn::Here(with_free_key(doc, d)?));
        }
        if !doc.stands_on_iso() {
            return Err(CmdError::refused(not_open(library, by, s)));
        }
    } else if !has_iso(doc) {
        return Err(CmdError::refused(not_in_the_standard(doc, s)));
    }
    s.iso_definition().map(Drawn::Iso)
}

/// How wide `doc` draws the symbol of `s`, in millimetres ([`Drawn::size`]); 0 where it has none.
#[must_use]
pub fn width(doc: &Document, s: &Starter) -> f64 {
    cells::cell_width(s).unwrap_or_else(|| drawn(doc, s).map_or(0.0, |d| d.size(s).0))
}

/// What a device that the symbol of `s` begins in `doc` is: what the symbol says, else what its key says.
#[must_use]
pub fn device_type(doc: &Document, s: &Starter) -> DeviceType {
    drawn(doc, s).ok().map(|d| d.device_type.clone()).filter(|t| !t.is_general()).unwrap_or_else(|| s.device_type())
}

/// Whether `doc` draws ISO's symbols where its standard has none of its own: one that stands on ISO does, any other where a person turned
/// them on.
#[must_use]
pub fn has_iso(doc: &Document) -> bool {
    doc.stands_on_iso() || doc.symbols_here().is_some_and(ecad_model::SymbolsHere::offers_iso)
}

/// The keys that `doc` draws with a symbol of its standard, each with what the project knows that symbol by. One that is neither in the project
/// nor on this computer is not among them.
#[must_use]
pub fn of_standard(doc: &Document) -> BTreeMap<StarterKey, DefinitionId> {
    let of = |s: &Starter| {
        let (_, by) = stand_in(doc, s)?;
        matches!(drawn(doc, s), Ok(Drawn::Held(..) | Drawn::Here(_))).then_some((s.key, by.symbol))
    };
    catalogue::STARTERS.iter().filter_map(of).collect()
}

/// Whether `doc` has a symbol for the key of `s` ([`drawn`]).
#[must_use]
pub fn is_drawn(doc: &Document, s: &Starter) -> bool {
    drawn(doc, s).is_ok()
}

/// The ID of the symbol that `doc` draws for the key of `s`, which is embedded in `ops` when it is not yet there ([`drawn`]).
///
/// # Errors
/// Those of [`drawn`].
pub fn definition_for(doc: &Document, ids: &mut IdAllocator, s: &Starter, ops: &mut Vec<Op>) -> Result<DefinitionId, CmdError> {
    match drawn(doc, s)? {
        Drawn::Held(id, _) => Ok(id),
        Drawn::Iso(_) => iso_for(doc, ids, s, ops),
        Drawn::Here(d) => Ok(embed(ids, &d, ops)),
    }
}

/// The symbol that `doc` draws for the key of `s` ([`drawn`]), with its ID where the project has it already.
///
/// # Errors
/// Those of [`drawn`].
pub fn with_id(doc: &Document, s: &Starter) -> Result<(Option<DefinitionId>, Arc<Definition>), CmdError> {
    let found = drawn(doc, s)?;
    let id = match &found {
        Drawn::Held(id, _) => Some(*id),
        Drawn::Here(_) => None,
        Drawn::Iso(_) => catalogue::embedded(doc, s),
    };
    Ok((id, found.shared()))
}

/// The ID of ISO's own symbol `s` in `doc`, embedded as [`definition_for`] does: for bringing the copies of ISO's symbols up to date, whatever
/// the project's standard is.
///
/// # Errors
/// It could not be read.
pub(crate) fn iso_for(doc: &Document, ids: &mut IdAllocator, s: &Starter, ops: &mut Vec<Op>) -> Result<DefinitionId, CmdError> {
    catalogue::embedded(doc, s).map_or_else(|| s.iso_definition().map(|d| embed(ids, d, ops)), Ok)
}

/// The ID of `d` in `ops`, which embed it when they do not yet.
fn embed(ids: &mut IdAllocator, d: &Definition, ops: &mut Vec<Op>) -> DefinitionId {
    let made = ops.iter().find_map(|o| {
        let Op::EmbedDefinition { id, definition } = o else { return None };
        (definition.origin.is_some() && definition.origin == d.origin).then_some(*id)
    });
    if let Some(id) = made {
        return id;
    }
    let id: DefinitionId = ids.fresh();
    ops.push(Op::EmbedDefinition { id, definition: d.clone() });
    id
}

/// Why `library`'s symbol `by` for `s` can't be drawn here.
fn not_open(library: &Library, by: &StandIn, s: &Starter) -> String {
    format!("{} draws `{}` for `{}`, and is not open on this computer. Open it first.", library.name, by.key, s.key)
}

/// Why a project that does not stand on ISO has no symbol for the key of `s`.
#[must_use]
pub fn not_in_the_standard(doc: &Document, s: &Starter) -> String {
    let standard = doc.picked_standard().map_or("The standard", |(_, l)| l.name.as_str());
    format!("{standard} has no symbol `{}`. ISO has one: turn on its symbols in Library ▸ Libraries to use it here.", s.key)
}
