//! The kept report models (see [`super`]'s update map). The kept PLC model's rules measure text
//! (an address wider than its cell), so building and updating take the text look,
//! [`Look`]; the project keeps them in its `derived::ReportsView`, which passes the
//! engine's look.
//!
//! Split by job: this file holds the models' state and what an effect notes; `update` re-computes rows,
//! `checks` answers the checks, `rows` reads the BOM, wire and cable rows, `columns` holds each report's column type, `tables`
//! makes the report tables.

use ecad_model::document::effect::Effect;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{CableId, ConnectionPointId, DeviceId, Document, End, LoosePartId, ObjectRef, PageId, Pt, Subject, WireId};

mod checks;
mod columns;
mod orders;
mod roll_up;
mod rows;
mod supply;
mod tables;
mod update;

use crate::reports::*;
pub use columns::{BomColumn, BomField, CableColumn, CoreColumn, WireColumn};
use ecad_model::look::Look;

/// The kept report models (see the module docs).
#[derive(Debug, Clone, Default)]
pub struct ReportModels {
    devices: BTreeMap<DeviceId, DeviceRow>,
    /// Items whose location is the project's, or none: a project location set reaches
    /// them. Devices never are (a device's location is stored).
    from_project: BTreeSet<LoosePartId>,
    from_none: BTreeSet<LoosePartId>,
    /// The function code of each item that has one.
    item_functions: BTreeMap<LoosePartId, String>,
    /// The BOM entries (main parts, part lines, items) and the
    /// rows they make, kept by key.
    entries: BTreeMap<(Owner, u8), Entry>,
    by_location: BTreeMap<(LocKey, PartKey), BTreeSet<EntrySort>>,
    by_part: BTreeMap<PartKey, BTreeSet<EntrySort>>,
    /// The nested layout's rows: main parts and items only (a device with part lines a row of its
    /// own), and the part lines per location, so its sheet count is O(locations) too.
    nested: BTreeMap<(LocKey, PartKey), BTreeSet<EntrySort>>,
    loc_nested_rows: BTreeMap<LocKey, usize>,
    loc_lines: BTreeMap<LocKey, usize>,
    /// Part key → its article numbers with how many entries carry each.
    articles: BTreeMap<PartKey, BTreeMap<String, usize>>,
    /// Part keys with two or more article numbers.
    article_conflicts: BTreeSet<PartKey>,
    /// Lines whose `for` names sub-items the device lacks.
    for_missing: BTreeSet<(DeviceId, u8)>,
    /// Parts a device lists on more than one line (Checks `part-twice`), under the first of those lines.
    part_twice: BTreeMap<(DeviceId, u8), crate::reports::repeats::Repeat>,
    /// Connectors with a part for the whole and a part for a half (Checks `connector-part-twice`).
    whole_and_halves: BTreeSet<DeviceId>,
    /// Devices on the BOM with nothing bought: no main part, or a drawn connector half with none (Checks `no-part`).
    no_part: BTreeSet<DeviceId>,
    /// Enclosures, rails, trunking runs and busbars with nothing bought (Checks `no-part`), with their row's page and words.
    panel_no_part: BTreeMap<Owner, PanelNoPart>,
    /// The cable ends with a gland whose type has no part (Checks `no-part`), with the gland's size.
    gland_no_part: BTreeMap<(CableId, crate::cables::Side), String>,
    /// Uncovered fuses per device or strip, and lines that are fuse inserts (any `for`, or a line
    /// on a fuse terminal device), per component.
    fuse_gaps: BTreeMap<DeviceId, usize>,
    inserts: BTreeMap<DeviceId, usize>,
    /// The report settings the tables use (`bom.column.article`, `bom.lines`).
    pub view: BomView,
    /// What people decided about the Order qty of the BOM's rows.
    orders: ecad_model::objects::bom::BomOrders,
    /// The locations and functions of the project's lists by code: what a row's group is stored as.
    location_ids: BTreeMap<String, ecad_model::LocationId>,
    function_ids: BTreeMap<String, ecad_model::FunctionId>,
    /// The `order-qty-changed` rows, kept: worked out again with the rows while any order is kept.
    order_checks: Vec<Check>,
    /// What one saw cut takes, in thousandths of a millimetre (`bom.saw_cut`).
    saw_cut: u32,
    /// The entries whose cut is longer than their stock length (Checks `cut-too-long`), with their row's page.
    cut_too_long: BTreeMap<(Owner, u8), Option<PageId>>,
    wires: BTreeMap<WireId, WireRow>,
    /// Conductors by their net's potential (lower case; `""`: none), for wiring-table changes.
    by_potential: BTreeMap<String, BTreeSet<WireId>>,
    cables: BTreeMap<CableId, CableRow>,
    /// Rows of the BOM-by-location table per location (a heading each), for its sheet count.
    loc_rows: BTreeMap<LocKey, usize>,
    /// The styles the tables write codes and places in.
    style: ecad_model::ReferenceStyle,
    colour_style: ecad_model::geometry::colour::ColourWords,
    /// Location box checks by page.
    box_checks: BTreeMap<PageId, Vec<Check>>,
    /// Blank counts of the fields the Checks list's `required-blank` rows read, and the project's rules.
    pub(crate) blanks: crate::required_fields::blanks::Blanks,
    /// The fields a level renamed, by the name shown (report headings, [`Table::with_names`]); worked out again
    /// when the field rules change.
    pub(crate) field_names: BTreeMap<ecad_model::objects::fields::FieldId, String>,
    /// How many built-in symbols the project embeds in an older version than the library's (the
    /// `starter-out-of-date` row); counted again when a definition changes.
    pub(crate) stale_starters: usize,
    /// The terminal strips.
    pub strips: crate::terminal_strips::strip_model::Strips,
    /// The PLC racks and cards.
    pub plc: crate::plc::kept::Plc,
    /// The graphic strip pages' kept layout and indexes.
    pub strip_pages: crate::terminal_strips::pages::StripPages,
    /// Whether the last update changed a cable row (what a shown cable schedule page
    /// depends on).
    pub last_cables_changed: bool,
    /// The pages drawn from these models (BOM, terminal plan, cable schedule), kept from the page
    /// ops (no page scan per commit).
    generated: BTreeSet<PageId>,
    /// Which build these models are (unique in the run): a copy keyed on kept revisions also
    /// keys on this, so a rebuild (reload, branch switch) is never mistaken for the old models.
    pub build_id: u64,
    /// How many sorted row lists were made (tests: an unrelated edit makes none).
    pub sorts: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// The location box rows by severity (warnings, info): kept with the rows (the badge).
    box_counts: [usize; 2],
    /// What the project turned off and ignored: [`ReportModels::checks`] leaves those rows out.
    choice: crate::checks::choice::Choice,
    /// The open rows by severity, while anything is off or ignored.
    open_counts: Option<[usize; 3]>,
    /// Bumped only when the check rows may read differently (the Release dialog).
    pub checks_changed: u64,
    /// Cable Checks rows, kept: `too-many-cores` warnings, `core-twice` warnings, and
    /// cables with no core count (one info row when any).
    cable_checks: [usize; 3],
    /// Each connector's BOM rows, one per drawn half.
    connectors: BTreeMap<DeviceId, Vec<BomRow>>,
    /// How many times the half rows were grouped (tests: an unrelated edit groups none).
    pub half_groupings: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// The `continuation-clash` rows, kept. Worked out again only
    /// when a page is added, removed or renumbered, an issue changes the revision list, or a kept
    /// generated page's sheet count moves.
    continuation: Vec<Check>,
    /// How many times `Self::continuation` was worked out (tests: an unrelated edit makes none).
    pub continuation_builds: u64,
    /// Bumped on every change, for views that copy the rows.
    pub revision: u64,
    /// How many rows the last update recomputed (tests and bench: never the whole project).
    pub last_work: usize,
    /// The last update's ops could move a page number or a sheet count that
    /// the document alone decides (a page's style or sheet): the frame's Total is worked out again.
    pub numbers_moved: bool,
}

/// What one commit's effects name for the report models, noted effect by effect
/// ([`ReportModels::note_before`], [`ReportModels::note_after`]) and recomputed by [`ReportModels::update`].
#[derive(Debug, Clone, Default)]
pub(crate) struct Noted {
    /// The rows: noted on the state before and on the state after.
    rows: Scope,
    /// Wires named only on the state after, added after the net mates ([`Scope::note_after`]).
    late: Scope,
    /// The PLC model's touch.
    plc: crate::plc::kept::Touch,
    /// What the strip pages' indexes are read for.
    strips: crate::terminal_strips::pages::Named,
    /// A page number or a sheet count can move ([`ReportModels::moves_page_number`]).
    numbers: bool,
    /// Pages added, removed or moved ([`ReportModels::placed_page`]).
    placed: Vec<PageId>,
    /// The pages whose book position changes (the strips on them): the book before, compared
    /// with the state after.
    positions: ecad_model::document::book::PositionsNoted,
}

/// [`Noted`] without the strip pages' names, for the row update.
struct Rows {
    scope: Scope,
    late: Scope,
    plc: crate::plc::kept::Touch,
    placed: Vec<PageId>,
    positions: ecad_model::document::book::PositionsNoted,
}

impl ReportModels {
    /// Every model, from scratch (open, reload, first show), with text measured in `m`.
    pub fn build_with(doc: &Document, m: &dyn Look) -> ReportModels {
        let mut o = ReportModels {
            style: doc.settings().reference_style(),
            colour_style: doc.settings().wiring.colour_style(),
            view: BomView::of(doc),
            saw_cut: bom::saw_cut(doc),
            ..ReportModels::default()
        };
        let mut cache = BoxCache::default();
        for c in doc.devices().keys() {
            o.set_device(doc, *c, &mut cache);
        }
        // Items (loose parts, on no page).
        for id in doc.loose_parts().keys() {
            o.set_loose(doc, *id);
        }
        // What panel layouts draw: enclosures, rails and trunking runs.
        for id in doc.enclosures().keys() {
            o.set_enclosure(doc, *id);
        }
        for id in doc.panel_items().keys() {
            o.set_panel_item(doc, *id);
        }
        let cx = PageCx::of(doc);
        for w in doc.wires().keys() {
            o.set_wire(doc, *w, &cx);
        }
        for k in doc.cables().keys() {
            o.set_cable(doc, *k);
        }
        for p in doc.page_order() {
            o.set_box_checks(doc, *p);
        }
        o.strips = crate::terminal_strips::strip_model::Strips::build(doc, &o, &cx);
        o.plc = crate::plc::kept::Plc::build_with(doc, m);
        o.strip_pages = crate::terminal_strips::pages::StripPages::build(doc, &o.strips);
        o.generated = doc.page_order().iter().copied().filter(|p| needs_reports(doc, *p)).collect();
        static BUILDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        o.build_id = BUILDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        o.refresh_continuation(doc);
        o.field_names = crate::required_fields::renamed(doc);
        o.stale_starters = crate::symbols::starter_update::stale(doc).len();
        o.blanks = crate::required_fields::blanks::Blanks::build(doc, &o.devices, o.wires.values().map(wire_blanks));
        o.blanks.set_kept(o.cable_checks[2], &o.strips);
        o.blanks.set_plc(&o.plc);
        o.set_orders(doc);
        o.refresh_order_checks(doc);
        o.set_choice(doc, o.checks_changed);
        o
    }

    /// Work out the `continuation-clash` rows.
    fn refresh_continuation(&mut self, doc: &Document) {
        let rows = crate::pages::generated::continuation_checks(doc, Some(&*self));
        self.continuation_builds += 1;
        if rows != self.continuation {
            self.continuation = rows;
            self.checks_changed += 1;
        }
    }

    /// The sheet count of each kept generated page (BOM, terminal plan, cable schedule).
    fn generated_sheets(&self, doc: &Document) -> Vec<(PageId, usize)> {
        self.generated.iter().map(|p| (*p, crate::pages::generated::sheets_of(doc, *p, Some(self)))).collect()
    }

    /// Whether `effect` can move a page number or a contents or revision list sheet count: a page
    /// added, removed or renumbered, a page's kind, or an issue.
    pub fn moves_page_number(effect: &ecad_model::document::effect::Effect<'_>) -> bool {
        use ecad_model::document::effect::Effect;
        let style = crate::defaults::strip_pages::STYLE.key;
        match effect {
            // A page's style or sheet changes its sheet count on the document
            // alone, so the count before cannot be compared.
            Effect::Page { before: Some(before), after: Some(after), index_before: None, index_after: None, .. } => {
                before.number != after.number || before.sheet != after.sheet || before.display.get(style) != after.display.get(style)
            }
            // Added, removed, or both (a move).
            Effect::Page { .. } => true,
            Effect::Prop { object: ObjectRef::Page(_) | ObjectRef::Project | ObjectRef::Standard, key, .. } => key.raw == style,
            Effect::Designation { .. } => false,
            Effect::Project { before, after } => crate::releases::revisions::issue_changed(before, after),
            Effect::Settings { before, after } => before.sheet != after.sheet,
            Effect::Prop { .. }
            | Effect::Layer { .. }
            | Effect::Item { .. }
            | Effect::Device { .. }
            | Effect::DeviceDefinition { .. }
            | Effect::ConnectionPoint { .. }
            | Effect::Rep { .. }
            | Effect::Wire { .. }
            | Effect::Route { .. }
            | Effect::Cable { .. }
            | Effect::Definition { .. }
            | Effect::Version { .. }
            | Effect::Folder { .. }
            | Effect::Style { .. }
            | Effect::Standard { .. }
            | Effect::FieldRule { .. }
            | Effect::CheckChoice
            | Effect::BomOrder
            | Effect::Aid { .. }
            | Effect::LoosePart { .. }
            | Effect::Enclosure { .. }
            | Effect::PanelItem { .. }
            | Effect::Underlay { .. }
            | Effect::Image { .. }
            | Effect::PlacedImage { .. }
            | Effect::DeviceLink { .. } => false,
        }
    }

    /// The page `effect` adds, removes or moves (a page changed in place states no index): whether
    /// it is drawn from these models is read again on the state after.
    pub fn placed_page(effect: &ecad_model::document::effect::Effect<'_>) -> Option<PageId> {
        use ecad_model::document::effect::Effect;
        match effect {
            Effect::Page { id, index_before, index_after, .. } if index_before.is_some() || index_after.is_some() => Some(*id),
            Effect::Page { .. }
            | Effect::Layer { .. }
            | Effect::Item { .. }
            | Effect::Device { .. }
            | Effect::DeviceDefinition { .. }
            | Effect::ConnectionPoint { .. }
            | Effect::Rep { .. }
            | Effect::Wire { .. }
            | Effect::Route { .. }
            | Effect::Cable { .. }
            | Effect::Prop { .. }
            | Effect::Definition { .. }
            | Effect::Settings { .. }
            | Effect::Version { .. }
            | Effect::Folder { .. }
            | Effect::Style { .. }
            | Effect::Standard { .. }
            | Effect::FieldRule { .. }
            | Effect::CheckChoice
            | Effect::BomOrder
            | Effect::Designation { .. }
            | Effect::Project { .. }
            | Effect::Aid { .. }
            | Effect::LoosePart { .. }
            | Effect::Enclosure { .. }
            | Effect::PanelItem { .. }
            | Effect::Underlay { .. }
            | Effect::Image { .. }
            | Effect::PlacedImage { .. }
            | Effect::DeviceLink { .. } => None,
        }
    }

    /// The pages drawn from these models.
    pub fn generated_pages(&self) -> &BTreeSet<PageId> {
        &self.generated
    }

    /// How many BOM rows `group` lists, the wires and cables with them: from the kept keys (no entry's row is made).
    pub fn bom_count(&self, group: Group) -> usize {
        let parts = match group {
            Group::Location if self.view.nested => {
                let halves: BTreeSet<_> = self.half_keys().collect();
                self.set_counts(&self.nested, &self.loc_nested_rows).values().sum::<usize>()
                    + self.loc_lines.values().sum::<usize>()
                    + self.strips.bom_rows.values().sum::<usize>()
                    + halves.len()
            }
            Group::Location => self.rows_by_location().values().sum(),
            Group::Part => {
                let others: BTreeSet<_> =
                    self.other_keys().map(|(_, k)| k).filter(|k| !matches!(k, RowKey::Part(k) if self.by_part.contains_key(k))).collect();
                self.by_part.len() + others.len()
            }
        };
        parts + self.wires_and_cables().len()
    }

    /// The location and key of each connector half's row.
    fn half_keys(&self) -> impl Iterator<Item = (LocKey, RowKey)> + '_ {
        let rows = self.connectors.iter().flat_map(|(c, rows)| rows.iter().enumerate().map(move |(i, r)| (*c, i, r)));
        rows.map(|(c, i, r)| (loc_key(self.listed_at(r.location.as_deref())), RowKey::of(r, c, i)))
    }

    /// The location and key of every row that is no entry's: the strips' and the connector halves'.
    fn other_keys(&self) -> impl Iterator<Item = (LocKey, RowKey)> + '_ {
        let strips = self.strips.strips.values().flat_map(|s| {
            let at = loc_key(self.listed_at(s.location.as_deref()));
            self.strip_bom(s, None).into_iter().enumerate().map(move |(i, r)| (at.clone(), RowKey::of(&r, s.component, i)))
        });
        strips.chain(self.half_keys())
    }

    /// How many rows the flat BOM has at each location, the wires and cables apart.
    pub(super) fn rows_by_location(&self) -> BTreeMap<LocKey, usize> {
        let sets = self.gathered(&self.by_location);
        let mut rows = self.set_counts(&sets, &self.loc_rows);
        let others: BTreeSet<_> = self.other_keys().collect();
        for (at, key) in others {
            let RowKey::Part(k) = key else {
                *rows.entry(at).or_default() += 1;
                continue;
            };
            let key = (at, k);
            if !sets.contains_key(&key) {
                *rows.entry(key.0).or_default() += 1;
            }
        }
        rows
    }

    /// How many wire rows.
    pub fn wire_count(&self) -> usize {
        self.wires.len()
    }

    /// One cable's row.
    pub fn cable_row(&self, k: CableId) -> Option<&CableRow> {
        self.cables.get(&k)
    }

    /// How many cables (no sort).
    pub fn cable_count(&self) -> usize {
        self.cables.len()
    }

    /// The strips sorted by tag (counted in [`ReportModels::sorts`]).
    pub fn sorted_strips(&self) -> Vec<&crate::terminal_strips::strip_model::StripData> {
        self.sorts.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.strips.sorted()
    }

    /// Before phase: note what one effect, about to be committed on `before`, names. Pair with
    /// [`ReportModels::close_before`], [`ReportModels::note_after`] and [`ReportModels::update`].
    pub(crate) fn note_before(&self, before: &Document, effect: &Effect<'_>, n: &mut Noted) {
        n.rows.note(before, effect);
        n.positions.note_before(before, effect);
    }

    /// The end of the Before phase: the noted wires' net mates and the users of renamed entries on
    /// `before`.
    pub(crate) fn close_before(&self, before: &Document, n: &mut Noted) {
        n.rows.close(before);
    }

    /// After phase: note what one effect of the transaction just committed names on `after`,
    /// reading the models as they are before the update.
    pub(crate) fn note_after(&self, after: &Document, effect: &Effect<'_>, n: &mut Noted) {
        n.rows.note(after, effect);
        n.late.note_after(after, effect);
        self.plc.note(after, effect, &mut n.plc);
        n.strips.note(effect);
        n.numbers |= Self::moves_page_number(effect);
        n.placed.extend(Self::placed_page(effect));
    }
}

/// A wire row's blank number, type, size, colours and potential (the required-blank counts). A core the project does
/// not number has no number to miss.
fn wire_blanks(r: &WireRow) -> [bool; 5] {
    [r.takes_number && r.wire_number.is_none(), r.category.is_none(), r.cross_section.is_none(), r.colour.is_none(), r.potential.is_none()]
}

/// What makes a BOM row one row: the part it buys, or, with no part number, its strip or connector and place there.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum RowKey {
    Part(PartKey),
    Own(DeviceId, usize),
}

impl RowKey {
    fn of(r: &BomRow, own: DeviceId, i: usize) -> RowKey {
        r.part_key().map_or(RowKey::Own(own, i), RowKey::Part)
    }
}

/// A panel object with nothing bought: its enclosure, and its Checks row's page (the enclosure's panel page) and
/// words (`rail 2 on +CP1`), worked out again whenever anything of that enclosure changes, as run numbers can move.
#[derive(Debug, Clone)]
pub(super) struct PanelNoPart {
    pub(super) enclosure: ecad_model::EnclosureId,
    pub(super) page: Option<PageId>,
    pub(super) said: crate::checks::Sentence,
}
