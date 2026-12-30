//! The Devices tab's list (the Project panel): every device
//! grouped by its tag prefix, each with its symbols, page and column, and what a "go to" selects.
//! Read only: edits go through `setprop`, never through here.
//!
//! Built from the tag index ([`ecad_model::Document::tagged`]) and each device's representations
//! (the subject index), only when the project or the filter changed; nothing here runs per frame.
//!
//! Excluded: cables, terminals and wires; editing.

use std::collections::BTreeSet;

use ecad_model::document::book::Book;

use ecad_model::{DeviceId, Document, ItemKind, PageId, Pt, RepresentationId, Subject};

use crate::devices::{self, PROPERTIES};

pub mod kept;

/// One symbol (representation) of a device, as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolEntry {
    pub rep: RepresentationId,
    pub page: PageId,
    /// The page's number as shown ([`crate::references::cables::page_number`]).
    pub page_number: String,
    /// Its frame column and row, when it can be located.
    pub column: Option<u32>,
    pub row: Option<u32>,
    /// Where it is, in the project's reference style (`105-C-4`), or `?`.
    pub place: String,
    /// `NO contact`, `Contactor / relay coil`, or `drawn` for a converted outline.
    pub name: String,
    /// Its project symbol has a newer version.
    pub update: bool,
    /// Its part in the device, as stored on the symbol (head, contact…).
    pub part: ecad_model::PartRole,
    /// The type of the page it is drawn on.
    pub page_type: SymbolPage,
}

/// The type of page a device's symbol is drawn on, from the page's kind and its stored page type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SymbolPage {
    #[default]
    Schematic,
    SingleLine,
    Panel,
    Generated,
}

impl SymbolPage {
    /// The type of page `page`.
    pub fn of(doc: &Document, page: PageId) -> SymbolPage {
        match doc.pages().get(&page).map(|x| &x.kind) {
            Some(ecad_model::PageKind::PanelLayout { .. }) => SymbolPage::Panel,
            Some(ecad_model::PageKind::Generated(_) | ecad_model::PageKind::TerminalStrip { .. } | ecad_model::PageKind::Report { .. }) => {
                SymbolPage::Generated
            }
            _ => match crate::styles::page::type_of(doc, page) {
                ecad_model::StyleRef::Builtin(w) if w == "singleline" => SymbolPage::SingleLine,
                _ => SymbolPage::Schematic,
            },
        }
    }
}

/// One device in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceEntry {
    pub id: DeviceId,
    /// Its tag as stored (bare: see [`DeviceEntry::shown`]); `None` for a component without one
    /// (converted outlines, older coils).
    pub tag: Option<String>,
    /// Its full name where another device names it ([`devices::tags::tag_shown_of`]): a sub-part (`-B01 X01`), which has
    /// no tag of its own, or a PLC slot named by its place (`-N01S03`).
    pub named_in: Option<String>,
    /// Its number in its group, by which it is listed; that of the device that names it, where one does.
    number: u64,
    /// The group it is listed under: `-K`, `-Q`… (its tag's prefix, or that of the device that names it), or [`NO_TAG`].
    pub group: String,
    pub description: String,
    /// The six device properties ([`PROPERTIES`]) as shown, in that order (`None`: not set): a
    /// function or location as its tag (`+CP1`, `?` for one that names no entry), never its key.
    pub properties: Vec<Option<String>>,
    /// Its symbols, in page order, then column.
    pub symbols: Vec<SymbolEntry>,
    /// The name of the symbol it was given, drawn or not.
    pub given_symbol: Option<String>,
    /// The symbols it has still to draw ([`crate::devices::next_symbol`]).
    pub next: crate::devices::next_symbol::Next,
    /// It is only the name of other devices together (a PLC node): it has nothing to draw, buy or mount.
    pub is_collection: bool,
    /// It is a slot of a PLC.
    pub is_slot: bool,
    /// What its tag is (S6 #3): `F` after a fixed one, provisional in `ecad.provisional`.
    pub tag_state: ecad_model::naming::tag::TagState,
}

impl DeviceEntry {
    /// It is a PLC node or slot.
    pub fn is_plc(&self) -> bool {
        self.is_collection || self.is_slot
    }

    /// Whether it is still to be drawn on a page.
    pub fn is_unplaced(&self) -> bool {
        self.symbols.is_empty() && !self.is_collection
    }

    /// Its tag as drawn: a provisional one with its `?`, its full name where another device names it.
    pub fn shown(&self) -> Option<String> {
        if self.named_in.is_some() {
            return self.named_in.clone();
        }
        self.tag.as_deref().map(|t| ecad_model::naming::tag::shown(t, self.tag_state))
    }
}

/// What a change could change in the Devices list (act only on the ops that
/// matter): the devices whose row or symbol rows may differ, and whether page numbers moved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceTouch {
    pub devices: BTreeSet<DeviceId>,
    /// Pages were added, removed, moved or renamed: the `/page.column` texts may differ.
    pub pages: bool,
    /// The project settings changed (tag prefixes, padding): the Devices list shows none of them,
    /// but the symbol search's prefixes and next tags may differ.
    pub settings: bool,
}

impl DeviceTouch {
    /// Nothing in the list can differ.
    pub fn is_empty(&self) -> bool {
        self.devices.is_empty() && !self.pages
    }

    /// Nothing the symbol search shows can differ (its rows and its second step): no device, no
    /// page and no setting was touched.
    pub fn leaves_search(&self) -> bool {
        self.is_empty() && !self.settings
    }
}

/// The list entry of component `c` as it is now (`None`: gone, or a component without a tag that
/// is drawn nowhere and is no sub-part).
pub fn device_entry(doc: &Document, c: DeviceId) -> Option<DeviceEntry> {
    let comp = doc.devices().get(&c)?;
    if comp.tag().is_none() && !listed_untagged(doc, c, comp) {
        return None;
    }
    Some(entry(doc, c, Book::of(doc)))
}

/// Whether device `c`, which has no tag, is listed: it is drawn somewhere, or it is a sub-part, which its device names.
fn listed_untagged(doc: &Document, c: DeviceId, d: &ecad_model::Device) -> bool {
    d.part_of.is_some() || doc.representations_of(Subject::Device(c)).next().is_some()
}

/// The order of the list: tagged devices by prefix, number, tag, each with those it names after it; then those without
/// a tag.
pub(crate) fn sort_key(e: &DeviceEntry) -> (bool, String, u64, String, DeviceId) {
    match e.named_in.as_ref().or(e.tag.as_ref()) {
        Some(t) => (false, e.group.clone(), e.number, t.clone(), e.id),
        None => (true, String::new(), 0, String::new(), e.id),
    }
}

/// Set the place of every listed symbol again (pages were added, removed or moved, or the grid
/// changed): no other part of the list depends on the page order or the grid. Reads each listed
/// symbol's own representation; never scans the document.
pub fn renumber(doc: &Document, entries: &mut [DeviceEntry]) {
    let book = Book::of(doc);
    for e in entries {
        for s in &mut e.symbols {
            if let Some(r) = doc.representations().get(&s.rep) {
                let (_, fresh) = symbol_entry(doc, book, s.rep, r, s.name.clone());
                *s = fresh;
            }
        }
        e.symbols.sort_by_key(|s| (book.position(s.page).unwrap_or(usize::MAX), s.column, s.rep));
    }
}

/// One symbol row: its book position (for sorting) and the row.
fn symbol_entry(doc: &Document, book: &Book, rid: RepresentationId, r: &ecad_model::Representation, name: String) -> (usize, SymbolEntry) {
    let page_number = book.number(doc, r.page);
    let grid = ecad_model::document::sheet::Grid::of(doc, r.page);
    let place = position(doc, r).and_then(|p| ecad_model::connectivity::derive::place_on(&grid, &page_number, p));
    let style = doc.settings().reference_style();
    let n = book.position(r.page).unwrap_or(usize::MAX);
    (
        n,
        SymbolEntry {
            rep: rid,
            page: r.page,
            column: place.as_ref().map(|p| p.column),
            row: place.as_ref().map(|p| p.row),
            place: place.map_or_else(|| ecad_model::connectivity::derive::page_place(style, &page_number), |p| p.text(style)),
            page_number,
            name,
            update: crate::symbols::graphics::update_available(doc, rid).is_some(),
            part: match r.role {
                ecad_model::Role::Part(p) => p,
                _ => ecad_model::PartRole::Other,
            },
            page_type: SymbolPage::of(doc, r.page),
        },
    )
}

/// The group a component without a tag is listed under.
pub const NO_TAG: &str = "No tag";

/// Whether `e` matches the filter `q` (case-insensitive): its tag as Find Symbol matches tags
/// (`k1` finds `-K01`, `-K10`…), or its description, manufacturer or part number containing `q`.
pub fn matches(e: &DeviceEntry, q: &str) -> bool {
    let q = q.trim();
    if q.is_empty() {
        return true;
    }
    if e.tag.as_deref().is_some_and(|t| devices::json::tag_matches(t, q)) {
        return true;
    }
    let low = q.to_lowercase();
    if e.named_in.as_ref().is_some_and(|t| t.to_lowercase().contains(&low)) {
        return true;
    }
    let has = |i: usize| e.properties.get(i).and_then(Option::as_ref).is_some_and(|v| v.to_lowercase().contains(&low));
    e.description.to_lowercase().contains(&low) || has(2) || has(3)
}

/// Every device of `doc` matching `filter`, in the list's order: tagged ones by prefix, then number, each with its
/// sub-parts after it (drawn or not), then the components without a tag that are drawn somewhere.
pub fn device_entries(doc: &Document, filter: &str) -> Vec<DeviceEntry> {
    let book = Book::of(doc);
    let untagged = doc.devices().iter().filter(|(id, d)| d.tag.is_none() && listed_untagged(doc, **id, d)).map(|(id, _)| *id);
    let mut out: Vec<DeviceEntry> =
        doc.tagged().map(|(_, c)| c).chain(untagged).map(|c| entry(doc, c, book)).filter(|e| matches(e, filter)).collect();
    out.sort_by_cached_key(sort_key);
    out
}

/// A tag's group (its prefix, or the whole tag when it has none) and its place in the group: its
/// number; a provisional tag after every numbered one of its prefix.
pub(crate) fn group_and_number(t: &str, state: ecad_model::naming::tag::TagState) -> (String, u64) {
    match ecad_model::naming::tag::parse(t) {
        Some((p, n)) if state.is_provisional() => (p, ecad_model::naming::tag::MAX_TAG_NUMBER.saturating_add(n)),
        Some((p, n)) => (p, n),
        None => (ecad_model::naming::tag::key(t), 0),
    }
}

/// The node whose slot device `d` is.
pub(crate) fn node_of(d: &ecad_model::Device) -> Option<DeviceId> {
    if let ecad_model::DeviceType::PlcSlot(m) = &d.device_type { m.node } else { None }
}

fn entry(doc: &Document, c: DeviceId, book: &Book) -> DeviceEntry {
    let device = doc.devices().get(&c);
    let parent = device.and_then(|d| d.part_of.as_ref()).map(|p| p.device);
    let slot = crate::plc::slot_tag(doc, c);
    // Listed by the tag its name starts with: that of the device of its own it belongs to.
    let names = parent.map(|p| doc.belongs_to(c).last().copied().unwrap_or(p)).or_else(|| device.filter(|_| slot.is_some()).and_then(node_of));
    let listed_by = names.map_or(device, |p| doc.devices().get(&p));
    let place = listed_by.and_then(|d| Some(group_and_number(d.tag()?, d.tag.state().unwrap_or_default())));
    let mut symbols: Vec<(usize, Option<u32>, SymbolEntry)> = doc
        .representations_of(Subject::Device(c))
        .map(|(rid, r)| {
            let name = devices::tags::rep_definition(doc, r).map_or_else(|| "drawn".to_string(), |(d, _)| d.name.to_string());
            let (n, entry) = symbol_entry(doc, book, rid, r, name);
            (n, entry.column, entry)
        })
        .collect();
    symbols.sort_by_key(|(n, col, s)| (*n, *col, s.rep));
    DeviceEntry {
        id: c,
        tag: devices::tags::tag_of(doc, c).map(str::to_string),
        named_in: names.and_then(|_| devices::tags::tag_shown_of(doc, c)),
        number: place.as_ref().map_or(0, |(_, n)| *n),
        group: place.map_or_else(|| NO_TAG.to_string(), |(p, _)| format!("-{p}")),
        description: devices::tags::description(doc, c),
        properties: PROPERTIES
            .iter()
            .map(|(k, _)| device.and_then(|d| d.value(k)).map(|v| crate::locations::designations::display(doc, k, &v)))
            .collect(),
        symbols: symbols.into_iter().map(|(_, _, s)| s).collect(),
        given_symbol: device.and_then(|d| d.definition).and_then(|d| doc.definitions().get(&d)).map(|d| d.name.to_string()),
        next: crate::devices::next_symbol::next(doc, c),
        is_collection: device.is_some_and(|d| d.device_type.is_collection()),
        is_slot: device.is_some_and(|d| matches!(d.device_type, ecad_model::DeviceType::PlcSlot(_))),
        tag_state: device.and_then(|d| d.tag.state()).unwrap_or_default(),
    }
}

/// Where a representation is: a symbol's insertion point, else its first connection point.
pub fn position(doc: &Document, r: &ecad_model::Representation) -> Option<Pt> {
    if let Some(ItemKind::Symbol(s)) = r.items.first().and_then(|i| doc.items().get(i)).map(|i| &i.kind) {
        return Some(s.placement.origin);
    }
    r.connection_points.values().next().copied()
}
