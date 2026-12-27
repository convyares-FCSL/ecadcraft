// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What a click, a window, a fence or a polygon on the page selects.
//!
//! # Semantics
//! - Only what shows can be selected, and by what it draws: a placed block by the shapes in it that show, a line with a
//!   width by its middle.
//! - A text is hit anywhere in its box, turned with it. A filled shape is hit anywhere inside, except by a click in a
//!   placed block: there its edges count, so a symbol's background does not catch every click meant for what is on it.
//! - A blank area is hit by its edges, wherever it stands and whether or not they are drawn. A hole is not part of it.
//! - The shape drawn last is on top, and a click takes the topmost.
//! - A window or a window polygon takes what is drawn wholly inside it; a crossing one also what it touches.
//! - Selections are in draw order, [`pick_all`] topmost first.
//!
//! Excluded: which of them a command accepts, and the ways to ask for one (window, crossing, last); that is the session's.

use std::collections::HashMap;

use super::doc::{BlockBoundsCache, Drawing, Entity, EntityKind, Handle, entity_bounds_cached};
use super::geom::{Bounds2, Line, Vec2, line_line, point_in_polygon};
use super::render::{Kind, Options, build_entities};
use super::text::{Fonts, drawn, place};

/// What a shape draws, for hitting it.
#[derive(Default)]
struct Drawn {
    /// Lines through their points; a dot is one point.
    lines: Vec<Vec<Vec2>>,
    /// Closed areas.
    areas: Vec<Vec<Vec2>>,
    /// Pieces of areas whose edges are among the lines; the seams between the pieces are nothing to hit.
    insides: Vec<[Vec2; 3]>,
    /// The points a window must hold, when they are not those of the lines and areas: a text's letters.
    ink: Option<Vec<Vec2>>,
}

impl Drawn {
    /// What `e` draws, its curves followed to within `tolerance`.
    fn of(d: &Drawing, e: &Entity, tolerance: f64) -> Drawn {
        let mut out = Drawn::default();
        match &e.kind {
            EntityKind::Text(_) | EntityKind::Paragraph(_) => {
                let Some(t) = drawn(Fonts::shared(), d, &e.kind) else { return out };
                let placed = place(Fonts::shared(), d, &t);
                let letters = placed.shaped.glyphs.iter().flat_map(|g| g.outlines()).flatten();
                let ink: Vec<Vec2> = placed.shaped.strokes.iter().flatten().copied().chain(letters).filter(|p| p.is_finite()).collect();
                if !ink.is_empty() {
                    out = Drawn { areas: vec![placed.click.to_vec()], ink: Some(ink), ..out };
                }
            }
            EntityKind::Insert(_) => {
                let list = build_entities(d, [e], &Options { tolerance, linetypes: false, ..Options::default() });
                for m in &list.marks {
                    let pts = list.points(m);
                    match m.kind {
                        Kind::Polyline | Kind::Point | Kind::Picture => out.lines.push(pts.to_vec()),
                        Kind::Tris => out.areas.extend(pts.as_chunks::<3>().0.iter().map(|t| t.to_vec())),
                        Kind::Mask => {
                            let pieces = pts.as_chunks::<3>().0;
                            out.lines.extend(rim(pieces));
                            out.insides.extend(pieces);
                        }
                    }
                }
            }
            kind => {
                for piece in kind.prims() {
                    piece.trace(tolerance, &mut out.lines, &mut out.areas);
                }
            }
        }
        out
    }

    /// The straight pieces of its lines and of the edges of its areas.
    fn edges(&self) -> impl Iterator<Item = Line> {
        let lines = self.lines.iter().flat_map(|l| l.iter().zip(l.iter().skip(1)));
        let areas = self.areas.iter().flat_map(|a| a.iter().zip(a.iter().cycle().skip(1)));
        lines.chain(areas).map(|(a, b)| Line::new(*a, *b))
    }

    /// What it covers.
    fn fills(&self) -> impl Iterator<Item = &[Vec2]> {
        self.areas.iter().map(Vec::as_slice).chain(self.insides.iter().map(|t| t.as_slice()))
    }

    fn points(&self) -> impl Iterator<Item = Vec2> {
        self.lines.iter().chain(&self.areas).flatten().copied()
    }

    /// Whether every point it draws is `inside`; nothing drawn is not.
    fn all(&self, inside: impl Fn(Vec2) -> bool) -> bool {
        match &self.ink {
            Some(ink) => ink.iter().all(|p| inside(*p)),
            None => self.points().next().is_some() && self.points().all(inside),
        }
    }

    fn crosses(&self, line: &Line) -> bool {
        self.edges().any(|e| line_line(line, &e).is_some())
    }
}

/// The edges of the area `pieces` make together: the sides that only one of them has.
fn rim(pieces: &[[Vec2; 3]]) -> impl Iterator<Item = Vec<Vec2>> {
    let key = |p: Vec2| (p.x.to_bits(), p.y.to_bits());
    let mut sides: HashMap<_, (Vec2, Vec2, usize)> = HashMap::new();
    for (a, b) in pieces.iter().flat_map(|[a, b, c]| [(*a, *b), (*b, *c), (*c, *a)]) {
        let ends = if key(a) < key(b) { (key(a), key(b)) } else { (key(b), key(a)) };
        sides.entry(ends).or_insert((a, b, 0)).2 += 1;
    }
    sides.into_values().filter(|(.., times)| *times == 1).map(|(a, b, _)| vec![a, b])
}

/// The shapes that can be selected and may draw something in `area`, in draw order. The box is a quick one, a guess for a
/// text, so it is taken with room to spare.
fn near(d: &Drawing, area: Bounds2) -> impl DoubleEndedIterator<Item = &Entity> {
    let mut cache = BlockBoundsCache::default();
    let may = move |e: &&Entity| {
        let b = entity_bounds_cached(d, e, 0, &mut cache);
        let guess = matches!(e.kind, EntityKind::Text(_) | EntityKind::Paragraph(_) | EntityKind::Insert(_));
        d.is_visible(e) && b.expand(if guess { b.width().max(b.height()) } else { 0.0 }).intersects(&area)
    };
    d.model.iter().map(AsRef::as_ref).filter(may).collect::<Vec<_>>().into_iter()
}

/// How closely curves are followed for a selection of this size.
pub(in crate::own) fn tolerance(area: &Bounds2) -> f64 {
    (area.width() + area.height()).max(1e-9) / 2000.0
}

/// The same for a selection that must hold a shape whole: closer, so that a curve just outside it is seen to be.
fn close(area: &Bounds2, crossing: bool) -> f64 {
    if crossing { tolerance(area) } else { tolerance(area) / 100.0 }
}

/// Every shape within `aperture` of `p`, topmost first.
fn hits(d: &Drawing, p: Vec2, aperture: f64) -> impl Iterator<Item = Handle> {
    near(d, Bounds2::new(p, p).expand(aperture))
        .rev()
        .filter(move |e| {
            let drawn = Drawn::of(d, e, aperture / 4.0);
            let inside = !matches!(e.kind, EntityKind::Insert(_)) && drawn.areas.iter().any(|a| point_in_polygon(a, p));
            let dots = drawn.lines.iter().filter_map(|l| if let [dot] = l.as_slice() { Some(dot.dist(p)) } else { None });
            inside || drawn.edges().map(|l| l.dist(p)).chain(dots).any(|far| far <= aperture)
        })
        .map(|e| e.handle)
}

/// The shape a click at `p` takes: the topmost within `aperture`.
pub fn pick(d: &Drawing, p: Vec2, aperture: f64) -> Option<Handle> {
    hits(d, p, aperture).next()
}

/// Every shape a click at `p` may mean, topmost first.
pub fn pick_all(d: &Drawing, p: Vec2, aperture: f64) -> Vec<Handle> {
    hits(d, p, aperture).collect()
}

/// What a window takes: wholly inside it, or, `crossing`, also touching it.
pub fn select_window(d: &Drawing, window: Bounds2, crossing: bool) -> Vec<Handle> {
    let corners = window.corners();
    let sides = || corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| Line::new(*a, *b));
    let takes = |e: &&Entity| {
        let drawn = Drawn::of(d, e, close(&window, crossing));
        if !crossing {
            return drawn.all(|p| window.contains(p));
        }
        // Lines reach in, or the window lies in a filled area.
        drawn.points().any(|p| window.contains(p))
            || sides().any(|side| drawn.crosses(&side))
            || drawn.fills().any(|a| corners.iter().any(|c| point_in_polygon(a, *c)))
    };
    near(d, window).filter(takes).map(|e| e.handle).collect()
}

/// What a line through the points of `fence` crosses.
pub fn select_fence(d: &Drawing, fence: &[Vec2]) -> Vec<Handle> {
    let area = Bounds2::from_points(fence.iter().copied());
    let tolerance = tolerance(&area);
    let lines: Vec<Line> = fence.iter().zip(fence.iter().skip(1)).map(|(a, b)| Line::new(*a, *b)).collect();
    let takes = |e: &&Entity| {
        let drawn = Drawn::of(d, e, tolerance);
        lines.iter().any(|l| drawn.crosses(l))
    };
    near(d, area.expand(tolerance)).filter(takes).map(|e| e.handle).collect()
}

/// What the closed polygon through `corners` takes: wholly inside it, or, `crossing`, also touching its edge.
pub fn select_polygon(d: &Drawing, corners: &[Vec2], crossing: bool) -> Vec<Handle> {
    select_polygon_at(d, corners, crossing, close(&Bounds2::from_points(corners.iter().copied()), crossing))
}

/// The same with curves followed to within `tolerance`.
pub(in crate::own) fn select_polygon_at(d: &Drawing, corners: &[Vec2], crossing: bool, tolerance: f64) -> Vec<Handle> {
    if corners.len() < 3 {
        return Vec::new();
    }
    let area = Bounds2::from_points(corners.iter().copied());
    let sides: Vec<Line> = corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| Line::new(*a, *b)).collect();
    let inside = |p: Vec2| point_in_polygon(corners, p);
    let takes = |e: &&Entity| {
        let drawn = Drawn::of(d, e, tolerance);
        let crossed = sides.iter().any(|s| drawn.crosses(s));
        if crossing { crossed || drawn.points().any(inside) } else { !crossed && drawn.all(inside) }
    };
    near(d, area).filter(takes).map(|e| e.handle).collect()
}

/// The shapes of the group called `name` that show; `None` when there is no such group.
pub fn select_group(d: &Drawing, name: &str) -> Option<Vec<Handle>> {
    let group = d.groups.iter().find(|g| g.name.eq_ignore_ascii_case(name.trim()))?;
    Some(group.members.iter().copied().filter(|h| d.model.get(*h).is_some_and(|e| d.is_visible(e))).collect())
}
