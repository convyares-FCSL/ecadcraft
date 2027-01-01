//! File to text: the source folder of a library file, in the program's own order.
//!
//! # Semantics
//! - A symbol stands in the folder of its group. Parts stand in one file for each kind of device, by manufacturer and number, and their
//!   terminals in a file of the same name.
//! - The names of files are made here from what was checked, or are a place that a library has a file in: nothing a file says leads out
//!   of the folder.
//! - What does not read is left out and named by its key. A damaged page stops the storage engine, so the file is opened again for the
//!   rest, [`MOST_AGAIN`] times.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::sync::atomic::Ordering;

use ecad_model::{ContentHash, SymbolFamily, Word};
use ecad_store::disk;
use toml::{Table, Value};

use super::{Kind, LIST, LibraryError, LibraryFile, TERMINALS, THINGS, VALUE, VALUES, cells, hash_of, hashed, terminals, unpacked};
use crate::contents::{Cells, PartTerminal, TerminalType};
use crate::findings::{Findings, Place, Weight};
use crate::rules::{clip, is_key};
use crate::source::{self, Entry, Folder, HEADER, MAX_ALL, MAX_CSV, Opened, What, is_kept_at};
use crate::table::{MAX_ROWS, Record};
use crate::{records, text};

/// How often a damaged file is opened again.
const MOST_AGAIN: usize = 16;

/// Says that the thing `key` is not read.
pub(super) fn left_out(findings: &mut Findings, key: &str, why: &str) {
    let key: String = key.chars().take(200).map(|c| if c.is_control() { ' ' } else { c }).collect();
    findings.say(Weight::LeftOut, (&key.into(), Place::File), why, "");
}

/// The first thing `findings` say, in words.
pub(super) fn first(findings: &Findings) -> String {
    findings.kept().iter().find(|f| f.weight != Weight::Note).map(ToString::to_string).unwrap_or_default()
}

/// Where the column `word` of the record `R` stands.
fn rank<R: Record>(word: &str) -> usize {
    R::COLUMNS.iter().position(|w| *w == word).unwrap_or(usize::MAX)
}

pub(super) fn terminals_text(rows: &[&Cells]) -> String {
    text::table(rows, rank::<PartTerminal>)
}

/// A file of the folder.
enum Text {
    Whole(String),
    Picture { asset: ContentHash, bytes: u64 },
}

/// A library file as the folder it is written out to. Texts are made once; a picture is read when it is asked for.
pub(super) struct Folded<'f> {
    library: &'f LibraryFile,
    files: BTreeMap<String, Text>,
    findings: Findings,
}

/// The rows of parts on their way into their files.
#[derive(Default)]
struct Parts {
    /// By the name of the file, then by manufacturer, number and description.
    files: BTreeMap<String, Vec<([String; 3], Cells, Vec<Cells>)>>,
}

impl Parts {
    fn add(&mut self, part: Cells, of: Vec<Cells>) {
        // `protection.mcb` as a name of a file.
        let kind = part.get("device_type").filter(|w| w.text.split('.').all(is_key));
        let name = kind.map_or_else(|| "other".into(), |w| w.text.replace('.', "_"));
        // Terminals of a part that is not here say whose they are themselves.
        let whose = if part.is_empty() { of.first().unwrap_or(&part) } else { &part };
        let word = |k: &str| whose.get(k).map(|w| w.text.to_lowercase()).unwrap_or_default();
        let at = [word("manufacturer"), word("manufacturer_part_no"), word("description")];
        self.files.entry(name).or_default().push((at, part, of));
    }

    fn write(self, files: &mut BTreeMap<String, Text>) {
        for (name, mut rows) in self.files {
            rows.sort_by(|a, b| a.0.cmp(&b.0));
            // One with nothing but terminals is of a part that is not here.
            let parts: Vec<&Cells> = rows.iter().map(|r| &r.1).filter(|p| !p.is_empty()).collect();
            let of: Vec<&Cells> = rows.iter().flat_map(|r| &r.2).collect();
            tables(files, &format!("parts/{name}"), &parts, |rows| text::table(rows, records::part_column));
            tables(files, &format!("part_terminals/{name}"), &of, terminals_text);
        }
    }
}

/// Puts `rows` in the file `name`, or in as many as the limits of one ask for.
fn tables(files: &mut BTreeMap<String, Text>, name: &str, rows: &[&Cells], write: impl Fn(&[&Cells]) -> String) {
    // More than a row takes: each cell with its marks, its unit and the commas of the columns it leaves blank.
    let size = |r: &Cells| 256 + r.values().map(|w| 2 * w.text.len() as u64 + 16).sum::<u64>();
    let (mut start, mut bytes, mut number) = (0, 0, 1);
    let mut put = |rows: Option<&[&Cells]>| {
        if let Some(rows) = rows.filter(|r| !r.is_empty()) {
            let file = if number == 1 { format!("{name}.csv") } else { format!("{name}_{number}.csv") };
            files.insert(file, Text::Whole(write(rows)));
            number += 1;
        }
    };
    for (i, r) in rows.iter().enumerate() {
        if i - start == MAX_ROWS || bytes + size(r) > MAX_CSV / 2 {
            put(rows.get(start..i));
            (start, bytes) = (i, 0);
        }
        bytes += size(r);
    }
    put(rows.get(start..));
}

impl<'f> Folded<'f> {
    pub(super) fn of(library: &'f LibraryFile) -> Self {
        let mut me = Folded { library, files: BTreeMap::new(), findings: Findings::default() };
        me.files.insert(HEADER.into(), Text::Whole(text::header(&super::build::header(library.header()))));
        me.things();
        me.values();
        me
    }

    fn left_out(&mut self, key: &str, why: &str) {
        left_out(&mut self.findings, key, why);
    }

    /// The keys of `table`, as far as they can be read.
    fn keys(&mut self, table: ecad_file::container::TextTable, named: &str) -> Vec<String> {
        let mut out = Vec::new();
        // A table that was damaged stops the engine for the others too.
        let read = self.library.again().and_then(|l| {
            Ok(l.rows()?.text_rows(table, &mut |key, _| {
                out.push(key.to_string());
                Ok(())
            })?)
        });
        if let Err(e) = read {
            self.left_out(&format!("the table `{named}`"), &format!("{e}, and what follows {} is not read", out.last().map_or("its start", |k| k)));
        }
        out
    }

    fn things(&mut self) {
        let listed = self.keys(LIST, "list");
        let mut again: Option<LibraryFile> = None;
        let mut opened = 0;
        let (mut types, mut parts) = (Vec::new(), Parts::default());
        let before = self.library.count.unpacked.load(Ordering::Relaxed);
        for key in &listed {
            let library = again.as_ref().unwrap_or(self.library);
            // A small file can unpack to more than there is memory for.
            if library.count.unpacked.load(Ordering::Relaxed).saturating_sub(before) > MAX_ALL {
                self.left_out(key, &format!("the library has more than {} MB, and neither this nor what follows is read", MAX_ALL >> 20));
                break;
            }
            let read = library.thing(key);
            if library.db.halt().halted().is_some() && opened < MOST_AGAIN {
                opened += 1;
                again = self.library.again().ok();
            }
            let put = match read {
                Ok(Some(says)) => self.thing(key, says, &mut types, &mut parts),
                Ok(None) => Err(LibraryError::Damaged("it is listed, and is not there".into())),
                Err(e) => Err(e),
            };
            if let Err(e) = put {
                self.left_out(key, &e.to_string());
            }
        }
        for key in self.keys(THINGS, "things") {
            if listed.binary_search(&key).is_err() {
                self.left_out(&key, "it is damaged: it is there, and is not listed");
            }
        }
        if !types.is_empty() {
            let rows: Vec<&Cells> = types.iter().collect();
            self.files.insert("terminal_types.csv".into(), Text::Whole(text::table(&rows, rank::<TerminalType>)));
        }
        parts.write(&mut self.files);
    }

    /// Puts what `key` says in its file.
    fn thing(&mut self, key: &str, says: Table, types: &mut Vec<Cells>, parts: &mut Parts) -> Result<(), LibraryError> {
        let odd = |why: &str| LibraryError::Damaged(why.to_string());
        let (kind, name) = Kind::of(key).ok_or_else(|| odd("nobody knows what it is"))?;
        let word = |k: &str| says.get(k).and_then(Value::as_str);
        match kind {
            Kind::Symbol => {
                let group = word("group").filter(|g| SymbolFamily::parse(g).is_some()).ok_or_else(|| odd("its group is not known"))?;
                if !is_key(name) || word("key") != Some(name) {
                    return Err(odd("it has another key"));
                }
                self.files.insert(format!("symbols/{group}/{name}.toml"), Text::Whole(text::symbol(&says)));
            }
            Kind::TerminalType => types.push(cells(&says, "")?),
            Kind::Part => {
                let own = cells(&says, TERMINALS)?;
                let of = terminals(&says, &own)?;
                parts.add(own, of);
            }
            Kind::PartTerminals => parts.add(Cells::new(), terminals(&says, &cells(&says, TERMINALS)?)?),
            Kind::File if is_kept_at(name, false) => {
                let text = word("text").ok_or_else(|| odd("it has no text"))?;
                self.files.insert(name.to_string(), Text::Whole(text.to_string()));
            }
            Kind::Picture if is_kept_at(name, true) => {
                let asset = word("asset").and_then(ContentHash::parse).ok_or_else(|| odd("it does not say which picture it is"))?;
                let bytes = says.get("bytes").and_then(Value::as_integer).and_then(|n| u64::try_from(n).ok()).unwrap_or_default();
                self.files.insert(name.to_string(), Text::Picture { asset, bytes });
            }
            Kind::File | Kind::Picture => return Err(odd("a library has no file of that name")),
        }
        Ok(())
    }

    fn values(&mut self) {
        let mut values: BTreeMap<String, Value> = BTreeMap::new();
        let mut wrong = Vec::new();
        let read = self.library.again().and_then(|l| {
            Ok(l.rows()?.text_rows(VALUES, &mut |key, row| {
                self.library.count.add(false, row.len());
                let one = hashed(row).and_then(|(hash, rest)| {
                    let mut one: Table = unpacked(rest)?;
                    let sound = hash_of(&format!("{VALUE}{key}"), &one)? == hash && text::is_a_value(key);
                    one.remove("is").filter(|_| sound).ok_or_else(|| LibraryError::Damaged("it does not match its hash".into()))
                });
                match one {
                    Ok(v) => drop(values.insert(key.to_string(), v)),
                    Err(e) => wrong.push((format!("{VALUE}{key}"), e.to_string())),
                }
                Ok(())
            })?)
        });
        if let Err(e) = read {
            wrong.push(("the table `values`".into(), format!("{e}, and the rest of it is not read")));
        }
        for (key, why) in wrong {
            self.left_out(&key, &why);
        }
        if !values.is_empty() {
            let text = text::defaults(values.iter().map(|(k, v)| (k.as_str(), v)));
            self.files.insert("defaults.toml".into(), Text::Whole(text));
        }
    }

    /// The folder read as any other is, with what was left out of it.
    pub(super) fn opened(self) -> Opened {
        let mut out = source::read(&self);
        let read = std::mem::replace(&mut out.findings, self.findings);
        out.findings.extend(read);
        out
    }
}

impl Folder for Folded<'_> {
    fn list(&self, folder: &str) -> io::Result<Vec<Entry>> {
        let top = if folder.is_empty() { String::new() } else { format!("{folder}/") };
        let mut out: Vec<Entry> = Vec::new();
        for (path, text) in self.files.range(top.clone()..).take_while(|(path, _)| path.starts_with(&top)) {
            let rest = path.get(top.len()..).unwrap_or_default();
            let (name, is) = match (rest.split_once('/'), text) {
                (Some((name, _)), _) => (name, What::Folder),
                (None, Text::Whole(t)) => (rest, What::File(t.len() as u64)),
                (None, Text::Picture { bytes, .. }) => (rest, What::File(*bytes)),
            };
            if out.last().is_none_or(|e| e.name != name) {
                out.push(Entry { name: name.to_string(), is });
            }
        }
        Ok(out)
    }

    fn read(&self, file: &str, most: u64) -> io::Result<Vec<u8>> {
        let most = usize::try_from(most).unwrap_or(usize::MAX);
        match self.files.get(file) {
            None => Err(io::ErrorKind::NotFound.into()),
            Some(Text::Whole(t)) => Ok(t.as_bytes().iter().copied().take(most).collect()),
            Some(Text::Picture { asset, .. }) => {
                let read = self.library.asset(asset).or_else(|_| self.library.again()?.asset(asset));
                let mut bytes = read.map_err(|e| io::Error::other(e.to_string()))?;
                bytes.truncate(most);
                Ok(bytes)
            }
        }
    }
}

pub(super) fn write(library: &LibraryFile, folder: &Path) -> Result<Findings, LibraryError> {
    let failed = |at: &Path, e: &io::Error| LibraryError::Refused(format!("{} can't be written: {e}", at.display()));
    if disk::exists(folder) && !disk::is_empty_folder(folder).map_err(|e| failed(folder, &e))? {
        return Err(LibraryError::Refused("the folder has something in it, and nothing is written over: name a new one".into()));
    }
    let mut from = Folded::of(library);
    let mut findings = std::mem::take(&mut from.findings);
    for path in from.files.keys() {
        // Pictures are the only ones that can fail.
        let bytes = match from.read(path, u64::MAX) {
            Ok(bytes) => bytes,
            Err(e) => {
                left_out(&mut findings, &clip(path), &e.to_string());
                continue;
            }
        };
        let at = path.split('/').fold(folder.to_path_buf(), |p, n| p.join(n));
        disk::create_dir_all(&disk::parent_dir(&at)).and_then(|()| disk::write(&at, &bytes)).map_err(|e| failed(&at, &e))?;
    }
    Ok(findings)
}
