//! The kept report models (see [`super`]'s update map). The kept PLC model's rules measure text
//! (an address wider than its cell), so building and updating take the text look,
//! [`Look`]; the project keeps them in its `derived::ReportsView`, which passes the
//! engine's look.
//!
//! Split by job: this file holds the models' state and what an effect notes; `update` re-computes rows,
//! `checks` answers the checks, `rows` reads the BOM, wire and cable rows, `columns` holds each report's column type, `tables`
//! makes the report tables and `report` the reports a page shows.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{CableId, ConnectionPointId, DeviceId, Document, End, LoosePartId, PageId, Pt, Subject, WireId};

mod columns;
mod gather;
pub(crate) mod item_order;
pub(crate) mod join;
mod orders;
pub(crate) mod read;
mod report;
mod roll_up;
mod rows;
mod supply;
mod tables;

use crate::reports::*;
pub use columns::{BomColumn, BomField, CableColumn, CoreColumn, WireColumn};
pub(crate) use columns::{OnScreen, user_cell, wire_cell};
use ecad_model::look::Look;
pub use item_order::NOT_GROUPED;
pub use report::{ANY_COLUMN, Listed, RowsOf, filter_words, in_order, rank_of, wire_rank};
pub(crate) use report::{Across, Drawn, Judge, ListRows, Read, USER_W, Under, own_widths};
pub use rows::Split;
pub(crate) use rows::{group_labelled, runs};

/// The kept report models (see the module docs).
#[derive(Debug, Clone, Default)]
pub struct ReportModels {
    devices: BTreeMap<DeviceId, DeviceRow>,
    /// The function tag of each item that has one.
    item_functions: BTreeMap<LoosePartId, String>,
    /// The user fields of each item and enclosure that has some.
    item_user: BTreeMap<LoosePartId, ecad_model::UserValues>,
    enclosure_user: BTreeMap<EnclosureId, ecad_model::UserValues>,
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
    /// Part key → its supplier part numbers with how many entries carry each.
    articles: BTreeMap<PartKey, BTreeMap<String, usize>>,
    /// Devices on the BOM with nothing bought: no main part, or a drawn connector half with none (Checks `no-part`).
    no_part: BTreeSet<DeviceId>,
    /// Enclosures, rails, trunking runs and busbars with nothing bought (Checks `no-part`), with the words of their row.
    panel_no_part: BTreeMap<Owner, Sentence>,
    /// The cable ends with a gland whose type has no part (Checks `no-part`), with the gland's size.
    gland_no_part: BTreeMap<(CableId, crate::cables::Side), String>,
    /// The report settings the tables use (the parts list's columns, `bom.lines`).
    pub view: BomView,
    /// What people decided about the Order qty of the BOM's rows.
    orders: ecad_model::objects::bom::BomOrders,
    /// The groups a person named in the parts list, and the places they gave parts.
    groups: ecad_model::objects::item_order::BomGroups,
    places: ecad_model::objects::item_order::BomPlaces,
    /// The locations and functions of the project's lists by tag: what a row's group is stored as.
    location_ids: BTreeMap<String, ecad_model::LocationId>,
    function_ids: BTreeMap<String, ecad_model::FunctionId>,
    /// What one saw cut takes, in thousandths of a millimetre (`bom.saw_cut`).
    saw_cut: u32,
    wires: BTreeMap<WireId, WireRow>,
    cables: BTreeMap<CableId, CableRow>,
    /// Rows of the BOM-by-location table per location (a heading each), for its sheet count.
    loc_rows: BTreeMap<LocKey, usize>,
    /// The styles the tables write tags and places in.
    style: ecad_model::ReferenceStyle,
    colour_style: ecad_model::geometry::colour::ColourWords,
    /// The fields a level renamed, by the name shown (report headings, [`Table::with_names`]); worked out again
    /// when the field rules change.
    pub(crate) field_names: BTreeMap<ecad_model::objects::fields::FieldId, String>,
    /// The terminal strips.
    pub strips: crate::terminal_strips::strip_model::Strips,
    /// The PLC nodes and slots.
    pub plc: crate::plc::kept::Plc,
    /// The rows of the I/O test sheet, made when first read.
    pub test_sheet: crate::plc::testsheet::Kept,
    /// The graphic strip pages' kept layout and indexes.
    pub strip_pages: crate::terminal_strips::pages::StripPages,
    /// The Checks rows about the reports themselves ([`ReportModels::page_checks`]).
    page_checks: Vec<Check>,
    /// Which build these models are (unique in the run): a copy keyed on kept revisions also
    /// keys on this, so a rebuild (reload, branch switch) is never mistaken for the old models.
    pub build_id: u64,
    /// How many sorted row lists were made (tests: an unrelated edit makes none).
    pub sorts: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Each connector's BOM rows, one per drawn half.
    connectors: BTreeMap<DeviceId, Vec<BomRow>>,
    /// The reports read since these models were worked out ([`ReportModels::listed`]).
    kept_reports: std::sync::Arc<report::Kept>,
    /// How many times the half rows were grouped (tests: an unrelated edit groups none).
    pub half_groupings: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl ReportModels {
    /// Every model of `doc`, from scratch. None of them measures text: the look is not read.
    pub fn build_with(doc: &Document, _: &dyn Look) -> ReportModels {
        static BUILDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let mut o = ReportModels {
            style: doc.settings().reference_style(),
            colour_style: doc.settings().wiring.colour_style(),
            view: BomView::of(doc),
            saw_cut: bom::saw_cut(doc),
            build_id: BUILDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            field_names: crate::required_fields::renamed(doc),
            ..ReportModels::parts(doc)
        };
        let cx = PageCx::of(doc);
        o.add_wires(doc, &cx);
        o.add_ferrules(doc);
        o.strips = crate::terminal_strips::strip_model::Strips::build(doc, &o, &cx);
        o.plc = crate::plc::kept::Plc::build(doc);
        o.strip_pages = crate::terminal_strips::pages::StripPages::build(doc, &o.strips);
        o.set_orders(doc);
        o.page_checks = crate::pages::generated::continuation_checks(doc, Some(&o));
        o.page_checks.extend(o.order_rows(doc));
        o
    }

    /// Everything the project buys, and its cables: no other list.
    pub(crate) fn parts(doc: &Document) -> ReportModels {
        let mut o = ReportModels::default();
        let mut cache = BoxCache::default();
        for c in doc.devices().keys() {
            o.add_device(doc, *c, &mut cache);
        }
        // Items (loose parts, on no page).
        for id in doc.loose_parts().keys() {
            o.add_loose(doc, *id);
        }
        // What panel layouts draw: enclosures, rails and trunking runs.
        for (e, items) in read::runs_by_enclosure(doc) {
            o.add_panel(doc, e, &items);
        }
        o.add_cables(doc);
        o
    }

    /// The Checks rows about the reports themselves: a table that grew over another page's number, an order typed for
    /// another quantity. Every other row is about an object, and the Checks list reads it there (`crate::checks::bought`).
    pub fn page_checks(&self) -> &[Check] {
        &self.page_checks
    }

    /// The cell of BOM row `r` in column `c`.
    pub(crate) fn bom_cell(&self, c: BomColumn, r: &BomRow) -> Cell {
        c.cell(self, r, &self.row_who(r), false)
    }

    /// The fields the project shows by another name (Settings ▸ Checks), with that name.
    pub fn field_names(&self) -> &std::collections::BTreeMap<ecad_model::objects::fields::FieldId, String> {
        &self.field_names
    }

    /// How many BOM rows `group` lists, the wires and cables with them: from the kept keys (no entry's row is made).
    pub fn bom_count(&self, group: Group) -> usize {
        let parts = match group {
            Group::Location if self.view.nested => {
                let halves: BTreeSet<_> = self.half_keys().collect();
                self.set_counts(&self.nested, &self.loc_nested_rows).values().sum::<usize>()
                    + self.loc_lines.values().sum::<usize>()
                    + self.strip_keys().count()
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

    /// The heading `r` is listed under: its location, among the parts or the Consumables.
    fn heading(&self, r: &BomRow) -> LocKey {
        self.gathered_key(&r.loc_key())
    }

    /// The heading and key of each connector half's row.
    fn half_keys(&self) -> impl Iterator<Item = (LocKey, RowKey)> + '_ {
        let rows = self.connectors.iter().flat_map(|(c, rows)| rows.iter().enumerate().map(move |(i, r)| (*c, i, r)));
        rows.map(|(c, i, r)| (self.heading(r), RowKey::of(r, c, i)))
    }

    /// The heading and key of each row of the strips' own.
    fn strip_keys(&self) -> impl Iterator<Item = (LocKey, RowKey)> + '_ {
        self.strips.strips.values().flat_map(|s| {
            let rows = self.strip_bom(s, s.location.clone()).into_iter().enumerate();
            rows.map(|(i, r)| (self.heading(&r), RowKey::of(&r, s.component, i)))
        })
    }

    /// The heading and key of every row that is no entry's: the strips' and the connector halves'.
    fn other_keys(&self) -> impl Iterator<Item = (LocKey, RowKey)> + '_ {
        self.strip_keys().chain(self.half_keys())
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
