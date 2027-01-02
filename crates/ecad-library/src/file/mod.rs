//! A library as one file (`.ecadlib`).
//!
//! # Semantics
//! - It is a database as a project file is, with tables of its own: `meta` with the header, `list` with what a list shows and a search
//!   reads, `things` with the rest of each thing, `values` with the default values, and `assets` with pictures and data sheets. It has no
//!   history. What it shares with a project file is `ecad-file`'s ([`ecad_file::container`]).
//! - A key is a kind and a name: `symbol/coil`, `part/example works/ex-b106`. **One thing is read alone:** its row in `list`, and its row
//!   in `things` where it has more to say. Nothing stands in both, and a list reads no row of `things`.
//! - Each row of `list` and of `values` starts with the hash of the whole thing and its key, over their canonical form. It is checked whenever the
//!   thing is read, so a thing that was damaged is never taken for a sound one.
//! - A thing is kept as its source says it, word by word and with its units. It is read by the reader of a source folder, from the text
//!   that Write out would give ([`text`](crate::text)): one reader, one checker, one list of words.
//! - [`LibraryFile::read`] reads all of it for the checker. What is damaged is left out and named.
//! - The bytes may be a file, or part of the program ([`LibraryFile::in_program`]).
//!
//! Excluded: how a whole library file is made ([`build`](fn@build)), and the text of its source folder ([`LibraryFile::write_out`]).

mod build;
mod change;
mod copy;
mod out;
mod show;

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ecad_file::compact::{self, Names};
use ecad_file::container::{self, Holds, Rows, TextTable};
use ecad_file::{FileError, OpenError, StoreError, asset_hash, content_hash, pack};
use ecad_model::ContentHash;
use ecad_store::db::Database;
use toml::de::{DeTable, DeValue};
use toml::{Spanned, Table, Value};

use crate::contents::{About, Cells, Header, Number, Part, PartTerminal, Symbol, TerminalType, Written};
use crate::findings::Findings;
use crate::lists::{
    self, CableType, ChannelPoints, Colour, ConnectorFamily, Listed, ListedSize, ListedSupply, Listing, Paper, Potential, Scheme, WireType,
};
use crate::source::{self, HEADER, MAX_ALL, Opened};
use crate::{records, table, text, units};

pub use build::build;
pub use change::{Put, change, make};
pub use copy::{copied_channel_points, copied_schemes};
pub use show::Shown;

/// The ending of a library file.
pub const ENDING: &str = "ecadlib";
/// The version of the records (`meta.schema_version`), apart from that of a project's.
pub const VERSION: u64 = 1;

const LIST: TextTable = TextTable::new("list");
const THINGS: TextTable = TextTable::new("things");
const VALUES: TextTable = TextTable::new("values");

/// The field of a part's row that has its terminals.
const TERMINALS: &str = "terminals";

/// Why a library file was not opened, read or written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LibraryError {
    /// It is something else, or in a version this program does not know.
    #[error("{0}")]
    Refused(String),
    #[error("it is damaged: {0}")]
    Damaged(String),
    /// The disk, or another program that has the file.
    #[error("{0}")]
    Store(StoreError),
}

impl From<StoreError> for LibraryError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::Damaged(e) | StoreError::Halted(e) => LibraryError::Damaged(e),
            e => LibraryError::Store(e),
        }
    }
}

impl From<FileError> for LibraryError {
    fn from(e: FileError) -> Self {
        LibraryError::Damaged(e.to_string())
    }
}

/// What a thing is: the first word of its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Symbol,
    /// A row of a list.
    Row(Listed),
    Part,
    /// The terminals of a part that is not in the library.
    PartTerminals,
    /// A file that no fields are agreed for yet, as it was read.
    File,
    Picture,
}

impl Kind {
    const OTHERS: [Kind; 5] = [Kind::Symbol, Kind::Part, Kind::PartTerminals, Kind::File, Kind::Picture];

    fn word(self) -> &'static str {
        match self {
            Kind::Symbol => "symbol",
            Kind::Row(list) => list.word(),
            Kind::Part => "part",
            Kind::PartTerminals => "part_terminals",
            Kind::File => "file",
            Kind::Picture => "picture",
        }
    }

    fn key(self, name: &str) -> String {
        format!("{}/{name}", self.word())
    }

    /// The kind and the name of `key`.
    fn of(key: &str) -> Option<(Kind, &str)> {
        let (word, name) = key.split_once('/')?;
        Kind::OTHERS.into_iter().chain(Listed::ALL.map(Kind::Row)).find(|k| k.word() == word).map(|k| (k, name))
    }
}

/// The name of a part in its key: its manufacturer and number as they are compared, and its description where no manufacturer tells it
/// from another.
fn part_name(number: &Number, description: &str) -> String {
    let plain = |t: &str| t.replace('%', "%25").replace('/', "%2f");
    let [manufacturer, own] = number.texts().map(plain);
    let more = if description.is_empty() { String::new() } else { format!("/{}", plain(description)) };
    format!("{manufacturer}/{own}{more}")
}

/// Cells as they are stored: the text, or the text and its unit.
fn stored(cells: &Cells) -> Table {
    let one = |w: &Written| match w.unit {
        None => Value::String(w.text.clone()),
        Some(u) => Value::Array(vec![Value::String(w.text.clone()), Value::String(u.written.into())]),
    };
    cells.iter().map(|(k, w)| (k.clone(), one(w))).collect()
}

/// The cells `t` stores, but for the field `but`.
fn cells(t: &Table, but: &str) -> Result<Cells, LibraryError> {
    let one = |v: &Value| match v {
        Value::String(text) => Some(Written { text: text.clone(), unit: None }),
        Value::Array(a) => match a.as_slice() {
            [Value::String(text), Value::String(unit)] => Some(Written { text: text.clone(), unit: Some(units::known(unit)?) }),
            _ => None,
        },
        _ => None,
    };
    let read = t.iter().filter(|(k, _)| *k != but).map(|(k, v)| {
        let cell = one(v).ok_or_else(|| LibraryError::Damaged(format!("`{}` is no value", crate::rules::clip(k))))?;
        Ok((k.clone(), cell))
    });
    read.collect()
}

/// The terminals a row of `things` has, each with the manufacturer and the number of `part` where it says no other.
fn terminals(t: &Table, part: &Cells) -> Result<Vec<Cells>, LibraryError> {
    let Some(list) = t.get(TERMINALS) else { return Ok(Vec::new()) };
    let odd = || LibraryError::Damaged("its terminals are no list".into());
    let mut out = Vec::new();
    for one in list.as_array().ok_or_else(odd)? {
        let mut own = cells(one.as_table().ok_or_else(odd)?, "")?;
        for word in WHOSE {
            if let Some(cell) = part.get(word) {
                own.entry(word.to_string()).or_insert_with(|| cell.clone());
            }
        }
        out.push(own);
    }
    Ok(out)
}

/// The cells that say which part a terminal is of.
const WHOSE: [&str; 2] = ["manufacturer", "manufacturer_part_no"];

fn packed(t: &Table) -> Result<Vec<u8>, LibraryError> {
    let bytes = compact::write(t, &mut Names::default(), 0).map_err(|e| LibraryError::Refused(e.to_string()))?;
    Ok(pack::row(&bytes))
}

fn unpacked<T: serde::de::DeserializeOwned>(row: &[u8]) -> Result<T, LibraryError> {
    compact::read(&pack::unpack_row(row)?, &Names::default()).map_err(|e| LibraryError::Damaged(e.to_string()))
}

/// The hash a row of `list` or `values` starts with, and the row after it.
fn hashed(row: &[u8]) -> Result<(ContentHash, &[u8]), LibraryError> {
    let (hash, rest) = row.split_first_chunk::<32>().ok_or_else(|| LibraryError::Damaged("a row is too short".into()))?;
    Ok((ContentHash(*hash), rest))
}

/// What the key of a default value starts with where things and values stand together.
const VALUE: &str = "value/";

/// The hash of the thing `key`, which says `all`.
fn hash_of(key: &str, all: &Table) -> Result<ContentHash, FileError> {
    content_hash(&(key, all))
}

/// Where a library's bytes are.
#[derive(Debug, Clone)]
enum Place {
    Disk(PathBuf),
    Program(&'static [u8]),
}

/// What was read of a library file since it was opened.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Work {
    /// Rows of `list` and `values`.
    pub listed: u64,
    /// Rows of `things`, and pictures.
    pub things: u64,
    /// The bytes of them all, as stored.
    pub bytes: u64,
}

#[derive(Debug, Default)]
struct Count {
    listed: AtomicU64,
    things: AtomicU64,
    bytes: AtomicU64,
    /// The bytes of the things that were read, unpacked.
    unpacked: AtomicU64,
}

impl Count {
    fn add(&self, thing: bool, bytes: usize) {
        if thing { &self.things } else { &self.listed }.fetch_add(1, Ordering::Relaxed);
        self.bytes.fetch_add(bytes as u64, Ordering::Relaxed);
    }
}

/// An open library, for reading only.
pub struct LibraryFile {
    db: Database,
    at: Place,
    header: Header,
    count: Count,
}

impl std::fmt::Debug for LibraryFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryFile").field("at", &self.at).field("header", &self.header).finish_non_exhaustive()
    }
}

impl LibraryFile {
    /// Opens the library file at `path`. Its header is read, and no more.
    ///
    /// # Errors
    /// It can't be opened, is something else, or is too large.
    pub fn open(path: &Path) -> Result<Self, LibraryError> {
        Self::at(Place::Disk(path.to_path_buf()))
    }

    /// Opens the library file whose bytes are part of the program.
    ///
    /// # Errors
    /// As [`LibraryFile::open`].
    pub fn in_program(bytes: &'static [u8]) -> Result<Self, LibraryError> {
        Self::at(Place::Program(bytes))
    }

    fn at(at: Place) -> Result<Self, LibraryError> {
        let size = match &at {
            Place::Disk(path) => ecad_store::disk::len(path).map_err(|e| LibraryError::Refused(e.to_string()))?,
            Place::Program(bytes) => bytes.len() as u64,
        };
        if size > MAX_ALL {
            return Err(LibraryError::Refused(format!("it has more than {} MB", MAX_ALL >> 20)));
        }
        let none = |e: StoreError| match e {
            StoreError::Busy | StoreError::Denied(_) => LibraryError::Store(e),
            // What the store says of it is of its own inside, and tells nobody what to do.
            _ => LibraryError::Refused("it is no library file, or a damaged one: nothing of it can be read".into()),
        };
        let opened = match &at {
            Place::Disk(path) => Database::open(path, false),
            Place::Program(bytes) => Database::from_fixed(bytes),
        };
        let db = opened.map_err(|e| none(e.into()))?;
        let rows = Rows::of(&db).map_err(none)?;
        container::check(&rows, Holds::Library, VERSION).map_err(|e| match e {
            OpenError::Unsupported(e) => LibraryError::Refused(e),
            OpenError::Store(e) => none(e),
            e => LibraryError::Damaged(e.to_string()),
        })?;
        let header = header(&rows)?;
        drop(rows);
        Ok(Self { db, at, header, count: Count::default() })
    }

    /// The same library opened anew: a damaged page stops an open one for good.
    fn again(&self) -> Result<Self, LibraryError> {
        Self::at(self.at.clone())
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// What was read since it was opened, the header apart.
    pub fn work(&self) -> Work {
        let of = |n: &AtomicU64| n.load(Ordering::Relaxed);
        Work { listed: of(&self.count.listed), things: of(&self.count.things), bytes: of(&self.count.bytes) }
    }

    fn rows(&self) -> Result<Rows, LibraryError> {
        Ok(Rows::of(&self.db)?)
    }

    fn row(&self, rows: &Rows, table: TextTable, key: &str, thing: bool) -> Result<Option<Vec<u8>>, LibraryError> {
        let row = rows.text_row(table, key)?;
        if let Some(row) = &row {
            self.count.add(thing, row.len());
        }
        Ok(row)
    }

    fn unpack(&self, row: &[u8]) -> Result<Table, LibraryError> {
        let bytes = pack::unpack_row(row)?;
        self.count.unpacked.fetch_add(bytes.len() as u64, Ordering::Relaxed);
        compact::read(&bytes, &Names::default()).map_err(|e| LibraryError::Damaged(e.to_string()))
    }

    /// All that the thing `key` says; `None` when the library has none.
    fn thing(&self, key: &str) -> Result<Option<Table>, LibraryError> {
        let rows = self.rows()?;
        let Some(row) = self.row(&rows, LIST, key, false)? else { return Ok(None) };
        let (hash, light) = hashed(&row)?;
        let mut all = self.unpack(light)?;
        if let Some(rest) = self.row(&rows, THINGS, key, true)? {
            all.extend(self.unpack(&rest)?);
        }
        if hash_of(key, &all)? != hash {
            return Err(LibraryError::Damaged("it does not match its hash".into()));
        }
        Ok(Some(all))
    }

    /// Every symbol as a list shows it. No drawing is read, so what is wrong in one shows when it is read alone. A row that does not
    /// read is named in the findings.
    ///
    /// # Errors
    /// The rows can't be read.
    pub fn symbols(&self) -> Result<(Vec<About>, Findings), LibraryError> {
        let (mut out, mut findings) = (Vec::new(), Findings::default());
        let start = Kind::Symbol.key("");
        self.rows()?.text_rows_from(LIST, &start, &mut |key, row| {
            self.count.add(false, row.len());
            let name = key.strip_prefix(&start).unwrap_or_default();
            let read = hashed(row).and_then(|(_, light)| listed(name, &unpacked(light)?, &mut findings));
            match read {
                Ok(about) => out.push(about),
                Err(e) => out::left_out(&mut findings, key, &e.to_string()),
            }
            Ok(())
        })?;
        Ok((out, findings))
    }

    /// The symbol `key`, whole; `None` when the library has none.
    ///
    /// # Errors
    /// It does not read.
    pub fn symbol(&self, key: &str) -> Result<Option<Symbol>, LibraryError> {
        let Some(says) = self.thing(&Kind::Symbol.key(key))? else { return Ok(None) };
        let read = symbol_text(key, &says, &mut Findings::default(), source::symbol)?;
        Ok(Some(read.is))
    }

    /// The rows of a list, in the order of the list. One that does not read is named in the findings.
    fn list<T: Listing>(&self) -> Result<(Vec<T>, Findings), LibraryError> {
        let (mut out, mut findings) = (Vec::new(), Findings::default());
        self.rows()?.text_rows_from(LIST, &Kind::Row(T::IS).key(""), &mut |key, row| {
            self.count.add(false, row.len());
            let read = hashed(row).and_then(|(hash, row)| {
                let says = unpacked(row)?;
                if hash_of(key, &says)? != hash { Err(LibraryError::Damaged("it does not match its hash".into())) } else { cells(&says, "") }
            });
            match read {
                Ok(own) => {
                    let read = table::rows(&key.into(), &out::rows_text::<T>(&[&own]), &mut findings, &mut 0);
                    out.extend(read.into_iter().map(|t| (lists::place::<T>(&own), t.is)));
                }
                Err(e) => out::left_out(&mut findings, key, &e.to_string()),
            }
            Ok(())
        })?;
        out.sort_by_key(|(place, _)| *place);
        Ok((out.into_iter().map(|(_, t)| t).collect(), findings))
    }

    /// The keys of everything in its lists, as `supply/dc_24`.
    ///
    /// # Errors
    /// The rows can't be read.
    pub(crate) fn listed_keys(&self) -> Result<HashSet<String>, LibraryError> {
        let (rows, mut out) = (self.rows()?, HashSet::new());
        for list in Listed::ALL {
            rows.text_rows_from(LIST, &Kind::Row(list).key(""), &mut |key, row| {
                self.count.add(false, row.len());
                out.insert(key.to_string());
                Ok(())
            })?;
        }
        Ok(out)
    }

    /// The default values as the text of their file, `defaults.toml`; empty when it has none. A row that does not read is named in the
    /// findings.
    ///
    /// # Errors
    /// The rows can't be read.
    pub fn defaults(&self) -> Result<(String, Findings), LibraryError> {
        let mut findings = Findings::default();
        let mut values = BTreeMap::new();
        self.values_into(&mut values, &mut |key, e| out::left_out(&mut findings, &format!("{VALUE}{key}"), &e.to_string()))?;
        Ok((out::values_text(&values), findings))
    }

    /// The keys of its default values.
    ///
    /// # Errors
    /// The rows can't be read.
    pub(crate) fn value_keys(&self) -> Result<HashSet<String>, LibraryError> {
        let mut out = HashSet::new();
        self.rows()?.text_rows(VALUES, &mut |key, row| {
            self.count.add(false, row.len());
            out.insert(key.to_string());
            Ok(())
        })?;
        Ok(out)
    }

    /// Puts each default value in `out` by its key, as far as the table reads. One that does not read is handed to `wrong`.
    fn values_into(&self, out: &mut BTreeMap<String, Value>, wrong: &mut dyn FnMut(&str, LibraryError)) -> Result<(), LibraryError> {
        self.rows()?.text_rows(VALUES, &mut |key, row| {
            self.count.add(false, row.len());
            let one = hashed(row).and_then(|(hash, rest)| {
                let mut one: Table = unpacked(rest)?;
                let sound = hash_of(&format!("{VALUE}{key}"), &one)? == hash && text::is_a_value(key);
                one.remove("is").filter(|_| sound).ok_or_else(|| LibraryError::Damaged("it does not match its hash".into()))
            });
            match one {
                Ok(v) => drop(out.insert(key.to_string(), v)),
                Err(e) => wrong(key, e),
            }
            Ok(())
        })?;
        Ok(())
    }

    /// The part with this number, and its terminals; `None` when the library has none. The description counts only where no manufacturer
    /// is given.
    ///
    /// # Errors
    /// It does not read.
    pub fn part(&self, manufacturer: &str, number: &str, description: &str) -> Result<Option<(Part, Vec<PartTerminal>)>, LibraryError> {
        let described = if manufacturer.is_empty() { description.to_lowercase() } else { String::new() };
        let name = part_name(&Number::new(manufacturer, number), &described);
        let Some(says) = self.thing(&Kind::Part.key(&name))? else { return Ok(None) };
        let own = cells(&says, TERMINALS)?;
        let of = terminals(&says, &own)?;
        let file: Arc<str> = Kind::Part.key(&name).into();
        let part = table::rows::<Part>(&file, &text::table(&[&own], records::part_column), &mut Findings::default(), &mut 0).pop();
        let part = part.ok_or_else(|| LibraryError::Damaged("it has no number".into()))?;
        let of: Vec<&Cells> = of.iter().collect();
        let of = if of.is_empty() { Vec::new() } else { table::rows(&file, &out::terminals_text(&of), &mut Findings::default(), &mut 0) };
        Ok(Some((part.is, of.into_iter().map(|t| t.is).collect())))
    }

    /// The hash of every thing by its key, and of every default value by `value/` and its key: two files with the same hashes are the
    /// same library.
    ///
    /// # Errors
    /// The rows can't be read.
    pub fn hashes(&self) -> Result<BTreeMap<String, ContentHash>, LibraryError> {
        let rows = self.rows()?;
        let mut out = BTreeMap::new();
        for (table, before) in [(LIST, ""), (VALUES, VALUE)] {
            rows.text_rows(table, &mut |key, row| {
                self.count.add(false, row.len());
                let (hash, _) = hashed(row).map_err(|e| StoreError::Damaged(e.to_string()))?;
                out.insert(format!("{before}{key}"), hash);
                Ok(())
            })?;
        }
        Ok(out)
    }

    /// The bytes of a picture, checked against their hash.
    fn asset(&self, hash: &ContentHash) -> Result<Vec<u8>, LibraryError> {
        let missing = || LibraryError::Damaged("its bytes are not in the file".into());
        let (_, bytes) = self.rows()?.asset(&hash.0)?.ok_or_else(missing)?;
        self.count.add(true, bytes.len());
        if asset_hash(&bytes) == hash.0 { Ok(bytes) } else { Err(LibraryError::Damaged("its bytes do not match their hash".into())) }
    }

    /// The whole library for the checker, as [`source::read`] reads a folder. Places are those of its text as [`LibraryFile::write_out`]
    /// gives it. What is damaged is left out and named by its key.
    pub fn read(&self) -> Opened {
        out::Folded::of(self).opened()
    }

    /// Writes the library out as the text of a source folder, in the program's own order, to `folder`: a new one, or one with nothing in
    /// it. What is damaged is left out; the findings name it.
    ///
    /// # Errors
    /// Something is in the folder already, or it can't be written.
    pub fn write_out(&self, folder: &Path) -> Result<Findings, LibraryError> {
        out::write(self, folder)
    }
}

macro_rules! lists {
    ($($(#[$doc:meta])* $name:ident: $row:ty,)*) => {
        impl LibraryFile {
            $(
                $(#[$doc])*
                ///
                /// They come in the order of the list. A row that does not read is named in the findings.
                ///
                /// # Errors
                /// The rows can't be read.
                pub fn $name(&self) -> Result<(Vec<$row>, Findings), LibraryError> {
                    self.list()
                }
            )*
        }
    };
}

lists! {
    /// The types of terminal.
    terminal_types: TerminalType,
    /// The families of connectors.
    connector_families: ConnectorFamily,
    /// The supplies that are offered.
    supplies: ListedSupply,
    /// The names of potentials, and the potentials of a new project.
    potentials: Potential,
    /// The colours of conductors.
    conductor_colours: Colour,
    /// The colour schemes of cores.
    core_schemes: Scheme,
    /// The wire sizes that are offered.
    wire_sizes: ListedSize,
    /// The points of a PLC channel, by how it is wired.
    channel_points: ChannelPoints,
    /// The types of cable.
    cable_types: CableType,
    /// The types of wire.
    wire_types: WireType,
    /// The papers, and the sheets they are.
    papers: Paper,
}

/// The header `rows` have.
fn header(rows: &Rows) -> Result<Header, LibraryError> {
    let json = rows.meta_json("header").map_err(|e| LibraryError::Damaged(e.to_string()))?;
    let json = json.ok_or_else(|| LibraryError::Damaged("it has no header".into()))?;
    let says: Table = serde_json::from_value(json).map_err(|e| LibraryError::Damaged(format!("the header: {e}")))?;
    let text = text::header(&says);
    let read = DeTable::parse(&text).map_err(|e| LibraryError::Damaged(format!("the header: {}", e.message())))?;
    let mut found = Findings::default();
    let header = source::header(&HEADER.into(), &text, read.get_ref(), &mut found);
    header.ok_or_else(|| LibraryError::Refused(out::first(&found)))
}

/// What a list shows of the symbol `key`. It is read as its text is, without writing that text; only one with a fault is, as its places are
/// those of the text.
fn listed(key: &str, says: &Table, findings: &mut Findings) -> Result<About, LibraryError> {
    let mut numbers = Vec::new();
    says.values().for_each(|v| numbers_of(v, &mut numbers));
    let (mut left, mut own) = (numbers.iter(), Findings::default());
    let read = as_parsed(says, &mut left).and_then(|t| source::about(&format!("{key}.toml").into(), "", &t, &mut own));
    match read {
        Some(about) if own.kept().is_empty() => Ok(about),
        _ => symbol_text(key, says, findings, source::about),
    }
}

/// The whole numbers in `v`, as text and in order: a parsed number is made of its text.
fn numbers_of(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Integer(n) => out.push(n.to_string()),
        Value::Array(a) => a.iter().for_each(|v| numbers_of(v, out)),
        Value::Table(t) => t.values().for_each(|v| numbers_of(v, out)),
        _ => {}
    }
}

/// `t` as the parser gives it, with no places. `numbers` are those of [`numbers_of`]. `None` for one with a figure or a date, which no list has.
fn as_parsed<'a>(t: &'a Table, numbers: &mut std::slice::Iter<'a, String>) -> Option<DeTable<'a>> {
    fn one<'a>(v: &'a Value, numbers: &mut std::slice::Iter<'a, String>) -> Option<DeValue<'a>> {
        Some(match v {
            Value::String(s) => DeValue::String(s.as_str().into()),
            Value::Boolean(b) => DeValue::Boolean(*b),
            Value::Integer(_) => DeValue::parse(numbers.next()?).ok()?.into_inner(),
            Value::Array(a) => DeValue::Array(a.iter().map(|v| Some(Spanned::new(0..0, one(v, numbers)?))).collect::<Option<_>>()?),
            Value::Table(t) => DeValue::Table(as_parsed(t, numbers)?),
            Value::Float(_) | Value::Datetime(_) => return None,
        })
    }
    t.iter().map(|(k, v)| Some((Spanned::new(0..0, k.as_str().into()), Spanned::new(0..0, one(v, numbers)?)))).collect()
}

/// A symbol read by `read` from the text of what its rows say.
fn symbol_text<T>(
    key: &str, says: &Table, findings: &mut Findings, read: impl FnOnce(&Arc<str>, &str, &DeTable<'_>, &mut Findings) -> Option<T>,
) -> Result<T, LibraryError> {
    let text = text::symbol(says);
    let parsed = DeTable::parse(&text).map_err(|e| LibraryError::Damaged(e.message().to_string()))?;
    let mut own = Findings::default();
    let read = read(&format!("{key}.toml").into(), &text, parsed.get_ref(), &mut own);
    if read.is_none() {
        return Err(LibraryError::Damaged(out::first(&own)));
    }
    findings.extend(own);
    read.ok_or_else(|| LibraryError::Damaged(String::new()))
}
