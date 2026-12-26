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

use std::cell::OnceCell;

use ecad_model::Pt;

use crate::panel::notes::crosses;
use crate::wires::label_grid::{Grid, grown};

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
    #[cfg(feature = "test-counts")]
    crate::dev::count_box();
    a.x >= q.x || p.x >= b.x || a.y >= q.y || p.y >= b.y
}

/// The box round `points`.
pub fn around(points: &[Pt]) -> Box2 {
    points.iter().fold((Pt::new(f64::INFINITY, f64::INFINITY), Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY)), |(lo, hi), p| {
        (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y)))
    })
}

/// The box round all of `boxes`; `None` with none.
pub fn round_all(boxes: impl Iterator<Item = Box2>) -> Option<Box2> {
    boxes.reduce(|a, b| around(&[a.0, a.1, b.0, b.1]))
}

/// `boxes` by where they are.
pub fn boxes_at(boxes: &[Box2]) -> Grid<Box2> {
    let mut at = Grid::default();
    boxes.iter().for_each(|b| at.insert(*b, *b));
    at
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

/// What is on the page already, each thing found by where it is.
struct Ground<'a> {
    around: &'a Around,
    devices: Grid<Box2>,
    texts: Grid<Box2>,
    leaders: Grid<(Pt, Pt)>,
    runs: Grid<Box2>,
    /// The places tried for a label with none in a neat row ([`tries`]).
    tries: OnceCell<Vec<Try>>,
}

impl<'a> Ground<'a> {
    fn new(around: &'a Around) -> Ground<'a> {
        let boxes = |v: &[Box2]| {
            let mut g = Grid::default();
            v.iter().for_each(|b| g.insert(*b, *b));
            g
        };
        let mut leaders = Grid::default();
        around.leaders.iter().for_each(|l| leaders.insert(self::around(&[l.0, l.1]), *l));
        let (devices, texts, runs) = (boxes(&around.devices), boxes(&around.texts), boxes(&around.runs));
        Ground { around, devices, texts, leaders, runs, tries: OnceCell::new() }
    }
}

/// The box round a label and its leader.
fn whole(area: Box2, leader: (Pt, Pt)) -> Box2 {
    around(&[area.0, area.1, leader.0, leader.1])
}

/// Files the label `p` under where it and its leader are.
fn file(placed: &mut Grid<Placed>, p: Placed) {
    placed.insert(whole(p.area, p.leader), p);
}

/// Whether `p` stands off every rail, trunking run and other line, and within the bounds.
fn tidy(p: &Placed, ground: &Ground<'_>) -> bool {
    let own = grown(&p.area, ROOM * ground.around.height);
    let (a, b) = p.area;
    ground.around.bounds.is_none_or(|(lo, hi)| a.x >= lo.x && a.y >= lo.y && b.x <= hi.x && b.y <= hi.y)
        && !ground.runs.any_near(&own, |r| !apart(own, *r))
}

/// Whether `p`, a label of `to`, stands clear of the devices, texts and leaders on the page and of the labels already `placed`; it may
/// stand on a run and a little outside the bounds.
fn stands(p: &Placed, to: Box2, ground: &Ground<'_>, placed: [&Grid<Placed>; 2]) -> bool {
    let around = ground.around;
    let own = grown(&p.area, ROOM * around.height);
    let within = around.bounds.is_none_or(|b| {
        let (lo, hi) = grown(&b, OFF.1 * around.height);
        p.area.0.x >= lo.x && p.area.0.y >= lo.y && p.area.1.x <= hi.x && p.area.1.y <= hi.y
    });
    let named = grown(&to, -TOUCH);
    let (from, to) = p.leader;
    let whole = whole(own, p.leader);
    let runs_over = |b: &Box2| crosses(from, to, b.0, b.1);
    within
        && !ground.devices.any_near(&own, |b| !apart(own, *b))
        && !ground.texts.any_near(&own, |b| !apart(own, *b))
        // From what is named outwards: most often something beside it is in the way.
        && !ground.devices.any_along(to, from, |b| runs_over(b) && apart(named, *b))
        && !ground.texts.any_along(to, from, runs_over)
        && !ground.leaders.any_near(&whole, |l| crosses(l.0, l.1, own.0, own.1) || meet(*l, p.leader))
        && !placed.iter().any(|g| {
            g.any_near(&whole, |o| {
                !apart(own, o.area)
                    || crosses(from, to, o.area.0, o.area.1)
                    || crosses(o.leader.0, o.leader.1, own.0, own.1)
                    || meet(o.leader, p.leader)
            })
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
fn neat(row: &Row<'_>, form: usize, sides: Sides, ground: &Ground<'_>, placed: &Grid<Placed>, least: f64) -> Vec<Option<Placed>> {
    let Row { named: row, edges } = row;
    let around = ground.around;
    let h = around.height;
    let mut out: Vec<Option<Placed>> = vec![None; row.len()];
    let mut own = Grid::default();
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
            if tidy(&p, ground) && stands(&p, row[i].to, ground, [placed, &own]) {
                file(&mut own, p);
                out[i] = Some(p);
            }
        }
    }
    out
}

/// A place tried for a label with none in a neat row: how much further off the row, how far along it, and above it or below.
type Try = (f64, f64, bool);

/// How far along its row a label is tried, in label heights.
const ALONG: f64 = 30.0;

/// Every place tried for labels `h` high, the nearest first.
fn tries(h: f64) -> Vec<Try> {
    let mut places: Vec<Try> = (0..24)
        .flat_map(|up| (-60..=60).map(move |along| (f64::from(up) * 0.6 * h, f64::from(along) * 0.5 * h)))
        .flat_map(|(up, along)| [true, false].map(|above| (up, along, above)))
        .collect();
    places.sort_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)));
    places
}

/// The slopes, sideways over outwards, at which a leader from the middle of the upper (`above`) or lower side of `to` runs into
/// a device beside it before it is `rise` off: ranges in order, none meeting another. A device that `to` overlaps is not in the way.
fn shut(to: Box2, above: bool, rise: f64, ground: &Ground<'_>) -> Vec<(f64, f64)> {
    let named = grown(&to, -TOUCH);
    let wide = ALONG * ground.around.height;
    let (x, y, out) = ((to.0.x + to.1.x) / 2.0, if above { to.1.y } else { to.0.y }, if above { 1.0 } else { -1.0 });
    let far = y + out * rise;
    let beside = ground.devices.near(&(Pt::new(x - wide, y.min(far)), Pt::new(x + wide, y.max(far))));
    let mut slopes: Vec<(f64, f64)> = beside
        .into_iter()
        .filter(|b| apart(named, **b))
        .filter_map(|b| {
            // A little inside its sides: a leader may touch one.
            let (lo, hi) = grown(b, -10.0 * TOUCH);
            let (x0, x1, y0, y1) = (lo.x - x, hi.x - x, (lo.y - y) * out, (hi.y - y) * out);
            let (near, far) = (y0.min(y1).max(0.0), y0.max(y1).min(rise));
            // At the height where it is met first or last, whichever is further to that side.
            let left = if x0 < 0.0 { x0 / near } else { x0 / far };
            let right = if x1 > 0.0 { x1 / near } else { x1 / far };
            (x0 < x1 && near < far).then_some((left, right))
        })
        .collect();
    slopes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut joined: Vec<(f64, f64)> = Vec::new();
    for (a, b) in slopes {
        match joined.last_mut() {
            Some(last) if a < last.1 => last.1 = last.1.max(b),
            _ => joined.push((a, b)),
        }
    }
    joined
}

/// The places for `w` in its shortest form, further off the row or further along it, the nearest first: those whose leader gets
/// past the devices beside `w`.
fn reachable<'g>(w: &'g Wanted, edges: (f64, f64), ground: &'g Ground<'_>) -> impl Iterator<Item = Placed> + 'g {
    let form = w.forms.len().saturating_sub(1);
    let h = ground.around.height;
    let mid = (w.to.0.x + w.to.1.x) / 2.0;
    // Every leader is at least this long outwards.
    let rise = (OFF.0 - ROOM) * h;
    let [up, down] = [true, false].map(|above| shut(w.to, above, rise, ground));
    let open = move |p: &Placed, above: bool| {
        let (from, to) = p.leader;
        let slope = (from.x - to.x) / (from.y - to.y).abs();
        let shut = if above { &up } else { &down };
        let after = shut.partition_point(|s| s.0 < slope);
        after.checked_sub(1).and_then(|i| shut.get(i)).is_none_or(|s| slope >= s.1)
    };
    ground.tries.get_or_init(|| tries(h)).iter().filter_map(move |(off, along, above)| {
        let edge = if *above { edges.1 } else { edges.0 };
        at(w, form, mid + along, edge, OFF.0 * h + off, *above, h).filter(|p| open(p, *above))
    })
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
    let ground = Ground::new(around);
    let mut placed: Grid<Placed> = Grid::default();
    // The named ones by where they are, in `order`.
    let mut waiting: Grid<usize> = Grid::default();
    order.iter().for_each(|i| waiting.insert(wanted[*i].to, *i));
    let mut done = vec![false; wanted.len()];
    let ends = self::around(&wanted.iter().map(|w| &w.to).chain(&around.devices).flat_map(|b| [b.0, b.1]).collect::<Vec<_>>());
    for first in order {
        if done[first] {
            continue;
        }
        // The row: whatever the first one's middle passes through.
        let level = middle(&wanted[first].to);
        let on_row = |b: &Box2| b.0.y <= level && b.1.y >= level;
        let across = (Pt::new(ends.0.x, level), Pt::new(ends.1.x, level));
        let mut row: Vec<usize> =
            waiting.near(&across).into_iter().copied().filter(|i| !done[*i] && (*i == first || on_row(&wanted[*i].to))).collect();
        row.iter().for_each(|i| done[*i] = true);
        row.sort_by(|a, b| wanted[*a].to.0.x.total_cmp(&wanted[*b].to.0.x));
        let named: Vec<&Wanted> = row.iter().map(|i| &wanted[*i]).collect();
        let edges = ground
            .devices
            .near(&across)
            .into_iter()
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
                .map(|(off, sides)| neat(&row_of, 0, sides, &ground, &placed, off))
                .find(|got| got.iter().all(|p| p.as_ref().is_some_and(clear)));
        }
        for (form, sides) in tries.filter(|_| best.is_none()).collect::<Vec<_>>() {
            let got = neat(&row_of, form, sides, &ground, &placed, OFF.0);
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
        let mut own = Grid::default();
        got.iter().flatten().for_each(|p| file(&mut own, *p));
        // The nearest tidy place of each that has none; once all have been asked, the nearest there is.
        let mut untidy: Vec<(usize, Vec<Placed>)> = Vec::new();
        for (i, w) in named.iter().enumerate().filter(|(i, _)| got[*i].is_none()).collect::<Vec<_>>() {
            let mut kept = Vec::new();
            for p in reachable(w, edges, &ground).filter(|p| stands(p, w.to, &ground, [&placed, &own])) {
                if tidy(&p, &ground) {
                    got[i] = Some(p);
                    break;
                }
                kept.push(p);
            }
            match got[i] {
                Some(p) => file(&mut own, p),
                None => untidy.push((i, kept)),
            }
        }
        for (i, places) in untidy {
            got[i] = places.into_iter().find(|p| stands(p, named[i].to, &ground, [&placed, &own]));
            got[i].into_iter().for_each(|p| file(&mut own, p));
        }
        for (i, p) in row.into_iter().zip(got) {
            p.into_iter().for_each(|p| file(&mut placed, p));
            out[i] = p;
        }
    }
    out
}

/// The part of the run `r` a leader goes to: along it, the first stretch with no device of `devices` on it that is
/// longer than it is wide, else the longest; all of it when they cover it.
pub fn free_stretch(r: Box2, devices: &Grid<Box2>) -> Box2 {
    let level = r.1.x - r.0.x >= r.1.y - r.0.y;
    let along = |p: Pt| if level { p.x } else { p.y };
    let wide = if level { r.1.y - r.0.y } else { r.1.x - r.0.x };
    let mut taken: Vec<(f64, f64)> = devices.near(&r).into_iter().filter(|d| !apart(**d, r)).map(|d| (along(d.0), along(d.1))).collect();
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
