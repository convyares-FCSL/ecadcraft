//! The rows of a library file as they are stored, and each of them readable: for whoever looks into one.

use ecad_file::StoreError;
use ecad_file::container::{Holds, META_TABLE, Rows, TableStat};
use serde_json::{Value, json};

use super::{LIST, LibraryError, THINGS, VALUES, hashed, unpacked};

/// The tables of a library that are keyed by a text, in the order they are shown; `assets` comes after them.
const TABLES: [(&str, ecad_file::container::TextTable); 4] = [("meta", META_TABLE), ("list", LIST), ("things", THINGS), ("values", VALUES)];

/// A library file looked at row by row.
#[derive(Clone, Copy)]
pub struct Shown<'r>(&'r Rows);

impl<'r> Shown<'r> {
    /// The names of its tables.
    pub const NAMES: [&'static str; 5] = ["meta", "list", "things", "values", "assets"];

    /// `None` when `rows` are not those of a library.
    pub fn of(rows: &'r Rows) -> Option<Self> {
        let format = rows.meta_json("format").ok().flatten();
        let is_one = format.as_ref().and_then(Value::as_str) == Some(Holds::Library.word()) && rows.text_stat(LIST).is_ok();
        is_one.then_some(Self(rows))
    }

    /// The row count and size of each table.
    ///
    /// # Errors
    /// The file can't be read.
    pub fn stats(&self) -> Result<Vec<TableStat>, StoreError> {
        let assets = std::iter::once_with(|| self.0.asset_stat());
        TABLES.iter().map(|(_, t)| self.0.text_stat(*t)).chain(assets).collect()
    }

    /// Every row as (table, key, stored value).
    ///
    /// # Errors
    /// The file can't be read, or `each` failed.
    pub fn raw_rows(&self, mut each: impl FnMut(&'static str, &[u8], &[u8]) -> Result<(), StoreError>) -> Result<(), StoreError> {
        for (name, table) in TABLES {
            self.0.text_rows(table, &mut |k, v| each(name, k.as_bytes(), v))?;
        }
        self.0.asset_rows(&mut |k, v| each("assets", k, v))
    }

    /// The compression flag of a row of `list`, `things` or `values`; `None` for another table.
    pub fn flag(table: &str, value: &[u8]) -> Option<u8> {
        match table {
            "things" => value.first().copied(),
            "list" | "values" => value.get(32).copied(),
            _ => None,
        }
    }

    /// What such a row says, with the hash it starts with; `None` for another table.
    ///
    /// # Errors
    /// It does not read.
    pub fn readable(table: &str, value: &[u8]) -> Option<Result<Value, LibraryError>> {
        let hashed = || {
            let (hash, rest) = hashed(value)?;
            Ok(json!({"hash": hash.hex(), "says": unpacked::<Value>(rest)?}))
        };
        let read = match table {
            "things" => unpacked::<Value>(value),
            "list" | "values" => hashed(),
            _ => return None,
        };
        Some(read)
    }
}
