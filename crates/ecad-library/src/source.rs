//! A library's source folder read into its contents.
//!
//! # Semantics
//! - Which file holds what follows from its name and its folder ([`PLACES`]). Everything else stands there for people and is not read;
//!   a name that starts with a dot is passed over.
//! - The folder is listed first and read after, so one that is too large is refused before it is read. Each file is read once.
//! - A link is not followed, whichever way it leads, and a name that would lead out of the folder refuses the library.
//! - A file that can't be read is left out and named, and the others are read.
//!
//! It reaches no disk: whoever asks hands in a [`Folder`], of which [`Disk`](crate::disk::Disk) is one.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::ops::Range;
use std::sync::Arc;

use ecad_model::naming::words::{Word, flag};
use ecad_model::objects::devices::PoleKind;
use ecad_model::objects::{shipped_reports, shipped_title_block};
use ecad_model::registry::data::MAX_BYTES;
use ecad_model::{Language, LibraryId, SymbolFamily};
use toml::de::{DeTable, DeValue};

use crate::contents::{About, Contents, DefaultValue, Header, Kept, Other, Picture, Placed, Symbol, Version};
use crate::findings::{Findings, Place, Weight, line};
use crate::lists::{Listed, Listing, each_list};
use crate::rules::{self, Head, Top, clip};
use crate::table::rows;
use crate::text;

/// The most files a source folder has.
pub const MAX_FILES: usize = 10_000;
/// The most bytes of one CSV file (32 MB).
pub const MAX_CSV: u64 = 32 << 20;
/// The most bytes of all its files together (256 MB).
pub const MAX_ALL: u64 = 256 << 20;
/// How deep its folders go.
const MAX_DEEP: usize = 8;

/// The files of a folder, wherever they are kept. Paths are from its top, with `/` between folders; the top itself is empty.
pub trait Folder {
    /// What stands directly in `folder`. A link is a link, whatever it leads to.
    ///
    /// # Errors
    /// It can't be listed.
    fn list(&self, folder: &str) -> io::Result<Vec<Entry>>;

    /// The first `most` bytes of `file`, or all of it when it has fewer. It never reads outside the folder.
    ///
    /// # Errors
    /// It can't be read.
    fn read(&self, file: &str, most: u64) -> io::Result<Vec<u8>>;
}

/// Something in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is: What,
}

/// What an [`Entry`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Folder,
    /// A file, with its bytes.
    File(u64),
    Link,
    /// Anything else, such as a device.
    Other,
}

/// What reading took.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub files: usize,
    pub bytes: u64,
    /// Rows of tables.
    pub rows: usize,
}

/// A library that was read, with what is wrong in it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Opened {
    pub contents: Contents,
    pub findings: Findings,
    pub tally: Tally,
    /// The keys of the default values that neither it nor what it stands on gives: with any, it can't be a standard. The check finds them,
    /// of a standard alone.
    pub lacks: Vec<String>,
}

/// What a file holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Holds {
    Header,
    Defaults,
    Symbols,
    List(Listed),
    Parts,
    PartTerminals,
    /// A table, or a TOML file, of which only the form is checked: what stands in it has no meaning in the program yet.
    OtherTable,
    OtherText,
    Reports,
    TitleBlocks,
    Pictures,
}

impl Holds {
    fn endings(self) -> &'static [&'static str] {
        match self {
            Holds::Header | Holds::Defaults | Holds::Symbols | Holds::OtherText | Holds::Reports | Holds::TitleBlocks => &["toml"],
            Holds::List(_) | Holds::Parts | Holds::PartTerminals | Holds::OtherTable => &["csv"],
            Holds::Pictures => &["png", "jpg", "jpeg", "pdf"],
        }
    }
}

pub(crate) const HEADER: &str = "library.toml";

/// The files at the top and the folders, a folder with a `/` after its name. The lists stand beside them ([`Listed::file`]).
const PLACES: &[(&str, Holds)] = &[
    (HEADER, Holds::Header),
    ("defaults.toml", Holds::Defaults),
    ("symbols/", Holds::Symbols),
    ("cables.csv", Holds::OtherTable),
    ("wire_types.csv", Holds::OtherTable),
    ("glands.csv", Holds::OtherTable),
    ("parts/", Holds::Parts),
    ("part_terminals/", Holds::PartTerminals),
    ("title_blocks/", Holds::TitleBlocks),
    ("reports/", Holds::Reports),
    ("snippets/", Holds::OtherText),
    ("images/", Holds::Pictures),
];
/// What the file or the folder `name` holds.
fn holds(name: &str) -> Option<Holds> {
    let list = || Listed::ALL.into_iter().find(|l| l.file() == name).map(Holds::List);
    PLACES.iter().find(|(n, _)| *n == name).map(|(_, holds)| *holds).or_else(list)
}

/// What a library will also hold. How it is written is not settled, so a file of that name is not read, and that is said.
const NOT_READ_YET: &[&str] = &["rails", "trunking"];
/// Files for people.
const FOR_PEOPLE: &[&str] = &["README.md", "LICENSE", "LICENSE.md", "LICENSE.txt", "CHANGELOG.md"];

/// How a picture or a data sheet starts, and its media type.
const PICTURES: &[(&[u8], &str)] = &[(b"\x89PNG\r\n\x1a\n", "image/png"), (&[0xff, 0xd8, 0xff], "image/jpeg"), (b"%PDF-", "application/pdf")];

/// Whether `path` is where a library has a file that is kept whole, or a picture.
pub(crate) fn is_kept_at(path: &str, picture: bool) -> bool {
    let ending = path.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    let top = path.split_once('/').map_or_else(|| path.to_string(), |(top, _)| format!("{top}/"));
    path.split('/').count() <= MAX_DEEP
        && path.split('/').all(|n| is_a_name(n) && !n.starts_with('.'))
        && PLACES.iter().any(|(at, holds)| {
            let kind = if picture {
                *holds == Holds::Pictures
            } else {
                matches!(holds, Holds::OtherTable | Holds::OtherText | Holds::Reports | Holds::TitleBlocks)
            };
            *at == top && kind && holds.endings().contains(&ending.as_str())
        })
}

fn whole_file<T>(file: &Arc<str>, is: T) -> Placed<T> {
    Placed { file: file.clone(), place: Place::File, is }
}

/// Whether `name` is one name, and not a way to somewhere else on any system.
fn is_a_name(name: &str) -> bool {
    !name.is_empty() && name != ".." && name != "." && !name.contains(['/', '\\', ':']) && !name.chars().any(char::is_control)
}

/// Goes through a folder without reading a file.
struct Walk<'a> {
    folder: &'a dyn Folder,
    findings: &'a mut Findings,
    files: Vec<(String, u64, Holds)>,
    bytes: u64,
}

impl Walk<'_> {
    /// What stands in `folder`, in order of its name, without what is hidden. A link, or a name that leads elsewhere, is a refusal.
    fn list(&mut self, folder: &str) -> Vec<(String, Entry)> {
        let mut here = match self.folder.list(folder) {
            Ok(here) => here,
            Err(e) => {
                let (weight, name) = if folder.is_empty() { (Weight::Refused, "the folder") } else { (Weight::LeftOut, folder) };
                self.findings.say(weight, (&name.into(), Place::File), format!("it can't be opened: {e}"), "");
                return Vec::new();
            }
        };
        here.sort_by(|a, b| a.name.cmp(&b.name));
        here.retain(|e| e.name == ".." || !e.name.starts_with('.'));
        let mut out = Vec::new();
        for e in here {
            let path = if folder.is_empty() { e.name.clone() } else { format!("{folder}/{}", e.name) };
            let at: Arc<str> = clip(&path).into();
            if !is_a_name(&e.name) {
                self.findings.say(Weight::Refused, (&at, Place::File), "its name leads out of the folder", "Give it another name");
            } else if e.is == What::Link {
                self.findings.say(Weight::Refused, (&at, Place::File), "it is a link, and may lead out of the folder", "Put the file itself there");
            } else {
                out.push((path, e));
            }
        }
        out
    }

    fn top(&mut self) {
        for (path, e) in self.list("") {
            let name = if e.is == What::Folder { format!("{path}/") } else { path.clone() };
            match (holds(&name), e.is) {
                (Some(holds), What::Folder) => self.below(&path, holds, 1),
                (Some(holds), What::File(bytes)) => self.file(path, bytes, holds),
                _ if FOR_PEOPLE.contains(&path.as_str()) => {}
                _ if NOT_READ_YET.contains(&path.split('.').next().unwrap_or_default()) => {
                    let at: Arc<str> = path.into();
                    self.findings.say(Weight::Note, (&at, Place::File), "it has its place in a library, and is not read yet", "");
                }
                _ => {
                    let at: Arc<str> = path.into();
                    self.findings.say(Weight::Note, (&at, Place::File), "it is not one of a library's files, and is not read", "");
                }
            }
        }
    }

    fn below(&mut self, folder: &str, holds: Holds, deep: usize) {
        for (path, e) in self.list(folder) {
            let at: Arc<str> = path.as_str().into();
            match e.is {
                What::Folder if deep == MAX_DEEP => {
                    self.findings.say(Weight::LeftOut, (&at, Place::File), format!("it is more than {MAX_DEEP} folders deep"), "Move it up");
                }
                What::Folder => self.below(&path, holds, deep + 1),
                What::File(bytes) => {
                    let ending = path.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
                    if holds.endings().contains(&ending.as_str()) {
                        self.file(path, bytes, holds);
                    } else if !FOR_PEOPLE.contains(&e.name.as_str()) {
                        let write = format!("Save it as .{}", holds.endings().join(" or ."));
                        self.findings.say(Weight::LeftOut, (&at, Place::File), "a file of this kind is not read here", write);
                    }
                }
                What::Link | What::Other => self.findings.say(Weight::LeftOut, (&at, Place::File), "it is no file", ""),
            }
            if self.files.len() > MAX_FILES {
                return;
            }
        }
    }

    fn file(&mut self, path: String, bytes: u64, holds: Holds) {
        self.bytes = self.bytes.saturating_add(bytes);
        self.files.push((path, bytes, holds));
    }
}

/// Reads the library whose source is `folder`. What is wrong in single things is found; how they fit together is [`crate::check`]'s.
pub fn read(folder: &dyn Folder) -> Opened {
    let mut out = Opened::default();
    let mut walk = Walk { folder, findings: &mut out.findings, files: Vec::new(), bytes: 0 };
    walk.top();
    let (mut files, bytes) = (walk.files, walk.bytes);
    let all: Arc<str> = "the folder".into();
    if files.len() > MAX_FILES {
        out.findings.say(Weight::Refused, (&all, Place::File), format!("it has more than {MAX_FILES} files"), "Make two libraries of it");
    }
    if bytes > MAX_ALL {
        let what = format!("its files have more than {} MB together", MAX_ALL >> 20);
        out.findings.say(Weight::Refused, (&all, Place::File), what, "Make two libraries of it");
    }
    if !out.findings.refused() && !files.iter().any(|(_, _, h)| *h == Holds::Header) {
        out.findings.say(Weight::Refused, (&HEADER.into(), Place::File), "it is not there", "Write one: it says who the library is");
    }
    // The header first: nothing is read of a library it refuses.
    files.sort_by_key(|(_, _, holds)| *holds != Holds::Header);
    let mut unread = BTreeSet::new();
    for (path, bytes, holds) in files {
        if out.findings.refused() {
            break;
        }
        let file: Arc<str> = path.as_str().into();
        out.file(folder, &file, bytes, holds);
        if matches!(holds, Holds::OtherTable | Holds::OtherText) {
            unread.insert(path.split('/').next().unwrap_or_default().to_string());
        }
    }
    for name in unread {
        out.findings.say(Weight::Note, (&name.into(), Place::File), "only its form is checked: the program does not use what stands in it yet", "");
    }
    out
}

impl Opened {
    /// The bytes of `file`, `most` at most.
    fn bytes(&mut self, folder: &dyn Folder, file: &Arc<str>, most: u64, weight: Weight) -> Option<Vec<u8>> {
        self.tally.files += 1;
        match folder.read(file, most) {
            Ok(b) => {
                self.tally.bytes += u64::try_from(b.len()).unwrap_or(u64::MAX);
                Some(b)
            }
            Err(e) => {
                self.findings.say(weight, (file, Place::File), format!("it can't be read: {e}"), "");
                None
            }
        }
    }

    fn file(&mut self, folder: &dyn Folder, file: &Arc<str>, listed: u64, holds: Holds) {
        let weight = if holds == Holds::Header { Weight::Refused } else { Weight::LeftOut };
        if holds == Holds::Pictures {
            let Some(head) = self.bytes(folder, file, 8, weight) else { return };
            match PICTURES.iter().find(|(starts, _)| head.starts_with(starts)) {
                Some((_, media)) => self.contents.pictures.push(whole_file(file, Picture { media })),
                None => self.findings.say(weight, (file, Place::File), "it is no PNG or JPEG picture, and no PDF", "Save it as one of them"),
            }
            return;
        }
        let toml = holds.endings() == ["toml"];
        let most = if toml { MAX_BYTES as u64 } else { MAX_CSV };
        let too_large = |findings: &mut Findings| {
            let what = format!("it has more than {} kB", most >> 10);
            findings.say(weight, (file, Place::File), what, "Make it smaller, or two of it");
        };
        if listed > most {
            return too_large(&mut self.findings);
        }
        let Some(bytes) = self.bytes(folder, file, most + 1, weight) else { return };
        // It may have grown since it was listed.
        if bytes.len() as u64 > most {
            return too_large(&mut self.findings);
        }
        let Ok(text) = str::from_utf8(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes)) else {
            self.findings.say(weight, (file, Place::File), "it is not in UTF-8", "Save it as UTF-8 (a spreadsheet calls it CSV UTF-8)");
            return;
        };
        let Opened { contents, findings, tally, .. } = self;
        let mut count = 0;
        match holds {
            Holds::List(list) => each_list!(list, T => T::of_mut(contents).extend(rows(file, text, findings, &mut count))),
            Holds::Parts => contents.parts.extend(rows(file, text, findings, &mut count)),
            Holds::PartTerminals => contents.part_terminals.extend(rows(file, text, findings, &mut count)),
            Holds::OtherTable => {
                contents.others.extend(rows::<Other>(file, text, findings, &mut count));
                if !text.trim().is_empty() {
                    contents.kept.push(whole_file(file, Kept { text: text.to_string() }));
                }
            }
            Holds::Header | Holds::Defaults | Holds::Symbols | Holds::OtherText | Holds::Reports | Holds::TitleBlocks | Holds::Pictures => {
                match DeTable::parse(text) {
                    Err(e) => {
                        let place = e.span().map_or(Place::File, |at| line(text, &at));
                        findings.say(weight, (file, place), e.message(), "");
                    }
                    Ok(t) => match holds {
                        Holds::Header => contents.header = header(file, text, t.get_ref(), findings),
                        Holds::Defaults => contents.defaults = defaults(file, text, t.get_ref(), findings),
                        Holds::OtherText => contents.kept.push(whole_file(file, Kept { text: text.to_string() })),
                        Holds::Reports | Holds::TitleBlocks => {
                            let reads = if holds == Holds::Reports { report(file, text, findings) } else { title_block(file, text, findings) };
                            if reads {
                                contents.kept.push(whole_file(file, Kept { text: text.to_string() }));
                            }
                        }
                        Holds::Symbols => contents.symbols.extend(symbol(file, text, t.get_ref(), findings)),
                        _ => {}
                    },
                }
            }
        }
        tally.rows += count;
    }
}

/// Whether the file `text` of a report reads. What is wrong is found, and so is that the program does not offer one of this key yet.
fn report(file: &Arc<str>, text: &str, findings: &mut Findings) -> bool {
    let named = named(file);
    match shipped_reports::read(text) {
        Err(e) => findings.say(Weight::LeftOut, (file, line(text, &e.at)), e.what, e.write),
        Ok(r) if r.key != named => {
            findings.say(
                Weight::LeftOut,
                (file, Place::File),
                format!("its key is `{}`, and the file is named after it", clip(&r.key)),
                "Name both alike",
            );
        }
        Ok(r) => {
            if r.id.is_none() {
                findings.say(Weight::Note, (file, Place::File), "the program offers no report of this key yet", "");
            }
            return true;
        }
    }
    false
}

/// Whether the file `text` of a title block reads. What is wrong is found.
fn title_block(file: &Arc<str>, text: &str, findings: &mut Findings) -> bool {
    match shipped_title_block::read(text) {
        Err(e) => findings.say(Weight::LeftOut, (file, line(text, &e.at)), e.what, e.write),
        Ok(b) if b.key != named(file) => {
            let what = format!("its key is `{}`, and the file is named after it", clip(&b.key));
            findings.say(Weight::LeftOut, (file, Place::File), what, "Name both alike");
        }
        Ok(_) => return true,
    }
    false
}

/// What `file` is called, without its folder and its ending.
fn named(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or_default();
    name.rsplit_once('.').map_or(name, |(n, _)| n)
}

pub(crate) fn header(file: &Arc<str>, text: &str, t: &DeTable<'_>, findings: &mut Findings) -> Option<Header> {
    let mut faults = Vec::new();
    let head = rules::header(t, &mut faults);
    for f in faults {
        findings.say(f.weight, (file, line(text, &f.at)), f.what, f.write);
    }
    let Head { id, short, name, version, made_by, language, stands_on, licence, from, may_be_shared, uses } = head?;
    let language = language.and_then(|(word, at)| {
        let read = Language::parse(&word);
        if read.is_none() {
            let what = format!("`language`: `{}` is not known, and english is taken", clip(&word));
            findings.say(Weight::LeftOut, (file, line(text, &at)), what, format!("Write one of {}", Language::WORDS.join(", ")));
        }
        read
    });
    let may_be_shared = may_be_shared.and_then(|(word, at)| {
        let read = flag(&word);
        if read.is_none() {
            let what = format!("`may_be_shared`: `{}` is not yes or no", clip(&word));
            findings.say(Weight::LeftOut, (file, line(text, &at)), what, "Write \"yes\", \"no\" or \"\"");
        }
        read
    });
    Some(Header {
        id: LibraryId(id),
        short,
        name,
        version: Version::new(&version)?,
        made_by,
        language: language.unwrap_or_default(),
        stands_on: stands_on.map(LibraryId),
        licence,
        from,
        may_be_shared,
        uses: uses.into_iter().map(|(word, id)| (word, LibraryId(id))).collect(),
    })
}

/// What the top of a symbol's file says; what is wrong with it is found.
pub(crate) fn about(file: &Arc<str>, text: &str, t: &DeTable<'_>, findings: &mut Findings) -> Option<About> {
    let top = match rules::symbol(t, named(file)) {
        Ok(top) => top,
        Err(f) => {
            findings.say(f.weight, (file, line(text, &f.at)), f.what, f.write);
            return None;
        }
    };
    let Top { key, number, version, name, names, search, group, letter, joins, poles, may_stay_unwired, needs_wire, replaces, was, size_of } = top;
    let Some(group) = SymbolFamily::parse(&group) else {
        let what = format!("`group`: `{}` is not known", clip(&group));
        findings.say(Weight::LeftOut, (file, Place::File), what, format!("Write one of {}", SymbolFamily::WORDS.join(", ")));
        return None;
    };
    let mut translated = BTreeMap::new();
    for (word, name) in names {
        match Language::parse(&word) {
            Some(l) => {
                translated.insert(l, name);
            }
            None => {
                let what = format!("`names`: `{}` is not a language", clip(&word));
                findings.say(Weight::LeftOut, (file, Place::File), what, format!("Write one of {}", Language::WORDS.join(", ")));
            }
        }
    }
    let poles = poles.iter().filter_map(|(k, power)| PoleKind::parse(k).map(|k| (k, *power))).collect();
    let names = translated;
    Some(About { key, number, version, name, names, search, group, letter, joins, poles, may_stay_unwired, needs_wire, replaces, was, size_of })
}

pub(crate) fn symbol(file: &Arc<str>, text: &str, t: &DeTable<'_>, findings: &mut Findings) -> Option<Placed<Symbol>> {
    let about = about(file, text, t, findings)?;
    let definition = match crate::read::definition(file, text) {
        Ok(d) => d,
        Err(e) => {
            findings.say(Weight::LeftOut, (file, e.line.map_or(Place::File, Place::Line)), e.why, "");
            return None;
        }
    };
    let Some(mut written) = plain_table(t) else {
        findings.say(Weight::LeftOut, (file, Place::File), "a date, or a number that is too large, is in it", "Take it out");
        return None;
    };
    // A name in what is no language was left out above.
    if let Some(toml::Value::Table(names)) = written.get_mut("names") {
        names.retain(|word, _| Language::parse(word).is_some());
        if names.is_empty() {
            written.remove("names");
        }
    }
    Some(whole_file(file, Symbol { about, definition, written }))
}

/// The sections of a file of default values.
const SECTIONS: &[&str] = &["values", "fields", "styles"];

/// The default values `t` gives, each with its line.
fn defaults(file: &Arc<str>, text: &str, t: &DeTable<'_>, findings: &mut Findings) -> Vec<Placed<DefaultValue>> {
    let mut out = Vec::new();
    for (section, v) in t.iter() {
        let at = |r| (file, line(text, &r));
        let named = section.get_ref().as_ref();
        let Some(under) = v.get_ref().as_table().filter(|_| SECTIONS.contains(&named)) else {
            let what = format!("`{}` is not a section of default values, and is not read", clip(named));
            findings.say(Weight::LeftOut, at(section.span()), what, format!("The sections are [{}]", SECTIONS.join("], [")));
            continue;
        };
        let mut found = Vec::new();
        leaves(named, under, named != "values", &mut found);
        for (key, line_of, v) in found {
            let place = line(text, &line_of);
            // A key of a value may not be taken for a field of a style.
            let mixed = named == "values" && SECTIONS.iter().any(|s| key.starts_with(&format!("{s}.")));
            match plain(v).filter(|_| !mixed) {
                Some(is) => out.push(Placed { file: file.clone(), place, is: DefaultValue { key, is } }),
                None => findings.say(Weight::LeftOut, (file, place), format!("`{}` is not a value that is known", clip(&key)), ""),
            }
        }
    }
    out
}

/// Every value under `t`, by its key and its place: below the tables of it when they are sections too (`deep`).
fn leaves<'t>(named: &str, t: &'t DeTable<'_>, deep: bool, out: &mut Vec<(String, Range<usize>, &'t DeValue<'t>)>) {
    for (k, v) in t.iter() {
        let key = if deep { format!("{named}.{}", text::key(k.get_ref())) } else { k.get_ref().to_string() };
        match v.get_ref().as_table().filter(|_| deep) {
            Some(under) => leaves(&key, under, deep, out),
            None => out.push((key, k.span(), v.get_ref())),
        }
    }
}

/// `v` without its places; `None` when a date, or a number too large, is in it.
fn plain(v: &DeValue<'_>) -> Option<toml::Value> {
    Some(match v {
        DeValue::String(s) => toml::Value::String(s.to_string()),
        DeValue::Integer(_) => toml::Value::Integer(rules::integer(v)?),
        DeValue::Float(f) => toml::Value::Float(f.as_str().replace('_', "").parse().ok().filter(|x: &f64| x.is_finite())?),
        DeValue::Boolean(b) => toml::Value::Boolean(*b),
        DeValue::Datetime(_) => return None,
        DeValue::Array(a) => toml::Value::Array(a.iter().map(|v| plain(v.get_ref())).collect::<Option<_>>()?),
        DeValue::Table(t) => toml::Value::Table(plain_table(t)?),
    })
}

fn plain_table(t: &DeTable<'_>) -> Option<toml::Table> {
    t.iter().map(|(k, v)| Some((k.get_ref().to_string(), plain(v.get_ref())?))).collect()
}
