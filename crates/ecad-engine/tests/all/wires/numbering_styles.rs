//! Wire numbers in the customer's own pattern, and where each wire end goes (docs/user/wires.md, "Wire settings").

use ecad_electrical::wires::labels::Which;
use ecad_model::{PageId, WireId};
use serde_json::json;

use crate::common::{H, id};

fn wire(h: &mut H, y: f64, potential: Option<&str>) -> WireId {
    let ends = [(20.0, y), (120.0, y)];
    h.points_at(&ends);
    let w: WireId = id(&h.run("wire", json!({"points": [[20.0, y], [120.0, y]]})).unwrap(), "wire");
    if let Some(p) = potential {
        h.run("potential", json!({"wire": w.hex(), "value": p})).unwrap();
    }
    w
}

fn number(h: &mut H, w: WireId) -> Option<String> {
    h.doc().wires()[&w].number_text().map(str::to_string)
}

#[test]
fn a_project_numbers_wires_by_its_own_pattern_and_keeps_the_fixed_ones() {
    let mut h = H::new(0x1e_a0);
    let set = |h: &mut H, v: &str| h.run("setdefault", json!({"key": "wiring.number_pattern", "value": v}));
    // No count, a count not at the end, one that a page number or a digit runs into, a field there is not.
    for bad in ["{potential}", "{n}-{page}", "{page}{n}", "W1{n}", "{colour}-{n}", "{page-{n}"] {
        assert!(set(&mut h, bad).is_err(), "{bad}");
    }
    let [a, b, none, fixed] = [(20.0, Some("24V")), (40.0, Some("24V")), (60.0, None), (80.0, Some("24V"))].map(|(y, p)| wire(&mut h, y, p));
    h.run("wirenumber", json!({"wire": fixed.hex(), "value": "CUST-9"})).unwrap();
    set(&mut h, "{potential}/{page}-{n}").unwrap();
    h.run("renumberwires", json!({"scope": "all"})).unwrap();
    let page = ecad_model::document::book::page_number(&h.doc(), h.first_page());
    let mut got = [a, b].map(|w| number(&mut h, w).unwrap());
    got.sort();
    assert_eq!(got, [format!("24V/{page}-01"), format!("24V/{page}-02")]);
    // No potential: the mark after it goes too.
    assert_eq!(number(&mut h, none), Some(format!("{page}-01")));
    assert_eq!(number(&mut h, fixed).as_deref(), Some("CUST-9"));
    // A scheme chosen is used from then on.
    let settings = h.run("wiresettings", json!({"scheme": "potential"})).unwrap();
    assert!(settings.get("number_pattern").is_none(), "{settings}");
    h.run("renumberwires", json!({"scope": "all"})).unwrap();
    assert!(number(&mut h, a).unwrap().starts_with("24V-"));
}

#[test]
fn each_wire_end_shows_where_the_wire_goes_once_the_project_asks() {
    let mut h = H::new(0x1e_a1);
    let ends = [[20.0, 100.0], [120.0, 100.0]];
    for (at, tag) in ends.iter().zip(["-X1", "-X2"]) {
        h.run("place", json!({"symbol": "terminal_block", "at": at, "tag": tag})).unwrap();
    }
    h.run("wire", json!({"points": ends})).unwrap();
    // A wire too short for both shows neither: they would run together.
    for (x, tag) in [(20.0, "-X3"), (30.0, "-X4")] {
        h.run("place", json!({"symbol": "terminal_block", "at": [x, 50.0], "tag": tag})).unwrap();
    }
    h.run("wire", json!({"points": [[20.0, 50.0], [30.0, 50.0]]})).unwrap();
    let page = h.first_page();
    let shown = |h: &mut H| -> Vec<(f64, String)> {
        let labels = ecad_engine::wires::draw::labels_on_page(&h.doc(), page);
        labels.into_iter().filter(|l| matches!(l.which, Which::End(_))).map(|l| (l.at.x, l.text)).collect()
    };
    assert!(shown(&mut h).is_empty());
    h.run("setdefault", json!({"key": "wiring.label_ends", "value": "yes"})).unwrap();
    let mut on = shown(&mut h);
    on.sort_by(|a, b| a.0.total_cmp(&b.0));
    // At the left end the right one's name, and the other way round.
    assert_eq!(on.len(), 2, "{on:?}");
    assert!(on[0].1.starts_with("-X02:") && on[1].1.starts_with("-X01:"), "{on:?}");
}

/// A wire that goes on through an arrow names the device on the other page, and follows its tag.
#[test]
fn a_wire_end_names_the_device_on_the_other_page_and_follows_its_tag() {
    let mut h = H::new(0x1e_a2);
    let half = |h: &mut H, tag: &str| {
        h.run("place", json!({"symbol": "terminal_block", "at": [20, 100], "tag": tag})).unwrap();
        h.run("place", json!({"symbol": "continuation", "at": [120, 100], "name": "24V"})).unwrap();
        h.run("wire", json!({"points": [[20, 100], [120, 100]]})).unwrap();
    };
    let first = h.first_page();
    half(&mut h, "-X1");
    let second: PageId = id(&h.run("newpage", json!({"title": "Second"})).unwrap(), "page");
    h.activate(second);
    half(&mut h, "-X2");
    h.run("setdefault", json!({"key": "wiring.label_ends", "value": "yes"})).unwrap();
    let drawn = |h: &mut H, tag: &str| {
        h.p(|_| ());
        h.s.doc().unwrap().model.iter().any(|e| matches!(&e.kind, ecad_canvas::doc::EntityKind::Text(t) if t.value.starts_with(tag)))
    };
    h.activate(first);
    assert!(drawn(&mut h, "-X02:"));
    // Renamed from a list, with the first page still shown.
    h.run("setprop", json!({"device": "-X2", "key": "tag", "value": "-X7"})).unwrap();
    assert!(drawn(&mut h, "-X07:") && !drawn(&mut h, "-X02:"));
}
