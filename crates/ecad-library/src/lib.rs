//! The built-in libraries: the text files under `library/`, one for each symbol, with what is said of each and the reader that makes a
//! [`Definition`] of one.
//!
//! # Semantics
//! - `library/iso/library.toml` says who the library is. `library/iso/symbols/<group>/<key>.toml` is one symbol, all lengths in
//!   millimetres on paper. How a file is written is in `library/README.md`.
//! - The table [`ISO`] is made while the crate is built: a word that is not known at the top of a file, a key or a number used twice, or a
//!   file not named after its key stops the build with the file's name. Listing the symbols reads nothing.
//! - A drawing is read when it is asked for ([`Symbol::definition`]). It carries no origin: whoever embeds it gives it one with its hash.
//! - The tag letters stand in the symbols' files only; [`LETTERS`] gives them to the defaults registry.
//!
//! Excluded: the rules for symbols (what is valid, placing, copying, the symbol builder), and the content hash (`ecad-file`).

mod read;

pub use read::ReadError;

use ecad_model::objects::devices::PoleKind;
use ecad_model::{Definition, SymbolFamily};

/// A library and its symbols, in the order of their files.
#[derive(Debug)]
pub struct Library {
    pub key: &'static str,
    pub name: &'static str,
    /// Its own for good: a project finds a symbol by it and the symbol's number.
    pub id: u128,
    pub version: u64,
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

/// How a symbol joins a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joins {
    /// It is the one main symbol of its device.
    Device,
    /// It stands beside other symbols of its device.
    Part,
    /// A contact that closes, numbered on from the others.
    Closes,
    /// A contact that opens, numbered on from the others.
    Opens,
    ChangesOver,
    /// A terminal of a strip.
    Terminal,
    /// A supply, common or shield of a PLC slot.
    SlotTerminal,
    ChannelDi,
    ChannelDq,
    ChannelAi,
    ChannelAo,
    ChannelRtd,
    ChannelThermocouple,
    ChannelIol,
    /// It is never part of a device: a reference arrow.
    Nothing,
    /// The socket half of a connector, or one pin of it.
    Socket,
    /// The plug half of a connector, or one pin of it.
    Plug,
    /// One pin of both halves.
    BothHalves,
    /// A mark on a cable's cores.
    Cable,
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
