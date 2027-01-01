//! The libraries inside the program: ISO, and the base that it stands on. Each is a library file, made of `library/iso` and `library/base`
//! while this crate is built.
//!
//! # Semantics
//! - The files are made by the Build of `ecad-library` and opened by its [`LibraryFile`], over bytes that are part of the program. Nothing
//!   here knows how a library is written or stored.
//! - Both files are opened when something of one is first wanted. The symbols and each list, such as [`terminal_types`] or [`supplies`], are
//!   read once and kept, the default values are read once, all together ([`values`]), and a symbol is read alone ([`symbol`]).
//! - A list has the rows of ISO first, then those of the base.
//! - A file that does not read gives an error, or an empty list. A test reads all of it, so a built program does not meet that.
//!
//! Excluded: what a symbol is in a project, its identity and keeping it once it is read, and what a default value may be (`ecad-electrical`).

use std::sync::OnceLock;

use ecad_library::contents::{About, Symbol, TerminalType};
use ecad_library::file::{LibraryError, LibraryFile};
use ecad_library::findings::Findings;
use ecad_library::lists::{ChannelPoints, ConnectorFamily, ListedSize, ListedSupply, Scheme};

/// The library files, the nearest layer first.
static BYTES: [&[u8]; 2] = [include_bytes!(concat!(env!("OUT_DIR"), "/iso.ecadlib")), include_bytes!(concat!(env!("OUT_DIR"), "/base.ecadlib"))];

/// The libraries, ISO first and then what it stands on, opened the first time they are asked for.
///
/// # Errors
/// One does not open.
pub fn libraries() -> Result<&'static [LibraryFile], LibraryError> {
    static OPEN: OnceLock<Result<Vec<LibraryFile>, LibraryError>> = OnceLock::new();
    let open = || BYTES.iter().map(|b| LibraryFile::in_program(b)).collect();
    OPEN.get_or_init(open).as_ref().map(Vec::as_slice).map_err(Clone::clone)
}

/// The library of ISO.
///
/// # Errors
/// It does not open.
pub fn library() -> Result<&'static LibraryFile, LibraryError> {
    libraries()?.first().ok_or_else(|| LibraryError::Damaged("it is not there".into()))
}

/// What each symbol says of itself, in the order of the keys, with no drawing. It is read once. What does not read is not in it.
pub fn symbols() -> &'static [About] {
    static LIST: OnceLock<Vec<About>> = OnceLock::new();
    LIST.get_or_init(|| library().and_then(LibraryFile::symbols).map(|(list, _)| list).unwrap_or_default())
}

/// The rows that `read` gives of each library.
fn rows<T>(read: impl Fn(&LibraryFile) -> Result<(Vec<T>, Findings), LibraryError>) -> Vec<T> {
    libraries().unwrap_or_default().iter().flat_map(|l| read(l).map(|(rows, _)| rows).unwrap_or_default()).collect()
}

macro_rules! lists {
    ($($(#[$doc:meta])* $name:ident: $row:ty,)*) => {
        $(
            $(#[$doc])*
            ///
            /// They are read once, and come in the order a list shows them. What does not read is not in it.
            pub fn $name() -> &'static [$row] {
                static LIST: OnceLock<Vec<$row>> = OnceLock::new();
                LIST.get_or_init(|| rows(LibraryFile::$name))
            }
        )*
    };
}

lists! {
    /// The types of terminal.
    terminal_types: TerminalType,
    /// The families of connectors.
    connector_families: ConnectorFamily,
    /// The supplies that are offered.
    supplies: ListedSupply,
    /// The colour schemes of cores.
    core_schemes: Scheme,
    /// The wire sizes that are offered.
    wire_sizes: ListedSize,
    /// The points of a PLC channel, by how it is wired.
    channel_points: ChannelPoints,
}

/// The default values: of each library the name of its file and its text, the nearest layer first. They are read once. What does not read
/// is not in it.
pub fn values() -> Vec<(&'static str, &'static str)> {
    static TEXTS: OnceLock<Vec<String>> = OnceLock::new();
    let read = |l: &LibraryFile| l.defaults().map(|(text, _)| text).unwrap_or_default();
    let texts = TEXTS.get_or_init(|| libraries().unwrap_or_default().iter().map(read).collect());
    ["library/iso/defaults.toml", "library/base/defaults.toml"].into_iter().zip(texts.iter().map(String::as_str)).collect()
}

/// The symbol `key`, whole, read each time it is asked for; `None` when the library has none.
///
/// # Errors
/// It does not read.
pub fn symbol(key: &str) -> Result<Option<Symbol>, LibraryError> {
    library()?.symbol(key)
}
