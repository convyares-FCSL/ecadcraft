//! Jumper bar lines: the short dashed pieces a strip's jumper bar draws at its terminals on every page that shows
//! them. Derived on every draw of the page, never stored and never edited as geometry; erasing one deletes its jumper
//! bar.
//!
//! # Semantics
//! - Local to each row, never routed: the terminals of a strip drawn in one line, of any level, left to right (top to
//!   bottom for those whose wires run across the page; a whole multi-level terminal beside another position of its
//!   strip left to right, however it is turned). Two drawn side by side (nothing of the strip drawn between them) whose terminals are joined through its jumper bars, across positions or across the levels of one
//!   position, have the line run between them.
//! - The line is at the terminal's centre. A terminal that breaks the net (fuse, disconnect) is two: a bar is at the
//!   point of the clamp it names, wherever the symbol's turn puts it, and never at the other. Clamps at two heights are
//!   two rows, so a bar from clamp 1 of one terminal to clamp 2 of the next shows a stub at each.
//! - A terminal joined to one not drawn in its run of the row (another row or page, or past a terminal the bars do
//!   not join) shows a [`STUB_MM`] stub toward that side: toward the position before or after it in strip order, to
//!   the right for another level of its position; none on a side its line already runs. No elbows, and no line
//!   between rows or pages.
//! - Bars of one lane ([`lanes`]) that meet at a terminal and clamp are one **unit** and read as one line; lane `k` is
//!   `k × 1.5 mm` out from the terminal, away from its break. A bar that starts at the position where a lane's last bar
//!   ends takes that lane.
//! - Two units never read as one: a unit that shares its row and passes, or has a stub toward, a terminal it does not
//!   join is **raised** to a line of its own clear of the terminals, over all of its terminals in the row, with a dot
//!   on exactly those. So is one that would end on another's line with no terminal between them, whatever strip that is of,
//!   one whose line or stub would reach a terminal it does not join, such as the next level of a whole multi-level
//!   terminal, and one that would run through the earth mark of a PE terminal.
//! - A bar joins and draws only the levels it names: one naming the + level of both decks of a sensor terminal
//!   (`2.2, 2.5`) leaves the levels between them out, so a row of those + levels draws as one line.
//!
//! # Update map
//! The lines of a page are part of its projection, which is redrawn when an op touches the page
//! (`crate::project::pages_touched`): a strip edit (its jumper bars, a `ModifyDevice`) touches the strip's pages,
//! a terminal symbol's move its page; nothing else draws them.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::jumper_bars::{self, JumperBar};
use ecad_model::{DeviceId, Document, PageId, Pt, Subject};

use crate::terminal_strips::strip_model::BarSide;

/// Lane spacing and stub length, in millimetres (`ecad.jumper_bar`, `ecad.jumper bar-stub`).
pub const LANE_MM: f64 = 1.5;
pub const STUB_MM: f64 = 6.0;
/// The least space between a line and the end of an earth mark's stroke, in millimetres.
const MARK_GAP_MM: f64 = 0.5;
/// The strip line's dash: its linetype's pattern at this scale, short enough that a run between two terminals 5 mm
/// apart reads as dashed on the printed page.
pub const DASH_SCALE: f64 = 0.2;
/// The layer the lines are drawn on.
pub const LAYER: &str = "ecad.jumper_bar";
/// Said when a jumper bar line is moved or stretched.
pub const JUMPER_BAR_DERIVED: &str = "A jumper bar line is drawn from its jumper bar: select it and use Extend, Shorten, Split, Hide or Delete (Jumper bar). Erasing it deletes the jumper bar; to keep the jumper bar and only stop drawing it, use Hide.";

/// One piece of a drawn jumper bar: a segment of its line, or the dot on a terminal it joins.
#[derive(Debug, Clone, PartialEq)]
pub struct JumperBarPart {
    pub strip: DeviceId,
    pub n: u32,
    pub a: Pt,
    pub b: Pt,
    /// A dot, its radius, round `a` (`b` is the same point); it is as big as a wire T's.
    pub dot: Option<f64>,
}

/// The jumper bar lines of every strip shown on `page`.
pub fn parts_on_page(doc: &Document, page: PageId) -> Vec<JumperBarPart> {
    let mut strips: Vec<DeviceId> = doc
        .representations_on(page)
        .filter_map(|(_, r)| match r.subject {
            Subject::Device(c) => Some(c),
            _ => None,
        })
        .collect();
    strips.sort();
    strips.dedup();
    let mut rows: Vec<Row> = Vec::new();
    let mut units: Vec<Unit> = Vec::new();
    for c in strips {
        let Some(comp) = doc.devices().get(&c) else { continue };
        // A hidden jumper bar draws nothing (it still joins its nets).
        let found: Vec<(u32, &JumperBar)> = jumper_bars::of(comp).filter(|(_, j)| j.shown).collect();
        if found.is_empty() {
            continue;
        }
        add_to_rows(doc, page, c, &mut rows);
        units.extend(units_of(doc, c, &found));
    }
    for r in &mut rows {
        r.cells.sort_by(|a, b| a.at.total_cmp(&b.at));
    }
    let dot = crate::defaults::wires::dot_radius(doc);
    let mut out = Vec::new();
    for l in lines(&rows, &units) {
        let (Some(row), Some(unit)) = (rows.get(l.row), units.get(l.unit)) else { continue };
        let point = |at: f64, off: f64| row.point(at, row.v + row.out * off);
        for p in &l.pieces {
            out.push(JumperBarPart { strip: unit.strip, n: p.n, a: point(p.from, l.off), b: point(p.to, l.off), dot: None });
        }
        for cell in row.cells.iter().filter(|c| l.raised && unit.has(c)) {
            let Some(n) = unit.bar_of(&cell.key) else { continue };
            let at = point(cell.at, l.off);
            out.push(JumperBarPart { strip: unit.strip, n, a: at, b: at, dot: Some(dot) });
            // The dot is on the terminal's wire; where no wire runs there, a lead takes it to the clamp.
            if !on_a_wire(doc, page, at) {
                out.push(JumperBarPart { strip: unit.strip, n, a: point(cell.at, row.clear), b: at, dot: None });
            }
        }
    }
    out.sort_by(|p, q| {
        (p.strip, p.n, p.dot.is_some())
            .cmp(&(q.strip, q.n, q.dot.is_some()))
            .then(p.a.y.total_cmp(&q.a.y))
            .then(p.a.x.total_cmp(&q.a.x))
            .then(p.b.x.total_cmp(&q.b.x))
    });
    out
}

/// Whether a wire drawn on `page` passes through `at`.
fn on_a_wire(doc: &Document, page: PageId, at: Pt) -> bool {
    let through = |w: &[Pt]| {
        let [a, b] = w else { return false };
        ((a.x - at.x).hypot(a.y - at.y) + (b.x - at.x).hypot(b.y - at.y) - (a.x - b.x).hypot(a.y - b.y)).abs() < 1e-6
    };
    doc.representations_on(page).filter(|(_, r)| matches!(r.subject, Subject::Route(_))).flat_map(|(_, r)| &r.items).any(|i| {
        match doc.items().get(i).map(|x| &x.kind) {
            Some(ecad_model::ItemKind::Primitive(ecad_model::Primitive::Line { a, b })) => through(&[*a, *b]),
            Some(ecad_model::ItemKind::Primitive(ecad_model::Primitive::Polyline { vertices, .. })) => vertices.windows(2).any(through),
            _ => false,
        }
    })
}

/// A terminal of a strip: its position label and level, and the side of its break where it breaks the net (`None`: its
/// clamps are one piece of metal).
type Key = (String, u32, Option<BarSide>);

/// The terminals of the page's strips drawn in one line, in order along it. A turned row's wires run across the page, so
/// the row runs down it.
struct Row {
    turned: bool,
    /// Where the row is across its own direction, and which way is out from the terminals (1 or -1).
    v: f64,
    out: f64,
    /// How far out the terminals' clamps reach from the row.
    clear: f64,
    cells: Vec<Cell>,
    /// The strokes of its PE terminals' earth marks: along the row, then across it.
    marks: Vec<[(f64, f64); 2]>,
}

/// Which way a terminal's wires run as its symbol is drawn.
#[derive(Clone, Copy)]
enum Turn {
    Down,
    Across,
    /// Across, for a whole multi-level terminal.
    WholeAcross,
}

struct Cell {
    strip: DeviceId,
    key: Key,
    at: f64,
}

impl Row {
    /// Whether a line of `pieces`, `off` out from the row, runs through an earth mark.
    fn on_mark(&self, pieces: &[Piece], off: f64) -> bool {
        let v = self.v + self.out * off;
        self.marks.iter().any(|[a, b]| {
            v > a.1.min(b.1) - MARK_GAP_MM
                && v < a.1.max(b.1) + MARK_GAP_MM
                && pieces.iter().any(|p| p.from < a.0.max(b.0) - 1e-6 && p.to > a.0.min(b.0) + 1e-6)
        })
    }

    fn point(&self, along: f64, across: f64) -> Pt {
        if self.turned { Pt::new(across, -along) } else { Pt::new(along, across) }
    }
}

/// Adds strip `c`'s terminals drawn on `page` to `rows`: each at the centre of its clamps, one that breaks the net at each.
fn add_to_rows(doc: &Document, page: PageId, c: DeviceId, rows: &mut Vec<Row>) {
    use crate::terminal_strips::terminal_blocks as tt;
    let mut drawn: BTreeMap<Key, (Turn, Vec<Pt>)> = BTreeMap::new();
    let mut marks: BTreeMap<Key, Vec<(Pt, Pt)>> = BTreeMap::new();
    for (t, rid, p, at) in crate::terminal_strips::drawn_points(doc, c) {
        if p != page {
            continue;
        }
        let (level, clamp) = tt::level_of(doc, t);
        let side = tt::type_of_connection_point(doc, t).breaks.then(|| side_of(clamp));
        let turn = doc.representations().get(&rid).filter(|r| r.form == ecad_model::Form::Symbol).map_or(Turn::Down, |r| {
            let whole =
                crate::devices::tags::rep_starter(doc, r).and_then(|s| tt::of_starter(s.key)).is_some_and(|(ty, n)| ty.multi() && n.is_none());
            let on_its_side = crate::devices::tags::rep_definition(doc, r).is_some_and(|(_, pl)| {
                let (o, up) = (pl.apply(Pt::new(0.0, 0.0)), pl.apply(Pt::new(0.0, 1.0)));
                (up.x - o.x).abs() > (up.y - o.y).abs()
            });
            // A whole multi-level terminal has its clamps left and right as it is drawn, any other above and below.
            match (whole, on_its_side) {
                (true, false) => Turn::WholeAcross,
                (false, true) => Turn::Across,
                _ => Turn::Down,
            }
        });
        let key = (tt::position_label(doc, t), level, side);
        if !drawn.contains_key(&key)
            && let Some(r) = doc.representations().get(&rid)
        {
            marks.insert(key.clone(), earth_mark(doc, r));
        }
        drawn.entry(key).or_insert((turn, Vec::new())).1.push(at);
    }
    for (key, (turn, points)) in &drawn {
        let turned = match turn {
            Turn::Down => false,
            Turn::Across => true,
            // Its row runs down the page with its wires across it, unless another position stands beside it.
            Turn::WholeAcross => {
                let y = centre(points).y;
                !drawn.iter().any(|(k, (_, p))| k.0 != key.0 && (centre(p).y - y).abs() < 1e-6)
            }
        };
        let frame = |p: Pt| if turned { (-p.y, p.x) } else { (p.x, p.y) };
        let (at, v) = frame(centre(points));
        // Out from a break is away from the terminal's other clamp; from any other terminal, up or left, as its label is
        // below right.
        let up = if turned { -1.0 } else { 1.0 };
        let out = match key.2 {
            None => up,
            Some(side) => {
                let other = if side == BarSide::Clamp1 { BarSide::Clamp2 } else { BarSide::Clamp1 };
                let away = drawn.get(&(key.0.clone(), key.1, Some(other))).map_or(0.0, |(_, o)| v - frame(centre(o)).1);
                match (away.abs() > 1e-6, side) {
                    (true, _) => away.signum(),
                    (false, BarSide::Clamp1) => up,
                    (false, BarSide::Clamp2) => -up,
                }
            }
        };
        let clear = points.iter().map(|p| out * (frame(*p).1 - v)).fold(0.0, f64::max);
        let cell = Cell { strip: c, key: key.clone(), at };
        let mark = marks.remove(key).unwrap_or_default().into_iter().map(|(a, b)| [frame(a), frame(b)]);
        match rows.iter_mut().find(|r| r.turned == turned && (r.v - v).abs() < 1e-6 && r.out == out) {
            Some(r) => {
                r.clear = r.clear.max(clear);
                r.cells.push(cell);
                r.marks.extend(mark);
            }
            None => rows.push(Row { turned, v, out, clear, cells: vec![cell], marks: mark.collect() }),
        }
    }
}

/// The strokes on the page of the earth mark beside a PE terminal's circle; none for any other symbol.
fn earth_mark(doc: &Document, r: &ecad_model::Representation) -> Vec<(Pt, Pt)> {
    if crate::devices::tags::rep_starter(doc, r).is_none_or(|s| s.key != crate::symbols::StarterKey::TerminalBlockPe) {
        return Vec::new();
    }
    let Some((def, pl)) = crate::devices::tags::rep_definition(doc, r) else { return Vec::new() };
    let stroke = |g: &ecad_model::Primitive| match g {
        ecad_model::Primitive::Line { a, b } => Some((pl.apply(*a), pl.apply(*b))),
        _ => None,
    };
    def.graphics.iter().map(|g| &g.shape).filter_map(stroke).collect()
}

fn side_of(clamp: u8) -> BarSide {
    if clamp < 2 { BarSide::Clamp1 } else { BarSide::Clamp2 }
}

/// Bars of one strip and lane that meet at a terminal and clamp: they are joined, and read as one line.
struct Unit {
    strip: DeviceId,
    lane: usize,
    joins: Vec<Join>,
}

impl Unit {
    /// The bar of this unit at `key`.
    fn bar_of(&self, key: &Key) -> Option<u32> {
        self.joins.iter().find(|j| &j.from == key).map(|j| j.n)
    }

    fn has(&self, c: &Cell) -> bool {
        c.strip == self.strip && self.bar_of(&c.key).is_some()
    }
}

/// The units of strip `c`'s jumper bars `found`.
fn units_of(doc: &Document, c: DeviceId, found: &[(u32, &JumperBar)]) -> Vec<Unit> {
    let order = crate::terminal_strips::accessories::positions(doc, c);
    let breaks: BTreeMap<String, bool> =
        crate::terminal_strips::terminal_blocks::positions(doc, c).into_iter().map(|p| (p.label, p.ty.breaks)).collect();
    let label_of: BTreeMap<ecad_model::StripItemId, String> =
        crate::terminal_strips::strip_of(doc, c).map(|s| s.blocks().map(|(id, b)| (id, b.label.to_string())).collect()).unwrap_or_default();
    let named: Vec<(u32, &JumperBar, Vec<Key>)> = found.iter().map(|(n, j)| (*n, *j, named_ends(j, &label_of, &order, &breaks))).collect();
    let lane = lanes(&named, &order);
    // What each bar joins, terminal to terminal: the ends it names (each item's positions on its own level, or its
    // levels of one position) in strip order, then level, each to the next. The later one is to the right, and
    // another level of one position is to the right both ways.
    let mut by_lane: BTreeMap<usize, Vec<Join>> = BTreeMap::new();
    for (n, _, ends) in &named {
        let joins = by_lane.entry(lane.get(n).copied().unwrap_or(0)).or_default();
        for w in ends.windows(2) {
            let [a, b] = w else { continue };
            joins.push(Join { n: *n, from: a.clone(), to: b.clone(), right: true });
            joins.push(Join { n: *n, from: b.clone(), to: a.clone(), right: a.0 == b.0 });
        }
    }
    let mut out = Vec::new();
    for (lane, joins) in by_lane {
        // Terminals joined through any of these bars are one group.
        let mut group: BTreeMap<Key, Key> = BTreeMap::new();
        for j in &joins {
            let (a, b) = (root(&group, &j.from), root(&group, &j.to));
            if a != b {
                group.insert(a, b);
            }
        }
        let mut units: BTreeMap<Key, Vec<Join>> = BTreeMap::new();
        for j in joins {
            units.entry(root(&group, &j.from)).or_default().push(j);
        }
        out.extend(units.into_values().map(|joins| Unit { strip: c, lane, joins }));
    }
    out
}

/// A segment of a unit's line along its row, `from` before `to`.
struct Piece {
    n: u32,
    from: f64,
    to: f64,
}

/// One unit's line in one row, `off` out from the row; raised, it has a dot on each terminal it joins.
struct UnitLine {
    row: usize,
    unit: usize,
    off: f64,
    raised: bool,
    pieces: Vec<Piece>,
    /// How far the line claims its row: to the terminals it ends at, without end on the side of a stub.
    from: f64,
    to: f64,
    /// The first terminal of the row after `to`: another line starts only past it.
    next: f64,
}

/// Every unit's line in every row it has a terminal in, each where no other reads as part of it.
fn lines(rows: &[Row], units: &[Unit]) -> Vec<UnitLine> {
    let mut placed: Vec<UnitLine> = Vec::new();
    let mut raised: Vec<UnitLine> = Vec::new();
    let mut level: Vec<UnitLine> = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        let here: Vec<(usize, &Unit)> = units.iter().enumerate().filter(|(_, u)| row.cells.iter().any(|c| u.has(c))).collect();
        for (u, unit) in &here {
            let cells: Vec<&Cell> = row.cells.iter().filter(|c| c.strip == unit.strip).collect();
            let pieces = pieces(&cells, unit);
            let mine: Vec<f64> = cells.iter().filter(|c| unit.has(c)).map(|c| c.at).collect();
            let (Some(first), Some(last)) = (mine.first().copied(), mine.last().copied()) else { continue };
            let from = if pieces.iter().any(|p| p.from < first - 1e-6) { f64::NEG_INFINITY } else { first };
            let to = if pieces.iter().any(|p| p.to > last + 1e-6) { f64::INFINITY } else { last };
            let next = row.cells.iter().map(|c| c.at).find(|at| *at > to + 1e-6).unwrap_or(to);
            let line = UnitLine { row: r, unit: *u, off: unit.lane as f64 * LANE_MM, raised: false, pieces, from, to, next };
            let passes = row.cells.iter().any(|c| from < c.at && c.at < to && !unit.has(c));
            let on = |c: &Cell| line.pieces.iter().any(|p| p.from <= c.at + 1e-6 && c.at <= p.to + 1e-6);
            let reaches = row.cells.iter().any(|c| !unit.has(c) && on(c));
            if (here.len() > 1 && passes) || reaches || row.on_mark(&line.pieces, line.off) { raised.push(line) } else { level.push(line) }
        }
    }
    let meets = |a: &UnitLine, b: &UnitLine| {
        let (Some(p), Some(q)) = (rows.get(a.row), rows.get(b.row)) else { return false };
        let apart = (p.v + p.out * a.off) - (q.v + q.out * b.off);
        p.turned == q.turned && apart.abs() < LANE_MM / 2.0 && a.from <= b.next && b.from <= a.next
    };
    let order = |a: &UnitLine, b: &UnitLine| a.off.total_cmp(&b.off).then(a.from.total_cmp(&b.from)).then(a.to.total_cmp(&b.to));
    level.sort_by(order);
    for l in level {
        if placed.iter().any(|p| meets(p, &l)) { raised.push(l) } else { placed.push(l) }
    }
    raised.sort_by(order);
    for mut l in raised {
        let (Some(row), Some(unit)) = (rows.get(l.row), units.get(l.unit)) else { continue };
        l.raised = true;
        l.pieces = pieces(&row.cells.iter().filter(|c| unit.has(c)).collect::<Vec<_>>(), unit);
        l.off = LANE_MM;
        while l.off < row.clear + LANE_MM / 2.0 - 1e-6 || row.on_mark(&l.pieces, l.off) || placed.iter().any(|p| meets(p, &l)) {
            l.off += LANE_MM;
        }
        placed.push(l);
    }
    placed
}

/// The pieces of `unit`'s line among `cells` of one row: a line between every two neighbours it joins, and a stub toward
/// a joined terminal drawn elsewhere. Pieces of one bar that meet are one, so its dashes run unbroken.
fn pieces(cells: &[&Cell], unit: &Unit) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut run_of: BTreeMap<&Key, usize> = BTreeMap::new();
    let mut lined: BTreeSet<(&Key, bool)> = BTreeSet::new();
    let mut run = 0;
    let mut before: Option<&Cell> = None;
    for &c in cells {
        match before {
            Some(l) if unit.has(l) && unit.has(c) => {
                // Two neighbours joined: a line between them, of the bar that joins them, else of the left one's bar, so
                // it carries on the line before it with its dashes unbroken.
                let direct = unit.joins.iter().find(|j| j.from == l.key && j.to == c.key).map(|j| j.n);
                if let Some(n) = direct.or_else(|| unit.bar_of(&l.key)) {
                    out.push(Piece { n, from: l.at, to: c.at });
                }
                lined.insert((&l.key, true));
                lined.insert((&c.key, false));
            }
            _ => run += 1,
        }
        run_of.insert(&c.key, run);
        before = Some(c);
    }
    // A terminal joined to one not drawn in its run: a stub toward that side, unless its line already runs there.
    let mut stubs: BTreeMap<(&Key, bool), u32> = BTreeMap::new();
    for j in &unit.joins {
        let Some(at) = run_of.get(&j.from) else { continue };
        if run_of.get(&j.to) != Some(at) && !lined.contains(&(&j.from, j.right)) {
            stubs.entry((&j.from, j.right)).or_insert(j.n);
        }
    }
    for ((k, right), n) in stubs {
        let Some(c) = cells.iter().find(|c| &c.key == k) else { continue };
        let to = if right { c.at + STUB_MM } else { c.at - STUB_MM };
        out.push(Piece { n, from: c.at.min(to), to: c.at.max(to) });
    }
    out.sort_by(|p, q| p.n.cmp(&q.n).then(p.from.total_cmp(&q.from)));
    let mut whole: Vec<Piece> = Vec::with_capacity(out.len());
    for p in out {
        match whole.last_mut() {
            Some(l) if l.n == p.n && (l.to - p.from).abs() < 1e-6 => l.to = p.to,
            _ => whole.push(p),
        }
    }
    whole.retain(|p| p.to - p.from > 1e-9);
    whole
}

/// One terminal a jumper bar joins to another, and the side of `from` the line leaves toward `to` when `to` is not
/// drawn beside it.
struct Join {
    n: u32,
    from: Key,
    to: Key,
    right: bool,
}

/// The terminals of positions `order` a jumper bar joins, as position, level and side of the break, in strip order then
/// level, each once. Never a level the bar does not name. A position no page draws may be of any type (absent from
/// `breaks`), so its clamps are kept apart.
fn named_ends(j: &JumperBar, label_of: &BTreeMap<ecad_model::StripItemId, String>, order: &[String], breaks: &BTreeMap<String, bool>) -> Vec<Key> {
    let key = |e: &jumper_bars::BarEnd| {
        let l = label_of.get(&e.item).filter(|l| order.contains(l))?;
        Some((l.clone(), u32::from(e.level), breaks.get(l).is_none_or(|b| *b).then(|| side_of(e.clamp))))
    };
    let mut ends: Vec<Key> = j.ends.iter().filter_map(key).collect();
    ends.sort_by_key(|(l, lv, side)| (order.iter().position(|o| o == l).unwrap_or(usize::MAX), *lv, *side));
    ends.dedup();
    ends
}

/// The group `k` is in: follow `group` to its root.
fn root(group: &BTreeMap<Key, Key>, k: &Key) -> Key {
    let mut at = k;
    while let Some(next) = group.get(at) {
        at = next;
    }
    at.clone()
}

/// Each bar on one level's lane over the whole strip: greedy by level, first position, then number, a lane whose last bar
/// ends where it starts before any other. Bars on different clamps of the terminals that break the net are apart already and
/// share a lane. A bar on more than one level takes lane 0.
fn lanes(named: &[(u32, &JumperBar, Vec<Key>)], order: &[String]) -> BTreeMap<u32, usize> {
    let mut spans: Vec<(u32, usize, usize, u32, BTreeSet<Option<BarSide>>)> = named
        .iter()
        .filter_map(|(n, j, ends)| {
            let level = j.ends.first()?.level;
            if j.ends.iter().any(|e| e.level != level) {
                return None;
            }
            let at = |k: &Key| order.iter().position(|o| *o == k.0);
            Some((u32::from(level), at(ends.first()?)?, at(ends.last()?)?, *n, ends.iter().map(|k| k.2).collect()))
        })
        .collect();
    spans.sort_by_key(|(lv, f, _, n, _)| (*lv, *f, *n));
    // Per level and lane: where the last bar on each side ends.
    let mut taken: BTreeMap<u32, Vec<BTreeMap<Option<BarSide>, usize>>> = BTreeMap::new();
    let mut out = BTreeMap::new();
    for (level, first, last, n, sides) in spans {
        let taken = taken.entry(level).or_default();
        let free = |l: &BTreeMap<Option<BarSide>, usize>| sides.iter().all(|s| l.get(s).is_none_or(|e| *e <= first));
        let meets = |l: &BTreeMap<Option<BarSide>, usize>| sides.iter().any(|s| l.get(s) == Some(&first));
        let lane = taken.iter().position(|l| free(l) && meets(l)).or_else(|| taken.iter().position(free)).unwrap_or(taken.len());
        if lane == taken.len() {
            taken.push(BTreeMap::new());
        }
        if let Some(l) = taken.get_mut(lane) {
            l.extend(sides.into_iter().map(|s| (s, last)));
        }
        out.insert(n, lane);
    }
    out
}

/// The mean of `pts`: a four-sided terminal's circle centre, or a one-point terminal's point.
fn centre(pts: &[Pt]) -> Pt {
    let n = pts.len().max(1) as f64;
    Pt::new(pts.iter().map(|p| p.x).sum::<f64>() / n, pts.iter().map(|p| p.y).sum::<f64>() / n)
}

/// How many bars jumper bar `n` of strip `c` takes.
pub fn bars(doc: &Document, c: DeviceId, n: u32) -> Option<usize> {
    crate::terminal_strips::checks::strip(doc, c)?.acc.jumper_bars.iter().find(|l| l.n == n).map(|l| l.bars)
}

/// The hover line of a jumper bar: `-X01 jumper bar 1-4 (4 positions, 1 bar JB-10)`.
pub fn hover(doc: &Document, c: DeviceId, n: u32) -> String {
    let data = crate::terminal_strips::checks::strip(doc, c);
    let data = data.as_ref();
    let tag = crate::devices::tags::tag_words(doc, c);
    let Some(l) = data.and_then(|d| d.acc.jumper_bars.iter().find(|l| l.n == n)) else { return format!("{tag} jumper bar {n}") };
    let bars = if l.bars == 1 { "1 bar".to_string() } else { format!("{} bars", l.bars) };
    let part = l.manufacturer_part_no().map_or_else(String::new, |p| format!(" {p}"));
    // The level a jumper bar runs on (`level N`) when its strip has levels.
    let level = match (l.level, data) {
        (Some(n), Some(d)) => d.rows.iter().find(|r| r.level == n && r.ty.multi()).map(|r| format!("level {}, ", r.level_name)),
        (None, _) => Some("levels of one position, ".to_string()),
        _ => None,
    };
    format!("{tag} jumper bar {} ({}{} positions, {bars}{part})", l.text, level.unwrap_or_default(), l.labels.len())
}
