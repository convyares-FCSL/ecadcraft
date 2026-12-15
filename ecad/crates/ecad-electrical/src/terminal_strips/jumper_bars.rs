//! Jumper bar lines: the dashed line a strip's jumper bar draws through its
//! terminals on every page that shows them. Derived on every draw of the page, never stored and
//! never edited as geometry; erasing one deletes its jumper bar.
//!
//! # Semantics
//! - Through the jumper bar's terminals on this page in plan order; between two that are not in one
//!   row or column, an orthogonal dog-leg.
//! - A terminal drawn as a circle with a point on each side is never crossed: the line runs from circle to
//!   circle, edge to edge, as a wire does.
//! - Lane `k` (from the strip's jumper bars, greedy by first position then number, as the plan's) is
//!   offset `k × 1.5 mm` up for a horizontal row, left for a vertical one.
//! - Where the jumper bar goes on past the first or last terminal shown here, a 4 mm stub in the line's
//!   direction; one terminal shown: a stub to the right.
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
pub const STUB_MM: f64 = 4.0;
/// The layer the lines are drawn on.
pub const LAYER: &str = "ecad.jumper_bar";
/// Said when a jumper bar line is moved or stretched.
pub const JUMPER_BAR_DERIVED: &str = "A jumper bar line is drawn from its jumper bar: select it and use Extend, Shorten, Split or Delete (Jumper), or erase it to delete the jumper bar.";

/// One segment of a jumper bar line.
#[derive(Debug, Clone, PartialEq)]
pub struct JumperBarPart {
    pub strip: DeviceId,
    pub n: u32,
    pub a: Pt,
    pub b: Pt,
}

fn stub(p: Pt, toward: Pt, back: bool) -> Pt {
    let (dx, dy) = (toward.x - p.x, toward.y - p.y);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-9 || !len.is_finite() {
        return Pt::new(p.x + STUB_MM, p.y);
    }
    let s = if back { -STUB_MM } else { STUB_MM };
    Pt::new(p.x + dx / len * s, p.y + dy / len * s)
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
        let found: Vec<(u32, &jumper_bars::Positions)> = jumper_bars::of(comp).map(|(n, j)| (n, &j.positions)).collect();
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
        let rings: Vec<Pt> = drawn.values().filter(|v| v.len() == EDGES).map(|v| centre(v)).collect();
        let here: BTreeMap<(String, u32), Pt> = drawn.iter().map(|(k, v)| (k.clone(), centre(v))).collect();
        // Every segment leaves a terminal's circle at its edge and never runs inside it.
        let out_start = out.len();
        // Cross-level jumper bars: a dog-leg between the levels shown, else stubs.
        for (n, p) in &found {
            for sp in p.spans() {
                let jumper_bars::Span::Levels { position, lo, hi } = sp else { continue };
                let pts: Vec<Pt> = (lo..=hi).filter_map(|l| here.get(&(position.clone(), l)).copied()).collect();
                if pts.len() >= 2 {
                    for w in pts.windows(2) {
                        let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
                        let knee = Pt::new(a.x + STUB_MM, a.y);
                        let knee2 = Pt::new(a.x + STUB_MM, b.y);
                        out.push(JumperBarPart { strip: c, n: *n, a: *a, b: knee });
                        out.push(JumperBarPart { strip: c, n: *n, a: knee, b: knee2 });
                        out.push(JumperBarPart { strip: c, n: *n, a: knee2, b: *b });
                    }
                } else if let Some(a) = pts.first() {
                    out.push(JumperBarPart { strip: c, n: *n, a: *a, b: Pt::new(a.x + STUB_MM, a.y) });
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
            let shown: Vec<(usize, Pt)> = sel.iter().enumerate().filter_map(|(i, l)| here.get(&(l.clone(), level)).map(|p| (i, *p))).collect();
            let (Some((fi, fp)), Some((li, lp))) = (shown.first().copied(), shown.last().copied()) else { continue };
            let horizontal = shown.len() < 2 || (lp.x - fp.x).abs() >= (lp.y - fp.y).abs();
            let off = lane as f64 * LANE_MM;
            let shift = |p: Pt| if horizontal { Pt::new(p.x, p.y + off) } else { Pt::new(p.x - off, p.y) };
            let mut seg = |a: Pt, b: Pt| out.push(JumperBarPart { strip: c, n, a: shift(a), b: shift(b) });
            for w in shown.windows(2) {
                let (Some((_, a)), Some((_, b))) = (w.first(), w.get(1)) else { continue };
                if (a.x - b.x).abs() < 1e-6 || (a.y - b.y).abs() < 1e-6 {
                    seg(*a, *b);
                } else {
                    let knee = if horizontal { Pt::new(b.x, a.y) } else { Pt::new(a.x, b.y) };
                    seg(*a, knee);
                    seg(knee, *b);
                }
            }
            // Continuation stubs where the jumper bar goes on beyond what this page shows.
            if shown.len() == 1 {
                if sel.len() > 1 {
                    let to = if horizontal { Pt::new(fp.x + 1.0, fp.y) } else { Pt::new(fp.x, fp.y + 1.0) };
                    seg(fp, stub(fp, to, false));
                }
                continue;
            }
            if fi > 0 {
                seg(fp, stub(fp, lp, true));
            }
            if li + 1 < sel.len() {
                seg(lp, stub(lp, fp, true));
            }
        }
        for part in out.iter_mut().skip(out_start) {
            for ring in &rings {
                part.a = leave(part.a, part.b, *ring);
                part.b = leave(part.b, part.a, *ring);
            }
        }
        out.retain(|p| (p.a.x - p.b.x).hypot(p.a.y - p.b.y) > 1e-9);
    }
    out
}

/// The points of a terminal drawn with one on each side of its circle.
const EDGES: usize = 4;

/// The mean of `pts`: a four-sided terminal's circle centre, or a one-point terminal's point.
fn centre(pts: &[Pt]) -> Pt {
    let n = pts.len().max(1) as f64;
    Pt::new(pts.iter().map(|p| p.x).sum::<f64>() / n, pts.iter().map(|p| p.y).sum::<f64>() / n)
}

/// `from` moved toward `to` to where the segment leaves the terminal circle at `ring`; `from` itself when it is
/// outside the circle.
fn leave(from: Pt, to: Pt, ring: Pt) -> Pt {
    let r = crate::symbols::printed::TERMINAL_RADIUS;
    let (fx, fy) = (from.x - ring.x, from.y - ring.y);
    if fx * fx + fy * fy >= r * r - 1e-12 {
        return from;
    }
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let a = dx * dx + dy * dy;
    if a < 1e-18 {
        return from;
    }
    // |from + t·d − ring| = r, the root past `from`.
    let b = 2.0 * (fx * dx + fy * dy);
    let cc = fx * fx + fy * fy - r * r;
    let t = ((-b + (b * b - 4.0 * a * cc).max(0.0).sqrt()) / (2.0 * a)).min(1.0);
    Pt::new(from.x + t * dx, from.y + t * dy)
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
