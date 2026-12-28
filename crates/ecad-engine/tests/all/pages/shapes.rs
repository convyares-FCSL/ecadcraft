//! The fill of shapes drawn on a page and which lie on top: on the page, in its file, copied, undone and in a DXF.

use ecad_canvas::doc::{EntityKind, Handle};
use ecad_model::{Color, FillPattern, ItemId, ItemKind, PageId, Primitive, ShapeFill};
use serde_json::json;

use crate::common::{H, close_all, place, reopen, tmp_dir};

/// The shapes drawn on `page`, in the order they were made.
fn shapes(h: &mut H, page: PageId) -> Vec<ItemId> {
    let doc = h.doc();
    let drawn = |i: &ecad_model::Item| matches!(&i.kind, ItemKind::Primitive(Primitive::Circle { .. } | Primitive::Polyline { .. }));
    doc.items_on(page).filter(|(id, i)| drawn(i) && doc.representation_of_item(*id).is_none()).map(|(id, _)| id).collect()
}

fn drawn(h: &mut H, page: PageId, cmd: &str, params: serde_json::Value) -> ItemId {
    let before = shapes(h, page);
    h.run(cmd, params).unwrap();
    shapes(h, page).into_iter().find(|id| !before.contains(id)).unwrap()
}

fn fill(h: &mut H, id: ItemId) -> Option<ShapeFill> {
    h.doc().items()[&id].fill
}

/// The shapes on the page from back to front.
fn stack(h: &H) -> Vec<Handle> {
    h.s.doc().unwrap().model.iter().map(|e| e.handle).collect()
}

fn covers(h: &H, handle: Handle) -> bool {
    h.s.doc().unwrap().entity(handle).unwrap().kind.fill().is_some_and(|f| f.in_place)
}

#[test]
fn a_fill_is_kept_by_the_project_and_comes_back_from_the_file() {
    let mut h = H::new(0xF1_0001);
    let page = h.first_page();
    let circle = drawn(&mut h, page, "circle", json!({"center": [50, 80], "radius": 5}));
    let handle = h.handle_of(page, circle).hex();
    // The drawing tool, then the card's command: what is not said stays.
    h.run("fill", json!({"handles": [handle], "fill": "lines", "color": "#112233", "spacing": 1.5})).unwrap();
    assert_eq!(fill(&mut h, circle), Some(ShapeFill { pattern: FillPattern::Lines { spacing: 1.5 }, color: Color::Rgb(0x11_2233) }));
    h.run("modifyshapes", json!({"shapes": [circle.hex()], "fill": "dots"})).unwrap();
    let dots = Some(ShapeFill { pattern: FillPattern::Dots { spacing: 1.5 }, color: Color::Rgb(0x11_2233) });
    assert_eq!(fill(&mut h, circle), dots);
    h.check();
    for bad in [json!({"spacing": 0.01}), json!({"colour": "mauve"}), json!({"colour": "#12"})] {
        let mut p = bad.clone();
        p["shapes"] = json!([circle.hex()]);
        assert!(h.run("modifyshapes", p).is_err(), "{bad}");
    }

    // Moved and copied it keeps its fill; undone it is gone.
    h.run("copy", json!({"handles": [handle], "delta": [30, 0]})).unwrap();
    let copy = shapes(&mut h, page).into_iter().find(|id| *id != circle).unwrap();
    assert_eq!(fill(&mut h, copy), dots);
    h.check();
    h.cmdline("u");
    let dir = tmp_dir("fills");
    let path = crate::styles::contracts::save_as(&mut h, &dir, "fills.ecadproj");
    close_all(&mut h.s);
    let mut h = reopen(&path, 0xF1_0004);
    assert_eq!(fill(&mut h, circle), dots);
    h.run("modifyshapes", json!({"shapes": [circle.hex()], "fill": "none"})).unwrap();
    assert_eq!(fill(&mut h, circle), None);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_shape_brought_to_the_front_covers_the_symbols_and_wires_and_sent_back_lies_behind_them() {
    let mut h = H::new(0xF1_0002);
    let page = h.first_page();
    let a = drawn(&mut h, page, "circle", json!({"center": [100, 100], "radius": 12}));
    let b = drawn(&mut h, page, "rectang", json!({"p1": [95, 95], "p2": [125, 125]}));
    let _ = place(&mut h, "coil", (100.0, 100.0));
    h.run("modifyshapes", json!({"shapes": [a.hex(), b.hex()], "fill": "solid"})).unwrap();
    let (ha, hb) = (h.handle_of(page, a), h.handle_of(page, b));
    let made = stack(&h);
    let at = |s: &[Handle], h: Handle| s.iter().position(|x| *x == h).unwrap();
    assert!(!covers(&h, ha) && at(&made, ha) < at(&made, hb));

    h.run("modifyshapes", json!({"shapes": [a.hex()], "order": "front"})).unwrap();
    assert_eq!(stack(&h).last(), Some(&ha), "over the coil, its tag and the other shape");
    assert!(covers(&h, ha) && !covers(&h, hb));
    h.check();
    let head = h.p(|p| p.ledger.head());
    h.run("modifyshapes", json!({"shapes": [a.hex()], "order": "front"})).unwrap();
    assert_eq!(h.p(|p| p.ledger.head()), head, "it is there already");

    // Filled again with the drawing tool, moved and copied, it stays in front; so does the copy.
    h.run("fill", json!({"handles": [ha.hex()], "fill": "none"})).unwrap();
    h.run("fill", json!({"handles": [ha.hex()], "fill": "solid"})).unwrap();
    assert!(covers(&h, ha));
    h.run("copy", json!({"handles": [ha.hex()], "delta": [40, 0]})).unwrap();
    let copy = shapes(&mut h, page).into_iter().find(|id| ![a, b].contains(id)).unwrap();
    let hc = h.handle_of(page, copy);
    assert!(covers(&h, hc) && stack(&h).ends_with(&[ha, hc]));
    h.check();

    // Both to the front together: they keep their order among themselves.
    h.run("modifyshapes", json!({"shapes": [b.hex(), a.hex()], "order": "front"})).unwrap();
    assert!(stack(&h).ends_with(&[hb, ha]));
    h.run("modifyshapes", json!({"shapes": [a.hex()], "order": "back"})).unwrap();
    assert!(!covers(&h, ha));
    let order = |h: &mut H, id: ItemId| h.doc().items()[&id].order;
    assert!(order(&mut h, a) < 0 && order(&mut h, b) > 0);
    h.check();
    h.cmdline("u");
    assert!(covers(&h, ha) && stack(&h).ends_with(&[hb, ha]));

    // A DXF has the same: the hatch of a shape in front is just under its shape, after the drawing it covers.
    let v = h.run("exportdxf", json!({})).unwrap();
    let raw = String::from_utf8(crate::export::dxf::b64(v["files"][0]["data"].as_str().unwrap())).unwrap();
    let entities: Vec<&str> = raw.lines().map(str::trim).skip_while(|l| *l != "ENTITIES").collect();
    let hatches: Vec<usize> = entities.iter().enumerate().filter(|(_, l)| **l == "HATCH").map(|(i, _)| i).collect();
    let coil = entities.iter().position(|l| *l == "INSERT").expect("the coil");
    assert_eq!(hatches.len(), 3);
    assert!(hatches.iter().all(|i| *i > coil), "every one of them is in front of the coil");

    // Pasted on another page it is in front there.
    h.run("copyclip", json!({"handles": [ha.hex()]})).unwrap();
    let other = crate::common::id::<PageId>(&h.run("newpage", json!({"title": "Other"})).unwrap(), "page");
    h.run("openpage", json!({"page": other.hex()})).unwrap();
    h.run("pasteclip", json!({"at": [60, 60]})).unwrap();
    let pasted = shapes(&mut h, other)[0];
    let hp = h.handle_of(other, pasted);
    assert!(covers(&h, hp) && h.doc().items()[&pasted].order > 0);
    h.check();
}

#[test]
fn only_a_shape_with_an_inside_is_filled_and_an_opened_one_loses_its_fill() {
    let mut h = H::new(0xF1_0003);
    let page = h.first_page();
    h.cmdline("line 10,10 40,10 ");
    let doc = h.doc();
    let line = doc.items_on(page).find(|(_, i)| matches!(&i.kind, ItemKind::Primitive(Primitive::Line { .. }))).unwrap().0;
    assert!(h.run("modifyshapes", json!({"shapes": [line.hex()], "fill": "solid"})).is_err());
    h.run("modifyshapes", json!({"shapes": [line.hex()], "order": "front"})).unwrap();
    let _ = place(&mut h, "coil", (100.0, 100.0));
    let doc = h.doc();
    let coil = doc.items_on(page).find(|(_, i)| matches!(i.kind, ItemKind::Symbol(_))).unwrap().0;
    assert!(h.run("modifyshapes", json!({"shapes": [coil.hex()], "order": "front"})).is_err());

    let square = drawn(&mut h, page, "rectang", json!({"p1": [20, 40], "p2": [60, 70]}));
    h.run("modifyshapes", json!({"shapes": [square.hex()], "fill": "solid"})).unwrap();
    let handle = h.handle_of(page, square);
    assert!(matches!(h.s.doc().unwrap().entity(handle).unwrap().kind, EntityKind::LwPolyline(_)));
    h.run("pedit", json!({"handle": handle.hex(), "option": "open"})).unwrap();
    assert_eq!(fill(&mut h, square), None);
    h.check();
}
