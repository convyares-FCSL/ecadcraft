//! Picking on a page of awkward shapes, by our canvas and by CADCraft's; and what ours does better: a text and a turned
//! symbol are picked by what is drawn. The demo's pages go the same way in `ecad-app`.

use ecad_canvas::own::compare::{drawing, pick_differences};
use ecad_canvas::own::doc::EntityKind;
use ecad_canvas::own::geom::{Bounds2, Vec2};
use ecad_canvas::own::pick::{pick, select_window};
use ecad_canvas::own::text::{Fonts, place};

#[test]
fn a_click_a_window_a_fence_and_a_polygon_take_the_same() {
    let (mut found, [tried, taken]) = pick_differences(&crate::picture::page(), 14);
    found.truncate(12);
    assert!(found.is_empty(), "{}", found.join("\n"));
    assert!(taken > tried / 5, "{tried} selections took only {taken} shapes");
}

#[test]
fn a_text_is_picked_in_its_own_box_and_taken_by_a_window_round_its_letters() {
    let (d, _) = drawing(&crate::picture::page());
    let text = d.model.iter_rev().find_map(|e| match &e.kind {
        EntityKind::Text(t) if d.is_visible(e) => Some((e.handle, place(Fonts::shared(), &d, t))),
        _ => None,
    });
    let (handle, placed) = text.unwrap();
    let [a, b, c, e] = placed.corners;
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
    let letters = Bounds2::from_points(placed.shaped.glyphs.iter().flat_map(|g| g.outlines()).flatten());
    assert_eq!(select_window(&alone, letters.expand(1e-6), false), [handle]);
    let cut = Bounds2::new(letters.min, letters.max - Vec2::new(0.5, 0.0));
    assert!(select_window(&alone, cut, false).is_empty());
    assert_eq!(select_window(&alone, cut, true), [handle]);
}
