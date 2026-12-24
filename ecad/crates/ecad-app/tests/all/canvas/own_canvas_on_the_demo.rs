//! ECAD's own canvas holds every page of the demo exactly as CADCraft's does: nothing on a page is left out, and every
//! shape has the same pieces, grips and box, before and after a move, a turn, a scale and a mirror;
//! the grips do the same, the snaps found over the page are the same, a click and a window take the same, every text is drawn the same, and so are the picture
//! on the screen and on paper and its image. It goes with CADCraft.

use ecad_canvas::own::{compare, text::Fonts};
use ecad_engine::pages::preview::preview_drawing;

#[test]
fn every_page_of_the_demo_is_the_same_in_both_canvases() {
    let tmp = tempfile::tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let mut t = crate::pages::project_panel::new_app();
    t.close_project();
    t.open_project(&path).unwrap();
    let p = t.project().unwrap().clone();
    let pages = p
        .read(&mut t.cad.session, |p, _| {
            let order = p.ledger.document().page_order().to_vec();
            order.into_iter().map(|page| preview_drawing(p, page).unwrap()).collect::<Vec<_>>()
        })
        .unwrap();
    assert!(Fonts::shared().carry(&compare::carried_faces()), "the sheet font is carried before anything is drawn");
    let (mut kinds, mut all) = (std::collections::BTreeMap::new(), Vec::new());
    for (i, d) in pages.iter().enumerate() {
        let mut found = compare::differences(d);
        found.extend(compare::grip_differences(d));
        found.extend(compare::snap_differences(d, 40));
        let (picked, [tried, taken]) = compare::pick_differences(d, 25);
        eprintln!("page {}: {tried} selections took {taken} shapes", i + 1);
        found.extend(picked);
        found.extend(compare::text_differences(d, Fonts::shared(), 1e-9));
        found.extend(compare::picture_differences(d, 1e-3));
        found.extend(compare::image_differences(d, 700, 24, 40));
        found.truncate(5);
        all.extend(found.into_iter().map(|f| format!("page {}: {f}", i + 1)));
        for e in compare::drawing(d).0.model.iter() {
            *kinds.entry(e.kind.type_name()).or_insert(0) += 1;
        }
    }
    eprintln!("{} pages: {kinds:?}", pages.len());
    assert!(all.is_empty(), "{}", all.join("\n"));
    // The demo really drew something: its wires, texts and symbols.
    for kind in ["Line", "Text", "Block Reference"] {
        assert!(kinds.contains_key(kind), "no {kind} on any page: {kinds:?}");
    }
}
