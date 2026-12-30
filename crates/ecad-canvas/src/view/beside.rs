//! What follows the pointer, and where each part of it goes: the typing box (`value_boxes`) stands above the pointer, and
//! what the tool says of a click there, the snap and the tracking path stand under it, one below another.
//!
//! # Semantics
//! - No part lies over another or over the pointer, at the edges of the drawing area either: what does not fit above goes
//!   below, and the other way round, and what is too wide to the right moves left.
//! - They are painted over the panels, which can cover the edges of the drawing area.

use egui::{Pos2, Rect, Vec2, pos2, vec2};

use super::theme::{self, Colours};

/// How far right of the pointer they start, how far above it the typing box ends, how far under it the notes start, and what
/// is left between two of them.
const RIGHT: f32 = 18.0;
const ABOVE: f32 = 14.0;
const UNDER: f32 = 18.0;
const GAP: f32 = 3.0;
/// Between a note's words and its edge.
const PAD: Vec2 = vec2(5.0, 3.0);

/// A line of words under the pointer.
pub(super) struct Note {
    pub(super) text: String,
    /// It says why a click there does nothing.
    pub(super) refused: bool,
}

impl Note {
    pub(super) fn new(text: impl Into<String>) -> Self {
        Note { text: text.into(), refused: false }
    }
}

/// The painter of what follows the pointer, over the drawing area `room` and the panels on it.
pub(super) fn painter(ctx: &egui::Context, room: Rect) -> egui::Painter {
    ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("ecad-page-beside-pointer"))).with_clip_rect(room)
}

/// Where a part of size `above` and the ones of sizes `under` go round the pointer `at` in `room`.
fn places(room: Rect, at: Pos2, above: Option<Vec2>, under: &[Vec2]) -> (Option<Rect>, Vec<Rect>) {
    let height = |sizes: &[Vec2]| sizes.iter().map(|s| s.y).sum::<f32>() + GAP * sizes.len().saturating_sub(1) as f32;
    let column = |top: f32, sizes: &[Vec2]| -> Vec<Rect> {
        let mut y = top.min(room.bottom() - height(sizes)).max(room.top());
        let place = |size: &Vec2| {
            let x = (at.x + RIGHT).min(room.right() - size.x).max(room.left());
            let r = Rect::from_min_size(pos2(x, y), *size);
            y = r.bottom() + GAP;
            r
        };
        sizes.iter().map(place).collect()
    };
    let (over, below) = (at.y - ABOVE, at.y + UNDER);
    let fits_over = above.is_none_or(|s| over - s.y >= room.top());
    let fits_below = below + height(under) <= room.bottom();
    if fits_over && fits_below {
        return (above.and_then(|s| column(over - s.y, &[s]).pop()), column(below, under));
    }
    let all: Vec<Vec2> = above.into_iter().chain(under.iter().copied()).collect();
    let mut all = column(if fits_over { over - height(&all) } else { below }, &all);
    let rest = all.split_off(usize::from(above.is_some()));
    (all.pop(), rest)
}

/// Paints the notes under the pointer `at`, and gives back where a part of size `above` goes over it, and where the notes are.
pub(super) fn lay_out(p: &egui::Painter, at: Pos2, above: Option<Vec2>, notes: &[Note]) -> (Option<Rect>, Vec<Rect>) {
    let t = Colours::get();
    let ink = |n: &Note| if n.refused { t.refused } else { t.text };
    let words: Vec<_> = notes.iter().map(|n| p.layout_no_wrap(n.text.clone(), theme::small(), ink(n))).collect();
    let sizes: Vec<Vec2> = words.iter().map(|w| w.size() + 2.0 * PAD).collect();
    let (over, under) = places(p.clip_rect(), at, above, &sizes);
    for ((&r, words), n) in under.iter().zip(words).zip(notes) {
        p.rect_filled(r, 2.0, t.ground);
        p.rect_stroke(r, 2.0, egui::Stroke::new(1.0, t.edge), egui::StrokeKind::Inside);
        p.galley(r.min + PAD, words, ink(n));
    }
    (over, under)
}

/// How far from the pointer a free place for a part is looked for, and in what steps.
const FARTHEST: i32 = 15;
const STEP: f32 = 24.0;

/// Where a part of size `size` lies nearest the pointer `at` in `room` and on none of `taken`; where there is no such place, the
/// one that lies on the fewest of them.
pub(super) fn clear_of(room: Rect, at: Pos2, size: Vec2, taken: &[Rect]) -> Rect {
    let mut around: Vec<(i32, i32)> = (-FARTHEST..=FARTHEST).flat_map(|x| (-FARTHEST..=FARTHEST).map(move |y| (x, y))).collect();
    // Up and to the right first, where the box of any other prompt stands.
    around.sort_by_key(|(x, y)| (x * x + y * y, *y, -*x));
    let first = pos2(at.x + RIGHT, at.y - ABOVE - size.y);
    let place = |(x, y): (i32, i32)| {
        // To the left of the pointer and below it, it ends and starts as far from it as it does above and to the right.
        let left = if x < 0 { at.x - RIGHT - size.x + (x + 1) as f32 * STEP } else { first.x + x as f32 * STEP };
        let top = if y > 0 { at.y + UNDER + (y - 1) as f32 * STEP } else { first.y + y as f32 * STEP };
        Rect::from_min_size(pos2(left, top), size)
    };
    let mut best: Option<(usize, Rect)> = None;
    for r in around.into_iter().map(place).filter(|r| room.contains_rect(*r)) {
        let on = taken.iter().filter(|t| t.intersects(r.expand(GAP))).count();
        if on == 0 {
            return r;
        }
        if best.is_none_or(|(n, _)| on < n) {
            best = Some((on, r));
        }
    }
    best.map_or_else(|| Rect::from_min_size(first, size), |(_, r)| r)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It stays by the pointer where that is free, and goes past what is dragged and its lines where it is not.
    #[test]
    fn a_part_is_put_clear_of_what_is_dragged() {
        let room = Rect::from_min_size(pos2(40.0, 30.0), vec2(1000.0, 700.0));
        let (at, size) = (pos2(500.0, 400.0), vec2(130.0, 26.0));
        let alone = clear_of(room, at, size, &[]);
        assert!(alone.left() > at.x && alone.bottom() < at.y, "{alone:?}");
        let symbol = Rect::from_center_size(at, vec2(80.0, 90.0));
        let line = Rect::from_min_max(pos2(560.0, 30.0), pos2(560.0, 730.0));
        let placed = clear_of(room, at, size, &[symbol, line]);
        assert!(room.contains_rect(placed) && !placed.intersects(symbol) && !placed.intersects(line), "{placed:?}");
        assert!(placed.distance_to_pos(at) < 200.0, "{placed:?} is still by the pointer");
        assert!(room.contains_rect(clear_of(room, at, size, &[room])), "with no free place it is still seen");
    }

    /// Everywhere in the drawing area, its corners too, no part lies over another, over the pointer or out of the area.
    #[test]
    fn nothing_beside_the_pointer_lies_over_anything_else() {
        let room = Rect::from_min_size(pos2(40.0, 30.0), vec2(1000.0, 700.0));
        let (asked, under) = (vec2(380.0, 26.0), [vec2(120.0, 18.0), vec2(300.0, 18.0), vec2(80.0, 18.0)]);
        for x in [0.0, 1.0, 20.0, 500.0, 700.0, 980.0, 999.0, 1000.0] {
            for y in [0.0, 1.0, 20.0, 41.0, 350.0, 600.0, 640.0, 690.0, 700.0] {
                let at = room.min + vec2(x, y);
                for (above, n) in [(Some(asked), 3), (Some(asked), 1), (Some(asked), 0), (None, 2)] {
                    let (over, rest) = places(room, at, above, &under[..n]);
                    assert_eq!((over.is_some(), rest.len()), (above.is_some(), n));
                    let all: Vec<Rect> = over.into_iter().chain(rest).collect();
                    for (i, r) in all.iter().enumerate() {
                        assert!(room.contains_rect(*r), "{at:?}: {r:?} is out of the area");
                        assert!(!r.expand(8.0).contains(at), "{at:?}: {r:?} covers the pointer");
                        assert!(all.iter().skip(i + 1).all(|o| !o.intersects(*r)), "{at:?}: {all:?}");
                    }
                }
            }
        }
    }
}
