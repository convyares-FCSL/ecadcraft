//! Where lines that run together part.
//!
//! # Semantics
//! - Two lines that leave one connection point, or one place on a line, along each other are one line on paper up to where they part.
//!   Three lines meet there, so it has a dot, as a T has. A line that lands on another and runs along it parts from it the same way.
//! - Lines that part at the point itself have none: the point says it. Neither has a line that ends while the other goes on.
//! - One dot for each line end at most, at the last place it leaves a line drawn before it (by id). It is worked out with the page and
//!   never stored.
//!
//! The cost follows the line ends of the page; only those that start in one place are compared.

use std::collections::BTreeMap;

use ecad_model::objects::route::RouteEnd;
use ecad_model::{ConnectionPointId, Document, PageId, Pt, RouteId};

/// Nearer than this is one place, mm.
const NEAR: f64 = 1e-3;

/// What an end lands on, and where in steps of [`NEAR`].
type Start = (Option<ConnectionPointId>, Option<RouteId>, [i64; 2]);

/// Each place on `page` where a line parts from one it ran along, with that line and the end it came from. Only lines that are `shown`
/// count.
pub fn parted_on_page(doc: &Document, page: PageId, shown: impl Fn(RouteId) -> bool) -> Vec<(RouteId, u8, Pt)> {
    let mut starts: BTreeMap<Start, Vec<(RouteId, u8, Vec<Pt>)>> = BTreeMap::new();
    for r in doc.routes_on(page).filter(|r| shown(*r)) {
        let Some(route) = doc.routes().get(&r) else { continue };
        for (i, end) in (0u8..).zip(route.ends) {
            let mut points = route.points.clone();
            if i == 1 {
                points.reverse();
            }
            let Some(first) = points.first().filter(|p| p.is_finite()) else { continue };
            let place = [first.x, first.y].map(|v| (v / NEAR).round() as i64);
            let (point, line) = match end {
                RouteEnd::Point(t) => (Some(t), None),
                RouteEnd::On { route, .. } => (None, Some(route)),
                RouteEnd::Free => continue,
            };
            starts.entry((point, line, place)).or_default().push((r, i, points));
        }
    }
    let mut out = Vec::new();
    for ((_, host, _), mut lines) in starts {
        lines.sort_by_key(|a| (a.0, a.1));
        for (n, (r, end, points)) in lines.iter().enumerate() {
            let Some(at) = points.first() else { continue };
            let host = host.filter(|x| shown(*x)).and_then(|x| doc.routes().get(&x)).map(|x| ways(&x.points, *at));
            let before = lines.iter().take(n).filter(|l| l.0 != *r).map(|l| &l.2);
            let parted = before.chain(host.iter().flatten()).filter_map(|other| part(points, other));
            if let Some((_, at)) = parted.max_by(|a, b| a.0.total_cmp(&b.0)) {
                out.push((*r, *end, at));
            }
        }
    }
    out.sort_by_key(|x| (x.0, x.1));
    out
}

/// The two ways along `points` from the place `at` on them.
fn ways(points: &[Pt], at: Pt) -> Vec<Vec<Pt>> {
    let Some(i) = points.windows(2).position(|s| matches!(s, [a, b] if off(at, *a, *b) <= NEAR)) else { return Vec::new() };
    let on = std::iter::once(at).chain(points.iter().skip(i + 1).copied()).collect();
    let back = std::iter::once(at).chain(points.iter().take(i + 1).rev().copied()).collect();
    vec![on, back]
}

/// Where `a` and `b`, which start in one place, part, and how far along; none when they part there, or one ends on the other.
fn part(a: &[Pt], b: &[Pt]) -> Option<(f64, Pt)> {
    let (mut a, mut b) = (a.iter().copied(), b.iter().copied());
    let mut at = a.next()?;
    b.next()?;
    let mut walked = 0.0;
    fn next(line: &mut impl Iterator<Item = Pt>, at: Pt) -> Option<Pt> {
        line.find(|p| p.dist(at) > NEAR)
    }
    let (mut to_a, mut to_b) = (next(&mut a, at)?, next(&mut b, at)?);
    loop {
        // The nearer of the two next corners has to be on the way to the other.
        let (near, far) = if at.dist(to_a) <= at.dist(to_b) { (to_a, to_b) } else { (to_b, to_a) };
        if off(near, at, far) > NEAR {
            return (walked > NEAR).then_some((walked, at));
        }
        walked += at.dist(near);
        at = near;
        if to_a.dist(at) <= NEAR {
            to_a = next(&mut a, at)?;
        }
        if to_b.dist(at) <= NEAR {
            to_b = next(&mut b, at)?;
        }
    }
}

/// How far `p` is from the straight line between `a` and `b`.
fn off(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx * dx + dy * dy;
    let t = if len > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len).clamp(0.0, 1.0) } else { 0.0 };
    p.dist(Pt::new(a.x + t * dx, a.y + t * dy))
}
