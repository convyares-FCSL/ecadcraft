//! The rules of the commands of the project's trees of functions and locations.
//! Adding, renaming and describing, moving, merging and removing entries. Each function reads
//! the document (and the use index, [`Uses`], caught up by the caller) and returns the ops to
//! commit and what to report. The commands are generic ([`crate::commands::run`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::report::{Place, Report};
use ecad_model::{DesignationEntry, Document, IdAllocator, ListDescription, LocationId, ObjectRef, Op, Project, ReportId};

use crate::language::{Language, Prints};
use crate::locations::designations::{self, Aspect, Entry, Tree, Typed, Uses};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::nullable;
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;

/// The aspect a call must name where its other fields allow none (`designationremove`).
///
/// # Errors
/// None named.
pub(crate) fn required_aspect(aspect: Option<Aspect>) -> Result<Aspect, CmdError> {
    aspect.ok_or(CmdError::input("`aspect` is required: \"function\" or \"location\""))
}

/// The entry `text` (a key or a tag) names; `field` is the parameter it came from.
fn named(doc: &Document, a: Aspect, text: Option<&str>, field: &str) -> Result<Entry, CmdError> {
    let t = text.ok_or_else(|| CmdError::input(format!("`{field}` (a key or a tag such as {}) is required", designations::example(a))))?;
    designations::lookup(doc, a, t)?
        .ok_or_else(|| CmdError::not_found("designation", format!("{} is not in the project's list of {}.", t.trim(), a.plural())))
}

/// The entry `key`, else `tag`, names.
///
/// # Errors
/// Neither given, or no entry has it.
pub(crate) fn named_key_or_tag(doc: &Document, a: Aspect, key: Option<&str>, tag: Option<&str>) -> Result<Entry, CmdError> {
    if key.is_some() { named(doc, a, key, "key") } else { named(doc, a, tag, "tag") }
}

/// A description as typed: trimmed; empty clears it.
fn description_value(doc: &Document, t: Option<&str>) -> Result<Option<ListDescription>, CmdError> {
    crate::devices::json::property_value(doc, "description", t)?.map(|d| designations::list_description(&d)).transpose()
}

/// Refuse a language with no description to go with it.
fn language_of_a_description(language: Option<Language>, described: bool) -> Result<(), CmdError> {
    match language {
        Some(_) if !described => Err(CmdError::input("`language` says which language `description` is in: give `description` too")),
        _ => Ok(()),
    }
}

/// The raw id of entry `e`.
fn id_of(e: &Entry) -> u128 {
    designations::raw(&e.key).unwrap_or_default()
}

/// The ops of one change of a tree, and the project as they leave it.
struct Draft {
    a: Aspect,
    language: Language,
    project: Project,
    ops: Vec<Op>,
}

impl Draft {
    fn new(doc: &Document, a: Aspect) -> Draft {
        Draft { a, language: Language::of(doc), project: doc.project().clone(), ops: Vec::new() }
    }

    fn tree(&self) -> Tree {
        Tree::of(&self.project, self.language, self.a)
    }

    fn add(&mut self, e: DesignationEntry) -> Result<(), CmdError> {
        self.project.change_entry(None, Some(&e), true)?;
        self.ops.push(Op::AddDesignation(e));
        Ok(())
    }

    fn remove(&mut self, id: u128) -> Result<(), CmdError> {
        let Some(e) = designations::stored(&self.project, self.a, id) else { return Ok(()) };
        self.project.change_entry(Some(&e), None, true)?;
        self.ops.push(Op::RemoveDesignation(e));
        Ok(())
    }

    /// Entry `id` as `edit` leaves it; nothing when that is how it is.
    fn modify(&mut self, id: u128, edit: impl FnOnce(&DesignationEntry) -> DesignationEntry) -> Result<(), CmdError> {
        let Some(before) = designations::stored(&self.project, self.a, id) else { return Ok(()) };
        let after = edit(&before);
        if after != before {
            self.project.change_entry(Some(&before), Some(&after), true)?;
            self.ops.push(Op::ModifyDesignation { before, after });
        }
        Ok(())
    }

    /// Put entry `id` under `parent`.
    fn put_under(&mut self, id: u128, parent: Option<u128>) -> Result<(), CmdError> {
        self.modify(id, |e| e.with(parent, e.tag().clone(), e.descriptions().clone()))
    }

    /// The ops, once the tree they leave holds.
    ///
    /// # Errors
    /// More levels or entries than a tree has.
    fn finish(self) -> Result<Vec<Op>, CmdError> {
        match self.project.problem() {
            Some(p) => Err(CmdError::refused(format!("That does not fit: {p}."))),
            None => Ok(self.ops),
        }
    }
}

/// What a list command records.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListPlan {
    /// Empty when nothing changes.
    pub ops: Vec<Op>,
    /// The transaction's label.
    pub label: String,
    /// The entry after the change.
    pub entry: Entry,
}

impl ListPlan {
    /// `draft`'s ops, about entry `id`.
    fn of(draft: Draft, id: u128, label: impl FnOnce(&Entry) -> String) -> Result<ListPlan, CmdError> {
        let entry = draft.tree().entry(id).ok_or(CmdError::refused("That entry is not there."))?;
        Ok(ListPlan { label: label(&entry), entry, ops: draft.finish()? })
    }

    fn outcome(self) -> Outcome<DesignationChanged> {
        let changed = !self.ops.is_empty();
        let Entry { key, tag, designation, .. } = self.entry;
        let reply = DesignationChanged { changed, key, tag, designation };
        if changed { Outcome::edit(self.label, self.ops, reply) } else { Outcome::answer(reply) }
    }
}

/// `designationadd`: a new entry at designation `typed`, under `parent` when it is given, with an optional
/// description in `language` (else the drawing language); the levels above it that are not there are added too.
///
/// # Errors
/// A designation that does not read or is there already, no such parent, or a description that does not read.
pub(crate) fn plan_add(
    doc: &Document, ids: &mut IdAllocator, a: Aspect, typed: &str, parent: Option<&str>, description: Option<&str>, language: Option<Language>,
) -> Result<ListPlan, CmdError> {
    let typed = Typed::read(doc, a, typed)?;
    let parent = parent.map(|p| named(doc, a, Some(p), "parent")).transpose()?;
    let mut draft = Draft::new(doc, a);
    let tree = draft.tree();
    let (known, missing) = tree.walk(parent.as_ref().map(id_of), &typed.levels);
    if missing.is_empty() {
        return Err(CmdError::refused(format!("{} is already in the list.", known.map(|id| tree.designation(id)).unwrap_or_default())));
    }
    let descriptions = description_value(doc, description)?.map(|d| (language.unwrap_or(draft.language), d)).into_iter().collect();
    let new = designations::add_levels(ids, a, known, missing.to_vec(), descriptions);
    let id = new.last().map(DesignationEntry::raw_id).unwrap_or_default();
    for e in new {
        draft.add(e)?;
    }
    ListPlan::of(draft, id, |e| format!("Add {} {}", a.word(), e.designation))
}

/// A `designationedit` call, as given.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct EditInput {
    /// The entry's key; with it, `tag` is the new tag.
    pub key: Option<String>,
    /// The new tag (with `key`), or the entry (without).
    pub tag: Option<String>,
    /// The new tag (without `key`).
    pub to: Option<String>,
    /// The old name of `to`.
    pub new_tag: Option<String>,
    /// The new description: `Some(None)` clears it.
    pub description: Option<Option<String>>,
    /// The language of `description` (else the drawing language).
    pub language: Option<Language>,
    /// Values of a location's user fields, by number or name.
    pub user: crate::user_fields::Given,
}

/// `designationedit`: rename an entry's own level (one op: everything storing its key, or that of an entry under it,
/// shows the new tag) and describe it.
///
/// # Errors
/// No entry named, a tag that does not read or an entry beside it has (merge instead), a designation in another
/// place of the tree (move instead), or a description that does not read.
pub(crate) fn plan_edit(doc: &Document, a: Aspect, edit: EditInput) -> Result<ListPlan, CmdError> {
    // With `key`, `tag` is the new tag; without it, `tag` names the entry and `to` (or
    // `new_tag`) is the new one.
    let (named_tag, new_tag) = if edit.key.is_some() { (None, edit.tag) } else { (edit.tag, edit.to.or(edit.new_tag)) };
    let e = named_key_or_tag(doc, a, edit.key.as_deref(), named_tag.as_deref())?;
    let (id, mut draft) = (id_of(&e), Draft::new(doc, a));
    let tree = draft.tree();
    let mut tag = designations::list_tag(&e.tag)?;
    if let Some(t) = new_tag.as_deref() {
        let typed = Typed::read(doc, a, t)?;
        let parent = e.parent.as_deref().and_then(designations::raw);
        // The full designation may be typed where it differs in its last level only.
        if let [above @ .., last] = typed.levels.as_slice() {
            if !above.is_empty() && (tree.walk(None, above) != (parent, &[])) {
                return Err(CmdError::refused(format!(
                    "{} is another place, not another name. Move {} there instead (`designationmove`).",
                    typed.text(),
                    e.designation
                )));
            }
            tag = last.clone();
        }
        if let Some(other) = tree.child(parent, tag.as_str()).filter(|x| *x != id) {
            return Err(CmdError::refused(format!("{} is already in the list. Merge {} into it instead?", tree.designation(other), e.designation)));
        }
    }
    let description = match edit.description {
        Some(d) => Some(description_value(doc, d.as_deref())?),
        None => None,
    };
    let language = edit.language.unwrap_or(draft.language);
    let mut user = match designations::stored(doc.project(), a, id) {
        Some(DesignationEntry::Location(x)) => x.user,
        Some(DesignationEntry::Function(_)) | None if !edit.user.is_empty() => {
            return Err(CmdError::input("A function has no user fields: locations have them."));
        }
        Some(DesignationEntry::Function(_)) | None => ecad_model::UserValues::new(),
    };
    crate::user_fields::set_all(doc, ecad_model::objects::fields::Object::Designation, &mut user, &edit.user)?;
    let fields_only = !edit.user.is_empty() && description.is_none();
    draft.modify(id, |x| {
        let descriptions = description.map_or_else(|| x.descriptions().clone(), |d| designations::described(x, language, d));
        let mut after = x.with(x.raw_parent(), tag, descriptions);
        if let DesignationEntry::Location(l) = &mut after {
            l.user = user;
        }
        after
    })?;
    ListPlan::of(draft, id, |now| {
        if now.tag == e.tag && fields_only {
            format!("User fields of {} {}", a.word(), e.designation)
        } else if now.tag == e.tag {
            format!("Describe {} {}", a.word(), e.designation)
        } else {
            format!("Rename {} {} → {}", a.word(), e.designation, now.designation)
        }
    })
}

/// `designationmove`: put entry `from` under `parent` (`None`: at the top level) with everything under it. What
/// stores an entry stores its key, so nothing else is written.
///
/// # Errors
/// No entry named, a parent inside the entry itself, or a parent that already has an entry with its tag.
pub(crate) fn plan_move(doc: &Document, a: Aspect, from: &str, parent: Option<&str>) -> Result<ListPlan, CmdError> {
    let e = named(doc, a, Some(from), "from")?;
    let parent = parent.map(|p| named(doc, a, Some(p), "parent")).transpose()?;
    let (id, to) = (id_of(&e), parent.as_ref().map(id_of));
    let mut draft = Draft::new(doc, a);
    let tree = draft.tree();
    if let Some(p) = parent.as_ref().filter(|p| tree.is_under(id_of(p), id)) {
        return Err(CmdError::refused(if p.key == e.key {
            format!("{} cannot go under itself.", e.designation)
        } else {
            format!("{} cannot go under {}, which is inside it.", e.designation, p.designation)
        }));
    }
    if tree.child(to, &e.tag).is_some_and(|x| x != id) {
        let there = parent.as_ref().map_or("The top level", |p| p.designation.as_str());
        return Err(CmdError::refused(format!("{there} already has {}. Merge them instead?", e.tag)));
    }
    draft.put_under(id, to)?;
    ListPlan::of(draft, id, |now| format!("Move {} {} → {}", a.word(), e.designation, now.designation))
}

/// The value of property `prop` on device or cable `o` (pages, the project and a device's own value are typed ids).
fn property_of(doc: &Document, o: ObjectRef, prop: &str) -> Option<String> {
    match o {
        ObjectRef::Device(c) => doc.devices().get(&c).and_then(|x| x.properties.get(prop)).cloned(),
        ObjectRef::Cable(k) => doc.cables().get(&k).and_then(|x| x.value(prop)),
        _ => None,
    }
}

/// One entry merged into another.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct MergedPair {
    /// The full designation merged away.
    pub from: String,
    /// The full designation kept.
    pub into: String,
    /// What moved, in words.
    pub moved: String,
}

/// What `designationmerge` records and says.
#[derive(Debug, Clone, PartialEq)]
pub struct Merged {
    pub ops: Vec<Op>,
    pub label: String,
    /// The key of the entry kept.
    pub key: String,
    /// Every pair merged: the two named, then the entries under them that share a tag.
    pub pairs: Vec<MergedPair>,
}

/// `designationmerge`: every user of `from` takes `into`'s key, what is under `from` goes under `into` (an entry
/// whose tag one there has is merged into that one, the same way), and `from` is removed, in one transaction.
/// `uses` is caught up with `doc`.
///
/// # Errors
/// Either entry not in the list, both the same entry, `into` inside `from`, or two entries merged that both have an
/// enclosure.
pub fn plan_merge(doc: &Document, uses: &Uses, a: Aspect, from: &str, into: &str) -> Result<Merged, CmdError> {
    let from = named(doc, a, Some(from), "from")?;
    let into = named(doc, a, Some(into), "into")?;
    if from.key == into.key {
        return Err(CmdError::refused(format!("{} and {} are the same entry.", from.designation, into.designation)));
    }
    let tree = Tree::of(doc.project(), Language::of(doc), a);
    if tree.is_under(id_of(&into), id_of(&from)) {
        return Err(CmdError::refused(format!("{} cannot be merged into {}, which is inside it.", from.designation, into.designation)));
    }
    // The pairs, from the top down, and the entries that only move.
    let mut pairs = vec![(id_of(&from), id_of(&into))];
    let mut moves = Vec::new();
    let mut i = 0;
    while let Some((f, t)) = pairs.get(i).copied() {
        i += 1;
        for child in tree.children(Some(f)) {
            // Entries that go away take nothing in.
            let twin = tree.child(Some(t), tree.tag(child).unwrap_or_default()).filter(|x| *x != child && pairs.iter().all(|(gone, _)| gone != x));
            match twin {
                Some(x) => pairs.push((child, x)),
                None => moves.push((child, t)),
            }
        }
    }
    let mut ops = Vec::new();
    let mut said = Vec::new();
    let mut draft = Draft::new(doc, a);
    let mut project = doc.project().clone();
    for (f, t) in &pairs {
        let (f_key, t_key) = (designations::hex(*f), designations::hex(*t));
        let (f_name, t_name) = (tree.designation(*f), tree.designation(*t));
        let mut moved = uses.counts(a, &f_key).words();
        if let Some(housing) = enclosure_of(doc, a, &f_key) {
            moved = if uses.counts(a, &f_key).unused() { "its enclosure".into() } else { format!("{moved} and its enclosure") };
            if enclosure_of(doc, a, &t_key).is_some() {
                return Err(CmdError::refused(format!("Both {f_name} and {t_name} have an enclosure; delete one first (`deleteenclosure`).")));
            }
            if let Some(before) = doc.enclosures().get(&housing) {
                let after = ecad_model::Enclosure { location: LocationId(*t), ..before.clone() };
                ops.push(Op::ModifyEnclosure { id: housing, before: before.clone(), after });
            }
        }
        if designations::default_key(&project, a).as_deref() == Some(f_key.as_str()) {
            project = designations::with_default_key(&project, a, Some(&t_key));
        }
        take_users(doc, uses, a, &f_key, &t_key, &mut ops);
        // A report of the location is of the one kept.
        for (id, r) in reports_of(doc, a, *f) {
            ops.push(Op::ModifyReport { id, before: r.clone(), after: Report { place: Place::Location(LocationId(*t)), ..r.clone() } });
        }
        said.push(MergedPair { from: f_name, into: t_name, moved });
    }
    if project != *doc.project() {
        ops.push(Op::ModifyProject { before: doc.project().clone(), after: project.clone() });
    }
    for (child, t) in moves {
        draft.put_under(child, Some(t))?;
    }
    for (f, t) in pairs.iter().rev() {
        // The kept entry takes the description in each language it has none in, and the user fields it leaves blank.
        if let Some(gone) = designations::stored(doc.project(), a, *f) {
            draft.modify(*t, |x| {
                let mut descriptions = gone.descriptions().clone();
                descriptions.extend(x.descriptions().clone());
                let mut after = x.with(x.raw_parent(), x.tag().clone(), descriptions);
                if let (DesignationEntry::Location(kept), DesignationEntry::Location(gone)) = (&mut after, &gone) {
                    crate::user_fields::take(doc, ecad_model::objects::fields::Object::Designation, &mut kept.user, &gone.user);
                }
                after
            })?;
        }
        draft.remove(*f)?;
    }
    ops.extend(draft.finish()?);
    let label = format!("Merge {} {} into {} ({})", a.word(), from.designation, into.designation, uses.counts(a, &from.key).words());
    Ok(Merged { ops, label, key: into.key, pairs: said })
}

/// Give every user of entry `from` the entry `into`: the ops, added to `ops`.
fn take_users(doc: &Document, uses: &Uses, a: Aspect, from: &str, into: &str, ops: &mut Vec<Op>) {
    let Some(users) = uses.users(a, from) else { return };
    for (o, prop) in &users.references {
        match o {
            ObjectRef::Page(pg) => {
                if let Some(page) = doc.pages().get(pg).filter(|p| designations::page_key(p, a).as_deref() == Some(from)) {
                    let after = designations::with_page_key(page, a, Some(into));
                    ops.push(Op::ModifyPage { id: *pg, before: page.clone(), after });
                }
            }
            // The project's default is the project's own data.
            ObjectRef::Project => {}
            // A device's own value is a field; its `fixed` flag stays as it was.
            ObjectRef::Device(c) if prop == a.property() => {
                crate::devices::edit_planned(doc, ops, *c, |d| {
                    if designations::device_key(d, a).as_deref() == Some(from) {
                        let fixed = designations::device_fixed(d, a);
                        *d = designations::with_device_key(d, a, Some(into), fixed);
                    }
                });
            }
            // A device's part override is a field too.
            ObjectRef::Device(c) if designations::part_of_prop(prop).is_some() => {
                let part = designations::part_of_prop(prop);
                let (from_id, into_id) = (designations::raw(from).map(LocationId), designations::raw(into).map(LocationId));
                crate::devices::edit_planned(doc, ops, *c, |d| {
                    if let (Some(p), Some(f), Some(i)) = (part, from_id, into_id)
                        && d.part_locations.get(&p) == Some(&f)
                    {
                        d.part_locations.insert(p, i);
                    }
                });
            }
            _ => {
                let before = property_of(doc, *o, prop);
                if before.as_deref() == Some(from) {
                    match o {
                        ObjectRef::Cable(k) => Op::set_cable_property(doc, ops, *k, prop, Some(into.to_string())),
                        _ => ops.push(Op::SetProperty { object: *o, key: prop.clone(), before, after: Some(into.to_string()) }),
                    }
                }
            }
        }
    }
    // A location box's values are its aid's fields.
    for b in &users.boxes {
        let Some(before @ ecad_model::Aid::Box(x)) = doc.aids().get(b) else { continue };
        if designations::box_key(x, a).as_deref() == Some(from) {
            let after = ecad_model::Aid::Box(designations::with_box_key(x, a, Some(into)));
            ops.push(Op::ModifyAid { id: *b, before: before.clone(), after });
        }
    }
    // An item's values are its own fields too.
    for i in &users.items {
        let Some(before) = doc.loose_parts().get(i) else { continue };
        if designations::item_key(before, a).as_deref() == Some(from) {
            ops.push(Op::ModifyLoosePart { id: *i, before: before.clone(), after: designations::with_item_key(before, a, Some(into)) });
        }
    }
}

/// The enclosure of entry `key`, when it is a location with one: the enclosure and its panel layout page hold it, so
/// it is not unused.
fn enclosure_of(doc: &Document, a: Aspect, key: &str) -> Option<ecad_model::EnclosureId> {
    let id = designations::raw(key).filter(|_| a == Aspect::Location)?;
    crate::panel::enclosure_at(doc, LocationId(id))
}

/// The reports kept of entry `entry` of aspect `a`, a location.
fn reports_of(doc: &Document, a: Aspect, entry: u128) -> impl Iterator<Item = (ReportId, &Report)> {
    let place = Place::Location(LocationId(entry));
    doc.reports().iter().filter(move |(_, r)| a == Aspect::Location && r.place == place).map(|(id, r)| (*id, r))
}

/// The entries of aspect `a` that something needs: one that is used, has an enclosure or a report is of, and every entry
/// above it.
fn needed(doc: &Document, uses: &Uses, a: Aspect, tree: &Tree, entries: &[Entry]) -> BTreeSet<u128> {
    let needs =
        |e: &&Entry| !uses.counts(a, &e.key).unused() || enclosure_of(doc, a, &e.key).is_some() || reports_of(doc, a, id_of(e)).next().is_some();
    entries.iter().filter(needs).flat_map(|e| tree.above(id_of(e))).collect()
}

/// `designationremove {aspect?, unused: true}` (**Remove unused**): the ops removing every entry that nothing uses
/// and that stands above no entry in use (of `only`, else of both trees), and their full designations.
///
/// # Errors
/// None of its own.
pub(crate) fn plan_remove_unused(doc: &Document, uses: &Uses, only: Option<Aspect>) -> Result<(Vec<Op>, Vec<String>), CmdError> {
    let (mut ops, mut gone) = (Vec::new(), Vec::new());
    for a in Aspect::ALL.into_iter().filter(|a| only.is_none_or(|o| o == *a)) {
        let mut draft = Draft::new(doc, a);
        let tree = draft.tree();
        let entries = tree.entries();
        let needed = needed(doc, uses, a, &tree, &entries);
        // What is under an entry goes before it.
        for e in entries.iter().rev().filter(|e| !needed.contains(&id_of(e))) {
            draft.remove(id_of(e))?;
        }
        gone.extend(entries.iter().filter(|e| !needed.contains(&id_of(e))).map(|e| e.designation.clone()));
        ops.extend(draft.finish()?);
    }
    Ok((ops, gone))
}

/// `designationremove {aspect, key | tag, children?}`: the ops removing an entry nothing uses, with everything under
/// it when `children`, and the full designations removed.
///
/// # Errors
/// No entry named; it, or an entry under it, is used or has an enclosure; or it has entries under it and `children`
/// is not said.
pub(crate) fn plan_remove(
    doc: &Document, uses: &Uses, a: Aspect, key: Option<&str>, tag: Option<&str>, children: bool,
) -> Result<(Vec<Op>, Vec<String>), CmdError> {
    let e = named_key_or_tag(doc, a, key, tag)?;
    let mut draft = Draft::new(doc, a);
    let tree = draft.tree();
    let going: Vec<Entry> = tree.entries().into_iter().filter(|x| tree.is_under(id_of(x), id_of(&e))).collect();
    if !children && going.len() > 1 {
        let n = going.len() - 1;
        let what = if n == 1 { "1 entry".to_string() } else { format!("{n} entries") };
        return Err(CmdError::refused(format!("{} has {what} under it. Remove them too with `children`, or move them first.", e.designation)));
    }
    for x in &going {
        if enclosure_of(doc, a, &x.key).is_some() {
            return Err(CmdError::refused(format!("{} has an enclosure. Delete it first (`deleteenclosure`).", x.designation)));
        }
        let counts = uses.counts(a, &x.key);
        if !counts.unused() {
            return Err(CmdError::refused(format!("{} is used by {}. Give them another {} first.", x.designation, counts.words(), a.word())));
        }
    }
    for x in going.iter().rev() {
        draft.remove(id_of(x))?;
    }
    Ok((draft.finish()?, going.into_iter().map(|x| x.designation).collect()))
}

/// Whether the transactions after the first `seen` of `ledger`'s log could change the designation
/// rows (`ecad_engine::commands::designation::rows`): an op on the list, on a `function` /
/// `location` / `location.<type>` value, or a device, page, enclosure, cable or item created or deleted
/// (the Settings slot's update map).
pub fn rows_changed_since(ledger: &ecad_model::Ledger, seen: usize) -> bool {
    let log = ledger.log();
    if seen > log.len() {
        return true;
    }
    log.get(seen..).unwrap_or_default().iter().flat_map(|tx| tx.ops.iter()).any(|op| match op {
        Op::SetProperty { key, .. } => Aspect::of_property(key).is_some() || key == crate::language::LANGUAGE.key,
        // It may hold another drawing language, which says which description is shown.
        Op::SetLibrary { .. } | Op::SetStandard { .. } => true,
        Op::ModifyDevice { before, after, .. } => before.location != after.location || before.function != after.function,
        Op::CreateDevice { .. } | Op::DeleteDevice { .. } | Op::AddPage { .. } | Op::RemovePage { .. } | Op::ModifyProject { .. } => true,
        Op::AddDesignation(_) | Op::RemoveDesignation(_) | Op::ModifyDesignation { .. } => true,
        Op::CreateEnclosure { .. } | Op::DeleteEnclosure { .. } | Op::ModifyEnclosure { .. } => true,
        Op::CreateCable { .. } | Op::DeleteCable { .. } => true,
        Op::ModifyCable { before, after, .. } => before.ends != after.ends,
        Op::CreateAid { aid, .. } | Op::DeleteAid { aid, .. } => aid.as_box().is_some(),
        Op::ModifyAid { before, after, .. } => match (before.as_box(), after.as_box()) {
            (Some(b), Some(x)) => b.location != x.location || b.function != x.function,
            (b, x) => b.is_some() || x.is_some(),
        },
        Op::CreateLoosePart { part, .. } | Op::DeleteLoosePart { part, .. } => part.location.is_some() || part.function.is_some(),
        Op::ModifyLoosePart { before, after, .. } => before.location != after.location || before.function != after.function,
        Op::ModifyPage { before, after, .. } => {
            let ch = before.change(after);
            ch.location || ch.function
        }
        _ => false,
    })
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run)

/// One entry of a tree with its counts.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct DesignationRow {
    /// Its key: what devices, boxes and pages store.
    pub key: String,
    /// The key of the entry it sits under; none at the top level.
    pub parent: Option<String>,
    /// How many levels stand above it.
    pub depth: usize,
    /// The tag of its own level: "=F1", "+CP1".
    pub tag: String,
    /// Its full designation, as everything shows it: "+SITE+ROOM+CP1".
    pub designation: String,
    /// What it is, as the drawing shows it: in the drawing language, else the first there is.
    pub description: Option<String>,
    /// What it is, by the language each was typed in.
    #[serde(default)]
    pub descriptions: BTreeMap<Language, String>,
    /// How many devices have it.
    pub devices: usize,
    /// How many devices have it or an entry under it.
    pub under: usize,
    /// How many devices store it in an override (`location.<type>`).
    pub overrides: usize,
    /// How many location boxes have it.
    pub boxes: usize,
    /// How many items of the BOM (parts bought with no device) have it.
    #[serde(default)]
    pub items: usize,
    /// How many cables are planned to end there.
    #[serde(default)]
    pub cables: usize,
    /// How many pages are in it: a page that names it, one that takes it from its enclosure (a layout
    /// page) or from the project default, and one that shows a device that has it. Each page counts once.
    pub pages: usize,
    /// How many pages are in it or in an entry under it. Each page counts once.
    pub pages_under: usize,
    /// Whether it is a location with an enclosure.
    pub enclosure: bool,
    /// Whether it is the project default.
    pub default: bool,
    /// Whether nothing uses it or an entry under it, and none of them has an enclosure.
    pub unused: bool,
    /// What uses it, in words.
    pub uses: String,
    /// A location's user fields that have a name or a value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub user_fields: Vec<crate::user_fields::UserField>,
}

impl DesignationRow {
    /// What uses it, as a sentence the language shown can say (`uses` is its English).
    pub fn said(&self) -> crate::checks::Sentence {
        let counts = designations::Counts {
            devices: self.devices,
            boxes: self.boxes,
            pages: self.pages,
            overrides: self.overrides,
            items: self.items,
            cables: self.cables,
            project: self.default,
        };
        match counts.unused() {
            true if self.enclosure => crate::checks::Sentence::new("its enclosure"),
            true if !self.unused => crate::checks::Sentence::new("what is under it"),
            _ => counts.sentence(),
        }
    }

    /// What uses `branch`, an entry and everything under it in tree order, as one sentence.
    pub fn said_of_branch(branch: &[DesignationRow]) -> crate::checks::Sentence {
        let sum = |of: fn(&DesignationRow) -> usize| branch.iter().map(of).sum();
        designations::Counts {
            devices: branch.first().map_or(0, |r| r.under),
            boxes: sum(|r| r.boxes),
            pages: branch.first().map_or(0, |r| r.pages_under),
            overrides: sum(|r| r.overrides),
            items: sum(|r| r.items),
            cables: sum(|r| r.cables),
            project: branch.iter().any(|r| r.default),
        }
        .sentence()
    }
}

/// One aspect's list.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq, Default)]
pub struct DesignationList {
    /// Its entries in tree order: each one, then what is under it.
    pub entries: Vec<DesignationRow>,
    /// Keys stored with no entry (only merges of branches make them).
    pub missing: Vec<String>,
}

/// What `designations` answers: each aspect asked for, under its plural.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq, Default)]
pub struct DesignationsReply {
    /// The functions, when asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub functions: Option<DesignationList>,
    /// The locations, when asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locations: Option<DesignationList>,
}
impl Reply for DesignationsReply {}

impl DesignationsReply {
    /// Aspect `a`'s entries (none when it was not asked for).
    pub fn entries(&self, a: Aspect) -> &[DesignationRow] {
        let list = match a {
            Aspect::Function => &self.functions,
            Aspect::Location => &self.locations,
        };
        list.as_ref().map_or(&[], |l| &l.entries)
    }
}

/// The list with its counts, as `designations` answers (`only`: one aspect), for the command and
/// for Settings ▸ Project. `uses` must be caught up.
pub fn rows(doc: &Document, uses: &Uses, only: Option<Aspect>) -> DesignationsReply {
    let mut out = DesignationsReply::default();
    for a in Aspect::ALL.into_iter().filter(|a| only.is_none_or(|o| o == *a)) {
        let default = designations::default_key(doc.project(), a);
        let mut pages: BTreeMap<String, BTreeSet<ecad_model::PageId>> = BTreeMap::new();
        for p in doc.pages().keys() {
            if let Some(k) = designations::inherited_key(doc, *p, a) {
                pages.entry(k).or_default().insert(*p);
            }
        }
        for (id, d) in doc.devices() {
            if let Some(k) = designations::device_key(d, a) {
                let on = doc.representations_of(ecad_model::Subject::Device(*id)).map(|(_, r)| r.page);
                pages.entry(k).or_default().extend(on);
            }
        }
        let tree = Tree::of(doc.project(), Language::of(doc), a);
        let listed = tree.entries();
        let needed = needed(doc, uses, a, &tree, &listed);
        // Each device and page counts at its own entry and at every one above it.
        let mut under: BTreeMap<u128, (usize, BTreeSet<ecad_model::PageId>)> = BTreeMap::new();
        for e in &listed {
            let n = uses.counts(a, &e.key).devices;
            let on = pages.get(&e.key);
            for x in tree.above(id_of(e)) {
                let (devices, all) = under.entry(x).or_default();
                *devices += n;
                all.extend(on.into_iter().flatten());
            }
        }
        let entries = listed
            .into_iter()
            .map(|e| {
                let id = id_of(&e);
                let c = uses.counts(a, &e.key);
                let in_it = pages.get(&e.key).map_or(0, BTreeSet::len);
                DesignationRow {
                    default: default.as_ref() == Some(&e.key),
                    enclosure: enclosure_of(doc, a, &e.key).is_some(),
                    under: under.get(&id).map_or(0, |u| u.0),
                    pages_under: under.get(&id).map_or(0, |u| u.1.len()),
                    key: e.key,
                    parent: e.parent,
                    depth: e.depth,
                    tag: e.tag,
                    designation: e.designation,
                    description: e.description,
                    descriptions: e.descriptions.into_iter().map(|(l, d)| (l, d.to_string())).collect(),
                    devices: c.devices,
                    overrides: c.overrides,
                    boxes: c.boxes,
                    items: c.items,
                    pages: in_it,
                    cables: c.cables,
                    unused: !needed.contains(&id),
                    uses: c.words(),
                    user_fields: match designations::stored(doc.project(), a, id) {
                        Some(DesignationEntry::Location(x)) => {
                            crate::user_fields::rows(doc, ecad_model::objects::fields::Object::Designation, &x.user)
                        }
                        Some(DesignationEntry::Function(_)) | None => Vec::new(),
                    },
                }
            })
            .collect();
        // Stored keys with no entry (only merges of branches make them).
        let missing = uses.keys(a).filter(|k| designations::designation_of(doc, a, k).is_none()).map(str::to_string).collect();
        let list = Some(DesignationList { entries, missing });
        match a {
            Aspect::Function => out.functions = list,
            Aspect::Location => out.locations = list,
        }
    }
    out
}

/// The project's functions and locations in tree order, each with its key, its parent's key, its own tag, its full
/// designation, its description and what uses it. Read only.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct DesignationsParams {
    /// Function or location (default: both).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect: Option<Aspect>,
    /// Only this entry and what is under it: its key or designation (with `aspect`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub under: Option<String>,
    /// Only the entries whose designation, description or a user field holds this text, without case, and those above them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
}

/// `designations`: the project's lists of functions and locations.
pub enum Designations {}
impl Request for Designations {
    const ID: &'static str = "designations";
    type Params = DesignationsParams;
    type Reply = DesignationsReply;
}

impl Generic for Designations {
    const TITLE: &'static str = "Functions and Locations";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn check(p: &DesignationsParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        if p.under.is_some() { required_aspect(p.aspect).map(|_| ()) } else { Ok(()) }
    }

    fn run(p: DesignationsParams, cx: &mut Cx<'_>) -> Result<Outcome<DesignationsReply>, CmdError> {
        let doc = cx.doc;
        let mut reply = rows(doc, cx.uses(), p.aspect);
        let top = match &p.under {
            Some(t) => Some(named(doc, required_aspect(p.aspect)?, Some(t), "under")?),
            None => None,
        };
        let search = p.search.map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty());
        for (a, list) in [(Aspect::Function, &mut reply.functions), (Aspect::Location, &mut reply.locations)] {
            let Some(list) = list else { continue };
            let tree = Tree::of(doc.project(), Language::of(doc), a);
            let id = |r: &DesignationRow| designations::raw(&r.key).unwrap_or_default();
            if let Some(top) = &top {
                list.entries.retain(|r| tree.is_under(id(r), id_of(top)));
            }
            if let Some(t) = &search {
                let holds = |r: &DesignationRow| {
                    r.designation.to_lowercase().contains(t)
                        || r.description.as_ref().is_some_and(|d| d.to_lowercase().contains(t))
                        || r.user_fields.iter().filter(|f| f.name.is_some()).filter_map(|f| f.value.as_ref()).any(|v| v.to_lowercase().contains(t))
                };
                let kept: BTreeSet<u128> = list.entries.iter().filter(|r| holds(r)).flat_map(|r| tree.above(id(r))).collect();
                list.entries.retain(|r| kept.contains(&id(r)));
            }
        }
        Ok(Outcome::answer(reply))
    }
}

/// What `designationadd`, `designationedit` and `designationmove` answer: the entry, and whether anything changed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct DesignationChanged {
    /// Whether the list changed.
    pub changed: bool,
    /// The entry's key.
    pub key: String,
    /// The tag of its own level after the call.
    pub tag: String,
    /// Its full designation after the call.
    pub designation: String,
}
impl Reply for DesignationChanged {}

/// Adds a function or location. A full designation adds the levels above it that are not there ("+SITE+ROOM+CP1").
/// One transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddParams {
    /// Function or location.
    pub aspect: Aspect,
    /// The tag, or a full designation: "=F1", "+CP1", "+SITE+ROOM+CP1".
    pub tag: String,
    /// The entry to add it under: its key or designation (default: the top level).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// What it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The language `description` is in (default: the drawing language).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
}

/// `designationadd`.
pub enum Designationadd {}
impl Request for Designationadd {
    const ID: &'static str = "designationadd";
    type Params = AddParams;
    type Reply = DesignationChanged;
}

impl Generic for Designationadd {
    const TITLE: &'static str = "Add Function or Location";

    fn check(p: &AddParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        language_of_a_description(p.language, p.description.is_some())
    }

    fn run(p: AddParams, cx: &mut Cx<'_>) -> Result<Outcome<DesignationChanged>, CmdError> {
        Ok(plan_add(cx.doc, cx.ids, p.aspect, &p.tag, p.parent.as_deref(), p.description.as_deref(), p.language)?.outcome())
    }
}

/// Moves an entry, with everything under it, under another (`parent`), or to the top level (`"parent": null`).
/// Everything that stores one of them shows its new full designation. One transaction; refused inside itself, and
/// where the parent already has an entry with its tag: merge instead.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveParams {
    /// Function or location.
    pub aspect: Aspect,
    /// The entry to move: its key or designation.
    pub from: String,
    /// The entry to put it under: its key or designation, or null for the top level.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub parent: Option<Option<String>>,
}

/// `designationmove`.
pub enum Designationmove {}
impl Request for Designationmove {
    const ID: &'static str = "designationmove";
    type Params = MoveParams;
    type Reply = DesignationChanged;
}

impl Generic for Designationmove {
    const TITLE: &'static str = "Move Function or Location";

    fn check(p: &MoveParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        match p.parent {
            Some(_) => Ok(()),
            None => Err(CmdError::input("`parent` is required: the entry to put it under, or null for the top level")),
        }
    }

    fn run(p: MoveParams, cx: &mut Cx<'_>) -> Result<Outcome<DesignationChanged>, CmdError> {
        Ok(plan_move(cx.doc, p.aspect, &p.from, p.parent.flatten().as_deref())?.outcome())
    }
}

/// Renames or describes an entry, or sets a location's user fields: `{aspect, key, tag?, description?}` (`tag` is the new tag), or `{aspect,
/// tag, to, description?}` (`tag` names the entry, `to` is the new tag). The new tag is that of its own level
/// ("+CP10"); it stays under its parent. Everything that stores the key, or that of an entry under it, shows the new
/// tag. One transaction; a tag an entry beside it has is refused: merge instead.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditParams {
    /// Function or location.
    pub aspect: Aspect,
    /// The entry's key; with it, `tag` is the new tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The new tag (with `key`), or the entry's designation (without).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// The new tag (without `key`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The old name of `to`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_tag: Option<String>,
    /// The description in `language`, or null to clear it; those in other languages stay.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub description: Option<Option<String>>,
    /// The language `description` is in (default: the drawing language).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
    /// Values of a location's user fields, each by its number (`"1"`) or the name shown; "" or null clears one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<crate::user_fields::Given>,
}

/// `designationedit`.
pub enum Designationedit {}
impl Request for Designationedit {
    const ID: &'static str = "designationedit";
    type Params = EditParams;
    type Reply = DesignationChanged;
}

impl Generic for Designationedit {
    const TITLE: &'static str = "Rename Function or Location";

    fn check(p: &EditParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        language_of_a_description(p.language, p.description.is_some())
    }

    fn run(p: EditParams, cx: &mut Cx<'_>) -> Result<Outcome<DesignationChanged>, CmdError> {
        let edit = EditInput {
            key: p.key,
            tag: p.tag,
            to: p.to,
            new_tag: p.new_tag,
            description: p.description,
            language: p.language,
            user: p.user.unwrap_or_default(),
        };
        Ok(plan_edit(cx.doc, p.aspect, edit)?.outcome())
    }
}

/// Every user of `from` takes `into`, what is under `from` goes under `into`, and `from` is removed. An entry under
/// `from` whose tag one under `into` has is merged into that one the same way. One transaction; refused when two
/// entries merged both have an enclosure.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MergeParams {
    /// Function or location.
    pub aspect: Aspect,
    /// The entry merged away: its key or designation.
    pub from: String,
    /// The entry kept: its key or designation.
    pub into: String,
}

/// What `designationmerge` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct DesignationmergeReply {
    /// Always true.
    pub changed: bool,
    /// The kept entry's key.
    pub key: String,
    /// Every pair merged: the two named, then the entries under them that share a tag.
    pub merged: Vec<MergedPair>,
}
impl Reply for DesignationmergeReply {}

/// `designationmerge`.
pub enum Designationmerge {}
impl Request for Designationmerge {
    const ID: &'static str = "designationmerge";
    type Params = MergeParams;
    type Reply = DesignationmergeReply;
}

impl Generic for Designationmerge {
    const TITLE: &'static str = "Merge Functions or Locations";

    fn run(p: MergeParams, cx: &mut Cx<'_>) -> Result<Outcome<DesignationmergeReply>, CmdError> {
        let doc = cx.doc;
        let m = plan_merge(doc, cx.uses(), p.aspect, &p.from, &p.into)?;
        Ok(Outcome::edit(m.label, m.ops, DesignationmergeReply { changed: true, key: m.key, merged: m.pairs }))
    }
}

/// Removes an entry nothing uses (`{aspect, key | tag}`), with everything under it when `children` is true, or
/// every entry nothing uses (`{aspect?, unused: true}`; one stays while an entry under it is used). One transaction.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct RemoveParams {
    /// Function or location (with `unused`, default both).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect: Option<Aspect>,
    /// The entry's key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The entry's designation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// Remove everything under the entry too (default: an entry with others under it is refused).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub children: Option<bool>,
    /// Remove every entry nothing uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unused: Option<bool>,
}

/// What `designationremove` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct DesignationremoveReply {
    /// Whether anything was removed.
    pub changed: bool,
    /// The full designations removed, in tree order.
    pub removed: Vec<String>,
}
impl Reply for DesignationremoveReply {}

/// `designationremove`.
pub enum Designationremove {}
impl Request for Designationremove {
    const ID: &'static str = "designationremove";
    type Params = RemoveParams;
    type Reply = DesignationremoveReply;
}

impl Generic for Designationremove {
    const TITLE: &'static str = "Remove Function or Location";

    fn check(p: &RemoveParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        match p.unused == Some(true) {
            true => Ok(()),
            false => required_aspect(p.aspect).map(|_| ()),
        }
    }

    fn run(p: RemoveParams, cx: &mut Cx<'_>) -> Result<Outcome<DesignationremoveReply>, CmdError> {
        let doc = cx.doc;
        if p.unused == Some(true) {
            let (ops, removed) = plan_remove_unused(doc, cx.uses(), p.aspect)?;
            if removed.is_empty() {
                return Ok(Outcome::answer(DesignationremoveReply { changed: false, removed }));
            }
            let n = removed.len();
            let label = format!("Remove {n} unused {}", if n == 1 { "entry" } else { "entries" });
            return Ok(Outcome::edit(label, ops, DesignationremoveReply { changed: true, removed }));
        }
        let a = required_aspect(p.aspect)?;
        let (ops, removed) = plan_remove(doc, cx.uses(), a, p.key.as_deref(), p.tag.as_deref(), p.children == Some(true))?;
        let label = format!("Remove {} {}", a.word(), removed.first().map_or("", String::as_str));
        Ok(Outcome::edit(label, ops, DesignationremoveReply { changed: true, removed }))
    }
}
