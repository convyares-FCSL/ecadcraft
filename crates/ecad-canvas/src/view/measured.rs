//! What a measuring tool reads: in words, beside the pointer and wherever the window around the page shows it, and a
//! distance on its own line.

use egui::{Painter, Pos2, Rect, Shape, Vec2 as Way, vec2};

use super::theme::{self, Colours};
use super::xf::Xf;
use super::{CadApp, draw, i18n};
use crate::own::geom::Vec2;
use crate::own::session::Measured;

/// What the running tool measures at the cursor, in the language shown; `None` while nothing is measured.
pub fn words(app: &CadApp) -> Option<String> {
    let (measured, unit) = app.session.measured(app.canvas.cursor.unwrap_or(app.session.cursor))?;
    let n = |v: f64| number(v, unit);
    Some(match measured {
        Measured::Distance { length, horizontal, vertical } => i18n::fill(
            "Distance {length} {unit}, horizontal {horizontal}, vertical {vertical}",
            &[("length", &n(length)), ("unit", unit), ("horizontal", &n(horizontal)), ("vertical", &n(vertical))],
        ),
        Measured::Path { length } => i18n::fill("Total length {length} {unit}", &[("length", &n(length)), ("unit", unit)]),
        Measured::Area { area, perimeter } => {
            i18n::fill("Area {area} {unit}\u{b2}, perimeter {perimeter} {unit}", &[("area", &n(area)), ("unit", unit), ("perimeter", &n(perimeter))])
        }
        Measured::TotalArea { area } => i18n::fill("Total area {area} {unit}\u{b2}", &[("area", &n(area)), ("unit", unit)]),
    })
}

/// To a hundredth of a millimetre or a thousandth of an inch, without the zeros at the end.
fn number(v: f64, unit: &str) -> String {
    let s = if unit == "in" { format!("{v:.3}") } else { format!("{v:.2}") };
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Between two dots of a measured line, and how thick they are.
const DOTS: (f32, f32) = (4.0, 1.1);
/// Between a line and the length on it, and round a length's words.
const GAP: f32 = 4.0;
const PAD: Way = vec2(3.0, 1.0);

/// One of the lines of a distance: its ends, how long it is, and which way from it its length stands.
struct Part {
    ends: [Vec2; 2],
    length: f64,
    side: Way,
}

/// The line from `a` to `b`, then its level and its upright part. The upright one stands at the left end, clear of what
/// follows the pointer on its right. A line that is level or upright itself has no parts.
fn parts(a: Vec2, b: Vec2, shown: impl Fn(f64) -> bool) -> Vec<Part> {
    let (left, right) = if a.x <= b.x { (a, b) } else { (b, a) };
    let (across, up) = (right.x - left.x, right.y - left.y);
    let part = |ends, length, side| Part { ends, length, side };
    let length = a.dist(b);
    if !shown(across) {
        return vec![part([a, b], length, vec2(-1.0, 0.0))];
    }
    if !shown(up.abs()) {
        return vec![part([a, b], length, vec2(0.0, -1.0))];
    }
    let corner = Vec2::new(left.x, right.y);
    // On the screen up is less; the length stands on the side of the line the corner is not on.
    let rising = if up > 0.0 { 1.0 } else { -1.0 };
    let away = vec2(up.abs() as f32, across as f32 * rising).normalized();
    vec![part([a, b], length, away), part([corner, right], across, vec2(0.0, -rising)), part([left, corner], up.abs(), vec2(-1.0, 0.0))]
}

/// A length's words of size `size` beside the middle `at` of its line, on its `side`, and clear of the lengths `placed`.
fn beside(at: Pos2, side: Way, size: Way, placed: &[Rect]) -> Rect {
    let off = side.x.abs() * size.x / 2.0 + side.y.abs() * size.y / 2.0 + GAP;
    let mut r = Rect::from_center_size(at + side * off, size);
    // Two others are the most there are, and past both sizes a step at a time it is clear of them.
    for _ in 0..64 {
        if !placed.iter().any(|o| o.intersects(r)) {
            break;
        }
        r = r.translate(side * GAP);
    }
    r
}

/// The running tool's distance on the page: its line and that line's level and upright parts, dotted, each with its length on
/// it. A length stands at the middle of what is seen of its line.
pub(super) fn draw(app: &CadApp, p: &Painter, xf: &Xf) {
    let points = app.session.measured_line(app.canvas.cursor.unwrap_or(app.session.cursor));
    let (t, r) = (Colours::get(), app.session.read_in());
    let dotted = |line: &[Vec2]| -> Vec<Shape> {
        draw::visible_runs(xf, line).iter().flat_map(|(run, _)| Shape::dotted_line(run, t.measure, DOTS.0, DOTS.1)).collect()
    };
    let [a, b] = points[..] else {
        p.extend(dotted(&points));
        return;
    };
    let words = |v: f64| number(v * r.scale, r.unit);
    let parts = parts(a, b, |v| words(v) != "0");
    for x in &parts {
        p.extend(dotted(&x.ends));
    }
    let mut placed: Vec<Rect> = Vec::new();
    // The line's own length last: it has the most room to stand clear of the others.
    for x in parts.iter().rev() {
        let runs = draw::visible_runs(xf, &x.ends);
        let Some((Some(from), Some(to))) = runs.first().map(|(run, _)| (run.first(), run.last())) else { continue };
        let galley = p.layout_no_wrap(format!("{} {}", words(x.length), r.unit), theme::small(), t.measure);
        let at = beside(from.lerp(*to, 0.5), x.side, galley.size() + 2.0 * PAD, &placed);
        p.rect_filled(at, 2.0, t.sheet);
        p.galley(at.min + PAD, galley, t.measure);
        placed.push(at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whichever way a distance goes and however short it is, its three lengths stand clear of each other.
    #[test]
    fn the_lengths_of_a_distance_never_lie_over_each_other() {
        let size = vec2(52.0, 16.0);
        for (across, up) in
            [-300.0, -40.0, -7.0, -1.0, 0.0, 1.0, 7.0, 40.0, 300.0].into_iter().flat_map(|x| [-200.0, -9.0, 1.0, 0.0, 30.0].map(|y| (x, y)))
        {
            let parts = parts(Vec2::ZERO, Vec2::new(across, up), |v| v > 0.0);
            assert_eq!(parts.len(), if across == 0.0 || up == 0.0 { 1 } else { 3 }, "{across}, {up}");
            let mut placed: Vec<Rect> = Vec::new();
            for x in parts.iter().rev() {
                let mid = |f: fn(&Vec2) -> f64| x.ends.iter().map(f).sum::<f64>() as f32 / 2.0;
                let r = beside(Pos2::new(mid(|p| p.x), -mid(|p| p.y)), x.side, size, &placed);
                assert!(placed.iter().all(|o| !o.intersects(r)), "{across}, {up}: {r:?} over {placed:?}");
                placed.push(r);
            }
        }
    }

    #[test]
    fn a_length_has_no_zeros_at_its_end() {
        let of = |v, unit| number(v, unit);
        assert_eq!([of(100.0, "mm"), of(12.5, "mm"), of(0.0, "mm"), of(1.23456, "mm"), of(1.2346, "in")], ["100", "12.5", "0", "1.23", "1.235"]);
    }
}
