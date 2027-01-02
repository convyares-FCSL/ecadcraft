//! The runs of a PLC slot: which of its symbols stand together on a page, and which channels its terminals serve there.

use crate::plc::node::{self, SlotKind};
use crate::plc::points::POINT_PITCH;
use crate::symbols::StarterKey;
use crate::symbols::cells::{CELL_TOP, TERMINAL_WIDTH};
use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::objects::slot_terminals::TerminalRole;
use ecad_model::{DeviceId, Document, PageId, Placement, Pt, RepresentationId, Subject};
use std::collections::BTreeMap;

/// Most representations of one slot on one page that form runs (at most 256 channels).
const MAX_PER_CARD: usize = 512;

/// Gap between two abutting symbols' edges still counted as one run, mm.
const ABUT: f64 = 0.5;

/// Top lines this close are one line, mm (`text.run.align`).
const ALIGN: f64 = 1.0;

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

    /// A symbol standing so with its own point `local` at `at`, drawn at `scale` ([`drawn_scale`](crate::symbols::drawn_scale)).
    pub fn place(self, local: Pt, at: Pt, scale: f64) -> Placement {
        let about = Placement { origin: Pt::new(0.0, 0.0), rotation: self.rotation, mirror: self.mirror, scale };
        let turned = about.apply(local);
        Placement { origin: Pt::new(at.x - turned.x, at.y - turned.y), ..about }
    }
}

/// One symbol of a run.
#[derive(Debug, Clone, Copy)]
pub(super) struct Piece {
    pub(super) rep: RepresentationId,
    pub(super) left: f64,
    pub(super) right: f64,
    /// The line of its points, page y.
    pub(super) top: f64,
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
    pub(super) fn is_terminal(&self) -> bool {
        matches!(self.draws, Draws::Terminal(_))
    }

    pub(super) fn channel(&self) -> Option<u32> {
        match self.draws {
            Draws::Channel(i, _) => Some(i),
            Draws::Terminal(_) | Draws::Body => None,
        }
    }

    pub(super) fn middle(&self) -> f64 {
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
pub(super) struct Channel {
    pub(super) index: u32,
    pub(super) rep: RepresentationId,
    pub(super) cell: StarterKey,
    /// Its first and its last terminal, page x: its cell's points and those that serve it alone.
    pub(super) first: f64,
    pub(super) last: f64,
    /// The middle of its cell, page x, and whether the cell's points lie from right to left.
    pub(super) cell_middle: f64,
    pub(super) reversed: bool,
    /// Its own common, page x.
    pub(super) common: Option<f64>,
}

impl Channel {
    pub(super) fn middle(&self) -> f64 {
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
    pub(super) channels: Vec<Channel>,
    /// The commons several of its channels share.
    pub(super) shared: Vec<Shared>,
}

/// A common several channels share.
#[derive(Debug, Clone)]
pub(super) struct Shared {
    /// Its point, page x.
    pub(super) at: f64,
    pub(super) channels: Vec<u32>,
}

impl Run {
    /// The page it is on.
    pub(super) fn page(&self, doc: &Document) -> Option<PageId> {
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
pub(super) fn piece(doc: &Document, c: DeviceId, rid: RepresentationId, r: &ecad_model::Representation) -> Option<(Piece, f64)> {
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
    } else if let Some((w, _)) = crate::plc::points::cell_shape_in(doc, s.key) {
        let i =
            crate::devices::merge::shown_connection_points(doc, c, r).iter().find_map(|(t, _)| crate::plc::channels::point_of(doc, *t)).map(|x| x.0);
        (-w / 2.0, w / 2.0, CELL_TOP, Draws::Channel(i?, s.key))
    } else {
        SlotKind::of_symbol(s)?;
        let (def, _) = crate::devices::tags::rep_definition(doc, r)?;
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
pub(super) fn runs(doc: &Document, page: PageId, wanted: impl Fn(DeviceId) -> bool) -> Vec<Run> {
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

/// The runs of slot `c` on `page` (another slot's pieces on the page can break them: [`runs_on_page`]).
pub fn runs_of_slot(doc: &Document, c: DeviceId, page: PageId) -> Vec<Run> {
    if !frame_shown(doc, c) {
        return Vec::new();
    }
    runs_on_page(doc, page).into_iter().filter(|r| r.slot == c).collect()
}
