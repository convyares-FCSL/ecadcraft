//! What a project goes by where it says nothing itself: its own copies of the layers of its standard, the nearest first.
//!
//! # Semantics
//! - **The one place that answers it.** [`super::default_of`] gives the default value of an entry, [`super::styles::field`] a field of a style,
//!   and [`Document`] the settings, colours, potentials, checks and rules of fields that its libraries say. All of them ask [`Said`].
//! - A layer's group that is off does not count ([`crate::Library::off`]), and the layer below it answers.
//! - **The program's own value is for what no copy says.** That is a default which came later than the copies, and a document with no libraries.
//!   A style that a copy has is not asked of the program again: what it leaves unsaid is its field's value.
//! - **Of the program's two libraries only the base answers a project that does not stand on ISO** ([`Document::stands_on_iso`]). What the base
//!   does not say either is the standard's own, also where its group is off, as nothing is below it that could say it; and then the kind's safe
//!   value, never ISO's. What a thing of a library says of itself, such as the tag letter of a symbol, is no value of ISO's list: it goes
//!   with the thing.
//! - **Worked out once for a set of copies.** [`Said`] names what the copies say otherwise than the libraries of the program. Anything else
//!   is read from the ready-made values of the program, so a project that has its libraries as they are pays nothing for its copies. Every
//!   copy of a document shares the answer, and only a change of a library or of the standard drops it.
//! - Tag letters and the names of terminals are in no file of values, so they are always read from the copy.
//!
//! Excluded: the values a project, a page or an object has of its own ([`super::resolve`]), and where the values of the program come from
//! ([`super::data`]).

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::sync::{Arc, LazyLock, OnceLock};

use crate::Document;
use crate::connectivity::potential_names::{self, POTENTIALS, PotentialRow};
use crate::geometry::colour::{COLOURS, ColourTable};
use crate::naming::builtins::Builtins;
use crate::naming::csv::own_table;
use crate::naming::words::Word;
use crate::objects::checks::CheckSwitches;
use crate::objects::fields::FieldRules;
use crate::objects::library::{ISO, LayerCopy, LayerList, Library, LibraryGroup, RowCells, RowKey};
use crate::objects::styles::{StyleCatalogue, StyleLayer, StyleRecord, StyleRef, bounded_record};
use crate::registry::data::safe_value;
use crate::registry::{Kind, Value};

/// The rows of a list by their keys.
type Rows = BTreeMap<RowKey, RowCells>;

/// What just ISO says, and what every standard shares.
const ISO_VALUES: &str = include_str!("../../../../library/iso/defaults.toml");
const BASE_VALUES: &str = include_str!("../../../../library/base/defaults.toml");

const CORE_SCHEMES: &str = include_str!("../../../../library/base/core_schemes.csv");
const CHANNEL_POINTS: &str = include_str!("../../../../library/base/channel_points.csv");

/// What the libraries of the program say, as a copy writes it.
#[derive(Default)]
struct Program {
    values: BTreeMap<String, String>,
    fields: BTreeMap<StyleCatalogue, BTreeMap<String, String>>,
    styles: BTreeMap<StyleCatalogue, BTreeMap<String, BTreeMap<String, String>>>,
    lists: BTreeMap<LayerList, Rows>,
}

/// What answers a project that stands on ISO, and a document with no libraries: ISO, then the base.
static PROGRAM: LazyLock<Program> = LazyLock::new(|| program(&[ISO_VALUES, BASE_VALUES], Some(POTENTIALS)));

/// What answers a project that does not stand on ISO.
static ALONE: LazyLock<Program> = LazyLock::new(|| program(&[BASE_VALUES], None));

/// What the files of values `files` say, the nearest first, with the lists of the base and the table `potentials`.
fn program(files: &[&str], potentials: Option<&str>) -> Program {
    let mut out = Program::default();
    for file in files.iter().filter_map(|t| toml::from_str::<toml::Table>(t).ok()) {
        let part = |name: &str| file.get(name).and_then(toml::Value::as_table).into_iter().flatten();
        for (key, v) in part("values").filter_map(|(k, v)| Some((k, text(v)?))) {
            out.values.entry(key.clone()).or_insert(v);
        }
        let catalogue = |(word, v): (&String, &'_ toml::Value)| Some((StyleCatalogue::parse(word)?, v.as_table()?.clone()));
        for (c, fields) in part("fields").filter_map(catalogue) {
            let of = out.fields.entry(c).or_default();
            texts(&fields).for_each(|(k, v)| {
                of.entry(k).or_insert(v);
            });
        }
        for (c, styles) in part("styles").filter_map(catalogue) {
            for (id, fields) in styles.iter().filter_map(|(id, v)| Some((id, v.as_table()?))) {
                let of = out.styles.entry(c).or_default().entry(id.clone()).or_default();
                texts(fields).for_each(|(k, v)| {
                    of.entry(k).or_insert(v);
                });
            }
        }
    }
    let lists = [(LayerList::ConductorColours, COLOURS), (LayerList::CoreSchemes, CORE_SCHEMES), (LayerList::ChannelPoints, CHANNEL_POINTS)];
    let lists = lists.into_iter().chain(potentials.map(|text| (LayerList::Potentials, text)));
    out.lists = lists.map(|(list, text)| (list, own_table(text).into_iter().filter_map(row).collect())).collect();
    out
}

/// A row of a table as a copy has it: its first cell is its key.
fn row(cells: Vec<(String, String)>) -> Option<(RowKey, RowCells)> {
    let mut cells = cells.into_iter();
    let (_, key) = cells.next()?;
    Some((key.parse().ok()?, cells.collect()))
}

/// A value of a file, as a project stores it.
fn text(v: &toml::Value) -> Option<String> {
    match v {
        toml::Value::String(s) => Some(s.clone()),
        toml::Value::Integer(n) => Some(n.to_string()),
        toml::Value::Float(x) => Some(x.to_string()),
        toml::Value::Boolean(_) | toml::Value::Datetime(_) | toml::Value::Array(_) | toml::Value::Table(_) => None,
    }
}

fn texts(of: &toml::Table) -> impl Iterator<Item = (String, String)> {
    of.iter().filter_map(|(k, v)| Some((k.clone(), text(v)?)))
}

/// The answer for one set of copies, kept with the indexes of a document. Clones share it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Kept(Arc<OnceLock<Said>>);

/// It follows from what is stored, so it makes no two indexes differ.
impl PartialEq for Kept {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// What the copies of a project say otherwise than the program, and what its settings come to by them.
#[derive(Debug)]
pub(crate) struct Said {
    /// Whether ISO answers what no copy says ([`Document::stands_on_iso`]).
    iso: bool,
    /// The keys with another value than the program's.
    values: BTreeSet<String>,
    /// The fields of styles with another value than the program's.
    fields: BTreeMap<StyleCatalogue, BTreeSet<String>>,
    /// The styles that do not say the same as the program's.
    styles: BTreeMap<StyleCatalogue, BTreeSet<StyleRef>>,
    pub(crate) settings: Builtins,
    pub(crate) checks: CheckSwitches,
    pub(crate) rules: FieldRules,
    pub(crate) colours: ColourTable,
    /// `None`: those of ISO.
    potentials: Option<Vec<PotentialRow>>,
    lists: BTreeMap<LayerList, Listed>,
}

/// A list that differs from the program's: its rows, and what its reader made of them.
struct Listed {
    rows: Rows,
    read: OnceLock<Box<dyn Any + Send + Sync + UnwindSafe + RefUnwindSafe>>,
}

impl std::fmt::Debug for Listed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.rows.fmt(f)
    }
}

/// Whether `layer` has the group of the default value `key` off.
pub(crate) fn is_off(layer: &Library, key: &str) -> bool {
    LibraryGroup::of_value(key).is_some_and(|g| layer.off.contains(&g))
}

/// The copies that count for what is in `group`, the nearest first.
fn on(doc: &Document, group: Option<LibraryGroup>) -> impl Iterator<Item = &LayerCopy> {
    doc.standard_layers().filter(move |(_, l)| group.is_none_or(|g| !l.off.contains(&g))).filter_map(|(_, l)| l.copy.as_ref())
}

/// The copies whose `group` is off, the nearest first: what they say of it is asked for where nothing else answers.
fn off(doc: &Document, group: LibraryGroup) -> impl Iterator<Item = &LayerCopy> {
    doc.standard_layers().filter(move |(_, l)| l.off.contains(&group)).filter_map(|(_, l)| l.copy.as_ref())
}

/// The same without the company's, whose styles are read at a level of their own.
fn below(doc: &Document, group: Option<LibraryGroup>) -> impl Iterator<Item = &LayerCopy> {
    let company = doc.company();
    on(doc, group).filter(move |l| company.is_none_or(|c| !std::ptr::eq(c, *l)))
}

impl Said {
    fn of(doc: &Document) -> Said {
        let iso = doc.stands_on_iso();
        let program = if iso { &*PROGRAM } else { &*ALONE };
        let (mut values, mut fields, mut styles) = (BTreeSet::new(), BTreeMap::new(), BTreeMap::new());
        // One thing said by two layers is another than the program's when the nearest says so, which the layers are then asked for.
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for (_, layer) in doc.standard_layers() {
            let Some(copy) = &layer.copy else { continue };
            for (key, v) in &copy.values {
                if is_off(layer, key) || !seen.insert(key) {
                    continue;
                }
                if program.values.get(key) != Some(v) {
                    values.insert(key.clone());
                }
            }
        }
        // A value that no copy counts for is the program's, as is a field of a style.
        for c in StyleCatalogue::ALL.iter().copied() {
            let counted = || on(doc, Some(LibraryGroup::of_style(c)));
            let own = program.fields.get(&c);
            let mut seen = BTreeSet::new();
            for (key, v) in counted().filter_map(|l| l.field_values.get(&c)).flatten() {
                if seen.insert(key) && own.and_then(|f| f.get(key)) != Some(v) {
                    fields.entry(c).or_insert_with(BTreeSet::new).insert(key.clone());
                }
            }
            let own = program.styles.get(&c);
            let mut seen = BTreeSet::new();
            for (id, r) in below(doc, Some(LibraryGroup::of_style(c))).filter_map(|l| l.styles.get(&c)).flatten() {
                let program = || own.and_then(|s| if let StyleRef::Builtin(w) = id { s.get(w) } else { None });
                // One that says nothing is the program's only while the program says nothing of it either.
                let same = || {
                    let says: BTreeMap<_, _> = r.body.entries().into_iter().collect();
                    r.name.is_none() && program().map_or_else(|| id.is_builtin() && says.is_empty(), |p| says == *p)
                };
                if !seen.insert(id) || !same() {
                    styles.entry(c).or_insert_with(BTreeSet::new).insert(id.clone());
                }
            }
        }
        let list = |list: LayerList| rows_of(doc, list, program.lists.get(&list));
        // Where the table is not ISO's, that nothing is known is an answer too.
        let potentials = list(LayerList::Potentials).or_else(|| (!iso).then(Rows::new)).map(|rows| {
            let cells = |(name, cells): (&RowKey, &RowCells)| {
                let said = cells.iter().map(|(w, c)| (w.as_str(), c.as_str()));
                potential_names::read(std::iter::once(("name", name.as_str())).chain(said))
            };
            rows.iter().map(cells).collect()
        });
        let colours = list(LayerList::ConductorColours).map_or_else(ColourTable::default, |rows| ColourTable::of(rows.iter()));
        let others = [LayerList::CoreSchemes, LayerList::ChannelPoints];
        let lists = others.into_iter().filter_map(|l| Some((l, Listed { rows: list(l)?, read: OnceLock::new() }))).collect();
        let all = |key: &str| {
            let group = LibraryGroup::of_value(key);
            let copies: Vec<&str> = on(doc, group).filter_map(|l| l.values.get(key)).map(String::as_str).collect();
            let last = program.values.get(key).map(String::as_str);
            let unsaid = if last.is_none() { group } else { None };
            copies
                .into_iter()
                .chain(last)
                .chain(unsaid.into_iter().flat_map(|g| off(doc, g)).filter_map(|l| Some(l.values.get(key)?.as_str())))
                .collect()
        };
        let margins = || {
            let key = crate::document::sheet::MARGINS_FIELD;
            let copies = on(doc, Some(LibraryGroup::Pages)).filter_map(|l| l.field_values.get(&StyleCatalogue::Frame)?.get(key));
            copies.chain(program.fields.get(&StyleCatalogue::Frame).and_then(|f| f.get(key))).map(String::as_str).collect()
        };
        Said {
            iso,
            settings: Builtins::read(all, margins()),
            checks: switches(doc),
            rules: rules(doc),
            values,
            fields,
            styles,
            colours,
            potentials,
            lists,
        }
    }
}

/// The cell of a row that names the one below whose place it takes.
const REPLACES: &str = "replaces";

/// The rows of `list` by the copies, with the program's for a key that none has; `None` when they are the program's.
fn rows_of(doc: &Document, list: LayerList, program: Option<&Rows>) -> Option<Rows> {
    let copies = || on(doc, Some(LibraryGroup::of_list(list))).filter_map(move |l| l.lists.get(&list)).flatten();
    let mut seen = BTreeSet::new();
    let differs = copies().any(|(key, cells)| seen.insert(key) && program.and_then(|p| p.get(key)) != Some(cells));
    if !differs {
        return None;
    }
    let mut out = Rows::new();
    // A row with a key of its own that takes the place of another: that one is not there any more.
    let mut replaced = BTreeSet::new();
    for (key, cells) in copies().chain(program.into_iter().flatten()) {
        if !replaced.contains(key.as_str()) && !out.contains_key(key) {
            replaced.extend(cells.get(REPLACES).filter(|k| k.as_str() != key.as_str()).map(ToString::to_string));
            out.insert(key.clone(), cells.clone());
        }
    }
    Some(out)
}

/// The checks that the layers switch.
fn switches(doc: &Document) -> CheckSwitches {
    let mut out = CheckSwitches::new();
    for (check, is_on) in on(doc, Some(LibraryGroup::Rules)).flat_map(|l| &l.checks) {
        out.entry(*check).or_insert(*is_on);
    }
    out
}

/// What the layers say of fields, each half by the nearest that says it.
fn rules(doc: &Document) -> FieldRules {
    let mut out = FieldRules::new();
    for (field, rule) in on(doc, Some(LibraryGroup::Company)).flat_map(|l| &l.fields) {
        let held = out.entry(*field).or_default();
        held.required = held.required.or(rule.required);
        held.prints = held.prints.or(rule.prints);
        held.name = held.name.take().or_else(|| rule.name.clone());
        held.kind = held.kind.take().or_else(|| rule.kind.clone());
    }
    out
}

/// Where a field of a style is read when no record of the project or of its company says it.
pub(crate) struct OfStyle<'s, 'a, T> {
    /// From the record a layer has of the style.
    pub(crate) record: &'s dyn Fn(&'a StyleRecord) -> Option<T>,
    /// From what a layer says the field is when no style says it.
    pub(crate) text: &'s dyn Fn(&'a str) -> Option<T>,
    /// From the program's own style.
    pub(crate) program: &'s dyn Fn() -> Option<T>,
}

impl Document {
    /// What the copies of its libraries say.
    pub(crate) fn said(&self) -> &Said {
        self.index.said.0.get_or_init(|| Said::of(self))
    }

    /// Forgets what was worked out of the libraries, which were changed.
    pub(crate) fn libraries_changed(&mut self) {
        self.index.said = Kept::default();
    }

    /// What the layers say for `key`, the nearest first, when one says another value than the program does. `below` leaves out the company's.
    pub(crate) fn said_values<'a, 'k>(&'a self, key: &'k str, below: bool) -> impl Iterator<Item = &'a str> + use<'a, 'k> {
        let group = self.said().values.contains(key).then(|| LibraryGroup::of_value(key));
        let company = if below && group.is_some() { self.company() } else { None };
        let copies = group.into_iter().flat_map(|g| on(self, g)).filter(move |l| company.is_none_or(|c| !std::ptr::eq(c, *l)));
        copies.filter_map(move |l| l.values.get(key)).map(String::as_str)
    }

    /// Whether ISO is a layer of its standard. A document with no libraries goes by the program's, which are ISO and the base.
    #[must_use]
    pub fn stands_on_iso(&self) -> bool {
        self.standard().is_none() || self.standard_layers().any(|(id, _)| id == ISO)
    }

    /// What answers for the value `key` of kind `kind` where that is ISO's alone and the project does not stand on ISO: the copy of its
    /// standard whose group is off, or the safe value. `None` where the program's own value answers.
    pub(crate) fn instead_of_iso<'a>(&'a self, key: &str, read: impl Fn(&'a str) -> Option<Value<'a>>, kind: Kind) -> Option<Value<'a>> {
        if self.said().iso || ALONE.values.contains_key(key) || !PROGRAM.values.contains_key(key) {
            return None;
        }
        let said = LibraryGroup::of_value(key).into_iter().flat_map(|g| off(self, g)).filter_map(|l| l.values.get(key)).find_map(|t| read(t));
        Some(said.unwrap_or_else(|| safe_value(kind)))
    }

    /// The same for the field `key` of the styles of `c`, when no style says it.
    pub(crate) fn field_instead_of_iso<'a>(
        &'a self, c: StyleCatalogue, key: &str, read: impl Fn(&'a str) -> Option<Value<'a>>, kind: Kind,
    ) -> Option<Value<'a>> {
        let has = |p: &Program| p.fields.get(&c).is_some_and(|f| f.contains_key(key));
        if self.said().iso || has(&ALONE) || !has(&PROGRAM) {
            return None;
        }
        let said = off(self, LibraryGroup::of_style(c)).filter_map(|l| l.field_values.get(&c)?.get(key)).find_map(|t| read(t));
        Some(said.unwrap_or_else(|| safe_value(kind)))
    }

    /// Whether the program's own style `id` of `c` has its field `key` from ISO alone, and the project does not stand on ISO.
    fn is_style_of_iso(&self, c: StyleCatalogue, id: &StyleRef, key: &str) -> bool {
        let StyleRef::Builtin(word) = id else { return false };
        let has = |p: &Program| p.styles.get(&c).and_then(|s| s.get(word)).is_some_and(|f| f.contains_key(key));
        !self.said().iso && !has(&ALONE) && has(&PROGRAM)
    }

    /// What its libraries say for `key` where that is another value than the program's: for a reader that has no entry of it.
    #[must_use]
    pub fn library_value(&self, key: &str) -> Option<&str> {
        self.said_values(key, false).next()
    }

    /// Field `key` of style `id` by its layers and then the program's style; `None` when only the program's value for the field is left.
    pub(crate) fn said_of_style<'a, T>(&'a self, c: StyleCatalogue, id: &StyleRef, key: &str, read: &OfStyle<'_, 'a, T>) -> Option<T> {
        let said = self.said();
        let group = Some(LibraryGroup::of_style(c));
        let program = || {
            if !self.is_style_of_iso(c, id, key) {
                return (read.program)();
            }
            off(self, LibraryGroup::of_style(c)).filter_map(|l| l.styles.get(&c)?.get(id)).find_map(read.record)
        };
        let of_style = if said.styles.get(&c).is_some_and(|s| s.contains(id)) {
            let mut records = below(self, group).filter_map(|l| l.styles.get(&c)?.get(id)).peekable();
            // What a copy has of a style is all of it: the program is asked for one that no copy has.
            if records.peek().is_some() { records.find_map(read.record) } else { program() }
        } else {
            program()
        };
        let of_field = || {
            let differs = said.fields.get(&c).is_some_and(|f| f.contains(key));
            differs.then(|| on(self, group).filter_map(|l| l.field_values.get(&c)?.get(key)).find_map(|t| (read.text)(t))).flatten()
        };
        of_style.or_else(of_field)
    }

    /// Field `key` of style `id` as a person or a library says it: the project's record, the company's, and then [`Document::said_of_style`].
    pub(crate) fn style_says<'a, T>(&'a self, c: StyleCatalogue, id: &StyleRef, key: &str, read: &OfStyle<'_, 'a, T>) -> Option<T> {
        // A style of the company's own is used by its ID, whether or not the group counts: what is in use stays.
        let company = || (!id.is_builtin() || self.company_counts(c)).then(|| bounded_record(self, StyleLayer::Standard, c, id)).flatten();
        let own = bounded_record(self, StyleLayer::Project, c, id).and_then(read.record);
        own.or_else(|| company().and_then(read.record)).or_else(|| self.said_of_style(c, id, key, read))
    }

    /// Whether `id` is a style of `c` that the project, its company or a layer below has a record of.
    pub(crate) fn has_style(&self, c: StyleCatalogue, id: &StyleRef) -> bool {
        [StyleLayer::Project, StyleLayer::Standard].into_iter().any(|l| bounded_record(self, l, c, id).is_some()) || self.said_record(c, id).is_some()
    }

    /// The styles of `c` that its layers have and say otherwise than the program.
    pub(crate) fn said_styles(&self, c: StyleCatalogue) -> impl Iterator<Item = &StyleRef> {
        self.said().styles.get(&c).into_iter().flatten()
    }

    /// The layer's record of style `id`, for its name.
    pub(crate) fn said_record(&self, c: StyleCatalogue, id: &StyleRef) -> Option<&StyleRecord> {
        self.said().styles.get(&c)?.get(id)?;
        below(self, None).find_map(|l| l.styles.get(&c)?.get(id))
    }

    /// Whether what the company's layer says of the styles of `c` counts.
    pub(crate) fn company_counts(&self, c: StyleCatalogue) -> bool {
        self.company_library().is_some_and(|(_, l)| !l.off.contains(&LibraryGroup::of_style(c)))
    }

    /// The colours of conductors as its libraries have them.
    #[must_use]
    pub fn colours(&self) -> &ColourTable {
        &self.said().colours
    }

    /// The potentials its libraries know, by which the name of one says what it is.
    #[must_use]
    pub fn known_potentials(&self) -> &[PotentialRow] {
        self.said().potentials.as_deref().unwrap_or_else(|| potential_names::table())
    }

    /// What the layers say of each check, the nearest first.
    #[must_use]
    pub fn standard_checks(&self) -> &CheckSwitches {
        &self.said().checks
    }

    /// What the layers say of each field, the nearest first.
    #[must_use]
    pub fn standard_fields(&self) -> &FieldRules {
        &self.said().rules
    }

    /// What `read` makes of the rows of `list` in its libraries, made once; `None` when they are the program's.
    pub fn said_list<T: Any + Send + Sync + UnwindSafe + RefUnwindSafe>(
        &self, list: LayerList, read: impl FnOnce(&BTreeMap<RowKey, RowCells>) -> T,
    ) -> Option<&T> {
        let listed = self.said().lists.get(&list)?;
        let kept: &dyn Any = listed.read.get_or_init(|| Box::new(read(&listed.rows))).as_ref();
        kept.downcast_ref()
    }
}

/// The row `key` of `list` as the program has it: what counts in `doc` where no layer has one.
#[must_use]
pub fn program_row(doc: &Document, list: LayerList, key: &RowKey) -> Option<&'static RowCells> {
    let program = if doc.stands_on_iso() { &*PROGRAM } else { &*ALONE };
    program.lists.get(&list)?.get(key)
}

/// The values of a document that has no libraries: those of the program.
pub(crate) fn of_program() -> Builtins {
    let margins = PROGRAM.fields.get(&StyleCatalogue::Frame).and_then(|f| f.get(crate::document::sheet::MARGINS_FIELD));
    Builtins::read(|key| PROGRAM.values.get(key).map(String::as_str).into_iter().collect(), margins.map(String::as_str).into_iter().collect())
}

#[cfg(test)]
mod tests {
    use crate::{Document, LibraryId, ObjectRef, Op};

    fn apply(doc: &mut Document, ops: Vec<Op>) {
        for op in ops {
            op.apply(doc).unwrap();
        }
    }

    /// What the copies say is worked out once, and again only after a library changed.
    #[test]
    fn an_edit_that_touches_no_library_works_nothing_out_again() {
        let mut doc = Document::default();
        apply(&mut doc, crate::objects::library::fixture(LibraryId(7), crate::text!(crate::objects::styles::StyleName, "House")));
        let kept = |doc: &Document| std::ptr::from_ref(doc.said());
        let first = kept(&doc);
        let set = |object, value: &str| Op::SetProperty { object, key: "symbol.coil.prefix".into(), before: None, after: Some(value.into()) };
        apply(&mut doc, vec![set(ObjectRef::Project, "KX")]);
        assert_eq!(kept(&doc), first, "a value of the project is no library's");
        assert_eq!(kept(&doc.clone()), first, "a copy of the document shares it");
        assert_eq!(doc.library_value("symbol.coil.prefix"), None);
        let held = doc.clone();
        apply(&mut doc, vec![set(ObjectRef::Standard, "KY")]);
        assert_eq!(doc.library_value("symbol.coil.prefix"), Some("KY"));
        assert_eq!((kept(&held), held.library_value("symbol.coil.prefix")), (first, None), "and the other keeps its own");
    }
}
