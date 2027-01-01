//! What a project file is made of: for each kind of thing in it how many there are, the room they take, and the size the same
//! records have written out as JSON.
//!
//! # Semantics
//! - **In the file** is what the stored values take. Their keys, and the pages by which the database finds them, are the kind
//!   [`INDEX`]; what no row takes is [`FREE`]. The kinds together are the file, to the byte.
//! - **As JSON** is the record as the Readable view shows it, without spaces. Kinds that are no records have none.
//! - A row that does not read counts in the file, not in the JSON, and [`Sizes::not_read`] says which it is. Rows on a page the
//!   database cannot read are the kind [`UNREACHED`].
//! - A step in a block takes the share of the block that its record has of the block's records.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use ecad_file::chain::{self, Hash};
use ecad_file::compact::{self, Names};
use ecad_file::journal::{self, Listed};
use ecad_file::project::{Again, reachable_rows};
use ecad_file::schema::{AssetRow, BranchId, asset_hash, chunk_hash, key_seq};
use ecad_file::steps::StepRow;
use ecad_file::{Reader, Store, StoreError, pack};
use serde_json::Value;

pub const INDEX: &str = "Index (where each record is)";
pub const FREE: &str = "Free room (later saves use it)";
pub const UNREACHED: &str = "On damaged pages, not read";

/// The kinds that are tables of the file, in the words the table shows.
const KINDS: [(&str, &str); 7] = [
    ("transactions", "Steps of the history"),
    ("chunks", "Pieces of snapshots"),
    ("versions", "List of versions and snapshots"),
    ("names", "Names and sessions the steps use"),
    ("assets", "Pictures and other files"),
    ("branches", "Branches"),
    ("meta", "Facts about the file"),
];

/// How many reasons why something does not read are given in words.
const MOST_SAID: usize = 20;

/// One kind of thing in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kind {
    pub name: &'static str,
    /// `None` for what is not counted: the index and the free room.
    pub count: Option<u64>,
    pub stored: u64,
    /// `None` for what is no record.
    pub json: Option<u64>,
}

/// One op of the history, or one kind of object in the snapshots.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Part {
    pub count: u64,
    /// The size in the compact form, before it is compressed.
    pub plain: u64,
    pub stored: f64,
    pub json: u64,
}

/// The recovery journal beside the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Journal {
    pub steps: u64,
    pub stored: u64,
    pub json: u64,
}

/// What a file is made of.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sizes {
    /// The size of the file.
    pub file: u64,
    /// The largest first.
    pub kinds: Vec<Kind>,
    /// All the records as JSON.
    pub json: u64,
    /// `None` when there is none, or the file was not read from the disk.
    pub journal: Option<Journal>,
    /// What does not read, in words.
    pub not_read: Vec<String>,
    /// By `history <op>` and `snapshot <kind>`; empty unless asked for.
    pub parts: BTreeMap<String, Part>,
}

/// Counts the bytes written to it.
struct Counter(u64);

impl Write for Counter {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0 += b.len() as u64;
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The size of `v` as JSON without spaces.
pub fn json_size(v: &Value) -> u64 {
    let mut n = Counter(0);
    // Writing a value to a counter cannot fail.
    let _ = serde_json::to_writer(&mut n, v);
    n.0
}

/// The share of a row of `row` bytes that a record of `record` bytes has among records of `all` bytes.
fn share(row: usize, record: usize, all: usize) -> f64 {
    row as f64 * record as f64 / all.max(1) as f64
}

/// The size in the file of each step of a `transactions` row: the row, or its share of the block.
pub fn step_share(row: usize, record: usize, all: usize) -> u64 {
    share(row, record, all).round() as u64
}

/// How many things the row of `table` holds and their size as JSON; `parts` gets what a step's ops take.
///
/// # Errors
/// The row does not read, in words.
fn row(table: &str, key: &[u8], value: &[u8], names: &mut Names, parts: Option<&mut BTreeMap<String, Part>>) -> Result<(u64, Option<u64>), String> {
    let text = |e: ecad_file::FileError| e.to_string();
    match table {
        "transactions" => {
            let row = StepRow::read(key_seq(key.try_into().map_err(|_| "a key of the wrong length")?), value).map_err(text)?;
            let steps = row.steps().map_err(text)?;
            let read = |record: &[u8]| compact::read::<Value>(record, names).map_err(|e| e.to_string());
            let records = steps.iter().map(|s| read(&s.record)).collect::<Result<Vec<_>, _>>()?;
            if let Some(parts) = parts {
                let all = steps.iter().map(|s| s.record.len()).sum();
                for (step, record) in steps.iter().zip(&records) {
                    ops(step.record.len(), record, names, &|n| share(value.len(), n, all), parts)?;
                }
            }
            Ok((steps.len() as u64, Some(records.iter().map(json_size).sum())))
        }
        "chunks" => {
            let (flag, body) = value.split_first().ok_or("an empty row")?;
            let body = pack::unpack(*flag, body).map_err(text)?;
            if chunk_hash(&body).as_slice() != key {
                return Err("it does not match its hash".into());
            }
            compact::read::<Value>(&body, &Names::default()).map(|v| (1, Some(json_size(&v)))).map_err(|e| e.to_string())
        }
        "names" => {
            let (texts, sessions) = Names::of_row(value).map_err(|e| e.to_string())?.len();
            Ok(((texts + sessions) as u64, None))
        }
        "assets" => {
            let bytes = AssetRow::read(value).and_then(|r| r.bytes()).map_err(text)?;
            if asset_hash(&bytes).as_slice() != key { Err("it does not match its hash".into()) } else { Ok((1, None)) }
        }
        _ => serde_json::from_slice::<Value>(value).map(|v| (1, Some(json_size(&v)))).map_err(|e| e.to_string()),
    }
}

/// Add the ops of a step's `record`, `plain` bytes in the compact form, to `parts`, and what the record holds besides them.
fn ops(plain: usize, record: &Value, names: &mut Names, stored: &dyn Fn(usize) -> f64, parts: &mut BTreeMap<String, Part>) -> Result<(), String> {
    let (mut left, mut json) = (plain, json_size(record));
    for op in record.get("ops").and_then(Value::as_array).into_iter().flatten() {
        // Every name in it is known, so this adds none.
        let plain = compact::write(op, names, 0).map_err(|e| e.to_string())?.len();
        let own = json_size(op);
        let name = op.get("op").and_then(Value::as_str).unwrap_or("?");
        add(parts, format!("history {name}"), plain, stored(plain), own);
        (left, json) = (left.saturating_sub(plain), json.saturating_sub(own));
    }
    add(parts, "history record".into(), left, stored(left), json);
    Ok(())
}

fn add(parts: &mut BTreeMap<String, Part>, kind: String, plain: usize, stored: f64, json: u64) {
    let p = parts.entry(kind).or_default();
    p.count += 1;
    p.plain += plain as u64;
    p.stored += stored;
    p.json += json;
}

/// The size of one row as JSON; `None` for one that is no record or does not read.
pub fn row_json(table: &str, key: &[u8], value: &[u8], names: &Names) -> Option<u64> {
    row(table, key, value, &mut names.clone(), None).ok().and_then(|(_, json)| json)
}

/// The kind of object that a snapshot's chunk of the key `name` holds.
fn object_kind(name: &str) -> String {
    match name.split_once(':') {
        Some((kind @ ("page" | "library"), _)) => kind.into(),
        _ => name.split(':').take(2).collect::<Vec<_>>().join(":"),
    }
}

/// What the row under `key` is, for a person.
fn row_name(table: &str, key: &[u8], value: &[u8], branches: &BTreeMap<Vec<u8>, String>) -> String {
    let branch = |k: &[u8]| k.get(..16).map(|b| branches.get(b).cloned().unwrap_or_else(|| crate::text::hex(b))).unwrap_or_default();
    match table {
        "transactions" => match key.try_into().map(key_seq) {
            Ok(last) => match StepRow::read(last, value) {
                Ok(r) if r.first() < last => format!("Steps {} to {last} of {}", r.first(), branch(key)),
                _ => format!("Step {last} of {}", branch(key)),
            },
            Err(_) => "A step".into(),
        },
        "chunks" => format!("Piece {} of the snapshots", crate::text::hex(key)),
        "versions" => format!("A row in the list of versions of {}", branch(key)),
        "names" => format!("The names that the steps of {} use", branch(key)),
        "assets" => format!("The picture or file {}", crate::text::hex(key)),
        "branches" => format!("The branch {}", branch(key)),
        _ => format!("The fact `{}`", String::from_utf8_lossy(key)),
    }
}

/// What the file of `len` bytes is made of. It is read through `view` as long as that reads, then through what `again` opens; with
/// `detail` also by op and kind of object. `None` when `stop` says so.
pub fn of(view: Option<(Reader, Arc<Store>)>, again: Again<'_>, len: u64, detail: bool, stop: &dyn Fn() -> bool) -> Option<Sizes> {
    let mut out = Sizes { file: len, ..Sizes::default() };
    let mut tables: BTreeMap<&str, (u64, u64, u64)> = BTreeMap::new();
    let mut branches: BTreeMap<Vec<u8>, String> = BTreeMap::new();
    let mut names: BTreeMap<Vec<u8>, Names> = BTreeMap::new();
    let mut nameless: BTreeMap<Vec<u8>, u64> = BTreeMap::new();
    let mut objects: BTreeMap<Hash, String> = BTreeMap::new();
    let (mut keys, mut values, mut unsaid) = (0u64, 0u64, 0u64);
    let mut say = |not_read: &mut Vec<String>, text: String| {
        if not_read.len() < MOST_SAID { not_read.push(text) } else { unsaid += 1 }
    };
    let last = view.as_ref().map(|(_, store)| store.clone());
    let missing = reachable_rows(view, again, &mut |table, key, value| {
        if stop() {
            return;
        }
        let size = value.len() as u64;
        keys += key.len() as u64;
        values += size;
        let t = tables.entry(table).or_default();
        t.1 += size;
        let branch = key.get(..16).unwrap_or_default();
        match table {
            "branches" => {
                let name = serde_json::from_slice::<Value>(value).ok().and_then(|v| v.get("name").and_then(Value::as_str).map(String::from));
                branches.extend(name.map(|n| (key.to_vec(), n)));
            }
            "names" => names.extend(Names::of_row(value).ok().map(|n| (key.to_vec(), n))),
            "versions" if detail => {
                let v = serde_json::from_slice::<Value>(value).unwrap_or_default();
                let chunks = v.get("chunks").and_then(Value::as_object).into_iter().flatten();
                objects.extend(chunks.filter_map(|(k, h)| Some((chain::parse_hex(h.as_str()?)?, object_kind(k)))));
            }
            "transactions" if !names.contains_key(branch) => {
                let steps = key.try_into().map(key_seq).ok().and_then(|seq| StepRow::read(seq, value).ok()).map_or(1, |r| r.count());
                t.0 += steps;
                *nameless.entry(branch.to_vec()).or_default() += steps;
                return;
            }
            _ => {}
        }
        let mut none = Names::default();
        let known = names.get_mut(branch).filter(|_| table == "transactions").unwrap_or(&mut none);
        match row(table, key, value, known, detail.then_some(&mut out.parts)) {
            Ok((count, json)) => {
                t.0 += count;
                t.2 += json.unwrap_or(0);
                if let Some(json) = json.filter(|_| detail && table == "chunks") {
                    let plain = value.split_first().and_then(|(flag, body)| pack::unpack(*flag, body).ok()).map_or(0, |b| b.len());
                    let kind = <Hash>::try_from(key).ok().and_then(|h| objects.get(&h)).map_or("unnamed", String::as_str);
                    add(&mut out.parts, format!("snapshot {kind}"), plain, value.len() as f64, json);
                }
            }
            Err(why) => {
                let steps = key.try_into().map(key_seq).ok().filter(|_| table == "transactions").and_then(|seq| StepRow::read(seq, value).ok());
                t.0 += steps.map_or(1, |r| r.count());
                say(&mut out.not_read, format!("{}: {why}.", row_name(table, key, value, &branches)));
            }
        }
    });
    if stop() {
        return None;
    }
    for (branch, steps) in nameless {
        let name = branches.get(&branch).cloned().unwrap_or_else(|| crate::text::hex(&branch));
        say(&mut out.not_read, format!("{steps} steps of {name}: the names they use are missing, so what they say is not known."));
    }
    if unsaid > 0 {
        out.not_read.push(format!("And {unsaid} more."));
    }
    for table in &missing {
        let kind = KINDS.iter().find(|(t, _)| t == table).map_or(*table, |(_, words)| words);
        out.not_read.push(format!("{kind}: the file is damaged there, and some may be missing from the count."));
    }
    // The pages are counted by the database; on a damaged file it may not be able to.
    let stats = |store: &Store| store.reader()?.stats();
    let stats = match last.map(|store| stats(&store)) {
        Some(Ok(all)) => Ok(all),
        _ => again().and_then(|store| stats(&store)),
    };
    let (rows, pages) = match &stats {
        Ok(all) => (all.iter().map(|t| t.stored_bytes).sum(), all.iter().map(|t| t.metadata_bytes).sum()),
        Err(e) => {
            out.not_read.push(format!("The free room: the database could not count its pages ({e}), so what does not read is counted as free."));
            (keys + values, 0u64)
        }
    };
    let unreached = rows.saturating_sub(keys + values);
    let free = len.saturating_sub(values + keys + pages + unreached);
    out.kinds = KINDS
        .iter()
        .map(|(table, name)| {
            let (count, stored, json) = tables.get(table).copied().unwrap_or_default();
            Kind { name, count: Some(count), stored, json: (!matches!(*table, "names" | "assets")).then_some(json) }
        })
        .collect();
    out.kinds.push(Kind { name: INDEX, count: None, stored: keys + pages, json: None });
    out.kinds.push(Kind { name: FREE, count: None, stored: free, json: None });
    if unreached > 0 {
        out.kinds.push(Kind { name: UNREACHED, count: None, stored: unreached, json: None });
    }
    out.kinds.sort_by_key(|k| std::cmp::Reverse(k.stored));
    out.json = out.kinds.iter().filter_map(|k| k.json).sum();
    Some(out)
}

/// What the file at `path` is made of, with the recovery journal beside it.
///
/// # Errors
/// The file cannot be opened.
pub fn of_file(path: &Path, detail: bool, stop: &dyn Fn() -> bool) -> Result<Option<Sizes>, StoreError> {
    let again = || Store::open(path, false);
    let store = Arc::new(again()?);
    let len = std::fs::metadata(path).map_err(|e| StoreError::Engine(e.to_string()))?.len();
    let view = (store.reader()?, store);
    let Some(mut out) = of(Some(view), &again, len, detail, stop) else { return Ok(None) };
    match journal_of(path) {
        Ok(None) => {}
        Ok(Some((steps, stored, cut))) => {
            out.journal = Some(Journal { steps: steps.len() as u64, stored, json: steps.iter().map(|s| json_size(&s.record)).sum() });
            out.not_read.extend(cut.map(|why| format!("The recovery journal from {why}.")));
        }
        Err(e) => out.not_read.push(format!("The recovery journal: {e}.")),
    }
    Ok(Some(out))
}

/// The steps of a journal, its size, and why the first that does not read does not.
pub type JournalSteps = (Vec<Listed>, u64, Option<String>);

/// The recovery journal beside the file at `path`; `None` when there is none.
///
/// # Errors
/// It does not read, in words.
pub fn journal_of(path: &Path) -> Result<Option<JournalSteps>, String> {
    let beside = journal::beside(path);
    let names = |branch| Store::open(path, false)?.reader()?.names(BranchId(branch));
    let Some((steps, cut)) = journal::list(&beside, names).map_err(|e| e.to_string())? else { return Ok(None) };
    let len = std::fs::metadata(&beside).map_err(|e| e.to_string())?.len();
    Ok(Some((steps, len, cut)))
}

/// The table as text, with the parts when they were asked for.
pub fn text(s: &Sizes) -> String {
    let shown = |n: Option<u64>| n.map_or("-".to_string(), |n| n.to_string());
    let line = |name: &str, count: Option<u64>, stored: u64, json: Option<u64>| {
        format!("{name:<36} {:>10} {stored:>14} {:>14}\n", shown(count), shown(json))
    };
    let mut out = format!("{:<36} {:>10} {:>14} {:>14}\n", "bytes", "how many", "in the file", "as JSON");
    for k in &s.kinds {
        out.push_str(&line(k.name, k.count, k.stored, k.json));
    }
    out.push_str(&line("The file", None, s.file, Some(s.json)));
    if let Some(j) = &s.journal {
        out.push_str(&line("Beside it: the recovery journal", Some(j.steps), j.stored, Some(j.json)));
    }
    if !s.not_read.is_empty() {
        out.push_str(&format!("\nWhat does not read (in the sizes of the file, not in those of JSON):\n  {}\n", s.not_read.join("\n  ")));
    }
    if !s.parts.is_empty() {
        let head = ["by op and kind of object", "how many", "compact", "in the file", "as JSON"];
        out.push_str(&format!("\n{:<40} {:>10} {:>14} {:>14} {:>14}\n", head[0], head[1], head[2], head[3], head[4]));
        for (name, p) in &s.parts {
            out.push_str(&format!("{name:<40} {:>10} {:>14} {:>14.0} {:>14}\n", p.count, p.plain, p.stored, p.json));
        }
    }
    out
}
