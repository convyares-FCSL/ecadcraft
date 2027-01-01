//! Where a tag stands on its device: a blank patch wide enough for it, the one nearest the device's middle.
//!
//! # Semantics
//! - A patch lies wholly on the device: inside its outline, and not over a hole, through which one sees what is behind.
//! - The text stands clear of every line, text and other device drawn there by the first room its [`Block`] asks for, on the
//!   whole device, before the next is tried: a wide blank area a little off the middle reads better than a slot in it.
//! - Level places are looked for a quarter of a text height apart up and down, and exactly from side to side; the
//!   middle comes first, then the nearest, the lower of two as near.
//!
//! This module excludes what is drawn on a device and what a tag with no patch does ([`super::labels`]).

use ecad_model::Pt;

use crate::panel::labels::{Box2, around};

/// A text, or two over each other, about the point it is placed by, page units.
#[derive(Debug, Clone, Copy)]
pub struct Block {
    /// Half its width.
    pub half: f64,
    pub up: f64,
    pub down: f64,
    /// The room it keeps to what is round it, the most wanted first.
    pub rooms: [f64; 2],
    /// How far apart the places up and down are.
    pub step: f64,
}

impl Block {
    /// Whether it, with `room` round it, is no larger than `wide` × `high`.
    fn fits(&self, room: f64, wide: f64, high: f64) -> bool {
        wide >= 2.0 * (self.half + room) - ROUNDING && high >= self.up + self.down + 2.0 * room - ROUNDING
    }
}

/// How much a sum of page units may be off by rounding.
const ROUNDING: f64 = 1e-6;

/// What is seen of a device, page units.
#[derive(Debug, Clone, Default)]
pub struct Front {
    /// Its outline and its holes: inside is where one crosses them an odd number of times.
    pub outline: Vec<(Pt, Pt)>,
    /// The lines on it.
    pub lines: Vec<(Pt, Pt)>,
    /// What hides it or is written on it.
    pub taken: Vec<Box2>,
}

impl Front {
    /// It turned a quarter clockwise about the page's corner, so that a text reading upwards on it reads level.
    pub fn turned(&self) -> Front {
        let turn = |v: &[(Pt, Pt)]| v.iter().map(|(a, b)| (clockwise(*a), clockwise(*b))).collect();
        Front {
            outline: turn(&self.outline),
            lines: turn(&self.lines),
            taken: self.taken.iter().map(|(a, b)| around(&[clockwise(*a), clockwise(*b)])).collect(),
        }
    }

    /// Whether its outline is large enough for `block`, read level or, when `turned`, upwards.
    pub fn large_enough(&self, block: &Block, turned: bool) -> bool {
        let ends: Vec<Pt> = self.outline.iter().flat_map(|(a, b)| [*a, *b]).collect();
        let (lo, hi) = around(&ends);
        let (wide, high) = (hi.x - lo.x, hi.y - lo.y);
        block.rooms.iter().any(|room| block.fits(*room, wide, high) || (turned && block.fits(*room, high, wide)))
    }

    /// Where the upright line through `x` meets the outline nearest to `y`.
    pub fn edge_at(&self, x: f64, y: f64) -> Option<Pt> {
        self.crossings(x).min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs())).map(|y| Pt::new(x, y))
    }

    /// The heights at which the upright line through `x` crosses the outline.
    fn crossings(&self, x: f64) -> impl Iterator<Item = f64> {
        self.outline.iter().filter(move |(a, b)| (a.x > x) != (b.x > x)).map(move |(a, b)| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x))
    }

    fn holds(&self, p: Pt) -> bool {
        self.crossings(p.x).filter(|y| *y > p.y).count() % 2 == 1
    }

    /// Where `block` stands on it, nearest to `middle`; `None` with no patch for it.
    pub fn patch(&self, block: &Block, middle: Pt) -> Option<Pt> {
        block.rooms.iter().find_map(|room| self.patch_with(block, *room, middle))
    }

    fn patch_with(&self, block: &Block, room: f64, middle: Pt) -> Option<Pt> {
        let ends: Vec<Pt> = self.outline.iter().flat_map(|(a, b)| [*a, *b]).collect();
        let (lo, hi) = around(&ends);
        let reach = (hi.y - middle.y).max(middle.y - lo.y);
        if !reach.is_finite() || block.step <= 0.0 {
            return None;
        }
        // The block and its room lie inside the outline: it stands no nearer to the upper and lower end.
        if !block.fits(room, hi.x - lo.x, hi.y - lo.y) {
            return None;
        }
        let heights = lo.y + block.down + room - ROUNDING..=hi.y - block.up - room + ROUNDING;
        let mut best: Option<(f64, Pt)> = None;
        let mut off = 0.0;
        while off <= reach && best.is_none_or(|(far, _)| off < far) {
            for y in [middle.y - off, middle.y + off].into_iter().filter(|y| heights.contains(y)) {
                if let Some(x) = self.along(block, room, Pt::new(middle.x, y), (lo.x, hi.x)) {
                    let p = Pt::new(x, y);
                    let far = p.dist(middle);
                    if best.is_none_or(|(b, _)| far < b) {
                        best = Some((far, p));
                    }
                }
            }
            off += block.step;
        }
        best.map(|b| b.1)
    }

    /// The nearest to `at` from side to side that `block` stands clear at that height; `ends`, the left and right end of the outline.
    fn along(&self, block: &Block, room: f64, at: Pt, ends: (f64, f64)) -> Option<f64> {
        let (lo, hi) = (at.y - block.down - room, at.y + block.up + room);
        let side = block.half + room;
        // Where its middle may not be.
        let lines = self.outline.iter().chain(&self.lines).filter_map(|(a, b)| level_span(*a, *b, lo, hi));
        let taken = self.taken.iter().filter(|(a, b)| a.y < hi && b.y > lo).map(|(a, b)| (a.x, b.x));
        let mut shut: Vec<(f64, f64)> = lines.chain(taken).map(|(a, b)| (a - side, b + side)).collect();
        let height = at.y + (block.up - block.down) / 2.0;
        // The first place out from the middle to either side that nothing shuts: with the nearer one on the device, that is it, and
        // with neither inside its box there is none.
        let (left, right) = (out_of(&shut, at.x, false), out_of(&shut, at.x, true));
        if left < ends.0 + side - ROUNDING && right > ends.1 - side + ROUNDING {
            return None;
        }
        let near = if at.x - left <= right - at.x { left } else { right };
        if self.holds(Pt::new(near, height)) {
            return Some(near);
        }
        shut.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut from = f64::NEG_INFINITY;
        let mut best: Option<f64> = None;
        for (a, b) in shut.into_iter().chain([(f64::INFINITY, f64::INFINITY)]) {
            if a >= from {
                let x = at.x.clamp(from, a);
                if best.is_none_or(|b| (x - at.x).abs() < (b - at.x).abs()) && self.holds(Pt::new(x, height)) {
                    best = Some(x);
                }
            }
            from = from.max(b);
        }
        best
    }
}

/// The first number from `x` on, upwards or downwards, that is inside none of the ranges `shut`.
fn out_of(shut: &[(f64, f64)], mut x: f64, up: bool) -> f64 {
    loop {
        let next = shut.iter().fold(x, |x, (a, b)| if *a < x && x < *b { if up { *b } else { *a } } else { x });
        if next == x {
            return x;
        }
        x = next;
    }
}

fn clockwise(p: Pt) -> Pt {
    Pt::new(p.y, -p.x)
}

/// `p` of a front that was [`Front::turned`], where it was before.
pub fn turned_back(p: Pt) -> Pt {
    Pt::new(-p.y, p.x)
}

/// Where `text` is written on `front`, nearest to its `middle`, and whether upwards: level, unless only upwards has room and it `turns`.
pub fn tag_place(front: &Front, text: &Block, middle: Pt, turns: bool) -> Option<(Pt, bool)> {
    let level = front.patch(text, middle).map(|p| (p, false));
    let upwards = || front.turned().patch(text, clockwise(middle)).map(|p| (turned_back(p), true));
    level.or_else(|| if turns { upwards() } else { None })
}

/// From where to where the line `a`–`b` runs between the heights `lo` and `hi`; `None` when it does not come between them.
fn level_span(a: Pt, b: Pt, lo: f64, hi: f64) -> Option<(f64, f64)> {
    if a.y.max(b.y) <= lo || a.y.min(b.y) >= hi {
        return None;
    }
    let at = |y: f64| if a.y == b.y { a.x } else { a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y)).clamp(0.0, 1.0) };
    let (p, q) = if a.y == b.y { (a.x, b.x) } else { (at(lo), at(hi)) };
    Some((p.min(q), p.max(q)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(lo: (f64, f64), hi: (f64, f64)) -> Vec<(Pt, Pt)> {
        let c = [(lo.0, lo.1), (hi.0, lo.1), (hi.0, hi.1), (lo.0, hi.1)].map(|(x, y)| Pt::new(x, y));
        (0..4).map(|i| (c[i], c[(i + 1) % 4])).collect()
    }

    const TAG: Block = Block { half: 2.0, up: 1.0, down: 1.0, rooms: [0.5, 0.25], step: 0.5 };
    const MIDDLE: Pt = Pt { x: 5.0, y: 10.0 };

    #[test]
    fn an_empty_front_has_its_tag_in_the_middle() {
        let front = Front { outline: frame((0.0, 0.0), (10.0, 20.0)), ..Front::default() };
        assert_eq!(front.patch(&TAG, MIDDLE), Some(MIDDLE));
    }

    #[test]
    fn a_tag_moves_to_the_nearest_blank_patch() {
        // A line across the middle, and a dial above it.
        let lines = vec![(Pt::new(0.0, 10.0), Pt::new(10.0, 10.0))];
        let front = Front { outline: frame((0.0, 0.0), (10.0, 20.0)), lines, taken: vec![(Pt::new(3.0, 11.0), Pt::new(7.0, 14.0))] };
        let p = front.patch(&TAG, MIDDLE).unwrap();
        assert_eq!((p.x, p.y), (5.0, 8.5), "below the line, its room clear of it");
        // An upright line beside it moves it sideways, no further than it must.
        let front = Front { outline: frame((0.0, 0.0), (20.0, 20.0)), lines: vec![(Pt::new(6.0, 0.0), Pt::new(6.0, 20.0))], ..Front::default() };
        assert_eq!(front.patch(&TAG, MIDDLE), Some(Pt::new(3.5, 10.0)));
    }

    #[test]
    fn a_roomy_patch_comes_before_a_slot_nearer_the_middle() {
        // A slot 2.6 high across the middle; above it the front is blank.
        let lines = [8.7, 11.3].map(|y| (Pt::new(0.0, y), Pt::new(10.0, y))).to_vec();
        let front = Front { outline: frame((0.0, 8.0), (10.0, 20.0)), lines: lines.clone(), ..Front::default() };
        assert!(front.patch(&TAG, MIDDLE).unwrap().y > 12.0);
        let low = Front { outline: frame((0.0, 8.0), (10.0, 12.0)), lines, ..Front::default() };
        assert_eq!(low.patch(&TAG, MIDDLE), Some(MIDDLE), "with no other");
    }

    #[test]
    fn a_narrow_or_busy_front_and_a_hole_have_no_patch() {
        let narrow = Front { outline: frame((3.0, 0.0), (7.0, 20.0)), ..Front::default() };
        assert_eq!(narrow.patch(&TAG, MIDDLE), None);
        // Upright it has: the text is as long, and the front is high enough.
        let turned = narrow.turned().patch(&TAG, clockwise(MIDDLE)).map(turned_back);
        assert_eq!(turned, Some(MIDDLE));
        let lines = (0..10).map(|i| f64::from(i) * 2.0).map(|y| (Pt::new(0.0, y), Pt::new(10.0, y))).collect();
        let busy = Front { outline: frame((0.0, 0.0), (10.0, 20.0)), lines, ..Front::default() };
        assert_eq!(busy.patch(&TAG, MIDDLE), None);
        let mut ring = frame((0.0, 5.0), (10.0, 15.0));
        ring.extend(frame((1.0, 6.0), (9.0, 14.0)));
        assert_eq!(Front { outline: ring, ..Front::default() }.patch(&TAG, MIDDLE), None, "one sees through the hole");
    }

    #[test]
    fn a_leader_ends_on_the_outline_and_not_on_the_box_round_it() {
        let front = Front {
            outline: vec![(Pt::new(0.0, 0.0), Pt::new(5.0, 10.0)), (Pt::new(5.0, 10.0), Pt::new(10.0, 0.0)), (Pt::new(10.0, 0.0), Pt::new(0.0, 0.0))],
            ..Front::default()
        };
        assert_eq!(front.edge_at(7.5, 10.0), Some(Pt::new(7.5, 5.0)));
        assert_eq!(front.edge_at(7.5, 0.0), Some(Pt::new(7.5, 0.0)));
        assert_eq!(front.edge_at(12.0, 0.0), None);
    }
}
