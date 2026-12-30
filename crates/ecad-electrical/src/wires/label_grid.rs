//! Cells for laying out a page's labels: the page's lines, its devices and the labels placed so
//! far, each kept under the cells its box covers, so trying a place for a label looks only at
//! what lies near it ([`crate::wires::labels`], [`crate::panel::labels`]). Built for one layout and dropped after it;
//! [`crate::wires::facing`] files a page's symbols and lines in the same way.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use ecad_model::Pt;

/// The side of a cell, in millimetres: a few label heights.
const CELL_MM: f64 = 10.0;
/// Most cells one box is filed under. A box past it (a hostile huge line) goes on the list every
/// query returns, so it costs one look per query instead of a page of cells.
const MAX_CELLS: i64 = 1_024;

/// An axis-aligned box `(lo, hi)`.
pub type Bbox = (Pt, Pt);

/// The sum of `areas`, added up from the smallest: the same to the last digit in whatever order they were found, so that two
/// places that cover as much stay equal.
pub(crate) fn total(areas: impl Iterator<Item = f64>) -> f64 {
    let mut areas: Vec<f64> = areas.filter(|a| *a != 0.0).collect();
    areas.sort_by(f64::total_cmp);
    areas.into_iter().sum()
}

/// Spreads the two numbers of a cell over a table: a page asks for cells far more often than it files under them. The numbers come
/// from positions on a page, so they need no guard against chosen ones.
#[derive(Debug, Clone, Default)]
struct CellHasher(u64);

impl Hasher for CellHasher {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_u64(u64::from(*b)));
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(23) ^ n).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    fn write_i64(&mut self, n: i64) {
        self.write_u64(n.cast_unsigned());
    }
}

/// Items of type `T`, each filed under the cells its box covers.
#[derive(Debug, Clone)]
pub struct Grid<T> {
    items: Vec<T>,
    cells: HashMap<(i64, i64), Vec<usize>, BuildHasherDefault<CellHasher>>,
    /// Items whose box covers more than [`MAX_CELLS`] cells or is not finite: in every answer.
    everywhere: Vec<usize>,
}

impl<T> Default for Grid<T> {
    fn default() -> Self {
        Grid { items: Vec::new(), cells: HashMap::default(), everywhere: Vec::new() }
    }
}

/// The cell range `(x0, y0, x1, y1)` box `b` covers, or `None` when it is not finite or covers
/// more than [`MAX_CELLS`] cells.
fn range(b: &Bbox) -> Option<(i64, i64, i64, i64)> {
    let (lo, hi) = b;
    if !(lo.is_finite() && hi.is_finite()) {
        return None;
    }
    // `as` saturates for numbers past the i64 range, so a far box still gets a (huge) range.
    let cell = |v: f64| (v / CELL_MM).floor() as i64;
    let (x0, y0, x1, y1) = (cell(lo.x.min(hi.x)), cell(lo.y.min(hi.y)), cell(lo.x.max(hi.x)), cell(lo.y.max(hi.y)));
    let count = x1.checked_sub(x0)?.checked_add(1)?.checked_mul(y1.checked_sub(y0)?.checked_add(1)?)?;
    (count <= MAX_CELLS).then_some((x0, y0, x1, y1))
}

impl<T> Grid<T> {
    /// File `item` under the cells box `b` covers.
    pub fn insert(&mut self, b: Bbox, item: T) {
        let i = self.items.len();
        self.items.push(item);
        match range(&b) {
            Some((x0, y0, x1, y1)) => {
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        self.cells.entry((x, y)).or_default().push(i);
                    }
                }
            }
            None => self.everywhere.push(i),
        }
    }

    /// The items filed under any cell box `b` covers, each once and in the order they were filed: every item whose box
    /// meets `b`, and possibly a few more from the same cells. A box `b` too large to look up cell by cell
    /// gets every item.
    pub fn near(&self, b: &Bbox) -> Vec<&T> {
        let mut ix: Vec<usize> = match range(b) {
            Some((x0, y0, x1, y1)) => {
                let mut v = self.everywhere.clone();
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        v.extend(self.cells.get(&(x, y)).into_iter().flatten().copied());
                    }
                }
                v
            }
            None => (0..self.items.len()).collect(),
        };
        ix.sort_unstable();
        ix.dedup();
        ix.into_iter().filter_map(|i| self.items.get(i)).collect()
    }

    /// Whether `is` says yes to one of the items [`Grid::near`] box `b`, asked until one does; an item may be asked more than once.
    pub fn any_near(&self, b: &Bbox, mut is: impl FnMut(&T) -> bool) -> bool {
        let mut ask = |ix: &[usize]| ix.iter().filter_map(|i| self.items.get(*i)).any(&mut is);
        match range(b) {
            Some((x0, y0, x1, y1)) => {
                ask(&self.everywhere) || (x0..=x1).any(|x| (y0..=y1).any(|y| self.cells.get(&(x, y)).is_some_and(|ix| ask(ix))))
            }
            None => self.items.iter().any(is),
        }
    }

    /// Whether `is` says yes to one of the items near the line from `from` to `to`, asked from `from` on until one does;
    /// an item may be asked more than once.
    pub fn any_along(&self, from: Pt, to: Pt, mut is: impl FnMut(&T) -> bool) -> bool {
        let pieces = (from.dist(to) / CELL_MM).ceil().max(1.0);
        if pieces > MAX_CELLS as f64 {
            return self.items.iter().any(is);
        }
        let at = |i: f64| Pt::new(from.x + (to.x - from.x) * (i / pieces), from.y + (to.y - from.y) * (i / pieces));
        (0..pieces as u32).map(f64::from).any(|i| {
            let (a, b) = (at(i), at(i + 1.0));
            self.any_near(&(Pt::new(a.x.min(b.x), a.y.min(b.y)), Pt::new(a.x.max(b.x), a.y.max(b.y))), &mut is)
        })
    }
}

/// Box `b` grown by `by` on every side.
pub fn grown(b: &Bbox, by: f64) -> Bbox {
    (Pt::new(b.0.x - by, b.0.y - by), Pt::new(b.1.x + by, b.1.y + by))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bx(x0: f64, y0: f64, x1: f64, y1: f64) -> Bbox {
        (Pt::new(x0, y0), Pt::new(x1, y1))
    }

    /// A query returns the items near the box and none of the far ones, each once.
    #[test]
    fn a_query_returns_only_what_is_near_the_box() {
        let mut g = Grid::default();
        // A row of short lines 30 mm apart, and one line crossing three cells.
        for i in 0..20 {
            let x = f64::from(i) * 30.0;
            g.insert(bx(x, 0.0, x + 5.0, 0.0), i);
        }
        g.insert(bx(0.0, 50.0, 25.0, 50.0), 100);
        let mut near: Vec<i32> = g.near(&bx(58.0, -2.0, 66.0, 2.0)).into_iter().copied().collect();
        near.sort_unstable();
        assert_eq!(near, [2], "only the line at x 60");
        assert_eq!(g.near(&bx(12.0, 48.0, 13.0, 52.0)).into_iter().copied().collect::<Vec<_>>(), [100], "the long line once");
        assert!(g.near(&bx(1000.0, 1000.0, 1001.0, 1001.0)).is_empty());
    }

    /// Every item whose box meets the query box is returned, whatever cells they share.
    #[test]
    fn every_item_meeting_the_box_is_returned() {
        let mut g = Grid::default();
        let boxes: Vec<Bbox> =
            (0..200).map(f64::from).map(|i| bx(i * 3.7 % 97.0, i * 5.3 % 89.0, i * 3.7 % 97.0 + 4.0, i * 5.3 % 89.0 + 2.0)).collect();
        for (i, b) in boxes.iter().enumerate() {
            g.insert(*b, i);
        }
        let q = bx(40.0, 40.0, 52.0, 47.0);
        let meets = |b: &Bbox| b.0.x <= q.1.x && q.0.x <= b.1.x && b.0.y <= q.1.y && q.0.y <= b.1.y;
        let near: Vec<usize> = g.near(&q).into_iter().copied().collect();
        for (i, b) in boxes.iter().enumerate() {
            if meets(b) {
                assert!(near.contains(&i), "box {i} meets the query");
            }
        }
        assert!(near.len() < boxes.len() / 2, "a query looks at a part of the page: {}", near.len());
        let mut asked = 0;
        for (i, b) in boxes.iter().enumerate().filter(|(_, b)| meets(b)) {
            assert!(g.any_near(&q, |x| *x == i), "box {i} is asked about");
            // A line through its middle.
            let c = Pt::new((b.0.x + b.1.x) / 2.0, (b.0.y + b.1.y) / 2.0);
            assert!(g.any_along(Pt::new(c.x - 40.0, c.y - 25.0), Pt::new(c.x + 40.0, c.y + 25.0), |x| *x == i), "box {i} is on the line");
        }
        assert!(!g.any_along(Pt::new(0.0, 0.0), Pt::new(90.0, 0.0), |_| {
            asked += 1;
            false
        }));
        assert!(asked < boxes.len(), "a line looks at what is along it: {asked}");
    }

    /// A huge or broken box never fills a page of cells: it is in every answer instead.
    #[test]
    fn a_huge_or_broken_box_is_in_every_answer() {
        let mut g = Grid::default();
        g.insert(bx(-1e300, -1e300, 1e300, 1e300), "huge");
        g.insert(bx(f64::NAN, 0.0, 1.0, 1.0), "broken");
        g.insert(bx(0.0, 0.0, 1.0, 1.0), "small");
        assert!(g.cells.values().map(Vec::len).sum::<usize>() < 10);
        let mut near: Vec<&str> = g.near(&bx(500.0, 500.0, 501.0, 501.0)).into_iter().copied().collect();
        near.sort_unstable();
        assert_eq!(near, ["broken", "huge"]);
        assert_eq!(g.near(&bx(-1e300, -1e300, 1e300, 1e300)).len(), 3, "a huge query gets everything");
    }
}
