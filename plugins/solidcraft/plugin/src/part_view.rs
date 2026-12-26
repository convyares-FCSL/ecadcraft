//! One part's view as the panel drawing file writes it: its outline, its lines and its name
//! (`docs/reference/panel-drawing.md`, Views).
//!
//! # Semantics
//! - Every number is a whole number of hundredths of a millimetre from the bottom-left corner of the part's box, rounded half
//!   away from zero. A point that lies past the box is put on its edge.
//! - A [`PartView`] is always in the reference's one order, so one picture has one [`PartView::canonical`] text and one
//!   [`PartView::name`]. ECAD works both out again and refuses a view where they differ.
//! - A boundary with no area is left out; with none left, or over one of the reference's limits, the outline is the box.
//!   Lines over a limit make the view an outline, and [`PartView::of`] says so.
//!
//! Excludes: where the shapes come from (`picture`, `silhouette`).

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The reference's limits on one view.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_SHAPES: usize = 20_000;
pub const MAX_POINTS: usize = 200_000;

/// A point in millimetres.
pub type Mm = [f64; 2];
/// A point in hundredths of a millimetre.
type At = [i64; 2];

/// A line of a part in millimetres.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Circle {
        centre: Mm,
        radius: f64,
    },
    /// Each point with, when the way to the next is an arc, a point about halfway along it.
    Path(Vec<(Mm, Option<Mm>)>),
}

/// A piece of a part's outline in millimetres: closed boundaries, in any direction, from any point.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub outer: Line,
    pub holes: Vec<Line>,
}

/// A point of a path and a point of the arc to the next one: `[x, y]` or `[x, y, xm, ym]`. One without an arc comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "Vec<i64>", try_from = "Vec<i64>")]
struct Step {
    at: At,
    via: Option<At>,
}

impl From<Step> for Vec<i64> {
    fn from(s: Step) -> Vec<i64> {
        s.at.into_iter().chain(s.via.into_iter().flatten()).collect()
    }
}

impl TryFrom<Vec<i64>> for Step {
    type Error = &'static str;

    fn try_from(v: Vec<i64>) -> Result<Step, &'static str> {
        match v.as_slice() {
            [x, y] => Ok(Step { at: [*x, *y], via: None }),
            [x, y, xm, ym] => Ok(Step { at: [*x, *y], via: Some([*xm, *ym]) }),
            _ => Err("a point is 2 or 4 numbers"),
        }
    }
}

/// A closed boundary. The variants stand in the order of their words.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Boundary {
    Circle([i64; 3]),
    Path(Vec<Step>),
}

/// The keys stand in the canonical form's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Piece {
    holes: Vec<Boundary>,
    outer: Boundary,
}

/// A line of a view. The variants stand in the order of their words.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Stroke {
    Arc([i64; 6]),
    Circle([i64; 3]),
    Line([i64; 4]),
    Path(Vec<Step>),
}

/// What is seen of one part. The fields stand in the canonical form's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartView {
    lines: Vec<Stroke>,
    outline: Vec<Piece>,
    size: [i64; 2],
}

/// A round or upright rectangular hole of an outline, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hole {
    Round { centre: Mm, diameter: f64 },
    Rect { centre: Mm, size: Mm },
}

/// `v` in hundredths. The noise in a model's last digits is rounded off first, so it never decides a half.
fn hundredths(v: f64) -> i64 {
    ((v * 1e6).round() / 1e4).round() as i64
}

/// Twice the area of the triangle `a`, `b`, `c`: more than 0 when they run anticlockwise.
fn turn(a: At, b: At, c: At) -> i128 {
    let d = |p: At| (i128::from(p[0] - a[0]), i128::from(p[1] - a[1]));
    let ((bx, by), (cx, cy)) = (d(b), d(c));
    bx * cy - by * cx
}

impl PartView {
    /// The view of a part `size` wide and high, and whether its lines had to be left out for the limits.
    pub fn of(size: Mm, outline: &[Region], lines: &[Line]) -> (PartView, bool) {
        let size = size.map(|v| hundredths(v).max(1));
        let mut view = PartView { lines: ordered(lines.iter().filter_map(|l| Stroke::of(l, size)).collect()), outline: Vec::new(), size };
        for r in outline {
            let Some(outer) = Boundary::of(&r.outer, size, Ordering::Greater) else { continue };
            view.outline.push(Piece { holes: ordered(r.holes.iter().filter_map(|h| Boundary::of(h, size, Ordering::Less)).collect()), outer });
        }
        view.outline.sort_unstable_by(|a, b| (&a.outer, &a.holes).cmp(&(&b.outer, &b.holes)));
        view.outline.dedup();
        let heavy = view.is_over();
        if heavy {
            view.lines.clear();
        }
        if view.outline.is_empty() || view.is_over() {
            let [w, h] = size;
            let corner = |at| Step { at, via: None };
            view.outline =
                vec![Piece { holes: Vec::new(), outer: Boundary::Path(vec![corner([0, 0]), corner([w, 0]), corner([w, h]), corner([0, h])]) }];
        }
        (view, heavy)
    }

    /// A view kept as its canonical text.
    pub fn kept(text: &str) -> Option<PartView> {
        serde_json::from_str(text).ok()
    }

    /// The same part with its outline only.
    pub fn plain(&self) -> PartView {
        PartView { lines: Vec::new(), ..self.clone() }
    }

    /// The bytes ECAD keeps: JSON with its keys sorted and no space.
    pub fn canonical(&self) -> String {
        // Whole numbers and lists only, which JSON always holds.
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Its name: the SHA-256 of [`Self::canonical`].
    pub fn name(&self) -> String {
        Sha256::digest(self.canonical().as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
    }

    fn is_over(&self) -> bool {
        let boundaries = || self.outline.iter().flat_map(|p| p.holes.iter().chain([&p.outer]));
        let steps = |s: &[Step]| s.iter().map(|s| 1 + usize::from(s.via.is_some())).sum::<usize>();
        let of_boundary = |b: &Boundary| match b {
            Boundary::Circle(_) => 1,
            Boundary::Path(s) => steps(s),
        };
        let of_line = |l: &Stroke| match l {
            Stroke::Arc(_) => 3,
            Stroke::Circle(_) => 1,
            Stroke::Line(_) => 2,
            Stroke::Path(s) => steps(s),
        };
        boundaries().count() + self.lines.len() > MAX_SHAPES
            || boundaries().map(of_boundary).chain(self.lines.iter().map(of_line)).sum::<usize>() > MAX_POINTS
            || self.canonical().len() > MAX_BYTES
    }

    /// The round and upright rectangular holes of its outline.
    pub fn holes(&self) -> Vec<Hole> {
        self.outline.iter().flat_map(|p| &p.holes).filter_map(Boundary::hole).collect()
    }

    /// The same view with `gone`, one of its [`Self::holes`], filled and its edge taken out of the lines.
    pub fn without_hole(&self, gone: Hole) -> PartView {
        let mut out = self.clone();
        for p in &mut out.outline {
            p.holes.retain(|h| h.hole() != Some(gone));
        }
        let edge = |l: &Stroke| match (l, gone) {
            (Stroke::Circle([x, y, r]), Hole::Round { centre, diameter }) => {
                [(*x, centre[0]), (*y, centre[1]), (*r, diameter / 2.0)].iter().all(|(a, b)| (a - hundredths(*b)).abs() <= 1)
            }
            (Stroke::Line([x1, y1, x2, y2]), Hole::Rect { centre, size }) => {
                let side = |k: usize, s: f64| hundredths(centre[k] + s * size[k] / 2.0);
                let near = |a: i64, b: i64| (a - b).abs() <= 1;
                let along = |k: usize, a: i64, b: i64| a >= side(k, -1.0) - 1 && b <= side(k, 1.0) + 1;
                let on = |k: usize, a: i64, b: i64| [-1.0, 1.0].iter().any(|s| near(a, side(k, *s)) && near(b, side(k, *s)));
                (on(0, *x1, *x2) && along(1, *y1.min(y2), *y1.max(y2))) || (on(1, *y1, *y2) && along(0, *x1, *x2))
            }
            _ => false,
        };
        out.lines.retain(|l| !edge(l));
        out
    }
}

impl Boundary {
    /// `line` as a boundary running anticlockwise (`Greater`) or clockwise (`Less`), or `None` with no area.
    fn of(line: &Line, size: [i64; 2], way: Ordering) -> Option<Boundary> {
        match line {
            Line::Circle { centre, radius } => circle(*centre, *radius, size).map(Boundary::Circle),
            Line::Path(points) => {
                let steps = without_stops(steps(points, size), true);
                let runs = direction(&steps);
                (runs != Ordering::Equal).then(|| Boundary::Path(from_first(if runs == way { steps } else { reversed_loop(&steps) })))
            }
        }
    }

    fn hole(&self) -> Option<Hole> {
        let mm = |v: i64| v as f64 / 100.0;
        match self {
            Boundary::Circle([x, y, r]) => Some(Hole::Round { centre: [mm(*x), mm(*y)], diameter: mm(2 * r) }),
            Boundary::Path(steps) => {
                let [a, b, c, d] = steps.as_slice() else { return None };
                // Clockwise from its bottom-left corner.
                let upright = a.at[0] == b.at[0] && b.at[1] == c.at[1] && c.at[0] == d.at[0] && d.at[1] == a.at[1];
                (upright && steps.iter().all(|s| s.via.is_none())).then(|| Hole::Rect {
                    centre: [mm(a.at[0] + c.at[0]) / 2.0, mm(a.at[1] + c.at[1]) / 2.0],
                    size: [mm(c.at[0] - a.at[0]), mm(c.at[1] - a.at[1])],
                })
            }
        }
    }
}

impl Stroke {
    /// `line` in the one order; `None` when it has no length.
    fn of(line: &Line, size: [i64; 2]) -> Option<Stroke> {
        let points = match line {
            Line::Circle { centre, radius } => return circle(*centre, *radius, size).map(Stroke::Circle),
            Line::Path(points) => points,
        };
        let mut steps = without_stops(steps(points, size), false);
        if steps.first().map(|s| s.at) == steps.last().map(|s| s.at) {
            steps.pop();
            let back = reversed_loop(&steps);
            let mut steps = match direction(&steps) {
                Ordering::Greater => from_first(steps),
                Ordering::Less => from_first(back),
                Ordering::Equal => from_first(steps).min(from_first(back)),
            };
            let first = steps.first()?.at;
            steps.push(Step { at: first, via: None });
            return (steps.len() > 1).then_some(Stroke::Path(steps));
        }
        if steps.last().map(|s| s.at) < steps.first().map(|s| s.at) {
            steps = reversed(&steps);
        }
        Some(match steps.as_slice() {
            [a, b] => match a.via {
                Some(v) => Stroke::Arc([a.at[0], a.at[1], v[0], v[1], b.at[0], b.at[1]]),
                None => Stroke::Line([a.at[0], a.at[1], b.at[0], b.at[1]]),
            },
            _ => Stroke::Path(steps),
        })
    }
}

fn within(p: Mm, size: [i64; 2]) -> At {
    [hundredths(p[0]).clamp(0, size[0]), hundredths(p[1]).clamp(0, size[1])]
}

/// A circle, no larger than the box lets it be; `None` with no radius.
fn circle(centre: Mm, radius: f64, size: [i64; 2]) -> Option<[i64; 3]> {
    let [x, y] = within(centre, size);
    // It may reach 0.01 mm past the box, its centre and its radius each being rounded.
    let room = x.min(y).min(size[0] - x).min(size[1] - y) + 1;
    Some([x, y, hundredths(radius).min(room)]).filter(|c| c[2] > 0)
}

fn steps(points: &[(Mm, Option<Mm>)], size: [i64; 2]) -> Vec<Step> {
    points.iter().map(|(at, via)| Step { at: within(*at, size), via: via.map(|v| within(v, size)) }).collect()
}

fn ordered<T: Ord>(mut list: Vec<T>) -> Vec<T> {
    list.sort_unstable();
    list.dedup();
    list
}

/// `steps` with each arc whose points lie in one line made straight and each step of no length left out. In a `closed` path the last
/// step leads to the first.
fn without_stops(steps: Vec<Step>, closed: bool) -> Vec<Step> {
    let Some(first) = steps.first().copied() else { return steps };
    let mut out: Vec<Step> = Vec::with_capacity(steps.len());
    let mut rest = steps.into_iter().peekable();
    while let Some(s) = rest.next() {
        let Some(next) = rest.peek().map(|n| n.at).or(closed.then_some(first.at)) else {
            out.push(Step { at: s.at, via: None });
            break;
        };
        if next != s.at {
            out.push(Step { at: s.at, via: s.via.filter(|v| turn(s.at, *v, next) != 0) });
        }
    }
    out
}

/// Which way the closed path runs, by the polygon through all its points, the arcs' middle points included.
fn direction(steps: &[Step]) -> Ordering {
    let mut points = steps.iter().flat_map(|s| [Some(s.at), s.via]).flatten();
    let (Some(origin), Some(mut last)) = (points.next(), points.next()) else { return Ordering::Equal };
    let mut area = 0i128;
    for p in points {
        area += turn(origin, last, p);
        last = p;
    }
    area.cmp(&0)
}

fn reversed_loop(steps: &[Step]) -> Vec<Step> {
    let mut open = steps.to_vec();
    open.extend(steps.first().map(|s| Step { at: s.at, via: None }));
    let mut back = reversed(&open);
    back.pop();
    back
}

/// The open path run the other way: each arc's middle point goes to the step at its other end.
fn reversed(steps: &[Step]) -> Vec<Step> {
    let arcs = steps.iter().rev().skip(1).map(|s| s.via).chain([None]);
    steps.iter().rev().zip(arcs).map(|(s, via)| Step { at: s.at, via }).collect()
}

/// The closed path from the start that puts its numbers first.
fn from_first(mut steps: Vec<Step>) -> Vec<Step> {
    let n = steps.len();
    let at = |i: usize| steps.get(i % n.max(1));
    // Two starts compared `same` steps on: the one that loses is passed over with every step already compared.
    let (mut a, mut b, mut same) = (0, 1, 0);
    while a < n && b < n && same < n {
        match at(a + same).cmp(&at(b + same)) {
            Ordering::Equal => {
                same += 1;
                continue;
            }
            Ordering::Greater => a += same + 1,
            Ordering::Less => b += same + 1,
        }
        if a == b {
            b += 1;
        }
        same = 0;
    }
    steps.rotate_left(a.min(b).min(n));
    steps
}
