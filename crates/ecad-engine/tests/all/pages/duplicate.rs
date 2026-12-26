//! `duplicatepage`: a page once more, with what a paste brings of it.

use crate::common::{H, id};
use ecad_model::document::book::Book;
use ecad_model::{DeviceId, ItemKind, PageId, Primitive, RouteEnd, Subject};
use serde_json::json;

/// A page with a coil and a contact of one bought device, a lamp wired to it, a text and a cable: the copy follows it under
/// the next free number with its title, holds one new device for each with the next free tag, its parts and the wire between
/// the two, and takes the page's location. The cable stays behind and the message says so. One undo takes all of it away.
#[test]
fn a_page_is_copied_as_a_paste_would_in_one_step() {
    let mut h = H::new(0xD0B1);
    let first = h.first_page();
    let k: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [40, 60]})).unwrap(), "device");
    h.run("place", json!({"symbol": "no", "device": k.hex(), "at": [80, 60]})).unwrap();
    h.run("partset", json!({"device": k.hex(), "manufacturer": "Generic", "manufacturer_part_no": "CT-9A"})).unwrap();
    let other: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [140, 60]})).unwrap(), "device");
    let foot = |h: &mut H, d: DeviceId| {
        let point = h.doc().connection_points_of(d).next().unwrap().0;
        h.connection_point_pos(first, point)
    };
    let (a, b) = (foot(&mut h, k), foot(&mut h, other));
    h.run("wire", json!({"points": [[a.x, a.y], [a.x, 90.0], [b.x, 90.0], [b.x, b.y]]})).unwrap();
    h.run("text", json!({"text": "Sump pump", "at": [60, 100]})).unwrap();
    h.run("wire", json!({"points": [[200, 20], [240, 20]]})).unwrap();
    h.run("cableslash", json!({"from": [220, 10], "to": [220, 30]})).unwrap();
    h.run("pageprops", json!({"page": first.hex(), "title": "Pumps", "location": "+CP1"})).unwrap();
    let last: PageId = id(&h.run("newpage", json!({"title": "Last"})).unwrap(), "page");
    let (before, head) = (h.doc(), h.head());

    let v = h.run("duplicatepage", json!({"page": first.hex()})).unwrap();

    let doc = h.doc();
    let page: PageId = id(&v, "page");
    assert_eq!(h.head(), head + 1, "one step");
    assert_eq!(doc.page_order(), [first, page, last]);
    assert_eq!(doc.pages()[&page].title.to_string(), "Pumps");
    let numbers: Vec<String> = [first, page, last].iter().map(|p| Book::of(&doc).number(&doc, *p)).collect();
    assert!(numbers[1] != numbers[0] && numbers[1] != numbers[2] && v["number"] == numbers[1].as_str(), "{numbers:?} {v}");
    assert_eq!(h.pv(|p, _| p.active_page()), Some(page), "the copy opens");
    assert_eq!(v["message"], format!("Page {} copied to page {}; not copied: cables.", numbers[0], numbers[1]));

    let made: Vec<DeviceId> = doc.devices().keys().filter(|d| !before.devices().contains_key(d)).copied().collect();
    assert_eq!(made.len(), 2, "the coil and its contact are one device");
    let copy = *made.iter().find(|d| doc.representations_of(Subject::Device(**d)).count() == 2).expect("with both its symbols");
    let tags: Vec<_> = doc.devices().values().filter_map(|d| d.tag().map(str::to_string)).collect();
    assert_eq!(tags.iter().collect::<std::collections::BTreeSet<_>>().len(), 4, "each its own tag: {tags:?}");
    assert_eq!(ecad_electrical::locations::resolve(&doc, copy).value.as_deref(), Some("+CP1"));
    let bom = h.run("bom", json!({})).unwrap();
    let row = bom["rows"].as_array().unwrap().iter().find(|r| r["manufacturer_part_no"] == "CT-9A").unwrap();
    assert_eq!(row["qty"].to_string().trim_matches('"'), "2");

    let of = |e: RouteEnd| e.point().and_then(|t| doc.connection_points()[&t].owner.device());
    let joined =
        doc.routes_on(page).filter_map(|r| doc.routes().get(&r)).filter(|r| r.ends.iter().all(|e| of(*e).is_some_and(|d| made.contains(&d))));
    assert_eq!(joined.count(), 1, "the wire joins the two copies");
    let text = |i: &ecad_model::Item| matches!(&i.kind, ItemKind::Primitive(Primitive::Text { value, .. }) if value == "Sump pump");
    assert_eq!(doc.items_on(page).filter(|(_, i)| text(i)).count(), 1);
    assert_eq!(doc.cables().len(), 1);
    assert!(doc.representations_on(page).all(|(_, r)| !matches!(r.subject, Subject::Cable(_))));
    assert_eq!(doc.items_on(page).count() + 1, before.items_on(first).count(), "all but the cable's line");
    h.check();

    h.run("undo", json!({})).unwrap();
    assert!(h.doc() == before, "one undo takes it away");
}

/// A copy of a page ECAD draws is one more view of the same thing; a panel layout page is refused in words.
#[test]
fn a_report_page_is_viewed_twice_and_a_panel_layout_page_is_refused() {
    let mut h = H::new(0xD0B2);
    let report: PageId = id(&h.run("newpage", json!({"generated": "bom-location"})).unwrap(), "page");
    let v = h.run("duplicatepage", json!({})).unwrap();
    let doc = h.doc();
    let page: PageId = id(&v, "page");
    assert_eq!((doc.pages()[&page].kind, &doc.pages()[&page].title), (doc.pages()[&report].kind, &doc.pages()[&report].title));
    h.check();

    let k: DeviceId = {
        let first = h.first_page();
        h.activate(first);
        id(&h.run("place", json!({"symbol": "coil", "at": [40, 60]})).unwrap(), "device")
    };
    h.run("setlocation", json!({"device": k.hex(), "value": "+CP1"})).unwrap();
    let layout: PageId = id(&h.run("newpage", json!({"location": "+CP1"})).unwrap(), "page");
    let head = h.head();
    let e = h.run("duplicatepage", json!({"page": layout.hex()})).unwrap_err();
    assert!(e.contains(ecad_electrical::pages::page_types::LAYOUT_ONCE), "{e}");
    assert_eq!(h.head(), head);
}
