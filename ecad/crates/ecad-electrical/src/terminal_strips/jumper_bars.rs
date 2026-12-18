//! Jumper bar lines: the short dashed pieces a strip's jumper bar draws at its terminals on every page that shows
//! them. Derived on every draw of the page, never stored and never edited as geometry; erasing one deletes its jumper
//! bar.
//!
//! # Semantics
//! - Local to each row, never routed: the terminals of a strip drawn at one height, left to right, of any level. Two
//!   drawn side by side (nothing of the strip drawn between them) whose terminals are joined through its jumper bars,
//!   across positions or across the levels of one position, have the line run between their centres.
//! - A terminal joined to one not drawn in its run of the row (another row or page, or past a terminal the bars do
//!   not join) shows a [`STUB_MM`] stub toward that side: toward the position before or after it in strip order, to
//!   the right for another level of its position; none on a side its line already runs. No elbows, and no line
//!   between rows or pages.
//! - Lane `k` (from the strip's jumper bars on one level, greedy by first position then number, as the plan's) is
//!   offset `k × 1.5 mm` up, a bar on more than one level on lane 0; each lane joins and draws only its own bars. A
//!   bar that starts at the position where a lane's last bar ends meets it there and takes that lane, so a chain of
//!   bars from one terminal to the next draws as one line.
//! - A bar joins and draws only the levels it names: one naming the + level of both decks of a sensor terminal
//!   (`2.2, 2.5`) leaves the levels between them out, so a row of those + levels draws as one line.
//!
//! # Update map
//! The lines of a page are part of its projection, which is redrawn when an op touches the page
//! (`crate::project::pages_touched`): a strip edit (its jumper bars, a `ModifyDevice`) touches the strip's pages,
//! a terminal symbol's move its page; nothing else draws them.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::jumper_bars;
use ecad_model::{DeviceId, Document, PageId, Pt, Subject};

/// Lane spacing and stub length, in millimetres (`ecad.jumper_bar`, `ecad.jumper bar-stub`).
pub const LANE_MM: f64 = 1.5;
pub const STUB_MM: f64 = 6.0;
/// The strip line's dash: its linetype's pattern at this scale, short enough that a run between two terminals 5 mm
/// apart reads as dashed on the printed page.
pub const DASH_SCALE: f64 = 0.2;
/// The layer the lines are drawn on.
pub const LAYER: &str = "ecad.jumper_bar";
/// Said when a jumper bar line is moved or stretched.
pub const JUMPER_BAR_DERIVED: &str = "A jumper bar line is drawn from its jumper bar: select it and use Extend, Shorten, Split, Hide or Delete (Jumper). Erasing it deletes the jumper bar; to keep the jumper bar and only stop drawing it, use Hide.";

/// One segment of a jumper bar line.
#[derive(Debug, Clone, PartialEq)]
pub struct JumperBarPart {
    pub strip: DeviceId,
    pub n: u32,
    pub a: Pt,
    pub b: Pt,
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
    let mut out = Vec::new();
    for c in strips {
        let Some(comp) = doc.devices().get(&c) else { continue };
        // A hidden jumper bar draws nothing (it still joins its nets).
        let found: Vec<(u32, &jumper_bars::Positions)> = jumper_bars::of(comp).filter(|(_, j)| j.shown).map(|(n, j)| (n, &j.positions)).collect();
        if found.is_empty() || crate::terminal_strips::strip_of(doc, c).is_none() {
            continue;
        }
        let order = crate::terminal_strips::accessories::positions(doc, c);
        // Each level's symbols, at the centre of their clamps; a level that breaks the net (fuse, disconnect) stands at
        // its clamp 1.
        let mut drawn: BTreeMap<(String, u32), Vec<Pt>> = BTreeMap::new();
        for (t, _, p, at) in crate::terminal_strips::drawn_points(doc, c) {
            let (level, clamp) = crate::terminal_strips::terminal_blocks::level_of(doc, t);
            if p == page && (clamp == 1 || !crate::terminal_strips::terminal_blocks::type_of_connection_point(doc, t).breaks) {
                drawn.entry((crate::terminal_strips::terminal_blocks::position_label(doc, t), level)).or_default().push(at);
            }
        }
        let here: BTreeMap<(String, u32), Pt> = drawn.iter().map(|(k, v)| (k.clone(), centre(v))).collect();
        let out_start = out.len();
        // What each bar joins, terminal to terminal: the ends it names (each item's positions on its own level, or its
        // levels of one position) in strip order, then level, each to the next. The later one is to the right, and
        // another level of one position is to the right both ways.
        let mut joins: Vec<Join> = Vec::new();
        for (n, p) in &found {
            let ends = named_ends(p, &order);
            for w in ends.windows(2) {
                let (a, b) = (w[0].clone(), w[1].clone());
                let back_right = a.0 == b.0;
                joins.push(Join { n: *n, from: a.clone(), to: b.clone(), right: true });
                joins.push(Join { n: *n, from: b, to: a, right: back_right });
            }
        }
        // Each lane draws its own bars: a bar on one level its lane, a bar on more than one level lane 0.
        let lane = lanes(&found, &order);
        let mut by_lane: BTreeMap<usize, Vec<&Join>> = BTreeMap::new();
        for j in &joins {
            by_lane.entry(lane.get(&j.n).copied().unwrap_or(0)).or_default().push(j);
        }
        for (k, joins) in by_lane {
            draw_lane(c, &here, &joins, k as f64 * LANE_MM, &mut out);
        }
        // Pieces that meet on a row become one line, so its dashes run unbroken.
        let mut mine = out.split_off(out_start);
        mine.sort_by(|p, q| p.n.cmp(&q.n).then(p.a.y.total_cmp(&q.a.y)).then(p.a.x.total_cmp(&q.a.x)));
        out.extend(straight_runs(mine));
        out.retain(|p| (p.a.x - p.b.x).hypot(p.a.y - p.b.y) > 1e-9);
    }
    out
}

/// The line pieces of one lane's `joins` among the strip's terminals drawn `here`, `off` above their centres: a line
/// between every two neighbours on a row joined through these bars, and a stub toward a joined terminal drawn elsewhere.
fn draw_lane(c: DeviceId, here: &BTreeMap<Key, Pt>, joins: &[&Join], off: f64, out: &mut Vec<JumperBarPart>) {
    // Terminals joined through any of these bars are one group.
    let mut group: BTreeMap<Key, Key> = BTreeMap::new();
    for j in joins {
        let (a, b) = (root(&group, &j.from), root(&group, &j.to));
        if a != b {
            group.insert(a, b);
        }
    }
    let joined = |k: &Key| joins.iter().any(|j| &j.from == k);
    let bar_of = |a: &Key| joins.iter().find(|j| &j.from == a).map(|j| j.n);
    // Rows: the terminals drawn at one height, left to right, cut into runs where two neighbours are not joined.
    let mut rows: Vec<Vec<(&Key, Pt)>> = Vec::new();
    let mut points: Vec<(&Key, Pt)> = here.iter().map(|(k, p)| (k, *p)).collect();
    points.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x)));
    for (k, p) in points {
        match rows.last_mut() {
            Some(r) if r.last().is_some_and(|(_, q)| (q.y - p.y).abs() < 1e-6) => r.push((k, p)),
            _ => rows.push(vec![(k, p)]),
        }
    }
    let mut run_of: BTreeMap<&Key, usize> = BTreeMap::new();
    let mut lined: BTreeSet<(&Key, bool)> = BTreeSet::new();
    let mut run = 0;
    for r in &rows {
        run += 1;
        for (i, (k, p)) in r.iter().enumerate() {
            if let Some((l, q)) = i.checked_sub(1).and_then(|i| r.get(i)) {
                if joined(l) && joined(k) && root(&group, l) == root(&group, k) {
                    // Two neighbours joined: a line between them, of the bar that joins them, else of the left one's bar, so
                    // it carries on the line before it with its dashes unbroken.
                    let direct = joins.iter().find(|j| j.from == **l && j.to == **k).map(|j| j.n);
                    if let Some(n) = direct.or_else(|| bar_of(l)) {
                        out.push(JumperBarPart { strip: c, n, a: Pt::new(q.x, p.y + off), b: Pt::new(p.x, p.y + off) });
                    }
                    lined.insert((l, true));
                    lined.insert((k, false));
                } else {
                    run += 1;
                }
            }
            run_of.insert(k, run);
        }
    }
    // A terminal joined to one not drawn in its run: a stub toward that side, unless its line already runs there.
    let mut stubs: BTreeMap<(&Key, bool), u32> = BTreeMap::new();
    for j in joins {
        let Some(at) = run_of.get(&j.from) else { continue };
        if run_of.get(&j.to) != Some(at) && !lined.contains(&(&j.from, j.right)) {
            stubs.entry((&j.from, j.right)).or_insert(j.n);
        }
    }
    for ((k, right), n) in stubs {
        let Some(p) = here.get(k) else { continue };
        let (y, to) = (p.y + off, if right { p.x + STUB_MM } else { p.x - STUB_MM });
        out.push(JumperBarPart { strip: c, n, a: Pt::new(p.x.min(to), y), b: Pt::new(p.x.max(to), y) });
    }
}

/// A terminal of a strip: its position label and level.
type Key = (String, u32);

/// One terminal a jumper bar joins to another, and the side of `from` the line leaves toward `to` when `to` is not
/// drawn beside it.
struct Join {
    n: u32,
    from: Key,
    to: Key,
    right: bool,
}

/// The terminals a jumper bar names, as position and level, in strip order then level, each once: a run's positions
/// on its own level, a range of levels each level of its position. Never a level the bar does not name.
fn named_ends(p: &jumper_bars::Positions, order: &[String]) -> Vec<Key> {
    let mut ends: Vec<Key> = Vec::new();
    for (item, sp) in p.0.iter().zip(p.spans()) {
        match sp {
            jumper_bars::Span::Levels { position, lo, hi } => ends.extend((lo..=hi).map(|l| (position.clone(), l))),
            jumper_bars::Span::Positions { level, .. } => {
                let one = jumper_bars::Positions(vec![item.clone()]);
                ends.extend(one.select(order).into_iter().map(|l| (l.clone(), level)));
            }
        }
    }
    ends.sort_by_key(|(l, lv)| (order.iter().position(|o| o == l).unwrap_or(usize::MAX), *lv));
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

/// Each bar on one level's lane over the whole strip, as the plan's: greedy by level, first position, then number; a
/// bar on more than one level takes lane 0.
fn lanes(found: &[(u32, &jumper_bars::Positions)], order: &[String]) -> BTreeMap<u32, usize> {
    let mut spans: Vec<(u32, usize, usize, u32)> = found
        .iter()
        .filter(|(_, p)| p.level().is_some())
        .filter_map(|(n, p)| {
            let sel = p.select(order);
            let first = order.iter().position(|o| Some(&o) == sel.first())?;
            let last = order.iter().position(|o| Some(&o) == sel.last())?;
            Some((p.level().unwrap_or(1), first, last, *n))
        })
        .collect();
    spans.sort_by_key(|(lv, f, _, n)| (*lv, *f, *n));
    let mut ends: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut out = BTreeMap::new();
    for (level, first, last, n) in spans {
        let ends = ends.entry(level).or_default();
        let lane = match ends.iter().position(|e| *e <= first) {
            Some(k) => {
                if let Some(e) = ends.get_mut(k) {
                    *e = last;
                }
                k
            }
            None => {
                ends.push(last);
                ends.len() - 1
            }
        };
        out.insert(n, lane);
    }
    out
}
/// The mean of `pts`: a four-sided terminal's circle centre, or a one-point terminal's point.
fn centre(pts: &[Pt]) -> Pt {
    let n = pts.len().max(1) as f64;
    Pt::new(pts.iter().map(|p| p.x).sum::<f64>() / n, pts.iter().map(|p| p.y).sum::<f64>() / n)
}

/// `parts` with each segment that carries on another of the same jumper bar in the same direction joined to it.
fn straight_runs(parts: Vec<JumperBarPart>) -> Vec<JumperBarPart> {
    let mut out: Vec<JumperBarPart> = Vec::with_capacity(parts.len());
    for p in parts {
        if let Some(last) = out.last_mut()
            && last.strip == p.strip
            && last.n == p.n
            && same(last.b, p.a)
            && in_line(last.a, last.b, p.b)
        {
            last.b = p.b;
            continue;
        }
        out.push(p);
    }
    out
}

fn same(a: Pt, b: Pt) -> bool {
    (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6
}

/// Whether `c` carries on the segment `a`–`b` in its direction.
fn in_line(a: Pt, b: Pt, c: Pt) -> bool {
    let (dx, dy, ex, ey) = (b.x - a.x, b.y - a.y, c.x - b.x, c.y - b.y);
    (dx * ey - dy * ex).abs() < 1e-6 && dx * ex + dy * ey > 0.0
}

/// The hover line of a jumper bar: `-X01 jumper bar 1-4 (4 positions, 1 bar JB-10)`.
pub fn hover(doc: &Document, data: Option<&crate::terminal_strips::strip_model::StripData>, c: DeviceId, n: u32) -> String {
    let tag = crate::devices::tags::tag_words(doc, c);
    let Some(l) = data.and_then(|d| d.acc.jumper_bars.iter().find(|l| l.n == n)) else { return format!("{tag} jumper bar {n}") };
    let bars = if l.bars == 1 { "1 bar".to_string() } else { format!("{} bars", l.bars) };
    let part = l.part_number().map_or_else(String::new, |p| format!(" {p}"));
    // The level a jumper bar runs on (`level N`) when its strip has levels.
    let level = match (l.level, data) {
        (Some(n), Some(d)) => d.rows.iter().find(|r| r.level == n && r.ty.multi()).map(|r| format!("level {}, ", r.level_name)),
        (None, _) => Some("levels of one position, ".to_string()),
        _ => None,
    };
    format!("{tag} jumper bar {} ({}{} positions, {bars}{part})", l.text, level.unwrap_or_default(), l.labels.len())
}
