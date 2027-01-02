//! The grid of cells the wire checks look things up in: which routes touch a cell, and how near a point is to a segment.

use super::*;
pub(super) type Cell = (PageId, i64, i64);

pub(super) fn cell_of(page: PageId, p: Pt) -> Option<Cell> {
    if !p.is_finite() {
        return None;
    }
    Some((page, (p.x / GRID_MM).floor() as i64, (p.y / GRID_MM).floor() as i64))
}

/// The cells a segment's box (grown by `by`) covers; capped, so a hostile huge segment
/// cannot cost more than a page.
pub(super) fn cells_of_segment(page: PageId, a: Pt, b: Pt, by: f64) -> Vec<Cell> {
    let (Some(lo), Some(hi)) =
        (cell_of(page, Pt::new(a.x.min(b.x) - by, a.y.min(b.y) - by)), cell_of(page, Pt::new(a.x.max(b.x) + by, a.y.max(b.y) + by)))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for x in lo.1..=hi.1 {
        for y in lo.2..=hi.2 {
            out.push((page, x, y));
            if out.len() > 10_000 {
                return out;
            }
        }
    }
    out
}

/// The per-page grid of route segments and free route ends. A cell seldom holds more than one or two of them, and a project has
/// tens of thousands of cells, so each holds a short sorted list and nothing is kept twice.
#[derive(Debug, Clone, Default)]
pub(crate) struct Grid {
    segments: HashMap<Cell, Vec<(RouteId, usize)>>,
    ends: HashMap<Cell, Vec<(RouteId, End)>>,
    /// What each route put in the grid, to take it out again.
    placed: HashMap<RouteId, Placed>,
}

#[derive(Debug, Clone)]
struct Placed {
    page: PageId,
    /// Segment `i` runs from point `i` to the next.
    points: Vec<Pt>,
    /// How near a place counts as on it ([`on_wire`]).
    near: f64,
    /// Its free ends.
    ends: Vec<(End, Pt)>,
}

impl Placed {
    /// The ends of segment `i`.
    fn segment(&self, i: usize) -> Option<(Pt, Pt)> {
        Some((*self.points.get(i)?, *self.points.get(i.checked_add(1)?)?))
    }

    /// Each cell a segment touches, with the segment.
    fn segment_cells(&self) -> impl Iterator<Item = (Cell, usize)> + '_ {
        let cells = |(i, w): (usize, &[Pt])| match w {
            [a, b] => cells_of_segment(self.page, *a, *b, self.near).into_iter().map(|c| (c, i)).collect(),
            _ => Vec::new(),
        };
        self.points.windows(2).enumerate().flat_map(cells)
    }

    /// The cell of each free end.
    fn end_cells(&self) -> impl Iterator<Item = (Cell, End)> + '_ {
        self.ends.iter().filter_map(|(end, at)| Some((cell_of(self.page, *at)?, *end)))
    }
}

/// Puts `what` in its place in `cell`'s list.
fn put<T: Ord>(cells: &mut HashMap<Cell, Vec<T>>, cell: Cell, what: T) {
    let list = cells.entry(cell).or_default();
    if let Err(at) = list.binary_search(&what) {
        if list.len() < 4 {
            list.reserve_exact(1);
        }
        list.insert(at, what);
    }
}

/// Takes `what` out of `cell`'s list, and the list with its last.
fn take<T: Ord>(cells: &mut HashMap<Cell, Vec<T>>, cell: Cell, what: &T) {
    let Some(list) = cells.get_mut(&cell) else { return };
    if let Ok(at) = list.binary_search(what) {
        list.remove(at);
    }
    if list.is_empty() {
        cells.remove(&cell);
    }
}

impl Grid {
    pub(super) fn remove(&mut self, c: RouteId) {
        let Some(p) = self.placed.remove(&c) else { return };
        for (cell, i) in p.segment_cells() {
            take(&mut self.segments, cell, &(c, i));
        }
        for (cell, end) in p.end_cells() {
            take(&mut self.ends, cell, &(c, end));
        }
    }

    pub(super) fn insert(&mut self, doc: &Document, c: RouteId) {
        self.remove(c);
        let Some(route) = doc.routes().get(&c) else { return };
        let v = &route.points;
        let ends = [(End::A, v.first().copied()), (End::B, v.last().copied())].into_iter().zip(route.ends);
        let ends = ends.filter(|(_, e)| *e == RouteEnd::Free).filter_map(|((end, at), _)| Some((end, at.filter(|p| p.is_finite())?))).collect();
        let placed = Placed { page: route.page, points: v.to_vec(), near: on_wire(doc), ends };
        for (cell, i) in placed.segment_cells() {
            put(&mut self.segments, cell, (c, i));
        }
        for (cell, end) in placed.end_cells() {
            put(&mut self.ends, cell, (c, end));
        }
        self.placed.insert(c, placed);
    }

    /// The cells `c` occupies now.
    pub(super) fn cells(&self, c: RouteId) -> BTreeSet<Cell> {
        self.placed.get(&c).into_iter().flat_map(|p| p.segment_cells().map(|(c, _)| c).chain(p.end_cells().map(|(c, _)| c))).collect()
    }

    /// Routes with a free end in any of `cells` (and the 8 cells round each). A cell at the edge of
    /// the grid's range (a point at about 1e308 mm) has no neighbours past that edge.
    pub(super) fn loose_near(&self, cells: &BTreeSet<Cell>) -> BTreeSet<RouteId> {
        let mut out = BTreeSet::new();
        for (page, x, y) in cells {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let (Some(nx), Some(ny)) = (x.checked_add(dx), y.checked_add(dy)) else { continue };
                    if let Some(s) = self.ends.get(&(*page, nx, ny)) {
                        out.extend(s.iter().map(|(c, _)| *c));
                    }
                }
            }
        }
        out
    }

    /// Whether `at` on `page` lies on the interior of another route, or on another free end: the
    /// route it lies on.
    pub(super) fn under(&self, page: PageId, at: Pt, me: RouteId) -> Option<(RouteId, bool)> {
        let cell = cell_of(page, at)?;
        for (c, i) in self.segments.get(&cell).into_iter().flatten() {
            if *c == me {
                continue;
            }
            let Some(p) = self.placed.get(c) else { continue };
            let Some((a, b)) = p.segment(*i) else { continue };
            if near_segment(at, a, b, p.near) && !at.near(a, p.near) && !at.near(b, p.near) {
                return Some((*c, false));
            }
        }
        for (c, end) in self.ends.get(&cell).into_iter().flatten() {
            if *c == me {
                continue;
            }
            let Some(p) = self.placed.get(c) else { continue };
            if p.ends.iter().any(|(e, x)| e == end && x.near(at, p.near)) {
                return Some((*c, true));
            }
        }
        None
    }
}

pub(super) fn near_segment(p: Pt, a: Pt, b: Pt, by: f64) -> bool {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let q = Pt::new(a.x + t * dx, a.y + t * dy);
    q.is_finite() && q.near(p, by)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_at_the_edge_of_the_range_has_no_neighbours_past_it() {
        let page = PageId(1);
        let far = cell_of(page, Pt::new(1e308, -1e308));
        assert_eq!(far, Some((page, i64::MAX, i64::MIN)));
        let cells: BTreeSet<Cell> = far.into_iter().collect();
        assert!(Grid::default().loose_near(&cells).is_empty());
    }

    /// A cell holds what touches it in order, takes no more room than that, and goes with its last.
    #[test]
    fn a_cell_holds_what_touches_it_and_goes_with_its_last() {
        let (cell, mut cells) = ((PageId(1), 0, 0), HashMap::new());
        for route in [3, 1, 2, 1] {
            put(&mut cells, cell, (RouteId(route), 0));
        }
        let held = &cells[&cell];
        assert_eq!(held.iter().map(|(r, _)| r.0).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(held.capacity(), 3);
        for route in [2, 9, 1, 3] {
            take(&mut cells, cell, &(RouteId(route), 0));
        }
        assert!(cells.is_empty());
    }
}
