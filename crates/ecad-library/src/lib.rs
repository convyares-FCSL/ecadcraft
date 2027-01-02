//! Libraries: the reader and checker of a library's source folder, and the library file.
//!
//! # Semantics
//! - **A source folder** is text that people write and keep in git. [`source::read`] turns one into its [`contents::Contents`], and
//!   [`check`] finds what does not fit together in the contents of one or more. The checker knows nothing of folders and files, so what
//!   comes from a library file is checked the same way. How a file is written is in `library/README.md`.
//! - **A library file** ([`mod@file`]) is made from a source folder, read whole or one thing at a time, and written out as text again. Its
//!   bytes may be a file, or part of a program.
//! - The ISO library is one like any other: `ecad-iso` has it made of `library/iso` by the same code. Here it is known by its ID alone ([`ISO`]).
//! - A symbol carries no origin: whoever embeds it gives it one with its hash.
//! - The words of a symbol's file and of a header are listed once, in `rules.rs`.
//!
//! Excluded: the libraries the program comes with (`ecad-iso`), the rules for symbols (what is valid, placing, copying, the symbol builder),
//! and the container and the content hash (`ecad-file`).

mod check;
pub mod contents;
pub mod disk;
pub mod file;
pub mod findings;
pub mod lists;
mod read;
mod records;
mod rules;
pub mod source;
mod table;
mod text;
pub mod units;
mod write;

pub use check::{NO_REGISTRY, With, check};
pub use rules::Joins;
pub use table::MAX_ROWS;

/// The ID of the ISO library, its own for good: a project finds the symbols it has from there by it.
pub const ISO: ecad_model::LibraryId = ecad_model::LibraryId(0x0000_ecad_0018_5ea1_0000_0000_0000_0001);

/// The ID of the base library, which every standard stands on.
pub const BASE: ecad_model::LibraryId = ecad_model::LibraryId(0x0000_ecad_0018_5ea1_0000_0000_0000_0002);
