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

use ecad_library::file::{LibraryError, LibraryFile};
use ecad_model::naming::text::Text;
use ecad_model::objects::library::LibraryOrigin;
use ecad_model::objects::report::{Report, ready_made, shipped_key};
use ecad_model::objects::styles::{StyleBody, StyleRecord};
use ecad_model::registry::data::Registry;
use ecad_model::{ContentHash, Document, LayerCopy, Library, LibraryId, Op, ReportId, StyleCatalogue, StyleRef};

use crate::error::CmdError;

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
    let h = file.header();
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

/// The ops that give a project the libraries `of`, the nearest first, and pick the first as its standard. One that it has stays as it is.
pub fn taking(doc: &Document, of: &[(LibraryId, Library)]) -> Vec<Op> {
    let missing = of.iter().rev().filter(|(id, _)| !doc.libraries().contains_key(id));
    let mut ops: Vec<Op> = missing.map(|(id, l)| Op::SetLibrary { id: *id, before: None, after: Some(Box::new(l.clone())) }).collect();
    if let Some((id, _)) = of.first().filter(|(id, _)| doc.standard() != Some(*id)) {
        ops.push(Op::SetStandard { before: doc.standard(), after: Some(*id) });
    }
    ops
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
