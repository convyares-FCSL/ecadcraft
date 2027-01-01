//! The marks of the levels of a multi-level terminal block on a page, while their labels, which name them, are hidden.

use std::collections::BTreeSet;

use ecad_model::{Document, Primitive, Pt, RepresentationId};

use crate::terminal_strips::terminal_blocks::of_starter;

/// The first index of a level's tick parts among its symbol's derived parts (clear of its reference parts).
pub const TICK_INDEX: u32 = 1 << 20;

/// The level marks on `page`: for each symbol of one level of a terminal block whose level label is not shown (its
/// symbol is not in `labelled`), the PE level's earth mark beside its circle, or another level of a multi-level
/// block's n strokes above it, turned and mirrored with the symbol. A shown label names the level, so a labelled
/// level has none, nor any one-level terminal: a PE terminal's mark is part of its symbol. An earth mark a jumper bar would run through is lower, where the
/// hidden label would be.
pub fn level_ticks(doc: &Document, page: ecad_model::PageId, labelled: &BTreeSet<RepresentationId>) -> Vec<crate::references::devices::table::Part> {
    use crate::references::devices::table::{Part, Shape};
    let mut out = Vec::new();
    let mut bars: Option<Vec<(Pt, Pt)>> = None;
    for (rid, r) in doc.representations_on(page) {
        if labelled.contains(&rid) || r.form != ecad_model::Form::Symbol {
            continue;
        }
        let Some((t, Some(n))) = crate::devices::tags::rep_starter(doc, r).and_then(|s| of_starter(s.key)) else { continue };
        let Some((_, pl)) = crate::devices::tags::rep_definition(doc, r) else { continue };
        if !t.multi() {
            continue;
        }
        let marks = if t.pe_level == Some(n) {
            let bars = bars.get_or_insert_with(|| {
                crate::terminal_strips::jumper_bars::parts_on_page(doc, page).into_iter().filter(|p| p.dot.is_none()).map(|p| (p.a, p.b)).collect()
            });
            // A bar runs along the row or down it, so on the mark's middle when it is on the mark.
            let (from, to) = (pl.apply(p(2.5, 0.0)), pl.apply(p(3.9, 0.0)));
            let within = |a: f64, b: f64, lo: f64, hi: f64| lo.min(hi) - 1e-6 <= a.max(b) && a.min(b) <= lo.max(hi) + 1e-6;
            let met = bars.iter().any(|(a, b)| within(a.x, b.x, from.x, to.x) && within(a.y, b.y, from.y, to.y));
            pe_mark(if met { -2.0 } else { 0.0 })
        } else {
            ticks(n)
        };
        for (i, g) in marks.into_iter().enumerate() {
            let Primitive::Line { a, b } = g else { continue };
            let (a, b) = (pl.apply(a), pl.apply(b));
            if a.is_finite() && b.is_finite() {
                let index = TICK_INDEX + u32::try_from(i).unwrap_or(0);
                out.push(Part { rep: rid, index, shape: Shape::Line(a, b), aci: None, row: None, bar: false, place: false });
            }
        }
    }
    out
}

fn p(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}

fn line(a: (f64, f64), b: (f64, f64)) -> Primitive {
    Primitive::Line { a: p(a.0, a.1), b: p(b.0, b.1) }
}

/// The earth mark beside a circle at height `y`: on a whole terminal's PE deck, and on a PE level only while its label
/// is hidden ([`level_ticks`]).
fn pe_mark(y: f64) -> Vec<Primitive> {
    vec![line((2.5, y - 1.2), (2.5, y + 1.2)), line((3.2, y - 0.8), (3.2, y + 0.8)), line((3.9, y - 0.4), (3.9, y + 0.4))]
}

/// The level tick of level `n`: n short strokes 0.8 mm long above the circle, 0.6 mm apart. Not part of the symbol: a
/// level shows them only while its label, which names the level, is hidden ([`level_ticks`]).
fn ticks(n: u32) -> Vec<Primitive> {
    let n = n.min(9);
    let w = 0.6 * f64::from(n.saturating_sub(1));
    (0..n)
        .map(|i| {
            let x = -w / 2.0 + 0.6 * f64::from(i);
            line((x, 1.9), (x, 2.7))
        })
        .collect()
}
