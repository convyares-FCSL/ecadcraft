//! The libraries a new project starts with: ISO, and the base it stands on, each with the project's own copy of it. And where a thing that is
//! copied when it is first used came from.
//!
//! # Semantics
//! - They are taken from the libraries inside the program (`ecad-iso`) in a project's first step, so the project says for itself what its
//!   drawing was made by. A project made from another one keeps that one's.
//! - A company's standard made in a project stands on the standard that is picked there, and is a library of the project with no file.
//! - A copy taken of a thing (a terminal type, a ready-made report) says its library, its key there and its hash as it was taken. That it was
//!   **edited here** is worked out from the hash it has now ([`style_edited`], [`report_edited`]) and stored nowhere.
//!
//! Excluded: what a library of a project is ([`ecad_model::objects::library`]), and the values themselves (`library/`).

pub mod commands;
pub mod says;

use std::collections::BTreeSet;

use ecad_library::Joins;
use ecad_library::contents::{Contents, Header};
use ecad_library::file::{LibraryError, LibraryFile};
use ecad_model::naming::text::Text;
use ecad_model::objects::library::LibraryOrigin;
use ecad_model::objects::report::{Report, ready_made, shipped_key};
use ecad_model::objects::styles::{StyleBody, StyleRecord};
use ecad_model::registry::data::Registry;
use ecad_model::{ContentHash, Document, LayerCopy, Library, LibraryGroup, LibraryId, Op, ReportId, StandIn, StyleCatalogue, StyleRef};

use crate::error::CmdError;
use crate::symbols::taken;

fn refused(e: impl std::fmt::Display) -> CmdError {
    CmdError::refused(format!("The libraries of the program can't be read: {e}."))
}

/// ISO and what it stands on, the nearest first, as a project takes them.
///
/// # Errors
/// A library inside the program does not read.
pub fn of_program(registry: &Registry) -> Result<Vec<(LibraryId, Library)>, CmdError> {
    let files = ecad_iso::libraries().map_err(refused)?;
    let copies = registry.copies().map_err(refused)?;
    if files.len() != copies.len() {
        return Err(refused("one has no values"));
    }
    files.iter().zip(copies).map(|(file, copy)| taken(file, copy)).collect()
}

/// `file` as a library of a project, with its `copy`.
fn taken(file: &LibraryFile, mut copy: LayerCopy) -> Result<(LibraryId, Library), CmdError> {
    copy.lists = file.copied_lists().map_err(|e: LibraryError| refused(e))?;
    for (frame, block) in file.title_blocks().map_err(refused)? {
        let of = copy.styles.entry(StyleCatalogue::Frame).or_default();
        let record = of.entry(StyleRef::Builtin(frame)).or_insert_with(|| StyleRecord::empty(StyleCatalogue::Frame));
        if let StyleBody::Frame(f) = &mut record.body {
            f.title_block = Some(block);
        }
    }
    of_header(file.header(), copy)
}

/// The library that `h` is the header of, with a project's `copy` of it.
fn of_header(h: &Header, copy: LayerCopy) -> Result<(LibraryId, Library), CmdError> {
    let library = Library {
        name: h.name.parse().map_err(refused)?,
        short: Some(Text::new(&h.short).map_err(refused)?),
        version: Some(Text::new(&h.version.to_string()).map_err(refused)?),
        stands_on: h.stands_on,
        off: Default::default(),
        copy: Some(copy),
    };
    Ok((h.id, library))
}

/// The library that `contents` has, checked, as a layer of a project's standard: what acts without being picked, and which of its symbols
/// take the place of one below: those that are a device or part of one. A contact of a library has the numbers it is drawn with, so it takes
/// no place of one that is numbered on, and a terminal can't be placed from a library yet. The letter of a symbol that has the key of a
/// built-in one is the standard's letter for it.
///
/// # Errors
/// It has no header, or one that a project can't keep.
pub fn layer(registry: &Registry, contents: &Contents) -> Result<(LibraryId, Library), CmdError> {
    let bad = |e: String| CmdError::refused(format!("This library can't be a standard: {e}."));
    let h = contents.header.as_ref().ok_or_else(|| bad("it has no header".into()))?;
    let mut copy = registry.copy_of("defaults.toml", &contents.defaults_text()).map_err(|e| bad(e.to_string()))?;
    copy.lists = contents.copied_lists();
    for about in contents.symbols.iter().map(|s| &s.is.about).filter(|a| !a.letter.is_empty()) {
        let entry = crate::symbols::catalogue::by_key(&about.key).and_then(|s| crate::defaults::symbols::prefix_entry(s.key));
        if let Some(e) = entry {
            copy.values.entry(e.key.to_string()).or_insert_with(|| about.letter.clone());
        }
    }
    for s in contents.symbols.iter().filter(|s| matches!(s.is.about.joins, Joins::Device | Joins::Part)) {
        let about = &s.is.about;
        // One with the key of a built-in symbol is that symbol of this standard, where it stands on no other that has one.
        let built_in = || crate::symbols::catalogue::by_key(&about.key).map(|_| &about.key);
        let Some(below) = about.replaces.as_ref().or_else(built_in) else { continue };
        let key = |text: &str| Text::new(text).map_err(|e| bad(e.to_string()));
        copy.replaces.insert(key(below)?, StandIn { key: key(&about.key)?, symbol: taken::identity(h.id, about.number) });
    }
    of_header(h, copy)
}

/// The ops that give a project the libraries `of`, the nearest first, and pick the first as its standard. One that it has stays as it is.
pub fn taking(doc: &Document, of: &[(LibraryId, Library)]) -> Vec<Op> {
    let missing = of.iter().rev().filter(|(id, _)| !doc.libraries().contains_key(id));
    let mut ops: Vec<Op> = missing.map(|(id, l)| Op::SetLibrary { id: *id, before: None, after: Some(Box::new(l.clone())) }).collect();
    if let Some((id, _)) = of.first().filter(|(id, _)| doc.standard() != Some(*id)) {
        ops.push(Op::SetStandard { before: doc.standard(), after: Some(*id) });
    }
    ops
}

/// The ops that pick the first of `layers` as the project's standard, with what it stands on behind it, the nearest first.
///
/// A layer that the project has already stays as it is: its values change by an update alone. The project's own layer stays on top, and
/// stands on the one that is picked. A library that is no layer any more goes, unless something in the project came from it: then it stays
/// as one that things were picked from, without its values.
pub fn picking(doc: &Document, layers: &[(LibraryId, Library)]) -> Vec<Op> {
    let Some((picked, _)) = layers.first() else { return Vec::new() };
    let own = doc.company_library();
    let mut ops = Vec::new();
    let mut set = |id: LibraryId, after: Option<Library>| {
        let before = doc.libraries().get(&id);
        if before != after.as_ref() {
            ops.push(Op::SetLibrary { id, before: before.cloned().map(Box::new), after: after.map(Box::new) });
        }
    };
    for (id, l) in layers.iter().rev() {
        if doc.libraries().get(id).is_none_or(|has| has.copy.is_none()) {
            set(*id, Some(l.clone()));
        }
    }
    if let Some((id, l)) = own {
        set(id, Some(Library { stands_on: Some(*picked), ..l.clone() }));
    }
    let stays = |id: &LibraryId| layers.iter().any(|(l, _)| l == id) || own.is_some_and(|(own, _)| own == *id);
    ops.extend(leaving(doc, stays));
    let after = own.map_or(*picked, |(id, _)| id);
    if doc.standard() != Some(after) {
        ops.push(Op::SetStandard { before: doc.standard(), after: Some(after) });
    }
    ops
}

/// The ops for each layer of `doc` that does not stay one: it goes, unless something in the project came from it.
pub(crate) fn leaving(doc: &Document, stays: impl Fn(&LibraryId) -> bool) -> Vec<Op> {
    let origins = came_from(doc);
    let gone = doc.libraries().iter().filter(|(id, l)| l.copy.is_some() && !stays(id));
    let op = |(id, l): (&LibraryId, &Library)| {
        let after = origins.contains(id).then(|| Box::new(Library { copy: None, off: Default::default(), ..l.clone() }));
        Op::SetLibrary { id: *id, before: Some(Box::new(l.clone())), after }
    };
    gone.map(op).collect()
}

/// The libraries that a symbol, a type or a report of the project came from.
fn came_from(doc: &Document) -> BTreeSet<LibraryId> {
    let symbols = doc.definitions().values().flat_map(|d| [&d.origin, &d.derived_from]).flatten().map(|o| o.library);
    let styles = doc.styles().values().flat_map(|of| of.values()).filter_map(|r| r.origin.as_ref());
    let reports = doc.reports().values().filter_map(|r| r.origin.as_ref());
    symbols.chain(styles.chain(reports).map(|o| o.library)).collect()
}

/// The op that lets `group` of the layer `id` count in the project, or not; `None` when it is so already.
///
/// # Errors
/// The project's standard has no such layer, or it is the lowest, which gives the last answer.
pub fn counting(doc: &Document, id: LibraryId, group: LibraryGroup, on: bool) -> Result<Option<Op>, CmdError> {
    let found = doc.standard_layers().find(|(l, _)| *l == id);
    let Some((_, l)) = found else { return Err(CmdError::refused("That library is no layer of this project's standard.")) };
    if l.stands_on.is_none() {
        return Err(CmdError::refused(format!("{} gives the last answer, so nothing of it can be turned off.", l.name)));
    }
    let mut after = l.clone();
    let changed = if on { after.off.remove(&group) } else { after.off.insert(group) };
    Ok(changed.then(|| Op::SetLibrary { id, before: Some(Box::new(l.clone())), after: Some(Box::new(after)) }))
}

/// The hash of a copy, which is to have no origin in it. `None` is not reachable: everything a copy says can be written.
fn hash_of(copy: &impl serde::Serialize) -> Option<ContentHash> {
    ecad_file::record::content_hash(copy).ok()
}

/// The hash of a style record without its origin.
fn hash_of_style(r: &StyleRecord) -> Option<ContentHash> {
    hash_of(&StyleRecord { origin: None, ..r.clone() })
}

/// `record` as it is taken: `key` of `library`.
pub(crate) fn style_from(library: LibraryId, key: &str, record: StyleRecord) -> Option<StyleRecord> {
    let origin = LibraryOrigin { library, key: Text::new(key).ok()?, hash: hash_of_style(&record)? };
    Some(StyleRecord { origin: Some(origin), ..record })
}

/// Whether a style record that came from a library was edited in the project; `None` for one made in the project.
pub fn style_edited(r: &StyleRecord) -> Option<bool> {
    r.origin.as_ref().map(|o| hash_of_style(r) != Some(o.hash))
}

/// Where the ready-made report `id` comes from; `None` for a report of the project's own.
pub(crate) fn origin_of_report(id: ReportId) -> Option<LibraryOrigin> {
    let hash = hash_of(&ready_made(id)?)?;
    Some(LibraryOrigin { library: ecad_library::BASE, key: Text::new(shipped_key(id)?).ok()?, hash })
}

/// Whether a report that came from a library was edited in the project; `None` for one made in the project.
pub fn report_edited(r: &Report) -> Option<bool> {
    r.origin.as_ref().map(|o| hash_of(&Report { origin: None, ..r.clone() }) != Some(o.hash))
}
