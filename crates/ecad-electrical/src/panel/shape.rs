//! The shape of a device ([`DeviceShape`]): what its front covers, how deep each part of it is, and how it is typed.
//!
//! # Semantics
//! - Everything is in millimetres from the bottom-left corner of the front, before the device is turned. A device with no size has no shape.
//! - A stepped device is as wide as its size all over: its nose, in the middle of its height, is as deep as the size, and what is above and
//!   below it as deep as the shoulder. A round one is a circle as wide as the size. A custom one is its blocks, cut to the size where that
//!   became smaller than they are.
//! - Where blocks lie over each other the deepest is what is seen and what counts; while the depth of one is blank, the later is seen.
//! - A depth that is blank is not known, and then nothing is judged by the steps: [`boxes`] is the one box the size gives.
//!
//! This module excludes where a device stands ([`crate::panel::geometry`]) and what is drawn with which line (the engine's `panel::draw`).

use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{DeviceSize, FacePt, Size2};
use ecad_model::{DeviceEdge, DeviceShape, ShapeBlock};

use crate::panel::geometry::Rect;
use crate::panel::part_view::PartView;

/// A part of a device: what it covers of the front, and its depth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    pub area: Rect,
    /// `None` for a blank.
    pub depth: Option<f64>,
}

/// The parts of a device of `size` and `shape`, later ones over earlier ones.
pub fn steps(size: &DeviceSize, shape: Option<&DeviceShape>) -> Vec<Step> {
    let (w, h, depth) = (size.width.0, size.height.0, size.depth.map(|d| d.0));
    let whole = Step { area: Rect { x0: 0.0, y0: 0.0, x1: w, y1: h }, depth };
    let within = |d: Option<Mm>| d.map(|d| depth.map_or(d.0, |most| d.0.min(most)));
    match shape {
        None => vec![whole],
        Some(DeviceShape::Round) => vec![Step { area: Rect::centred(FacePt::new(w / 2.0, h / 2.0), Size2::new(w, w)), depth }],
        Some(DeviceShape::Stepped { nose, shoulder }) => match nose.filter(|n| n.0 < h) {
            Some(nose) => {
                let area = Rect { y0: (h - nose.0) / 2.0, y1: (h + nose.0) / 2.0, ..whole.area };
                vec![Step { depth: within(*shoulder), ..whole }, Step { area, depth }]
            }
            // With no nose to stand out nothing is a step.
            None => vec![whole],
        },
        Some(DeviceShape::Custom { blocks }) => {
            let cut = |b: &ShapeBlock| {
                let (x, y) = (b.at.x.0, b.at.y.0);
                let area = Rect { x0: x.max(0.0), y0: y.max(0.0), x1: (x + b.size.width.0).min(w), y1: (y + b.size.height.0).min(h) };
                (area.x1 > area.x0 && area.y1 > area.y0).then(|| Step { area, depth: within(b.depth) })
            };
            let steps: Vec<Step> = blocks.iter().filter_map(cut).collect();
            if steps.is_empty() { vec![whole] } else { steps }
        }
    }
}

/// The boxes a device of `size` and `shape` is judged by: its [`steps`], or the one its size gives while the depth of one is blank.
pub fn boxes(size: &DeviceSize, shape: Option<&DeviceShape>) -> Vec<Step> {
    let steps = steps(size, shape);
    if steps.iter().all(|s| s.depth.is_some()) { steps } else { self::steps(size, None) }
}

/// How far inwards from `edge` of its size the outline of a device is, `along` that edge from its left or its top; 0 where it has nothing.
pub fn inset(size: &DeviceSize, shape: Option<&DeviceShape>, edge: DeviceEdge, along: f64) -> f64 {
    let (w, h) = (size.width.0, size.height.0);
    let level = matches!(edge, DeviceEdge::Top | DeviceEdge::Bottom);
    if let Some(DeviceShape::Round) = shape {
        let off = along - if level { w / 2.0 } else { h / 2.0 };
        let reach = (w * w / 4.0 - off * off).max(0.0).sqrt();
        return if level { h / 2.0 - reach } else { w / 2.0 - reach };
    }
    let from = |r: &Rect| match edge {
        DeviceEdge::Top => h - r.y1,
        DeviceEdge::Bottom => r.y0,
        DeviceEdge::Left => r.x0,
        DeviceEdge::Right => w - r.x1,
    };
    let there = |r: &Rect| if level { r.x0 <= along && along <= r.x1 } else { r.y0 <= h - along && h - along <= r.y1 };
    steps(size, shape).iter().map(|s| s.area).filter(there).map(|r| from(&r)).min_by(f64::total_cmp).unwrap_or(0.0)
}

/// Areas laid over each other, cut into cells at all their edges.
struct Cells {
    xs: Vec<f64>,
    ys: Vec<f64>,
    /// For each cell, row after row from the bottom, the place of the area seen there.
    seen: Vec<Option<usize>>,
}

impl Cells {
    /// Of `areas`, `over(a, b)` when `a` hides `b`.
    fn of(areas: &[Rect], over: impl Fn(usize, usize) -> bool) -> Cells {
        let sorted = |mut v: Vec<f64>| {
            v.sort_by(f64::total_cmp);
            v.dedup();
            v
        };
        let xs = sorted(areas.iter().flat_map(|r| [r.x0, r.x1]).collect());
        let ys = sorted(areas.iter().flat_map(|r| [r.y0, r.y1]).collect());
        let mut seen = Vec::new();
        for (y0, y1) in ys.iter().zip(ys.iter().skip(1)) {
            for (x0, x1) in xs.iter().zip(xs.iter().skip(1)) {
                let there = areas.iter().enumerate().filter(|(_, r)| r.x0 <= *x0 && r.x1 >= *x1 && r.y0 <= *y0 && r.y1 >= *y1);
                seen.push(there.map(|(n, _)| n).reduce(|a, b| if over(b, a) { b } else { a }));
            }
        }
        Cells { xs, ys, seen }
    }

    /// What is seen in column `x` of row `y`; none outside.
    fn at(&self, x: isize, y: isize) -> Option<usize> {
        let wide = self.xs.len().checked_sub(1)?;
        let (x, y) = (usize::try_from(x).ok().filter(|x| *x < wide)?, usize::try_from(y).ok()?);
        *self.seen.get(y * wide + x)?
    }

    /// Every side between two cells, or a cell and the outside: its ends, with the first cell on its left and the second on its right.
    fn sides(&self) -> impl Iterator<Item = ((Corner, Corner), Option<usize>, Option<usize>)> {
        let (wide, high) = (self.xs.len() as isize, self.ys.len() as isize);
        let upright = (0..wide).flat_map(move |x| (0..high - 1).map(move |y| (((x, y), (x, y + 1)), self.at(x - 1, y), self.at(x, y))));
        let level = (0..high).flat_map(move |y| (0..wide - 1).map(move |x| (((x, y), (x + 1, y)), self.at(x, y), self.at(x, y - 1))));
        upright.chain(level)
    }

    fn point(&self, (x, y): Corner) -> (f64, f64) {
        let get = |v: &[f64], n: isize| usize::try_from(n).ok().and_then(|n| v.get(n)).copied().unwrap_or_default();
        (get(&self.xs, x), get(&self.ys, y))
    }

    /// The boundaries of all that is covered, each closed with its corners only: anticlockwise round a piece, clockwise round a hole.
    fn loops(&self) -> Vec<Vec<(f64, f64)>> {
        let mut ways: std::collections::BTreeMap<Corner, Vec<Corner>> = std::collections::BTreeMap::new();
        for ((a, b), left, right) in self.sides() {
            match (left, right) {
                (Some(_), None) => ways.entry(a).or_default().push(b),
                (None, Some(_)) => ways.entry(b).or_default().push(a),
                _ => {}
            }
        }
        let mut out = Vec::new();
        while let Some(start) = ways.first_key_value().map(|(c, _)| *c) {
            let (mut path, mut at, mut came) = (Vec::new(), start, (0, 0));
            while let Some(on) = ways.get_mut(&at) {
                let way = |b: &Corner| (b.0 - at.0, b.1 - at.1);
                // Where two pieces touch at a corner, the way to the left stays with its own.
                let next = on.iter().position(|b| came.0 * way(b).1 - came.1 * way(b).0 > 0).unwrap_or(0);
                let b = on.swap_remove(next);
                if on.is_empty() {
                    ways.remove(&at);
                }
                let now = (b.0 - at.0, b.1 - at.1);
                if now != came {
                    path.push(at);
                }
                (came, at) = (now, b);
                if at == start {
                    break;
                }
            }
            out.push(path.into_iter().map(|c| self.point(c)).collect());
        }
        out
    }
}

/// A corner of the cells, by its column and its row.
type Corner = (isize, isize);

/// The boundaries of what `areas` cover together, each closed with its corners only: anticlockwise round a piece, clockwise round a hole.
pub fn outline(areas: &[Rect]) -> Vec<Vec<(f64, f64)>> {
    Cells::of(areas, |_, _| false).loops()
}

/// Twice the area in `path`: more than 0 when it runs anticlockwise.
fn turn(path: &[(f64, f64)]) -> f64 {
    let next = path.iter().cycle().skip(1);
    path.iter().zip(next).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum()
}

/// Whether `p` is inside `path`.
fn holds(path: &[(f64, f64)], p: (f64, f64)) -> bool {
    let next = path.iter().cycle().skip(1);
    let crossed = |(a, b): &(&(f64, f64), &(f64, f64))| (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0);
    path.iter().zip(next).filter(crossed).count() % 2 == 1
}

/// The front of a device of `size` and `shape` as a picture: its outline, and a line at each step in depth. `None` for a plain box.
pub fn view(size: &DeviceSize, shape: Option<&DeviceShape>) -> Option<PartView> {
    let whole = |v: f64| (v * 100.0).round() as i64;
    let (w, h) = (whole(size.width.0), whole(size.height.0));
    let text = match shape? {
        DeviceShape::Round => {
            let r = whole(size.width.0 / 2.0);
            serde_json::json!({"size": [w, w], "lines": [], "outline": [{"outer": {"circle": [r, r, r]}, "holes": []}]})
        }
        shape => {
            let steps = steps(size, Some(shape));
            if steps.len() == 1 && steps == self::steps(size, None) {
                return None;
            }
            let depth = |n: usize| steps.get(n).and_then(|s| s.depth);
            let areas: Vec<Rect> = steps.iter().map(|s| s.area).collect();
            let cells = Cells::of(&areas, |a, b| depth(a).zip(depth(b)).map_or(a > b, |(a, b)| a > b));
            let path = |p: &[(f64, f64)]| p.iter().map(|(x, y)| [whole(*x), whole(*y)]).collect::<Vec<_>>();
            let (outer, holes): (Vec<_>, Vec<_>) = cells.loops().into_iter().partition(|p| turn(p) > 0.0);
            // A hole is in the smallest piece round it.
            let owner = |hole: &[(f64, f64)]| {
                let (a, b) = (hole.first()?, hole.get(1)?);
                let on = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                let round = outer.iter().enumerate().filter(|(_, p)| holds(p, on));
                round.min_by(|a, b| turn(a.1).total_cmp(&turn(b.1))).map(|(n, _)| n)
            };
            let pieces: Vec<_> = outer
                .iter()
                .enumerate()
                .map(|(n, p)| {
                    let own = holes.iter().filter(|h| owner(h) == Some(n)).map(|h| serde_json::json!({"path": path(h)}));
                    serde_json::json!({"outer": {"path": path(p)}, "holes": own.collect::<Vec<_>>()})
                })
                .collect();
            let stepped = cells.sides().filter(|(_, a, b)| a.zip(*b).is_some_and(|(a, b)| depth(a) != depth(b)));
            let lines = joined(stepped.map(|(side, ..)| side)).into_iter().map(|(a, b)| {
                let ((x0, y0), (x1, y1)) = (cells.point(a), cells.point(b));
                serde_json::json!({"line": [whole(x0), whole(y0), whole(x1), whole(y1)]})
            });
            serde_json::json!({"size": [w, h], "lines": lines.collect::<Vec<_>>(), "outline": pieces})
        }
    };
    PartView::read(&text.to_string()).ok()
}

/// `sides` with those that run on in one line made one.
fn joined(sides: impl Iterator<Item = (Corner, Corner)>) -> Vec<(Corner, Corner)> {
    let mut out: Vec<(Corner, Corner)> = Vec::new();
    for (a, b) in sides {
        match out.last_mut() {
            Some((from, to)) if *to == a && (from.0 == b.0 || from.1 == b.1) => *to = b,
            _ => out.push((a, b)),
        }
    }
    out
}

/// `blocks` as they are typed: `45x45 at 0,22.5 depth 68; 45x90 at 0,0 depth 44`.
pub fn blocks_typed(blocks: &[ShapeBlock]) -> String {
    blocks.iter().map(ShapeBlock::typed).collect::<Vec<_>>().join("; ")
}

/// The blocks `text` gives, with a `;` or a new line between two. `None` when one does not read.
pub fn read_blocks(text: &str) -> Option<Vec<ShapeBlock>> {
    text.split([';', '\n']).filter(|t| !t.trim().is_empty()).map(ShapeBlock::read).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Rect {
        Rect { x0, y0, x1, y1 }
    }

    fn block(text: &str) -> DeviceShape {
        DeviceShape::Custom { blocks: read_blocks(text).unwrap() }
    }

    fn covered(loops: &[Vec<(f64, f64)>]) -> f64 {
        loops.iter().map(|p| turn(p) / 2.0).sum()
    }

    #[test]
    fn an_outline_is_what_the_areas_cover_together() {
        let one = outline(&[rect(0.0, 0.0, 10.0, 20.0), rect(0.0, 5.0, 10.0, 15.0)]);
        assert_eq!((one.len(), one[0].len(), covered(&one)), (1, 4, 200.0), "one inside the other");
        let cross = outline(&[rect(0.0, 10.0, 30.0, 20.0), rect(10.0, 0.0, 20.0, 30.0)]);
        assert_eq!((cross.len(), cross[0].len(), covered(&cross)), (1, 12, 500.0));
        let ring = outline(&[rect(0.0, 0.0, 30.0, 10.0), rect(0.0, 20.0, 30.0, 30.0), rect(0.0, 0.0, 10.0, 30.0), rect(20.0, 0.0, 30.0, 30.0)]);
        assert_eq!((ring.len(), covered(&ring)), (2, 800.0), "with a hole");
        let corners = outline(&[rect(0.0, 0.0, 10.0, 10.0), rect(10.0, 10.0, 20.0, 20.0)]);
        assert_eq!((corners.len(), covered(&corners)), (2, 200.0), "two that touch at a corner are two pieces");
        let apart = outline(&[rect(0.0, 0.0, 10.0, 10.0), rect(20.0, 0.0, 30.0, 10.0)]);
        assert_eq!(apart.len(), 2);
    }

    #[test]
    fn a_shape_is_drawn_with_a_line_at_each_step() {
        let size = DeviceSize::new(54.0, 90.0, Some(70.0));
        let lines = |shape: &DeviceShape| view(&size, Some(shape)).map(|v| (v.outline().count(), v.lines().count()));
        let stepped = |nose: Option<f64>, shoulder: Option<f64>| DeviceShape::Stepped { nose: nose.map(Mm), shoulder: shoulder.map(Mm) };
        assert_eq!(lines(&stepped(Some(45.0), Some(44.0))), Some((1, 2)));
        assert_eq!(lines(&stepped(Some(45.0), None)), Some((1, 2)), "the nose is known");
        assert_eq!(lines(&stepped(None, Some(44.0))), None, "a plain box");
        assert_eq!(lines(&DeviceShape::Round), Some((1, 0)));
        assert_eq!(lines(&block("54x90 depth 40; 20x20 at 10,10 depth 70")), Some((1, 4)));
        assert_eq!(lines(&block("54x90 depth 40; 20x20 at 10,10 depth 30")), Some((1, 0)), "one behind another is not seen");
        assert_eq!(lines(&block("20x90 depth 40; 20x90 at 20,0 depth 40")), Some((1, 0)), "level with each other");
        assert_eq!(lines(&block("10x90; 10x90 at 40,0")), Some((2, 0)));
        assert!(view(&size, None).is_none());
    }

    #[test]
    fn a_blank_depth_is_judged_as_the_box_of_the_size() {
        let size = DeviceSize::new(54.0, 90.0, Some(70.0));
        let depths = |shape: &DeviceShape| boxes(&size, Some(shape)).iter().map(|s| s.depth).collect::<Vec<_>>();
        let half = DeviceShape::Stepped { nose: Some(Mm(45.0)), shoulder: None };
        assert_eq!((steps(&size, Some(&half)).len(), depths(&half)), (2, vec![Some(70.0)]));
        assert_eq!(depths(&block("54x40 depth 30; 54x50 at 0,40")), [Some(70.0)]);
        assert_eq!(depths(&block("54x40 depth 30; 54x50 at 0,40 depth 90")), [Some(30.0), Some(70.0)], "never deeper than the size");
        let flat = DeviceSize::new(54.0, 90.0, None);
        assert_eq!(boxes(&flat, Some(&block("54x40 depth 30")))[0].depth, Some(30.0));
        assert_eq!(boxes(&flat, Some(&half))[0].depth, None);
    }

    #[test]
    fn the_outline_is_followed_along_an_edge() {
        let size = DeviceSize::new(40.0, 40.0, None);
        let round = |edge, along| inset(&size, Some(&DeviceShape::Round), edge, along);
        assert!(round(DeviceEdge::Top, 20.0).abs() < 1e-9 && round(DeviceEdge::Top, 4.0) > 5.0);
        assert!((round(DeviceEdge::Left, 4.0) - round(DeviceEdge::Bottom, 36.0)).abs() < 1e-9);
        let low = block("20x40; 20x30 at 20,0");
        assert_eq!((inset(&size, Some(&low), DeviceEdge::Top, 5.0), inset(&size, Some(&low), DeviceEdge::Top, 35.0)), (0.0, 10.0));
        assert_eq!((inset(&size, Some(&low), DeviceEdge::Right, 5.0), inset(&size, Some(&low), DeviceEdge::Right, 35.0)), (20.0, 0.0));
    }

    #[test]
    fn blocks_read_back_as_they_were_typed() {
        let text = "45x45 at 0,22.5 depth 68; 45x90 at 0,0 depth 44; 10x10 at 5,5";
        assert_eq!(blocks_typed(&read_blocks(text).unwrap()), text);
        assert_eq!(blocks_typed(&read_blocks("45 X 45mm\n10x10 AT 5 , 5 Depth 3 mm").unwrap()), "45x45 at 0,0; 10x10 at 5,5 depth 3");
        for bad in ["45", "45x45 at 3", "45x45 depth", "45x45 at a,b", "x"] {
            assert_eq!(read_blocks(bad), None, "{bad}");
        }
    }
}
