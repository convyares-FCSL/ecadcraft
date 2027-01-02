//! The built-in values as data.
//!
//! Every registry entry's built-in value, every style field's built-in and every built-in style's
//! field values come from the libraries in the program, as files of values ([`Values`]) that the sets of entries ([`DataSet`]) share. Only
//! values: an entry's kind, range, levels and words stay in its Rust [`Entry`], so no library can widen what is allowed.
//!
//! # Semantics
//! - [`load_in`] reads one file for the entries of one set. It never panics
//!   and never gives a value outside its entry's range: a file too large or nested too deep is
//!   refused before parsing, a syntax error refuses the whole file, an unknown key is listed and
//!   ignored, a value of the wrong kind or out of range is listed and left out, so the layer below
//!   is used.
//! - The files are made and parsed once, on first use, for all the sets that read them. The first that gives a value is taken, so the nearest
//!   layer stands first. Each entry, field and built-in style keeps
//!   its own value in a [`Slot`] that names its data set, filled on its first read, so resolving is
//!   a field read after that: no hashing by key on the hot path.
//! - Values that other things of a library say, such as the tag letter of a symbol, are made and parsed when a value is in none of the files
//!   ([`DataSet::with_later`]), so that nobody waits for them who asks for something else.
//! - A built-in that still fails to load (not reachable in a tested build: tests check every
//!   file) takes its kind's safe value ([`safe_value`]) and is listed by [`DataSet::problems`],
//!   which Checks reports as `defaults-damaged`.
//!
//! Excluded: loading a company file from disk, numbered built-in sets, and `miette` reports (the
//! errors already carry the file and the byte span it needs).

use std::fmt;
use std::ops::Range;
use std::sync::OnceLock;

use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::objects::library::LayerCopy;
use crate::objects::styles::{StyleRecord, StyleRef};
use crate::registry::styles::{Builtin as BuiltinStyle, Catalogue, Field, Refused};
use crate::registry::{Entry, Kind, Value, parse_value};

/// The largest file [`load_in`] parses: a guard, not a preference.
pub const MAX_BYTES: usize = 256 * 1024;
/// The deepest nesting [`load_in`] parses: brackets, braces and dotted keys.
pub const MAX_DEPTH: usize = 16;
/// The unknown keys listed one by one; the rest are counted in one problem.
pub const MAX_LISTED: usize = 50;

/// A problem with a defaults file. Each names the file and, where it has one, the byte span the
/// TOML parser reports (what a `miette` report underlines).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DefaultsError {
    #[error("{file}: {bytes} bytes, more than {MAX_BYTES}")]
    TooLarge { file: String, bytes: usize },
    #[error("{file}: nested deeper than {MAX_DEPTH} at byte {}", span.start)]
    TooDeep { file: String, span: Range<usize> },
    #[error("{file}:{line}:{column}: {message}")]
    Syntax { file: String, line: usize, column: usize, message: String, span: Range<usize> },
    #[error("{file}: unknown key `{key}`")]
    UnknownKey { file: String, key: String, span: Range<usize> },
    #[error("{file}: and {count} more unknown keys")]
    MoreUnknownKeys { file: String, count: usize },
    #[error("{file}: `{key}` should be {expected}")]
    WrongKind { file: String, key: String, expected: &'static str, span: Range<usize> },
    #[error("{file}: `{key}` is out of range or not allowed")]
    OutOfRange { file: String, key: String, span: Range<usize> },
    #[error("{file}: `{key}` has no value")]
    Missing { file: String, key: String },
}

/// Files of values, made when one is first wanted and parsed once: the nearest layer first.
pub struct Values {
    /// Gives each file as its name and its text.
    texts: fn() -> Vec<(&'static str, &'static str)>,
    loaded: OnceLock<Vec<Loaded<'static>>>,
}

impl fmt::Debug for Values {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.loaded.get().into_iter().flatten().map(|l| &l.file)).finish()
    }
}

impl Values {
    /// The files `texts` gives, each as its name and its text.
    pub const fn new(texts: fn() -> Vec<(&'static str, &'static str)>) -> Self {
        Values { texts, loaded: OnceLock::new() }
    }

    /// The files, parsed once. Their problems are those of a whole file: what its keys are depends on the set that reads it.
    pub fn loaded(&'static self) -> &'static [Loaded<'static>] {
        self.loaded.get_or_init(|| (self.texts)().into_iter().map(|(name, text)| parsed(name, text)).collect())
    }
}

/// One crate's entries and catalogues, and the files their built-ins are in.
pub struct DataSet {
    /// The files, which other sets may read too.
    values: &'static Values,
    /// The crate's registry entries, one list per area.
    pub lists: &'static [&'static [&'static Entry]],
    /// Entries with a built-in value in these files that are not listed in the registry (a field
    /// of a style read as an entry).
    pub unlisted: &'static [&'static Entry],
    /// The crate's style catalogues.
    pub catalogues: &'static [&'static Catalogue],
    /// Values that are made only when one is in none of the files. They are of entries of this set, and no fields or styles.
    later: Option<&'static Values>,
    problems: OnceLock<Vec<DefaultsError>>,
}

impl fmt::Debug for DataSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.entries().map(|e| e.key)).finish()
    }
}

impl DataSet {
    /// A data set whose values are in `values`.
    pub const fn new(
        values: &'static Values, lists: &'static [&'static [&'static Entry]], unlisted: &'static [&'static Entry],
        catalogues: &'static [&'static Catalogue],
    ) -> Self {
        DataSet { values, lists, unlisted, catalogues, later: None, problems: OnceLock::new() }
    }

    /// The same set with values that are made only when one is in none of the files.
    pub const fn with_later(mut self, later: &'static Values) -> Self {
        self.later = Some(later);
        self
    }

    fn later(&self) -> &'static [Loaded<'static>] {
        self.later.map_or(&[], Values::loaded)
    }

    /// Whether the value of `entry` is said by another thing of a library, so that no file of values has to.
    fn is_later(&self, entry: &Entry) -> bool {
        self.later().iter().any(|f| f.has(entry.key))
    }

    /// The keys a file of values has for this set, each as a library writes it: of its entries (`text.tag.show`), but for those whose
    /// value another thing says, and of the fields of its styles (`fields.text.height`).
    pub fn keys(&'static self) -> impl Iterator<Item = String> {
        let entries = self.valued().filter(|e| !self.is_later(e)).map(|e| e.key.to_string());
        entries.chain(self.fields().map(|(c, f)| format!("fields.{}.{}", c.catalogue, f.key)))
    }

    /// The fields that the files give the styles of this set.
    fn style_keys(&'static self) -> impl Iterator<Item = String> {
        let styles = self.catalogues.iter().flat_map(|c| c.builtins.iter().map(move |b| (*c, b)));
        let fields = styles.flat_map(|(c, b)| c.fields.iter().map(move |f| (c, b, f)));
        let said =
            |(c, b, f): &(&Catalogue, &BuiltinStyle, &Field)| self.values.loaded().iter().any(|x| x.field_value(c, Some(b.id), f.key).is_some());
        fields.filter(said).map(|(c, b, f)| format!("styles.{}.{}.{}", c.catalogue, b.id, f.key))
    }

    /// The fields of the styles, whose built-ins stand in the files.
    fn fields(&self) -> impl Iterator<Item = (&'static Catalogue, &'static Field)> + use<> {
        let of = |c: &'static Catalogue| c.fields.iter().map(move |f| (c, f));
        self.catalogues.iter().copied().flat_map(of)
    }

    /// The registry entries of this set, in list order.
    pub fn entries(&self) -> impl Iterator<Item = &'static Entry> + use<> {
        let lists = self.lists;
        lists.iter().copied().flatten().copied()
    }

    /// Every entry with a built-in value in these files: the listed ones and the unlisted ones.
    pub fn valued(&self) -> impl Iterator<Item = &'static Entry> + use<> {
        let unlisted = self.unlisted;
        self.entries().chain(unlisted.iter().copied())
    }

    /// The listed or unlisted entry with this key.
    pub fn find(&self, key: &str) -> Option<&'static Entry> {
        self.valued().find(|e| e.key == key)
    }

    /// `entry`'s built-in value from the data (what [`Entry::builtin`] caches).
    pub fn builtin_value(&'static self, entry: &Entry) -> Value<'static> {
        let in_files = self.values.loaded().iter().find_map(|f| f.value(entry));
        in_files.or_else(|| self.later().iter().find_map(|f| f.value(entry))).unwrap_or_else(|| safe_value(entry.kind))
    }

    /// The catalogue of this set that declares `f`.
    fn catalogue_of_field(&self, f: &Field) -> Option<&'static Catalogue> {
        self.catalogues.iter().copied().find(|c| c.fields.iter().any(|g| std::ptr::eq(g, f)))
    }

    /// `f`'s built-in value from the data (what [`Field::builtin`] caches).
    pub fn field_builtin(&'static self, f: &Field) -> Value<'static> {
        let Some(cat) = self.catalogue_of_field(f) else { return safe_value(f.kind) };
        self.values.loaded().iter().find_map(|file| file.field_value(cat, None, f.key)).unwrap_or_else(|| safe_value(f.kind))
    }

    /// Built-in style `b`'s field values from the data, in its catalogue's field order (what
    /// [`BuiltinStyle::values`] caches), with the catalogue's own adjustment applied.
    pub fn style_values(&'static self, b: &BuiltinStyle) -> Vec<(&'static str, Value<'static>)> {
        let Some(cat) = self.catalogues.iter().copied().find(|c| c.builtins.iter().any(|x| std::ptr::eq(x, b))) else {
            return Vec::new();
        };
        cat.fields
            .iter()
            .filter_map(|f| self.values.loaded().iter().find_map(|file| file.field_value(cat, Some(b.id), f.key)).map(|v| (f.key, v)))
            .collect()
    }

    /// The data's problems: each file's, then each entry or style field with no value in any file.
    /// Empty in a tested build; Checks reports any as `defaults-damaged`.
    ///
    /// A key of the files that this set does not know may be another set's, so that is not said here: the checker of libraries says it.
    pub fn problems(&'static self) -> &'static [DefaultsError] {
        self.problems.get_or_init(|| {
            let (files, later) = (self.values.loaded(), self.later());
            let of = |f: &Loaded<'_>| {
                let own = f.table.iter().flat_map(|t| check(self, &f.file, t));
                f.problems.iter().cloned().chain(own).collect::<Vec<_>>()
            };
            let strange = |p: &DefaultsError| matches!(p, DefaultsError::UnknownKey { .. } | DefaultsError::MoreUnknownKeys { .. });
            let mut out: Vec<DefaultsError> = files.iter().flat_map(of).filter(|p| !strange(p)).collect();
            out.extend(later.iter().flat_map(of));
            // The lowest layer gives the last answer.
            let last = files.last().map(|f| f.file.as_str()).unwrap_or_default();
            let mut missing = |key: String| out.push(DefaultsError::Missing { file: last.to_string(), key });
            self.valued().filter(|e| !files.iter().chain(later).any(|f| f.has(e.key))).for_each(|e| missing(e.key.to_string()));
            let gone = |c: &Catalogue, f: &Field| !files.iter().any(|file| file.has_field(crate::Word::word(c.catalogue), f.key));
            self.fields().filter(|(c, f)| gone(c, f)).for_each(|(c, f)| missing(format!("fields.{}.{}", c.catalogue, f.key)));
            out
        })
    }
}

/// Every crate's data sets together: the whole registry, as the `defaults` and `style` commands,
/// the Standard page and Checks see it. The crate that knows every set builds it; code that
/// needs one entry or catalogue it declares names that directly.
#[derive(Debug)]
pub struct Registry {
    sets: &'static [&'static DataSet],
}

impl Registry {
    /// The registry of `sets`, in listing order.
    pub const fn new(sets: &'static [&'static DataSet]) -> Self {
        Registry { sets }
    }

    /// Its data sets.
    pub fn sets(&self) -> impl Iterator<Item = &'static DataSet> + use<> {
        self.sets.iter().copied()
    }

    /// Every listed entry, set by set.
    pub fn entries(&self) -> impl Iterator<Item = &'static Entry> + use<> {
        self.sets().flat_map(DataSet::entries)
    }

    /// The listed entry with this key.
    pub fn find(&self, key: &str) -> Option<&'static Entry> {
        self.entries().find(|e| e.key == key)
    }

    /// The entry with this key, whether a list shows it or not.
    pub fn known(&self, key: &str) -> Option<&'static Entry> {
        self.sets().find_map(|s| s.find(key))
    }

    /// Every key that the layers of a standard have to give a value for: those of [`DataSet::keys`], and each field that a library of the
    /// program gives a style of the program (`styles.gland.m12.size`), as the style is offered with any standard.
    pub fn keys(&self) -> impl Iterator<Item = String> {
        self.sets().flat_map(|s| s.keys().chain(s.style_keys()))
    }

    /// Every style catalogue, set by set.
    pub fn catalogues(&self) -> impl Iterator<Item = &'static Catalogue> + use<> {
        self.sets().flat_map(|s| s.catalogues.iter().copied())
    }

    /// The catalogue that describes `c`, if a set declares it.
    pub fn catalogue(&self, c: crate::StyleCatalogue) -> Option<&'static Catalogue> {
        self.catalogues().find(|x| x.catalogue == c)
    }

    /// What each file of the built-in values says, the nearest layer first: a project's copies of the layers that come with the program. A
    /// value that another thing of a library says, as a tag letter, is in the first. The lists are not values, and are left empty.
    ///
    /// # Errors
    /// A file has a value that a style of its catalogue does not take.
    pub fn copies(&self) -> Result<Vec<LayerCopy>, Refused> {
        let files = self.sets().next().map_or(&[][..], |s| s.values.loaded());
        files.iter().enumerate().map(|(at, file)| self.copy(files, at, file)).collect()
    }

    /// What the file of values `text`, called `name`, says: a project's copy of a library that is not the program's. A value that can't be used
    /// is left out. The lists are left empty, as in [`Registry::copies`].
    ///
    /// # Errors
    /// As [`Registry::copies`].
    pub fn copy_of(&self, name: &str, text: &str) -> Result<LayerCopy, Refused> {
        // No other thing of it says a value: what its symbols say is in the symbols.
        self.copy(&[], usize::MAX, &parsed(name, text))
    }

    fn copy(&self, files: &[Loaded<'static>], at: usize, file: &Loaded<'_>) -> Result<LayerCopy, Refused> {
        let mut out = LayerCopy::default();
        for set in self.sets() {
            let said = |e: &Entry| {
                let of_things = || set.later().iter().find_map(|f| f.value(e)).filter(|_| at == 0 && !files.iter().any(|f| f.has(e.key)));
                file.value(e).or_else(of_things)
            };
            out.values.extend(set.valued().filter_map(|e| said(e).map(|v| (e.key.to_string(), v.text()))));
            for (c, f) in set.fields() {
                if let Some(v) = file.field_value(c, None, f.key) {
                    out.field_values.entry(c.catalogue).or_default().insert(f.key.to_string(), v.text());
                }
            }
            for (c, b) in set.catalogues.iter().flat_map(|c| c.builtins.iter().map(move |b| (*c, b))) {
                let mut record = StyleRecord::empty(c.catalogue);
                let mut says = false;
                for f in c.fields {
                    if let Some(v) = file.field_value(c, Some(b.id), f.key) {
                        (c.set)(&mut record.body, f.key, Some(&v.text()))?;
                        says = true;
                    }
                }
                // One that no file says anything of is in the lowest copy as it is, so that what a later version says of it is no news to the project.
                let unsaid = || {
                    at.checked_add(1) == Some(files.len())
                        && !c.fields.iter().any(|f| files.iter().any(|x| x.field_value(c, Some(b.id), f.key).is_some()))
                };
                if says || unsaid() {
                    out.styles.entry(c.catalogue).or_default().insert(StyleRef::Builtin(b.id.to_string()), record);
                }
            }
        }
        Ok(out)
    }

    /// Every set's problems ([`DataSet::problems`]).
    pub fn problems(&self) -> impl Iterator<Item = &'static DefaultsError> + use<> {
        self.sets().flat_map(|s| s.problems().iter())
    }
}

/// A slot that holds a built-in value once it has been read from its data set ([`Entry::builtin`],
/// [`Field::builtin`], [`BuiltinStyle::values`]).
pub struct Slot<T> {
    data: &'static DataSet,
    cell: OnceLock<T>,
}

impl<T: fmt::Debug> fmt::Debug for Slot<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.cell.get().fmt(f)
    }
}

impl<T> Slot<T> {
    /// An empty slot of data set `data`, filled on first read.
    pub const fn new(data: &'static DataSet) -> Self {
        Slot { data, cell: OnceLock::new() }
    }

    /// The data set it reads.
    pub fn data(&self) -> &'static DataSet {
        self.data
    }

    pub(crate) fn get_or_init(&self, f: impl FnOnce() -> T) -> &T {
        self.cell.get_or_init(f)
    }
}

/// One loaded file: its parsed table (none when the file was refused) and its problems.
#[derive(Debug)]
pub struct Loaded<'i> {
    file: String,
    table: Option<DeTable<'i>>,
    problems: Vec<DefaultsError>,
}

impl<'i> Loaded<'i> {
    /// The file's problems, in file order.
    pub fn problems(&self) -> &[DefaultsError] {
        &self.problems
    }

    /// The file's valid value of `entry`, if it sets one.
    pub fn value<'a>(&'a self, entry: &Entry) -> Option<Value<'a>> {
        let v = self.section("values")?.get(entry.key)?;
        convert(entry.kind, v.get_ref(), false).ok()
    }

    /// The file's valid value of field `key` of catalogue `cat`'s built-in style `id`, or, with
    /// `id` `None`, of the field's own built-in.
    pub fn field_value<'a>(&'a self, cat: &Catalogue, id: Option<&str>, key: &str) -> Option<Value<'a>> {
        let f = cat.field(key)?;
        let table = match id {
            Some(id) => sub(sub(self.section("styles")?, crate::Word::word(cat.catalogue))?, id)?,
            None => sub(self.section("fields")?, crate::Word::word(cat.catalogue))?,
        };
        convert(f.kind, table.get(key)?.get_ref(), true).ok()
    }

    /// Whether the file names `key` under `[values]`, valid or not.
    pub fn has(&self, key: &str) -> bool {
        self.section("values").is_some_and(|t| t.get(key).is_some())
    }

    fn has_field(&self, cat: &str, key: &str) -> bool {
        self.section("fields").and_then(|t| sub(t, cat)).is_some_and(|t| t.get(key).is_some())
    }

    fn section(&self, name: &str) -> Option<&DeTable<'i>> {
        sub(self.table.as_ref()?, name)
    }
}

fn sub<'t, 'i>(t: &'t DeTable<'i>, key: &str) -> Option<&'t DeTable<'i>> {
    match t.get(key)?.get_ref() {
        DeValue::Table(t) => Some(t),
        _ => None,
    }
}

/// Read one defaults file named `file`, checked against the entries and catalogues of `set`. Never fails and never panics; see [`Loaded::problems`].
pub fn load_in<'i>(set: &DataSet, file: &str, text: &'i str) -> Loaded<'i> {
    let mut out = parsed(file, text);
    let found = out.table.as_ref().map(|t| check(set, file, t));
    out.problems.extend(found.into_iter().flatten());
    out
}

/// The file `file` parsed. Only what is wrong with the whole of it is found.
fn parsed<'i>(file: &str, text: &'i str) -> Loaded<'i> {
    let mut out = Loaded { file: file.to_string(), table: None, problems: Vec::new() };
    if text.len() > MAX_BYTES {
        out.problems.push(DefaultsError::TooLarge { file: out.file.clone(), bytes: text.len() });
        return out;
    }
    if let Some(at) = too_deep(text) {
        out.problems.push(DefaultsError::TooDeep { file: out.file.clone(), span: at..at + 1 });
        return out;
    }
    match DeTable::parse(text) {
        Ok(t) => out.table = Some(t.into_inner()),
        Err(e) => {
            let span = e.span().unwrap_or(0..0);
            let (line, column) = line_column(text, span.start);
            out.problems.push(DefaultsError::Syntax { file: out.file.clone(), line, column, message: e.message().to_string(), span });
        }
    }
    out
}

/// The problems of a parsed file: unknown keys, wrong kinds, values out of range.
fn check(set: &DataSet, file: &str, t: &DeTable<'_>) -> Vec<DefaultsError> {
    let mut problems = Vec::new();
    let mut unknown = 0usize;
    let mut unknown_key = |problems: &mut Vec<DefaultsError>, key: String, span: Range<usize>| {
        unknown += 1;
        if unknown <= MAX_LISTED {
            problems.push(DefaultsError::UnknownKey { file: file.to_string(), key, span });
        }
    };
    let bad =
        |problems: &mut Vec<DefaultsError>, key: String, kind: Kind, v: &Spanned<DeValue<'_>>, empty: bool| match convert(kind, v.get_ref(), empty) {
            Ok(_) => {}
            Err(Fault::WrongKind(expected)) => problems.push(DefaultsError::WrongKind { file: file.to_string(), key, expected, span: v.span() }),
            Err(Fault::OutOfRange) => problems.push(DefaultsError::OutOfRange { file: file.to_string(), key, span: v.span() }),
        };
    let catalogue =
        |word: &str| <crate::StyleCatalogue as crate::Word>::parse(word).and_then(|c| set.catalogues.iter().copied().find(|x| x.catalogue == c));
    for (k, v) in t.iter() {
        let section = k.get_ref().as_ref();
        let DeValue::Table(body) = v.get_ref() else {
            problems.push(DefaultsError::WrongKind { file: file.to_string(), key: section.to_string(), expected: "a table", span: v.span() });
            continue;
        };
        match section {
            "values" => {
                for (k, v) in body.iter() {
                    let key = k.get_ref().as_ref();
                    match set.find(key) {
                        Some(e) => bad(&mut problems, key.to_string(), e.kind, v, false),
                        None => unknown_key(&mut problems, key.to_string(), k.span()),
                    }
                }
            }
            "fields" => {
                for (c, fields) in body.iter() {
                    let Some((cat, DeValue::Table(fields))) = catalogue(c.get_ref()).map(|cat| (cat, fields.get_ref())) else {
                        unknown_key(&mut problems, format!("fields.{}", c.get_ref()), c.span());
                        continue;
                    };
                    for (k, v) in fields.iter() {
                        let key = format!("fields.{}.{}", cat.catalogue, k.get_ref());
                        match cat.field(k.get_ref()) {
                            Some(f) => bad(&mut problems, key, f.kind, v, true),
                            None => unknown_key(&mut problems, key, k.span()),
                        }
                    }
                }
            }
            "styles" => {
                for (c, ids) in body.iter() {
                    let Some((cat, DeValue::Table(ids))) = catalogue(c.get_ref()).map(|cat| (cat, ids.get_ref())) else {
                        unknown_key(&mut problems, format!("styles.{}", c.get_ref()), c.span());
                        continue;
                    };
                    for (id, fields) in ids.iter() {
                        let known = cat.builtins.iter().any(|b| b.id == id.get_ref().as_ref());
                        let (true, DeValue::Table(fields)) = (known, fields.get_ref()) else {
                            unknown_key(&mut problems, format!("styles.{}.{}", cat.catalogue, id.get_ref()), id.span());
                            continue;
                        };
                        for (k, v) in fields.iter() {
                            let key = format!("styles.{}.{}.{}", cat.catalogue, id.get_ref(), k.get_ref());
                            match cat.field(k.get_ref()) {
                                Some(f) => bad(&mut problems, key, f.kind, v, true),
                                None => unknown_key(&mut problems, key, k.span()),
                            }
                        }
                    }
                }
            }
            other => unknown_key(&mut problems, other.to_string(), k.span()),
        }
    }
    if unknown > MAX_LISTED {
        problems.push(DefaultsError::MoreUnknownKeys { file: file.to_string(), count: unknown - MAX_LISTED });
    }
    problems
}

enum Fault {
    WrongKind(&'static str),
    OutOfRange,
}

/// A TOML value as a value of `kind`. `empty` allows `""` where a style field may say nothing: a text
/// (a wire type's manufacturer), a yes/no nobody has answered, and a figure nobody has given (a wire type's
/// temperature). A length is always there.
fn convert<'a>(kind: Kind, v: &'a DeValue<'_>, empty: bool) -> Result<Value<'a>, Fault> {
    if empty && !matches!(kind, Kind::Length { .. } | Kind::Style(_)) && matches!(v, DeValue::String(s) if s.is_empty()) {
        return Ok(Value::Text(""));
    }
    match kind {
        Kind::Length { min, max } | Kind::Number { min, max } => {
            let x = match v {
                DeValue::Float(f) => f.as_str().replace('_', "").parse::<f64>().map_err(|_| Fault::OutOfRange)?,
                DeValue::Integer(i) => i64::from_str_radix(&i.as_str().replace('_', ""), i.radix()).map_err(|_| Fault::OutOfRange)? as f64,
                _ => return Err(Fault::WrongKind("a number")),
            };
            if !(x.is_finite() && (min..=max).contains(&x)) {
                return Err(Fault::OutOfRange);
            }
            Ok(if matches!(kind, Kind::Length { .. }) { Value::Length(x) } else { Value::Number(x) })
        }
        _ => {
            let DeValue::String(s) = v else {
                return Err(Fault::WrongKind(match kind {
                    Kind::Choice(_) => "a word",
                    Kind::Flag => "yes or no",
                    _ => "text",
                }));
            };
            let s: &'a str = s.as_ref();
            // A built-in is written exactly; a stored project value is trimmed, a data value is not.
            match parse_value(kind, s) {
                Some(Value::Text(t)) if t.len() == s.len() => Ok(Value::Text(t)),
                Some(v @ (Value::Choice(_) | Value::Flag(_))) if s.trim() == s => Ok(v),
                _ => Err(Fault::OutOfRange),
            }
        }
    }
}

/// The value an entry or field of `kind` takes when its built-in is missing or damaged: the low
/// end of its range, its first word, the first built-in style of its catalogue (`none` for a
/// catalogue with none built in), or empty text.
pub fn safe_value(kind: Kind) -> Value<'static> {
    match kind {
        Kind::Length { min, .. } => Value::Length(min),
        Kind::Number { min, .. } => Value::Number(min),
        Kind::Choice(words) => words.first().map_or(Value::Text(""), |w| Value::Choice(w)),
        Kind::Flag => Value::Flag(false),
        Kind::Style(cat) => Value::Text(cat.builtins.first().map_or("none", |b| b.id)),
        Kind::Text { .. } | Kind::Parsed { .. } => Value::Text(""),
    }
}

/// 1-based line and column of byte `at`.
fn line_column(text: &str, at: usize) -> (usize, usize) {
    let before = text.get(..at.min(text.len())).unwrap_or_default();
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    (line, column)
}

/// The byte where nesting first goes past [`MAX_DEPTH`], if it does: brackets and braces outside
/// strings and comments, plus the dots of the key being read. A cheap scan before parsing.
fn too_deep(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut dots = 0usize;
    let mut in_key = true;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut comment = false;
    for (i, c) in text.char_indices() {
        if comment {
            if c == '\n' {
                comment = false;
                in_key = true;
                dots = 0;
            }
            continue;
        }
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' && q == '"' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '#' => comment = true,
            '[' | '{' => {
                depth += 1;
                if c == '{' {
                    in_key = true;
                    dots = 0;
                }
            }
            ']' | '}' => depth = depth.saturating_sub(1),
            '.' if in_key => dots += 1,
            '=' => {
                in_key = false;
                dots = 0;
            }
            ',' if depth > 0 => {
                in_key = true;
                dots = 0;
            }
            '\n' => {
                in_key = true;
                dots = 0;
            }
            _ => {}
        }
        if depth + dots > MAX_DEPTH {
            return Some(i);
        }
    }
    None
}
