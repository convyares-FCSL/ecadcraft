//! The libraries a new project starts with: ISO, and the base it stands on, each with the project's own copy of it.
//!
//! # Semantics
//! - They are taken from the libraries inside the program (`ecad-iso`) in a project's first step, so the project says for itself what its
//!   drawing was made by. A project made from another one keeps that one's.
//! - A company's standard made in a project stands on the standard that is picked there, and is a library of the project with no file.
//!
//! Excluded: what a library of a project is ([`ecad_model::objects::library`]), and the values themselves (`library/`).

use ecad_library::file::{LibraryError, LibraryFile};
use ecad_model::naming::text::Text;
use ecad_model::objects::styles::{StyleBody, StyleRecord};
use ecad_model::registry::data::Registry;
use ecad_model::{Document, LayerCopy, Library, LibraryId, Op, StyleCatalogue, StyleRef};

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
