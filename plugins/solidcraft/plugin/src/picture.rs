//! The lines SolidCraft draws of one part, read from its SVG, joined up and with its small gaps closed.
//!
//! # Semantics
//! - A view's SVG holds paths of straight lines and arcs in sheet millimetres, y down. [`read`] gives them y up, as the caller
//!   places them.
//! - Pieces of one straight line or one circle that meet are one line. A curve of another kind comes as a chain of short straight
//!   pieces; it stays a chain, thinned to within [`CHAIN_MM`].
//! - SolidCraft leaves small gaps where an edge lies exactly behind or beside another ([`MAX_GAP_MM`] at most). One of up to
//!   [`SURE_GAP_MM`] is closed. A longer one is closed only when the part, drawn from a thousandth to one side (a *witness*), has a
//!   line all along it, as a gap may also be real.
//!
//! Excludes: the outline (`silhouette`).

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

use crate::part_view::{Line, Mm};

/// The longest gap looked at, and the longest closed without a witness.
const MAX_GAP_MM: f64 = 2.0;
const SURE_GAP_MM: f64 = 0.101;
/// How far a thinned chain may lie from the curve it follows.
const CHAIN_MM: f64 = 0.05;
/// Pieces this near are one.
const MEETS_MM: f64 = 0.005;
/// How far beside a gap a witness's line may run.
const WITNESS_MM: f64 = 0.1;
/// A straight piece this long, or level or upright, is a line and not a step of a curve.
const STRAIGHT_MM: f64 = 0.3;

/// A piece of a view. An arc runs anticlockwise from the angle `from` to `to`, at most once round.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    Line { a: Mm, b: Mm },
    Arc { centre: Mm, radius: f64, from: f64, to: f64 },
}

/// A square root is one instruction of WebAssembly, and `hypot` a routine of its own: this is asked more than anything else.
pub(crate) fn length(d: Mm) -> f64 {
    (d[0] * d[0] + d[1] * d[1]).sqrt()
}

pub(crate) fn distance(a: Mm, b: Mm) -> f64 {
    length([a[0] - b[0], a[1] - b[1]])
}

pub(crate) fn on_circle(centre: Mm, radius: f64, angle: f64) -> Mm {
    [centre[0] + radius * angle.cos(), centre[1] + radius * angle.sin()]
}

/// The path pieces of the view in `svg`, each point given to `place` in sheet millimetres, y up from the sheet's bottom.
/// `place` may shift and turn, not mirror; `turned` is the angle it turns by.
///
/// # Errors
/// In words, for anything but the paths SolidCraft writes.
pub fn read(svg: &str, place: &dyn Fn(Mm) -> Mm, turned: f64) -> Result<Vec<Curve>, String> {
    let after = |text: &'_ str, key: &str| text.find(key).map(|i| i + key.len());
    let height = after(svg, " height=\"").and_then(|i| svg.get(i..)).and_then(|s| s.split('"').next());
    let height: f64 = height.and_then(|h| h.trim_end_matches("mm").parse().ok()).ok_or("the sheet has no height")?;
    let view = after(svg, "data-kind=\"view\"").and_then(|i| svg.get(i..)).and_then(|s| s.split("</g>").next()).ok_or("there is no view on it")?;
    let mut out = Vec::new();
    for d in view.split(" d=\"").skip(1).filter_map(|s| s.split('"').next()) {
        path(d, height, place, turned, &mut out)?;
    }
    Ok(out)
}

fn path(d: &str, height: f64, place: &dyn Fn(Mm) -> Mm, turned: f64, out: &mut Vec<Curve>) -> Result<(), String> {
    let (mut at, mut first) = ([0.0; 2], [0.0; 2]);
    let mut line = |a: Mm, b: Mm| {
        let (a, b) = (place(a), place(b));
        if distance(a, b) > 1e-4 {
            out.push(Curve::Line { a, b });
        }
    };
    let mut arcs = Vec::new();
    let mut numbers: Vec<f64> = Vec::new();
    let mut rest = d.trim();
    while let Some(kind) = rest.chars().next() {
        rest = rest.get(kind.len_utf8()..).unwrap_or_default();
        numbers.clear();
        loop {
            rest = rest.trim_start_matches([' ', ',']);
            if !rest.starts_with(|c: char| c == '-' || c.is_ascii_digit()) {
                break;
            }
            let (number, after) = number(rest).ok_or_else(|| format!("a path has a number that is none: {kind}"))?;
            numbers.push(number);
            rest = after;
        }
        let point = |x: f64, y: f64| [x, height - y];
        match (kind, numbers.as_slice()) {
            ('M', [x, y]) => {
                at = point(*x, *y);
                first = at;
            }
            ('L', many) if many.len() % 2 == 0 => {
                for p in many.as_chunks::<2>().0 {
                    let to = point(p[0], p[1]);
                    line(at, to);
                    at = to;
                }
            }
            ('Z', []) => {
                line(at, first);
                at = first;
            }
            ('A', [rx, ry, _, large, sweep, x, y]) if (rx - ry).abs() < 1e-3 => {
                let to = point(*x, *y);
                // The sweep is told with y down: 1 there is clockwise here.
                arcs.extend(arc(at, to, *rx, *large != 0.0, *sweep == 0.0));
                at = to;
            }
            _ => return Err(format!("a path has a step the plugin does not read: {kind}")),
        }
    }
    out.extend(arcs.into_iter().map(|(centre, radius, from, to)| Curve::Arc { centre: place(centre), radius, from: from + turned, to: to + turned }));
    Ok(())
}

/// The number `text` starts with, and what follows it. Most of a view is numbers, and all but a few have so few digits that they are one
/// whole number over a power of ten, both exact, which takes a fraction of the time and gives the same.
fn number(text: &str) -> Option<(f64, &str)> {
    let (mut whole, mut places, mut digits, mut has_point, mut end) = (0u64, 0usize, 0usize, false, text.len());
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'0'..=b'9' => {
                digits += 1;
                places += usize::from(has_point);
                whole = whole.wrapping_mul(10).wrapping_add(u64::from(b - b'0'));
            }
            b'.' if !has_point => has_point = true,
            b'-' if i == 0 => {}
            b'e' | b'E' => digits += EXACT_DIGITS,
            b'-' | b'+' if digits > EXACT_DIGITS => {}
            _ => {
                end = i;
                break;
            }
        }
    }
    let (number, rest) = text.split_at_checked(end)?;
    if digits > EXACT_DIGITS {
        return Some((number.parse().ok()?, rest));
    }
    let value = whole as f64 / TENS.get(places)?;
    (digits > 0).then_some((if number.starts_with('-') { -value } else { value }, rest))
}

/// Digits of a whole number that is always exact, and the powers of ten so many places take.
const EXACT_DIGITS: usize = 15;
const TENS: [f64; EXACT_DIGITS + 1] = [1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15];

/// The arc from `a` to `b`: its centre, radius and angles, anticlockwise.
fn arc(a: Mm, b: Mm, radius: f64, large: bool, anticlockwise: bool) -> Option<(Mm, f64, f64, f64)> {
    let half = distance(a, b) / 2.0;
    if half < 1e-6 || radius < 1e-6 {
        return None;
    }
    let up = (radius * radius - half * half).max(0.0).sqrt() * if large == anticlockwise { -1.0 } else { 1.0 };
    let across = [-(b[1] - a[1]) / (2.0 * half), (b[0] - a[0]) / (2.0 * half)];
    let centre = [(a[0] + b[0]) / 2.0 + up * across[0], (a[1] + b[1]) / 2.0 + up * across[1]];
    let angle = |p: Mm| (p[1] - centre[1]).atan2(p[0] - centre[0]);
    let (from, mut to) = if anticlockwise { (angle(a), angle(b)) } else { (angle(b), angle(a)) };
    while to < from {
        to += TAU;
    }
    Some((centre, radius, from, to))
}

/// The lines of a picture by where they are, so that a point is compared with those near it only.
#[derive(Debug, Clone, Default)]
pub(crate) struct Nearby {
    low: Mm,
    cell: f64,
    /// For each cell of a square of [`CELLS`] a side, the lines that pass it, by their place in the list.
    cells: Vec<Vec<u32>>,
}

/// How many cells a side of [`Nearby`] has.
const CELLS: usize = 64;

impl Nearby {
    /// `curves`, to be asked for those within `reach` of a point.
    pub(crate) fn of(curves: &[Curve], reach: f64) -> Nearby {
        let bounds = |c: &Curve| match *c {
            Curve::Line { a, b } => [[a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]],
            Curve::Arc { centre, radius, .. } => [centre.map(|v| v - radius), centre.map(|v| v + radius)],
        };
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for [a, b] in curves.iter().map(bounds) {
            low = [low[0].min(a[0]), low[1].min(a[1])];
            high = [high[0].max(b[0]), high[1].max(b[1])];
        }
        let side = (high[0] - low[0]).max(high[1] - low[1]);
        if !side.is_finite() {
            return Nearby::default();
        }
        let cell = (side / (CELLS - 1) as f64).max(2.0 * reach).max(1e-3);
        let mut out = Nearby { low, cell, cells: vec![Vec::new(); CELLS * CELLS] };
        for (i, c) in curves.iter().enumerate() {
            let length = match *c {
                Curve::Line { a, b } => distance(a, b),
                Curve::Arc { radius, from, to, .. } => radius * (to - from),
            };
            // Points on it at most half a cell apart: no place on it is more than a quarter of one from the nearest.
            let steps = (length / (cell / 2.0)).ceil().max(1.0) as usize;
            for k in 0..=steps {
                let f = k as f64 / steps as f64;
                let p = match *c {
                    Curve::Line { a, b } => [a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1])],
                    Curve::Arc { centre, radius, from, to } => on_circle(centre, radius, from + f * (to - from)),
                };
                let at = out.column(p[1]) * CELLS + out.row(p[0]);
                if let Some(of) = out.cells.get_mut(at).filter(|of| of.last() != Some(&(i as u32))) {
                    of.push(i as u32);
                }
            }
        }
        out
    }

    fn row(&self, x: f64) -> usize {
        // A negative one becomes 0.
        (((x - self.low[0]) / self.cell) as usize).min(CELLS - 1)
    }

    fn column(&self, y: f64) -> usize {
        (((y - self.low[1]) / self.cell) as usize).min(CELLS - 1)
    }

    /// Every line within reach of `p`, and some more; one may come twice.
    pub(crate) fn at(&self, p: Mm) -> impl Iterator<Item = usize> {
        let (x, y) = (self.row(p[0]), self.column(p[1]));
        let rows = y.saturating_sub(1)..=(y + 1).min(CELLS - 1);
        rows.flat_map(move |r| (x.saturating_sub(1)..=(x + 1).min(CELLS - 1)).filter_map(move |c| self.cells.get(r * CELLS + c)))
            .flatten()
            .map(|i| *i as usize)
    }
}

/// Part of one straight line: where it starts and ends along it.
#[derive(Debug, Clone, Copy)]
struct Straight {
    s: [f64; 2],
    ends: [Mm; 2],
}

/// The pieces of one circle, each as its two angles.
#[derive(Debug, Clone)]
struct Round {
    centre: Mm,
    radius: f64,
    spans: Vec<[f64; 2]>,
}

/// A small gap: points along it, each with the way the line runs there, and its length.
struct Gap {
    along: [(Mm, Mm); 5],
    length: f64,
}

const SAMPLES: [f64; 5] = [0.1, 0.3, 0.5, 0.7, 0.9];

/// The lines of one part.
#[derive(Debug, Clone, Default)]
pub struct Picture {
    curves: Vec<Curve>,
    /// Made when a gap asks for it.
    nearby: OnceCell<Nearby>,
}

impl Picture {
    pub fn of(curves: Vec<Curve>) -> Picture {
        Picture { curves, nearby: OnceCell::new() }
    }

    pub fn curves(&self) -> &[Curve] {
        &self.curves
    }

    /// Its lines joined up, each gap closed that is sure, or `None` when it has one only a witness can judge.
    pub fn sure_lines(&self) -> Option<Vec<Line>> {
        let mut doubtful = false;
        let lines = self.joined(&mut |g| {
            let sure = g.length <= SURE_GAP_MM || self.covers(g);
            doubtful |= !sure;
            sure
        });
        (!doubtful).then_some(lines)
    }

    /// Whether one of its lines runs through `p` the way `way`, at most `off` beside it and `past` beyond its end.
    fn has_line(&self, p: Mm, way: Mm, off: f64, past: f64) -> bool {
        self.nearby
            .get_or_init(|| Nearby::of(&self.curves, WITNESS_MM))
            .at(p)
            .filter_map(|i| self.curves.get(i))
            .any(|c| runs_through(c, p, way, off, past))
    }

    /// Whether another line of this picture runs along the gap already.
    fn covers(&self, g: &Gap) -> bool {
        g.along.iter().all(|(p, way)| self.has_line(*p, *way, 0.02, 0.001))
    }

    /// Its lines joined up, each small gap closed that is sure or that a witness has a line along.
    pub fn lines(&self, witnesses: &[Picture]) -> Vec<Line> {
        self.joined(&mut |g| {
            g.length <= SURE_GAP_MM
                || self.covers(g)
                || g.along.iter().all(|(p, way)| witnesses.iter().any(|w| w.has_line(*p, *way, WITNESS_MM, 0.05)))
        })
    }

    fn joined(&self, close: &mut dyn FnMut(&Gap) -> bool) -> Vec<Line> {
        let mut out = Vec::new();
        let mut straight: Vec<([i64; 3], Mm, Straight)> = Vec::new();
        let mut rounds: Vec<Round> = Vec::new();
        let mut by_radius: BTreeMap<[i64; 3], usize> = BTreeMap::new();
        let mut chain: Vec<Mm> = Vec::new();
        for c in &self.curves {
            match *c {
                Curve::Line { a, b } => {
                    let length = distance(a, b);
                    let mut u = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
                    let level = u[0].abs() < 1e-4 || u[1].abs() < 1e-4;
                    if !level && length <= STRAIGHT_MM {
                        if chain.last().is_none_or(|p| distance(*p, a) > MEETS_MM) {
                            end_chain(&mut chain, &mut out);
                            chain.push(a);
                        }
                        chain.push(b);
                        continue;
                    }
                    if u[0] < -1e-6 || (u[0].abs() <= 1e-6 && u[1] < 0.0) {
                        u = [-u[0], -u[1]];
                    }
                    let along = |p: Mm| p[0] * u[0] + p[1] * u[1];
                    let mut ends = [a, b];
                    if along(a) > along(b) {
                        ends = [b, a];
                    }
                    let off = a[0] * u[1] - a[1] * u[0];
                    let key = [(u[0] * 1000.0).round() as i64, (u[1] * 1000.0).round() as i64, (off / 0.02).round() as i64];
                    straight.push((key, u, Straight { s: ends.map(along), ends }));
                }
                Curve::Arc { centre, radius, from, to } => {
                    let start = from.rem_euclid(TAU);
                    let span = [start, start + (to - from).min(TAU)];
                    let key = [centre[0], centre[1], radius].map(|v| (v / 0.02).round() as i64);
                    let i = *by_radius.entry(key).or_insert_with(|| {
                        rounds.push(Round { centre, radius, spans: Vec::new() });
                        rounds.len() - 1
                    });
                    if let Some(r) = rounds.get_mut(i) {
                        r.spans.push(span);
                    }
                }
            }
        }
        end_chain(&mut chain, &mut out);
        straight.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.s[0].total_cmp(&b.2.s[0])));
        for of_one in straight.chunk_by(|a, b| a.0 == b.0) {
            let Some((_, u, mut now)) = of_one.first().copied() else { continue };
            for next in of_one.iter().skip(1).map(|(_, _, s)| *s) {
                let length = next.s[0] - now.s[1];
                let (a, b) = (now.ends[1], next.ends[0]);
                let gap = || Gap { along: SAMPLES.map(|f| ([a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1])], u)), length };
                if length <= MEETS_MM || (length < MAX_GAP_MM && close(&gap())) {
                    if next.s[1] > now.s[1] {
                        now = Straight { s: [now.s[0], next.s[1]], ends: [now.ends[0], next.ends[1]] };
                    }
                } else {
                    out.push(Line::Path(vec![(now.ends[0], None), (now.ends[1], None)]));
                    now = next;
                }
            }
            out.push(Line::Path(vec![(now.ends[0], None), (now.ends[1], None)]));
        }
        for r in &mut rounds {
            r.join(close, &mut out);
        }
        out
    }
}

impl Round {
    fn join(&mut self, close: &mut dyn FnMut(&Gap) -> bool, out: &mut Vec<Line>) {
        self.spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut joins = |end: f64, start: f64| {
            let length = (start - end) * self.radius;
            let gap = || Gap {
                along: SAMPLES.map(|f| {
                    let t = end + f * (start - end);
                    (on_circle(self.centre, self.radius, t), [-t.sin(), t.cos()])
                }),
                length,
            };
            length <= MEETS_MM || (length < MAX_GAP_MM && close(&gap()))
        };
        let mut arcs: Vec<[f64; 2]> = Vec::new();
        for s in &self.spans {
            match arcs.last_mut().filter(|last| joins(last[1], s[0])) {
                Some(last) => last[1] = last[1].max(s[1]),
                None => arcs.push(*s),
            }
        }
        // The last may run on into the first.
        if let (Some(first), Some(last)) = (arcs.first().copied(), arcs.last().copied())
            && joins(last[1], first[0] + TAU)
        {
            if arcs.len() == 1 {
                out.push(Line::Circle { centre: self.centre, radius: self.radius });
                return;
            }
            arcs.remove(0);
            if let Some(l) = arcs.last_mut() {
                l[1] = l[1].max(first[1] + TAU);
            }
        }
        let point = |t: f64| on_circle(self.centre, self.radius, t);
        out.extend(arcs.iter().map(|[a, b]| Line::Path(vec![(point(*a), Some(point((a + b) / 2.0))), (point(*b), None)])));
    }
}

fn end_chain(chain: &mut Vec<Mm>, out: &mut Vec<Line>) {
    if chain.len() > 1 {
        out.push(Line::Path(thinned(chain, CHAIN_MM).into_iter().map(|p| (p, None)).collect()));
    }
    chain.clear();
}

/// How far `p` is from the straight piece `a` to `b`.
pub(crate) fn off_line(p: Mm, a: Mm, b: Mm) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l2 = d[0] * d[0] + d[1] * d[1];
    let t = if l2 < 1e-12 { 0.0 } else { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0) };
    distance(p, [a[0] + t * d[0], a[1] + t * d[1]])
}

/// The places in `points` of the fewest that follow them within `tolerance`, first and last included.
pub(crate) fn thin(points: &[Mm], tolerance: f64) -> Vec<usize> {
    let mut keep = vec![0];
    let mut todo = vec![(0, points.len().saturating_sub(1))];
    while let Some((from, to)) = todo.pop() {
        let (Some(a), Some(b)) = (points.get(from), points.get(to)) else { continue };
        let inner = points.iter().enumerate().take(to).skip(from + 1).map(|(i, p)| (i, off_line(*p, *a, *b)));
        match inner.max_by(|x, y| x.1.total_cmp(&y.1)).filter(|(_, off)| *off > tolerance) {
            Some((i, _)) => todo.extend([(i, to), (from, i)]),
            None if to > from => keep.push(to),
            None => {}
        }
    }
    keep
}

fn thinned(points: &[Mm], tolerance: f64) -> Vec<Mm> {
    thin(points, tolerance).into_iter().filter_map(|i| points.get(i).copied()).collect()
}

/// Whether `c` runs through `p` the way `way`, at most `off` beside it and `past` beyond its end.
fn runs_through(c: &Curve, p: Mm, way: Mm, off: f64, past: f64) -> bool {
    match *c {
        Curve::Line { a, b } => {
            let far = |k: usize| p[k] < a[k].min(b[k]) - off - past || p[k] > a[k].max(b[k]) + off + past;
            if far(0) || far(1) {
                return false;
            }
            let length = distance(a, b);
            let u = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
            let d = [p[0] - a[0], p[1] - a[1]];
            let s = d[0] * u[0] + d[1] * u[1];
            s >= -past
                && s <= length + past
                && (d[0] * u[1] - d[1] * u[0]).abs() < off
                && (length < 0.05 || (u[0] * way[0] + u[1] * way[1]).abs() > 0.97)
        }
        Curve::Arc { centre, radius, from, to } => {
            let d = [p[0] - centre[0], p[1] - centre[1]];
            let r = length(d);
            (r - radius).abs() <= off && in_span(d[1].atan2(d[0]), from, to, 0.01) && ((d[0] * way[0] + d[1] * way[1]) / r.max(1e-9)).abs() < 0.25
        }
    }
}

/// Whether the angle `t` lies between `from` and `to`, or `slack` past them.
pub(crate) fn in_span(t: f64, from: f64, to: f64, slack: f64) -> bool {
    (t - (from - slack)).rem_euclid(2.0 * PI) <= to - from + 2.0 * slack
}
