//! An edit and a page read what they reach, not the whole project, and nothing twice: counted, never timed.

use crate::common::H;
use ecad_canvas::doc::Drawing;
use ecad_electrical::dev::{Counted, counted};
use ecad_engine::{HandleMap, project_page};
use ecad_model::PageId;
use ecad_model::document::book::{Book, books_built};
use serde_json::json;

/// What `act` adds to `count`.
fn added(count: impl Fn() -> u64, act: impl FnOnce()) -> u64 {
    let before = count();
    act();
    count() - before
}

fn draw(h: &mut H, page: PageId) {
    let doc = h.doc();
    project_page(&doc, page, &Drawing::default(), &HandleMap::default(), None).unwrap();
}

#[test]
fn an_edit_that_moves_no_page_does_not_work_out_the_book_order_again() {
    let mut h = H::new(28_001);
    let first = h.first_page();
    h.run("newpage", json!({"title": "Second"})).unwrap();
    h.activate(first);
    h.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap();
    let wire = json!({"points": [[200, 100], [250, 100]]});
    assert_eq!(added(books_built, || drop(h.s.execute("wire", &wire).unwrap())), 0);
    // A page that goes elsewhere is numbered by its new place.
    h.run("movepage", json!({"page": first.hex(), "index": 2})).unwrap();
    assert_eq!(h.p(|p| Book::of(p.ledger.document()).position(first)), Some(2));
}

#[test]
fn a_wire_drawn_reads_no_device_for_the_connectors() {
    let mut h = H::new(28_002);
    for x in [100, 200, 300] {
        h.run("place", json!({"symbol": "coil", "at": [x, 100]})).unwrap();
    }
    let read = || counted(Counted::DeviceForConnectors);
    let wire = json!({"points": [[100, 200], [150, 200]]});
    assert_eq!(added(read, || drop(h.s.execute("wire", &wire).unwrap())), 0);
    let one = json!({"symbol": "coil", "at": [400, 100]});
    assert_eq!(added(read, || drop(h.s.execute("place", &one).unwrap())), 1, "the device placed");
}

/// How often the way a cable is drawn is read for the first page, which has one cable, with `others` on a second page.
fn forms_read(others: u32) -> u64 {
    let mut h = H::new(28_003);
    let first = h.first_page();
    let cable = |h: &mut H, tag: String, y: f64| {
        h.run("wire", json!({"points": [[0.0, y], [60.0, y]]})).unwrap();
        h.run("cableslash", json!({"from": [28.0, y - 3.0], "to": [32.0, y + 3.0], "tag": tag})).unwrap();
    };
    cable(&mut h, "C1".into(), 0.0);
    h.run("newpage", json!({"title": "Others"})).unwrap();
    for i in 0..others {
        cable(&mut h, format!("C{}", i + 2), f64::from(i) * 20.0);
    }
    added(|| counted(Counted::CableForm), || draw(&mut h, first))
}

#[test]
fn a_page_reads_how_its_own_cables_are_drawn_and_no_others() {
    assert_eq!(forms_read(1), forms_read(5));
}

#[test]
fn the_checks_of_the_slots_on_a_page_go_through_it_once() {
    let mut h = H::new(28_004);
    for x in [100.0, 200.0, 300.0] {
        h.run("place", json!({"symbol": "chai", "at": [x, 200.0]})).unwrap();
    }
    let doc = h.doc();
    let read = || counted(Counted::PageForSlots);
    let look = &ecad_engine::styles::draw::LOOK;
    let plc = ecad_electrical::plc::kept::Plc::build(&doc);
    assert_eq!(plc.slots.len(), 3);
    let built = added(read, || drop(plc.group_rows(&doc, look)));
    assert_eq!(built, 1);
}
