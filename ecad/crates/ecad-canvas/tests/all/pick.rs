//! Picking on a page of awkward shapes: a text and a turned symbol are picked by what is drawn.

use ecad_canvas::doc::{Circle, Common, Drawing, EntityKind, entity_bounds};
use ecad_canvas::geom::{Bounds2, Vec2};
use ecad_canvas::pick::{pick, pick_all, select_fence, select_polygon, select_window};
use ecad_canvas::text::{Fonts, place};

#[test]
fn a_window_or_polygon_does_not_take_a_small_circle_that_reaches_just_outside_it() {
    let mut d = Drawing::default();
    let circle = Circle { center: Vec2::new(45.0, 215.0).to3(0.0), radius: 0.33, fill: None };
    let handle = d.add(Common::default(), EntityKind::Circle(circle));
    let window = |left: f64| Bounds2::new(Vec2::new(left, 210.0), Vec2::new(126.0, 260.0));
    assert!(select_window(&d, window(44.7), false).is_empty());
    assert_eq!(select_window(&d, window(44.7), true), [handle]);
    assert_eq!(select_window(&d, window(44.66), false), [handle]);
    let polygon = |left: f64| window(left).corners();
    assert!(select_polygon(&d, &polygon(44.6701), false).is_empty());
    assert_eq!(select_polygon(&d, &polygon(44.6699), false), [handle]);
}

#[test]
fn a_text_is_picked_in_its_own_box_and_taken_by_a_window_round_its_letters() {
    let d = crate::picture::page();
    let text = d.model.iter_rev().find_map(|e| match &e.kind {
        EntityKind::Text(t) if d.is_visible(e) => Some((e.handle, place(Fonts::shared(), &d, t))),
        _ => None,
    });
    let (handle, placed) = text.unwrap();
    let [a, b, c, e] = placed.click;
    let middle = a.mid(c);
    let mut alone = d.clone();
    let others: Vec<_> = d.model.iter().map(|e| e.handle).filter(|h| *h != handle).collect();
    others.into_iter().for_each(|h| drop(alone.model.remove(h)));
    assert_eq!(pick(&alone, middle, 0.01), Some(handle));
    // Beside each side of its turned box there is nothing, though the upright box round it goes further.
    for (p, q) in [(a, b), (b, c), (c, e), (e, a)] {
        let side = p.mid(q);
        assert_eq!(pick(&alone, side + (side - middle).normalized() * 0.2, 0.01), None);
    }
    // Outlines of a font file, or lines of the built-in font where the computer lacks the file.
    let lines = placed.shaped.strokes.iter().flatten().copied();
    let letters = Bounds2::from_points(placed.shaped.glyphs.iter().flat_map(|g| g.outlines()).flatten().chain(lines));
    assert_eq!(select_window(&alone, letters.expand(1e-6), false), [handle]);
    let cut = Bounds2::new(letters.min, letters.max - Vec2::new(0.5, 0.0));
    assert!(select_window(&alone, cut, false).is_empty());
    assert_eq!(select_window(&alone, cut, true), [handle]);
}

#[test]
fn a_click_a_window_a_fence_and_a_polygon_take_what_they_took() {
    let d = crate::picture::page();
    let boxes: Vec<_> = d.model.iter().map(|e| entity_bounds(&d, e, 0)).filter(|b| !b.is_empty() && b.width().is_finite()).collect();
    let mut out = Vec::new();
    for (i, b) in boxes.iter().step_by(boxes.len().div_ceil(25)).enumerate() {
        // On its edge, beside it and in its middle, in turn.
        for (j, p) in [b.min, Vec2::new(b.max.x, b.center().y), b.center(), b.max + Vec2::new(0.4, 0.3)].into_iter().enumerate() {
            let size = [0.7, 3.1, 11.3, 40.7][(i + j) % 4];
            let reach = Vec2::new(size, size * 0.6);
            let window = Bounds2::new(p - reach, p + reach);
            let zigzag = [(-1.0, -0.8), (0.3, 1.1), (0.9, -0.2)].map(|(x, y)| p + Vec2::new(x * size, y * size));
            out.push(format!("> at {p:?}, {size}"));
            let clicked = pick_all(&d, p, size / 4.0);
            assert_eq!(pick(&d, p, size / 4.0), clicked.first().copied(), "a click takes the top one");
            let taken = [
                ("a click", clicked),
                ("a window", select_window(&d, window, false)),
                ("a crossing window", select_window(&d, window, true)),
                ("a polygon", select_polygon(&d, &zigzag, false)),
                ("a crossing polygon", select_polygon(&d, &zigzag, true)),
                ("a fence", select_fence(&d, &zigzag)),
            ];
            let some = taken.iter().filter(|(_, handles)| !handles.is_empty());
            out.extend(some.map(|(what, handles)| format!("  {what}: {}", handles.iter().map(|h| h.0.to_string()).collect::<Vec<_>>().join(" "))));
        }
    }
    crate::record::same_as_recorded("picks", &out);
}
