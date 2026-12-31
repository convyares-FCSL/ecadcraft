//! A PLC slot on the page: its **runs** (cells and the slot body of one
//! slot, abutting on one top line, in one rotation) and each run's derived **frame**: its sides
//! (with a **break mark** where the slot goes on elsewhere, and the channels there with their page and place), its bottom
//! edge, the **dividing lines** between its channels, the **name block** (tag, caption, manufacturer, part number, the user fields
//! that print), the
//! **type text**, and each channel's mark in the middle of its terminals. Nothing here is stored.
//!
//! # Semantics
//! - Runs are found per page from the page's representations of PLC cells and slot bodies, at
//!   rotation 0° (points on the top edge, the frame below) or 180° (points on the bottom edge, the
//!   frame above). Other rotations get no frame.
//! - Band depths: header and mark bands are geometry ([`crate::symbols::cells::HEADER_BAND`],
//!   [`crate::symbols::cells::MARK_BAND`]); the name band is at least [`crate::symbols::cells::NAME_BAND`] and
//!   grows with the name block's text styles, rounded up to 2.5 mm.
//! - A channel is one group: its cell's points, the terminals that serve it alone, and after the last channel a common
//!   serves, that common. A dividing line stands between two groups, never inside one.
//! - A relay output is drawn as a make contact between its two terminals; where outputs share a common, each contact
//!   hangs on one line from it.
//! - The parts are the cross-reference parts ([`crate::references::devices::table::Part`]) of the run's first
//!   representation, indexed from [`INDEX_BASE`]: derived, left out of an edit with other objects,
//!   an edit of one alone refused.
//!
//! Excludes: the cells' own graphics ([`crate::symbols`]) and texts ([`crate::plc::channel_texts`]).

use crate::checks::Fill;
use crate::language::{Language, Prints};
use ecad_model::geometry::units::{Degrees, Radians};
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{DeviceId, Document, PageId, Placement, Pt, RepresentationId, Subject};

use ecad_model::objects::slot_terminals::TerminalRole;

use crate::plc::node::{self, SlotKind};
use crate::plc::points::POINT_PITCH;
use crate::references::devices::table::{HAlign, Part, Shape, VAlign};
use crate::symbols::StarterKey;
use crate::symbols::cells::{CELL_TOP, HEADER_BAND, MARK_BAND, NAME_BAND, ROLE_AT, ROLE_H, TERMINAL_WIDTH};
pub(crate) mod marks;

use ecad_model::look::Look;
use ecad_model::look::TextKind;

/// Frame parts are indexed from here among their representation's parts (a cell or body has no
/// cross-reference parts of its own; the base keeps them apart regardless).
pub(crate) const INDEX_BASE: u32 = 1 << 20;
/// Most representations of one slot on one page that form runs (at most 256 channels).
const MAX_PER_CARD: usize = 512;
/// A break mark: how far it reaches out of the side and into it, and where on the side it starts and ends, mm.
const BREAK_REACH: f64 = 3.0;
const BREAK_FROM: f64 = 15.0;
const BREAK_TO: f64 = 21.0;
/// Gap between two abutting symbols' edges still counted as one run, mm.
const ABUT: f64 = 0.5;
/// Top lines this close are one line, mm (`text.run.align`).
const ALIGN: f64 = 1.0;
/// Two places this close along a line are one, mm.
const ONE_LINE: f64 = 0.01;
/// Between two texts of one row of the name band, mm.
const TEXT_GAP: f64 = 4.0;
/// Inset of the name block and type text from the frame's sides and bottom, mm.
const INSET_X: f64 = 2.0;
const INSET_Y: f64 = 1.0;
/// Between two lines of the name block, mm.
const LINE_GAP: f64 = 1.0;
/// The name band is a multiple of this, mm.
const BAND_STEP: f64 = 2.5;

/// How a slot's symbols stand on a page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    pub rotation: Radians,
    pub mirror: bool,
}

impl Stand {
    /// Its terminals on its top edge, the frame under them.
    pub const TOP: Stand = Stand { rotation: Radians(0.0), mirror: false };
    /// Its terminals on its bottom edge, the frame above them. The symbols are turned over, not turned round, so that the
    /// terminals read from left to right all the same.
    pub const BOTTOM: Stand = Stand { rotation: Radians(std::f64::consts::PI), mirror: true };

    pub fn of(pl: &Placement) -> Stand {
        Stand { rotation: pl.rotation, mirror: pl.mirror }
    }

    /// A symbol standing so with its own point `local` at `at`.
    pub fn place(self, local: Pt, at: Pt) -> Placement {
        let about = Placement { origin: Pt::new(0.0, 0.0), rotation: self.rotation, mirror: self.mirror, scale: 1.0 };
        let turned = about.apply(local);
        Placement { origin: Pt::new(at.x - turned.x, at.y - turned.y), ..about }
    }
}

/// `pl` turned over about the level line at `y`, left and right as they were.
pub(crate) fn turned_over(pl: Placement, y: f64) -> Placement {
    let (turn, half) = (std::f64::consts::TAU, std::f64::consts::PI);
    let rotation = (half - pl.rotation.0.rem_euclid(turn)).abs();
    Placement { origin: Pt::new(pl.origin.x, 2.0 * y - pl.origin.y), rotation: Radians(rotation), mirror: !pl.mirror, ..pl }
}

/// One symbol of a run.
#[derive(Debug, Clone, Copy)]
struct Piece {
    rep: RepresentationId,
    left: f64,
    right: f64,
    /// The line of its points, page y.
    top: f64,
    /// Its points lie from right to left.
    reversed: bool,
    draws: Draws,
}

/// What of a slot a piece draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Draws {
    /// The channel of this index, by this cell.
    Channel(u32, StarterKey),
    /// A supply, a common or a shield, at the piece's middle.
    Terminal(Serves),
    Body,
}

/// Which channels a terminal of its own serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Serves {
    /// One: it stands in that channel's group.
    One { common: bool },
    /// Several: it stands last in their group.
    Several { common: bool },
    /// The slot: a supply of the slot, after its channels.
    Slot,
}

impl Piece {
    fn is_terminal(&self) -> bool {
        matches!(self.draws, Draws::Terminal(_))
    }

    fn channel(&self) -> Option<u32> {
        match self.draws {
            Draws::Channel(i, _) => Some(i),
            Draws::Terminal(_) | Draws::Body => None,
        }
    }

    fn middle(&self) -> f64 {
        (self.left + self.right) / 2.0
    }

    /// Its first and its last point, page x.
    fn points(&self) -> (f64, f64) {
        match self.draws {
            Draws::Channel(..) => (self.left + POINT_PITCH / 2.0, self.right - POINT_PITCH / 2.0),
            Draws::Terminal(_) | Draws::Body => (self.middle(), self.middle()),
        }
    }
}

/// One channel of a run with the terminals that go with it.
#[derive(Debug, Clone, Copy)]
struct Channel {
    index: u32,
    rep: RepresentationId,
    cell: StarterKey,
    /// Its first and its last terminal, page x: its cell's points and those that serve it alone.
    first: f64,
    last: f64,
    /// The middle of its cell, page x, and whether the cell's points lie from right to left.
    cell_middle: f64,
    reversed: bool,
    /// Its own common, page x.
    common: Option<f64>,
}

impl Channel {
    fn middle(&self) -> f64 {
        (self.first + self.last) / 2.0
    }
}

/// One run: a slot's pieces in order along the top line, the frame growing in `dir` (−1 down, +1
/// up).
#[derive(Debug, Clone)]
pub struct Run {
    pub slot: DeviceId,
    pub dir: f64,
    pub top: f64,
    pub left: f64,
    pub right: f64,
    pub first_rep: RepresentationId,
    pub first: Option<u32>,
    pub last: Option<u32>,
    /// Its leftmost and rightmost pieces are cells (not the body), its terminals left out.
    pub left_cell: bool,
    pub right_cell: bool,
    /// Its pieces' spans along the top line but its terminals', left to right: (left, right, a cell rather than the body).
    pub spans: Vec<(f64, f64, bool)>,
    /// The dividing lines between its channels, page x.
    pub dividers: Vec<f64>,
    /// Its rightmost terminal's point, page x.
    pub last_terminal: Option<f64>,
    /// The symbols that make it, left to right.
    pub(crate) symbols: Vec<RepresentationId>,
    channels: Vec<Channel>,
    /// The commons several of its channels share.
    shared: Vec<Shared>,
}

/// A common several channels share.
#[derive(Debug, Clone)]
struct Shared {
    /// Its point, page x.
    at: f64,
    channels: Vec<u32>,
}

impl Run {
    /// The page it is on.
    fn page(&self, doc: &Document) -> Option<PageId> {
        doc.representations().get(&self.first_rep).map(|r| r.page)
    }

    /// How a piece stands to join it.
    pub(crate) fn stand(&self) -> Stand {
        if self.dir < 0.0 { Stand::TOP } else { Stand::BOTTOM }
    }

    /// The place of a further terminal at its right end, page x: one step of the grid after its last terminal or the last
    /// point of its last cell, or half a step clear of its body.
    pub(crate) fn next_point(&self) -> f64 {
        let cells = self.spans.last().map_or(f64::NEG_INFINITY, |s| s.1 + POINT_PITCH / 2.0);
        self.last_terminal.map_or(cells, |t| cells.max(t + POINT_PITCH))
    }
}

/// Whether the frame of slot `c` is drawn (`plc.frame.show`).
pub(crate) fn frame_shown(doc: &Document, c: DeviceId) -> bool {
    let at = ecad_model::registry::Scope { component: Some(c), ..ecad_model::registry::Scope::project() };
    ecad_model::registry::resolve(doc, &crate::defaults::plc::FRAME_SHOW, at).flag()
}

/// The piece of representation `r` of slot `c`, when it is a PLC cell or slot body at 0° or 180°.
fn piece(doc: &Document, c: DeviceId, rid: RepresentationId, r: &ecad_model::Representation) -> Option<(Piece, f64)> {
    let s = crate::devices::tags::rep_starter(doc, r)?;
    let (_, pl) = crate::devices::tags::rep_definition(doc, r)?;
    if !pl.origin.is_finite() || !pl.rotation.is_finite() {
        return None;
    }
    let deg = Degrees::from(pl.rotation).0.rem_euclid(360.0);
    let up = if deg.abs() < 0.5 || (deg - 360.0).abs() < 0.5 {
        false
    } else if (deg - 180.0).abs() < 0.5 {
        true
    } else {
        return None;
    };
    let (x0, x1, local_top, draws) = if s.kind == crate::symbols::Kind::SlotTerminal {
        (-TERMINAL_WIDTH / 2.0, TERMINAL_WIDTH / 2.0, CELL_TOP, Draws::Terminal(Serves::Slot))
    } else if let Some((w, _)) = crate::symbols::cells::cell_shape(s.key) {
        let i =
            crate::devices::merge::shown_connection_points(doc, c, r).iter().find_map(|(t, _)| crate::plc::channels::point_of(doc, *t)).map(|x| x.0);
        (-w / 2.0, w / 2.0, CELL_TOP, Draws::Channel(i?, s.key))
    } else {
        SlotKind::of_symbol(s)?;
        let def = s.definition().ok()?;
        // Its points' edge: the top one, else (a communication slot) the bottom one.
        let side = if def.connection_points.iter().any(|t| t.at.y > 0.0) { 1.0 } else { -1.0 };
        let on_edge = || def.connection_points.iter().filter(|t| t.at.y * side > 0.0);
        let lo = on_edge().map(|t| t.at.x).fold(f64::INFINITY, f64::min);
        let hi = on_edge().map(|t| t.at.x).fold(f64::NEG_INFINITY, f64::max);
        if !(lo.is_finite() && hi.is_finite()) {
            return None;
        }
        let y = on_edge().next().map_or(25.0 * side, |t| t.at.y);
        (lo - POINT_PITCH / 2.0, hi + POINT_PITCH / 2.0, y, Draws::Body)
    };
    // A body with its points on its bottom edge frames upwards, as a slot at 180° does.
    let up = if local_top < 0.0 { !up } else { up };
    let (a, b) = (pl.apply(Pt::new(x0, local_top)), pl.apply(Pt::new(x1, local_top)));
    let p = Piece { rep: rid, left: a.x.min(b.x), right: a.x.max(b.x), top: a.y, reversed: a.x > b.x, draws };
    Some((p, if up { 1.0 } else { -1.0 }))
}

/// The runs of every slot on `page`.
///
/// One run per slot, rotation and line: its pieces need not abut (a slot built in several steps, a channel not drawn
/// yet), unless another slot's piece lies on that line between them, where the run breaks.
pub fn runs_on_page(doc: &Document, page: PageId) -> Vec<Run> {
    runs(doc, page, |c| frame_shown(doc, c))
}

/// [`runs_on_page`] of the slots that are `wanted`.
fn runs(doc: &Document, page: PageId, wanted: impl Fn(DeviceId) -> bool) -> Vec<Run> {
    #[cfg(feature = "test-counts")]
    crate::dev::count(crate::dev::Counted::PageForSlots);
    let mut by_slot: BTreeMap<DeviceId, Vec<(Piece, f64)>> = BTreeMap::new();
    for (rid, r) in doc.representations_on(page) {
        let Subject::Device(c) = r.subject else { continue };
        let entry = by_slot.entry(c).or_default();
        if entry.len() >= MAX_PER_CARD {
            continue;
        }
        if let Some(p) = piece(doc, c, rid, r) {
            entry.push(p);
        }
    }
    // Every piece on the page, by slot, for the breaks.
    let all: Vec<(DeviceId, Piece)> = by_slot.iter().flat_map(|(c, ps)| ps.iter().map(move |(p, _)| (*c, *p))).collect();
    let mut out = Vec::new();
    for (slot, mut pieces) in by_slot {
        if pieces.is_empty() || !wanted(slot) {
            continue;
        }
        say_what_each_serves(doc, slot, &mut pieces);
        pieces.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.top.total_cmp(&b.0.top)).then(a.0.left.total_cmp(&b.0.left)));
        out.extend(group_runs(doc, slot, pieces, &all));
    }
    out
}

/// Slot `slot`'s `pieces` as runs: grouped by rotation and line, each group broken only where a piece of another slot
/// in `all` lies on that line between two of its pieces.
fn group_runs(doc: &Document, slot: DeviceId, pieces: Vec<(Piece, f64)>, all: &[(DeviceId, Piece)]) -> Vec<Run> {
    let mut groups: Vec<Vec<(Piece, f64)>> = Vec::new();
    for p in pieces {
        match groups.iter_mut().find(|g| g.first().is_some_and(|f| f.1 == p.1 && (f.0.top - p.0.top).abs() <= ALIGN)) {
            Some(g) => g.push(p),
            None => groups.push(vec![p]),
        }
    }
    let mut out = Vec::new();
    for mut g in groups {
        g.sort_by(|a, b| a.0.left.total_cmp(&b.0.left));
        let dir = g.first().map_or(-1.0, |p| p.1);
        let mut cur: Vec<Piece> = Vec::new();
        for (p, _) in g {
            if let Some(last) = cur.last() {
                let (from, to) = (last.right, p.left);
                let blocked = to - from > ABUT
                    && all.iter().any(|(c, q)| *c != slot && (q.top - p.top).abs() <= ALIGN && q.right > from + ABUT && q.left < to - ABUT);
                if blocked {
                    out.push(make_run(doc, slot, dir, &cur));
                    cur.clear();
                }
            }
            cur.push(p);
        }
        if !cur.is_empty() {
            out.push(make_run(doc, slot, dir, &cur));
        }
    }
    out
}

/// The point of the terminal `rep` draws.
fn terminal_of(doc: &Document, rep: RepresentationId) -> Option<ecad_model::ConnectionPointId> {
    doc.representations().get(&rep)?.connection_points.keys().next().copied()
}

/// Say of each terminal among `pieces` of slot `c` which channels it serves.
fn say_what_each_serves(doc: &Document, c: DeviceId, pieces: &mut [(Piece, f64)]) {
    if !pieces.iter().any(|(p, _)| p.is_terminal()) {
        return;
    }
    let count = node::channel_count(doc, c);
    let own: BTreeMap<&str, Serves> = crate::plc::terminals::own(doc, c)
        .into_iter()
        .map(|(x, served)| {
            let common = x.role == TerminalRole::Common;
            let serves = match served {
                _ if is_power(x.role, served, count) => Serves::Slot,
                [_] => Serves::One { common },
                [] => Serves::Slot,
                [..] => Serves::Several { common },
            };
            (x.name.as_str(), serves)
        })
        .collect();
    for (p, _) in pieces.iter_mut().filter(|(p, _)| p.is_terminal()) {
        let label = terminal_of(doc, p.rep).and_then(|t| doc.connection_points().get(&t)?.label.as_deref());
        if let Some(serves) = label.and_then(|l| own.get(l)) {
            p.draws = Draws::Terminal(*serves);
        }
    }
}

/// Whether a terminal for `role` that serves `served` of a slot's `count` channels is a supply of the slot: it stands after
/// the channels. A supply that feeds one channel of several goes with that channel.
pub(crate) fn is_power(role: TerminalRole, served: &[u16], count: u32) -> bool {
    match role {
        TerminalRole::SupplyIn => served.len() != 1 || count == 1,
        TerminalRole::Signal | TerminalRole::SupplyOut | TerminalRole::Common | TerminalRole::Shield => served.is_empty(),
    }
}

fn make_run(doc: &Document, slot: DeviceId, dir: f64, pieces: &[Piece]) -> Run {
    let first = pieces.iter().filter_map(Piece::channel).min();
    let last = pieces.iter().filter_map(Piece::channel).max();
    let apart = || pieces.iter().filter(|p| !p.is_terminal());
    let left = pieces.iter().map(|p| p.left).fold(f64::INFINITY, f64::min);
    let right = pieces.iter().map(|p| p.right).fold(f64::NEG_INFINITY, f64::max);
    let mut channels: Vec<Channel> = Vec::new();
    let mut shared = Vec::new();
    for p in pieces {
        match p.draws {
            Draws::Channel(index, cell) => {
                let (first, last) = p.points();
                channels.push(Channel { index, rep: p.rep, cell, first, last, cell_middle: p.middle(), reversed: p.reversed, common: None });
            }
            Draws::Terminal(Serves::One { common }) => {
                if let Some(c) = channels.last_mut() {
                    c.last = c.last.max(p.middle());
                    c.common = c.common.or(common.then_some(p.middle()));
                }
            }
            Draws::Terminal(Serves::Several { common: true }) => {
                let served = terminal_of(doc, p.rep).and_then(|t| crate::plc::terminals::serving(doc, slot, t)).unwrap_or_default();
                shared.push(Shared { at: p.middle(), channels: served.iter().map(|i| u32::from(*i)).collect() });
            }
            Draws::Terminal(_) | Draws::Body => {}
        }
    }
    Run {
        slot,
        dir,
        top: pieces.first().map_or(0.0, |p| p.top),
        left,
        right,
        first_rep: pieces.first().map_or(RepresentationId(0), |p| p.rep),
        first,
        last,
        left_cell: apart().next().is_some_and(|p| p.channel().is_some()),
        right_cell: apart().next_back().is_some_and(|p| p.channel().is_some()),
        spans: apart().map(|p| (p.left, p.right, p.channel().is_some())).collect(),
        dividers: dividers(pieces),
        symbols: pieces.iter().map(|p| p.rep).collect(),
        last_terminal: pieces.iter().filter(|p| p.is_terminal()).map(Piece::middle).max_by(f64::total_cmp),
        channels,
        shared,
    }
}

/// One dividing line before each channel of `pieces` but the first, after the terminals that go with the channel before it,
/// and one between the channels and the slot's supplies.
fn dividers(pieces: &[Piece]) -> Vec<f64> {
    let mut out = Vec::new();
    // The right side of the group before, while no line has closed it.
    let mut before: Option<f64> = None;
    for p in pieces {
        let starts_a_group = matches!(p.draws, Draws::Channel(..) | Draws::Body | Draws::Terminal(Serves::Slot));
        if starts_a_group && let Some(b) = before {
            out.push((b + p.left) / 2.0);
        }
        before = match p.draws {
            Draws::Channel(..) => Some(p.right),
            Draws::Terminal(Serves::One { .. } | Serves::Several { .. }) => before.map(|_| p.right),
            Draws::Terminal(Serves::Slot) | Draws::Body => None,
        };
    }
    out
}

/// The slot's words for its name block on `page` (none: before it is on one), top to bottom, with their text kinds.
fn name_block(doc: &Document, c: DeviceId, page: Option<PageId>, look: &dyn Look) -> Vec<(String, TextKind)> {
    let mut out = Vec::new();
    let at = ecad_model::look::TextTarget { component: Some(c), ..ecad_model::look::TextTarget::default() };
    if look.shown(doc, at, TextKind::Tag) != ecad_model::look::Shown::Off {
        out.push((crate::devices::tags::tag_printed_of(doc, c).unwrap_or_else(|| "(no tag)".into()), TextKind::PanelTag));
    }
    // A slot named by its slot number already says it (`-N01S02`): no caption repeats it.
    if crate::plc::slot_tag(doc, c).is_none()
        && let Some((caption, true)) = crate::plc::caption(doc, c)
    {
        out.push((caption, TextKind::ManufacturerPartNo));
    }
    let prop = |k: &str| doc.devices().get(&c).and_then(|x| x.get(k)).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    for k in ["manufacturer", "manufacturer_part_no"] {
        if let Some(v) = prop(k) {
            out.push((v, TextKind::ManufacturerPartNo));
        }
    }
    // Its user fields that print, as another device has them under its texts.
    if let Some(d) = doc.devices().get(&c).filter(|d| !d.user.is_empty()) {
        let shown = look.small_lines(doc, ecad_model::look::TextTarget { page, ..at }, true).user;
        let said = d.user.iter().filter(|(n, _)| shown.get(n.index()) == Some(&true));
        out.extend(said.map(|(_, v)| (v.to_string(), TextKind::ManufacturerPartNo)));
    }
    out
}

/// The type text: the slot's own description, else `DI 16`.
pub fn type_text(doc: &Document, c: DeviceId) -> String {
    let Some(ty) = crate::plc::slot_kind_of(doc, c) else { return String::new() };
    match crate::plc::overview::description(doc, c) {
        Some(d) => d,
        None if node::has_channels(doc, c) => node::type_words(doc, c),
        None => node::type_name_of(doc, c, ty),
    }
}

/// The name band's depth for a name block of these lines.
pub(crate) fn name_band(doc: &Document, lines: &[(String, TextKind)], m: &dyn Look) -> f64 {
    let h: f64 = lines.iter().map(|(_, k)| m.text_style(doc, *k).height).sum::<f64>() + LINE_GAP * lines.len().saturating_sub(1) as f64;
    let band = (h + 2.0 * INSET_Y).max(NAME_BAND);
    (band / BAND_STEP).ceil() * BAND_STEP
}

/// Every frame part on `page`, its texts measured with `m` (ecad-engine's
/// `parts_on_page` passes the canvas's fonts).
pub fn parts_on_page_measured(doc: &Document, page: PageId, m: &dyn Look) -> Vec<Part> {
    let mut out = Vec::new();
    let mut in_a_run: BTreeSet<RepresentationId> = BTreeSet::new();
    for run in runs(doc, page, |_| true) {
        in_a_run.extend(run.symbols.iter().copied());
        let mut shapes = if frame_shown(doc, run.slot) { frame_parts(doc, &run, m) } else { edge_parts(&run) };
        shapes.extend(run.dividers.iter().map(|x| {
            let depth = marks::divider_depth(doc, &run, *x, HEADER_BAND + MARK_BAND);
            Shape::Line(Pt::new(*x, run.top), Pt::new(*x, run.top + run.dir * depth))
        }));
        shapes.extend(marks::of_run(doc, &run));
        let part = |(k, shape)| Part { rep: run.first_rep, index: INDEX_BASE + k, shape, aci: None, row: None, bar: false, place: false };
        out.extend((0u32..).zip(shapes).map(part));
    }
    for (rid, r) in doc.representations_on(page) {
        if !in_a_run.contains(&rid) {
            lone_cell_parts(doc, rid, r, &mut out);
        }
        terminal_parts(doc, rid, r, &mut out);
    }
    elsewhere_parts(doc, page, &mut out);
    out
}

/// The parts of a cell's other terminals are indexed from here, after those of its slot's frame.
const BESIDE_BASE: u32 = INDEX_BASE + (1 << 16);
/// The height of those texts and from one line to the next, mm.
const BESIDE_H: f64 = 1.5;
const BESIDE_PITCH: f64 = 1.8;
/// How far they stand out of the mark band into the name band, so that three lines clear the wire's end, mm.
const BESIDE_OUT: f64 = 0.6;

/// From one of those texts to the next, mm.
const TERMINAL_TEXT_PITCH: f64 = 2.4;
/// Clear between a terminal's own line and the words beside it, mm.
const TERMINAL_TEXT_ASIDE: f64 = 2.0;
/// Where those texts start under the slot's edge, below the printed text, mm.
const TERMINAL_TEXT_FROM: f64 = 4.5;

/// What a slot terminal is for and the channels it serves, beside its point and read upwards: `common`, `0-3`.
fn terminal_parts(doc: &Document, rid: RepresentationId, r: &ecad_model::Representation, out: &mut Vec<Part>) {
    let Subject::Device(c) = r.subject else { return };
    let Some(point) = r.connection_points.keys().next().and_then(|t| doc.connection_points().get(t)) else { return };
    let Some(role) = point.key.as_ref().and_then(ecad_model::PointKey::slot) else { return };
    let Some((p, dir)) = piece(doc, c, rid, r).filter(|(p, _)| p.is_terminal()) else { return };
    let own = crate::plc::terminals::own(doc, c);
    let served = own.iter().find(|(x, _)| point.label.as_deref() == Some(x.name.as_str())).map(|(_, served)| *served).unwrap_or_default();
    let mut words = vec![Language::of(doc).say(crate::plc::terminals::role_words(role)).to_string()];
    if served.len() > 1 {
        words.push(crate::plc::terminals::served_words(doc, c, served));
    }
    let x = (p.left + p.right) / 2.0;
    for (k, value) in (0u32..).zip(words) {
        let at = Pt::new(x + TERMINAL_TEXT_ASIDE + BESIDE_H + f64::from(k) * TERMINAL_TEXT_PITCH, p.top + dir * TERMINAL_TEXT_FROM);
        // Its end is at the edge's side, whichever way the slot stands.
        let halign = if dir < 0.0 { HAlign::Right } else { HAlign::Left };
        let rotation = std::f64::consts::FRAC_PI_2;
        let shape = Shape::Text { kind: TextKind::PointLabel, at, value, height: BESIDE_H, halign, valign: VAlign::Bottom, rotation };
        out.push(Part { rep: rid, index: BESIDE_BASE.saturating_add(k), shape, aci: None, row: None, bar: false, place: false });
    }
}

/// On `page`, each slot's terminals drawn on another page or not yet: a line (`9 common 0-3 (11-B-2)`), once, in the cell of
/// the first channel it serves, at the foot of its mark band.
fn elsewhere_parts(doc: &Document, page: PageId, out: &mut Vec<Part>) {
    let mut cells: BTreeMap<DeviceId, BTreeMap<u32, (Piece, f64)>> = BTreeMap::new();
    for (rid, r) in doc.representations_on(page) {
        let Subject::Device(c) = r.subject else { continue };
        if crate::plc::terminals::of(doc, c).is_none() {
            continue;
        }
        if let Some((p, dir)) = piece(doc, c, rid, r)
            && let Some(i) = p.channel()
        {
            cells.entry(c).or_default().entry(i).or_insert((p, dir));
        }
    }
    let lang = Language::of(doc);
    for (c, cells) in cells {
        let points: BTreeMap<&str, ecad_model::ConnectionPointId> =
            doc.connection_points_of(c).filter_map(|(t, x)| Some((x.label.as_deref()?, t))).collect();
        let mut lines: BTreeMap<u32, Vec<String>> = BTreeMap::new();
        for (x, served) in crate::plc::terminals::own(doc, c) {
            let Some(i) = served.iter().map(|i| u32::from(*i)).find(|i| cells.contains_key(i)) else { continue };
            let mut line = format!("{} {}", x.name, lang.say(crate::plc::terminals::role_words(x.role)));
            if served.len() > 1 {
                line.push_str(&format!(" {}", crate::plc::terminals::served_words(doc, c, served)));
            }
            let mut shown = points.get(x.name.as_str()).map(|t| (*t, doc.representations_showing(*t)));
            if let Some((t, showing)) = &mut shown {
                let mut pages = showing.map(|(_, r)| r.page).peekable();
                let drawn = pages.peek().is_some();
                if pages.any(|p| p == page) {
                    continue;
                }
                if drawn {
                    line.push_str(&format!(" ({})", crate::plc::channels::drawn_words(doc, *t)));
                }
            }
            lines.entry(i).or_default().push(line);
        }
        for (i, mut lines) in lines {
            let Some((p, dir)) = cells.get(&i) else { continue };
            // The longest farthest from the wire's end.
            lines.sort_by_key(|t| std::cmp::Reverse(t.chars().count()));
            let foot = p.top + dir * (HEADER_BAND + MARK_BAND);
            for (k, value) in lines.into_iter().enumerate() {
                let from_foot = k as f64 * BESIDE_PITCH - BESIDE_OUT;
                let at = Pt::new(p.left + LINE_GAP, foot - dir * from_foot);
                let valign = if *dir < 0.0 { VAlign::Bottom } else { VAlign::Top };
                let shape = Shape::Text { kind: TextKind::PointLabel, at, value, height: BESIDE_H, halign: HAlign::Left, valign, rotation: 0.0 };
                let index = BESIDE_BASE.saturating_add(u32::try_from(k).unwrap_or(u32::MAX));
                out.push(Part { rep: p.rep, index, shape, aci: None, row: None, bar: false, place: false });
            }
        }
    }
}

/// A cell that makes no run (turned 90°) draws its own share of a slot: its edge through its points, an end line down the
/// header band at each side, its point names and its mark.
fn lone_cell_parts(doc: &Document, rid: RepresentationId, r: &ecad_model::Representation, out: &mut Vec<Part>) {
    let Subject::Device(c) = r.subject else { return };
    let Some(s) = crate::devices::tags::rep_starter(doc, r) else { return };
    let Some((w, _)) = crate::symbols::cells::cell_shape(s.key) else { return };
    if piece(doc, c, rid, r).is_some() {
        return;
    }
    let Some((_, pl)) = crate::devices::tags::rep_definition(doc, r) else { return };
    let (h, div) = (w / 2.0, CELL_TOP - HEADER_BAND);
    let lines = [((-h, CELL_TOP), (h, CELL_TOP)), ((-h, CELL_TOP), (-h, div)), ((h, CELL_TOP), (h, div))];
    let mut shapes: Vec<Shape> = lines.iter().map(|(a, b)| Shape::Line(pl.apply(Pt::new(a.0, a.1)), pl.apply(Pt::new(b.0, b.1)))).collect();
    shapes.extend(marks::lines_of(&crate::symbols::cells::mark(s.key), |p| pl.apply(p)));
    shapes.extend(marks::roles_of(s.key).map(|(name, x)| Shape::Text {
        kind: TextKind::PointLabel,
        at: pl.apply(Pt::new(x + ROLE_AT.0, CELL_TOP - ROLE_AT.1)),
        value: name.to_string(),
        height: ROLE_H,
        halign: HAlign::Left,
        valign: VAlign::Bottom,
        rotation: pl.rotation.0,
    }));
    for (k, shape) in (0u32..).zip(shapes) {
        out.push(Part { rep: rid, index: INDEX_BASE + k, shape, aci: None, row: None, bar: false, place: false });
    }
}

/// The edge of a run whose frame is hidden, and its two ends down the header band.
fn edge_parts(run: &Run) -> Vec<Shape> {
    let deep = run.top + run.dir * HEADER_BAND;
    let p = Pt::new;
    vec![
        Shape::Line(p(run.left, run.top), p(run.right, run.top)),
        Shape::Line(p(run.left, run.top), p(run.left, deep)),
        Shape::Line(p(run.right, run.top), p(run.right, deep)),
    ]
}

/// Which end of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Left,
    Right,
}

/// Where the channels of a slot go on past an end of a run: those nearest to it that are drawn together, by the numbers
/// shown, with the page and place of the first of them (`channels 4-7: 12-C1`).
fn goes_on(doc: &Document, run: &Run, end: End) -> Option<String> {
    let points = crate::plc::channels::points(doc, run.slot);
    let page_of = |i: u32| {
        let (_, t, _) = points.get(&i)?.first()?;
        doc.representations_showing(*t).next().map(|(_, r)| r.page)
    };
    let edge = if end == End::Left { run.first? } else { run.last? };
    let next = match end {
        End::Left => points.range(..edge).next_back(),
        End::Right => points.range(edge.saturating_add(1)..).next(),
    };
    let (from, page) = (*next?.0, page_of(*next?.0)?);
    let mut to = from;
    loop {
        let after = if end == End::Left { to.checked_sub(1) } else { to.checked_add(1) };
        match after.filter(|i| page_of(*i) == Some(page)) {
            Some(i) => to = i,
            None => break,
        }
    }
    let (low, high) = (from.min(to), from.max(to));
    let (_, t, _) = points.get(&low)?.first()?;
    let first = crate::plc::channels::first_number(doc, run.slot);
    let place = Fill::own(crate::plc::channels::drawn_words(doc, *t));
    let said = if low == high {
        crate::checks::Sentence::new("channel {channel}: {place}").with("channel", low + first)
    } else {
        crate::checks::Sentence::new("channels {from}-{to}: {place}").with("from", low + first).with("to", high + first)
    };
    Some(Language::of(doc).said(&said.with("place", place)))
}

/// What slot `c` says of the supplies the rail feeds it, a line each: `24V supply: -N01S01 11-C1`.
fn rail_words(doc: &Document, c: DeviceId) -> Vec<String> {
    let lang = Language::of(doc);
    let line = |(group, from): (&ecad_model::objects::slot_terminals::GroupName, Option<DeviceId>)| {
        let group = Fill::own(group.to_string());
        let Some(from) = from else {
            return lang.said(&crate::checks::Sentence::new("{group} supply: through the rail").with("group", group));
        };
        let place = crate::plc::overview::first_place(doc, from).0.unwrap_or_default();
        let slot = format!("{} {place}", crate::devices::tags::tag_words(doc, from));
        lang.said(&crate::checks::Sentence::new("{group} supply: {slot}").with("group", group).with("slot", Fill::own(slot.trim_end().to_string())))
    };
    crate::plc::rail::feeds(doc, c).into_iter().map(line).collect()
}

/// A side of the frame from its edge to its bottom, with a break mark in it where the slot goes on.
fn side_parts(run: &Run, x: f64, bottom: f64, broken: bool) -> Vec<Shape> {
    let at = |x: f64, depth: f64| Pt::new(x, run.top + run.dir * depth);
    let mut points = vec![at(x, 0.0)];
    if broken {
        let third = (BREAK_TO - BREAK_FROM) / 3.0;
        points.extend([at(x, BREAK_FROM), at(x - BREAK_REACH, BREAK_FROM + third), at(x + BREAK_REACH, BREAK_TO - third), at(x, BREAK_TO)]);
    }
    points.push(Pt::new(x, bottom));
    points.windows(2).filter_map(|w| Some(Shape::Line(*w.first()?, *w.get(1)?))).collect()
}

/// The frame of `run`: its edge, its sides and bottom, and the texts in its name band.
fn frame_parts(doc: &Document, run: &Run, m: &dyn Look) -> Vec<Shape> {
    let c = run.slot;
    if crate::plc::slot_kind_of(doc, c).is_none() {
        return Vec::new();
    }
    let n = node::channel_count(doc, c);
    let lines = name_block(doc, c, run.page(doc), m);
    let small = TextKind::ManufacturerPartNo;
    let small_h = m.text_style(doc, small).height;
    let width = |kind: TextKind, t: &str| m.text_width(doc, kind, t);
    // At each end, whether channels are left out there, and where they are.
    let (breaks_left, breaks_right) = (run.first.is_some_and(|f| f > 0), run.last.is_some_and(|x| x.saturating_add(1) < n));
    let before = if breaks_left { goes_on(doc, run, End::Left) } else { None };
    let after = if breaks_right { goes_on(doc, run, End::Right) } else { None };
    // At the right, from the frame's bottom: the channels further on and the type in one row, then the supplies of the rail.
    let mut right = vec![[after, Some(type_text(doc, c)).filter(|t| !t.is_empty())].into_iter().flatten().collect::<Vec<_>>().join("   ")];
    right.extend(rail_words(doc, c));
    let bottom = run.top + run.dir * band_depth(doc, &lines, right.len(), m);
    // Wide enough for its texts: the block at the left with the channels before it beside its first line.
    let first_w = lines.first().map_or(0.0, |(t, k)| width(*k, t));
    let left_w = lines.iter().map(|(t, k)| width(*k, t)).fold(before.as_ref().map_or(0.0, |t| first_w + TEXT_GAP + width(small, t)), f64::max);
    let right_w = right.iter().map(|t| width(small, t)).fold(0.0, f64::max);
    let (l, r) = (run.left, run.right.max(run.left + left_w + right_w + 3.0 * INSET_X));
    // The top edge: one line from end to end in the frame's weight, through the cells, the gaps and the body (whose
    // own thinner edge lies under it), so the slot's edge prints unbroken at any pitch.
    let mut out = vec![Shape::Line(Pt::new(l, run.top), Pt::new(r, run.top))];
    out.extend(side_parts(run, l, bottom, breaks_left));
    out.extend(side_parts(run, r, bottom, breaks_right));
    out.push(Shape::Line(Pt::new(l, bottom), Pt::new(r, bottom)));
    let text = |kind: TextKind, at: Pt, value: String, height: f64, halign: HAlign, valign: VAlign| Shape::Text {
        kind,
        at,
        value,
        height,
        halign,
        valign,
        rotation: 0.0,
    };
    // Upright, whichever way the slot stands: read downwards, from the frame's bottom up or from its top down.
    let (valign, up) = if run.dir < 0.0 { (VAlign::Bottom, 1.0) } else { (VAlign::Top, -1.0) };
    let start = bottom + up * INSET_Y;
    let block: Vec<&(String, TextKind)> = if run.dir < 0.0 { lines.iter().rev().collect() } else { lines.iter().collect() };
    let mut y = start;
    for (t, kind) in block {
        let h = m.text_style(doc, *kind).height;
        out.push(text(*kind, Pt::new(l + INSET_X, y), t.clone(), h, HAlign::Left, valign));
        if let Some(b) = before.as_ref().filter(|_| lines.first().is_some_and(|f| f.0 == *t && f.1 == *kind)) {
            out.push(text(small, Pt::new(l + INSET_X + first_w + TEXT_GAP, y), b.clone(), small_h, HAlign::Left, valign));
        }
        y += up * (h + LINE_GAP);
    }
    if let Some(b) = before.filter(|_| lines.is_empty()) {
        out.push(text(small, Pt::new(l + INSET_X, start), b, small_h, HAlign::Left, valign));
    }
    for (k, t) in right.into_iter().enumerate().filter(|(_, t)| !t.is_empty()) {
        out.push(text(small, Pt::new(r - INSET_X, start + up * k as f64 * (small_h + LINE_GAP)), t, small_h, HAlign::Right, valign));
    }
    out
}

/// How deep a frame is under its edge, with these lines of name block at its left and `right` lines of text at its right.
fn band_depth(doc: &Document, lines: &[(String, TextKind)], right: usize, m: &dyn Look) -> f64 {
    let small = vec![(String::new(), TextKind::ManufacturerPartNo); right];
    HEADER_BAND + MARK_BAND + name_band(doc, lines, m).max(name_band(doc, &small, m))
}

/// The refusal of an edit of a frame part alone.
pub const FRAME_DERIVED: &str = "The slot's frame is derived; move the slot's cells instead.";

/// Whether representation `rid` is a PLC cell or slot body (so a derived part mapped to it is a
/// slot frame's: a cell or body has no cross-reference parts of its own).
pub fn is_frame_rep(doc: &Document, rid: RepresentationId) -> bool {
    let Some(s) = doc.representations().get(&rid).and_then(|r| crate::devices::tags::rep_starter(doc, r)) else { return false };
    crate::symbols::cells::cell_shape(s.key).is_some() || SlotKind::of_symbol(s).is_some()
}

/// Whether representation `r` (id `rid`) of `c` is in a framed run that is drawn: its own tag
/// block and caption are then the frame's name block. A
/// cell or body that makes no run (turned 90°, a cell whose channel cannot be read) keeps its
/// ordinary tag block.
pub fn framed(doc: &Document, c: DeviceId, rid: RepresentationId, r: &ecad_model::Representation) -> bool {
    frame_shown(doc, c) && piece(doc, c, rid, r).is_some()
}

// ---------------------------------------------------------------- Checks

/// The runs of slot `c` on `page` (another slot's pieces on the page can break them: [`runs_on_page`]).
pub fn runs_of_slot(doc: &Document, c: DeviceId, page: PageId) -> Vec<Run> {
    if !frame_shown(doc, c) {
        return Vec::new();
    }
    runs_on_page(doc, page).into_iter().filter(|r| r.slot == c).collect()
}

/// The runs of the slots on each page, worked out once for a page: finding one slot's takes going through all that the
/// page shows.
#[derive(Default)]
pub(crate) struct PageRuns {
    pages: BTreeMap<PageId, BTreeMap<DeviceId, Vec<Run>>>,
}

impl PageRuns {
    /// The runs of slot `c` on `page`, as [`runs_of_slot`] gives them.
    fn of(&mut self, doc: &Document, c: DeviceId, page: PageId) -> &[Run] {
        let slots = self.pages.entry(page).or_insert_with(|| {
            let mut slots: BTreeMap<DeviceId, Vec<Run>> = BTreeMap::new();
            for run in runs_on_page(doc, page) {
                slots.entry(run.slot).or_default().push(run);
            }
            slots
        });
        slots.get(&c).map(Vec::as_slice).unwrap_or_default()
    }
}

/// The runs of slot `c` on `page`, its frame drawn or not, each with its frame's rectangle.
pub(crate) fn runs_with_frames(doc: &Document, c: DeviceId, page: PageId, m: &dyn Look) -> Vec<(Run, FrameRect)> {
    runs(doc, page, |x| x == c)
        .into_iter()
        .map(|r| {
            let rect = frame_rect(doc, &r, m);
            (r, rect)
        })
        .collect()
}

/// A frame's rectangle: x from, x to, y low, y high.
pub(crate) type FrameRect = (f64, f64, f64, f64);

/// Whether the line through `points` passes well inside one of `frames`, past the edge it lands on: nine places along each leg
/// are asked, so a straight drop through a frame counts.
pub(crate) fn crosses(points: &[Pt], frames: &[FrameRect]) -> bool {
    let within = |q: Pt| frames.iter().any(|(x0, x1, y0, y1)| q.x > *x0 + 0.5 && q.x < *x1 - 0.5 && q.y > *y0 + 0.5 && q.y < *y1 - 0.5);
    points.windows(2).take(1024).any(|s| match (s.first(), s.get(1)) {
        (Some(a), Some(b)) => (1..10).any(|k| {
            let f = f64::from(k) / 10.0;
            within(Pt::new(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f))
        }),
        _ => false,
    })
}

/// How deep the frame of slot `c` is, from its terminals' edge, before it is on a page.
pub fn frame_depth(doc: &Document, c: DeviceId, m: &dyn Look) -> f64 {
    depth_on(doc, c, None, m)
}

/// How deep the frame of slot `c` is on `page`.
fn depth_on(doc: &Document, c: DeviceId, page: Option<PageId>, m: &dyn Look) -> f64 {
    band_depth(doc, &name_block(doc, c, page, m), 1 + crate::plc::rail::feeds(doc, c).len(), m)
}

/// The frame's rectangle of `run`, at the project's text styles.
fn frame_rect(doc: &Document, run: &Run, m: &dyn Look) -> FrameRect {
    let depth = depth_on(doc, run.slot, run.page(doc), m);
    let bottom = run.top + run.dir * depth;
    (run.left, run.right, run.top.min(bottom), run.top.max(bottom))
}

/// `wire-through-slot` rows of slot `c`: a wire attached to one of the slot's
/// points whose route goes on into the slot's frame and is attached at both ends (kept by the
/// fence because it reaches something; connectivity is never changed silently).
pub(crate) fn through_checks(doc: &Document, c: DeviceId, tag: &str, on: &mut PageRuns, m: &dyn Look, out: &mut Vec<crate::checks::Check>) {
    let pages = crate::plc::overview::pages_of(doc, c);
    for page in pages {
        let runs = on.of(doc, c, page);
        if runs.is_empty() {
            continue;
        }
        let rects: Vec<FrameRect> = runs.iter().map(|r| frame_rect(doc, r, m)).collect();
        let mut seen = std::collections::BTreeSet::new();
        for (t, _) in doc.connection_points_of(c) {
            let Some((i, _)) = crate::plc::channels::point_of(doc, t) else { continue };
            for (w, _) in doc.ends_at(t) {
                if !seen.insert(w) {
                    continue;
                }
                let Some(cond) = doc.wires().get(&w) else { continue };
                let Some(route) = crate::wires::routes::route_of_wire_on(doc, w, page).and_then(|r| doc.routes().get(&r)).map(|r| &r.points) else {
                    continue;
                };
                if !crosses(route, &rects) {
                    continue;
                }
                let other = cond
                    .ends
                    .iter()
                    .find(|x| **x != t)
                    .map(|x| {
                        let name = crate::terminal_strips::terminal_blocks::connection_point_name(doc, *x);
                        match doc.connection_points().get(x).and_then(|t| t.device()).and_then(|c| crate::devices::tags::tag_of(doc, c)) {
                            Some(_) if !name.contains(':') => {
                                format!(
                                    "{}:{name}",
                                    doc.connection_points()
                                        .get(x)
                                        .and_then(|t| t.device())
                                        .map(|c| crate::devices::tags::tag_words(doc, c))
                                        .unwrap_or_default()
                                )
                            }
                            _ => name,
                        }
                    })
                    .unwrap_or_default();
                let first = crate::plc::channels::first_number(doc, c);
                out.push(crate::checks::Check {
                    kind: crate::checks::Kind::WireThroughSlot,
                    page: Some(page),
                    at: route.first().copied(),
                    object: crate::checks::Object::Wire(w),
                    said: match ecad_model::connectivity::wiring::own_number(doc, w) {
                        Some(n) => crate::checks::Sentence::new("Wire {wire} runs through {tag} channel {channel} to {other}")
                            .with("wire", Fill::own(n.to_string())),
                        None => crate::checks::Sentence::new("A wire with no number runs through {tag} channel {channel} to {other}"),
                    }
                    .with("tag", Fill::own(tag.to_string()))
                    .with("channel", i + first)
                    .with("other", other),
                    fix: None,
                });
            }
        }
    }
}

/// `plc-text-wide` rows of slot `c`: for each run, one when its addresses are wider than
/// its cells and one for each text style too high for its band: the point labels' and the addresses'. Nothing is shrunk: the style is the user's.
pub(crate) fn wide_checks(
    doc: &Document, c: DeviceId, tag: &str, address: impl Fn(u32) -> Option<String>, on: &mut PageRuns, m: &dyn Look,
    out: &mut Vec<crate::checks::Check>,
) {
    let pin = m.text_style(doc, TextKind::PointLabel).height;
    let addr_h = m.text_style(doc, TextKind::Address).height;
    let (pin_high, address_high) = (1.0 + pin + 1.0 + pin > HEADER_BAND, 1.0 + addr_h + 2.0 + 3.0 > MARK_BAND);
    for page in crate::plc::overview::pages_of(doc, c) {
        for run in on.of(doc, c, page) {
            let (Some(first), Some(last)) = (run.first, run.last) else { continue };
            let cell_w = if run.right_cell || run.left_cell {
                let n = last.saturating_sub(first).saturating_add(1);
                let of_cells = run.spans.iter().filter(|s| s.2).fold((f64::INFINITY, f64::NEG_INFINITY), |a, s| (a.0.min(s.0), a.1.max(s.1)));
                (of_cells.1 - of_cells.0) / f64::from(n.max(1))
            } else {
                continue;
            };
            let wide = (first..=last).take(256).any(|i| address(i).is_some_and(|a| m.text_width(doc, TextKind::Address, &a) > cell_w - 2.0));
            let height = crate::checks::Fill::number;
            let mut said = Vec::new();
            if wide {
                said.push(
                    crate::checks::Sentence::new(
                        "{tag}: addresses are wider than the {cell} mm cells at {height} mm (Settings \u{25b8} Text and tags \u{25b8} Text styles \u{25b8} address)",
                    )
                    .with("cell", crate::checks::Fill::digits((cell_w * 10.0).round() / 10.0, 1))
                    .with("height", height(addr_h)),
                );
            }
            if pin_high {
                said.push(
                    crate::checks::Sentence::new(
                        "{tag}: point labels at {height} mm are too high for their band (Settings \u{25b8} Text and tags \u{25b8} Text styles \u{25b8} connection point label)",
                    )
                    .with("height", height(pin)),
                );
            }
            if address_high {
                said.push(
                    crate::checks::Sentence::new(
                        "{tag}: addresses at {height} mm are too high for their band (Settings \u{25b8} Text and tags \u{25b8} Text styles \u{25b8} address)",
                    )
                    .with("height", height(addr_h)),
                );
            }
            out.extend(said.into_iter().map(|said| crate::checks::Check {
                kind: crate::checks::Kind::PlcTextWide,
                page: Some(page),
                at: Some(Pt::new(run.left, run.top)),
                object: crate::checks::Object::Device(c),
                said: said.with("tag", Fill::own(tag.to_string())),
                fix: None,
            }));
        }
    }
}
