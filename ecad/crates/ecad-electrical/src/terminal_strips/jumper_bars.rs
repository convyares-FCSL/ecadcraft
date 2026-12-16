//! Jumper bar lines: the short dashed pieces a strip's jumper bar draws at its terminals on every page that shows
//! them. Derived on every draw of the page, never stored and never edited as geometry; erasing one deletes its jumper
//! bar.
//!
//! # Semantics
//! - Local to each terminal, never routed: each terminal of the bar drawn on the page draws a level piece at its
//!   centre height, to the left when the bar joins it to the position before it in strip order, to the right when to
//!   the position after it, both ways when both, and none past a bar's end.
//! - A piece reaches halfway to its neighbour when that neighbour is drawn beside it on the row (same height, at most
//!   nothing of that level between, however far apart), so neighbours join into one line through their centres;
//!   otherwise it is a [`STUB_MM`] stub toward that side. No elbows, and no line between rows or pages.
//! - Levels of one position joined by a bar: each level shown draws a stub to its right.
//! - Lane `k` (from the strip's jumper bars, greedy by first position then number, as the plan's) is offset
//!   `k × 1.5 mm` up.
//!
//! # Update map
//! The lines of a page are part of its projection, which is redrawn when an op touches the page
//! (`crate::project::pages_touched`): a strip edit (its jumper bars, a `ModifyDevice`) touches the strip's pages,
//! a terminal symbol's move its page; nothing else draws them.

use std::collections::BTreeMap;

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
        // Cross-level jumper bars (levels of one position): each level shown draws a stub to its right.
        for (n, p) in &found {
            for sp in p.spans() {
                let jumper_bars::Span::Levels { position, lo, hi } = sp else { continue };
                for at in (lo..=hi).filter_map(|l| here.get(&(position.clone(), l)).copied()) {
                    out.push(JumperBarPart { strip: c, n: *n, a: at, b: Pt::new(at.x + STUB_MM, at.y) });
                }
            }
        }
        // Lanes over the whole strip, as the plan's, per level.
        let mut spans: Vec<(u32, usize, usize, u32, Vec<String>)> = found
            .iter()
            .filter(|(_, p)| !p.crosses_levels())
            .filter_map(|(n, p)| {
                let level = p.level().unwrap_or(1);
                let sel: Vec<String> = p.select(&order).into_iter().cloned().collect();
                let first = order.iter().position(|o| Some(o) == sel.first())?;
                let last = order.iter().position(|o| Some(o) == sel.last())?;
                Some((level, first, last, *n, sel))
            })
            .collect();
        spans.sort_by_key(|(lv, f, _, n, _)| (*lv, *f, *n));
        let mut lanes_of: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (level, first, last, n, sel) in spans {
            let lanes = lanes_of.entry(level).or_default();
            let lane = match lanes.iter().position(|e| *e < first) {
                Some(k) => {
                    if let Some(e) = lanes.get_mut(k) {
                        *e = last;
                    }
                    k
                }
                None => {
                    lanes.push(last);
                    lanes.len() - 1
                }
            };
            let off = lane as f64 * LANE_MM;
            // Each terminal of the bar drawn here: a piece from its centre toward the positions it is jumpered to, to
            // halfway to that neighbour when it is drawn beside it on the row, else a stub.
            let at = |i: usize| sel.get(i).and_then(|l| here.get(&(l.clone(), level))).copied();
            for (i, p) in (0..sel.len()).filter_map(|i| at(i).map(|p| (i, p))) {
                let y = p.y + off;
                if let Some(prev) = i.checked_sub(1) {
                    let to = match at(prev).filter(|q| beside(&here, level, *q, p)) {
                        Some(q) => (q.x + p.x) / 2.0,
                        None => p.x - STUB_MM,
                    };
                    out.push(JumperBarPart { strip: c, n, a: Pt::new(to, y), b: Pt::new(p.x, y) });
                }
                if i + 1 < sel.len() {
                    let to = match at(i + 1).filter(|q| beside(&here, level, p, *q)) {
                        Some(q) => (q.x + p.x) / 2.0,
                        None => p.x + STUB_MM,
                    };
                    out.push(JumperBarPart { strip: c, n, a: Pt::new(p.x, y), b: Pt::new(to, y) });
                }
            }
        }
        // Pieces that meet on a row become one line, so its dashes run unbroken.
        let mine = out.split_off(out_start);
        out.extend(straight_runs(mine));
        out.retain(|p| (p.a.x - p.b.x).hypot(p.a.y - p.b.y) > 1e-9);
    }
    out
}

/// Whether the terminals of level `level` drawn at `left` and `right` sit beside each other on one row: left to right at
/// the same height, with no other terminal of that level drawn between them.
fn beside(here: &BTreeMap<(String, u32), Pt>, level: u32, left: Pt, right: Pt) -> bool {
    let row = (left.y - right.y).abs() < 1e-6 && right.x > left.x;
    row && !here.iter().any(|((_, l), p)| *l == level && (p.y - left.y).abs() < 1e-6 && p.x > left.x + 1e-6 && p.x < right.x - 1e-6)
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
