//! A change of a library file by a person: a thing is put in, or takes the place of the one that is there.
//!
//! # Semantics
//! - The file is read, changed and made anew beside itself, checked, and then put in its own place ([`build`](super::build())), all while this
//!   program holds the writer lock. So the file is the old one or the new one, and nobody else's change between the two is lost.
//! - **What does not read is not lost in silence:** a file with something that can't be read is not changed.
//! - Everything that was there stays, word by word.

use std::path::Path;

use super::build::{build_locked, header as header_words, lock};
use super::out::{Folded, Text, first, rows_text};
use super::{LibraryError, LibraryFile};
use crate::contents::{Cells, Contents, Header, Symbol, TerminalType, Version};
use crate::findings::{Findings, Weight};
use crate::lists::{CableType, Listed, Listing};
use crate::source::{self, Folder, HEADER, Opened};
use crate::text;

/// A thing to put in a library; one of the same key gives way to it.
#[derive(Debug, Clone, PartialEq)]
pub enum Put {
    Symbol(Box<Symbol>),
    /// A row of the terminal types, by its cells.
    TerminalType(Cells),
    /// A row of the cable types.
    CableType(Cells),
    /// The title block `key`, as its file writes it.
    TitleBlock {
        key: String,
        text: String,
    },
}

/// A header with nothing under it: what a new library starts as.
struct Empty(String);

impl Folder for Empty {
    fn list(&self, folder: &str) -> std::io::Result<Vec<source::Entry>> {
        let header = source::Entry { name: HEADER.into(), is: source::What::File(self.0.len() as u64) };
        Ok(if folder.is_empty() { vec![header] } else { Vec::new() })
    }

    fn read(&self, file: &str, most: u64) -> std::io::Result<Vec<u8>> {
        let whole = if file == HEADER { Ok(self.0.as_bytes()) } else { Err(std::io::ErrorKind::NotFound.into()) };
        whole.map(|b: &[u8]| b.iter().copied().take(usize::try_from(most).unwrap_or(usize::MAX)).collect())
    }
}

/// The first finding of `read` that is more than a note, as the reason to refuse.
fn sound(read: &Opened) -> Result<(), LibraryError> {
    if read.findings.kept().iter().any(|f| f.weight != Weight::Note) { Err(LibraryError::Refused(first(&read.findings))) } else { Ok(()) }
}

/// Makes the new library file `path` with nothing in it but `header`.
///
/// # Errors
/// Something is there already, the header can't be used, or it can't be written.
pub fn make(path: &Path, header: &Header, writer: &str) -> Result<(), LibraryError> {
    if ecad_store::disk::exists(path) {
        return Err(LibraryError::Refused("there is a file of that name already".into()));
    }
    let from = Empty(text::header(&header_words(header)));
    let read = source::read(&from);
    sound(&read)?;
    super::build(&from, &read, path, writer)
}

/// The text of the list `T` of `now`, with the row `cells` in the place of the one with its key, or behind the others.
fn with_row<T: Listing>(now: &Contents, cells: &Cells) -> String {
    let key = |c: &Cells| c.get("key").map(|w| w.text.clone());
    let mut rows: Vec<&Cells> = T::of(now).iter().map(|r| r.is.cells()).collect();
    match rows.iter_mut().find(|r| key(r) == key(cells)) {
        Some(r) => *r = cells,
        None => rows.push(cells),
    }
    rows_text::<T>(&rows)
}

/// Changes the library file `path`: `change` is given what it holds and says what goes in, and the version it gets.
///
/// # Errors
/// `change` refuses; something in the file can't be read, or what goes in can't be; somebody else is writing it; or it can't be written.
pub fn change<E: From<LibraryError>>(path: &Path, writer: &str, change: impl FnOnce(&Contents) -> Result<(Vec<Put>, Version), E>) -> Result<(), E> {
    let held = lock(path, writer)?;
    let library = LibraryFile::open(path)?;
    let mut from = Folded::of(&library);
    let lost: Findings = std::mem::take(&mut from.findings);
    if !lost.kept().is_empty() {
        return Err(LibraryError::Refused(format!("something in it can't be read and would be lost: {}", first(&lost))).into());
    }
    let now = source::read(&from);
    sound(&now)?;
    let (all, version) = change(&now.contents)?;
    for put in &all {
        match put {
            Put::Symbol(s) => {
                let file = format!("{}.toml", s.about.key);
                from.files.retain(|at, _| !(at.starts_with("symbols/") && at.rsplit('/').next() == Some(file.as_str())));
                let at = format!("symbols/{}/{file}", ecad_model::Word::word(s.about.group));
                from.files.insert(at, Text::Whole(text::symbol(&s.written)));
            }
            Put::TerminalType(cells) => {
                from.files.insert(Listed::TerminalTypes.file().into(), Text::Whole(with_row::<TerminalType>(&now.contents, cells)));
            }
            Put::CableType(cells) => {
                from.files.insert(Listed::CableTypes.file().into(), Text::Whole(with_row::<CableType>(&now.contents, cells)));
            }
            Put::TitleBlock { key, text } => {
                from.files.insert(format!("title_blocks/{key}.toml"), Text::Whole(text.clone()));
            }
        }
    }
    let header = Header { version, ..library.header().clone() };
    from.files.insert(HEADER.into(), Text::Whole(text::header(&header_words(&header))));
    let read = source::read(&from);
    sound(&read)?;
    Ok(build_locked(&held, &from, &read, path, writer)?)
}
