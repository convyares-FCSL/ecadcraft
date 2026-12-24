//! The PLC sheets of the book: the I/O list as one ruled table per slot under its node's line,
//! slots packed on sheets, and the rack overview `plcrack` with the tiles of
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
use crate::plc::{CardData, iolist, kept::Plc};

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

/// Whether slot `i` of `cards` (in list order) is headed by its node's line: the first of its node, or `first` on its
/// sheet, where the node is said again.
pub fn heads_node(cards: &[&CardData], i: usize, first: bool) -> bool {
    let node = |i: usize| cards.get(i).map(|c| c.rack);
    first || i.checked_sub(1).is_none_or(|before| node(before) != node(i))
}

/// The I/O list's sheets from the kept line counts, at `per` lines a sheet ([`crate::pages::generated::rows_per_sheet`] of its page).
pub fn io_pack(plc: &Plc, per: usize) -> Vec<Vec<Seg>> {
    let cards = iolist::cards_in_order(plc);
    let rows: Vec<Vec<f64>> = cards.iter().map(|c| plc.lines.get(&c.id).into_iter().flatten().map(|n| iolist::row_height(*n)).collect()).collect();
    // The node's line, the slot's and the header row; one empty row between slots.
    let head = |g: usize, first: bool| if heads_node(&cards, g, first) { 3.0 } else { 2.0 };
    pack_rows(&rows, head, 1.0, per.max(4) as f64)
}

/// The filled of `parts`, one after another.
fn joined(parts: impl IntoIterator<Item = Option<String>>) -> String {
    parts.into_iter().flatten().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")
}

/// `Node -A01 · Head CPU · Location +CP1 · Network Line 1 · Address 192.168.0.10 · Manufacturer Acme`: what is not set is
/// left out.
pub fn node_heading(lang: Language, node: Option<&crate::plc::RackData>) -> String {
    let Some(n) = node else { return lang.say("In no node").to_string() };
    let said = |name: &str, v: &Option<String>| v.as_ref().map(|v| format!("{} {v}", lang.say(name)));
    joined([
        Some(format!("{} {}", lang.say("Node"), n.tag)),
        Some(format!("{} {}", lang.say(overview::HEAD), lang.say(n.ty.shown()))),
        said("Location", &n.location),
        said("Network", &n.network),
        said("Address", &n.address),
        said("Manufacturer", &n.maker),
    ])
}

/// `Slot 2 · -A03 · DQ 16 · Acme · <part number> · 9 used, 1 reserved, 6 spare`.
pub fn slot_heading(lang: Language, plc: &Plc, card: &CardData) -> String {
    joined([
        plc.node_of(card).map(|_| card.slot.map_or_else(|| lang.say("No slot").to_string(), |s| lang.said(&overview::slot_words(s)))),
        Some(card.tag.clone()),
        Some(card.summary_in(lang)),
        card.maker.clone(),
        card.part_number.clone(),
        Some(lang.said(&card.counts().words())),
    ])
}

// ---------------------------------------------------------------- the rack sheet

/// The room of a tile, mm: its outline, and its tag under it.
pub const TILE_W: f64 = 40.0;
pub const TILE_H: f64 = 46.0;
/// The room of the tag under a tile's outline, mm.
pub const TILE_TAG: f64 = 6.0;
/// Between tiles in a row, and between rows of tiles, mm.
pub const TILE_GAP: f64 = 2.0;
pub const TILE_ROW_GAP: f64 = 6.0;
/// A rack's heading line, mm.
pub const RACK_HEAD: f64 = 8.0;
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

/// The groups of the rack sheet: each rack by tag, then the cards in no rack. (rack or none, tiles)
fn rack_groups(plc: &Plc) -> Vec<(Option<ecad_model::DeviceId>, usize)> {
    let mut out: Vec<(Option<ecad_model::DeviceId>, usize)> =
        plc.racks_by_tag().into_iter().map(|r| (Some(r.id), overview::tile_count(plc, r))).collect();
    let n = plc.unracked_by_tag().len().min(overview::MAX_TILES);
    if n > 0 {
        out.push((None, n));
    }
    out
}

/// The rack sheet's layout: per sheet, the parts of groups in rows of tiles.
pub fn rack_pack(plc: &Plc, width: f64, height: f64) -> (Vec<(Option<ecad_model::DeviceId>, usize)>, Vec<Vec<Seg>>, usize) {
    let groups = rack_groups(plc);
    let per = tiles_per_row(width);
    let rows: Vec<usize> = groups.iter().map(|(_, n)| n.div_ceil(per)).collect();
    let sheets = pack(&rows, RACK_HEAD, TILE_H + TILE_ROW_GAP, TILE_ROW_GAP, height);
    (groups, sheets, per)
}

/// How many sheets the `plcrack` page `page` needs, from kept counts.
pub(crate) fn rack_sheets(doc: &Document, page: PageId, plc: &Plc) -> usize {
    let (l, b, r, t) = page_area(doc, page);
    rack_pack(plc, r - l, t - b).1.len().max(1)
}

/// `-A01 · CPU · <part number> · 32 slots, 6 used`.
pub fn rack_heading(lang: Language, plc: &Plc, rack: &crate::plc::RackData) -> String {
    let mut parts = vec![rack.tag.clone(), lang.say(rack.ty.shown()).to_string()];
    if let Some(p) = &rack.part_number {
        parts.push(p.clone());
    }
    parts.push(lang.said(&plc.slot_count(rack).words()));
    parts.join(" \u{b7} ")
}

/// Where the PLC racks page is added from: it is never added by itself.
pub const ADD_RACKS_PAGE: &str = "Add the PLC nodes page from Project \u{25b8} PLC \u{25b8} Add to project.";

/// What the `plcrack` page says when the project has no PLC racks or cards.
pub const NO_RACKS: &str = "No PLC nodes.";

/// Whether `effects` (just committed; `doc` is after them) move a place the `plcrack` sheet prints:
/// a PLC card's or rack's symbol moved, or a page holding one renumbered,
/// resized, or any page moved in the book. Only the effects' own items and the pages they name are
/// read.
pub fn rack_places_touched(doc: &Document, plc: &Plc, effects: &ecad_model::document::effect::Effects<'_>) -> bool {
    let mut places = RackPlaces::default();
    for effect in effects {
        places.note(effect);
    }
    places.touched(doc, plc)
}

/// What one commit's effects name that can move a place the `plcrack` sheet prints, noted effect
/// by effect ([`RackPlaces::note`]) and read against the PLC model after its update
/// ([`RackPlaces::touched`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RackPlaces {
    /// Items changed in place (a symbol moved).
    items: Vec<ecad_model::ItemId>,
    /// Pages changed in place whose number, sheet or folder changed.
    pages: Vec<PageId>,
    /// A page moved in the book.
    book_moved: bool,
}

impl RackPlaces {
    /// Note what one effect names.
    pub(crate) fn note(&mut self, effect: &ecad_model::document::effect::Effect<'_>) {
        use ecad_model::document::effect::Effect;
        self.book_moved |= ecad_model::document::book::moves_pages_by_one(effect);
        match effect {
            Effect::Item { id, before: Some(_), after: Some(_) } => self.items.push(*id),
            // A page changed in place (`ModifyPage` states no index).
            Effect::Page { id: p, before: Some(before), after: Some(after), index_before: None, index_after: None } => {
                let ch = before.change(after);
                if ch.number || ch.sheet || ch.folder {
                    self.pages.push(*p);
                }
            }
            Effect::Item { .. }
            | Effect::Page { .. }
            | Effect::Layer { .. }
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
            | Effect::DeviceLink { .. } => {}
        }
    }

    /// Whether what was noted moves a place of a card or rack of `plc` on `doc`, the state after.
    pub(crate) fn touched(&self, doc: &Document, plc: &Plc) -> bool {
        use ecad_model::Subject;
        let ours = |c: ecad_model::DeviceId| plc.cards.contains_key(&c) || plc.racks.contains_key(&c);
        let page_holds = |p: PageId| doc.representations_on(p).any(|(_, r)| matches!(r.subject, Subject::Device(c) if ours(c)));
        let item_ours =
            |id: &ecad_model::ItemId| doc.representation_of_item(*id).is_some_and(|(_, r)| matches!(r.subject, Subject::Device(c) if ours(c)));
        self.items.iter().any(item_ours)
            || self.pages.iter().any(|p| page_holds(*p))
            // A page moved in the book (rare): every place may change its page number.
            || (self.book_moved && !(plc.cards.is_empty() && plc.racks.is_empty()))
    }
}

/// The release's PLC racks list (in the release like the I/O list): one row per
/// tile, racks by tag and then the cards in no rack. `None` when the project has no PLC racks or
/// cards; the release then names [`NO_RACKS`].
pub(crate) fn rack_csv(doc: &Document, plc: &Plc) -> Option<crate::reports::Table> {
    use crate::reports::{Cell, Table};
    if plc.racks.is_empty() && plc.cards.is_empty() {
        return None;
    }
    let lang = Language::of(doc);
    let c = |t: String| Cell::ok(t);
    let mut rows = Vec::new();
    let mut push = |rack: &str, t: &Tile| {
        // What it is and what it is for, each on its own: a tile shows one or the other.
        let (ty, description) = match t.kind {
            TileKind::Rack(r) => plc.racks.get(&r).map(|r| (lang.say(r.ty.shown()).to_string(), r.description.clone())),
            TileKind::Card(x) => plc.cards.get(&x).map(|x| (x.type_shown(lang).to_string(), x.description.clone())),
            TileKind::Free => None,
        }
        .map_or_else(Default::default, |(ty, d)| (ty, d.unwrap_or_default()));
        rows.push(vec![
            c(rack.to_string()),
            c(match t.kind {
                TileKind::Rack(_) => lang.say(&t.head).to_string(),
                TileKind::Card(_) | TileKind::Free => t.slot.map(|s| s.to_string()).unwrap_or_default(),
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
    for r in plc.racks_by_tag() {
        for t in overview::rack_tiles(doc, plc, r) {
            push(&r.tag, &t);
        }
    }
    for t in overview::unracked_tiles(doc, plc) {
        push("", &t);
    }
    Some(Table {
        names: Vec::new(),
        headers: vec!["Node", "Slot", "Tag", "PLC type", "Description", "Addresses", "Channels", "Used", "Reserved", "Spare", "Not used", "Place"],
        rows,
    })
}
