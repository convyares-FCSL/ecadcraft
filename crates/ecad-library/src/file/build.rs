//! Contents to file: a whole library file made at once.

use std::path::Path;

use ecad_file::StoreError;
use ecad_file::container::{Change, Holds};
use ecad_model::Word;
use ecad_model::naming::words::flag_word;
use ecad_store::db::Database;
use ecad_store::disk::{self, LockAttempt, WriterLock};
use toml::{Table, Value};

use super::{Kind, LIST, LibraryError, LibraryFile, TERMINALS, THINGS, VALUE, VALUES, VERSION, WHOSE, hash_of, packed, part_name, stored};
use crate::contents::{Cells, Contents, Header, Number};
use crate::lists::{Listed, Listing, each_list};
use crate::records;
use crate::rules::{DRAWN_WORDS, FORMAT};
use crate::source::{Folder, MAX_ALL, Opened};

/// One thing on its way into the file.
struct Thing {
    key: String,
    /// What a list shows and a search reads.
    light: Table,
    rest: Table,
}

fn text(t: impl Into<String>) -> Value {
    Value::String(t.into())
}

/// The words of a header, which its text is made of.
pub(super) fn header(h: &Header) -> Table {
    let mut out = Table::new();
    let mut put = |k: &str, v: Option<Value>| v.map(|v| out.insert(k.into(), v));
    put("format", Some(Value::Integer(FORMAT)));
    put("id", Some(text(h.id.hex())));
    put("short", Some(text(&h.short)));
    put("name", Some(text(&h.name)));
    put("version", Some(text(h.version.to_string())));
    put("made_by", h.made_by.as_deref().map(text));
    put("language", Some(text(h.language.word())));
    put("stands_on", h.stands_on.map(|id| text(id.hex())));
    put("licence", h.licence.as_deref().map(text));
    let said = [("from", h.from.clone()), ("may_be_shared", h.may_be_shared.map(|yes| flag_word(yes).to_string()))];
    let source: Table = said.into_iter().filter_map(|(k, v)| Some((k.to_string(), text(v?)))).collect();
    put("source", (!source.is_empty()).then_some(Value::Table(source)));
    let uses: Table = h.uses.iter().map(|(word, id)| (word.clone(), text(id.hex()))).collect();
    put("uses", (!uses.is_empty()).then_some(Value::Table(uses)));
    out
}

/// `all` in two: the fields `light` names, and the others.
fn split(all: &Table, light: impl Fn(&str) -> bool) -> (Table, Table) {
    all.iter().map(|(k, v)| (k.clone(), v.clone())).partition(|(k, _)| light(k))
}

/// Everything of `c` but its values and pictures.
fn things(c: &Contents) -> Vec<Thing> {
    let mut out = Vec::new();
    for s in &c.symbols {
        let (light, rest) = split(&s.is.written, |k| !DRAWN_WORDS.contains(&k));
        out.push(Thing { key: Kind::Symbol.key(&s.is.about.key), light, rest });
    }
    for list in Listed::ALL {
        let thing = |key: &str, cells: &Cells| Thing { key: Kind::Row(list).key(key), light: stored(cells), rest: Table::new() };
        each_list!(list, T => out.extend(T::of(c).iter().map(|t| thing(t.is.key(), t.is.cells()))));
    }
    // The terminals of each number, and the parts that have it.
    let mut of: std::collections::BTreeMap<Number, (Vec<&Cells>, usize)> = std::collections::BTreeMap::new();
    for t in &c.part_terminals {
        of.entry(t.is.number()).or_default().0.push(&t.is.written);
    }
    for p in &c.parts {
        if let Some(of) = of.get_mut(&p.is.number()) {
            of.1 += 1;
        }
    }
    let list = |of: &[&Cells], part: &Cells| {
        let own = |t: &&Cells| {
            let mut t = (*t).clone();
            t.retain(|k, w| !WHOSE.contains(&k.as_str()) || part.get(k) != Some(w));
            Value::Table(stored(&t))
        };
        Value::Array(of.iter().map(own).collect())
    };
    for p in &c.parts {
        let (number, description) = p.is.key();
        let (light, mut rest) = split(&stored(&p.is.written), records::is_first);
        // Two parts with one number are told apart by their descriptions, which a terminal does not have.
        if of.get(&number).is_some_and(|(_, parts)| *parts == 1)
            && let Some((terminals, _)) = of.remove(&number)
        {
            rest.insert(TERMINALS.into(), list(&terminals, &p.is.written));
        }
        out.push(Thing { key: Kind::Part.key(&part_name(&number, &description)), light, rest });
    }
    for (number, (terminals, _)) in of {
        let whose: Cells = terminals.first().map(|t| (*t).clone()).unwrap_or_default();
        let whose: Cells = whose.into_iter().filter(|(k, _)| WHOSE.contains(&k.as_str())).collect();
        let rest = [(TERMINALS.to_string(), list(&terminals, &whose))].into_iter().collect();
        out.push(Thing { key: Kind::PartTerminals.key(&part_name(&number, "")), light: stored(&whose), rest });
    }
    for k in &c.kept {
        let rest = [("text".to_string(), text(&k.is.text))].into_iter().collect();
        out.push(Thing { key: Kind::File.key(&k.file), light: Table::new(), rest });
    }
    out
}

fn put(change: &mut Change, t: Thing) -> Result<(), LibraryError> {
    let Thing { key, light, rest } = t;
    let mut row = packed(&light)?;
    if !rest.is_empty() {
        change.put_text(THINGS, &key, &packed(&rest)?)?;
    }
    let mut all = light;
    all.extend(rest);
    row.splice(0..0, hash_of(&key, &all)?.0);
    Ok(change.put_text(LIST, &key, &row)?)
}

/// Writes `c` to the new file `path`; the pictures are read from `from` one by one.
fn fill(path: &Path, from: &dyn Folder, c: &Contents, writer: &str) -> Result<(), LibraryError> {
    let head = c.header.as_ref().ok_or_else(|| LibraryError::Refused("it has no header".into()))?;
    let db = Database::create_unflushed(path).map_err(StoreError::from)?;
    let mut change = Change::of(&db)?;
    change.make_tables(&[LIST, THINGS, VALUES])?;
    change.put_facts(Holds::Library, VERSION, writer)?;
    let says = serde_json::to_value(header(head)).map_err(|e| LibraryError::Refused(e.to_string()))?;
    change.put_meta("header", &says)?;
    for t in things(c) {
        put(&mut change, t)?;
    }
    for d in &c.defaults {
        let one: Table = [("is".to_string(), d.is.is.clone())].into_iter().collect();
        let mut row = packed(&one)?;
        row.splice(0..0, hash_of(&format!("{VALUE}{}", d.is.key), &one)?.0);
        change.put_text(VALUES, &d.is.key, &row)?;
    }
    let mut left = MAX_ALL;
    for p in &c.pictures {
        let not_read = |e: String| LibraryError::Refused(format!("{}: it can't be read: {e}", p.file));
        let bytes = from.read(&p.file, left.saturating_add(1)).map_err(|e| not_read(e.to_string()))?;
        let size = bytes.len() as u64;
        left = left.checked_sub(size).ok_or_else(|| LibraryError::Refused(format!("its pictures have more than {} MB", MAX_ALL >> 20)))?;
        let (hash, _) = change.put_asset(p.is.media, &bytes)?;
        let says = [("media", text(p.is.media)), ("asset", text(ecad_model::ContentHash(hash).hex()))];
        let mut light: Table = says.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        light.insert("bytes".into(), Value::Integer(i64::try_from(size).unwrap_or(i64::MAX)));
        put(&mut change, Thing { key: Kind::Picture.key(&p.file), light, rest: Table::new() })?;
    }
    Ok(change.commit()?)
}

/// Makes the library file `path` of `library`, which was read from `from` and checked. What was left out of it does not go in; `library`
/// names it. The file is whole or it is not there, and it is opened and read once before it gets its name.
///
/// A library file that is there already is replaced when it has the same ID.
///
/// # Errors
/// The library is refused, or is a standard that lacks a value; `path` is something else; somebody else is writing it; or it can't be written.
pub fn build(from: &dyn Folder, library: &Opened, path: &Path, writer: &str) -> Result<(), LibraryError> {
    build_locked(&lock(path, writer)?, from, library, path, writer)
}

/// The writer lock of the library file `path`, for as long as it is kept.
pub(super) fn lock(path: &Path, writer: &str) -> Result<WriterLock, LibraryError> {
    let refused = |e: std::io::Error| LibraryError::Refused(e.to_string());
    match WriterLock::try_acquire(path, &disk::holder_record(writer, disk::now_secs())).map_err(refused)? {
        LockAttempt::Acquired { lock, .. } => Ok(lock),
        LockAttempt::HeldByOther { .. } => Err(LibraryError::Store(StoreError::Busy)),
    }
}

/// [`build`] with the lock that is held already.
pub(super) fn build_locked(_: &WriterLock, from: &dyn Folder, library: &Opened, path: &Path, writer: &str) -> Result<(), LibraryError> {
    let refused = |e: std::io::Error| LibraryError::Refused(e.to_string());
    let c = &library.contents;
    let Some(header) = c.header.as_ref().filter(|_| !library.findings.refused()) else {
        return Err(LibraryError::Refused("the library is refused, so no file is made of it".into()));
    };
    if !library.lacks.is_empty() {
        return Err(LibraryError::Refused(format!("as a standard it has to give a value for {}", library.lacks.join(", "))));
    }
    let there = disk::exists(path);
    if there {
        let old = LibraryFile::open(path).map_err(|e| LibraryError::Refused(format!("the file that is there is not replaced: {e}")))?;
        if old.header().id != header.id {
            return Err(LibraryError::Refused(format!("the file that is there is another library, {}, and is not replaced", old.header().name)));
        }
    }
    let check = |made: &Path| {
        let made = LibraryFile::open(made)?;
        let back = made.read();
        let lost = back.findings.kept().iter().find(|f| f.weight != crate::findings::Weight::Note);
        lost.map_or(Ok(()), |f| Err(LibraryError::Refused(format!("the file made of it does not read back: {f}"))))
    };
    Database::write_whole(path, there, |temp| fill(temp, from, c, writer), check, refused)?;
    disk::settle_entry(path).map_err(refused)
}
