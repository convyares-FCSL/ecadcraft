//! Where the columns stand: the order a person gave them, and which are in view when the table is scrolled sideways.

/// The columns `source` (its own order) in the person's order `kept`. One the kept order does not know stands after the
/// column it follows in the source; one the source does not have now keeps its place in the answer.
pub(crate) fn arranged(kept: &[u16], source: &[u16]) -> Vec<u16> {
    let mut order: Vec<u16> = Vec::with_capacity(kept.len().max(source.len()));
    for id in kept {
        if !order.contains(id) {
            order.push(*id);
        }
    }
    let mut before: Option<u16> = None;
    for id in source {
        if !order.contains(id) {
            let at = before.and_then(|b| order.iter().position(|x| *x == b)).map_or(0, |i| i + 1);
            order.insert(at, *id);
        }
        before = Some(*id);
    }
    order
}

/// `order` with column `id` put before `before` (`None`: last of all).
pub(crate) fn moved(order: &[u16], id: u16, before: Option<u16>) -> Vec<u16> {
    let mut out: Vec<u16> = order.iter().copied().filter(|x| *x != id).collect();
    let at = before.and_then(|b| out.iter().position(|x| *x == b)).unwrap_or(out.len());
    out.insert(at, id);
    out
}

/// The most of the view the columns that stay may take, so that the others can be read beside them.
const STAYS_MOST: f32 = 0.6;

/// One shown column.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    left: f32,
    width: f32,
    /// It stays in view: scrolled past the left edge, it stands there.
    stays: bool,
}

/// The shown columns side by side, from 0, in a view.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Layout {
    cols: Vec<Span>,
    pub(crate) total: f32,
    pub(crate) view: f32,
}

/// A column in view: its number, where it is drawn (from the view's left edge) and the part of it that can be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placed {
    pub(crate) i: usize,
    pub(crate) left: f32,
    pub(crate) width: f32,
    pub(crate) seen: (f32, f32),
}

impl Placed {
    pub(crate) fn right(&self) -> f32 {
        self.left + self.width
    }
}

/// The columns in view, from left to right.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct InView {
    pub(crate) cols: Vec<Placed>,
    /// Where the columns that stand at the left edge end, with others gone under them (0: none does).
    pub(crate) edge: f32,
}

impl Layout {
    /// Columns this wide, each with whether it stays in view, in a view `view` wide.
    pub(crate) fn new(widths: impl IntoIterator<Item = (f32, bool)>, view: f32) -> Self {
        let mut total = 0.0;
        let cols = widths
            .into_iter()
            .map(|(width, stays)| {
                let left = total;
                total += width;
                Span { left, width, stays }
            })
            .collect();
        Self { cols, total, view }
    }

    /// Whether the columns run past the view.
    pub(crate) fn scrolls(&self) -> bool {
        self.total > self.view + 0.5
    }

    /// The furthest it scrolls.
    pub(crate) fn furthest(&self) -> f32 {
        if self.scrolls() { self.total - self.view } else { 0.0 }
    }

    /// The columns seen when the table is scrolled `offset` to the right.
    pub(crate) fn in_view(&self, offset: f32) -> InView {
        let mut edge = 0.0f32;
        let mut stuck: Vec<Placed> = Vec::new();
        for (i, c) in self.cols.iter().enumerate().filter(|(_, c)| c.stays) {
            if c.left - offset < edge && edge + c.width <= self.view * STAYS_MOST {
                stuck.push(Placed { i, left: edge, width: c.width, seen: (edge, edge + c.width) });
                edge += c.width;
            }
        }
        let mut cols = stuck.clone();
        for (i, c) in self.cols.iter().enumerate() {
            let left = c.left - offset;
            let seen = (left.max(edge), (left + c.width).min(self.view));
            if seen.0 < seen.1 && !stuck.iter().any(|s| s.i == i) {
                cols.push(Placed { i, left, width: c.width, seen });
            }
        }
        InView { cols, edge }
    }

    /// The offset, nearest to `offset`, that brings column `i` whole into the view; one wider than the room is shown from
    /// its start.
    pub(crate) fn offset_for(&self, i: usize, offset: f32) -> f32 {
        let Some(c) = self.cols.get(i) else { return offset };
        if self.in_view(offset).cols.iter().any(|p| p.i == i && p.seen == (p.left, p.right())) {
            return offset;
        }
        // The room the columns before it take once they stand at the left edge.
        let mut edge = 0.0f32;
        for s in self.cols.iter().take(i).filter(|s| s.stays) {
            if edge + s.width <= self.view * STAYS_MOST {
                edge += s.width;
            }
        }
        offset.max(c.left + c.width - self.view).min(c.left - edge).clamp(0.0, self.furthest())
    }

    /// Where a column dragged to `x` (from the view's left edge) lands: the number of the shown column it goes before
    /// (one past the last: after them all), and where the mark for it stands. The first `fixed` keep their places.
    pub(crate) fn landing(&self, x: f32, offset: f32, fixed: usize) -> (usize, f32) {
        let seen = self.in_view(offset).cols;
        let Some(over) = seen.iter().find(|p| x < p.seen.1).or(seen.last()) else { return (fixed, 0.0) };
        let after = x >= (over.left + over.right()) / 2.0;
        if over.i < fixed {
            return (fixed, self.cols.get(fixed).map_or(self.total, |c| c.left).min(self.view));
        }
        if after { (over.i + 1, over.right().min(over.seen.1)) } else { (over.i, over.left.max(over.seen.0)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_column_stands_after_the_one_it_follows_in_the_source() {
        assert_eq!(arranged(&[], &[1, 2, 3]), [1, 2, 3]);
        assert_eq!(arranged(&[3, 1, 2], &[1, 2, 3]), [3, 1, 2]);
        assert_eq!(arranged(&[3, 1, 2], &[1, 9, 2, 3, 8]), [3, 8, 1, 9, 2], "9 follows 1, 8 follows 3");
        assert_eq!(arranged(&[2, 1], &[7, 1, 2]), [7, 2, 1], "a new first column is first");
        assert_eq!(arranged(&[2, 5, 1], &[1, 2]), [2, 5, 1], "one of another project keeps its place");
        assert_eq!(moved(&[1, 2, 3], 3, Some(1)), [3, 1, 2]);
        assert_eq!(moved(&[1, 2, 3], 1, None), [2, 3, 1]);
    }

    fn layout(view: f32) -> Layout {
        Layout::new([(100.0, true), (200.0, false), (200.0, false), (50.0, false)], view)
    }

    fn ids(v: &InView) -> Vec<usize> {
        v.cols.iter().map(|p| p.i).collect()
    }

    #[test]
    fn the_column_that_stays_stands_at_the_left_edge() {
        let l = layout(300.0);
        assert_eq!((ids(&l.in_view(0.0)), l.in_view(0.0).edge), (vec![0, 1], 0.0));
        let v = l.in_view(250.0);
        assert_eq!((ids(&v), v.edge, v.cols[0].left), (vec![0, 2, 3], 100.0, 0.0));
        assert_eq!(v.cols[1].seen, (100.0, 250.0), "under the first column it is not seen");
        // In a view too narrow for it to stay, it scrolls with the others.
        assert_eq!(layout(120.0).in_view(120.0).edge, 0.0);
    }

    #[test]
    fn a_column_in_the_middle_stays_once_it_reaches_the_edge() {
        let l = Layout::new([(100.0, false), (80.0, true), (200.0, false), (200.0, false)], 300.0);
        let v = l.in_view(50.0);
        assert_eq!((ids(&v), v.edge), (vec![0, 1, 2], 0.0));
        let v = l.in_view(280.0);
        assert_eq!((ids(&v), v.edge), (vec![1, 2, 3], 80.0));
        assert_eq!(v.cols[1].seen, (80.0, 100.0));
        assert_eq!(l.offset_for(0, 280.0), 0.0);
    }

    #[test]
    fn a_column_is_brought_whole_into_view() {
        let l = layout(300.0);
        assert_eq!(l.offset_for(1, 0.0), 0.0);
        assert_eq!(l.offset_for(3, 0.0), 250.0);
        assert_eq!(l.offset_for(1, 250.0), 0.0, "beside the column that stays, not under it");
        assert_eq!(l.offset_for(0, 250.0), 250.0, "it is in view already");
    }

    #[test]
    fn a_dragged_column_lands_on_the_nearer_side_and_never_before_one_that_stays_first() {
        let l = layout(600.0);
        assert_eq!(l.landing(120.0, 0.0, 1), (1, 100.0));
        assert_eq!(l.landing(250.0, 0.0, 1), (2, 300.0));
        assert_eq!(l.landing(590.0, 0.0, 1), (4, 550.0));
        assert_eq!(l.landing(-5.0, 0.0, 1), (1, 100.0));
    }
}
