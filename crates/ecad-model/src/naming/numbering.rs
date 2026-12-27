//! Numbering: one planner for device tags, cable tags and wire numbers.
//!
//! # Semantics
//! - [`plan`] reads a document and a [`Request`] and returns a [`Plan`]: one row per item in scope
//!   (old → new, or why it is kept), and the ops that write it. Nothing is written here; Renumber,
//!   Finalise, Swap's next free number and the merge's renumber choices commit the ops as one
//!   transaction.
//! - **Drawing order**: page in book order, then the column and row of that page's frame
//!   grid, then top to bottom and left to right, then ID. Each item has one anchor: a device's
//!   `main` representation (else its first in drawing order), a cable's first representation, a
//!   net's first conductor's route start. An item with no anchor sorts last.
//! - **Wires** are numbered potential by potential first (the potentials table's order, none last), then in drawing
//!   order, read down columns or along rows as the project's `wiring.number_order` says
//!   ([`crate::connectivity::wiring::NumberOrder`]).
//! - **Numbers**: per tag prefix (devices and cables share one namespace) or per
//!   wire-number scope, `start`, `start + 1`, … in drawing order, skipping every number taken by an
//!   item not being renumbered (fixed, out of scope, the kind not chosen). A plan never produces a
//!   duplicate: the duplicate rule holds on the transaction's end state, so exchanges such as
//!   `-K01 ↔ -K02` are plain `SetProperty` ops.
//! - **High-water reset**: last, one `ModifyProject` setting [`crate::Project::numbering_high`] of each prefix
//!   whose tags changed, set to the highest number of `P` in use after the plan.
//! - **Terminals**: the caller names the strips in scope
//!   ([`Request::strips`]; this crate does not know the starter catalogue). Per strip, its drawn
//!   terminals are labelled `start`, `start + 1`, … in drawing order, feed-through and PE in one
//!   sequence; a strip's fixed tag does not stop it. A changed terminal is relabelled by
//!   `RemoveConnectionPoint` + `AddConnectionPoint` of the same ID with the same key; its wires stay attached
//!   (the transaction's end state holds every invariant).
//! - The plan is built on request only (a preview, an Apply); it reads each item once, sorts, and
//!   writes one op per changed item.
//!
//! This module holds no UI and commits nothing; words for people stay short.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::connectivity::wiring;
use crate::connectivity::{NetData, NetKey, split_number};
use crate::document::book::Book;
use crate::document::op::{ObjectRef, Op};
use crate::document::sheet::Grid;
use crate::geometry::geom::Pt;
use crate::naming::id::{CableId, ConnectionPointId, DeviceId, FolderId, PageId, WireId};
use crate::naming::tag::{self, HighWater};
use crate::{Document, ItemKind, Primitive, Representation, Subject};

/// The kind of item a row numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Devices,
    Cables,
    Wires,
    /// Terminal labels per strip.
    TerminalBlocks,
}

impl Kind {
    /// The short word: `Dev`, `Cbl`, `Wire`.
    pub fn short(self) -> &'static str {
        match self {
            Kind::Devices => "Dev",
            Kind::Cables => "Cbl",
            Kind::Wires => "Wire",
            Kind::TerminalBlocks => "Trm",
        }
    }

    /// The JSON word: `devices`, `cables`, `wires`.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Devices => "devices",
            Kind::Cables => "cables",
            Kind::Wires => "wires",
            Kind::TerminalBlocks => "terminal_blocks",
        }
    }
}

/// Which items a run numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// Every tagged item in the usual form (provisional included); every net with an automatic
    /// number or none.
    All,
    /// These devices, cables and the nets of these conductors.
    Selection { devices: BTreeSet<DeviceId>, cables: BTreeSet<CableId>, conductors: BTreeSet<WireId> },
    /// Tags with these letters (`K`); nets of this potential (`24V`).
    Prefix(String),
    /// Items anchored on a page of this folder or its subfolders.
    Folder(FolderId),
    /// Items anchored on these pages.
    Pages(BTreeSet<PageId>),
    /// Provisional tags; nets with no number.
    Provisional,
}

/// What to number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub kinds: BTreeSet<Kind>,
    pub scope: Scope,
    /// The first number (default 1; for [`Scope::Provisional`] the next free per prefix).
    pub start: Option<u64>,
    /// Digits for this run (default: the project's tag padding, or the wire digits).
    pub digits: Option<u8>,
    /// The strips whose terminals [`Kind::TerminalBlocks`] numbers, chosen by the caller.
    pub strips: BTreeSet<DeviceId>,
    /// Per strip, the caller's position groups (the terminals of one position).
    /// The planner numbers groups, each anchored at its earliest symbol in drawing order, and gives
    /// every connection point of a group the group's new label. A strip with no groups is numbered one
    /// connection point per group.
    pub positions: BTreeMap<DeviceId, Vec<Vec<ConnectionPointId>>>,
    /// Clear and renumber ([`Kind::Wires`] only): every wire number is taken off first, fixed ones too, then every
    /// wire is numbered, whatever [`Request::scope`] says.
    pub clear_fixed: bool,
    /// [`Kind::Wires`]: only the numbers these wires show, of those [`Request::scope`] takes; `None`: every wire's.
    pub only: Option<BTreeSet<WireId>>,
}

/// What a row does (row marks).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    /// `→`: the tag or number changes.
    Change,
    /// `F`: fixed, kept.
    Fixed,
    /// `=`: unchanged.
    Same,
    /// `–`: left alone, with the reason.
    Skipped(&'static str),
}

impl Mark {
    /// The mark as shown (`→`, `F`, `=`, `–`).
    pub fn glyph(&self) -> &'static str {
        match self {
            Mark::Change => "→",
            Mark::Fixed => "F",
            Mark::Same => "=",
            Mark::Skipped(_) => "–",
        }
    }

    /// The JSON word.
    pub fn word(&self) -> &'static str {
        match self {
            Mark::Change => "change",
            Mark::Fixed => "fixed",
            Mark::Same => "same",
            Mark::Skipped(_) => "skipped",
        }
    }

    fn group(&self) -> u8 {
        match self {
            Mark::Change => 0,
            Mark::Fixed => 1,
            Mark::Same => 2,
            Mark::Skipped(_) => 3,
        }
    }
}

/// Why an item is left alone.
pub(crate) const NOT_USUAL: &str = "not a letter code and a number";
/// Why a device is left alone.
pub const NO_TAG: &str = "no tag";

/// One item of a plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The device, the cable, or the first conductor of the net.
    pub object: ObjectRef,
    pub kind: Kind,
    /// The tag or wire number before (`?` for a net with none, `(no tag)`).
    pub old: String,
    /// The tag or wire number after (equal to `old` unless [`Mark::Change`]).
    pub new: String,
    /// Where the anchor is, in the project's reference style (`101-A-2`), or empty.
    pub at: String,
    /// The anchor's page, for going to it.
    pub page: Option<PageId>,
    /// The anchor point, for going to it.
    pub point: Option<Pt>,
    pub mark: Mark,
    /// The terminal a [`Kind::TerminalBlocks`] row relabels.
    pub connection_point: Option<ConnectionPointId>,
    order: Order,
}

/// A plan: rows in the preview's order (changes, then fixed, then same, then skipped; each in
/// drawing order; kinds grouped Dev, Cbl, Wire), and the ops writing it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub rows: Vec<Row>,
    pub ops: Vec<Op>,
}

impl Plan {
    /// Rows that change.
    pub fn changes(&self) -> usize {
        self.rows.iter().filter(|r| r.mark == Mark::Change).count()
    }

    /// Rows kept because fixed.
    pub fn fixed(&self) -> usize {
        self.rows.iter().filter(|r| r.mark == Mark::Fixed).count()
    }

    /// Rows unchanged.
    pub fn same(&self) -> usize {
        self.rows.iter().filter(|r| r.mark == Mark::Same).count()
    }

    /// Rows skipped.
    pub fn skipped(&self) -> usize {
        self.rows.iter().filter(|r| matches!(r.mark, Mark::Skipped(_))).count()
    }

    /// Changed rows of `kind`.
    pub fn changes_of(&self, kind: Kind) -> usize {
        self.rows.iter().filter(|r| r.kind == kind && r.mark == Mark::Change).count()
    }
}

/// The drawing-order key: (has no anchor, book position, zone column, zone row, −y, x). The one
/// "first in drawing order" of numbering, go-to and a device's head.
#[derive(Debug, Clone, Copy, Default)]
pub struct Order {
    none: bool,
    page: usize,
    column: u32,
    row: u32,
    ny: f64,
    x: f64,
}

impl Order {
    /// The key of something with no anchor: after everything that has one.
    pub fn unplaced() -> Order {
        Order { none: true, page: usize::MAX, column: u32::MAX, row: u32::MAX, ny: 0.0, x: 0.0 }
    }
}

impl Ord for Order {
    fn cmp(&self, o: &Order) -> std::cmp::Ordering {
        (self.none, self.page, self.column, self.row)
            .cmp(&(o.none, o.page, o.column, o.row))
            .then(self.ny.total_cmp(&o.ny))
            .then(self.x.total_cmp(&o.x))
    }
}

impl PartialOrd for Order {
    fn partial_cmp(&self, o: &Order) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl PartialEq for Order {
    fn eq(&self, o: &Order) -> bool {
        self.cmp(o).is_eq()
    }
}

impl Eq for Order {}

/// A drawing-order key read down columns ([`Order`]'s own order) or along rows: the page, then the frame grid's row
/// and column, then left to right and top to bottom.
#[derive(Debug, Clone, Copy)]
struct PlaceKey {
    order: Order,
    rows_first: bool,
}

impl PlaceKey {
    fn along_rows(&self, o: &PlaceKey) -> std::cmp::Ordering {
        let (a, b) = (&self.order, &o.order);
        (a.none, a.page, a.row, a.column).cmp(&(b.none, b.page, b.row, b.column)).then(a.x.total_cmp(&b.x)).then(a.ny.total_cmp(&b.ny))
    }
}

impl Ord for PlaceKey {
    fn cmp(&self, o: &PlaceKey) -> std::cmp::Ordering {
        if self.rows_first { self.along_rows(o) } else { self.order.cmp(&o.order) }
    }
}

impl PartialOrd for PlaceKey {
    fn partial_cmp(&self, o: &PlaceKey) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl PartialEq for PlaceKey {
    fn eq(&self, o: &PlaceKey) -> bool {
        self.cmp(o).is_eq()
    }
}

impl Eq for PlaceKey {}

/// Most numbers a run hands out per prefix before it gives up (bounded skipping of taken numbers).
const MAX_SKIPS: u64 = 1_000_000;

/// Refusal of a start number out of range.
pub const BAD_START: &str = "Start is a whole number from 1.";
/// Refusal of digits out of range.
pub const BAD_DIGITS: &str = "Digits is a whole number from 1 to 6.";

/// What reads the drawing order: the book order and each page's grid, each built once, when first
/// needed. Share one across a pass (a plan, a Checks build) so the book is built at most once.
pub struct Places<'a> {
    doc: &'a Document,
    book: Option<Book>,
    grids: HashMap<PageId, Grid>,
}

impl<'a> Places<'a> {
    /// The places of `doc`. Builds nothing yet.
    pub fn new(doc: &'a Document) -> Self {
        Places { doc, book: None, grids: HashMap::new() }
    }

    /// The document read.
    pub fn doc(&self) -> &'a Document {
        self.doc
    }

    fn book(&mut self) -> &Book {
        let doc = self.doc;
        self.book.get_or_insert_with(|| Book::of(doc))
    }

    fn grid(&mut self, page: PageId) -> &Grid {
        let doc = self.doc;
        self.grids.entry(page).or_insert_with(|| Grid::of(doc, page))
    }

    /// The drawing-order key of `at` on `page` (builds the book once).
    pub fn order(&mut self, page: PageId, at: Pt) -> Order {
        let pos = self.book().position(page).unwrap_or(usize::MAX);
        self.order_on_page(pos, page, at)
    }

    /// The key of `at` on `page` when everything compared is on that one page: the book is not
    /// needed.
    pub fn order_on_one_page(&mut self, page: PageId, at: Pt) -> Order {
        self.order_on_page(0, page, at)
    }

    fn order_on_page(&mut self, pos: usize, page: PageId, at: Pt) -> Order {
        let g = self.grid(page);
        let (column, row) = (g.column_of(at.x).unwrap_or(u32::MAX), g.row_of(at.y).unwrap_or(u32::MAX));
        Order { none: false, page: pos, column, row, ny: -at.y, x: at.x }
    }

    /// The number `page` is shown with ([`Book::number`]).
    pub fn page_number(&mut self, page: PageId) -> String {
        let doc = self.doc;
        self.book().number(doc, page)
    }

    /// Where `at` lies on `page`, as [`crate::connectivity::wiring::place`] answers it.
    pub fn place(&mut self, page: PageId, at: Pt) -> Option<crate::connectivity::derive::Place> {
        let label = self.page_number(page);
        crate::connectivity::derive::place_on(self.grid(page), &label, at)
    }

    /// `101-A-2` for `at` on `page`, in the project's reference style.
    pub fn text(&mut self, page: PageId, at: Pt) -> String {
        let style = self.doc.settings.reference_style();
        self.place(page, at).map_or_else(|| self.page_number(page), |p| p.text(style))
    }

    /// The anchor of a representation: its symbol's origin, its path's midpoint, its point.
    pub fn rep_point(&self, r: &Representation) -> Option<Pt> {
        let item = self.doc.items.get(r.items.first()?)?;
        let p = match &item.kind {
            ItemKind::Symbol(s) => s.placement.origin,
            ItemKind::Primitive(Primitive::Point { at }) => *at,
            ItemKind::Primitive(Primitive::Text { at, .. }) => *at,
            ItemKind::Primitive(p) => {
                let (a, b) = p.path_ends()?;
                Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
            }
        };
        p.is_finite().then_some(p)
    }

    /// The anchor of `subject`: its representation of the lowest `rank`, the first in drawing
    /// order among those (the adapter supplies the rank, so this crate knows
    /// nothing of symbol types).
    ///
    /// The book is read only when the representations lie on more than one page.
    fn anchor(&mut self, subject: Subject, rank: Rank<'_>) -> Option<(PageId, Pt, Order)> {
        // The pick may use a one-page key; the key returned is compared with other subjects', so
        // it is always the full one.
        let (page, at) = self.pick(subject, rank)?;
        Some((page, at, self.order(page, at)))
    }

    /// The page and point of `subject`'s anchor (as [`Places::anchor`]), reading the book only
    /// when its representations lie on more than one page.
    fn pick(&mut self, subject: Subject, rank: Rank<'_>) -> Option<(PageId, Pt)> {
        let doc = self.doc;
        let found: Vec<(u8, PageId, Pt)> =
            doc.representations_of(subject).filter_map(|(_, r)| self.rep_point(r).map(|at| (rank(r), r.page, at))).collect();
        let one_page = found.first().is_none_or(|f| found.iter().all(|x| x.1 == f.1));
        let mut best: Option<(u8, PageId, Pt, Order)> = None;
        for (k, page, at) in found {
            let o = if one_page { self.order_on_one_page(page, at) } else { self.order(page, at) };
            if best.as_ref().is_none_or(|b| k.cmp(&b.0).then_with(|| o.cmp(&b.3)).is_lt()) {
                best = Some((k, page, at, o));
            }
        }
        best.map(|(_, p, a, _)| (p, a))
    }

    /// The anchor of a net (or of one wire, numbering per conductor): where its first wire in net
    /// order starts ([`crate::connectivity::derive::wire_start`]).
    fn net_anchor(&mut self, net: &NetData) -> Option<(PageId, Pt, Order)> {
        let first = wiring::first_wire(self.doc, net)?;
        let (page, at) = crate::connectivity::derive::wire_start(self.doc, first)?;
        let o = self.order(page, at);
        Some((page, at, o))
    }

    /// The first place in drawing order where a line lands on an end of one of `wires`. For two groups of wires with
    /// nothing else between them: an id differs from run to run, the drawing does not.
    pub(crate) fn first_landing(&mut self, wires: &BTreeSet<WireId>) -> Order {
        let doc = self.doc;
        let ends = wires.iter().filter_map(|w| doc.wires.get(w)).flat_map(|w| w.ends);
        let lands = ends.flat_map(|t| doc.routes_at(t).map(move |r| (t, r))).filter_map(|(t, r)| {
            let r = doc.routes.get(&r)?;
            let at = if r.ends[0].point() == Some(t) { r.points.first() } else { r.points.last() }?;
            Some((r.page, *at))
        });
        lands.map(|(page, at)| self.order(page, at)).min().unwrap_or_else(Order::unplaced)
    }

    /// Whether `page` lies in `folder` or one of its subfolders (bounded depth).
    fn pages_of_folder(&self, folder: FolderId) -> BTreeSet<PageId> {
        let mut out = BTreeSet::new();
        let mut todo = vec![(folder, 1usize)];
        let mut seen = BTreeSet::new();
        while let Some((f, depth)) = todo.pop() {
            if depth > crate::document::book::MAX_FOLDER_DEPTH || !seen.insert(f) {
                continue;
            }
            out.extend(self.doc.pages_in_folder(f));
            todo.extend(self.doc.subfolders(f).into_iter().map(|c| (c, depth + 1)));
        }
        out
    }
}

/// Where `subject` is shown, cheaply (for Checks rows): its first representation in drawing order
/// (book position, then top-left), and that representation's anchor point. A representation's
/// role is not read.
///
/// The book is built only when the subject is shown on more than one page; a pass over many
/// subjects shares one [`Places`] through [`rep_anchor_in`], so it is built at most once.
pub fn rep_anchor(doc: &Document, subject: Subject) -> Option<(PageId, Pt)> {
    rep_anchor_in(&mut Places::new(doc), subject)
}

/// As [`rep_anchor`], reading the book and grids through `places`.
pub fn rep_anchor_in(places: &mut Places<'_>, subject: Subject) -> Option<(PageId, Pt)> {
    places.pick(subject, &|_| 0)
}

/// Whether a project has provisional tags on.
pub fn provisional_on(doc: &Document) -> bool {
    use crate::naming::keys::PropsExt;
    doc.display.flag(crate::naming::keys::NUMBERING_PROVISIONAL) == Some(true)
}

/// The stored text of the next provisional tag of `prefix` (`-K3`, shown `-K?3`): the highest
/// provisional number of that prefix in use + 1, through a range of the tag indexes (devices and
/// cables).
pub fn next_provisional(doc: &Document, prefix: &str) -> String {
    let p = prefix.trim_start_matches('-').to_ascii_uppercase();
    let top = doc.provisional_keys(&p).filter_map(tag::parse).filter(|(q, _)| *q == p).map(|(_, n)| n).max().unwrap_or(0);
    tag::Style::of(doc).provisional(&p, top.saturating_add(1))
}

/// The highest number of `prefix` in use by any device or cable tag in the usual form.
pub(crate) fn highest_in_use(doc: &Document, prefix: &str) -> u64 {
    let p = prefix.trim_start_matches('-').to_ascii_uppercase();
    doc.tag_keys_starting(&p).filter_map(tag::parse).filter(|(q, _)| *q == p).map(|(_, n)| n).max().unwrap_or(0)
}

impl Tagged {
    /// Its tag as drawn.
    fn shown(&self) -> Option<String> {
        self.tag.as_deref().map(|t| tag::shown(t, self.state))
    }
}

/// One tagged item (device or cable).
struct Tagged {
    object: ObjectRef,
    kind: Kind,
    /// The stored (bare) tag text.
    tag: Option<String>,
    state: tag::TagState,
    fixed: bool,
    anchor: Option<(PageId, Pt, Order)>,
    id: u128,
}

/// Work out `req` on `doc` (module docs). `high` is the project's tag high-water mark (the
/// provisional scope continues after it).
///
/// # Errors
/// [`BAD_START`] or [`BAD_DIGITS`] for values out of range; an unknown folder.
pub fn plan(doc: &Document, req: &Request, high: &HighWater) -> Result<Plan, crate::ParseError> {
    plan_ranked(doc, req, high, &|_| 0)
}

/// How a device's representations rank as its numbering anchor: lowest first, then drawing order.
/// The adapter knows the symbol types; this crate does not.
pub type Rank<'a> = &'a dyn Fn(&Representation) -> u8;

/// As [`plan`], with devices anchored at their representation of the lowest `rank`:
/// the adapter ranks a device's head first, so a device is numbered by its coil wherever its
/// contacts are.
///
/// # Errors
/// As [`plan`].
pub fn plan_ranked(doc: &Document, req: &Request, high: &HighWater, rank: Rank<'_>) -> Result<Plan, crate::ParseError> {
    if let Some(s) = req.start
        && !(1..=tag::MAX_TAG_NUMBER).contains(&s)
    {
        return Err(crate::ParseError::invalid(crate::Parsed::Numbering, BAD_START));
    }
    if let Some(d) = req.digits
        && !(1..=tag::MAX_PADDING).contains(&d)
    {
        return Err(crate::ParseError::invalid(crate::Parsed::Numbering, BAD_DIGITS));
    }
    let mut places = Places::new(doc);
    let pages: Option<BTreeSet<PageId>> = match &req.scope {
        Scope::Folder(f) => {
            if !doc.folders.contains_key(f) {
                return Err(crate::ParseError::NotFound(crate::Noun::Folder));
            }
            Some(places.pages_of_folder(*f))
        }
        Scope::Pages(p) => Some(p.clone()),
        _ => None,
    };
    let mut rows = Vec::new();
    let mut ops = Vec::new();
    if req.kinds.contains(&Kind::Devices) || req.kinds.contains(&Kind::Cables) {
        plan_tags(doc, req, high, rank, &mut places, pages.as_ref(), &mut rows, &mut ops);
    }
    if req.kinds.contains(&Kind::Wires) {
        if req.clear_fixed {
            plan_wires_cleared(doc, req, pages.as_ref(), &mut rows, &mut ops);
        } else {
            plan_wires(doc, req, &mut places, pages.as_ref(), &mut rows, &mut ops);
        }
    }
    if req.kinds.contains(&Kind::TerminalBlocks) {
        plan_terminal_blocks(doc, req, &mut places, pages.as_ref(), &mut rows, &mut ops);
    }
    // What is anchored on a page with checks and references off is
    // not numbered.
    let off = crate::document::sheet::checks_off_pages(doc);
    if !off.is_empty() {
        let conn = doc.connectivity();
        let mut dropped: BTreeSet<ObjectRef> = BTreeSet::new();
        rows.retain(|r| {
            let keep = r.page.is_none_or(|p| !off.contains(&p));
            if !keep {
                dropped.insert(r.object);
                if let ObjectRef::Wire(c) = r.object
                    && let Some(net) = conn.net_of_conductor(c).and_then(|n| conn.net(n))
                {
                    dropped.extend(net.wires.iter().map(|x| ObjectRef::Wire(*x)));
                }
            }
            keep
        });
        ops.retain(|op| match op {
            Op::SetProperty { object, .. } => !dropped.contains(object),
            Op::ModifyWire { id, .. } => !dropped.contains(&ObjectRef::Wire(*id)),
            _ => true,
        });
    }
    rows.sort_by(|a, b| a.mark.group().cmp(&b.mark.group()).then(a.kind.cmp(&b.kind)).then(a.order.cmp(&b.order)));
    Ok(Plan { rows, ops })
}

fn object_hex(o: ObjectRef) -> u128 {
    match o {
        ObjectRef::Device(c) => c.0,
        ObjectRef::Cable(c) => c.0,
        ObjectRef::Wire(c) => c.0,
        ObjectRef::Page(p) => p.0,
        ObjectRef::Project | ObjectRef::Standard => 0,
    }
}

#[allow(clippy::too_many_arguments)]
fn plan_tags(
    doc: &Document, req: &Request, high: &HighWater, rank: Rank<'_>, places: &mut Places<'_>, pages: Option<&BTreeSet<PageId>>, rows: &mut Vec<Row>,
    ops: &mut Vec<Op>,
) {
    // Every device with a tag or a symbol (a BOM item has neither) and every tagged cable.
    let mut items: Vec<Tagged> = Vec::new();
    for (id, c) in &doc.devices {
        let tag = c.tag().map(str::to_string);
        let has_reps = doc.representations_of(Subject::Device(*id)).next().is_some();
        // A sub-part is named by its parent, never numbered.
        if (tag.is_none() && !has_reps) || c.part_of.is_some() {
            continue;
        }
        items.push(Tagged {
            object: ObjectRef::Device(*id),
            kind: Kind::Devices,
            tag,
            state: c.tag.state().unwrap_or_default(),
            fixed: c.is_fixed(),
            anchor: None,
            id: id.0,
        });
    }
    for (_, k) in doc.tagged_cables() {
        let Some(c) = doc.cables.get(&k) else { continue };
        let tag = c.tag().map(str::to_string);
        items.push(Tagged {
            object: ObjectRef::Cable(k),
            kind: Kind::Cables,
            tag,
            state: c.tag.state().unwrap_or_default(),
            fixed: c.is_fixed(),
            anchor: None,
            id: k.0,
        });
    }
    let digits = req.digits.unwrap_or_else(|| doc.settings.tag_padding().min(tag::MAX_PADDING));
    let style = tag::Style::of(doc);
    // Which items are numbered: in a chosen kind, in scope, not fixed, in a numberable form.
    let mut chosen: Vec<(usize, String)> = Vec::new(); // (item index, prefix)
    // Numbers taken per prefix by everything not renumbered.
    let mut taken: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    for (i, it) in items.iter_mut().enumerate() {
        let wanted_kind = req.kinds.contains(&it.kind);
        let parsed = it.tag.as_deref().and_then(tag::parse);
        let provisional = it.state.is_provisional() && parsed.is_some();
        let prefix = parsed.as_ref().map(|(p, _)| p.clone());
        // Scope needs the anchor only for folder and page scopes; the row needs it to sort.
        let in_scope = wanted_kind && {
            match &req.scope {
                Scope::All => true,
                Scope::Selection { devices, cables, .. } => match it.object {
                    ObjectRef::Device(c) => devices.contains(&c),
                    ObjectRef::Cable(c) => cables.contains(&c),
                    _ => false,
                },
                Scope::Prefix(p) => prefix.as_deref() == Some(p.trim_start_matches('-').to_ascii_uppercase().as_str()),
                Scope::Folder(_) | Scope::Pages(_) => {
                    let subject = match it.object {
                        ObjectRef::Device(c) => Subject::Device(c),
                        ObjectRef::Cable(c) => Subject::Cable(c),
                        _ => continue,
                    };
                    it.anchor = places.anchor(subject, if it.kind == Kind::Devices { rank } else { &|_| 0 });
                    it.anchor.as_ref().is_some_and(|(pg, _, _)| pages.is_some_and(|s| s.contains(pg)))
                }
                Scope::Provisional => provisional,
            }
        };
        let numbered = in_scope && !it.fixed && parsed.is_some();
        if numbered {
            if let Some(p) = &prefix {
                chosen.push((i, p.clone()));
            }
        } else if let (Some((p, n)), false) = (&parsed, provisional) {
            // A provisional number is a placeholder, not a number used.
            taken.entry(p.clone()).or_default().insert(*n);
        }
        if in_scope && it.anchor.is_none() {
            let subject = match it.object {
                ObjectRef::Device(c) => Subject::Device(c),
                ObjectRef::Cable(c) => Subject::Cable(c),
                _ => continue,
            };
            it.anchor = places.anchor(subject, if it.kind == Kind::Devices { rank } else { &|_| 0 });
        }
        if in_scope && !numbered {
            let old = it.shown().unwrap_or_else(|| "(no tag)".into());
            let mark = if it.tag.is_none() {
                Mark::Skipped(NO_TAG)
            } else if it.fixed {
                Mark::Fixed
            } else {
                Mark::Skipped(NOT_USUAL)
            };
            rows.push(row_of(places, it, old.clone(), old, mark));
        }
    }
    // Drawing order per prefix.
    let mut by_prefix: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, p) in &chosen {
        by_prefix.entry(p.clone()).or_default().push(*i);
    }
    let mut changed_prefixes: BTreeSet<String> = BTreeSet::new();
    let mut in_use_after: BTreeMap<String, u64> = BTreeMap::new();
    for (p, list) in &mut by_prefix {
        list.sort_by(|a, b| {
            let (x, y) = (&items[*a], &items[*b]);
            let ox = x.anchor.map_or(Order { none: true, ..Order::default() }, |a| a.2);
            let oy = y.anchor.map_or(Order { none: true, ..Order::default() }, |a| a.2);
            // No anchor: by old number, then ID.
            let nx = x.tag.as_deref().and_then(tag::parse).map_or(u64::MAX, |t| t.1);
            let ny = y.tag.as_deref().and_then(tag::parse).map_or(u64::MAX, |t| t.1);
            ox.cmp(&oy).then(nx.cmp(&ny)).then(x.id.cmp(&y.id))
        });
        let start = match (&req.scope, req.start) {
            (_, Some(s)) => s,
            (Scope::Provisional, None) => highest_in_use(doc, p).max(high.get(p).copied().unwrap_or(0)).saturating_add(1),
            _ => 1,
        };
        let skip = taken.get(p);
        let mut next = start;
        let mut top = skip.and_then(|s| s.last().copied()).unwrap_or(0);
        for i in list.iter() {
            let mut tries = 0;
            while skip.is_some_and(|s| s.contains(&next)) && tries < MAX_SKIPS {
                next = next.saturating_add(1);
                tries += 1;
            }
            let it = &items[*i];
            let old = it.shown().unwrap_or_default();
            if next > tag::MAX_TAG_NUMBER {
                rows.push(row_of(places, it, old.clone(), old, Mark::Skipped("no number left")));
                continue;
            }
            // The project's dash; under `typed` a tag keeps its own
            // letters (`k05` → `k03`).
            let letters = match style.case {
                tag::Case::Typed => it.tag.as_deref().and_then(tag::typed_prefix).unwrap_or(p.as_str()),
                tag::Case::Upper => p.as_str(),
            };
            let new = tag::format(letters, next, tag::Style { padding: digits, ..style });
            top = top.max(next);
            next = next.saturating_add(1);
            // Numbering gives an automatic tag: a provisional one becomes real, also at the same text.
            if new == old && !it.state.is_provisional() {
                rows.push(row_of(places, it, old.clone(), new, Mark::Same));
            } else {
                changed_prefixes.insert(p.clone());
                match it.object {
                    ObjectRef::Device(c) => {
                        if let Some(d) = doc.devices.get(&c) {
                            let after = d.with_tag(Some(&new), tag::TagState::Automatic);
                            ops.push(Op::ModifyDevice { id: c, before: d.clone(), after });
                        }
                    }
                    ObjectRef::Cable(k) => {
                        Op::edit_cable(doc, ops, k, |c| c.tag = tag::TagSlot::of_text(Some(&new), tag::TagState::Automatic));
                    }
                    ObjectRef::Wire(_) | ObjectRef::Page(_) | ObjectRef::Project | ObjectRef::Standard => {}
                }
                rows.push(row_of(places, it, old, new, Mark::Change));
            }
        }
        in_use_after.insert(p.clone(), top);
    }
    // The mark of each prefix whose tags changed is the highest number now in use, in one project change.
    let before = doc.project().clone();
    let mut after = before.clone();
    for p in changed_prefixes {
        let mark = in_use_after.get(&p).copied().unwrap_or(0);
        // Always written, also when the number is the stored one: the reset carries the mark it replaces and a newer
        // generation ([`crate::HighMark`]).
        let generation = before.numbering_high.iter().find(|(k, _)| k.as_str() == p).map_or(0, |(_, m)| m.generation).saturating_add(1);
        let was = high.get(&p).copied().unwrap_or(0);
        let Ok(key) = crate::naming::text::Text::new(&p) else { continue };
        after.numbering_high.insert(key, crate::HighMark { mark, was, generation });
    }
    if after != before {
        ops.push(Op::ModifyProject { before, after });
    }
}

/// Number each strip's terminals in drawing order (module docs).
fn plan_terminal_blocks(
    doc: &Document, req: &Request, places: &mut Places<'_>, pages: Option<&BTreeSet<PageId>>, rows: &mut Vec<Row>, ops: &mut Vec<Op>,
) {
    let start = req.start.unwrap_or(1);
    for strip in &req.strips {
        let Some(comp) = doc.devices.get(strip) else { continue };
        let tag = comp.tag().unwrap_or("?").to_string();
        // Each terminal once, anchored at the symbol that shows it.
        let mut seen: BTreeSet<ConnectionPointId> = BTreeSet::new();
        let mut list: Vec<(ConnectionPointId, PageId, Pt, Order)> = Vec::new();
        for (_, r) in doc.representations_of(Subject::Device(*strip)) {
            let Some(at) = places.rep_point(r) else { continue };
            let shown: Vec<ConnectionPointId> = if r.connection_points.is_empty() {
                let keys: BTreeSet<&crate::geometry::point::PointKey> =
                    match doc.items.get(r.items.first().unwrap_or(&crate::naming::id::ItemId(0))).map(|i| &i.kind) {
                        Some(ItemKind::Symbol(s)) => {
                            doc.definitions.get(&s.definition).map(|d| d.connection_points.iter().map(|t| &t.key).collect()).unwrap_or_default()
                        }
                        _ => BTreeSet::new(),
                    };
                // One terminal per definition key, as the symbol shows it: a
                // terminal no other symbol shows first (a joined terminal's key can equal the
                // definition key), else the first.
                let mut shown = Vec::new();
                for k in keys {
                    let mut with_key = doc.connection_points_of(*strip).filter(|(_, t)| t.key.as_ref() == Some(k)).map(|(t, _)| t);
                    let first = with_key.next();
                    let free = first.into_iter().chain(with_key).find(|t| doc.representations_showing(*t).next().is_none());
                    if let Some(t) = free.or(first) {
                        shown.push(t);
                    }
                }
                shown
            } else {
                r.connection_points.keys().copied().collect()
            };
            let o = places.order(r.page, at);
            for t in shown {
                if seen.insert(t) {
                    list.push((t, r.page, at, o));
                }
            }
        }
        // Page and folder scopes: a strip with a terminal on those pages, numbered whole.
        if let Some(ps) = pages
            && !list.iter().any(|(_, p, _, _)| ps.contains(p))
        {
            continue;
        }
        list.sort_by(|a, b| a.3.cmp(&b.3).then(a.0.cmp(&b.0)));
        // The caller's position groups; a terminal in none is a group of its own.
        let groups: Vec<Vec<ConnectionPointId>> = req.positions.get(strip).cloned().unwrap_or_default();
        let group_of: BTreeMap<ConnectionPointId, usize> = groups.iter().enumerate().flat_map(|(i, g)| g.iter().map(move |t| (*t, i))).collect();
        let mut done: BTreeSet<usize> = BTreeSet::new();
        let anchors = list.into_iter().filter(|(t, _, _, _)| match group_of.get(t) {
            Some(g) => done.insert(*g),
            None => true,
        });
        for (n, (t, page, at, order)) in (start..).zip(anchors.collect::<Vec<_>>()) {
            let Some(term) = doc.connection_points.get(&t) else { continue };
            let old_label = term.label.as_ref().map(ToString::to_string).unwrap_or_default();
            let Ok(new_label) = crate::document::doc::device::PointLabel::new(&n.to_string()) else { continue };
            let members: Vec<ConnectionPointId> = match group_of.get(&t).and_then(|g| groups.get(*g)) {
                Some(g) => g.clone(),
                None => vec![t],
            };
            let changes = members.iter().any(|m| doc.connection_points.get(m).is_some_and(|x| x.label.as_ref() != Some(&new_label)));
            let mark = if changes { Mark::Change } else { Mark::Same };
            for m in &members {
                let Some(x) = doc.connection_points.get(m) else { continue };
                if x.label.as_ref() == Some(&new_label) {
                    continue;
                }
                let mut after = x.clone();
                after.label = Some(new_label.clone());
                ops.push(Op::RemoveConnectionPoint { id: *m, connection_point: x.clone() });
                ops.push(Op::AddConnectionPoint { id: *m, connection_point: after });
            }
            rows.push(Row {
                object: ObjectRef::Device(*strip),
                kind: Kind::TerminalBlocks,
                old: format!("{tag}:{old_label}"),
                new: format!("{tag}:{new_label}"),
                at: places.text(page, at),
                page: Some(page),
                point: Some(at),
                mark,
                connection_point: Some(t),
                order,
            });
        }
    }
}

fn row_of(places: &mut Places<'_>, it: &Tagged, old: String, new: String, mark: Mark) -> Row {
    let (page, point, order) = match it.anchor {
        Some((pg, at, o)) => (Some(pg), Some(at), o),
        None => (None, None, Order { none: true, ..Order::default() }),
    };
    let at = match (page, point) {
        (Some(pg), Some(p)) => places.text(pg, p),
        _ => String::new(),
    };
    Row { object: it.object, kind: it.kind, old, new, at, page, point, mark, connection_point: None, order }
}

/// [`plan_wires`] for clear and renumber: planned on a copy of `doc` with every wire number taken off, then read back
/// as ops from `doc` (one `ModifyWire` per wire whose number changes) and rows whose old number is the one `doc` shows.
fn plan_wires_cleared(doc: &Document, req: &Request, pages: Option<&BTreeSet<PageId>>, rows: &mut Vec<Row>, ops: &mut Vec<Op>) {
    let mut scratch = doc.clone();
    for (id, w) in doc.wires.iter().filter(|(_, w)| w.number.is_some()) {
        let mut after = w.clone();
        after.number = None;
        // A wire of this document holds the recorded state: the op applies.
        let _ = Op::ModifyWire { id: *id, before: w.clone(), after }.apply_unsettled(&mut scratch, false);
    }
    crate::document::op::settle(&mut scratch);
    let all = Request { scope: Scope::All, clear_fixed: false, ..req.clone() };
    let (mut planned_rows, mut planned_ops) = (Vec::new(), Vec::new());
    plan_wires(&scratch, &all, &mut Places::new(&scratch), pages, &mut planned_rows, &mut planned_ops);
    for op in planned_ops {
        let _ = op.apply_unsettled(&mut scratch, false);
    }
    ops.extend(doc.wires.iter().filter_map(|(id, before)| {
        let after = scratch.wires.get(id)?;
        (after.number != before.number).then(|| Op::ModifyWire { id: *id, before: before.clone(), after: after.clone() })
    }));
    for mut r in planned_rows {
        let ObjectRef::Wire(w) = r.object else { continue };
        let before = doc.wires.get(&w);
        r.old = before.and_then(|x| x.number_text()).map_or_else(|| "?".into(), str::to_string);
        let fixed = before.is_some_and(|x| x.number_fixed());
        r.mark = if r.old != r.new || fixed { Mark::Change } else { Mark::Same };
        rows.push(r);
    }
}

fn plan_wires(doc: &Document, req: &Request, places: &mut Places<'_>, pages: Option<&BTreeSet<PageId>>, rows: &mut Vec<Row>, ops: &mut Vec<Op>) {
    let conn = doc.connectivity();
    let fresh = !matches!(req.scope, Scope::Provisional);
    // Each numbering group (a net, or one wire numbering per conductor: wiring::units) is a row.
    type Unit<'a> = (NetKey, std::borrow::Cow<'a, NetData>, Option<(PageId, Pt, Order)>);
    let mut chosen: Vec<Unit<'_>> = Vec::new();
    let mut fixed_rows: Vec<Unit<'_>> = Vec::new();
    let mut kept: Vec<std::borrow::Cow<'_, NetData>> = Vec::new();
    let selected: Option<BTreeSet<NetKey>> = match &req.scope {
        Scope::Selection { conductors, .. } => Some(conductors.iter().filter_map(|c| conn.net_of_conductor(*c)).collect()),
        _ => None,
    };
    let per_wire = doc.settings.wiring.number_by == wiring::NumberBy::Conductor;
    for (id, whole) in conn.nets() {
        if whole.wires.is_empty() {
            continue;
        }
        for net in wiring::units(doc, whole) {
            let unnumbered = net.numbers.is_empty() || net.wires.iter().any(|c| wiring::unnumbered(doc, *c));
            let mut anchor = None;
            let in_scope = match &req.scope {
                Scope::All => true,
                Scope::Selection { conductors, .. } => {
                    selected.as_ref().is_some_and(|s| s.contains(&id)) && (!per_wire || net.wires.iter().any(|w| conductors.contains(w)))
                }
                Scope::Prefix(p) => {
                    let pot = wiring::net_potential(doc, &net);
                    pot.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(p.trim())) || pot.prefix.eq_ignore_ascii_case(p.trim())
                }
                Scope::Folder(_) | Scope::Pages(_) => {
                    anchor = places.net_anchor(&net);
                    anchor.as_ref().is_some_and(|(pg, _, _)| pages.is_some_and(|s| s.contains(pg)))
                }
                Scope::Provisional => unnumbered,
            };
            let asked = req.only.as_ref().is_none_or(|only| net.wires.iter().any(|w| only.contains(w)));
            if !in_scope || !asked {
                kept.push(net);
                continue;
            }
            if anchor.is_none() {
                anchor = places.net_anchor(&net);
            }
            if net.fixed.is_empty() {
                chosen.push((id, net, anchor));
            } else {
                kept.push(net.clone());
                fixed_rows.push((id, net, anchor));
            }
        }
    }
    // Potential first (in the potentials table's order, none last), then the page and the place on it
    // (`wiring.number_order`).
    let rows_first = wiring::Numbering::of(doc).order == wiring::NumberOrder::Rows;
    let key = |a: &Option<(PageId, Pt, Order)>| a.map_or(Order { none: true, ..Order::default() }, |x| x.2);
    let pots = &doc.settings.wiring.potentials;
    let pot_rank = |net: &NetData| {
        let name = wiring::net_potential(doc, net).name;
        name.and_then(|n| pots.iter().position(|p| p.name.as_str() == n)).unwrap_or(usize::MAX)
    };
    chosen.sort_by_cached_key(|u| (pot_rank(&u.1), PlaceKey { order: key(&u.2), rows_first }, wiring::first_wire(doc, &u.1)));
    let row = |places: &mut Places<'_>, net: &NetData, anchor: Option<(PageId, Pt, Order)>, old: String, new: String, mark: Mark| {
        let (page, point, order) = match anchor {
            Some((pg, at, o)) => (Some(pg), Some(at), o),
            None => (None, None, Order { none: true, ..Order::default() }),
        };
        let at = match (page, point) {
            (Some(pg), Some(p)) => places.text(pg, p),
            _ => String::new(),
        };
        let object = ObjectRef::Wire(wiring::first_wire(doc, net).unwrap_or(WireId(0)));
        Row { object, kind: Kind::Wires, old, new, at, page, point, mark, connection_point: None, order }
    };
    for (_, net, anchor) in fixed_rows {
        let n = wiring::net_number(doc, &net).unwrap_or_else(|| "?".into());
        rows.push(row(places, &net, anchor, n.clone(), n, Mark::Fixed));
    }
    let digits = req.digits.map(usize::from);
    let mut out_rows = Vec::new();
    if fresh {
        // Taken: every number of a net not renumbered, per sequence scope.
        let mut taken: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
        for net in &kept {
            for n in net.numbers.keys().chain(net.fixed.keys()) {
                if let Some((p, s)) = split_number(n) {
                    taken.entry(p.to_string()).or_default().insert(s);
                }
            }
        }
        let start = req.start.unwrap_or(1);
        let mut next: BTreeMap<String, u64> = BTreeMap::new();
        for (_, net, anchor) in chosen {
            let pot = wiring::net_potential(doc, &net);
            let number = if pot.numbered {
                let sc = wiring::scope_of(doc, &net, &pot);
                let slot = next.entry(sc.clone()).or_insert(start);
                let mut tries = 0;
                while taken.get(&sc).is_some_and(|s| s.contains(slot)) && tries < MAX_SKIPS {
                    *slot = slot.saturating_add(1);
                    tries += 1;
                }
                let n = *slot;
                *slot = slot.saturating_add(1);
                wiring::format_digits(doc, &sc, n, digits)
            } else {
                pot.prefix.clone()
            };
            out_rows.push((net, anchor, number));
        }
    } else {
        let mut alloc = wiring::Allocator::default();
        for (id, net, anchor) in chosen {
            let pot = wiring::net_potential(doc, &net);
            let number = if !pot.numbered {
                pot.prefix.clone()
            } else if let Some(w) = wiring::kept_number(doc, id, &net) {
                w
            } else {
                alloc.next(doc, &net, &pot)
            };
            out_rows.push((net, anchor, number));
        }
    }
    for (net, anchor, number) in out_rows {
        let old = wiring::net_number(doc, &net);
        let w = wiring::write_ops(doc, &net, &number, false);
        let shown_old = old.clone().unwrap_or_else(|| "?".into());
        if w.is_empty() {
            rows.push(row(places, &net, anchor, shown_old.clone(), shown_old, Mark::Same));
        } else {
            ops.extend(w);
            rows.push(row(places, &net, anchor, shown_old, number, Mark::Change));
        }
    }
}

/// The page rows of `plan` lie on, for the pages that redraw (callers' update maps).
pub fn pages_of(plan: &Plan) -> BTreeSet<PageId> {
    plan.rows.iter().filter(|r| r.mark == Mark::Change).filter_map(|r| r.page).collect()
}

/// `object`'s ID as a number, for stable ordering in callers.
pub fn object_id(o: ObjectRef) -> u128 {
    object_hex(o)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::geometry::geom::Placement;
    use crate::naming::id::{DefinitionId, ItemId, LayerId, RepresentationId};
    use crate::{Device, Form, Item, Page, Style, SymbolInstance};

    /// Three pages; each device a symbol at (x, y) on its page.
    fn fixture(devs: &[(u128, &str, usize, f64, f64, bool)]) -> Document {
        let mut d = Document::default();
        for i in 0..3u128 {
            let p = PageId(1000 + i);
            d.pages.insert(p, Page::titled(format!("P{i}")).unwrap());
            d.page_order.push(p);
        }
        let style = Style { layer: LayerId(1), color: crate::Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
        for (id, t, page, x, y, fixed) in devs {
            // A test tag typed `-K?3` is provisional, stored bare.
            let (text, state) = match t.split_once('?') {
                Some((a, b)) => (format!("{a}{b}"), tag::TagState::Provisional),
                None if *fixed => (t.to_string(), tag::TagState::Fixed),
                None => (t.to_string(), tag::TagState::Automatic),
            };
            let c = Device::default().with_tag(Some(&text), state);
            d.devices.insert(DeviceId(*id), c);
            let item = ItemId(5000 + id);
            let pg = d.page_order[*page];
            d.items.insert(
                item,
                Item::new(
                    pg,
                    style.clone(),
                    ItemKind::Symbol(SymbolInstance {
                        definition: DefinitionId(9),
                        placement: Placement { origin: Pt::new(*x, *y), rotation: crate::geometry::units::Radians(0.0), mirror: false, scale: 1.0 },
                    }),
                ),
            );
            d.representations.insert(
                RepresentationId(7000 + id),
                Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Device(DeviceId(*id)),
                    page: pg,
                    form: Form::Symbol,
                    role: crate::Role::Part(crate::PartRole::Other),
                    items: vec![item],
                    connection_points: BTreeMap::new(),
                    locked: false,
                },
            );
        }
        d.rebuild_index();
        d
    }

    fn req(scope: Scope) -> Request {
        Request {
            kinds: [Kind::Devices].into_iter().collect(),
            scope,
            start: None,
            digits: None,
            strips: BTreeSet::new(),
            positions: BTreeMap::new(),
            clear_fixed: false,
            only: None,
        }
    }

    fn after(d: &Document, p: &Plan) -> BTreeMap<u128, String> {
        let mut x = d.clone();
        for op in &p.ops {
            op.apply(&mut x).unwrap();
        }
        x.devices.iter().filter_map(|(id, c)| c.tag().map(|t| (id.0, t.to_string()))).collect()
    }

    #[test]
    fn devices_all_in_drawing_order_around_fixed() {
        // Page 0: -K07 at column A (x 50), -K01 at column C (x 150); page 1: -K03 fixed, -K02.
        let d = fixture(&[
            (1, "-K07", 0, 50.0, 200.0, false),
            (2, "-K01", 0, 150.0, 200.0, false),
            (3, "-K03", 1, 50.0, 200.0, true),
            (4, "-K02", 1, 300.0, 100.0, false),
            (5, "-Q01", 1, 60.0, 100.0, false),
        ]);
        let p = plan(&d, &req(Scope::All), &HighWater::new()).unwrap();
        let t = after(&d, &p);
        assert_eq!(t[&1], "-K01");
        assert_eq!(t[&2], "-K02");
        assert_eq!(t[&3], "-K03");
        assert_eq!(t[&4], "-K04");
        assert_eq!(t[&5], "-Q01");
        assert_eq!(p.fixed(), 1);
        assert_eq!(p.changes(), 3);
        // The high-water reset for K, last.
        assert!(
            matches!(p.ops.last(), Some(Op::ModifyProject { after, .. }) if after.numbering_high.iter().any(|(p, m)| p.as_str() == "K" && m.mark == 4))
        );
        let mut high = HighWater::new();
        tag::note_ops(
            &mut high,
            &[Op::SetProperty { object: ObjectRef::Project, key: tag::TAG_KEY.into(), before: None, after: Some("-K07".into()) }],
        );
        tag::note_ops(&mut high, &p.ops);
        assert_eq!(high.get("K"), Some(&4));
    }

    #[test]
    fn scopes_change_only_their_items() {
        let d = fixture(&[(1, "-K07", 0, 50.0, 200.0, false), (2, "-K01", 2, 150.0, 200.0, false), (3, "-Q05", 1, 50.0, 200.0, false)]);
        let p = plan(&d, &req(Scope::Prefix("-Q".into())), &HighWater::new()).unwrap();
        let t = after(&d, &p);
        assert_eq!((t[&1].as_str(), t[&2].as_str(), t[&3].as_str()), ("-K07", "-K01", "-Q01"));
        let p = plan(&d, &req(Scope::Pages([d.page_order[0]].into_iter().collect())), &HighWater::new()).unwrap();
        let t = after(&d, &p);
        // -K01 (page 2) is out of scope: its number is taken, so -K07 becomes -K02.
        assert_eq!((t[&1].as_str(), t[&2].as_str()), ("-K02", "-K01"));
        let sel = Scope::Selection { devices: [DeviceId(2)].into_iter().collect(), cables: BTreeSet::new(), conductors: BTreeSet::new() };
        let p = plan(&d, &Request { start: Some(5), ..req(sel) }, &HighWater::new()).unwrap();
        let t = after(&d, &p);
        assert_eq!((t[&1].as_str(), t[&2].as_str()), ("-K07", "-K05"));
    }

    #[test]
    fn provisional_continue_after_highest() {
        let d = fixture(&[
            (1, "-K?2", 0, 150.0, 200.0, false),
            (2, "-K?1", 0, 50.0, 200.0, false),
            (3, "-K04", 1, 50.0, 200.0, false),
            (4, "-K1A", 1, 70.0, 200.0, false),
        ]);
        let mut high = HighWater::new();
        high.insert("K".into(), 6);
        let p = plan(&d, &req(Scope::Provisional), &high).unwrap();
        let t = after(&d, &p);
        assert_eq!((t[&2].as_str(), t[&1].as_str(), t[&3].as_str(), t[&4].as_str()), ("-K07", "-K08", "-K04", "-K1A"));
        let p = plan(&d, &req(Scope::All), &HighWater::new()).unwrap();
        assert!(p.rows.iter().any(|r| r.mark == Mark::Skipped(NOT_USUAL) && r.old == "-K1A"));
        assert_eq!(next_provisional(&d, "K"), "-K3");
        assert_eq!(next_provisional(&d, "W"), "-W1");
    }

    /// Finalise gives a provisional tag a real number and the state automatic; a fixed one
    /// is left as it is.
    #[test]
    fn finalise_turns_a_provisional_tag_into_an_automatic_one() {
        let mut d = fixture(&[(1, "-K?3", 0, 50.0, 200.0, false), (2, "-K05", 0, 150.0, 200.0, true)]);
        d.rebuild_index();
        assert!(d.devices[&DeviceId(1)].is_provisional());
        let p = plan(&d, &req(Scope::Provisional), &HighWater::new()).unwrap();
        for op in &p.ops {
            op.apply(&mut d).unwrap();
        }
        let (one, two) = (&d.devices[&DeviceId(1)], &d.devices[&DeviceId(2)]);
        assert_eq!(one.tag.state(), Some(tag::TagState::Automatic), "{one:?}");
        assert!(!one.tag().unwrap().contains('?') && one.tag().unwrap() != "-K3", "numbered after the used -K05: {:?}", one.tag());
        assert_eq!((two.tag(), two.tag.state()), (Some("-K05"), Some(tag::TagState::Fixed)));
    }

    #[test]
    fn hostile_requests_are_refused() {
        let d = fixture(&[]);
        for (start, digits) in [(Some(0), None), (Some(1_000_000_000_000), None), (None, Some(9)), (None, Some(0))] {
            assert!(plan(&d, &Request { start, digits, ..req(Scope::All) }, &HighWater::new()).is_err());
        }
        assert!(plan(&d, &req(Scope::Folder(FolderId(77))), &HighWater::new()).is_err());
    }

    #[test]
    fn swaps_are_plain_writes() {
        // -K02 drawn before -K01: an exchange, no placeholder.
        let d = fixture(&[(1, "-K02", 0, 50.0, 200.0, false), (2, "-K01", 0, 150.0, 200.0, false)]);
        let p = plan(&d, &req(Scope::All), &HighWater::new()).unwrap();
        let t = after(&d, &p);
        assert_eq!((t[&1].as_str(), t[&2].as_str()), ("-K01", "-K02"));
        assert_eq!(p.ops.iter().filter(|o| matches!(o, Op::ModifyDevice { .. })).count(), 2);
    }
}
