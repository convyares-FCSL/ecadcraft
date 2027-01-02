//! The project's own data: the trees of locations and functions and the project's
//! default location and function.
//!
//! # Semantics
//! - The project holds one tree of locations (`+CP1`) and one of functions (`=F1`). Each entry has
//!   a stable id, allocated when it is made and recorded in the op, the entry it sits under (none at
//!   the top), the **tag** of its own level, starting with its tree's sign and unique (ignoring
//!   case) among the entries under the same parent, and any number of **descriptions**.
//! - An entry's **full designation** is the tags from the top level down to it, `+SITE+ROOM+CP1`
//!   ([`Project::location_designation`]). It is worked out, never stored.
//! - Pages, the project and devices refer to an entry by its id, so renaming or moving an entry is one
//!   edit of that entry. An id with no entry (an entry a merge removed) shows `?`.
//! - An entry changes only through its own ops ([`DesignationEntry`]); the lists are kept in the order
//!   of the ids, so an entry taken out and put back is where it was.
//! - The revision rows are [`Revision`]s in issue order, numbered from 1; every
//!   row but the last is issued, and the last is the pending one while it is not. The revision
//!   table's columns and marker stay registry values (they have a standard level).
//! - The rest of the project changes through one op, [`crate::Op::ModifyProject`].
//!
//! This module excludes what a tag means for a device (ecad-electrical's `locations` and
//! `designations`) and the commands.
#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::document::rev::{Rev, RevScheme};
use crate::naming::id::{FunctionId, LocationId};
use crate::naming::text::Text;
use crate::{ModelError, Word};

/// Most characters of a tag (with its sign).
pub const MAX_TAG: usize = 16;
/// Most characters of one description of a list entry.
pub(crate) const MAX_LIST_DESCRIPTION: usize = 128;
/// Most levels of a location or a function.
pub const MAX_LEVELS: usize = 8;
/// Most entries in one tree (a bound on hostile files).
pub(crate) const MAX_ENTRIES: usize = 10_000;

/// The tag of one level of a location or function (`+CP1`, `=F1`).
pub type ListTag = Text<MAX_TAG>;
/// One description of a list entry.
pub type ListDescription = Text<MAX_LIST_DESCRIPTION>;

crate::word_enum! {
    /// A language a project's pages and reports can print in, and a description can be typed in.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum Language {
        #[default]
        English,
        German,
        French,
    }
}

/// The descriptions of a list entry, at most one per language, in the order of [`Language`]. A language without one is
/// not in it.
pub type Descriptions = BTreeMap<Language, ListDescription>;

/// One entry of the location or function tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListEntry<I> {
    pub id: I,
    /// The entry it sits under; `None` at the top level.
    #[serde(default = "none", skip_serializing_if = "Option::is_none")]
    pub parent: Option<I>,
    /// Its own level's tag, with its sign: `+CP1`. Not the full designation.
    pub tag: ListTag,
    /// Its descriptions, each under the language it was typed in.
    #[serde(default, skip_serializing_if = "Descriptions::is_empty")]
    pub descriptions: Descriptions,
    /// A location's values of its user fields; left out while it has none. A function has none ([`Project::problem`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub user: crate::objects::user::UserValues,
}

fn none<I>() -> Option<I> {
    None
}

impl<I> ListEntry<I> {
    /// A top-level entry with `tag` and nothing else.
    pub fn new(id: I, tag: ListTag) -> Self {
        ListEntry { id, parent: None, tag, descriptions: Descriptions::new(), user: BTreeMap::new() }
    }

    /// The description a project drawn in `language` shows: the one in it, else the first there is.
    ///
    /// # Example
    /// ```
    /// use ecad_model::{Language, ListEntry, LocationId};
    /// let mut e = ListEntry::new(LocationId(1), "+CP1".parse().unwrap());
    /// assert_eq!(e.description(Language::French), None);
    /// e.descriptions.insert(Language::German, "Pumpenrahmen".parse().unwrap());
    /// assert_eq!(e.description(Language::French).unwrap().as_str(), "Pumpenrahmen");
    /// ```
    pub fn description(&self, language: Language) -> Option<&ListDescription> {
        self.descriptions.get(&language).or_else(|| self.descriptions.values().next())
    }
}

/// A location (`+CP1`).
pub type Location = ListEntry<LocationId>;
/// A function (`=F1`).
pub type Function = ListEntry<FunctionId>;

/// One entry of either tree, as the ops that add, remove and change it hold it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub enum DesignationEntry {
    Location(Location),
    Function(Function),
}

impl DesignationEntry {
    /// Its id's number.
    pub fn raw_id(&self) -> u128 {
        match self {
            DesignationEntry::Location(e) => e.id.0,
            DesignationEntry::Function(e) => e.id.0,
        }
    }

    /// The tag of its own level.
    pub fn tag(&self) -> &ListTag {
        match self {
            DesignationEntry::Location(e) => &e.tag,
            DesignationEntry::Function(e) => &e.tag,
        }
    }

    /// The number of the entry it sits under, if any.
    pub fn raw_parent(&self) -> Option<u128> {
        match self {
            DesignationEntry::Location(e) => e.parent.map(|p| p.0),
            DesignationEntry::Function(e) => e.parent.map(|p| p.0),
        }
    }

    /// Its descriptions.
    pub fn descriptions(&self) -> &Descriptions {
        match self {
            DesignationEntry::Location(e) => &e.descriptions,
            DesignationEntry::Function(e) => &e.descriptions,
        }
    }

    /// Itself with `tag` and `descriptions`, its user fields as they are, under the entry numbered `parent` of its tree.
    pub fn with(&self, parent: Option<u128>, tag: ListTag, descriptions: Descriptions) -> DesignationEntry {
        match self {
            DesignationEntry::Location(e) => {
                DesignationEntry::Location(ListEntry { id: e.id, parent: parent.map(LocationId), tag, descriptions, user: e.user.clone() })
            }
            DesignationEntry::Function(e) => {
                DesignationEntry::Function(ListEntry { id: e.id, parent: parent.map(FunctionId), tag, descriptions, user: e.user.clone() })
            }
        }
    }

    /// Whether it and `other` read the same: the same tag under the same parent. What everything under it is
    /// called depends on nothing else.
    pub fn reads_as(&self, other: &DesignationEntry) -> bool {
        match (self, other) {
            (DesignationEntry::Location(a), DesignationEntry::Location(b)) => a.tag == b.tag && a.parent == b.parent,
            (DesignationEntry::Function(a), DesignationEntry::Function(b)) => a.tag == b.tag && a.parent == b.parent,
            _ => false,
        }
    }
}

/// The project's own data. Every field is left out of records while empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    /// What the project is: title, drawing number, customer, site, status, the cover's notes.
    #[serde(default, skip_serializing_if = "ProjectInfo::is_empty")]
    pub info: ProjectInfo,
    /// The locations, by id; each names the one it sits under.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub locations: Vec<Location>,
    /// The functions, by id; each names the one it sits under.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub functions: Vec<Function>,
    /// The location of every page that sets none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<LocationId>,
    /// The function of every page that sets none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<FunctionId>,
    /// The revision rows, in issue order (row `n` is at `n - 1`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revisions: Vec<Revision>,
    /// Which revs the project has and what follows each. Fixed once anything is issued.
    #[serde(default, skip_serializing_if = "RevScheme::is_default")]
    pub rev_scheme: RevScheme,
    /// Each tag prefix's high-water reset (upper-case letters, `K`): written by a renumber, read by the next-tag
    /// numbers ([`crate::naming::tag::note_ops`]). Internal: never merged, never listed.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub numbering_high: std::collections::BTreeMap<TagPrefix, HighMark>,
}

/// A tag prefix as the high-water marks key it: upper-case letters (`K`).
pub type TagPrefix = crate::naming::text::Text<8>;

/// One prefix's high-water reset: `mark` is the new mark, `was` the mark it replaced and `generation` one more than the
/// reset it overwrites (the generation tells a reset, which raises it, from its undo, which lowers it, so an undone
/// reset never counts as a new one; it also makes every reset a change, even to the same mark).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HighMark {
    pub mark: u64,
    pub was: u64,
    pub generation: u64,
}

/// The project-property key a `keep_project_key` filter (Restore, merge) is asked about for the
/// revision rows: rows are history, kept as they are now unless the filter accepts this key.
pub const REVISIONS_KEY: &str = "rev.";

impl Project {
    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        *self == Project::default()
    }

    /// The location `id`, if the list has it.
    pub fn location(&self, id: LocationId) -> Option<&Location> {
        self.locations.iter().find(|e| e.id == id)
    }

    /// The function `id`, if the list has it.
    pub fn function(&self, id: FunctionId) -> Option<&Function> {
        self.functions.iter().find(|e| e.id == id)
    }

    /// The full designation of location `id` (`+SITE+ROOM+CP1`), if the project has it.
    pub fn location_designation(&self, id: LocationId) -> Option<String> {
        designation(&self.locations, id)
    }

    /// The full designation of function `id` (`=PLANT=PUMPS`), if the project has it.
    pub fn function_designation(&self, id: FunctionId) -> Option<String> {
        designation(&self.functions, id)
    }

    /// `self` with entry `after` in place of `before`: `None` for one that is added, or taken out.
    ///
    /// # Errors
    /// The entry added is there, or the one changed or taken out is not there as `before` says (only that it is
    /// there, when not `checked`).
    pub fn change_entry(&mut self, before: Option<&DesignationEntry>, after: Option<&DesignationEntry>, checked: bool) -> Result<(), ModelError> {
        use DesignationEntry as E;
        match (before, after) {
            (Some(E::Location(b)), Some(E::Location(a))) => change(&mut self.locations, Some(b), Some(a), "location", checked),
            (Some(E::Function(b)), Some(E::Function(a))) => change(&mut self.functions, Some(b), Some(a), "function", checked),
            (Some(E::Location(b)), None) => change(&mut self.locations, Some(b), None, "location", checked),
            (Some(E::Function(b)), None) => change(&mut self.functions, Some(b), None, "function", checked),
            (None, Some(E::Location(a))) => change(&mut self.locations, None, Some(a), "location", checked),
            (None, Some(E::Function(a))) => change(&mut self.functions, None, Some(a), "function", checked),
            (None, None) => Ok(()),
            (Some(_), Some(_)) => Err(ModelError::Precondition("a location never becomes a function, nor a function a location".into())),
        }
    }

    /// Why the project is not well formed, if it is not: an id twice in a tree, a parent that is not there, an entry
    /// inside itself, too many levels or entries, a tag twice under one parent (ignoring case), or a tag that is not
    /// one level of its tree (`+CP1`, `=F1`), or a function with a location's user fields.
    pub fn problem(&self) -> Option<String> {
        list_problem(&self.locations, '+', "location")
            .or_else(|| list_problem(&self.functions, '=', "function"))
            .or_else(|| {
                self.functions.iter().find(|f| !f.user.is_empty()).map(|f| format!("function {} has user fields, which are a location's", f.tag))
            })
            .or_else(|| revisions_problem(&self.revisions, &self.rev_scheme))
            .or_else(|| {
                let bad = |p: &TagPrefix| !p.as_str().bytes().all(|b| b.is_ascii_uppercase());
                let tall = |m: &HighMark| m.mark > crate::naming::tag::MAX_TAG_NUMBER || m.was > crate::naming::tag::MAX_TAG_NUMBER;
                self.numbering_high
                    .iter()
                    .find(|(p, m)| bad(p) || tall(m))
                    .map(|(p, _)| format!("a high-water mark's prefix is 1 to 8 upper-case letters and its numbers are tag numbers: {p}"))
            })
    }
}

fn revisions_problem(rows: &[Revision], scheme: &RevScheme) -> Option<String> {
    if rows.len() > MAX_REVISIONS {
        return Some(format!("more than {MAX_REVISIONS} revisions"));
    }
    if let Some(p) = scheme.problem() {
        return Some(p.to_string());
    }
    // Revs run forward: each row's rev comes after the one before (a later stage, or later in the same one).
    let mut last: Option<Rev> = None;
    for (i, r) in rows.iter().enumerate() {
        if r.issued && r.rev.is_none() {
            return Some(format!("revision {} is issued without a rev", i + 1));
        }
        if let Some(rev) = r.rev {
            if !scheme.admits(rev) {
                return Some(format!("revision {} has rev {}, which the scheme does not have", i + 1, scheme.show(rev)));
            }
            if last.is_some_and(|l| rev <= l) {
                return Some(format!("revision {} has rev {}, which does not come after the one before", i + 1, scheme.show(rev)));
            }
            last = Some(rev);
        }
    }
    let last = rows.len().saturating_sub(1);
    rows.iter().take(last).position(|r| !r.issued).map(|i| format!("revision {} is not issued but a later one exists", i + 1))
}

/// The full designation of entry `id` of `list`: its ancestors' tags from the top, then its own.
pub(crate) fn designation<I: Copy + PartialEq>(list: &[ListEntry<I>], id: I) -> Option<String> {
    let find = |id: I| list.iter().find(|e| e.id == id);
    let mut at = find(id)?;
    let mut tags = vec![at.tag.as_str()];
    while let Some(up) = at.parent.and_then(find).filter(|_| tags.len() < MAX_LEVELS) {
        tags.push(up.tag.as_str());
        at = up;
    }
    tags.reverse();
    Some(tags.concat())
}

/// Put `after` in `list` in place of `before` ([`Project::change_entry`]).
fn change<I: Copy + Ord + std::fmt::Display>(
    list: &mut Vec<ListEntry<I>>, before: Option<&ListEntry<I>>, after: Option<&ListEntry<I>>, what: &str, checked: bool,
) -> Result<(), ModelError> {
    let refuse = |msg: String| Err(ModelError::Precondition(msg));
    let at = |list: &[ListEntry<I>], id: I| list.iter().position(|e| e.id == id);
    if let Some(b) = before {
        let i = at(list, b.id).ok_or_else(|| ModelError::Precondition(format!("{what} {} does not exist", b.id)))?;
        if checked && list.get(i) != Some(b) {
            return refuse(format!("{what} {} differs from the recorded value", b.id));
        }
        if after.is_some_and(|a| a.id != b.id) {
            return refuse(format!("{what} {}: an entry keeps its id", b.id));
        }
        match (after, list.get_mut(i)) {
            (Some(a), Some(slot)) => *slot = a.clone(),
            _ => {
                list.remove(i);
            }
        }
        return Ok(());
    }
    let Some(a) = after else { return Ok(()) };
    if at(list, a.id).is_some() {
        return refuse(format!("{what} {} already exists", a.id));
    }
    list.insert(list.partition_point(|e| e.id < a.id), a.clone());
    Ok(())
}

/// Why `tag` is not one level of a tree whose sign is `sign`, if it is not: it starts with the sign, once, and has
/// a name after it.
fn level_problem(tag: &str, sign: char) -> Option<&'static str> {
    match tag.strip_prefix(sign) {
        None | Some("") => Some("does not start with its sign and a name"),
        Some(name) if name.contains(sign) => Some("has a second sign: each level is an entry of its own"),
        Some(_) => None,
    }
}

fn list_problem<I: Copy + Ord + std::fmt::Display>(list: &[ListEntry<I>], sign: char, what: &str) -> Option<String> {
    if list.len() > MAX_ENTRIES {
        return Some(format!("more than {MAX_ENTRIES} {what}s"));
    }
    let mut parents = BTreeMap::new();
    let mut tags = std::collections::BTreeSet::new();
    for e in list {
        if parents.insert(e.id, e.parent).is_some() {
            return Some(format!("{what} {} is listed twice", e.id));
        }
        if let Some(p) = level_problem(e.tag.as_str(), sign) {
            return Some(format!("{what} tag {} {p}", e.tag));
        }
        if !tags.insert((e.parent, e.tag.as_str().to_uppercase())) {
            return Some(format!("{what} tag {} is there twice under one parent", e.tag));
        }
    }
    for e in list {
        let mut above = vec![e.id];
        let mut parent = e.parent;
        while let Some(p) = parent {
            let Some(next) = parents.get(&p) else { return Some(format!("{what} {} is under {p}, which is not there", e.tag)) };
            if above.contains(&p) {
                return Some(format!("{what} {} is inside itself", e.tag));
            }
            above.push(p);
            if above.len() > MAX_LEVELS {
                return Some(format!("{what} {} is more than {MAX_LEVELS} levels deep", e.tag));
            }
            parent = *next;
        }
    }
    None
}

// ---------------------------------------------------------------- revisions

/// Most characters of a revision field's value.
pub(crate) const MAX_REV_VALUE: usize = 200;
/// Most characters of a custom revision field's name.
pub(crate) const MAX_REV_FIELD: usize = 20;
/// Most characters of a release folder as recorded.
pub(crate) const MAX_RELEASED: usize = 1000;
/// Most revisions a project holds (a bound on hostile files).
pub const MAX_REVISIONS: usize = 10_000;

/// One revision field's value.
pub type RevValue = Text<MAX_REV_VALUE>;

crate::word_enum! {
    /// A built-in revision field, in table order.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum RevField {
        Rev,
        Date,
        Description,
        Drawn,
        Checked,
        Approved,
        Ecr,
        DrawnDate,
        CheckedDate,
        ApprovedDate,
    }
}

impl RevField {
    /// Whether it holds a date.
    pub fn is_date(self) -> bool {
        matches!(self, RevField::Date | RevField::DrawnDate | RevField::CheckedDate | RevField::ApprovedDate)
    }
}

/// The name of a custom revision field (`ecr`): 1 to 20 of `a-z 0-9 _`, not a built-in field and
/// not `issued` or `released`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct CustomField(Text<MAX_REV_FIELD>);

impl CustomField {
    /// `name`, if it may name a custom field.
    pub fn new(name: &str) -> Option<CustomField> {
        let ok = (1..=MAX_REV_FIELD).contains(&name.len())
            && name.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
            && RevField::parse(name).is_none()
            && name != "issued"
            && name != "released";
        ok.then(|| Text::new(name).ok().map(CustomField)).flatten()
    }

    /// The name.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl<'de> Deserialize<'de> for CustomField {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        CustomField::new(&text).ok_or_else(|| serde::de::Error::custom(format!("\"{text}\" is not a custom revision field")))
    }
}

/// One revision row. Rows are numbered by their place in
/// [`Project::revisions`], from 1; the last row is the pending one while it is not issued.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    /// Its rev in the project's scheme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev: Option<Rev>,
    /// The date, written `YYYY-MM-DD` in records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<chrono::NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<RevValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn: Option<RevValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<RevValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved: Option<RevValue>,
    /// When it was drawn, written `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn_date: Option<chrono::NaiveDate>,
    /// When it was checked (what a project may head "Validation date"), written `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_date: Option<chrono::NaiveDate>,
    /// When it was approved (what a project may head "Verified on"), written `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved_date: Option<chrono::NaiveDate>,
    /// The engineering change request it answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ecr: Option<RevValue>,
    /// The project's own extra columns, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub custom: BTreeMap<CustomField, RevValue>,
    /// Whether it was issued; the issue is the revision point `Revision` in the document's versions.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub issued: bool,
    /// What the checks of its release left out: rows ignored, checks off, potentials not checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_out: Option<ChecksLeftOut>,
    /// The release folder, when a release issued it, relative to the project file's
    /// folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub released: Option<Text<MAX_RELEASED>>,
}

/// What a release's checks did not say, on its record: how many rows were ignored, which checks were off, and
/// which potentials were left out of the checks on supplies and joins (by the name each had).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChecksLeftOut {
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ignored: u32,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub off: std::collections::BTreeSet<crate::objects::checks::CheckKind>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub potentials: std::collections::BTreeSet<crate::connectivity::wiring::PotentialName>,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's `skip_serializing_if` passes a reference
fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl ChecksLeftOut {
    /// Whether nothing was left out.
    pub fn is_empty(&self) -> bool {
        self.ignored == 0 && self.off.is_empty() && self.potentials.is_empty()
    }
}

/// Text that is not a date: only `YYYY-MM-DD` is one.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("\"{0}\" is not a date. Write it as YYYY-MM-DD, such as 2026-11-22.")]
pub struct NotADate(pub String);

/// The date `text` spells.
///
/// # Errors
/// [`NotADate`] says what is wrong with it: only `YYYY-MM-DD` is a date.
pub fn parse_date(text: &str) -> Result<chrono::NaiveDate, NotADate> {
    let t = text.trim();
    chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d").ok().filter(|d| d.format("%Y-%m-%d").to_string() == t).ok_or_else(|| NotADate(t.to_string()))
}

impl Revision {
    /// The text of built-in field `f` (the rev as `scheme` writes it, a date as `YYYY-MM-DD`).
    pub fn text(&self, f: RevField, scheme: &RevScheme) -> Option<String> {
        let t = |v: &Option<RevValue>| v.as_ref().map(|t| t.as_str().to_string());
        let day = |v: Option<chrono::NaiveDate>| v.map(|d| d.format("%Y-%m-%d").to_string());
        match f {
            RevField::Rev => self.rev.map(|r| scheme.show(r)),
            RevField::Date => day(self.date),
            RevField::DrawnDate => day(self.drawn_date),
            RevField::CheckedDate => day(self.checked_date),
            RevField::ApprovedDate => day(self.approved_date),
            RevField::Description => t(&self.description),
            RevField::Drawn => t(&self.drawn),
            RevField::Checked => t(&self.checked),
            RevField::Approved => t(&self.approved),
            RevField::Ecr => t(&self.ecr),
        }
    }

    /// Set a date field (`None` clears it). `false` for a field that is no date.
    pub fn set_date(&mut self, f: RevField, v: Option<chrono::NaiveDate>) -> bool {
        match f {
            RevField::Date => self.date = v,
            RevField::DrawnDate => self.drawn_date = v,
            RevField::CheckedDate => self.checked_date = v,
            RevField::ApprovedDate => self.approved_date = v,
            RevField::Rev | RevField::Description | RevField::Drawn | RevField::Checked | RevField::Approved | RevField::Ecr => return false,
        }
        true
    }

    /// Set a text field (`None` clears it). `false` for `rev`, a typed value set through its own field, and for a
    /// date ([`Revision::set_date`]).
    pub fn set_text(&mut self, f: RevField, v: Option<RevValue>) -> bool {
        match f {
            RevField::Rev | RevField::Date | RevField::DrawnDate | RevField::CheckedDate | RevField::ApprovedDate => return false,
            RevField::Description => self.description = v,
            RevField::Drawn => self.drawn = v,
            RevField::Checked => self.checked = v,
            RevField::Approved => self.approved = v,
            RevField::Ecr => self.ecr = v,
        }
        true
    }

    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        *self == Revision::default()
    }
}

// ---------------------------------------------------------------- project info

/// Most characters of a one-line project info field.
pub(crate) const MAX_INFO: usize = 200;
/// Most notes on the cover, and characters of one note.
pub const MAX_NOTES: usize = 40;
pub const MAX_NOTE_CHARS: usize = 400;

/// A one-line project info field.
pub type InfoText = Text<MAX_INFO>;
/// The cover's notes: one per line.
pub type Notes = crate::naming::text::LongText<{ MAX_NOTES * (MAX_NOTE_CHARS + 1) }>;

crate::word_enum! {
    /// A field of [`ProjectInfo`], by the project property it was (`title`, `cover.notes`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum InfoField {
        Title,
        #[strum(serialize = "drawing_number")]
        DrawingNumber,
        #[strum(serialize = "project_number")]
        ProjectNumber,
        Customer,
        Site,
        /// Whose drawing it is: the company that makes it.
        Company,
        /// What that company says in small print, as whose property the drawing is. Blank: nothing is printed.
        Notice,
        Status,
        #[strum(serialize = "cover.notes")]
        Notes,
    }
}

/// What the project is: what the title block and the cover show. Every field is
/// left out of records while unset.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<InfoText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing_number: Option<InfoText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_number: Option<InfoText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer: Option<InfoText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<InfoText>,
    /// The company that makes the drawing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company: Option<InfoText>,
    /// Its small print: whose property the drawing is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice: Option<InfoText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<InfoText>,
    /// The cover's notes, one per line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<Notes>,
}

impl ProjectInfo {
    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        *self == ProjectInfo::default()
    }

    /// The value of field `f`.
    pub fn get(&self, f: InfoField) -> Option<&str> {
        match f {
            InfoField::Title => self.title.as_ref().map(Text::as_str),
            InfoField::DrawingNumber => self.drawing_number.as_ref().map(Text::as_str),
            InfoField::ProjectNumber => self.project_number.as_ref().map(Text::as_str),
            InfoField::Customer => self.customer.as_ref().map(Text::as_str),
            InfoField::Site => self.site.as_ref().map(Text::as_str),
            InfoField::Company => self.company.as_ref().map(Text::as_str),
            InfoField::Notice => self.notice.as_ref().map(Text::as_str),
            InfoField::Status => self.status.as_ref().map(Text::as_str),
            InfoField::Notes => self.notes.as_ref().map(crate::naming::text::LongText::as_str),
        }
    }

    /// `self` with field `f` set to `value` (`None`, or blank, clears it).
    ///
    /// # Errors
    /// Why the text was refused.
    pub fn with(&self, f: InfoField, value: Option<&str>) -> Result<ProjectInfo, crate::naming::text::TextError> {
        let mut out = self.clone();
        let v = value.map(str::trim).filter(|v| !v.is_empty());
        let line = |v: Option<&str>| v.map(InfoText::new).transpose();
        match f {
            InfoField::Title => out.title = line(v)?,
            InfoField::DrawingNumber => out.drawing_number = line(v)?,
            InfoField::ProjectNumber => out.project_number = line(v)?,
            InfoField::Customer => out.customer = line(v)?,
            InfoField::Site => out.site = line(v)?,
            InfoField::Company => out.company = line(v)?,
            InfoField::Notice => out.notice = line(v)?,
            InfoField::Status => out.status = line(v)?,
            InfoField::Notes => out.notes = v.map(Notes::new).transpose()?,
        }
        Ok(out)
    }
}
