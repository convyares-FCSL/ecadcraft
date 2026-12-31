//! A part view: what is seen of one part from in front of its face, as an outline and lines.
//!
//! # Semantics
//! - Every number is a whole number of hundredths of a millimetre from the bottom-left corner of the part's box, x right and
//!   y up, before the part is turned.
//! - A [`PartView`] is always in the one order the panel drawing file's reference gives, whatever order it was written in, so
//!   one picture has one [`PartView::canonical`] text and one [`PartView::name`], the SHA-256 of that text.
//! - [`PartView::outline`] is what the part covers: the inside of each piece's outer boundary less its holes, through which one
//!   sees what is behind. [`PartView::lines`] are the lines to draw on it. Both give [`Shape`]s: a circle, or a path of straight
//!   [`Segment`]s and arcs through three points.
//! - Text in the reference's form is the only way to make one ([`PartView::read`]), so every point of a view lies in its box, every
//!   boundary has an area and no limit is passed.
//!
//! Excludes: which device a view belongs to ([`crate::panel::drawing_file`]), and drawing it.

use std::cmp::Ordering;

use ecad_model::naming::text::{clip, strip_hidden};
use ecad_model::objects::underlay::AssetHash;
use serde::{Deserialize, Serialize};

/// Most bytes one view takes, as written and in its canonical form.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
/// Most shapes in one view: boundaries and lines together.
pub const MAX_SHAPES: usize = 20_000;
/// Most points in one view, an arc's middle point and a circle's centre included.
pub const MAX_POINTS: usize = 200_000;
/// The largest side of a view's box: 100 m, in hundredths of a millimetre.
pub const MAX_SIDE: i32 = 10_000_000;
/// How far a circle may reach past the box: its centre and its radius are each rounded.
const ROUNDING: i32 = 1;

/// A point of a view, in hundredths of a millimetre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    fn within(self, [w, h]: [i32; 2]) -> bool {
        (0..=w).contains(&self.x) && (0..=h).contains(&self.y)
    }
}

/// Twice the area of the triangle `a`, `b`, `c`: more than 0 when they run anticlockwise, 0 when they lie in one line.
fn turn(a: Point, b: Point, c: Point) -> i128 {
    let d = |p: Point| (i128::from(p.x) - i128::from(a.x), i128::from(p.y) - i128::from(a.y));
    let ((bx, by), (cx, cy)) = (d(b), d(c));
    bx * cy - by * cx
}

/// A piece of a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment {
    Line {
        from: Point,
        to: Point,
    },
    /// The arc from `from` through `via` to `to`; the three never lie in one line.
    Arc {
        from: Point,
        via: Point,
        to: Point,
    },
}

impl Segment {
    /// How it bends, as a polyline has it: the tangent of a quarter of its angle, more than zero anticlockwise; 0 for a line.
    #[must_use]
    pub fn bulge(self) -> f64 {
        let Segment::Arc { from, via, to } = self else { return 0.0 };
        let d = |p: Point| (f64::from(p.x) - f64::from(via.x), f64::from(p.y) - f64::from(via.y));
        let ((ax, ay), (bx, by)) = (d(from), d(to));
        // The angle at `via` stands on the rest of the circle: half of it is what the arc leaves of a whole turn.
        let across = bx * ay - by * ax;
        let rest = across.abs().atan2(ax * bx + ay * by);
        ((std::f64::consts::PI - rest) / 2.0).tan() * across.signum()
    }
}

/// A shape of a view.
#[derive(Debug, Clone)]
pub enum Shape<'a> {
    Circle {
        centre: Point,
        radius: i32,
    },
    /// Its segments, each starting where the one before it ends; `closed` when the last ends where the first starts.
    Path {
        segments: Segments<'a>,
        closed: bool,
    },
}

/// The segments of a path, in order.
#[derive(Debug, Clone)]
pub struct Segments<'a>(Way<'a>);

#[derive(Debug, Clone)]
enum Way<'a> {
    /// A straight line or an arc by itself.
    One(Option<Segment>),
    /// The steps from `at` on; after the last comes `back`, a boundary's first point.
    Steps { steps: &'a [Step], at: usize, back: Option<Point> },
}

impl Iterator for Segments<'_> {
    type Item = Segment;

    fn next(&mut self) -> Option<Segment> {
        match &mut self.0 {
            Way::One(s) => s.take(),
            Way::Steps { steps, at, back } => {
                let from = steps.get(*at)?;
                *at += 1;
                let to = match steps.get(*at) {
                    Some(s) => s.at,
                    None => back.take()?,
                };
                Some(match from.via {
                    Some(via) => Segment::Arc { from: from.at, via, to },
                    None => Segment::Line { from: from.at, to },
                })
            }
        }
    }
}

/// A piece of an outline.
#[derive(Debug, Clone, Copy)]
pub struct OutlinePiece<'a>(&'a Piece);

impl<'a> OutlinePiece<'a> {
    /// Its outer boundary: closed, anticlockwise.
    pub fn outer(self) -> Shape<'a> {
        self.0.outer.shape()
    }

    /// Its holes: closed, clockwise.
    pub fn holes(self) -> impl Iterator<Item = Shape<'a>> {
        self.0.holes.iter().map(Boundary::shape)
    }
}

/// A point of a path and, when the way to the next point is an arc, a point of that arc: `[x, y]` or `[x, y, xm, ym]`.
///
/// Their order is that of their numbers: a step without an arc comes before one with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Step {
    at: Point,
    via: Option<Point>,
}

impl Serialize for Step {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let Point { x, y } = self.at;
        match self.via {
            None => [x, y].serialize(s),
            Some(v) => [x, y, v.x, v.y].serialize(s),
        }
    }
}

impl<'de> Deserialize<'de> for Step {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Step, D::Error> {
        struct Numbers;
        impl<'de> serde::de::Visitor<'de> for Numbers {
            type Value = Step;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a point of 2 or 4 whole numbers")
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut a: A) -> Result<Step, A::Error> {
                let short = |n| serde::de::Error::invalid_length(n, &"2 or 4 whole numbers");
                let x = a.next_element()?.ok_or_else(|| short(0))?;
                let y = a.next_element()?.ok_or_else(|| short(1))?;
                let via = match a.next_element()? {
                    None => None,
                    Some(x) => Some(Point { x, y: a.next_element()?.ok_or_else(|| short(3))? }),
                };
                Ok(Step { at: Point { x, y }, via })
            }
        }
        d.deserialize_seq(Numbers)
    }
}

/// A closed boundary. The variants stand in the order of their words, which is the order of shapes in a view.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Boundary {
    Circle([i32; 3]),
    Path(Vec<Step>),
}

/// The keys stand in the order of the canonical form; a piece's place among the others goes by its outer boundary first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Piece {
    holes: Vec<Boundary>,
    outer: Boundary,
}

/// A line of a view. The variants stand in the order of their words.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Stroke {
    Arc([i32; 6]),
    Circle([i32; 3]),
    Line([i32; 4]),
    Path(Vec<Step>),
}

/// What is seen of one part: its box, its outline and its lines. The fields stand in the order of the canonical form.
///
/// # Example
/// ```
/// use ecad_electrical::panel::part_view::{PartView, Point, Segment, Shape};
/// let text = r#"{ "size": [5700, 4500], "lines": [],
///   "outline": [{ "outer": { "path": [[5700, 0], [5700, 4500], [0, 4500], [0, 0]] }, "holes": [] }] }"#;
/// let view = PartView::read(text).unwrap();
/// assert_eq!(view.name().hex(), "6a0e98785ecc5a7deb10640836d84168fc582daf8ab2896af3060dbd6bcfbff7");
/// let Some(Shape::Path { mut segments, closed: true }) = view.outline().next().map(|p| p.outer()) else { panic!("a rectangle") };
/// assert_eq!(segments.next(), Some(Segment::Line { from: Point { x: 0, y: 0 }, to: Point { x: 5700, y: 0 } }));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PartView {
    lines: Vec<Stroke>,
    outline: Vec<Piece>,
    size: [i32; 2],
}

/// A view as written, not checked.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    lines: Vec<Stroke>,
    outline: Vec<Piece>,
    size: [i32; 2],
}

/// Why a text is not a part view. The words follow the view's name in a sentence: `has a point outside its box`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ViewError {
    #[error("takes more than {} MiB", MAX_BYTES / (1024 * 1024))]
    TooLarge,
    #[error("has more than {MAX_SHAPES} shapes")]
    TooManyShapes,
    #[error("has more than {MAX_POINTS} points")]
    TooManyPoints,
    #[error("has a box that is not more than 0 and at most 100 m each way")]
    Size,
    #[error("has a point outside its box")]
    OutsideBox,
    #[error("has a circle with no radius")]
    NoRadius,
    #[error("has no outline")]
    NoOutline,
    #[error("has a boundary with no area")]
    NoArea,
    /// Not JSON of a view's shape, with what is wrong in words.
    #[error("is not written as a view is: {0}")]
    Written(String),
}

impl PartView {
    /// Reads a view, in any order and with any space between, and puts it in the one order.
    ///
    /// # Errors
    /// Anything the reference refuses a view for, as a [`ViewError`].
    pub fn read(text: &str) -> Result<PartView, ViewError> {
        if text.len() > MAX_BYTES {
            return Err(ViewError::TooLarge);
        }
        let Written { lines, outline, size } = serde_json::from_str(text).map_err(|e| ViewError::Written(shape_problem(&e)))?;
        check(&lines, &outline, size)?;
        // Never longer in its canonical form than it was written: putting it in order only leaves things out.
        Ok(PartView { lines: ordered(lines.into_iter().filter_map(Stroke::normal).collect()), outline: pieces(outline)?, size })
    }

    /// Its box: width and height, in hundredths of a millimetre.
    pub fn size(&self) -> [i32; 2] {
        self.size
    }

    /// What it covers. There is at least one piece.
    pub fn outline(&self) -> impl Iterator<Item = OutlinePiece<'_>> {
        self.outline.iter().map(OutlinePiece)
    }

    /// The lines drawn on it.
    pub fn lines(&self) -> impl Iterator<Item = Shape<'_>> {
        self.lines.iter().map(Stroke::shape)
    }

    /// The bytes ECAD keeps of it: JSON with its keys sorted and no space, with no newline at the end.
    pub fn canonical(&self) -> String {
        // Whole numbers and lists only, which JSON always holds.
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Its name: the SHA-256 of [`Self::canonical`].
    pub fn name(&self) -> AssetHash {
        AssetHash(ecad_file::schema::asset_hash(self.canonical().as_bytes()))
    }
}

fn check(lines: &[Stroke], outline: &[Piece], size: [i32; 2]) -> Result<(), ViewError> {
    let boundaries = || outline.iter().flat_map(|p| p.holes.iter().chain([&p.outer]));
    if boundaries().count() + lines.len() > MAX_SHAPES {
        return Err(ViewError::TooManyShapes);
    }
    if size.iter().any(|s| !(1..=MAX_SIDE).contains(s)) {
        return Err(ViewError::Size);
    }
    let steps_points = |s: &[Step]| s.iter().map(|s| 1 + usize::from(s.via.is_some())).sum::<usize>();
    let points: usize = boundaries()
        .map(|b| match b {
            Boundary::Circle(_) => 1,
            Boundary::Path(s) => steps_points(s),
        })
        .chain(lines.iter().map(|l| match l {
            Stroke::Arc(_) => 3,
            Stroke::Circle(_) => 1,
            Stroke::Line(_) => 2,
            Stroke::Path(s) => steps_points(s),
        }))
        .sum();
    if points > MAX_POINTS {
        return Err(ViewError::TooManyPoints);
    }
    for b in boundaries() {
        match b {
            Boundary::Circle(c) => circle_ok(*c, size)?,
            Boundary::Path(s) => steps_ok(s, size)?,
        }
    }
    for l in lines {
        match l {
            Stroke::Arc([x1, y1, xm, ym, x2, y2]) => points_ok(&[[*x1, *y1], [*xm, *ym], [*x2, *y2]], size)?,
            Stroke::Circle(c) => circle_ok(*c, size)?,
            Stroke::Line([x1, y1, x2, y2]) => points_ok(&[[*x1, *y1], [*x2, *y2]], size)?,
            Stroke::Path(s) => steps_ok(s, size)?,
        }
    }
    if outline.is_empty() { Err(ViewError::NoOutline) } else { Ok(()) }
}

fn points_ok(points: &[[i32; 2]], size: [i32; 2]) -> Result<(), ViewError> {
    if points.iter().all(|&[x, y]| Point { x, y }.within(size)) { Ok(()) } else { Err(ViewError::OutsideBox) }
}

fn steps_ok(steps: &[Step], size: [i32; 2]) -> Result<(), ViewError> {
    if steps.iter().all(|s| s.at.within(size) && s.via.is_none_or(|v| v.within(size))) { Ok(()) } else { Err(ViewError::OutsideBox) }
}

fn circle_ok([x, y, r]: [i32; 3], size: [i32; 2]) -> Result<(), ViewError> {
    if r <= 0 {
        return Err(ViewError::NoRadius);
    }
    let inside = |at: i32, side: i32| {
        let (at, r) = (i64::from(at), i64::from(r));
        at - r >= -i64::from(ROUNDING) && at + r <= i64::from(side) + i64::from(ROUNDING)
    };
    let [w, h] = size;
    if inside(x, w) && inside(y, h) { Ok(()) } else { Err(ViewError::OutsideBox) }
}

/// `list` sorted, each entry once.
fn ordered<T: Ord>(mut list: Vec<T>) -> Vec<T> {
    list.sort_unstable();
    list.dedup();
    list
}

fn pieces(outline: Vec<Piece>) -> Result<Vec<Piece>, ViewError> {
    let mut out = Vec::with_capacity(outline.len());
    for p in outline {
        let outer = p.outer.normal(Ordering::Greater)?;
        let holes = p.holes.into_iter().map(|h| h.normal(Ordering::Less)).collect::<Result<_, _>>()?;
        out.push(Piece { holes: ordered(holes), outer });
    }
    out.sort_unstable_by(|a, b| (&a.outer, &a.holes).cmp(&(&b.outer, &b.holes)));
    out.dedup();
    Ok(out)
}

impl Boundary {
    fn shape(&self) -> Shape<'_> {
        match self {
            Boundary::Circle(c) => circle(*c),
            Boundary::Path(steps) => Shape::Path { segments: Segments(Way::Steps { steps, at: 0, back: steps.first().map(|s| s.at) }), closed: true },
        }
    }

    /// This boundary in the one order, running anticlockwise (`Greater`) or clockwise (`Less`).
    fn normal(self, way: Ordering) -> Result<Boundary, ViewError> {
        match self {
            Boundary::Circle(_) => Ok(self),
            Boundary::Path(steps) => {
                let steps = without_stops(steps, true);
                let runs = direction(&steps);
                if runs == Ordering::Equal {
                    return Err(ViewError::NoArea);
                }
                Ok(Boundary::Path(from_first(if runs == way { steps } else { reversed_loop(&steps) })))
            }
        }
    }
}

impl Stroke {
    fn shape(&self) -> Shape<'_> {
        let one = |s| Shape::Path { segments: Segments(Way::One(Some(s))), closed: false };
        match self {
            Stroke::Arc([x1, y1, xm, ym, x2, y2]) => {
                one(Segment::Arc { from: Point { x: *x1, y: *y1 }, via: Point { x: *xm, y: *ym }, to: Point { x: *x2, y: *y2 } })
            }
            Stroke::Circle(c) => circle(*c),
            Stroke::Line([x1, y1, x2, y2]) => one(Segment::Line { from: Point { x: *x1, y: *y1 }, to: Point { x: *x2, y: *y2 } }),
            Stroke::Path(steps) => {
                let closed = steps.len() > 1 && steps.first().map(|s| s.at) == steps.last().map(|s| s.at);
                Shape::Path { segments: Segments(Way::Steps { steps, at: 0, back: None }), closed }
            }
        }
    }

    /// This line in the one order; `None` when it has no length.
    fn normal(self) -> Option<Stroke> {
        let steps = match self {
            Stroke::Circle(_) => return Some(self),
            Stroke::Line([x1, y1, x2, y2]) => vec![Step { at: Point { x: x1, y: y1 }, via: None }, Step { at: Point { x: x2, y: y2 }, via: None }],
            Stroke::Arc([x1, y1, xm, ym, x2, y2]) => {
                vec![Step { at: Point { x: x1, y: y1 }, via: Some(Point { x: xm, y: ym }) }, Step { at: Point { x: x2, y: y2 }, via: None }]
            }
            Stroke::Path(steps) => steps,
        };
        let mut steps = without_stops(steps, false);
        if steps.first().map(|s| s.at) == steps.last().map(|s| s.at) {
            steps.pop();
            let back = reversed_loop(&steps);
            let mut steps = match direction(&steps) {
                Ordering::Greater => from_first(steps),
                Ordering::Less => from_first(back),
                // There and back again: neither way runs round, so the one whose numbers come first.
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
                Some(v) => Stroke::Arc([a.at.x, a.at.y, v.x, v.y, b.at.x, b.at.y]),
                None => Stroke::Line([a.at.x, a.at.y, b.at.x, b.at.y]),
            },
            _ => Stroke::Path(steps),
        })
    }
}

fn circle([x, y, radius]: [i32; 3]) -> Shape<'static> {
    Shape::Circle { centre: Point { x, y }, radius }
}

/// `steps` with each arc whose points lie in one line made straight, and each step of no length left out. In a `closed` path the
/// last step leads to the first; in an open one it leads nowhere.
fn without_stops(steps: Vec<Step>, closed: bool) -> Vec<Step> {
    let Some(first) = steps.first().copied() else { return steps };
    let mut out: Vec<Step> = Vec::with_capacity(steps.len());
    let mut rest = steps.into_iter().peekable();
    while let Some(s) = rest.next() {
        let next = rest.peek().map(|n| n.at).or(closed.then_some(first.at));
        let Some(next) = next else {
            out.push(Step { at: s.at, via: None });
            break;
        };
        let via = s.via.filter(|v| turn(s.at, *v, next) != 0);
        if next != s.at {
            out.push(Step { at: s.at, via });
        }
    }
    out
}

/// Which way the closed path `steps` runs, by the polygon through all its points, an arc's middle point included: `Greater`
/// anticlockwise, `Less` clockwise, `Equal` with no area.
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

/// The closed path `steps` run the other way.
fn reversed_loop(steps: &[Step]) -> Vec<Step> {
    let mut open = steps.to_vec();
    open.extend(steps.first().map(|s| Step { at: s.at, via: None }));
    let mut back = reversed(&open);
    back.pop();
    back
}

/// The open path `steps` run the other way: each arc's middle point goes to the step at its other end.
fn reversed(steps: &[Step]) -> Vec<Step> {
    let arcs = steps.iter().rev().skip(1).map(|s| s.via).chain([None]);
    steps.iter().rev().zip(arcs).map(|(s, via)| Step { at: s.at, via }).collect()
}

/// The closed path `steps` from the start that puts its numbers first, which is at its point with the smallest x, then y. Its time
/// grows with the number of steps only, however often a point comes back.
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

/// What is wrong with a text that is not JSON, or not of the shape asked for. A long value it quotes is cut in the middle: the
/// reason and the place in the text stand at the end.
pub(crate) fn shape_problem(e: &serde_json::Error) -> String {
    const START: usize = 100;
    const END: usize = 200;
    if e.is_eof() {
        return "it ends too soon, so the 3D program may still be writing it".to_string();
    }
    let text = strip_hidden(&e.to_string());
    let long = text.chars().count();
    if long <= START + END { text } else { clip(&text, START) + &text.chars().skip(long - END).collect::<String>() }
}
