//! The marks of the lists' rows follow the kept list of checks: after every edit they are what a fresh reading gives.

use std::collections::BTreeMap;

use ecad_electrical::checks::About;
use ecad_electrical::checks::marks::{Mark, Marks, Row, RowMarks};
use ecad_electrical::checks::shown::{Place, Shown};
use ecad_model::Document;
use serde_json::json;

use crate::common::{H, id};

/// A row for each device, wire, page and PLC channel.
fn rows(doc: &Document) -> Vec<Row> {
    let mut out: Vec<Row> = doc.devices().keys().map(|d| vec![About::Device(*d).into()]).collect();
    out.extend(doc.wires().keys().map(|w| vec![About::Wire(*w).into()]));
    out.extend(doc.pages().keys().map(|p| vec![About::Page(*p).into()]));
    out.extend(doc.devices().keys().flat_map(|d| (0..4).map(|i| vec![Place::Channel(*d, i)])));
    out
}

/// Bring `marks` and the marks of the rows up to date, and hold them against the list of checks: how many rows are marked.
fn followed(h: &mut H, marks: &mut Marks, of: &mut RowMarks, what: &str) -> usize {
    h.cfg(|p| {
        p.checks();
        p.catch_up();
        let changes = p.follow_checks();
        let kept = p.kept_checks().expect("the list is built");
        let doc = p.ledger.document();
        marks.follow(doc, kept, changes.as_ref().map(|f| &f.reached));
        of.follow(doc, marks, rows(doc));
        let mut whole = Marks::default();
        whole.follow(doc, kept, None);
        let read =
            |m: &dyn Fn(&Row) -> Option<Mark>| -> BTreeMap<Row, Mark> { rows(doc).into_iter().filter_map(|r| Some((r.clone(), m(&r)?))).collect() };
        let now = read(&|r| whole.of(doc, r));
        assert_eq!(read(&|r| marks.of(doc, r)), now, "{what}: the marks followed are those read whole");
        assert_eq!(read(&|r| of.of(r)), now, "{what}: and so are those of the rows");
        for r in rows(doc) {
            let shown = Shown::new(doc, r.iter().copied());
            let count = kept.rows().filter(|c| shown.has(doc, c)).count();
            assert_eq!(now.get(&r).map_or(0, Mark::count), count, "{what}: a mark counts what a click on it lists: {r:?}");
            assert_eq!(of.looked_at(&r), !whole.off(doc, &r), "{what}: {r:?}");
        }
        now.len()
    })
}

#[test]
fn the_marks_follow_each_edit() {
    let mut h = H::numbered(0x51_3001);
    let (mut marks, mut of) = (Marks::default(), RowMarks::default());
    let mut counts = vec![followed(&mut h, &mut marks, &mut of, "nothing drawn")];
    h.run("place", json!({"symbol": "plccpu", "at": [50, 400]})).unwrap();
    let slot = h.run("place", json!({"symbol": "plcdi", "at": [100, 400]})).unwrap()["device"].as_str().unwrap().to_string();
    let lamp = h.run("place", json!({"symbol": "lamp", "at": [200, 200]})).unwrap()["device"].as_str().unwrap().to_string();
    for (command, params) in [
        ("wire", json!({"points": [[0, 0], [60, 0]]})),
        ("wire", json!({"points": [[200, 195], [200, 100]]})),
        ("plcchannel", json!({"slot": slot, "channel": 0, "address": "I0.1"})),
        ("setprop", json!({"device": lamp, "key": "tag", "value": "-P99"})),
        ("place", json!({"symbol": "lamp", "at": [260, 200], "tag": "-P98"})),
        ("undo", json!({})),
        ("undo", json!({})),
        ("plcchannel", json!({"slot": slot, "channel": 0, "address": null})),
        ("newpage", json!({"type": "plain"})),
        ("wire", json!({"points": [[0, 40], [60, 40]]})),
        ("setstyle", json!({"catalogue": "page", "id": "plain", "fields": {"checks": "on"}})),
        ("undo", json!({})),
    ] {
        let what = format!("{command} {params}");
        h.run(command, params).unwrap_or_else(|e| panic!("{what}: {e}"));
        counts.push(followed(&mut h, &mut marks, &mut of, &what));
    }
    assert!(counts.iter().any(|n| *n > 0) && counts.windows(2).any(|w| w[0] > w[1]), "marks come and go: {counts:?}");
}

/// A PLC slot's tile and `plcnodes` count the checks a click on the tile lists.
#[test]
fn a_slot_counts_its_checks() {
    let mut h = H::numbered(0x51_3002);
    h.run("place", json!({"symbol": "plccpu", "at": [50, 400]})).unwrap();
    let slot = h.run("place", json!({"symbol": "plcdi", "at": [100, 400]})).unwrap()["device"].as_str().unwrap().to_string();
    let count = |h: &mut H| {
        let v = h.run("plcnodes", json!({})).unwrap();
        let said =
            v["nodes"][0]["slots"].as_array().unwrap().iter().find(|e| e["slot"] == json!(slot)).unwrap_or_else(|| panic!("{v}"))["checks"].as_u64();
        let doc = h.doc();
        let shown = Shown::new(&doc, [About::Device(id(&json!({"device": slot}), "device"))]);
        let listed = h.cfg(|p| p.checks().rows().filter(|c| shown.has(&doc, c)).count());
        assert_eq!(said, Some(listed as u64), "{v}");
        listed
    };
    let clean = count(&mut h);
    h.run("plcchannel", json!({"slot": slot, "channel": 0, "address": "I0.1"})).unwrap();
    assert!(count(&mut h) > clean, "an address given twice");
}
