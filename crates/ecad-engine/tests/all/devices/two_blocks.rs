//! Two contact blocks on one device: a wire joins the contact it is drawn to (docs/user/devices.md, "Contacts and the part's
//! real pins"). The list gives the first block other numbers than its symbol has by itself, and the second block those.

use crate::common::{H, id};
use ecad_model::connectivity::derive::{connection_point_positions, mismatches};
use ecad_model::geometry::geom::Pt;
use ecad_model::objects::route::{Route, RouteEnd};
use ecad_model::{Author, ConnectionPointId, DeviceId, Document, Op, PageId, RepresentationId, Subject};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Every id a project makes comes from its seed; which of two points has the lower one is even odds.
const SEEDS: std::ops::Range<u64> = 0xB10C00..0xB10C08;
const FEW: std::ops::Range<u64> = 0xB10C00..0xB10C04;

/// A button with the blocks `21/22` and `11/12`, each symbol by the numbers of its points.
struct Button {
    h: H,
    device: DeviceId,
    symbols: [RepresentationId; 2],
    pages: [PageId; 2],
}

const BLOCKS: [[&str; 2]; 2] = [["21", "22"], ["11", "12"]];

impl Button {
    /// The second block is on a page of its own where `apart`.
    fn new(seed: u64, apart: bool) -> Button {
        let mut h = H::new(seed);
        let first = h.first_page();
        let made = h.run("place", json!({"symbol": "pbnc", "at": [100, 200], "contacts": "21/22 NC, 11/12 NC"})).unwrap();
        let device: DeviceId = id(&made, "device");
        let second: PageId = if apart { id(&h.run("newpage", json!({})).unwrap(), "page") } else { first };
        h.activate(second);
        let also = h.run("place", json!({"symbol": "nc", "device": device.hex(), "at": [160, 200]})).unwrap();
        let symbols = [id(&made, "representation"), id(&also, "representation")];
        Button { h, device, symbols, pages: [first, second] }
    }

    fn handle(&mut self, block: usize) -> String {
        let item = self.h.doc().representations()[&self.symbols[block]].items[0];
        self.h.handle_of(self.pages[block], item).hex()
    }

    /// Each symbol shows its own two points, and no point is at two places.
    fn holds(&mut self, what: &str) {
        let doc = self.h.doc();
        for ((symbol, page), marks) in self.symbols.iter().zip(self.pages).zip(BLOCKS) {
            assert_eq!(shown(&doc, page, *symbol).into_keys().collect::<Vec<_>>(), marks, "{what}");
        }
    }

    /// A wire drawn to the upper point of each block joins the point it is drawn to, and the two are no net.
    fn wired(&mut self, what: &str) {
        for ((symbol, page), marks) in self.symbols.into_iter().zip(self.pages).zip(BLOCKS) {
            self.h.activate(page);
            joins(&mut self.h, self.device, symbol, page, marks[0], what);
        }
        let doc = self.h.doc();
        let [a, b] = ["21", "11"].map(|mark| net(&doc, self.device, mark));
        assert!(a.is_some() && b.is_some() && a != b, "{what}: 21 and 11 are apart");
    }
}

fn mark(doc: &Document, t: ConnectionPointId) -> String {
    doc.connection_points()[&t].label.as_ref().unwrap().to_string()
}

fn point(doc: &Document, device: DeviceId, number: &str) -> ConnectionPointId {
    let mut found = doc.connection_points_of(device).map(|(t, _)| t).filter(|t| mark(doc, *t) == number);
    let one = found.next().unwrap();
    assert!(found.next().is_none(), "one point {number}");
    one
}

fn net(doc: &Document, device: DeviceId, number: &str) -> Option<ecad_model::connectivity::NetKey> {
    doc.connectivity().net_of_connection_point(point(doc, device, number))
}

/// The points symbol `symbol` shows on `page`, by number.
fn shown(doc: &Document, page: PageId, symbol: RepresentationId) -> BTreeMap<String, Pt> {
    let all = connection_point_positions(doc, page).into_iter().filter(|(_, r, _)| *r == symbol);
    let shown: Vec<_> = all.map(|(t, _, at)| (mark(doc, t), at)).collect();
    let by_number: BTreeMap<_, _> = shown.iter().cloned().collect();
    assert_eq!(by_number.len(), shown.len());
    by_number
}

/// A wire drawn away from point `number` of `symbol` is on that point, and on no other of `device`. An odd one is at the top.
fn joins(h: &mut H, device: DeviceId, symbol: RepresentationId, page: PageId, number: &str, what: &str) {
    let before = h.doc();
    let at = shown(&before, page, symbol)[number];
    let away = if number.ends_with('1') { 30.0 } else { -30.0 };
    h.run("wire", json!({"points": [[at.x, at.y + away], [at.x, at.y]]})).unwrap();
    let doc = h.doc();
    let new: Vec<_> =
        doc.routes().iter().filter(|(r, _)| !before.routes().contains_key(r)).flat_map(|(_, r)| r.ends).filter_map(|e| e.point()).collect();
    assert_eq!(new, [point(&doc, device, number)], "{what}: drawn to {number}, on {:?}", new.iter().map(|t| mark(&doc, *t)).collect::<Vec<_>>());
    assert!(mismatches(&doc, 1e-6).is_empty());
}

fn new_devices(before: &Document, after: &Document) -> Vec<DeviceId> {
    after.devices().keys().filter(|d| !before.devices().contains_key(d)).copied().collect()
}

#[test]
fn a_wire_joins_the_block_it_is_drawn_to() {
    for seed in SEEDS {
        for apart in [false, true] {
            let mut b = Button::new(seed, apart);
            b.holds("placed");
            b.wired("placed");
        }
    }
}

#[test]
fn undone_and_done_again_each_block_has_its_points() {
    for seed in FEW {
        let mut b = Button::new(seed, false);
        b.wired("placed");
        let wired = b.h.doc();
        (0..3).for_each(|_| drop(b.h.run("undo", json!({})).unwrap()));
        let doc = b.h.doc();
        assert_eq!(shown(&doc, b.pages[0], b.symbols[0]).into_keys().collect::<Vec<_>>(), BLOCKS[0]);
        b.h.run("redo", json!({})).unwrap();
        b.holds("the second block done again");
        (0..2).for_each(|_| drop(b.h.run("redo", json!({})).unwrap()));
        assert_eq!(b.h.doc(), wired);
    }
}

#[test]
fn a_block_that_is_dragged_takes_its_own_wire() {
    for seed in FEW {
        for block in [0, 1] {
            for command in ["move", "grab"] {
                let mut b = Button::new(seed, false);
                b.wired("placed");
                let device = b.device;
                let wires = |doc: &Document| BLOCKS.map(|[upper, _]| doc.routes_at(point(doc, device, upper)).collect::<Vec<_>>());
                let before = wires(&b.h.doc());
                let handle = b.handle(block);
                b.h.run(command, json!({"handles": [handle], "delta": [0, -40]})).unwrap();
                b.holds(command);
                assert!(before.iter().all(|w| w.len() == 1));
                assert_eq!(wires(&b.h.doc()), before, "{command} of block {block}");
            }
        }
    }
}

#[test]
fn what_is_left_when_a_block_is_deleted_keeps_its_points() {
    for seed in FEW {
        for block in [0, 1] {
            let mut b = Button::new(seed, false);
            let handle = b.handle(block);
            b.h.run("erase", json!({"handles": [handle]})).unwrap();
            let doc = b.h.doc();
            let left = 1 - block;
            let points: BTreeSet<String> = doc.connection_points_of(b.device).map(|(t, _)| mark(&doc, t)).collect();
            assert_eq!(points, BLOCKS[left].map(String::from).into(), "block {block} deleted");
            joins(&mut b.h, b.device, b.symbols[left], b.pages[left], BLOCKS[left][1], "after the other is deleted");
            // Drawn again it has its numbers again.
            let again: Value = b.h.run("place", json!({"symbol": "nc", "device": b.device.hex(), "at": [220, 200]})).unwrap();
            b.symbols[block] = id(&again, "representation");
            b.holds("drawn again");
            b.wired("drawn again");
        }
    }
}

/// Copied together the two are one new button; copied alone, a block is its own contact and nothing of the other's.
#[test]
fn a_copy_has_the_points_its_symbols_draw() {
    for seed in FEW {
        for apart in [false, true] {
            for blocks in [&[0_usize, 1][..], &[0], &[1]] {
                if apart && blocks.len() == 2 {
                    continue;
                }
                for command in ["copy", "pasteclip"] {
                    let mut b = Button::new(seed, apart);
                    let page = b.pages[blocks[0]];
                    b.h.activate(page);
                    let handles: Vec<String> = blocks.iter().map(|i| b.handle(*i)).collect();
                    let before = b.h.doc();
                    if command == "copy" {
                        b.h.run("copy", json!({"handles": handles, "delta": [0, -80]})).unwrap();
                    } else {
                        b.h.run("copyclip", json!({"handles": handles})).unwrap();
                        b.h.run("pasteclip", json!({"at": [60, 80]})).unwrap();
                    }
                    let doc = b.h.doc();
                    let [made] = new_devices(&before, &doc)[..] else { panic!("one device") };
                    let symbols: Vec<RepresentationId> = doc.representations_of(Subject::Device(made)).map(|(r, _)| r).collect();
                    let mut marks: Vec<[String; 2]> =
                        symbols.iter().map(|r| shown(&doc, page, *r).into_keys().collect::<Vec<_>>().try_into().unwrap()).collect();
                    marks.sort();
                    let mut right: Vec<[String; 2]> = blocks.iter().map(|i| BLOCKS[*i].map(String::from)).collect();
                    right.sort();
                    assert_eq!(marks, right, "{command} of {blocks:?}, apart {apart}");
                    for (r, of) in symbols.iter().map(|r| (*r, shown(&doc, page, *r))) {
                        joins(&mut b.h, made, r, page, of.keys().next().unwrap(), command);
                    }
                }
            }
        }
    }
}

/// A block pasted without the other brings that one's points too, which nothing draws. Made one with another button, they are not
/// taken for the points of its symbol, whose definition has their numbers.
#[test]
fn devices_made_one_keep_the_points_of_each_symbol() {
    for seed in FEW {
        let mut b = Button::new(seed, true);
        let page = b.pages[0];
        b.h.activate(page);
        let handle = b.handle(0);
        b.h.run("copy", json!({"handles": [handle], "delta": [0, -80]})).unwrap();
        let copied = b.h.doc();
        let from = *copied.devices().keys().find(|d| **d != b.device).unwrap();
        let stays = b.h.run("place", json!({"symbol": "pbnc", "at": [220, 200], "contacts": "31/32 NC"})).unwrap();
        let into: DeviceId = id(&stays, "device");
        b.h.run("setprop", json!({"device": from.hex(), "key": "tag", "value": stays["tag"], "conflict": "merge"})).unwrap();
        let doc = b.h.doc();
        assert!(!doc.devices().contains_key(&from) && doc.connection_points_of(into).count() == 6, "one device, with all the points");
        let symbol = id(&stays, "representation");
        assert_eq!(shown(&doc, page, symbol).into_keys().collect::<Vec<_>>(), ["31", "32"]);
        joins(&mut b.h, into, symbol, page, "31", "merged");
    }
}

/// A project in which a line was joined to the other block's point: Checks says that it is drawn away from it, and drawn again it
/// is right.
#[test]
fn a_line_joined_to_the_other_block_is_in_checks() {
    let mut b = Button::new(SEEDS.start, false);
    b.wired("placed");
    let doc = b.h.doc();
    let [right, wrong] = ["21", "11"].map(|number| point(&doc, b.device, number));
    let (line, before) = doc.routes().iter().find(|(_, r)| r.ends.contains(&RouteEnd::Point(right))).map(|(id, r)| (*id, r.clone())).unwrap();
    let ends = before.ends.map(|e| if e.point().is_some() { RouteEnd::Point(wrong) } else { e });
    let joined = Op::ModifyRoute { id: line, before: before.clone(), after: Route { ends, ..before } };
    b.h.cfg(|p| p.ledger.commit(Author::User, "Join", vec![joined]).unwrap());
    let rows = |s: &mut ecad_canvas::Session| s.execute("checks", &json!({"kinds": ["drawn-away"]})).unwrap()["checks"].as_array().unwrap().len();
    assert_eq!(rows(&mut b.h.s), 1);
    // The harness holds every line to its point: this one is not at its own until it is gone.
    let handle = b.h.line_handle(b.pages[0], line).hex();
    b.h.s.execute("erase", &json!({"handles": [handle]})).unwrap();
    joins(&mut b.h, b.device, b.symbols[0], b.pages[0], "21", "drawn again");
    assert_eq!(rows(&mut b.h.s), 0);
}
