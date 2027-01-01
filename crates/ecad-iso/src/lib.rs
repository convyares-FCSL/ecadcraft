//! The ISO library inside the program: one library file, made of `library/iso` while this crate is built.
//!
//! # Semantics
//! - The file is made by the Build of `ecad-library` and opened by its [`LibraryFile`], over bytes that are part of the program. Nothing
//!   here knows how a library is written or stored.
//! - Nothing is read when the program starts. The file is opened when something of it is first wanted, its symbols are listed once and the
//!   list is kept ([`symbols`]), and a symbol is read alone ([`symbol`]).
//! - A file that does not read gives an error, or an empty list. A test reads all of it, so a built program does not meet that.
//!
//! Excluded: what a symbol is in a project, its identity and keeping it once it is read (`ecad-electrical`).

use std::sync::OnceLock;

use ecad_library::contents::{About, Symbol};
use ecad_library::file::{LibraryError, LibraryFile};

/// The library file.
static BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/iso.ecadlib"));

/// The library, opened the first time it is asked for.
///
/// # Errors
/// It does not open.
pub fn library() -> Result<&'static LibraryFile, LibraryError> {
    static OPEN: OnceLock<Result<LibraryFile, LibraryError>> = OnceLock::new();
    OPEN.get_or_init(|| LibraryFile::in_program(BYTES)).as_ref().map_err(Clone::clone)
}

/// What each symbol says of itself, in the order of the keys, with no drawing. It is read once. What does not read is not in it.
pub fn symbols() -> &'static [About] {
    static LIST: OnceLock<Vec<About>> = OnceLock::new();
    LIST.get_or_init(|| library().and_then(LibraryFile::symbols).map(|(list, _)| list).unwrap_or_default())
}

/// The symbol `key`, whole, read each time it is asked for; `None` when the library has none.
///
/// # Errors
/// It does not read.
pub fn symbol(key: &str) -> Result<Option<Symbol>, LibraryError> {
    library()?.symbol(key)
}
