//! A PLC node's overview on a drawn page (`docs/user/plc.md`, "A node on a drawn page"): what it shows, that it follows its
//! node, and that it goes and moves as one thing.
//!
//! [`H::check`] compares each open page with a fresh projection, so a page left as it was after an edit fails there.

use ecad_canvas::doc::EntityKind;
use ecad_model::{DeviceId, PageId, Subject};
use serde_json::json;

use crate::common::{H, id};
use crate::plc::contracts::tag;

/// A node with a CPU, eight inputs and eight outputs, none of them drawn, and its overview on the first page.
struct Drawn {
    h: H,
    page: PageId,
    node: DeviceId,
    di: DeviceId,
    item: ecad_model::ItemId,
}

fn drawn(seed: u64) -> Drawn {
    let mut h = H::new(seed);
    let page = h.first_page();
    let node: DeviceId = id(&h.run("plcadd", json!({"plc_type": "CPU"})).unwrap(), "node");
    let di = id(&h.run("plcadd", json!({"plc_type": "DI", "node": node.hex(), "channels": 8})).unwrap(), "device");
    h.run("plcadd", json!({"plc_type": "DQ", "node": node.hex(), "channels": 8})).unwrap();
    let v = h.run("plcoverview", json!({"node": node.hex(), "at": [30, 250]})).unwrap();
    h.check();
    Drawn { h, page, node, di, item: id(&v, "item") }
}

/// The texts of the overviews on `page`, with their places.
fn texts(h: &mut H, page: PageId) -> Vec<(String, f64, f64)> {
    h.activate(page);
    let d = h.s.doc().unwrap().clone();
    let of = |e: &ecad_canvas::doc::Entity| match &e.kind {
        EntityKind::Text(t) => Some((e.handle, t.value.clone(), t.insert.x, t.insert.y)),
        _ => None,
    };
    let all: Vec<_> = d.model.iter().filter_map(|e| of(e)).collect();
    let mut v: Vec<(String, f64, f64)> = Vec::new();
    for (handle, value, x, y) in all {
        if let Some(ecad_engine::project::Mapped::DeviceReference(r)) = h.mapped(page, handle)
            && ecad_electrical::plc::drawn_overview::is_overview(&h.doc(), r)
        {
            v.push((value, x, y));
        }
    }
    v
}

fn says(h: &mut H, page: PageId, words: &str) -> bool {
    texts(h, page).iter().any(|(t, ..)| t.contains(words))
}

#[test]
fn it_shows_each_slot_with_its_type_its_tag_and_its_page_and_joins_nothing() {
    let Drawn { mut h, page, node, di, .. } = drawn(0x49_01);
    let (n, d) = (tag(&mut h, node), tag(&mut h, di));
    for want in [n.as_str(), d.as_str(), "Digital inputs", "Digital outputs", "CPU"] {
        assert!(says(&mut h, page, want), "{want} in {:?}", texts(&mut h, page));
    }
    assert!(h.doc().representations_of(Subject::Device(node)).next().is_none(), "it is no symbol of the node");
    // A page is said once the slot is drawn on one.
    let before = texts(&mut h, page);
    let other = id(&h.run("plcpage", json!({"slot": di.hex()})).unwrap(), "page");
    h.check();
    let after = texts(&mut h, page);
    assert_ne!(before, after, "the slot's page is said");
    let number = ecad_electrical::references::cables::page_number(&h.doc(), other);
    assert!(after.iter().any(|(t, ..)| t.starts_with(&format!(">{number}/"))), "page {number} in {after:?}");
    // A wire drawn across it is a wire of its own.
    h.activate(page);
    h.run("wire", json!({"points": [[20, 240], [120, 240]]})).unwrap();
    assert!(h.doc().connection_points().values().all(|t| t.device() != Some(node)));
    h.check();
}

#[test]
fn it_follows_the_node_when_a_slot_is_added_moved_renamed_or_taken_away() {
    let Drawn { mut h, page, node, di, .. } = drawn(0x49_02);
    // A slot added.
    let ai = id(&h.run("plcadd", json!({"plc_type": "AI", "node": node.hex(), "channels": 4})).unwrap(), "device");
    let t = tag(&mut h, ai);
    assert!(says(&mut h, page, &t), "a slot added");
    h.check();
    // One moved: its tag follows its number.
    h.run("plcslot", json!({"slot": di.hex(), "node": node.hex(), "slot_number": 7})).unwrap();
    let t = tag(&mut h, di);
    assert!(says(&mut h, page, &t), "a slot moved: {t}");
    h.check();
    // One renamed, and one described.
    h.run("setprop", json!({"device": ai.hex(), "key": "description", "value": "Tank levels"})).unwrap();
    h.check();
    // The node retagged.
    h.run("setprop", json!({"device": node.hex(), "key": "tag", "value": "-N77"})).unwrap();
    assert!(says(&mut h, page, "-N77"), "{:?}", texts(&mut h, page));
    h.check();
    // One taken out of the node, and undone.
    let with = texts(&mut h, page);
    h.run("plcslot", json!({"slot": ai.hex(), "node": null})).unwrap();
    assert_ne!(with, texts(&mut h, page));
    h.check();
    h.run("u", json!({})).unwrap();
    assert_eq!(with, texts(&mut h, page));
    h.check();
}

#[test]
fn a_channel_wired_and_a_page_renumbered_elsewhere_show_in_it() {
    let Drawn { mut h, page, di, .. } = drawn(0x49_03);
    let other = id(&h.run("newpage", json!({"title": "Inputs"})).unwrap(), "page");
    h.activate(other);
    h.run("plcplace", json!({"slot": di.hex(), "at": [40, 150]})).unwrap();
    h.check();
    h.activate(other);
    let lamp = h.run("place", json!({"symbol": "lamp", "at": [40, 220]})).unwrap();
    let d = h.doc();
    let ends = ecad_model::connectivity::derive::connection_point_positions(&d, other);
    let lamp: DeviceId = id(&lamp, "device");
    let end = ends.iter().filter(|(t, ..)| d.connection_points()[t].device() == Some(lamp)).map(|x| x.2).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    let before = texts(&mut h, page);
    h.activate(other);
    h.run("wire", json!({"points": [[40, 150], [end.x, end.y]]})).unwrap();
    assert_ne!(before, texts(&mut h, page), "a channel is used");
    h.check();
    h.run("pageprops", json!({"page": other.hex(), "number": "55"})).unwrap();
    assert!(says(&mut h, page, "55"), "{:?}", texts(&mut h, page));
    h.check();
}

#[test]
fn it_moves_and_goes_as_one_thing_and_goes_with_its_node() {
    let Drawn { mut h, page, node, item, .. } = drawn(0x49_04);
    h.activate(page);
    let was = texts(&mut h, page);
    // A click takes the whole of it, wherever it is clicked.
    let d = h.s.doc().unwrap().clone();
    let group = d.groups.iter().find(|g| g.name.contains("overview")).expect("one group").clone();
    assert!(group.selectable && group.members.len() > was.len());
    let all: Vec<String> = group.members.iter().map(|m| m.hex()).collect();
    h.run("move", json!({"handles": all, "delta": [20, -10]})).unwrap();
    let now = texts(&mut h, page);
    assert_eq!(was.len(), now.len());
    assert!(was.iter().zip(&now).all(|(a, b)| a.0 == b.0 && (b.1 - a.1 - 20.0).abs() < 1e-6 && (b.2 - a.2 + 10.0).abs() < 1e-6), "{now:?}");
    h.check();
    h.run("u", json!({})).unwrap();
    // A part of it alone is not edited.
    let corner = h.handle_of(page, item);
    let part = group.members.iter().copied().find(|m| *m != corner);
    let part = part.expect("a derived part");
    assert!(h.run("erase", json!({"handles": [part.hex()]})).is_err(), "drawn from its node");
    // Erased by its corner, the aid goes and the node stays.
    h.run("erase", json!({"handles": [corner.hex()]})).unwrap();
    assert!(h.doc().overviews_of(node).is_empty() && h.doc().devices().contains_key(&node));
    assert!(texts(&mut h, page).is_empty());
    h.check();
    h.run("u", json!({})).unwrap();
    assert_eq!(texts(&mut h, page), was);
    // With its node.
    h.run("devicedelete", json!({"device": node.hex()})).unwrap();
    assert!(h.doc().overviews_of(node).is_empty() && h.doc().aids().is_empty());
    assert!(texts(&mut h, page).is_empty());
    h.check();
    h.run("u", json!({})).unwrap();
    assert_eq!(texts(&mut h, page), was);
    h.check();
}

#[test]
fn an_edit_of_another_node_leaves_its_page_alone() {
    let Drawn { mut h, .. } = drawn(0x49_05);
    let other: DeviceId = id(&h.run("plcadd", json!({"plc_type": "CPU"})).unwrap(), "node");
    let before = h.p(|p| p.counts.projections);
    h.s.execute("plcadd", &json!({"plc_type": "DI", "node": other.hex(), "channels": 8})).unwrap();
    assert_eq!(h.p(|p| p.counts.projections), before, "another CPU's slot");
    h.check();
}

#[test]
fn a_node_is_named_and_a_slot_is_not_one() {
    let Drawn { mut h, di, .. } = drawn(0x49_06);
    let e = h.run("plcoverview", json!({"node": di.hex(), "at": [30, 100]})).unwrap_err();
    assert!(e.contains("not a node"), "{e}");
    assert!(h.run("plcoverview", json!({"node": "-N99", "at": [30, 100]})).is_err());
}
