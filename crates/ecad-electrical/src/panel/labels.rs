//! Labels a panel layout page writes beside what they name, each with a leader line to it: a device's tag that does not
//! fit in its footprint, a rail's name or a trunking run's size with no room at its own place.
//!
//! # Semantics
//! - What is named and stands in one row is labelled together: the labels spread along one line above the row, else below
//!   it, else half above and half below, each as near its own as the others allow.
//! - A label may come in several forms, the fullest first (a tag over `size?`, the tag alone). A row takes the
//!   fullest that fits it neatly.
//! - No label overlaps a device, a text or another label; no leader runs through one, or crosses another leader (the
//!   notes' own test, [`crate::panel::notes`]). A leader does cross a device that what it names stands before or behind:
//!   there is no other way out. Labels keep off rails, trunking and other lines while there is room.
//! - Placed by rule from what the page shows; nothing is stored. A label with no place anywhere is `None`: the page
//!   writes it another way, never leaves it out.

use ecad_model::Pt;

use crate::panel::notes::crosses;

/// An upright box on the page: its lower left and upper right corners.
pub type Box2 = (Pt, Pt);

/// From a row to its labels, in label heights: at least, and at most (a wider spread stands further off, so its leaders
/// stay steep).
const OFF: (f64, f64) = (1.6, 6.0);
/// How far sideways a neat row moves a label, in label heights.
const REACH: f64 = 5.0;
/// How far sideways a balloon with a straight leader stands, and how far off its row balloons are tried, in label heights.
const STRAIGHT: f64 = 0.8;
const BALLOONS_OFF: [f64; 3] = [1.0, 3.0, 5.0];
/// Round a label, in label heights.
const ROOM: f64 = 0.35;

/// Something to label, page units.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    /// What the leader goes to.
    pub to: Box2,
    /// The label's width and height in each of its forms, the fullest first.
    pub forms: Vec<(f64, f64)>,
}

/// What is on the page already, page units.
#[derive(Debug, Clone, Default)]
pub struct Around {
    pub devices: Vec<Box2>,
    pub texts: Vec<Box2>,
    /// Leaders already drawn.
    pub leaders: Vec<(Pt, Pt)>,
    /// Rails, trunking and other lines: kept off while there is room.
    pub runs: Vec<Box2>,
    /// Where labels may stand.
    pub bounds: Option<Box2>,
    /// The height of a line of text.
    pub height: f64,
    /// Balloons: what no leader runs over while there is room. A row of them first tries places with straight leaders,
    /// near the row, then further off.
    pub balloons: Option<Vec<Box2>>,
}

/// Where a label stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    /// Which of its forms.
    pub form: usize,
    pub area: Box2,
    /// From the label to what it names.
    pub leader: (Pt, Pt),
}

/// Whether two boxes do not overlap.
pub fn apart((a, b): Box2, (p, q): Box2) -> bool {
    a.x >= q.x || p.x >= b.x || a.y >= q.y || p.y >= b.y
}

/// The box round `points`.
pub fn around(points: &[Pt]) -> Box2 {
    points.iter().fold((Pt::new(f64::INFINITY, f64::INFINITY), Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY)), |(lo, hi), p| {
        (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y)))
    })
}

fn grown((a, b): Box2, by: f64) -> Box2 {
    (Pt::new(a.x - by, a.y - by), Pt::new(b.x + by, b.y + by))
}

/// Whether segments `a` and `b` meet.
fn meet(a: (Pt, Pt), b: (Pt, Pt)) -> bool {
    let side = |(p, q): (Pt, Pt), r: Pt| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    side(a, b.0) * side(a, b.1) < 0.0 && side(b, a.0) * side(b, a.1) < 0.0
}

/// The label of form `form` centred at `x`, its near edge `off` from the row's edge `edge`, above it or below.
fn at(w: &Wanted, form: usize, x: f64, edge: f64, off: f64, above: bool, height: f64) -> Option<Placed> {
    let (wide, high) = *w.forms.get(form)?;
    let y = if above { edge + off } else { edge - off - high };
    let area = (Pt::new(x - wide / 2.0, y), Pt::new(x + wide / 2.0, y + high));
    // From the label's near edge, over what it names, to that thing's own near edge.
    let mid = (w.to.0.x + w.to.1.x) / 2.0;
    let gap = ROOM * height;
    let from = Pt::new(mid.clamp(area.0.x, area.1.x), if above { area.0.y - gap } else { area.1.y + gap });
    let to = Pt::new(mid, if above { w.to.1.y } else { w.to.0.y });
    Some(Placed { form, area, leader: (from, to) })
}

/// How much two devices side by side may overlap by rounding, page units.
const TOUCH: f64 = 1e-6;

/// Whether `p`, a label of `to`, stands clear of `around` and of the labels already `placed`; with `loose`, it may stand on a run and a
/// little outside the bounds.
fn stands(p: &Placed, to: Box2, around: &Around, placed: &[Placed], loose: bool) -> bool {
    let room = ROOM * around.height;
    let own = grown(p.area, room);
    let within = around.bounds.is_none_or(|b| {
        let (lo, hi) = if loose { grown(b, OFF.1 * around.height) } else { b };
        p.area.0.x >= lo.x && p.area.0.y >= lo.y && p.area.1.x <= hi.x && p.area.1.y <= hi.y
    });
    let named = grown(to, -TOUCH);
    let (from, to) = p.leader;
    let runs_over = |b: &Box2| crosses(from, to, b.0, b.1);
    within
        && around.devices.iter().all(|b| apart(own, *b) && (!runs_over(b) || !apart(named, *b)))
        && around.texts.iter().all(|b| apart(own, *b) && !runs_over(b))
        && around.leaders.iter().all(|l| !crosses(l.0, l.1, own.0, own.1) && !meet(*l, p.leader))
        && (loose || around.runs.iter().all(|b| apart(own, *b)))
        && placed.iter().all(|o| {
            apart(own, o.area)
                && !crosses(from, to, o.area.0, o.area.1)
                && !crosses(o.leader.0, o.leader.1, own.0, own.1)
                && !meet(o.leader, p.leader)
        })
}

/// Centres as near `wanted` (left to right) as labels of `widths`, `gap` apart, allow between `lo` and `hi`; `None` when
/// they do not fit there.
fn spread(wanted: &[f64], widths: &[f64], gap: f64, bounds: Option<(f64, f64)>) -> Option<Vec<f64>> {
    // Each label's place in the tightest row; what is left to choose never goes down from one to the next.
    let mut tight = Vec::with_capacity(widths.len());
    let mut x = 0.0;
    for (i, w) in widths.iter().enumerate() {
        x += if i == 0 { 0.0 } else { w / 2.0 + gap };
        tight.push(x);
        x += w / 2.0;
    }
    // Neighbours that push each other share the mean of what they want.
    let mut groups: Vec<(f64, usize)> = Vec::new();
    for (w, t) in wanted.iter().zip(&tight) {
        let mut g = (w - t, 1);
        while let Some(last) = groups.last().copied().filter(|l| l.0 > g.0) {
            groups.pop();
            g = ((last.0 * last.1 as f64 + g.0 * g.1 as f64) / (last.1 + g.1) as f64, last.1 + g.1);
        }
        groups.push(g);
    }
    let shift = groups.into_iter().flat_map(|(v, n)| std::iter::repeat_n(v, n));
    let (Some(first), Some(last), Some(end)) = (widths.first(), widths.last(), tight.last()) else { return Some(Vec::new()) };
    let (lo, hi) = bounds.map_or((f64::NEG_INFINITY, f64::INFINITY), |(lo, hi)| (lo + first / 2.0, hi - last / 2.0 - end));
    (lo <= hi).then(|| shift.zip(&tight).map(|(s, t)| s.clamp(lo, hi) + t).collect())
}

/// The sides a neat row is tried on.
#[derive(Clone, Copy)]
enum Sides {
    Above,
    Below,
    Both,
}

/// What is labelled in one row, left to right.
struct Row<'a> {
    named: Vec<&'a Wanted>,
    /// The row's lower and upper edge.
    edges: (f64, f64),
}

/// One row's labels in form `form`, spread on `sides`, `least` label heights or more off the row; `None` in place of one
/// that does not stand there.
fn neat(row: &Row<'_>, form: usize, sides: Sides, around: &Around, placed: &[Placed], least: f64) -> Vec<Option<Placed>> {
    let Row { named: row, edges } = row;
    let h = around.height;
    let mut out: Vec<Option<Placed>> = vec![None; row.len()];
    for above in [true, false] {
        let on: Vec<usize> = (0..row.len())
            .filter(|i| match sides {
                Sides::Above => above,
                Sides::Below => !above,
                Sides::Both => (i % 2 == 0) == above,
            })
            .collect();
        let form_of = |i: usize| form.min(row[i].forms.len().saturating_sub(1));
        let mids: Vec<f64> = on.iter().map(|i| (row[*i].to.0.x + row[*i].to.1.x) / 2.0).collect();
        let widths: Vec<f64> = on.iter().filter_map(|i| row[*i].forms.get(form_of(*i))).map(|f| f.0).collect();
        let bounds = around.bounds.map(|b| (b.0.x, b.1.x));
        let Some(centres) = spread(&mids, &widths, 2.0 * ROOM * h, bounds) else { continue };
        let far = centres.iter().zip(&mids).map(|(c, m)| (c - m).abs()).fold(0.0, f64::max);
        let off = (0.4 * far).clamp(least * h, OFF.1 * h);
        for (i, x) in on.into_iter().zip(centres) {
            let Some(p) = at(row[i], form_of(i), x, if above { edges.1 } else { edges.0 }, off, above, h) else { continue };
            let before: Vec<Placed> = placed.iter().copied().chain(out.iter().flatten().copied()).collect();
            if stands(&p, row[i].to, around, &before, false) {
                out[i] = Some(p);
            }
        }
    }
    out
}

/// The nearest place for `w` in its shortest form, further off the row or further along it.
fn nearest(w: &Wanted, edges: (f64, f64), around: &Around, placed: &[Placed], loose: bool) -> Option<Placed> {
    let form = w.forms.len().checked_sub(1)?;
    let h = around.height;
    let mid = (w.to.0.x + w.to.1.x) / 2.0;
    let mut places: Vec<(f64, f64, f64, bool)> = (0..24)
        .flat_map(|up| (-60..=60).map(move |along| (f64::from(up) * 0.6 * h, f64::from(along) * 0.5 * h)))
        .flat_map(|(up, along)| [true, false].map(|above| (up.hypot(along), up, along, above)))
        .collect();
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    places
        .into_iter()
        .filter_map(|(_, up, along, above)| at(w, form, mid + along, if above { edges.1 } else { edges.0 }, OFF.0 * h + up, above, h))
        .find(|p| stands(p, w.to, around, placed, loose))
}

/// How far a label stands from right above or below what it names.
fn aside(p: &Placed) -> f64 {
    ((p.area.0.x + p.area.1.x) / 2.0 - p.leader.1.x).abs()
}

/// A place for each of `wanted`, in its order.
pub fn place(wanted: &[Wanted], around: &Around) -> Vec<Option<Placed>> {
    let middle = |b: &Box2| (b.0.y + b.1.y) / 2.0;
    let mut order: Vec<usize> = (0..wanted.len()).collect();
    order.sort_by(|a, b| middle(&wanted[*b].to).total_cmp(&middle(&wanted[*a].to)));
    let mut out: Vec<Option<Placed>> = vec![None; wanted.len()];
    let mut placed: Vec<Placed> = Vec::new();
    while let Some(first) = order.first().copied() {
        // The row: whatever the first one's middle passes through.
        let level = middle(&wanted[first].to);
        let on_row = |b: &Box2| b.0.y <= level && b.1.y >= level;
        let (mut row, rest): (Vec<usize>, Vec<usize>) = order.iter().partition(|i| **i == first || on_row(&wanted[**i].to));
        order = rest;
        row.sort_by(|a, b| wanted[*a].to.0.x.total_cmp(&wanted[*b].to.0.x));
        let named: Vec<&Wanted> = row.iter().map(|i| &wanted[*i]).collect();
        let edges = around
            .devices
            .iter()
            .filter(|b| on_row(b))
            .chain(named.iter().map(|w| &w.to))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), b| (lo.min(b.0.y), hi.max(b.1.y)));
        let forms = named.iter().map(|w| w.forms.len()).max().unwrap_or(0);
        let tries = (0..forms).flat_map(|f| [Sides::Above, Sides::Below, Sides::Both].map(|s| (f, s)));
        let row_of = Row { named, edges };
        let mut best: Option<Vec<Option<Placed>>> = None;
        if let Some(over) = &around.balloons {
            let clear = |p: &Placed| aside(p) <= STRAIGHT * around.height && over.iter().all(|b| !crosses(p.leader.0, p.leader.1, b.0, b.1));
            best = BALLOONS_OFF
                .into_iter()
                .flat_map(|off| [Sides::Above, Sides::Below, Sides::Both].map(|s| (off, s)))
                .map(|(off, sides)| neat(&row_of, 0, sides, around, &placed, off))
                .find(|got| got.iter().all(|p| p.as_ref().is_some_and(clear)));
        }
        for (form, sides) in tries.filter(|_| best.is_none()).collect::<Vec<_>>() {
            let got = neat(&row_of, form, sides, around, &placed, OFF.0);
            if got.iter().all(|p| p.as_ref().is_some_and(|p| aside(p) <= REACH * around.height)) {
                best = Some(got);
                break;
            }
            // Else the most labels, in the shortest form.
            let count = |v: &[Option<Placed>]| v.iter().flatten().count();
            if form + 1 == forms && best.as_ref().is_none_or(|b| count(&got) > count(b)) {
                best = Some(got);
            }
        }
        let Row { named, edges } = row_of;
        let mut got = best.unwrap_or_else(|| vec![None; named.len()]);
        for loose in [false, true] {
            for i in 0..named.len() {
                if got[i].is_none() {
                    let before: Vec<Placed> = placed.iter().copied().chain(got.iter().flatten().copied()).collect();
                    got[i] = nearest(named[i], edges, around, &before, loose);
                }
            }
        }
        for (i, p) in row.into_iter().zip(got) {
            placed.extend(p);
            out[i] = p;
        }
    }
    out
}

/// The part of the run `r` a leader goes to: along it, the first stretch with no device of `devices` on it that is
/// longer than it is wide, else the longest; all of it when they cover it.
pub fn free_stretch(r: Box2, devices: &[Box2]) -> Box2 {
    let level = r.1.x - r.0.x >= r.1.y - r.0.y;
    let along = |p: Pt| if level { p.x } else { p.y };
    let wide = if level { r.1.y - r.0.y } else { r.1.x - r.0.x };
    let mut taken: Vec<(f64, f64)> = devices.iter().filter(|d| !apart(**d, r)).map(|d| (along(d.0), along(d.1))).collect();
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut free = Vec::new();
    let mut from = along(r.0);
    for (a, b) in taken {
        free.push((from, a));
        from = from.max(b);
    }
    free.push((from, along(r.1)));
    let long = |s: &(f64, f64)| s.1 - s.0;
    let longest = free.iter().copied().max_by(|a, b| long(a).total_cmp(&long(b)));
    let Some((a, b)) = free.iter().copied().find(|s| long(s) > wide).or(longest).filter(|s| long(s) > 0.0) else { return r };
    if level { (Pt::new(a, r.0.y), Pt::new(b, r.1.y)) } else { (Pt::new(r.0.x, a), Pt::new(r.1.x, b)) }
}
