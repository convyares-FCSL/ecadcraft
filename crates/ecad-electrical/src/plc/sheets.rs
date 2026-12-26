//! The PLC sheets of the book: the I/O list as one ruled table per slot under its node's line,
//! slots packed on sheets, and the node overview `plcnodes` with the tiles of
//! [`crate::plc::overview`] in ink.
//!
//! # Semantics
//! - [`pack`]: groups follow each other on a sheet with a gap; a group goes to the next sheet only
//!   when it does not fit in what is left; a group taller than a whole sheet splits, its heading
//!   repeated with `(continued)`. The sheet count comes from kept counts only (no rows made).
//! - An I/O row is as many lines high as its longest cell needs ([`iolist::printed`], [`iolist::row_height`]): nothing is cut. A node's
//!   line is over its first slot, and again at the top of each sheet it goes on to.
//! - Drawing the sheets is ecad-engine's (`draw::plc::sheets`).
//!
//! Excludes: the CSV ([`crate::plc::iolist::csv_table`]); Checks (not printed).

use ecad_model::{Document, PageId};

use crate::language::{Language, Prints};
use crate::plc::overview::{self, Tile, TileKind};
use crate::plc::{SlotData, iolist, kept::Plc};

/// A sheet's drawing area in paper millimetres, and the A3 column scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub l: f64,
    pub b: f64,
    pub r: f64,
    pub t: f64,
    pub scale: f64,
}

/// One group's part on one sheet: rows `start..end` of group `group`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seg {
    pub group: usize,
    pub start: usize,
    pub end: usize,
    /// A later part of a group that began on an earlier sheet.
    pub continued: bool,
}

/// Lay out groups of `rows[g]` rows on sheets of `height`: each part costs `head` (its heading and
/// header row) plus `row` per row, with `gap` between parts on one sheet. Never an empty sheet but
/// the only one; each sheet holds at least one row.
pub fn pack(rows: &[usize], head: f64, row: f64, gap: f64, height: f64) -> Vec<Vec<Seg>> {
    let row = if row.is_finite() && row > 0.0 { row } else { 1.0 };
    let groups: Vec<Vec<f64>> = rows.iter().map(|n| vec![row; *n]).collect();
    pack_rows(&groups, |_, _| head, gap, height)
}

/// [`pack`] for groups of rows of their own heights, where the head of group `g` costs `head(g, first on its sheet)`.
fn pack_rows(groups: &[Vec<f64>], head: impl Fn(usize, bool) -> f64, gap: f64, height: f64) -> Vec<Vec<Seg>> {
    let mut sheets: Vec<Vec<Seg>> = vec![Vec::new()];
    let mut used = 0.0;
    let eps = 1e-9;
    for (group, rows) in groups.iter().enumerate() {
        let n = rows.len();
        let mut start = 0usize;
        let mut continued = false;
        loop {
            let left = rows.get(start..).unwrap_or_default();
            let rest: f64 = left.iter().sum();
            let gap_here = if used > 0.0 { gap } else { 0.0 };
            let room = height - used - gap_here;
            let head_here = head(group, used <= 0.0);
            if head_here + rest <= room + eps {
                if let Some(s) = sheets.last_mut() {
                    s.push(Seg { group, start, end: n, continued });
                }
                used += gap_here + head_here + rest;
                break;
            }
            if used > 0.0 && head(group, true) + rest <= height + eps {
                sheets.push(Vec::new());
                used = 0.0;
                continue;
            }
            // As many whole rows as fit; a fresh sheet takes one whatever its height.
            let mut end = head_here;
            let fit = left
                .iter()
                .take_while(|h| {
                    end += **h;
                    end <= room + eps
                })
                .count();
            let take = if used > 0.0 { fit } else { fit.max(1) }.min(left.len());
            if take == 0 && used > 0.0 {
                sheets.push(Vec::new());
                used = 0.0;
                continue;
            }
            if let Some(s) = sheets.last_mut() {
                s.push(Seg { group, start, end: start + take, continued });
            }
            start += take;
            continued = true;
            sheets.push(Vec::new());
            used = 0.0;
            if start >= n {
                break;
            }
        }
    }
    while sheets.len() > 1 && sheets.last().is_some_and(Vec::is_empty) {
        sheets.pop();
    }
    sheets
}

/// Whether slot `i` of `slots` (in list order) is headed by its node's line: the first of its node, or `first` on its
/// sheet, where the node is said again.
pub fn heads_node(slots: &[&SlotData], i: usize, first: bool) -> bool {
    let node = |i: usize| slots.get(i).map(|c| c.node);
    first || i.checked_sub(1).is_none_or(|before| node(before) != node(i))
}

/// The I/O list's sheets from the kept line counts, at `per` lines a sheet ([`crate::pages::generated::rows_per_sheet`] of its page).
pub fn io_pack(plc: &Plc, per: usize) -> Vec<Vec<Seg>> {
    let slots = iolist::slots_in_order(plc);
    let rows: Vec<Vec<f64>> = slots.iter().map(|c| plc.lines.get(&c.id).into_iter().flatten().map(|n| iolist::row_height(*n)).collect()).collect();
    // The node's line, the slot's and the header row; one empty row between slots.
    let head = |g: usize, first: bool| if heads_node(&slots, g, first) { 3.0 } else { 2.0 };
    pack_rows(&rows, head, 1.0, per.max(4) as f64)
}

/// The filled of `parts`, one after another.
fn joined(parts: impl IntoIterator<Item = Option<String>>) -> String {
    parts.into_iter().flatten().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")
}

/// `Node -N01 · Head CPU · Location +CP1 · Network Line 1 · Address 192.168.0.10 · Manufacturer Acme`: what is not set is
/// left out.
pub fn node_heading(lang: Language, node: Option<&crate::plc::NodeData>) -> String {
    let Some(n) = node else { return lang.say("In no node").to_string() };
    let said = |name: &str, v: &Option<String>| v.as_ref().map(|v| format!("{} {v}", lang.say(name)));
    joined([
        Some(format!("{} {}", lang.say("Node"), n.tag)),
        Some(format!("{} {}", lang.say(overview::HEAD), lang.say(n.ty.shown()))),
        said("Location", &n.location),
        said("Network", &n.network),
        said("Address", &n.address),
        said("Manufacturer", &n.manufacturer),
    ])
}

/// `Slot 2 · -N01S02 · DQ 16 · Acme · <part number> · 9 used, 1 reserved, 6 spare`.
pub fn slot_heading(lang: Language, plc: &Plc, slot: &SlotData) -> String {
    joined([
        plc.node_of(slot).map(|_| slot.slot_number.map_or_else(|| lang.say("No slot").to_string(), |s| lang.said(&overview::slot_number_words(s)))),
        Some(slot.tag.clone()),
        Some(slot.summary_in(lang)),
        slot.manufacturer.clone(),
        slot.manufacturer_part_no.clone(),
        Some(lang.said(&slot.counts().words())),
    ])
}

// ---------------------------------------------------------------- the node sheet

/// The room of a tile, mm: its outline, and its tag under it.
pub const TILE_W: f64 = 40.0;
pub const TILE_H: f64 = 46.0;
/// The room of the tag under a tile's outline, mm.
pub const TILE_TAG: f64 = 6.0;
/// Between tiles in a row, and between rows of tiles, mm.
pub const TILE_GAP: f64 = 2.0;
pub const TILE_ROW_GAP: f64 = 6.0;
/// A node's heading line, mm.
pub const NODE_HEAD: f64 = 8.0;
/// A channel square and the gap between squares, mm; squares in a row.
pub const SQUARE: f64 = 3.0;
pub const SQUARE_GAP: f64 = 1.0;
pub const SQUARES_PER_ROW: usize = 8;
/// Rows of squares a tile prints (32 channels); more are counted as `+n`.
pub const SQUARE_ROWS: usize = 4;

/// Tiles in a row of an area `width` wide (9 on A3).
pub fn tiles_per_row(width: f64) -> usize {
    (((width + TILE_GAP) / (TILE_W + TILE_GAP)).floor().max(1.0)) as usize
}

/// The drawing area of `page`'s sheet in paper millimetres (left, bottom, right, top), as
/// [`crate::pages::generated`] lays it out.
fn page_area(doc: &Document, page: PageId) -> (f64, f64, f64, f64) {
    let spec = ecad_model::document::sheet::sheet_of(doc, page);
    // The frame's margins and its block's height.
    let m = ecad_model::document::sheet::margins_of(doc, page);
    (
        m.left + 5.0,
        m.bottom + ecad_model::document::sheet::keep_out(doc, page) + 5.0,
        f64::from(spec.width) - m.right - 5.0,
        f64::from(spec.height) - m.top - 5.0,
    )
}

/// The groups of the node sheet: each node by tag, then the slots in no node. (node or none, tiles)
fn node_groups(plc: &Plc) -> Vec<(Option<ecad_model::DeviceId>, usize)> {
    let mut out: Vec<(Option<ecad_model::DeviceId>, usize)> =
        plc.nodes_by_tag().into_iter().map(|r| (Some(r.id), overview::tile_count(plc, r))).collect();
    let n = plc.no_node_by_tag().len().min(overview::MAX_TILES);
    if n > 0 {
        out.push((None, n));
    }
    out
}

/// The node sheet's layout: per sheet, the parts of groups in rows of tiles.
pub fn node_pack(plc: &Plc, width: f64, height: f64) -> (Vec<(Option<ecad_model::DeviceId>, usize)>, Vec<Vec<Seg>>, usize) {
    let groups = node_groups(plc);
    let per = tiles_per_row(width);
    let rows: Vec<usize> = groups.iter().map(|(_, n)| n.div_ceil(per)).collect();
    let sheets = pack(&rows, NODE_HEAD, TILE_H + TILE_ROW_GAP, TILE_ROW_GAP, height);
    (groups, sheets, per)
}

/// How many sheets the `plcnodes` page `page` needs, from kept counts.
pub(crate) fn node_sheets(doc: &Document, page: PageId, plc: &Plc) -> usize {
    let (l, b, r, t) = page_area(doc, page);
    node_pack(plc, r - l, t - b).1.len().max(1)
}

/// `-N01 · CPU · <part number> · 32 slots, 6 used`.
pub fn node_sheet_heading(lang: Language, plc: &Plc, node: &crate::plc::NodeData) -> String {
    let mut parts = vec![node.tag.clone(), lang.say(node.ty.shown()).to_string()];
    if let Some(p) = &node.manufacturer_part_no {
        parts.push(p.clone());
    }
    parts.push(lang.said(&plc.slot_count(node).words()));
    parts.join(" \u{b7} ")
}

/// Where the PLC nodes page is added from: it is never added by itself.
pub const ADD_NODES_PAGE: &str = "Add the PLC nodes page from Project \u{25b8} PLC \u{25b8} Add to project.";

/// What the `plcnodes` page says when the project has no PLC nodes or slots.
pub const NO_NODES: &str = "No PLC nodes.";

/// The release's PLC nodes list (in the release like the I/O list): one row per
/// tile, nodes by tag and then the slots in no node. `None` when the project has no PLC nodes or
/// slots; the release then names [`NO_NODES`].
pub(crate) fn node_csv(doc: &Document, plc: &Plc) -> Option<crate::reports::Table> {
    use crate::reports::{Cell, Table};
    if plc.nodes.is_empty() && plc.slots.is_empty() {
        return None;
    }
    let lang = Language::of(doc);
    let c = |t: String| Cell::ok(t);
    let mut rows = Vec::new();
    let mut push = |node: &str, t: &Tile| {
        // What it is and what it is for, each on its own: a tile shows one or the other.
        let (ty, description) = match t.kind {
            TileKind::Node(r) => plc.nodes.get(&r).map(|r| (lang.say(r.ty.shown()).to_string(), r.description.clone())),
            TileKind::Slot(x) => plc.slots.get(&x).map(|x| (x.type_shown(lang).to_string(), x.description.clone())),
            TileKind::Free => None,
        }
        .map_or_else(Default::default, |(ty, d)| (ty, d.unwrap_or_default()));
        rows.push(vec![
            c(node.to_string()),
            c(match t.kind {
                TileKind::Node(_) => lang.say(&t.head).to_string(),
                TileKind::Slot(_) | TileKind::Free => t.slot_number.map(|s| s.to_string()).unwrap_or_default(),
            }),
            c(if t.kind == TileKind::Free { String::new() } else { t.tag.clone() }),
            c(ty),
            c(description),
            c(t.range.clone()),
            c(t.counts.total().to_string()),
            c(t.counts.used.to_string()),
            c(t.counts.reserved.to_string()),
            c(t.counts.spare.to_string()),
            c(t.counts.not_used.to_string()),
            c(t.place.clone().unwrap_or_default()),
        ]);
    };
    for r in plc.nodes_by_tag() {
        for t in overview::node_tiles(doc, plc, r) {
            push(&r.tag, &t);
        }
    }
    for t in overview::no_node_tiles(doc, plc) {
        push("", &t);
    }
    let table = Table {
        names: Vec::new(),
        units: Vec::new(),
        headers: vec!["Node", "Slot", "Tag", "PLC type", "Description", "Addresses", "Channels", "Used", "Reserved", "Spare", "Not used", "Place"],
        rows,
    };
    Some(table.with_counts(&["Slot", "Channels", "Used", "Reserved", "Spare", "Not used"]))
}
