//! The project's trees of functions and locations.
//!
//! # Semantics
//! - The project holds one tree per [`Aspect`] in [`ecad_model::Project`]. Each entry has a stable
//!   id (allocated when the entry is made and recorded in the op), the entry it sits under, the **tag** of its
//!   own level (`+CP1`, `=F1`), unique under its parent, and at most one description per language. An entry changes through
//!   `AddDesignation`, `RemoveDesignation` and `ModifyDesignation`.
//! - Pages, the project and devices store **the id** (`Page.location`/`function`,
//!   `Project.location`/`function`, `Device.location`/`function` with their `fixed` flags; a
//!   device's per-type override `location.<type>` keeps its 32-hex form in the bag). Everything a person sees
//!   shows the **full designation** ([`designation_of`]), the tags from the top level down (`+SITE+ROOM+CP1`), so
//!   renaming or moving an entry is one edit of it.
//! - A typed designation is read level by level from the top ([`Typed`]); a single level that is not at the top
//!   names the one entry anywhere that has it, and is refused when several have ([`Resolved`]).
//! - A typed designation is stored through [`Pending::store`]: a known one gives its key; the missing levels of
//!   another are added in the same transaction. A stored value with no entry (a key whose entry a merge
//!   removed) shows `?`.
//! - The **use index** ([`Uses`]) maps each key to the objects storing it, kept from the ledger's
//!   ops (never a rescan on an ordinary commit) and rebuilt on open and branch switch.
//!
//! Excludes: proposals and contexts (`crate::locations`), the commands
//! (`ecad_engine::commands::designation`, `ecad_engine::commands::location`). This module reads and plans ops only.

use std::collections::{BTreeMap, BTreeSet};

use crate::CmdError;
use crate::checks::{About, Fill, Sentence};
use crate::language::{Language, Prints};
use ecad_model::document::book::{FUNCTION_KEY, LOCATION_KEY, Place};
use ecad_model::document::effect::Effect;
use ecad_model::document::project::MAX_LEVELS;
use ecad_model::objects::loose_part::LoosePart;
use ecad_model::{
    Aid, AidId, Cable, Descriptions, DesignationEntry, Device, Document, FunctionId, IdAllocator, Ledger, ListDescription, ListEntry, ListTag,
    LocationBox, LocationId, LoosePartId, ObjectRef, Op, Page, Project,
};

/// Function (`=`) or location (`+`), the two IEC 81346 aspects a device carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Aspect {
    Function,
    Location,
}

/// An aspect as a command reads it: "function" or "location" (also `f`, `l`, `=`, `+`, any case).
impl<'de> serde::Deserialize<'de> for Aspect {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Aspect::of_word(&text).ok_or_else(|| serde::de::Error::custom(format!("unknown aspect `{text}` (allowed: function, location)")))
    }
}

/// An aspect as a reply writes it: its word ("function" or "location").
impl serde::Serialize for Aspect {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.word())
    }
}

impl schemars::JsonSchema for Aspect {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Aspect".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type": "string", "enum": [FUNCTION_KEY, LOCATION_KEY]})
    }
}

impl Aspect {
    /// Both aspects, function first (IEC 81346 order: function, location, product).
    pub const ALL: [Aspect; 2] = [Aspect::Function, Aspect::Location];

    /// The letter in the list's property keys (`f`, `l`).
    pub fn letter(self) -> char {
        match self {
            Aspect::Function => 'f',
            Aspect::Location => 'l',
        }
    }

    /// The sign a tag starts with (`=`, `+`).
    pub fn sign(self) -> char {
        match self {
            Aspect::Function => '=',
            Aspect::Location => '+',
        }
    }

    /// The property that stores it (`function`, `location`).
    pub fn property(self) -> &'static str {
        match self {
            Aspect::Function => FUNCTION_KEY,
            Aspect::Location => LOCATION_KEY,
        }
    }

    /// The word a person sees (`function`, `location`).
    pub fn word(self) -> &'static str {
        self.property()
    }

    /// The plural (`functions`, `locations`).
    pub fn plural(self) -> &'static str {
        match self {
            Aspect::Function => "functions",
            Aspect::Location => "locations",
        }
    }

    /// The aspect a word names (`function`, `location`, `f`, `l`, `=`, `+`).
    pub fn of_word(w: &str) -> Option<Aspect> {
        match w.trim().to_ascii_lowercase().as_str() {
            "function" | "f" | "=" => Some(Aspect::Function),
            "location" | "l" | "+" => Some(Aspect::Location),
            _ => None,
        }
    }

    /// The aspect a stored property key belongs to: `function`; `location` and `location.<type>`.
    ///
    /// `location.<t>` counts only for an override type (`socket`, `plug`, or a symbol type other
    /// than `head`): other `location.*` keys, such as a box's `location.style`,
    /// are not locations.
    pub fn of_property(key: &str) -> Option<Aspect> {
        if key == FUNCTION_KEY {
            Some(Aspect::Function)
        } else if key == LOCATION_KEY || key.strip_prefix("location.").is_some_and(crate::locations::override_type_ok) {
            Some(Aspect::Location)
        } else {
            None
        }
    }
}

/// One entry of a tree, as a person reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub aspect: Aspect,
    /// The entry's id in its 32-hex form (what a device stores).
    pub key: String,
    /// The key of the entry it sits under (`None`: the top level).
    pub parent: Option<String>,
    /// Its own level's tag (`+CP1`).
    pub tag: String,
    /// Its full designation (`+SITE+ROOM+CP1`).
    pub designation: String,
    /// How many levels stand above it.
    pub depth: usize,
    /// The description shown: in the drawing language, else the first there is.
    pub description: Option<String>,
    /// Its descriptions, by the language each was typed in.
    pub descriptions: Descriptions,
}

/// Raw id `id` in the form a stored value has.
pub(crate) fn hex(id: u128) -> String {
    format!("{id:032x}")
}

/// One level of a [`Tree`].
#[derive(Debug, Clone)]
struct Level {
    parent: Option<u128>,
    tag: String,
    description: Option<String>,
    descriptions: Descriptions,
}

/// The tree of one aspect, by raw id: what the readings below ask.
#[derive(Debug, Clone)]
pub(crate) struct Tree {
    aspect: Aspect,
    levels: BTreeMap<u128, Level>,
}

impl Tree {
    /// The tree of aspect `a` in `project`, described as a drawing in `language` shows it.
    pub(crate) fn of(project: &Project, language: Language, a: Aspect) -> Tree {
        fn level<I>(e: &ListEntry<I>, language: Language, parent: Option<u128>) -> Level {
            let description = e.description(language).map(ToString::to_string);
            Level { parent, tag: e.tag.to_string(), description, descriptions: e.descriptions.clone() }
        }
        let levels = match a {
            Aspect::Function => project.functions.iter().map(|e| (e.id.0, level(e, language, e.parent.map(|p| p.0)))).collect(),
            Aspect::Location => project.locations.iter().map(|e| (e.id.0, level(e, language, e.parent.map(|p| p.0)))).collect(),
        };
        Tree { aspect: a, levels }
    }

    /// The tags from the top level down to entry `id`; empty when the tree has no such entry.
    fn path(&self, id: u128) -> Vec<&str> {
        let mut out: Vec<&str> = self.above(id).iter().filter_map(|x| self.levels.get(x)).map(|l| l.tag.as_str()).collect();
        out.reverse();
        out
    }

    /// Entry `id`, then each entry above it to the top.
    pub(crate) fn above(&self, id: u128) -> Vec<u128> {
        let mut out = Vec::new();
        let mut at = self.levels.contains_key(&id).then_some(id);
        while let Some(x) = at.filter(|_| out.len() < MAX_LEVELS) {
            out.push(x);
            at = self.levels.get(&x).and_then(|l| l.parent).filter(|p| self.levels.contains_key(p));
        }
        out
    }

    /// The full designation of entry `id`; empty when the tree has no such entry.
    pub(crate) fn designation(&self, id: u128) -> String {
        self.path(id).concat()
    }

    /// Whether entry `id` is `top` or stands anywhere under it.
    pub(crate) fn is_under(&self, id: u128, top: u128) -> bool {
        self.above(id).contains(&top)
    }

    /// Entry `top` and every entry under it.
    pub(crate) fn under(&self, top: u128) -> Vec<u128> {
        self.levels.keys().copied().filter(|id| self.is_under(*id, top)).collect()
    }

    /// The entries directly under `parent` (`None`: the top level).
    pub(crate) fn children(&self, parent: Option<u128>) -> impl Iterator<Item = u128> + '_ {
        self.levels.iter().filter(move |(_, l)| l.parent == parent).map(|(id, _)| *id)
    }

    /// The tag of entry `id`'s own level.
    pub(crate) fn tag(&self, id: u128) -> Option<&str> {
        self.levels.get(&id).map(|l| l.tag.as_str())
    }

    /// The entry with `tag` directly under `parent`, without case.
    pub(crate) fn child(&self, parent: Option<u128>, tag: &str) -> Option<u128> {
        self.children(parent).find(|id| self.tag(*id).is_some_and(|c| c.eq_ignore_ascii_case(tag)))
    }

    /// Follow `levels` down from `parent`: the deepest entry that is there, and the levels that are not.
    pub(crate) fn walk<'t>(&self, parent: Option<u128>, levels: &'t [ListTag]) -> (Option<u128>, &'t [ListTag]) {
        let mut at = parent;
        for (i, tag) in levels.iter().enumerate() {
            match self.child(at, tag.as_str()) {
                Some(id) => at = Some(id),
                None => return (at, levels.get(i..).unwrap_or_default()),
            }
        }
        (at, &[])
    }

    /// What `typed` names.
    pub(crate) fn resolve(&self, typed: &Typed) -> Resolved {
        let (known, missing) = self.walk(None, &typed.levels);
        if missing.is_empty()
            && let Some(id) = known
        {
            return Resolved::Found(id);
        }
        // The short form: one level typed, which only a deeper entry has.
        if let [tag] = typed.levels.as_slice() {
            let same: Vec<u128> = self.levels.iter().filter(|(_, l)| l.tag.eq_ignore_ascii_case(tag.as_str())).map(|(id, _)| *id).collect();
            match same.as_slice() {
                [] => {}
                [id] => return Resolved::Found(*id),
                _ => return Resolved::Ambiguous(same),
            }
        }
        Resolved::Partly { known, missing: missing.to_vec() }
    }

    pub(crate) fn entry(&self, id: u128) -> Option<Entry> {
        let l = self.levels.get(&id)?;
        let path = self.path(id);
        Some(Entry {
            aspect: self.aspect,
            key: hex(id),
            parent: l.parent.map(hex),
            tag: l.tag.clone(),
            designation: path.concat(),
            depth: path.len().saturating_sub(1),
            description: l.description.clone(),
            descriptions: l.descriptions.clone(),
        })
    }

    /// Every entry in tree order: each parent, then what is under it, siblings in natural order of tags.
    pub(crate) fn entries(&self) -> Vec<Entry> {
        let mut out: Vec<(Vec<Vec<(String, u64)>>, Entry)> = self
            .levels
            .keys()
            .filter_map(|id| Some((self.path(*id).iter().map(|c| crate::locations::natural_key(c)).collect(), self.entry(*id)?)))
            .collect();
        out.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.key.cmp(&y.1.key)));
        out.into_iter().map(|(_, e)| e).collect()
    }
}

/// A full designation as typed, before it is looked up: its levels from the top, each with its sign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Typed {
    pub(crate) levels: Vec<ListTag>,
}

impl Typed {
    /// Read `text` typed as aspect `a`: trimmed, with the aspect's sign added, a level at each sign, spaces round a
    /// sign dropped.
    ///
    /// # Errors
    /// Empty, a control character, a level with no name or too long, or more levels than a tree has.
    pub(crate) fn read(doc: &Document, a: Aspect, text: &str) -> Result<Typed, CmdError> {
        let t = crate::devices::json::property_value(doc, a.property(), Some(text))?
            .ok_or_else(|| CmdError::refused(format!("A {} needs a tag, such as {}.", a.word(), example(a))))?;
        let mut levels = Vec::new();
        for name in t.trim_start_matches(char::is_whitespace).split(a.sign()).skip(1).map(str::trim) {
            if name.is_empty() {
                return Err(CmdError::refused(format!("\"{t}\" has an empty level.")));
            }
            levels.push(list_tag(&format!("{}{name}", a.sign()))?);
        }
        if levels.len() > MAX_LEVELS {
            return Err(CmdError::refused(format!("{t} has {} levels: a {} has at most {MAX_LEVELS}.", levels.len(), a.word())));
        }
        Ok(Typed { levels })
    }

    /// What it reads as, without the spaces (`+SITE+ROOM+CP1`).
    pub(crate) fn text(&self) -> String {
        self.levels.iter().map(|l| l.as_str()).collect()
    }
}

/// What a typed designation names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Resolved {
    /// Every level is there: the entry's raw id.
    Found(u128),
    /// The first levels are there (`known`: the deepest of them); the rest would be made.
    Partly { known: Option<u128>, missing: Vec<ListTag> },
    /// One level typed, which none at the top and several entries below have.
    Ambiguous(Vec<u128>),
}

/// The refusal of `typed`, which the entries `ids` all answer to.
fn ambiguous(tree: &Tree, typed: &Typed, ids: &[u128]) -> CmdError {
    let mut at: Vec<String> = ids.iter().map(|id| tree.designation(*id)).collect();
    at.sort_by(|x, y| crate::locations::natural_cmp(x, y));
    let last = at.pop().unwrap_or_default();
    CmdError::refused(format!("{} is at {} and {last}. Type the full designation.", typed.text(), at.join(", ")))
}

/// The full designations down to each level of `text` (`+SITE`, `+SITE+ROOM`, `+SITE+ROOM+CP1`): itself last. A text that
/// is no designation is one level.
///
/// # Example
/// ```
/// use ecad_electrical::locations::designations::levels;
/// assert_eq!(levels("+SITE+ROOM"), ["+SITE", "+SITE+ROOM"]);
/// assert_eq!(levels("No location"), ["No location"]);
/// ```
pub fn levels(text: &str) -> Vec<&str> {
    let Some(sign) = text.chars().next().filter(|c| Aspect::ALL.iter().any(|a| a.sign() == *c)) else { return vec![text] };
    let ends = text.char_indices().skip(1).filter(|(_, c)| *c == sign).map(|(at, _)| at).chain(Some(text.len()));
    ends.filter_map(|end| text.get(..end)).collect()
}

/// What orders the designations of a tree as the tree does: each entry, then what is under it, siblings in natural order.
pub fn tree_key(text: &str) -> Vec<Vec<(String, u64)>> {
    let mut from = 0;
    levels(text)
        .into_iter()
        .map(|l| {
            let own = l.get(from..).unwrap_or_default();
            from = l.len();
            crate::locations::natural_key(own)
        })
        .collect()
}

/// The raw id a stored key names, if it is a key.
pub(crate) fn raw(key: &str) -> Option<u128> {
    ecad_model::hex_id(key)
}

/// The full designation of entry `key` in `project`, if it has one.
pub(crate) fn designation_in(project: &Project, a: Aspect, key: &str) -> Option<String> {
    let id = raw(key)?;
    match a {
        Aspect::Function => project.function_designation(FunctionId(id)),
        Aspect::Location => project.location_designation(LocationId(id)),
    }
}

/// The tag of entry `key`'s own level (`+CP1` of `+SITE+ROOM+CP1`), if the project has it.
pub fn level_of(doc: &Document, a: Aspect, key: &str) -> Option<String> {
    let id = raw(key)?;
    match a {
        Aspect::Function => doc.project().function(FunctionId(id)).map(|e| e.tag.to_string()),
        Aspect::Location => doc.project().location(LocationId(id)).map(|e| e.tag.to_string()),
    }
}

/// The aspect of `e`.
fn aspect_of(e: &DesignationEntry) -> Aspect {
    match e {
        DesignationEntry::Location(_) => Aspect::Location,
        DesignationEntry::Function(_) => Aspect::Function,
    }
}

/// The keys of the entries of aspect `a` that read otherwise after `effect`: the entry it adds, takes out or
/// changes, and every entry of `doc` under it, whose full designations hold its tag. None for any other effect.
pub(crate) fn changed_entries(doc: &Document, effect: &Effect<'_>, a: Aspect) -> Vec<String> {
    let Effect::Designation { before, after } = effect else { return Vec::new() };
    let Some(e) = after.or(*before).filter(|e| aspect_of(e) == a) else { return Vec::new() };
    let id = e.raw_id();
    let mut out = vec![hex(id)];
    if !before.zip(*after).is_some_and(|(b, x)| b.reads_as(x)) {
        out.extend(Tree::of(doc.project(), Language::of(doc), a).under(id).into_iter().filter(|x| *x != id).map(hex));
    }
    out
}

/// Whether the shown text `text` could name the entry `effect` changes, or one under it: one of its levels is the
/// entry's tag as it was. For a reader that has no project to look in.
pub(crate) fn could_show(effect: &Effect<'_>, a: Aspect, text: &str) -> bool {
    let Effect::Designation { before: Some(e), .. } = effect else { return false };
    aspect_of(e) == a && text.split(a.sign()).skip(1).any(|l| e.tag().as_str().strip_prefix(a.sign()) == Some(l))
}

/// The project's default of aspect `a`, as a key.
pub fn default_key(project: &Project, a: Aspect) -> Option<String> {
    match a {
        Aspect::Function => project.function.map(FunctionId::hex),
        Aspect::Location => project.location.map(LocationId::hex),
    }
}

/// Page `page`'s value of aspect `a` as a key: its own, else what its kind says, else the project's.
pub fn inherited_key(doc: &Document, page: ecad_model::PageId, a: Aspect) -> Option<String> {
    let page = doc.pages().get(&page);
    if let Some(own) = page.and_then(|p| page_key(p, a)) {
        return Some(own);
    }
    page.and_then(|p| crate::locations::kind_key(doc, p, a)).unwrap_or_else(|| default_key(doc.project(), a))
}

/// Page `page`'s own value of aspect `a`, as a key.
pub fn page_key(page: &Page, a: Aspect) -> Option<String> {
    match a {
        Aspect::Function => page.function.map(FunctionId::hex),
        Aspect::Location => page.location.map(LocationId::hex),
    }
}

/// `page` with its value of aspect `a` set to `key` (`None`, or text that is not a key, clears it).
pub(crate) fn with_page_key(page: &Page, a: Aspect, key: Option<&str>) -> Page {
    let mut p = page.clone();
    let id = key.and_then(raw);
    match a {
        Aspect::Function => p.function = id.map(FunctionId),
        Aspect::Location => p.location = id.map(LocationId),
    }
    p
}

/// Device `d`'s own value of aspect `a`, as a key.
pub fn device_key(d: &Device, a: Aspect) -> Option<String> {
    match a {
        Aspect::Function => d.function.id().map(FunctionId::hex),
        Aspect::Location => d.location.id().map(LocationId::hex),
    }
}

/// Whether device `d`'s value of aspect `a` was set by hand.
pub(crate) fn device_fixed(d: &Device, a: Aspect) -> bool {
    match a {
        Aspect::Function => d.function.is_manual(),
        Aspect::Location => d.location.is_manual(),
    }
}

/// `d` with its value of aspect `a` set to `key` (`None`, or text that is not a key, clears it)
/// and its state: manual when `by_hand`, else proposed; unset with the value.
pub(crate) fn with_device_key(d: &Device, a: Aspect, key: Option<&str>, by_hand: bool) -> Device {
    let mut x = d.clone();
    let id = key.and_then(raw);
    match a {
        Aspect::Function => {
            let f = id.map(FunctionId);
            x.function = if by_hand { Place::manual(f) } else { Place::proposed(f) };
        }
        Aspect::Location => {
            let l = id.map(LocationId);
            x.location = if by_hand { Place::manual(l) } else { Place::proposed(l) };
        }
    }
    x
}

/// Location box `b`'s value of aspect `a`, as a key.
pub fn box_key(b: &LocationBox, a: Aspect) -> Option<String> {
    match a {
        Aspect::Function => b.function.map(FunctionId::hex),
        Aspect::Location => b.location.map(LocationId::hex),
    }
}

/// `b` with its value of aspect `a` set to `key` (`None`, or text that is not a key, clears it).
pub(crate) fn with_box_key(b: &LocationBox, a: Aspect, key: Option<&str>) -> LocationBox {
    let mut x = b.clone();
    let id = key.and_then(raw);
    match a {
        Aspect::Function => x.function = id.map(FunctionId),
        Aspect::Location => x.location = id.map(LocationId),
    }
    x
}

/// Item `i`'s value of aspect `a`, as a key.
pub(crate) fn item_key(i: &LoosePart, a: Aspect) -> Option<String> {
    match a {
        Aspect::Function => i.function.map(FunctionId::hex),
        Aspect::Location => i.location.map(LocationId::hex),
    }
}

/// `i` with its value of aspect `a` set to `key` (`None`, or text that is not a key, clears it).
pub(crate) fn with_item_key(i: &LoosePart, a: Aspect, key: Option<&str>) -> LoosePart {
    let mut x = i.clone();
    let id = key.and_then(raw);
    match a {
        Aspect::Function => x.function = id.map(FunctionId),
        Aspect::Location => x.location = id.map(LocationId),
    }
    x
}

/// Every key device `d` stores, with the property it is under: its own location and function,
/// and its location overrides (`location.<part>`, [`Device::part_locations`]).
pub(crate) fn device_keys(d: &Device) -> Vec<(String, String)> {
    let own = Aspect::ALL.into_iter().filter_map(|a| device_key(d, a).map(|k| (a.property().to_string(), k)));
    let overrides = d.part_locations.iter().map(|(p, id)| (format!("{LOCATION_KEY}.{}", p.word()), id.hex()));
    own.chain(overrides).collect()
}

/// `project` with its default of aspect `a` set to `key` (`None` clears it).
pub(crate) fn with_default_key(project: &Project, a: Aspect, key: Option<&str>) -> Project {
    let mut p = project.clone();
    let id = key.and_then(raw);
    match a {
        Aspect::Function => p.function = id.map(FunctionId),
        Aspect::Location => p.location = id.map(LocationId),
    }
    p
}

/// A tag as typed, checked against the list's text bounds.
///
/// # Errors
/// Longer than [`ecad_model::document::project::MAX_TAG`] or with a hidden character.
pub(crate) fn list_tag(tag: &str) -> Result<ListTag, CmdError> {
    ListTag::new(tag).map_err(|e| CmdError::refused(format!("\"{tag}\" is not a tag: {e}.")))
}

/// A description as typed, checked against the list's text bounds.
///
/// # Errors
/// Too long, several lines or a hidden character.
pub(crate) fn list_description(text: &str) -> Result<ListDescription, CmdError> {
    ListDescription::new(text).map_err(|e| CmdError::refused(format!("That description is refused: {e}.")))
}

/// Entry `id` of aspect `a` as the ops hold it, if `project` has it.
pub(crate) fn stored(project: &Project, a: Aspect, id: u128) -> Option<DesignationEntry> {
    match a {
        Aspect::Function => project.function(FunctionId(id)).cloned().map(DesignationEntry::Function),
        Aspect::Location => project.location(LocationId(id)).cloned().map(DesignationEntry::Location),
    }
}

/// A new entry of aspect `a` under the entry `parent`.
pub(crate) fn new_entry(a: Aspect, id: u128, parent: Option<u128>, tag: ListTag, descriptions: Descriptions) -> DesignationEntry {
    match a {
        Aspect::Function => DesignationEntry::Function(ListEntry {
            id: FunctionId(id),
            parent: parent.map(FunctionId),
            tag,
            descriptions,
            user: ecad_model::UserValues::new(),
        }),
        Aspect::Location => DesignationEntry::Location(ListEntry {
            id: LocationId(id),
            parent: parent.map(LocationId),
            tag,
            descriptions,
            user: ecad_model::UserValues::new(),
        }),
    }
}

/// `e`'s descriptions with the one in `language` set to `text` (`None` takes it out); the others stay.
pub(crate) fn described(e: &DesignationEntry, language: Language, text: Option<ListDescription>) -> Descriptions {
    let mut out = e.descriptions().clone();
    match text {
        Some(t) => out.insert(language, t),
        None => out.remove(&language),
    };
    out
}

/// Every entry of aspect `a` in tree order: each parent, then what is under it, siblings in natural order of tags
/// (`+CP2` before `+CP10`).
pub fn entries(doc: &Document, a: Aspect) -> Vec<Entry> {
    Tree::of(doc.project(), Language::of(doc), a).entries()
}

/// The full designation of entry `key` (`+SITE+ROOM+CP1`), or `None` when the project has no such entry.
pub fn designation_of(doc: &Document, a: Aspect, key: &str) -> Option<String> {
    designation_in(doc.project(), a, key)
}

/// The entries from the top of the tree down to entry `key`, each with its key and full designation; empty when the
/// project has no such entry.
pub fn path_of(doc: &Document, a: Aspect, key: &str) -> Vec<(String, String)> {
    let mut path = Vec::new();
    let mut at = Some(key.to_string());
    while let Some(k) = at.filter(|_| path.len() < MAX_LEVELS) {
        let Some(tag) = designation_of(doc, a, &k) else { break };
        at = parent_of(doc, a, &k);
        path.push((k, tag));
    }
    path.reverse();
    path
}

/// The key of the entry that entry `key` sits under.
fn parent_of(doc: &Document, a: Aspect, key: &str) -> Option<String> {
    let id = raw(key)?;
    match a {
        Aspect::Function => doc.project().function(FunctionId(id))?.parent.map(|p| p.hex()),
        Aspect::Location => doc.project().location(LocationId(id))?.parent.map(|p| p.hex()),
    }
}

/// The entries `tags` (full designations) of aspect `a` as what a finding is about: known by id, so a changed tag
/// is the same entry.
pub(crate) fn about<'c>(doc: &Document, a: Aspect, tags: impl IntoIterator<Item = &'c String>) -> Vec<About> {
    let id = |c: &String| find(doc, a, c).and_then(|e| raw(&e.key));
    tags.into_iter().filter_map(id).map(|id| about_id(a, id)).collect()
}

/// Entry `key` of aspect `a` as what a finding is about.
pub(crate) fn about_key(a: Aspect, key: &str) -> Option<About> {
    raw(key).map(|id| about_id(a, id))
}

fn about_id(a: Aspect, id: u128) -> About {
    match a {
        Aspect::Location => About::Location(LocationId(id)),
        Aspect::Function => About::Function(FunctionId(id)),
    }
}

/// The entry `key_or_tag` names: a designation or a key, if there is one.
///
/// A designation may be typed without its first sign (`CP1`), as `setlocation` and `designationadd` take it: text
/// that is not a key is read as one. A single level may name a deeper entry ([`Resolved`]).
pub fn find(doc: &Document, a: Aspect, key_or_tag: &str) -> Option<Entry> {
    lookup(doc, a, key_or_tag).ok().flatten()
}

/// [`find`], saying why a designation names no single entry.
///
/// # Errors
/// Text that is no designation, or a single level that several entries have.
pub(crate) fn lookup(doc: &Document, a: Aspect, key_or_tag: &str) -> Result<Option<Entry>, CmdError> {
    let t = key_or_tag.trim();
    let tree = Tree::of(doc.project(), Language::of(doc), a);
    if let Some(e) = raw(t).filter(|_| !t.starts_with(a.sign())).and_then(|id| tree.entry(id)) {
        return Ok(Some(e));
    }
    let typed = Typed::read(doc, a, t)?;
    match tree.resolve(&typed) {
        Resolved::Found(id) => Ok(tree.entry(id)),
        Resolved::Partly { .. } => Ok(None),
        Resolved::Ambiguous(ids) => Err(ambiguous(&tree, &typed, &ids)),
    }
}

/// A designation as typed, made canonical: trimmed, with the aspect's sign added and no spaces round a sign.
///
/// # Errors
/// Empty, an empty level, a level too long, too many levels or a control character.
pub fn normalise(doc: &Document, a: Aspect, text: &str) -> Result<String, CmdError> {
    Typed::read(doc, a, text).map(|t| t.text())
}

/// An example tag (`+CP1`, `=F1`).
pub fn example(a: Aspect) -> &'static str {
    match a {
        Aspect::Function => "=F1",
        Aspect::Location => "+CP1",
    }
}

/// The tag a stored value shows: its entry's tag, or `None` when it names no entry.
pub fn shown(doc: &Document, a: Aspect, stored: Option<&str>) -> Option<String> {
    stored.and_then(|k| designation_of(doc, a, k))
}

/// The text a stored value shows: its tag, `?` for a key with no entry, empty when unset.
pub fn shown_text(doc: &Document, a: Aspect, stored: Option<&str>) -> String {
    match stored {
        None => String::new(),
        Some(k) => designation_of(doc, a, k).unwrap_or_else(|| "?".into()),
    }
}

/// The text of property `prop` stored as `value` on any object, for generic property rows: the
/// tag for an aspect property, else the value itself.
pub fn display(doc: &Document, prop: &str, value: &str) -> String {
    match Aspect::of_property(prop) {
        Some(a) => designation_of(doc, a, value).unwrap_or_else(|| "?".into()),
        None => value.to_string(),
    }
}

/// Designations stored within one transaction, so two writes of one new designation share its new entries.
#[derive(Debug, Default)]
pub struct Pending {
    /// The project as the entries added so far leave it.
    working: Option<Project>,
    /// What was typed and added, for the echo: its full designation and how many levels it made.
    added: Vec<(Aspect, String, usize)>,
}

impl Pending {
    /// The key to store for `text` typed as aspect `a`: a known designation's key, else that of the new entry at
    /// its last level (each missing level's op appended to `ops`).
    ///
    /// # Errors
    /// As [`normalise`], or a single level that several entries have.
    pub fn store(&mut self, doc: &Document, ids: &mut IdAllocator, a: Aspect, text: &str, ops: &mut Vec<Op>) -> Result<String, CmdError> {
        let typed = Typed::read(doc, a, text)?;
        let tree = Tree::of(self.project(doc), Language::of(doc), a);
        let (known, missing) = match tree.resolve(&typed) {
            Resolved::Found(id) => return Ok(hex(id)),
            Resolved::Ambiguous(ids) => return Err(ambiguous(&tree, &typed, &ids)),
            Resolved::Partly { known, missing } => (known, missing),
        };
        let made = missing.len();
        let new = add_levels(ids, a, known, missing, Descriptions::new());
        let mut project = self.project(doc).clone();
        for e in &new {
            project.change_entry(None, Some(e), true)?;
        }
        let key = new.last().map(|e| hex(e.raw_id())).unwrap_or_default();
        self.working = Some(project);
        self.added.push((a, typed.text(), made));
        ops.extend(new.into_iter().map(Op::AddDesignation));
        Ok(key)
    }

    /// Note a `ModifyProject` the caller recorded in the same transaction, so a later one starts from it.
    pub fn set_project(&mut self, project: Project) {
        self.working = Some(project);
    }

    /// The project as the entries added so far leave it (`doc`'s when none were added): what a
    /// later `ModifyProject` in the same transaction starts from.
    pub fn project<'a>(&'a self, doc: &'a Document) -> &'a Project {
        self.working.as_ref().unwrap_or(doc.project())
    }

    /// The full designation of entry `key`, also when this transaction adds it.
    pub fn designation_of(&self, doc: &Document, a: Aspect, key: &str) -> Option<String> {
        designation_in(self.project(doc), a, key)
    }

    /// The echo for the entries added: `New location +CP4 added to the project's list.`
    pub fn words(&self) -> Option<String> {
        match self.added.as_slice() {
            [] => None,
            [(a, c, 1)] => Some(format!("New {} {c} added to the project's list.", a.word())),
            [(a, c, n)] => Some(format!("New {} {c} added to the project's list ({n} new levels).", a.word())),
            many => Some(format!(
                "{} new entries added to the project's list: {}.",
                many.iter().map(|(_, _, n)| n).sum::<usize>(),
                many.iter().map(|(_, c, _)| c.as_str()).collect::<Vec<_>>().join(", ")
            )),
        }
    }
}

/// New entries of aspect `a` for `levels`, each under the one before, the first under `parent`; the last has
/// `descriptions`.
pub(crate) fn add_levels(
    ids: &mut IdAllocator, a: Aspect, parent: Option<u128>, levels: Vec<ListTag>, descriptions: Descriptions,
) -> Vec<DesignationEntry> {
    let last = levels.len();
    let (mut at, mut descriptions) = (parent, descriptions);
    let mut out = Vec::with_capacity(last);
    for (i, tag) in levels.into_iter().enumerate() {
        let id: u128 = ids.fresh();
        out.push(new_entry(a, id, at, tag, if i + 1 == last { std::mem::take(&mut descriptions) } else { Descriptions::new() }));
        at = Some(id);
    }
    out
}

// ---------------------------------------------------------------- the use index

/// Who stores one entry key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Users {
    /// (object, property) pairs: `location`, `function` or `location.<type>`.
    pub references: BTreeSet<(ObjectRef, String)>,
    /// The location boxes carrying it.
    pub boxes: BTreeSet<AidId>,
    /// The items of the BOM it is given to.
    pub items: BTreeSet<LoosePartId>,
}

/// What carries an entry in a field of its own.
#[derive(Debug, Clone, Copy)]
enum Carrier {
    Box(AidId),
    Item(LoosePartId),
}

impl Users {
    fn is_empty(&self) -> bool {
        self.references.is_empty() && self.boxes.is_empty() && self.items.is_empty()
    }

    /// Add `c`; whether it was not there.
    fn add(&mut self, c: Carrier) -> bool {
        match c {
            Carrier::Box(id) => self.boxes.insert(id),
            Carrier::Item(id) => self.items.insert(id),
        }
    }

    /// Take `c`; whether it was there.
    fn take(&mut self, c: Carrier) -> bool {
        match c {
            Carrier::Box(id) => self.boxes.remove(&id),
            Carrier::Item(id) => self.items.remove(&id),
        }
    }
}

/// How many of each kind of object use an entry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub devices: usize,
    pub boxes: usize,
    pub pages: usize,
    /// Devices storing it in an override (`location.<type>`).
    pub overrides: usize,
    /// Items of the BOM (parts bought with no device).
    pub items: usize,
    /// Cables planned to end there.
    pub cables: usize,
    /// The project default.
    pub project: bool,
}

impl Counts {
    /// Whether nothing uses the entry.
    pub fn unused(&self) -> bool {
        self.devices == 0 && self.boxes == 0 && self.pages == 0 && self.overrides == 0 && self.items == 0 && self.cables == 0 && !self.project
    }

    /// `12 devices and 1 box`, for refusals and notes.
    pub fn words(&self) -> String {
        self.sentence().english()
    }

    /// `12 devices and 1 box` as a sentence: what uses the entry, each kind with its count.
    pub fn sentence(&self) -> Sentence {
        let mut parts = Vec::new();
        match self.devices {
            0 => {}
            1 => parts.push(Sentence::new("1 device")),
            n => parts.push(Sentence::new("{n} devices").with("n", n)),
        }
        match self.overrides {
            0 => {}
            1 => parts.push(Sentence::new("1 device part")),
            n => parts.push(Sentence::new("{n} device parts").with("n", n)),
        }
        match self.boxes {
            0 => {}
            1 => parts.push(Sentence::new("1 box")),
            n => parts.push(Sentence::new("{n} boxes").with("n", n)),
        }
        match self.items {
            0 => {}
            1 => parts.push(Sentence::new("1 item")),
            n => parts.push(Sentence::new("{n} items").with("n", n)),
        }
        match self.cables {
            0 => {}
            1 => parts.push(Sentence::new("1 cable")),
            n => parts.push(Sentence::new("{n} cables").with("n", n)),
        }
        match self.pages {
            0 => {}
            1 => parts.push(Sentence::new("1 page")),
            n => parts.push(Sentence::new("{n} pages").with("n", n)),
        }
        if self.project {
            parts.push(Sentence::new("the project"));
        }
        match parts.pop() {
            None => Sentence::new("nothing"),
            Some(last) if parts.is_empty() => last,
            Some(last) => Sentence::new("{rest} and {last}").with("rest", Fill::Saids(parts)).with("last", last),
        }
    }
}

/// The use index: entry key → the objects storing it. Kept from the ledger's
/// ops; rebuilt from the document when it has not been built or the ledger was replaced.
///
/// # Semantics
/// Between [`Uses::mark`] and [`Uses::release`] every change is journalled, so [`Uses::rollback`] puts the
/// index back exactly as it was at the mark, in time proportional to the changes (a rebuild keeps the
/// index it replaced once). A command that is refused gives back what it changed this way.
#[derive(Debug, Clone, Default)]
pub struct Uses {
    /// The log length read so far; `None` until built.
    seen: Option<usize>,
    by_key: BTreeMap<(Aspect, String), Users>,
    /// The changes since [`Uses::mark`], in order; `None` when no mark is set.
    journal: Option<Journal>,
}

/// The changes made to a [`Uses`] since its mark: `seen` as it was, and each change in order.
#[derive(Debug, Clone)]
struct Journal {
    seen: Option<usize>,
    changes: Vec<Change>,
}

/// One change to a [`Uses`] index: a reference, box or item added to or taken from a key, or the whole map
/// replaced (a rebuild).
#[derive(Debug, Clone)]
enum Change {
    Reference { slot: (Aspect, String), reference: (ObjectRef, String), added: bool },
    Carrier { slot: (Aspect, String), carrier: Carrier, added: bool },
    Rebuilt(BTreeMap<(Aspect, String), Users>),
}

impl Uses {
    /// Start journalling: [`Uses::rollback`] puts the index back as it is now. A mark already set is
    /// replaced.
    pub fn mark(&mut self) {
        self.journal = Some(Journal { seen: self.seen, changes: Vec::new() });
    }

    /// Keep the changes since the mark and stop journalling.
    pub fn release(&mut self) {
        self.journal = None;
    }

    /// Undo every change since the mark, last first, and stop journalling. Without a mark, nothing.
    pub fn rollback(&mut self) {
        let Some(j) = self.journal.take() else { return };
        for c in j.changes.into_iter().rev() {
            match c {
                Change::Reference { slot, reference, added } => {
                    if added {
                        self.take_reference(&slot, &reference);
                    } else {
                        self.by_key.entry(slot).or_default().references.insert(reference);
                    }
                }
                Change::Carrier { slot, carrier, added } => {
                    if added {
                        self.take_carrier(&slot, carrier);
                    } else {
                        self.by_key.entry(slot).or_default().add(carrier);
                    }
                }
                Change::Rebuilt(by_key) => self.by_key = by_key,
            }
        }
        self.seen = j.seen;
    }

    /// Journal `c` when a mark is set.
    fn log(&mut self, c: impl FnOnce() -> Change) {
        if let Some(j) = &mut self.journal {
            j.changes.push(c());
        }
    }

    /// Take `reference` from `slot`, and the slot once nothing uses it; whether it was there.
    fn take_reference(&mut self, slot: &(Aspect, String), reference: &(ObjectRef, String)) -> bool {
        let Some(u) = self.by_key.get_mut(slot) else { return false };
        let taken = u.references.remove(reference);
        if u.is_empty() {
            self.by_key.remove(slot);
        }
        taken
    }

    /// Take `carrier` from `slot`, and the slot once nothing uses it; whether it was there.
    fn take_carrier(&mut self, slot: &(Aspect, String), carrier: Carrier) -> bool {
        let Some(u) = self.by_key.get_mut(slot) else { return false };
        let taken = u.take(carrier);
        if u.is_empty() {
            self.by_key.remove(slot);
        }
        taken
    }

    /// The index of `doc`, built in one pass over devices, pages, drawing aids, items, cables and the project.
    pub fn of(doc: &Document) -> Uses {
        let mut u = Uses::default();
        for (c, x) in doc.devices() {
            u.device(*c, x, true);
        }
        for (p, x) in doc.pages() {
            u.page(*p, x, true);
        }
        for (a, x) in doc.aids() {
            u.aid(*a, x, true);
        }
        for (i, x) in doc.loose_parts() {
            u.item(*i, x, true);
        }
        for (k, x) in doc.cables() {
            u.cable(*k, x, true);
        }
        u.project(doc.project(), true);
        u
    }

    /// Forget the index (a branch switch or reload): the next [`Uses::catch_up`] rebuilds it. A mark is
    /// kept, so a rollback brings the index back.
    pub fn reset(&mut self) {
        let by_key = std::mem::take(&mut self.by_key);
        self.log(|| Change::Rebuilt(by_key));
        self.seen = None;
    }

    /// Bring the index up to `ledger`'s head: the ops of the transactions not read yet, or a
    /// rebuild when it was never built or the log is shorter than what was read.
    pub fn catch_up(&mut self, ledger: &Ledger) {
        let log = ledger.log();
        match self.seen {
            Some(n) if n <= log.len() => {
                for tx in log.get(n..).unwrap_or_default() {
                    self.apply(&tx.ops);
                }
            }
            _ => {
                let rebuilt = Uses::of(ledger.document()).by_key;
                let before = std::mem::replace(&mut self.by_key, rebuilt);
                self.log(|| Change::Rebuilt(before));
            }
        }
        self.seen = Some(log.len());
    }

    /// Update from `ops` (as committed).
    pub fn apply(&mut self, ops: &[Op]) {
        for op in ops {
            match op {
                Op::SetProperty { object, key, before, after } => {
                    let Some(a) = Aspect::of_property(key) else { continue };
                    if let Some(b) = before {
                        self.note(a, b, *object, key, false);
                    }
                    if let Some(v) = after {
                        self.note(a, v, *object, key, true);
                    }
                }
                Op::CreateDevice { id, device } => self.device(*id, device, true),
                Op::DeleteDevice { id, device } => self.device(*id, device, false),
                Op::ModifyDevice { id, before, after } => {
                    self.device(*id, before, false);
                    self.device(*id, after, true);
                }
                Op::CreateAid { id, aid } => self.aid(*id, aid, true),
                Op::DeleteAid { id, aid } => self.aid(*id, aid, false),
                Op::ModifyAid { id, before, after } => {
                    self.aid(*id, before, false);
                    self.aid(*id, after, true);
                }
                Op::CreateLoosePart { id, part } => self.item(*id, part, true),
                Op::DeleteLoosePart { id, part } => self.item(*id, part, false),
                Op::ModifyLoosePart { id, before, after } => {
                    self.item(*id, before, false);
                    self.item(*id, after, true);
                }
                Op::CreateCable { id, cable } => self.cable(*id, cable, true),
                Op::DeleteCable { id, cable } => self.cable(*id, cable, false),
                Op::ModifyCable { id, before, after } => {
                    self.cable(*id, before, false);
                    self.cable(*id, after, true);
                }
                Op::AddPage { id, page, .. } => self.page(*id, page, true),
                Op::RemovePage { id, page, .. } => self.page(*id, page, false),
                Op::ModifyPage { id, before, after } => {
                    self.page(*id, before, false);
                    self.page(*id, after, true);
                }
                Op::ModifyProject { before, after } => {
                    self.project(before, false);
                    self.project(after, true);
                }
                _ => {}
            }
        }
    }

    /// Note (or forget) a page's own location and function.
    fn page(&mut self, id: ecad_model::PageId, page: &Page, add: bool) {
        for a in Aspect::ALL {
            if let Some(k) = page_key(page, a) {
                self.note(a, &k, ObjectRef::Page(id), a.property(), add);
            }
        }
    }

    /// Note (or forget) the project's defaults.
    fn project(&mut self, project: &Project, add: bool) {
        for a in Aspect::ALL {
            if let Some(k) = default_key(project, a) {
                self.note(a, &k, ObjectRef::Project, a.property(), add);
            }
        }
    }

    /// Note (or forget) the entries a cable is planned to end at.
    fn cable(&mut self, id: ecad_model::CableId, cable: &Cable, add: bool) {
        for (a, field) in crate::cables::planned_fields() {
            if let Some(k) = cable.value(field) {
                self.note(a, k.trim(), ObjectRef::Cable(id), field, add);
            }
        }
    }

    /// Note (or forget) every key a device stores ([`device_keys`]).
    fn device(&mut self, id: ecad_model::DeviceId, d: &Device, add: bool) {
        for (prop, k) in device_keys(d) {
            if let Some(a) = Aspect::of_property(&prop) {
                self.note(a, &k, ObjectRef::Device(id), &prop, add);
            }
        }
    }

    /// Note (or forget) the keys a location box carries.
    fn aid(&mut self, id: AidId, aid: &Aid, add: bool) {
        let Some(b) = aid.as_box() else { return };
        for a in Aspect::ALL {
            if let Some(k) = box_key(b, a) {
                self.carried((a, k), Carrier::Box(id), add);
            }
        }
    }

    /// Note (or forget) the keys an item of the BOM is given.
    fn item(&mut self, id: LoosePartId, item: &LoosePart, add: bool) {
        for a in Aspect::ALL {
            if let Some(k) = item_key(item, a) {
                self.carried((a, k), Carrier::Item(id), add);
            }
        }
    }

    fn carried(&mut self, slot: (Aspect, String), carrier: Carrier, add: bool) {
        let changed = if add { self.by_key.entry(slot.clone()).or_default().add(carrier) } else { self.take_carrier(&slot, carrier) };
        if changed {
            self.log(|| Change::Carrier { slot, carrier, added: add });
        }
    }

    fn note(&mut self, a: Aspect, key: &str, o: ObjectRef, prop: &str, add: bool) {
        let slot = (a, key.to_string());
        let reference = (o, prop.to_string());
        let changed = if add {
            self.by_key.entry(slot.clone()).or_default().references.insert(reference.clone())
        } else {
            self.take_reference(&slot, &reference)
        };
        if changed {
            self.log(|| Change::Reference { slot, reference, added: add });
        }
    }

    /// The objects storing entry `key` of aspect `a`.
    pub fn users(&self, a: Aspect, key: &str) -> Option<&Users> {
        self.by_key.get(&(a, key.to_string()))
    }

    /// Every stored key of aspect `a` (with or without an entry).
    pub fn keys(&self, a: Aspect) -> impl Iterator<Item = &str> {
        self.by_key.keys().filter(move |(x, _)| *x == a).map(|(_, k)| k.as_str())
    }

    /// How many devices, boxes, pages, overrides, items and cables use entry `key`.
    pub fn counts(&self, a: Aspect, key: &str) -> Counts {
        let mut c = Counts::default();
        let Some(u) = self.users(a, key) else { return c };
        let mut devices = BTreeSet::new();
        let mut overrides = BTreeSet::new();
        let mut cables = BTreeSet::new();
        for (o, prop) in &u.references {
            match o {
                ObjectRef::Device(x) if prop == a.property() => {
                    devices.insert(*x);
                }
                ObjectRef::Device(x) => {
                    overrides.insert(*x);
                }
                ObjectRef::Cable(x) => {
                    cables.insert(*x);
                }
                ObjectRef::Page(_) => c.pages += 1,
                ObjectRef::Project => c.project = true,
                _ => {}
            }
        }
        c.boxes = u.boxes.len();
        c.items = u.items.len();
        c.cables = cables.len();
        c.devices = devices.len();
        c.overrides = overrides.iter().filter(|x| !devices.contains(x)).count();
        c
    }
}

/// The part a location override property names (`location.socket`, `location.contact`): `None` for any other
/// property, the device's own `location` included.
pub(crate) fn part_of_prop(prop: &str) -> Option<ecad_model::PartPlace> {
    prop.strip_prefix(LOCATION_KEY).and_then(|r| r.strip_prefix('.')).and_then(ecad_model::PartPlace::parse)
}
