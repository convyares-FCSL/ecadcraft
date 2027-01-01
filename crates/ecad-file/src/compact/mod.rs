//! The project file's own compact form: a value as bytes, with every name and every session of IDs written once.
//!
//! # Semantics
//! - A value is what JSON can say: nothing, true, false, a number, text, a list, or an object of named values. Whatever
//!   serde writes as JSON is written here and reads back the same, and any value reads as JSON with only its bytes and the
//!   names before it ([`read`] into a `serde_json::Value`): an object's fields keep their names.
//! - Each value starts with one byte: its **kind** in the low four bits ([`kind`]) and a number `n` in the high four. An
//!   `n` of 15 says that 15 less than the number follows, seven bits to a byte, the lowest first, the top bit set on all but
//!   the last.
//! - **Names.** An object's keys and the words of its types are numbered in the order they are first used. The first use
//!   carries the name with its number, each later one only the number. **Sessions** of IDs ([`ids`]) are numbered the same
//!   way. What is known before a value ([`Names`]) is given by its reader and its writer: a step goes on from the names of
//!   the steps before it, a snapshot chunk starts with none. A new name in a [`Once`] stays text.
//! - **Damaged and hostile bytes** give an error: every length is checked against the bytes that are there, the nesting and
//!   the text that names stand for are capped, and nothing is taken for a count before its items are read.
//!
//! Excludes what the values mean ([`crate::record`], [`crate::chunks`]) and where the names of the steps are kept
//! ([`crate::store::Reader::names`]).

pub mod ids;
mod names;
mod read;
mod write;

pub use names::{Carried, Names, NewName};
pub use read::{carried, first_value, read};
pub use write::{Once, write};

/// The kinds of value, in the low four bits of its first byte.
pub mod kind {
    /// Nothing (`null`).
    pub const NULL: u8 = 0;
    pub const FALSE: u8 = 1;
    pub const TRUE: u8 = 2;
    /// The whole number `n`.
    pub const WHOLE: u8 = 3;
    /// The whole number `-1 - n`.
    pub const BELOW: u8 = 4;
    /// `n` thousandths.
    pub const MILLI: u8 = 5;
    /// `-n` thousandths.
    pub const MILLI_BELOW: u8 = 6;
    /// A number as an IEEE 754 double: 8 bytes, little endian.
    pub const DOUBLE: u8 = 7;
    /// Text of `n` bytes, UTF-8.
    pub const TEXT: u8 = 8;
    /// The name with number `n`.
    pub const NAME: u8 = 9;
    /// The name with number `n`, used for the first time: its length (1 byte) and its text.
    pub const NEW_NAME: u8 = 10;
    /// An ID of session `n`: how far its count is from the count of the ID before it in the value, the sign in the lowest bit.
    pub const ID: u8 = 11;
    /// As [`ID`], of a session used for the first time: its number (8 bytes, little endian) comes first.
    pub const NEW_ID: u8 = 12;
    /// An ID that no session made, or the first one of a session not known yet: 16 bytes, big endian.
    pub const WHOLE_ID: u8 = 13;
    /// A list of `n` values.
    pub const LIST: u8 = 14;
    /// An object of `n` keys, each before its value.
    pub const OBJECT: u8 = 15;
}

/// The most bytes of a name: longer text is written out wherever it stands.
pub const MAX_NAME: usize = 60;
/// The deepest nesting of lists and objects read.
pub const MAX_NESTING: usize = 128;
/// The largest whole number a double holds exactly, with every one below it.
const MAX_EXACT: f64 = 9_007_199_254_740_991.0;

/// Why bytes are not a value, or a value cannot be written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct CompactError(pub(crate) String);

impl CompactError {
    fn new(what: impl Into<String>) -> Self {
        Self(what.into())
    }

    fn ended() -> Self {
        Self::new("it ends in the middle of a value")
    }
}

impl serde::ser::Error for CompactError {
    fn custom<T: std::fmt::Display>(m: T) -> Self {
        Self(m.to_string())
    }
}

impl serde::de::Error for CompactError {
    fn custom<T: std::fmt::Display>(m: T) -> Self {
        Self(m.to_string())
    }
}
