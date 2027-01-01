//! Libraries: the built-in one, from the text files under `library/`, and the reader and checker of any other library's source folder,
//! and the library file.
//!
//! # Semantics
//! - **A source folder** is text that people write and keep in git. [`source::read`] turns one into its [`contents::Contents`], and
//!   [`check`] finds what does not fit together in the contents of one or more. The checker knows nothing of folders and files, so what
//!   comes from a library file is checked the same way.
//! - **A library file** ([`mod@file`]) is made from a source folder, read whole or one thing at a time, and written out as text again.
//! - Nothing of that runs when the program starts. It runs when somebody asks.
//! - `library/iso/library.toml` says who the library is. `library/iso/symbols/<group>/<key>.toml` is one symbol, all lengths in
//!   millimetres on paper. How a file is written is in `library/README.md`.
//! - The table [`ISO`] is made while the crate is built: a word that is not known at the top of a file, a key or a number used twice, or a
//!   file not named after its key stops the build with the file's name. Listing the symbols reads nothing.
//! - A drawing is read when it is asked for ([`Symbol::definition`]). It carries no origin: whoever embeds it gives it one with its hash.
//! - The tag letters stand in the symbols' files only; [`LETTERS`] gives them to the defaults registry.
//! - The words of a symbol's file and of a header are listed once, in `rules.rs`, for the build and for the reader.
//!
//! Excluded: reading a folder on the disk (a [`source::Folder`] is handed in), the rules for symbols (what is valid, placing, copying, the
//! symbol builder), and the container and the content hash (`ecad-file`).

mod check;
pub mod contents;
pub mod file;
pub mod findings;
mod read;
mod records;
mod rules;
pub mod source;
mod table;
mod text;
pub mod units;

pub use check::{With, check};
pub use read::ReadError;
pub use rules::Joins;
pub use table::MAX_ROWS;

use ecad_model::objects::devices::PoleKind;
use ecad_model::{Definition, SymbolFamily};

/// A library and its symbols, in the order of their files.
#[derive(Debug)]
pub struct Library {
    /// The word people and other libraries call it by.
    pub short: &'static str,
    pub name: &'static str,
    /// Its own for good: a project finds a symbol by it and the symbol's number.
    pub id: u128,
    pub version: &'static str,
    pub symbols: &'static [Symbol],
}

/// What the file of a symbol says of it, but for its drawing, which is read when it is asked for.
#[derive(Debug)]
pub struct Symbol {
    pub key: &'static str,
    /// Its own in its library for good.
    pub number: u32,
    pub version: u64,
    pub name: &'static str,
    /// Words that also find it.
    pub search: &'static [&'static str],
    pub group: SymbolFamily,
    /// What its tag starts with; empty for one with no tag.
    pub letter: &'static str,
    pub joins: Joins,
    /// The contacts it draws, in order, and whether each is a power pole.
    pub poles: &'static [(PoleKind, bool)],
    pub unwired: Unwired,
    /// Its file, from the top of the repository.
    pub file: &'static str,
    text: &'static str,
}

/// The points that may stay without a wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unwired {
    None,
    All,
    /// All but these.
    AllBut(&'static [&'static str]),
}

impl Symbol {
    /// Its definition, read from its file, with no origin.
    ///
    /// # Errors
    /// The file does not read: which, where and why. A test reads every one, so a built program does not meet it.
    pub fn definition(&self) -> Result<Definition, ReadError> {
        read::definition(self.file, self.text)
    }
}

include!(concat!(env!("OUT_DIR"), "/iso.rs"));
