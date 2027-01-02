//! What each layer of a project's standard says, group by group: what the project gets from it, and what becomes another thing when the
//! standard or a group of it is changed.
//!
//! # Semantics
//! - It reads the project's own copies and no library file. Everything a copy says is one [`What`], so that a screen, a command and the
//!   comparison of two states go by one list.
//! - What a layer says counts when its group is on and no nearer layer says it: the rule by which the values are read.
//! - What the project itself says stands over all of them ([`own`]).
//!
//! Excluded: what was picked from a library and copied ([`super::commands`]), and what a library holds that no copy has.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::checks::CheckKind;
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::styles::StyleRef;
use ecad_model::registry::data::Registry;
use ecad_model::registry::{Entry, ProjectSource, Resolved, Source, default_of, program_row, styles};
use ecad_model::{Document, LayerCopy, LayerList, Library, LibraryGroup, LibraryId, RowKey, StyleCatalogue, Word};

/// A thing that a layer can say.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum What {
    /// A default value, by its key.
    Value(String),
    /// What a field of a style is when no style says it.
    Field(StyleCatalogue, String),
    /// A field of one of its styles.
    Style(StyleCatalogue, StyleRef, String),
    /// A row of a list.
    Row(LayerList, RowKey),
    /// A check, switched on or off.
    Check(CheckKind),
    /// A field that is required, named or printed otherwise.
    Rule(FieldId),
    /// The symbol drawn in the place of the one with this key.
    StandIn(RowKey),
}

impl What {
    /// The group it stands in; `None` for a value the program does not know.
    #[must_use]
    pub fn group(&self) -> Option<LibraryGroup> {
        Some(match self {
            What::Value(key) => return LibraryGroup::of_value(key),
            What::Field(c, _) | What::Style(c, _, _) => LibraryGroup::of_style(*c),
            What::Row(list, _) => LibraryGroup::of_list(*list),
            What::Check(_) => LibraryGroup::Rules,
            What::Rule(_) => LibraryGroup::Company,
            What::StandIn(_) => LibraryGroup::Symbols,
        })
    }

    /// What a script knows it by: `symbol.coil.prefix`, `styles.text.tag.height`, `potentials.L1`.
    #[must_use]
    pub fn key(&self) -> String {
        match self {
            What::Value(key) => key.clone(),
            What::Field(c, f) => format!("fields.{c}.{f}"),
            What::Style(c, id, f) => format!("styles.{c}.{}.{f}", id.text()),
            What::Row(list, key) => format!("{}.{key}", list.word()),
            What::Check(kind) => format!("checks.{}", kind.name()),
            What::Rule(field) => format!("company.{}", field.word()),
            What::StandIn(key) => format!("replaces.{key}"),
        }
    }
}

/// Everything `copy` says, each thing with its value in words.
fn all_of(copy: &LayerCopy) -> Vec<(What, String)> {
    let mut out: Vec<(What, String)> = copy.values.iter().map(|(k, v)| (What::Value(k.clone()), v.clone())).collect();
    out.extend(copy.field_values.iter().flat_map(|(c, f)| f.iter().map(|(k, v)| (What::Field(*c, k.clone()), v.clone()))));
    for (c, styles) in &copy.styles {
        for (id, r) in styles {
            out.extend(r.body.entries().into_iter().map(|(k, v)| (What::Style(*c, id.clone(), k.to_string()), v)));
        }
    }
    for (list, rows) in &copy.lists {
        out.extend(rows.iter().map(|(k, r)| (What::Row(*list, k.clone()), cells_of(r))));
    }
    out.extend(copy.checks.iter().map(|(c, on)| (What::Check(*c), if *on { "yes" } else { "no" }.to_string())));
    out.extend(copy.fields.iter().map(|(f, r)| {
        let required = r.required.map(|on| if on { "required" } else { "not required" }.to_string());
        let prints = r.prints.map(|on| if on { "prints" } else { "does not print" }.to_string());
        let said: Vec<String> = [r.name.as_ref().map(ToString::to_string), required, prints].into_iter().flatten().collect();
        (What::Rule(*f), said.join(", "))
    }));
    out.extend(copy.replaces.iter().map(|(k, by)| (What::StandIn(k.clone()), by.key.to_string())));
    out
}

/// A thing that counts in a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub value: String,
    /// The layer that says it.
    pub from: LibraryId,
}

/// What counts of the layers of the standard of `doc`.
#[must_use]
pub fn counts(doc: &Document) -> BTreeMap<What, Said> {
    let mut out = BTreeMap::new();
    for (id, l) in doc.standard_layers() {
        let on = |w: &What| w.group().is_some_and(|g| !l.off.contains(&g));
        for (what, value) in l.copy.iter().flat_map(all_of).filter(|(w, _)| on(w)) {
            out.entry(what).or_insert(Said { value, from: id });
        }
    }
    out
}

/// What each layer of the standard says of the default value `key`, the lowest layer first; one whose group is off says nothing.
#[must_use]
pub fn levels<'d>(doc: &'d Document, key: &str) -> Vec<(&'d Library, Option<&'d str>)> {
    let counts = |l: &Library| LibraryGroup::of_value(key).is_some_and(|g| !l.off.contains(&g));
    let said = |l: &'d Library| l.copy.as_ref().filter(|_| counts(l)).and_then(|c| c.values.get(key)).map(String::as_str);
    let mut out: Vec<_> = doc.standard_layers().map(|(_, l)| (l, said(l))).collect();
    out.reverse();
    out
}

/// The layer that the default value `key` comes from, where the project itself does not say it.
#[must_use]
pub fn said_by<'d>(doc: &'d Document, key: &str) -> Option<&'d Library> {
    levels(doc, key).into_iter().rev().find(|(_, v)| v.is_some()).map(|(l, _)| l)
}

/// How many things of each group the copy of each layer has, whether they count or not, the nearest layer first.
#[must_use]
pub fn held(doc: &Document) -> Vec<(LibraryId, BTreeMap<LibraryGroup, usize>)> {
    let of = |copy: &LayerCopy| {
        let mut out = BTreeMap::new();
        for g in all_of(copy).iter().filter_map(|(w, _)| w.group()) {
            *out.entry(g).or_default() += 1;
        }
        out
    };
    doc.standard_layers().map(|(id, l)| (id, l.copy.as_ref().map(of).unwrap_or_default())).collect()
}

/// What the project says itself, over its libraries, of the things in `among`.
#[must_use]
pub fn own<'w>(doc: &Document, registry: &Registry, among: impl Iterator<Item = &'w What>) -> BTreeMap<What, String> {
    let entries: BTreeMap<&str, &Entry> = registry.sets().flat_map(|s| s.valued()).map(|e| (e.key, e)).collect();
    // Three that a person sets in a place of their own, so no entry reads them.
    let set = doc.settings();
    let apart = |key: &str| match key {
        ecad_model::naming::builtins::SHEET => set.sheet.map(|s| s.text()),
        "cable.prefix" => set.cable_prefix.as_ref().map(ToString::to_string),
        "busbar.prefix" => set.busbar_prefix.as_ref().map(ToString::to_string),
        _ => None,
    };
    let value = |w: &What| match w {
        What::Value(key) => match entries.get(key.as_str())?.project {
            ProjectSource::Property => doc.display().get(key).cloned(),
            ProjectSource::Settings(read) => read(set).map(|v| v.text()).or_else(|| apart(key)),
        },
        What::Style(c, id, f) => doc.styles().get(c)?.get(id)?.body.entry(f),
        What::Check(_) | What::Rule(_) | What::Field(..) | What::Row(..) | What::StandIn(_) => None,
    };
    among.filter_map(|w| Some((w.clone(), value(w)?))).collect()
}

/// A thing that is another one after a change of the standard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub what: What,
    /// Its value now and after; `None` where neither a layer nor the program has one.
    pub now: Option<String>,
    pub after: Option<String>,
    /// The layer that says it then; `None` for the program's own.
    pub from: Option<LibraryId>,
}

/// What a change of the standard does.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reach {
    /// What becomes another value, by what it is.
    pub changes: Vec<Change>,
    /// How many things another library says, with the same value.
    pub same: usize,
    /// How many things would change but for a value of the project's own, which stays.
    pub kept: usize,
}

/// The cells of a row in one line.
fn cells_of(row: &BTreeMap<String, String>) -> String {
    row.values().map(String::as_str).collect::<Vec<_>>().join(", ")
}

/// What `doc` goes by where no layer of it says `what` and the project neither; `None` for what the program has no answer to.
fn without(doc: &Document, registry: &Registry, what: &What) -> Option<String> {
    let of_style = |c: StyleCatalogue, id: &StyleRef, key: &str| {
        let cat = registry.catalogue(c)?;
        Some(styles::library_field(doc, cat, id, cat.field(key)?).text())
    };
    match what {
        What::Value(key) => Some(Resolved { value: default_of(doc, registry.known(key)?), from: Source::Builtin }.text()),
        What::Field(c, key) => of_style(*c, &StyleRef::Builtin(String::new()), key),
        What::Style(c, id, key) => of_style(*c, id, key),
        What::Row(list, key) => Some(cells_of(program_row(doc, *list, key)?)),
        What::Check(_) | What::Rule(_) | What::StandIn(_) => None,
    }
}

/// What is another thing in `after` than in `now`.
#[must_use]
pub fn reach(registry: &Registry, now: &Document, after: &Document) -> Reach {
    let (x, y) = (counts(now), counts(after));
    let all: BTreeSet<&What> = x.keys().chain(y.keys()).collect();
    let own = own(now, registry, all.iter().copied());
    let mut out = Reach::default();
    for what in all {
        let (a, b) = (x.get(what), y.get(what));
        let goes_by = |s: Option<&Said>, doc: &Document| s.map(|s| s.value.clone()).or_else(|| without(doc, registry, what));
        let (was, is) = (goes_by(a, now), goes_by(b, after));
        if was == is {
            out.same += usize::from(a != b);
        } else if own.contains_key(what) {
            out.kept += 1;
        } else {
            out.changes.push(Change { what: what.clone(), now: was, after: is, from: b.map(|s| s.from) });
        }
    }
    out
}
