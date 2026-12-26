//! A PLC slot on the page: its **runs** (cells and the slot body of one
//! slot, abutting on one top line, in one rotation) and each run's derived **frame**: its sides
//! (slanted **break edges** where the slot continues), its bottom edge, the **name block** (tag,
//! caption, manufacturer, part number) and the **type text**. Nothing here is stored.
//!
//! # Semantics
//! - Runs are found per page from the page's representations of PLC cells and slot bodies, at
//!   rotation 0° (points on the top edge, the frame below) or 180° (points on the bottom edge, the
//!   frame above). Other rotations get no frame.
//! - Band depths: header and mark bands are geometry ([`crate::symbols::cells::HEADER_BAND`],
//!   [`crate::symbols::cells::MARK_BAND`]); the name band is at least [`crate::symbols::cells::NAME_BAND`] and
//!   grows with the name block's text styles, rounded up to 2.5 mm.
//! - The parts are the cross-reference parts ([`crate::references::devices::table::Part`]) of the run's first
//!   representation, indexed from [`INDEX_BASE`]: derived, left out of an edit with other objects,
//!   an edit of one alone refused.
//!
//! Excludes: the cells' own graphics ([`crate::symbols`]) and texts ([`crate::plc::channel_texts`]).

use crate::checks::Fill;
use crate::language::{Language, Prints};
use ecad_model::geometry::units::{Degrees, Radians};
use std::collections::BTreeMap;

use ecad_model::{DeviceId, Document, PageId, Pt, RepresentationId, Subject};

use crate::plc::node::{self, SlotKind};
use crate::references::devices::table::{HAlign, Part, Shape, VAlign};
use crate::symbols::cells::{CELL_TOP, HEADER_BAND, MARK_BAND, NAME_BAND, TERMINAL_WIDTH};
use ecad_model::look::Look;
use ecad_model::look::TextKind;

/// Frame parts are indexed from here among their representation's parts (a cell or body has no
/// cross-reference parts of its own; the base keeps them apart regardless).
pub(crate) const INDEX_BASE: u32 = 1 << 20;
/// Most representations of one slot on one page that form runs (at most 256 channels).
const MAX_PER_CARD: usize = 512;
/// How far a break edge's bottom end lies out from its top, mm.
pub(crate) const SLANT: f64 = 5.0;
/// Gap between two abutting symbols' edges still counted as one run, mm.
const ABUT: f64 = 0.5;
/// Top lines this close are one line, mm (`text.run.align`).
const ALIGN: f64 = 1.0;
/// Inset of the name block and type text from the frame's sides and bottom, mm.
const INSET_X: f64 = 2.0;
const INSET_Y: f64 = 1.0;
/// Between two lines of the name block, mm.
const LINE_GAP: f64 = 1.0;
/// The name band is a multiple of this, mm.
const BAND_STEP: f64 = 2.5;

/// One symbol of a run.
#[derive(Debug, Clone, Copy)]
struct Piece {
    rep: RepresentationId,
    left: f64,
    right: f64,
    /// The line of its points, page y.
    top: f64,
    draws: Draws,
}

/// What of a slot a piece draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Draws {
    /// The channel of this index.
    Channel(u32),
    /// A supply, a common or a shield, at the piece's middle: of one channel, or shared by several.
    Terminal {
        shared: bool,
    },
    Body,
}

impl Piece {
    fn is_terminal(&self) -> bool {
        matches!(self.draws, Draws::Terminal { .. })
    }

    fn channel(&self) -> Option<u32> {
        match self.draws {
            Draws::Channel(i) => Some(i),
            Draws::Terminal { .. } | Draws::Body => None,
        }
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
    /// The dividers between its channels, page x.
    dividers: Vec<f64>,
    /// Its rightmost terminal's point, page x.
    pub last_terminal: Option<f64>,
}

impl Run {
    /// How a piece stands to join it.
    pub(crate) fn rotation(&self) -> Radians {
        Radians(if self.dir < 0.0 { 0.0 } else { std::f64::consts::PI })
    }

    /// The place of a further terminal at its right end, page x: a point's pitch after its last terminal, or half of one
    /// clear of its last cell or its body.
    pub(crate) fn next_point(&self) -> f64 {
        let pitch = crate::plc::points::POINT_PITCH;
        let cells = self.spans.last().map_or(f64::NEG_INFINITY, |s| s.1 + pitch / 2.0);
        self.last_terminal.map_or(cells, |t| cells.max(t + pitch))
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
    let k = if pl.scale.is_finite() && pl.scale > 0.0 { pl.scale } else { 1.0 };
    let (x0, x1, local_top, draws) = if s.kind == crate::symbols::Kind::SlotTerminal {
        (-TERMINAL_WIDTH / 2.0, TERMINAL_WIDTH / 2.0, CELL_TOP, Draws::Terminal { shared: shared(doc, c, r) })
    } else if let Some((w, _)) = crate::symbols::cells::cell_shape(s.key) {
        let i =
            crate::devices::merge::shown_connection_points(doc, c, r).iter().find_map(|(t, _)| crate::plc::channels::point_of(doc, *t)).map(|x| x.0);
        (-w / 2.0, w / 2.0, CELL_TOP, Draws::Channel(i?))
    } else {
        SlotKind::of_symbol(s)?;
        let def = s.definition().ok()?;
        // Its points' edge: the top one, else (a communication slot) the bottom one.
        let side = if def.connection_points.iter().any(|t| t.at.y > 0.0) { 1.0 } else { -1.0 };
        let top: Vec<f64> = def.connection_points.iter().filter(|t| t.at.y * side > 0.0).map(|t| t.at.x).collect();
        let lo = top.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = top.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if !(lo.is_finite() && hi.is_finite()) {
            return None;
        }
        // As the body's graphics: its points' span plus 10, at least 20.
        let pad = ((20.0 - (hi - lo)) / 2.0).max(5.0);
        let y = def.connection_points.iter().find(|t| t.at.y * side > 0.0).map_or(25.0 * side, |t| t.at.y);
        (lo - pad, hi + pad, y, Draws::Body)
    };
    // A body with its points on its bottom edge frames upwards, as a slot at 180° does.
    let turned = up;
    let up = if local_top < 0.0 { !up } else { up };
    let top = pl.origin.y + if turned { -local_top } else { local_top } * k;
    // At 180° the local x runs the other way.
    let (left, right) = if turned { (pl.origin.x - x1 * k, pl.origin.x - x0 * k) } else { (pl.origin.x + x0 * k, pl.origin.x + x1 * k) };
    let p = Piece { rep: rid, left, right, top, draws };
    Some((p, if up { 1.0 } else { -1.0 }))
}

/// The runs of every slot on `page`.
///
/// One run per slot, rotation and line: its pieces need not abut (a slot built in several steps, a channel not drawn
/// yet), unless another slot's piece lies on that line between them, where the run breaks.
pub fn runs_on_page(doc: &Document, page: PageId) -> Vec<Run> {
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
        if pieces.is_empty() || !frame_shown(doc, slot) {
            continue;
        }
        pieces.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.top.total_cmp(&b.0.top)).then(a.0.left.total_cmp(&b.0.left)));
        out.extend(group_runs(slot, pieces, &all));
    }
    out
}

/// Slot `slot`'s `pieces` as runs: grouped by rotation and line, each group broken only where a piece of another slot
/// in `all` lies on that line between two of its pieces.
fn group_runs(slot: DeviceId, pieces: Vec<(Piece, f64)>, all: &[(DeviceId, Piece)]) -> Vec<Run> {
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
                    out.push(make_run(slot, dir, &cur));
                    cur.clear();
                }
            }
            cur.push(p);
        }
        if !cur.is_empty() {
            out.push(make_run(slot, dir, &cur));
        }
    }
    out
}

fn make_run(slot: DeviceId, dir: f64, pieces: &[Piece]) -> Run {
    let first = pieces.iter().filter_map(Piece::channel).min();
    let last = pieces.iter().filter_map(Piece::channel).max();
    let apart = || pieces.iter().filter(|p| !p.is_terminal());
    let middle = |p: &Piece| (p.left + p.right) / 2.0;
    let left = pieces.iter().map(|p| p.left).fold(f64::INFINITY, f64::min);
    // A terminal's texts stand right of its point, clear of the frame.
    let reach = |p: &Piece| if p.is_terminal() { middle(p) + TERMINAL_TEXT_WIDTH + LINE_GAP } else { p.right };
    let right = pieces.iter().map(reach).fold(f64::NEG_INFINITY, f64::max);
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
        last_terminal: pieces.iter().filter(|p| p.is_terminal()).map(middle).max_by(f64::total_cmp),
    }
}

/// One divider between two neighbouring channels of `pieces`, midway: between their cells, or where terminals stand between
/// them, between the last of those and the next channel. One more sets the terminals after the last channel apart.
fn dividers(pieces: &[Piece]) -> Vec<f64> {
    let mut out = Vec::new();
    let mut before: Option<&Piece> = None;
    // The last terminal since that channel, and whether it is shared.
    let mut terminal: Option<(f64, bool)> = None;
    for p in pieces {
        match p.draws {
            Draws::Terminal { shared } => {
                if shared && let Some(b) = before.filter(|_| !matches!(terminal, Some((_, true)))) {
                    out.push(terminal.map_or(b.right, |(t, _)| p.left.max(t + TERMINAL_TEXT_WIDTH)));
                }
                terminal = Some(((p.left + p.right) / 2.0, shared));
            }
            Draws::Channel(_) => {
                if let Some(b) = before {
                    // Clear of the terminal's texts, which stand right of its point.
                    let after_terminal = terminal.map(|(t, _)| p.left.max(t + TERMINAL_TEXT_WIDTH));
                    out.push(after_terminal.unwrap_or((b.right + p.left) / 2.0));
                }
                (before, terminal) = (Some(p), None);
            }
            Draws::Body => (before, terminal) = (None, None),
        }
    }
    out
}

/// Whether the terminal `r` draws for slot `c` serves several channels, or none.
fn shared(doc: &Document, c: DeviceId, r: &ecad_model::Representation) -> bool {
    let label = r.connection_points.keys().next().and_then(|t| doc.connection_points().get(t)).and_then(|x| x.label.as_deref());
    let Some((terminals, _)) = crate::plc::terminals::of(doc, c) else { return false };
    let own = terminals.terminals().iter().find(|x| label == Some(x.name.as_str()));
    own.is_some_and(|x| terminals.served(x).len() != 1)
}

/// The slot's words for its name block, top to bottom, with their text kinds.
fn name_block(doc: &Document, c: DeviceId, look: &dyn Look) -> Vec<(String, TextKind)> {
    let mut out = Vec::new();
    let at = ecad_model::look::TextTarget { component: Some(c), ..ecad_model::look::TextTarget::default() };
    if look.shown(doc, at, TextKind::Tag) != ecad_model::look::Shown::Off {
        out.push((crate::devices::tags::tag_printed_of(doc, c).unwrap_or_else(|| "(no tag)".into()), TextKind::Tag));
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
    for run in runs_on_page(doc, page) {
        frame_parts(doc, &run, m, &mut out);
    }
    for (rid, r) in doc.representations_on(page) {
        lone_cell_parts(doc, rid, r, &mut out);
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

/// The widest a slot terminal's texts are beside its point, mm.
const TERMINAL_TEXT_WIDTH: f64 = 5.5;
/// From one of those texts to the next, mm.
const TERMINAL_TEXT_PITCH: f64 = 2.4;
/// Where those texts start under the slot's edge, below the printed text, mm.
const TERMINAL_TEXT_FROM: f64 = 4.5;

/// What a slot terminal is for and the channels it serves, beside its point and read upwards: `common`, `0-3`.
fn terminal_parts(doc: &Document, rid: RepresentationId, r: &ecad_model::Representation, out: &mut Vec<Part>) {
    let Subject::Device(c) = r.subject else { return };
    let Some((p, dir)) = piece(doc, c, rid, r).filter(|(p, _)| p.is_terminal()) else { return };
    let Some(point) = r.connection_points.keys().next().and_then(|t| doc.connection_points().get(t)) else { return };
    let Some(role) = point.key.as_ref().and_then(ecad_model::PointKey::slot) else { return };
    let own = crate::plc::terminals::own(doc, c);
    let served = own.iter().find(|(x, _)| point.label.as_deref() == Some(x.name.as_str())).map(|(_, served)| *served).unwrap_or_default();
    let mut words = vec![Language::of(doc).say(crate::plc::terminals::role_words(role)).to_string()];
    if served.len() > 1 {
        words.push(crate::plc::terminals::served_words(doc, c, served));
    }
    let x = (p.left + p.right) / 2.0;
    for (k, value) in (0u32..).zip(words) {
        let at = Pt::new(x + LINE_GAP + BESIDE_H + f64::from(k) * TERMINAL_TEXT_PITCH, p.top + dir * TERMINAL_TEXT_FROM);
        // Its end is at the edge's side, whichever way the slot stands.
        let halign = if dir < 0.0 { HAlign::Right } else { HAlign::Left };
        let rotation = std::f64::consts::FRAC_PI_2;
        let shape = Shape::Text { kind: TextKind::PointLabel, at, value, height: BESIDE_H, halign, valign: VAlign::Bottom, rotation };
        out.push(Part { rep: rid, index: BESIDE_BASE.saturating_add(k), shape, aci: None, row: None, bar: false });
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
                out.push(Part { rep: p.rep, index, shape, aci: None, row: None, bar: false });
            }
        }
    }
}

/// A cell outside any frame (turned 90°, or its slot's frame hidden) draws its own share of a slot's edge: its top
/// edge through its points and its two dividers down the header band.
fn lone_cell_parts(doc: &Document, rid: RepresentationId, r: &ecad_model::Representation, out: &mut Vec<Part>) {
    let Subject::Device(c) = r.subject else { return };
    let Some(s) = crate::devices::tags::rep_starter(doc, r) else { return };
    let Some((w, _)) = crate::symbols::cells::cell_shape(s.key) else { return };
    if framed(doc, c, rid, r) {
        return;
    }
    let Some((_, pl)) = crate::devices::tags::rep_definition(doc, r) else { return };
    let (h, div) = (w / 2.0, CELL_TOP - HEADER_BAND);
    let lines = [((-h, CELL_TOP), (h, CELL_TOP)), ((-h, CELL_TOP), (-h, div)), ((h, CELL_TOP), (h, div))];
    for (k, (a, b)) in (0u32..).zip(lines) {
        let shape = Shape::Line(pl.apply(Pt::new(a.0, a.1)), pl.apply(Pt::new(b.0, b.1)));
        out.push(Part { rep: rid, index: INDEX_BASE + k, shape, aci: None, row: None, bar: false });
    }
}

fn frame_parts(doc: &Document, run: &Run, m: &dyn Look, out: &mut Vec<Part>) {
    let c = run.slot;
    if crate::plc::slot_kind_of(doc, c).is_none() {
        return;
    }
    let n = node::channel_count(doc, c);
    let has_body = doc
        .representations_of(Subject::Device(c))
        .any(|(_, r)| crate::devices::tags::rep_starter(doc, r).is_some_and(|s| SlotKind::of_symbol(s).is_some()));
    let lines = name_block(doc, c, m);
    let ttext = type_text(doc, c);
    let band = name_band(doc, &lines, m);
    let depth = HEADER_BAND + MARK_BAND + band;
    let bottom = run.top + run.dir * depth;
    // Wide enough for the name block and the type text.
    let block_w = lines.iter().map(|(t, k)| m.text_width(doc, *k, t)).fold(0.0, f64::max);
    let type_w = m.text_width(doc, TextKind::ManufacturerPartNo, &ttext);
    let need = block_w + type_w + 3.0 * INSET_X;
    let (l, mut r) = (run.left, run.right);
    let widened = r - l < need;
    if widened {
        r = l + need;
    }
    let left_break = run.left_cell && run.first.is_some_and(|f| f > 0);
    let right_break = widened || (run.right_cell && (run.last.is_some_and(|x| x.saturating_add(1) < n) || has_body));
    let sl = if left_break { SLANT } else { 0.0 };
    let sr = if right_break { SLANT } else { 0.0 };
    let mut k = 0u32;
    let mut push = |shape: Shape, out: &mut Vec<Part>| {
        out.push(Part { rep: run.first_rep, index: INDEX_BASE + k, shape, aci: None, row: None, bar: false });
        k += 1;
    };
    let p = Pt::new;
    // The top edge: one line from end to end in the frame's weight, through the cells, the gaps and the body (whose
    // own thinner edge lies under it), so the slot's edge prints unbroken at any pitch.
    push(Shape::Line(p(l, run.top), p(r, run.top)), out);
    // The dividers, down the header band (the body has its own at its edges).
    let div = run.top + run.dir * HEADER_BAND;
    for x in &run.dividers {
        push(Shape::Line(p(*x, run.top), p(*x, div)), out);
    }
    push(Shape::Line(p(l, run.top), p(l - sl, bottom)), out);
    push(Shape::Line(p(r, run.top), p(r + sr, bottom)), out);
    push(Shape::Line(p(l - sl, bottom), p(r + sr, bottom)), out);
    // The name block and the type text, upright: at 0° bottom left and bottom right inside; at
    // 180° (the far edge is the top) top left and top right.
    let x = l + INSET_X;
    if run.dir < 0.0 {
        let mut y = bottom + INSET_Y;
        for (t, kind) in lines.iter().rev() {
            let h = m.text_style(doc, *kind).height;
            push(
                Shape::Text { kind: *kind, at: p(x, y), value: t.clone(), height: h, halign: HAlign::Left, valign: VAlign::Bottom, rotation: 0.0 },
                out,
            );
            y += h + LINE_GAP;
        }
        let h = m.text_style(doc, TextKind::ManufacturerPartNo).height;
        push(
            Shape::Text {
                kind: TextKind::ManufacturerPartNo,
                at: p(r - INSET_X, bottom + INSET_Y),
                value: ttext,
                height: h,
                halign: HAlign::Right,
                valign: VAlign::Bottom,
                rotation: 0.0,
            },
            out,
        );
    } else {
        let mut y = bottom - INSET_Y;
        for (t, kind) in &lines {
            let h = m.text_style(doc, *kind).height;
            push(
                Shape::Text { kind: *kind, at: p(x, y), value: t.clone(), height: h, halign: HAlign::Left, valign: VAlign::Top, rotation: 0.0 },
                out,
            );
            y -= h + LINE_GAP;
        }
        let h = m.text_style(doc, TextKind::ManufacturerPartNo).height;
        push(
            Shape::Text {
                kind: TextKind::ManufacturerPartNo,
                at: p(r - INSET_X, bottom - INSET_Y),
                value: ttext,
                height: h,
                halign: HAlign::Right,
                valign: VAlign::Top,
                rotation: 0.0,
            },
            out,
        );
    }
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

/// The frame's rectangle of `run` (x from, x to, y low, y high), at the project's text styles.
fn frame_rect(doc: &Document, run: &Run, m: &dyn Look) -> (f64, f64, f64, f64) {
    let depth = HEADER_BAND + MARK_BAND + name_band(doc, &name_block(doc, run.slot, m), m);
    let bottom = run.top + run.dir * depth;
    (run.left, run.right, run.top.min(bottom), run.top.max(bottom))
}

/// `wire-through-slot` rows of slot `c`: a wire attached to one of the slot's
/// points whose route goes on into the slot's frame and is attached at both ends (kept by the
/// fence because it reaches something; connectivity is never changed silently).
pub(crate) fn through_checks(doc: &Document, c: DeviceId, tag: &str, m: &dyn Look, out: &mut Vec<crate::checks::Check>) {
    let pages = crate::plc::overview::pages_of(doc, c);
    for page in pages {
        let runs = runs_of_slot(doc, c, page);
        if runs.is_empty() {
            continue;
        }
        let rects: Vec<(f64, f64, f64, f64)> = runs.iter().map(|r| frame_rect(doc, r, m)).collect();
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
                // A segment that passes well inside a frame (past the top edge it lands on):
                // nine points along each segment, so a straight drop through the box counts.
                let within = |q: Pt| rects.iter().any(|(x0, x1, y0, y1)| q.x > *x0 + 0.5 && q.x < *x1 - 0.5 && q.y > *y0 + 0.5 && q.y < *y1 - 0.5);
                let inside = route.windows(2).take(1024).any(|s| match (s.first(), s.get(1)) {
                    (Some(a), Some(b)) => (1..10).any(|k| {
                        let f = f64::from(k) / 10.0;
                        within(Pt::new(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f))
                    }),
                    _ => false,
                });
                if !inside {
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
                    said: match doc.wires().get(&w).and_then(|x| x.number_text()) {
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
    doc: &Document, c: DeviceId, tag: &str, address: impl Fn(u32) -> Option<String>, m: &dyn Look, out: &mut Vec<crate::checks::Check>,
) {
    let pin = m.text_style(doc, TextKind::PointLabel).height;
    let addr_h = m.text_style(doc, TextKind::Address).height;
    let (pin_high, address_high) = (1.0 + pin + 1.0 + pin > HEADER_BAND, 1.0 + addr_h + 2.0 + 3.0 > MARK_BAND);
    for page in crate::plc::overview::pages_of(doc, c) {
        for run in runs_of_slot(doc, c, page) {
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
                        "{tag}: addresses are wider than the {cell} mm cells at {height} mm (Settings \u{25b8} Standards \u{25b8} Text styles \u{25b8} address)",
                    )
                    .with("cell", crate::checks::Fill::digits((cell_w * 10.0).round() / 10.0, 1))
                    .with("height", height(addr_h)),
                );
            }
            if pin_high {
                said.push(
                    crate::checks::Sentence::new(
                        "{tag}: point labels at {height} mm are too high for their band (Settings \u{25b8} Standards \u{25b8} Text styles \u{25b8} connection point label)",
                    )
                    .with("height", height(pin)),
                );
            }
            if address_high {
                said.push(
                    crate::checks::Sentence::new(
                        "{tag}: addresses at {height} mm are too high for their band (Settings \u{25b8} Standards \u{25b8} Text styles \u{25b8} address)",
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
