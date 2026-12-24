//! ECAD's own canvas holds every page of the demo exactly as CADCraft's does: nothing on a page is left out, and every
//! shape has the same pieces, grips and box, before and after a move, a turn, a scale and a mirror;
//! the grips do the same, the snaps found over the page are the same, and every text is drawn the same. It goes with CADCraft.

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
    let mut kinds = std::collections::BTreeMap::new();
    for (i, d) in pages.iter().enumerate() {
        let mut found = compare::differences(d);
        found.extend(compare::grip_differences(d));
        found.extend(compare::snap_differences(d, 40));
        found.extend(compare::text_differences(d, Fonts::shared(), 1e-9));
        found.truncate(10);
        assert!(found.is_empty(), "page {}:\n{}", i + 1, found.join("\n"));
        for e in compare::drawing(d).0.model.iter() {
            *kinds.entry(e.kind.type_name()).or_insert(0) += 1;
        }
    }
    eprintln!("{} pages: {kinds:?}", pages.len());
    // The demo really drew something: its wires, texts and symbols.
    for kind in ["Line", "Text", "Block Reference"] {
        assert!(kinds.contains_key(kind), "no {kind} on any page: {kinds:?}");
    }
}
