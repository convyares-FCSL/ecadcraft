//! A set of wires on its page: laid between its ends, clear of what is there, and run from one click to the next.

use ecad_model::{Document, PageId, Pt};

use super::hold::{Hold, Kind, Look, Met};
use super::lay::{Ends, Laid, Step, along, way};
use super::{STEP_MM, Turn};
use crate::wires::placing::elbow;
use crate::wires::router::{self, Obstacles};

const EPS: f64 = 1e-6;

/// A set of wires and what is on its page.
#[derive(Debug, Clone)]
pub struct Set<'a> {
    pub wires: usize,
    /// How far apart the wires are where neither end says.
    pub spacing: f64,
    /// [`STEP_MM`] in the page's unit.
    pub step: f64,
    pub start: &'a Hold,
    pub end: &'a Hold,
    /// The page's symbols and wires.
    pub page: &'a Obstacles,
}

/// The way a set has run so far: the first wire's corners, and the turn at each.
#[derive(Debug, Clone, Copy)]
pub struct Way<'a> {
    pub points: &'a [Pt],
    pub turns: &'a [Turn],
}

impl Set<'_> {
    fn ends(&self) -> Ends<'_> {
        Ends { wires: self.wires, spacing: self.spacing, start: self.start, end: self.end, out: self.step }
    }

    /// The wires along `path`, and whether they are sound and clear of the page.
    ///
    /// # Semantics
    /// Points at both ends that are not in line are joined with a step to the side, in the middle of the run or as near it
    /// as is clear. A wire from a point that has one leaving it the same way starts on that one, where they part.
    /// The cross pieces of a step are as far apart as the wires, or half or a quarter as far, down to [`STEP_MM`], where there is less room.
    pub fn settle(&self, path: Way<'_>) -> (Laid, bool) {
        self.settle_at(path, &self.gaps())
    }

    fn gaps(&self) -> Vec<f64> {
        let wide = self.ends().gap();
        let closer = std::iter::successors(Some(wide / 2.0), |g| Some(g / 2.0)).take_while(|g| *g >= self.step - EPS);
        std::iter::once(wide).chain(closer).collect()
    }

    fn settle_at(&self, path: Way<'_>, gaps: &[f64]) -> (Laid, bool) {
        let ends = self.ends();
        let mut steps: Vec<Step> = Vec::new();
        match ends.steps_aside(path.points) {
            Some(u) => {
                let (Some(a), Some(b)) = (path.points.first().map(|p| along(u, *p)), path.points.last().map(|p| along(u, *p))) else {
                    return (Laid::default(), false);
                };
                let (lo, hi) = (a.min(b), a.max(b));
                let first = (lo / self.step).ceil();
                let mut places: Vec<f64> = (0..400).map(|k| (first + f64::from(k)) * self.step).take_while(|v| *v <= hi).collect();
                places.sort_by(|x, y| (x - (a + b) / 2.0).abs().total_cmp(&(y - (a + b) / 2.0).abs()));
                places.truncate(48);
                for gap in gaps.iter().copied() {
                    steps.push(Step { at: None, gap });
                    steps.extend(places.iter().map(|at| Step { at: Some(*at), gap }));
                }
                // The middle itself only where no place on the grid is clear.
                steps.sort_by_key(|s| s.at.is_none());
            }
            None => steps.extend(gaps.iter().map(|gap| Step { at: None, gap: *gap })),
        }
        let mut best: Option<Laid> = None;
        for step in steps {
            let mut laid = ends.lay(path.points, path.turns, step);
            laid.sound &= self.part_from_theirs(&mut laid.wires);
            if laid.sound && self.clear(&laid.wires) {
                return (laid, true);
            }
            if best.as_ref().is_none_or(|b| laid.sound && !b.sound) {
                best = Some(laid);
            }
        }
        (best.unwrap_or_default(), false)
    }

    /// Starts and ends each wire where it parts from the one already leaving its point the same way. False when one never
    /// does.
    fn part_from_theirs(&self, wires: &mut [Vec<Pt>]) -> bool {
        let mut parted = true;
        for (i, w) in wires.iter_mut().enumerate() {
            for hold in [self.start, self.end] {
                if let (Some(Met::Point(_)), Some(at)) = (hold.on.get(i), hold.at.get(i)) {
                    let last = w.len().saturating_sub(1);
                    let (here, next) = if std::ptr::eq(hold, self.start) { (0, 1) } else { (last, last.saturating_sub(1)) };
                    let (Some(p), Some(q)) = (w.get(here).copied(), w.get(next).copied()) else { continue };
                    let Some((u, far)) = way(p, q).filter(|_| p.near(*at, EPS)).and_then(|u| Some((u, self.leaving(p, u)?))) else { continue };
                    let cut = far.min(p.dist(q));
                    if w.len() == 2 && cut >= p.dist(q) - EPS {
                        parted = false;
                        continue;
                    }
                    if let Some(x) = w.get_mut(here) {
                        *x = Pt::new(p.x + u.x * cut, p.y + u.y * cut);
                    }
                    w.dedup_by(|a, b| a.near(*b, EPS));
                }
            }
        }
        parted
    }

    /// How far the wire that leaves `p` the way `u` runs straight, where there is one.
    fn leaving(&self, p: Pt, u: Pt) -> Option<f64> {
        self.page.runs.iter().find_map(|(a, b)| {
            let far = if a.near(p, EPS) {
                *b
            } else if b.near(p, EPS) {
                *a
            } else {
                return None;
            };
            (way(p, far) == Some(u)).then(|| p.dist(far))
        })
    }

    /// Whether no wire runs along another on the page, through its corner or end, or through a symbol.
    fn clear(&self, wires: &[Vec<Pt>]) -> bool {
        self.clear_of_wires(wires) && legs(wires).all(|(a, b)| self.page.bodies.iter().all(|x| !router::through_body(a, b, *x)))
    }

    fn clear_of_wires(&self, wires: &[Vec<Pt>]) -> bool {
        legs(wires).all(|(a, b)| router::straight_clear(a, b, self.page))
    }

    /// The first wire's corners from the last point of `so_far` to `to`, the mouse at `mouse`, so that the whole set is
    /// clear of the page: what a wire's own run is ([`router::corners`]), each corner turned as `turn` says. With nothing
    /// clear, the plain run the mouse points at.
    pub fn run(&self, so_far: Way<'_>, to: Pt, mouse: Pt, turn: Turn) -> Vec<Pt> {
        let Some(last) = so_far.points.last().copied() else { return Vec::new() };
        let whole = |corners: &[Pt]| -> (Vec<Pt>, Vec<Turn>) {
            let points: Vec<Pt> = so_far.points.iter().chain(corners).copied().chain([to]).collect();
            let turns = so_far.turns.iter().copied().chain(std::iter::repeat(turn)).take(points.len()).collect();
            (points, turns)
        };
        let gaps = self.gaps();
        let settled = |corners: &[Pt], gaps: &[f64]| {
            let (points, turns) = whole(corners);
            self.settle_at(Way { points: &points, turns: &turns }, gaps)
        };
        // A leg drawn straight is kept as drawn unless a wire of the set lies along one already there.
        if way(last, to).is_some() {
            let (laid, _) = settled(&[], &gaps);
            if laid.sound && self.clear_of_wires(&laid.wires) {
                return Vec::new();
            }
        }
        let first = so_far.points.len() == 1;
        let (start, end) = (self.start.body.filter(|_| first), self.end.body);
        // The wires leaving the points of the set are no obstacle to it: it starts on them.
        let mut page = self.page.clone();
        for hold in [self.start, self.end].into_iter().filter(|h| h.kind == Kind::Points) {
            for (p, u) in hold.at.iter().filter_map(|p| Some((*p, hold.way?))) {
                if let Some(far) = self.leaving(p, u) {
                    let q = Pt::new(p.x + u.x * far, p.y + u.y * far);
                    page.runs.retain(|(a, b)| !((a.near(p, EPS) && b.near(q, EPS)) || (b.near(p, EPS) && a.near(q, EPS))));
                    page.vertices.retain(|v| !v.near(p, EPS) && !v.near(q, EPS));
                }
            }
        }
        let inner = |path: &[Pt]| path.get(1..path.len().saturating_sub(1)).map(<[Pt]>::to_vec).unwrap_or_default();
        let room = self.ends().width() + self.step;
        let clear = |gap: &f64| router::clear_corners(last, to, mouse, start, end, &page, 0.0, room, &|path| settled(&inner(path), &[*gap]).1);
        let sound = || {
            router::clear_corners(last, to, mouse, start, end, &Obstacles { scale: page.scale, ..Obstacles::default() }, 0.0, room, &|path| {
                settled(&inner(path), &gaps).0.sound
            })
        };
        gaps.iter().find_map(clear).or_else(sound).unwrap_or_else(|| elbow(last, to, mouse).into_iter().collect())
    }
}

/// Every leg of every wire.
fn legs(wires: &[Vec<Pt>]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    wires.iter().flat_map(|w| w.windows(2).filter_map(|x| if let [a, b] = x { Some((*a, *b)) } else { None }))
}

/// [`STEP_MM`] in the project's length unit.
pub fn step(doc: &Document) -> f64 {
    STEP_MM * ecad_model::document::sheet::unit_scale(doc.settings().length_unit)
}

/// A set as it is drawn on its page: what to look for at its ends, and what is in its way.
#[derive(Debug, Clone)]
pub struct Draft<'a> {
    doc: &'a Document,
    page: PageId,
    look: Look<'a>,
    obstacles: &'a Obstacles,
}

/// A set worked out.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Drawn {
    /// The first wire's path as clicked, with the corners put in, and the turn at each point.
    pub path: Vec<Pt>,
    pub turns: Vec<Turn>,
    pub start: Hold,
    pub end: Hold,
    pub wires: Vec<Vec<Pt>>,
    /// Every wire turns and ends as it should: false where there is no room for them.
    pub sound: bool,
    /// How far the second wire is from the first.
    pub spacing: f64,
}

impl<'a> Draft<'a> {
    /// A set drawn on `page`, clear of its `obstacles`.
    pub fn new(doc: &'a Document, page: PageId, look: Look<'a>, obstacles: &'a Obstacles) -> Self {
        Draft { doc, page, look, obstacles }
    }

    /// What an end at `at` is on, the set being on the side of `toward`.
    pub fn hold(&self, at: Pt, toward: Option<Pt>) -> Hold {
        Hold::at(self.doc, self.page, at, toward, &self.look)
    }

    /// The set along `path` and on to `to` (the place, and where the mouse is), or as far as `path` goes. `landing`: it
    /// ends there, on what is there.
    pub fn draw(&self, path: &[Pt], turns: &[Turn], to: Option<(Pt, Pt)>, turn: Turn, landing: bool) -> Drawn {
        let (mut path, mut turns) = (path.to_vec(), turns.to_vec());
        let Some(first) = path.first().copied() else { return Drawn::default() };
        let start = self.hold(first, path.get(1).copied().or(to.map(|(p, _)| p)));
        let onto = |h: &Hold| h.at.first().copied().filter(|_| h.kind == Kind::Points);
        if let (Some(p), Some(at)) = (path.first_mut(), onto(&start)) {
            *p = at;
        }
        let far = to.map(|(p, _)| p).or(path.last().copied()).unwrap_or(first);
        let before = if to.is_some() { path.last() } else { path.len().checked_sub(2).and_then(|i| path.get(i)) }.copied();
        let end = if landing { self.hold(far, before) } else { Hold::default() };
        let set = Set { wires: self.look.wires, spacing: self.look.spacing, step: step(self.doc), start: &start, end: &end, page: self.obstacles };
        let goal = onto(&end).unwrap_or(far);
        match to {
            Some((_, mouse)) => {
                let corners = set.run(Way { points: &path, turns: &turns }, goal, mouse, turn);
                path.extend(corners);
                path.push(goal);
                turns.resize(path.len(), turn);
            }
            None => {
                if let Some(p) = path.last_mut() {
                    *p = goal;
                }
            }
        }
        let (laid, _) = set.settle(Way { points: &path, turns: &turns });
        let spacing = set.ends().gap();
        Drawn { path, turns, wires: laid.wires, sound: laid.sound, spacing, start, end }
    }
}
