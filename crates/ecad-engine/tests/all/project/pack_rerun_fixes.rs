//! The drawing-pack re-run's bugs, one test or more per bug, each from a generic
//! repro: project symbols, tags, contact tables, references and PLC slot drawing.

use ecad_model::{DeviceId, Document, PageId};
use serde_json::{Value, json};

use crate::common::{H, id};

/// A one-point earth symbol whose point has an empty label, prefix PE.
fn earth(h: &mut H) {
    h.run(
        "symbolnew",
        json!({
            "name": "Earth", "key": "e1",
            "graphics": [{"kind": "line", "a": [-3, 0], "b": [3, 0]}],
            "points": [{"key": "PE", "label": "", "at": [0, 0]}],
            "slots": [{"text": "tag", "at": [4, 0]}],
            "defaults": {"prefix": "PE"},
        }),
    )
    .unwrap();
}

fn placed(h: &mut H, params: Value) -> DeviceId {
    id(&h.run("place", params).unwrap(), "device")
}

fn tag(d: &Document, c: DeviceId) -> String {
    d.devices().get(&c).and_then(|x| x.tag_shown()).unwrap_or_default()
}

/// Every text value derived on `page`, shown or not.
fn page_texts(h: &mut H, page: PageId) -> Vec<String> {
    let d = h.doc();
    ecad_engine::devices::draw::all_texts_on_page(&d, page).into_iter().map(|t| t.text.value).collect()
}

fn is_hex_id(s: &str) -> bool {
    s.len() == 32 && s.chars().all(|c| c.is_ascii_hexdigit())
}

// ---------------------------------------------------------------- bug 1

#[test]
fn bug_1_an_unlabelled_point_never_prints_its_id_after_a_merge() {
    let mut h = H::new(9101);
    let page = h.first_page();
    earth(&mut h);
    let a = placed(&mut h, json!({"symbol": "e1", "at": [50, 50]}));
    let b = placed(&mut h, json!({"symbol": "e1", "at": [80, 50]}));
    let ta = tag(&h.doc(), a);
    h.run("setprop", json!({"device": b.hex(), "key": "tag", "value": ta, "merge": true})).unwrap();
    let d = h.doc();
    assert!(!d.devices().contains_key(&b), "the second earth merged into the first");
    for t in page_texts(&mut h, page) {
        assert!(!is_hex_id(&t), "a text prints a 32-digit ID: {t}");
    }
    // Both points are unlabelled, with two different names: the moved one is renamed, never the
    // same name twice on one device.
    let mut terms: Vec<_> = d.connection_points_of(a).map(|(_, t)| (t.key.as_ref().map(ToString::to_string), t.label.clone())).collect();
    terms.sort();
    assert_eq!(terms, [(Some("PE".to_string()), None), (Some("PE2".to_string()), None)]);
    // A labelled point whose label the device already has is still refused.
    let mut h = H::new(9106);
    h.run(
        "symbolnew",
        json!({
            "name": "Earth", "key": "e2",
            "graphics": [{"kind": "line", "a": [-3, 0], "b": [3, 0]}],
            "points": [{"key": "PE", "label": "PE", "at": [0, 0]}],
            "slots": [{"text": "tag", "at": [4, 0]}],
            "defaults": {"prefix": "PE"},
        }),
    )
    .unwrap();
    let a = placed(&mut h, json!({"symbol": "e2", "at": [50, 50]}));
    let b = placed(&mut h, json!({"symbol": "e2", "at": [80, 50]}));
    let ta = tag(&h.doc(), a);
    let e = h.run("setprop", json!({"device": b.hex(), "key": "tag", "value": ta, "merge": true})).unwrap_err();
    assert!(e.contains("already has connection point PE"), "{e}");
}

// ---------------------------------------------------------------- bug 2

#[test]
fn bug_2_place_names_a_new_project_symbol_device_by_its_typed_tag() {
    let mut h = H::new(9102);
    h.run(
        "symbolnew",
        json!({
            "name": "Sensor", "key": "s1",
            "graphics": [{"kind": "line", "a": [-3, 0], "b": [3, 0]}],
            "points": [{"key": "1", "at": [-5, 0]}, {"key": "2", "at": [5, 0]}],
            "slots": [{"text": "tag", "at": [0, 4]}],
            "defaults": {"prefix": "B"},
        }),
    )
    .unwrap();
    let a = placed(&mut h, json!({"symbol": "s1", "at": [100, 100], "tag": "B07"}));
    assert_eq!(tag(&h.doc(), a), "-B07");
    // Without a tag: the next free number, as before.
    let b = placed(&mut h, json!({"symbol": "s1", "at": [120, 100]}));
    assert_ne!(tag(&h.doc(), b), "-B07");
    // A tag a device holds is that device, as for built-in symbols: this symbol joins it as an
    // additional main symbol, showing its points 1 and 2 again (no new points).
    let before = h.doc().connection_points_of(a).count();
    let r = h.run("place", json!({"symbol": "s1", "at": [140, 100], "tag": "b7"})).unwrap();
    assert_eq!((id::<DeviceId>(&r, "device"), r["additional"].as_bool()), (a, Some(true)));
    assert_eq!(h.doc().connection_points_of(a).count(), before);
    // `tag` and `device` together are refused.
    assert!(h.run("place", json!({"symbol": "s1", "at": [160, 100], "tag": "B9", "device": a.hex()})).is_err());
}

/// A pin on the edge of a box body is labelled outside the box, not over its contents; a pin at the end of a lead (the
/// coil) keeps its label along the lead.
#[test]
fn a_pin_on_a_boxs_edge_is_labelled_outside_the_box() {
    use ecad_electrical::devices::texts::TextOf;
    let mut h = H::new(9107);
    let page = h.first_page();
    h.run(
        "symbolnew",
        json!({
            "name": "Box", "key": "bx",
            "graphics": [{"kind": "polyline", "vertices": [[-5, -5], [5, -5], [5, 5], [-5, 5]], "closed": true}],
            "points": [{"key": "T", "label": "14", "at": [0, 5]}, {"key": "B", "label": "6", "at": [0, -5]}],
            "slots": [{"text": "tag", "at": [-6, 4]}],
            "defaults": {"prefix": "M"},
        }),
    )
    .unwrap();
    placed(&mut h, json!({"symbol": "bx", "at": [100, 100], "tag": "M1"}));
    let d = h.doc();
    let labels: Vec<(String, f64)> = ecad_engine::devices::draw::all_texts_on_page(&d, page)
        .into_iter()
        .filter(|t| matches!(t.text.of, TextOf::ConnectionPoint(_)))
        .map(|t| (t.text.value, t.text.at.y))
        .collect();
    let y = |v: &str| labels.iter().find(|l| l.0 == v).map(|l| l.1).unwrap_or(f64::NAN);
    assert!(y("14") > 105.0, "the top pin's label is above the box: {labels:?}");
    assert!(y("6") < 95.0, "the bottom pin's label is below the box: {labels:?}");
}

// ---------------------------------------------------------------- bug 3

#[test]
fn bug_3_a_located_tag_keeps_a_separator_with_the_tag_dash_off() {
    for dash in [false, true] {
        let mut h = H::new(9103);
        let page = h.first_page();
        h.run("projectprops", json!({"tag_dash": dash})).unwrap();
        h.run("setdefault", json!({"key": "text.tag.form", "level": "project", "value": "full"})).unwrap();
        let k = placed(&mut h, json!({"symbol": "coil", "at": [100, 100]}));
        h.run("setprop", json!({"device": k.hex(), "key": "location", "value": "X1"})).unwrap();
        let bare = tag(&h.doc(), k);
        let bare = bare.trim_start_matches('-');
        let texts = page_texts(&mut h, page);
        assert!(texts.contains(&format!("+X1-{bare}")), "dash {dash}: {texts:?}");
        assert!(!texts.contains(&format!("+X1{bare}")), "dash {dash}: {texts:?}");
    }
    assert_eq!(ecad_electrical::locations::located_tag("+X1", "K01"), "+X1-K01");
    assert_eq!(ecad_electrical::locations::located_tag("+X1", "-K01"), "+X1-K01");
    assert_eq!(ecad_electrical::locations::located_tag("+X1", "=PWR"), "+X1=PWR");
}

// ---------------------------------------------------------------- where contact tables stand

/// Each contact table's box on `page` (its lines and text anchors), by head.
fn table_boxes(h: &mut H, page: PageId) -> Vec<(ecad_model::Pt, ecad_model::Pt)> {
    use ecad_electrical::references::devices::table::Shape;
    use std::collections::BTreeMap;
    let parts = h.p(|p| ecad_engine::references::draw::devices::parts_on_page(p.ledger.document(), page));
    let mut boxes: BTreeMap<_, (ecad_model::Pt, ecad_model::Pt)> = BTreeMap::new();
    for part in parts.iter().filter(|p| parts.iter().any(|q| q.rep == p.rep && q.bar)) {
        let pts = match &part.shape {
            Shape::Line(a, b) => vec![*a, *b],
            Shape::Text { at, .. } => vec![*at],
        };
        for q in pts {
            let e = boxes.entry(part.rep).or_insert((q, q));
            e.0 = ecad_model::Pt::new(e.0.x.min(q.x), e.0.y.min(q.y));
            e.1 = ecad_model::Pt::new(e.1.x.max(q.x), e.1.y.max(q.y));
        }
    }
    boxes.into_values().collect()
}

/// The drawn places of a table's heading: its title's top, its middle across, and its device's coil.
fn heading(h: &mut H, c: DeviceId) -> (f64, f64) {
    use ecad_electrical::references::devices::{classify, places::Places};
    let doc = h.doc();
    let t = ecad_engine::references::draw::devices::table(&doc, &mut Places::new(&doc), &classify::device(&doc, c)).expect("a table");
    let b = ecad_electrical::references::devices::table::table_box(&doc, t.head, t.top, &t.rows, &ecad_engine::styles::draw::LOOK);
    (t.top.x, b.1.y)
}

/// A symbol's insertion point and its lowest connection point.
fn stands(h: &mut H, c: DeviceId) -> (f64, f64) {
    let doc = h.doc();
    let head = ecad_electrical::references::devices::classify::device(&doc, c).head.unwrap();
    let r = &doc.representations()[&head];
    let x = ecad_electrical::references::devices::classify::anchor(&doc, r).unwrap().x;
    let low = ecad_electrical::references::devices::classify::connection_point_points(&doc, c, r).iter().map(|p| p.1.y).fold(f64::INFINITY, f64::min);
    (x, low)
}

/// Every contact table's heading starts at the project's distance under its head's lowest connection point, in line with
/// it: with others close beside it, with a wire that runs on below, with a symbol under it, and under a breaker.
#[test]
fn a_contact_table_always_stands_at_the_same_distance_under_its_head() {
    let mut h = H::new(9104);
    let page = h.first_page();
    let mut heads: Vec<DeviceId> = [100.0, 115.0, 130.0].iter().map(|x| placed(&mut h, json!({"symbol": "coil", "at": [x, 150.0]}))).collect();
    heads.push(placed(&mut h, json!({"symbol": "mcb1", "at": [200.0, 150.0]})));
    for (i, k) in heads.iter().enumerate() {
        h.run("place", json!({"symbol": "nc", "at": [60.0 + 40.0 * i as f64, 250.0], "device": k.hex()})).unwrap();
    }
    let all = |h: &mut H, gap: f64, when: &str| {
        for k in &heads {
            let ((x, low), (at, top)) = (stands(h, *k), heading(h, *k));
            assert!((at - x).abs() < 1e-9 && (low - top - gap).abs() < 1e-9, "{when}: {top} under {low}, {at} beside {x}");
        }
    };
    all(&mut h, 10.0, "close together");
    // The 0 V wire just under the coils, a wire that runs on down, and a symbol where the table is.
    h.run("wire", json!({"points": [[100, 135], [200, 135]]})).unwrap();
    h.run("wire", json!({"points": [[115, 135], [115, 80]]})).unwrap();
    placed(&mut h, json!({"symbol": "coil", "at": [130.0, 125.0]}));
    all(&mut h, 10.0, "with a drawing under them");
    h.run("setdefault", json!({"key": "print.contact_table_gap", "level": "project", "value": "15"})).unwrap();
    all(&mut h, 15.0, "at the project's distance");
    // Placed by hand, a table stays there whatever the distance.
    h.run("mirrormove", json!({"device": heads[0].hex(), "at": [90, 60]})).unwrap();
    let put = heading(&mut h, heads[0]);
    h.run("setdefault", json!({"key": "print.contact_table_gap", "level": "project", "value": "20"})).unwrap();
    assert_eq!(heading(&mut h, heads[0]), put);
    assert_eq!(table_boxes(&mut h, page).len(), heads.len(), "none is dropped");
}

// ---------------------------------------------------------------- bug 11

#[test]
fn bug_11_four_pole_power_contacts_show_their_coil_like_no_and_nc() {
    use ecad_electrical::references::devices::table::Shape;
    let mut h = H::new(9111);
    let p1 = h.first_page();
    let p2: PageId = id(&h.run("newpage", json!({"title": "Coils"})).unwrap(), "page");
    let k = placed(&mut h, json!({"symbol": "coil", "at": [100, 150]}));
    h.activate(p1);
    let power = h.run("place", json!({"symbol": "power4", "at": [100, 150], "device": k.hex()})).unwrap();
    let nc = h.run("place", json!({"symbol": "nc", "at": [200, 150], "device": k.hex()})).unwrap();
    let parts = h.p(|p| ecad_engine::references::draw::devices::parts_on_page(p.ledger.document(), p1));
    let text_of = |rep: ecad_model::RepresentationId| {
        parts.iter().find(|x| x.rep == rep).and_then(|x| match &x.shape {
            Shape::Text { value, .. } => Some(value.clone()),
            Shape::Line(..) => None,
        })
    };
    let nc_text = text_of(id(&nc, "representation")).expect("the NC shows its coil");
    assert_eq!(text_of(id(&power, "representation")).as_deref(), Some(nc_text.as_str()), "the power contacts show the same place");
    // The coil's table lists four power poles and the NC.
    let rows = h.p(|p| ecad_engine::references::draw::devices::contacts(p.ledger.document(), k)).unwrap();
    assert!(p2 != p1);
    assert_eq!(rows.rows.len(), 5, "{rows:?}");
}

// ---------------------------------------------------------------- PLC fences

/// Vertical wires at `xs` from y 250 down to 150.
fn wires(h: &mut H, xs: &[f64]) {
    for x in xs {
        h.wire_pp(&[(*x, 250.0), (*x, 150.0)]).unwrap();
    }
}

fn slot_of(v: &Value) -> DeviceId {
    id(v, "slot")
}

// ---------------------------------------------------------------- bug 5

#[test]
fn bug_5_a_slot_drawn_in_several_calls_has_one_frame() {
    let mut h = H::new(9105);
    let page = h.first_page();
    wires(&mut h, &[100.0, 120.0, 140.0, 160.0]);
    let v = h.run("plcchannels", json!({"plc_type": "DI", "first": 0, "from": [95, 200], "to": [125, 200]})).unwrap();
    let slot = slot_of(&v);
    h.run("plcchannels", json!({"slot": slot.hex(), "first": 3, "from": [155, 200], "to": [165, 200]})).unwrap();
    h.run("place", json!({"symbol": "chdi", "at": [140, 200], "device": slot.hex(), "channel": 2})).unwrap();
    let runs = h.p(|p| ecad_electrical::plc::draw::runs_of_slot(p.ledger.document(), slot, page));
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs.first().map(|r| (r.first, r.last)), Some((Some(0), Some(3))));
    // The placed cell's point is on the wire, on the line of the others.
    let d = h.doc();
    let ch2 =
        d.connection_points_of(slot).find(|(_, t)| t.key.as_ref().map(ToString::to_string).as_deref() == Some(".2.in")).map(|(t, _)| t).unwrap();
    let at = h.connection_point_pos(page, ch2);
    assert!((at.y - 200.0).abs() < 1e-6 && (at.x - 140.0).abs() < 1e-6, "{at:?}");
    assert!(!h.doc().ends_at(ch2).is_empty(), "channel 2 lands on its wire");
}

// ---------------------------------------------------------------- bug 7

/// Each drawn channel's address text on `page`, read with the kept PLC model as the page draws it.
fn addresses(h: &mut H, page: PageId) -> Vec<String> {
    let d = h.doc();
    h.cfg(|p| {
        let plc = p.reports().plc.clone();
        ecad_electrical::devices::texts::all_texts_measured(&d, page, Some(&plc), &ecad_engine::styles::draw::LOOK)
            .into_iter()
            .filter(|t| t.text.value.starts_with("IW"))
            .map(|t| t.text.value)
            .collect()
    })
}

#[test]
fn bug_7_raising_a_slots_channel_count_addresses_the_new_channels() {
    let mut h = H::new(9107);
    let page = h.first_page();
    crate::plc::contracts::placed(&mut h, "plccpu", 50.0, 400.0);
    let slot = crate::plc::contracts::placed(&mut h, "plcrtd", 100.0, 400.0);
    for i in 0..4 {
        let x = 60.0 + 40.0 * f64::from(i);
        h.run("place", json!({"symbol": "chrtd", "at": [x, 300.0], "device": slot.hex()})).unwrap();
    }
    assert_eq!(addresses(&mut h, page).len(), 4);
    h.run("setprop", json!({"device": slot.hex(), "key": "channels", "value": "8"})).unwrap();
    assert_eq!(crate::plc::contracts::prop(&mut h, slot, "plc.channels").as_deref(), Some("8"), "`channels` is the slot's count");
    assert_eq!(crate::plc::contracts::prop(&mut h, slot, "channels"), None, "no free property beside it");
    for i in 4..8 {
        let x = 60.0 + 40.0 * f64::from(i);
        h.run("place", json!({"symbol": "chrtd", "at": [x, 300.0], "device": slot.hex()})).unwrap();
    }
    let all = addresses(&mut h, page);
    assert_eq!(all.len(), 8, "every channel has its address: {all:?}");
    // A device that is not a slot has no channels: the key is refused and nothing is written.
    let k = placed(&mut h, json!({"symbol": "coil", "at": [100, 100]}));
    h.run("setprop", json!({"device": k.hex(), "key": "channels", "value": "x"})).unwrap_err();
    assert_eq!(crate::plc::contracts::prop(&mut h, k, "channels"), None);
    crate::plc::contracts::same_as_built(&mut h);
}

/// The key of the slot's point that wire `x` (vertical, through y 200) is attached to.
fn landed_on(h: &mut H, slot: DeviceId, page: PageId, x: f64) -> Vec<String> {
    let d = h.doc();
    d.connection_points_of(slot)
        .filter(|(t, _)| !d.ends_at(*t).is_empty())
        .filter(|(t, _)| (h.connection_point_pos(page, *t).x - x).abs() < 1e-6)
        .filter_map(|(_, term)| term.key.as_ref().map(ToString::to_string))
        .collect()
}

// ---------------------------------------------------------------- bug 6

#[test]
fn bug_6_a_multi_point_cell_spans_its_own_wires() {
    // (type, signal, wires, the point keys landed on each wire left to right)
    let cases: [(&str, &str, Vec<f64>, Vec<&str>); 3] = [
        ("AI", "4..20 mA", vec![100.0, 120.0, 140.0, 160.0], vec![".0.U+", ".0.U-", ".0.Uv", ".0.I+"]),
        ("AI", "Pt100", vec![100.0, 120.0, 140.0, 160.0], vec![".0.I+", ".0.S+", ".0.S-", ".0.I-"]),
        // Two channels: two groups, one cell width apart.
        (
            "AI",
            "0..10 V",
            vec![100.0, 120.0, 140.0, 160.0, 180.0, 200.0, 220.0, 240.0],
            vec![".0.U+", ".0.U-", ".0.Uv", ".0.I+", ".1.U+", ".1.U-", ".1.Uv", ".1.I+"],
        ),
    ];
    for (seed, (ty, signal, xs, want)) in (9160..).zip(cases) {
        let mut h = H::new(seed);
        let page = h.first_page();
        wires(&mut h, &xs);
        let last = xs.last().copied().unwrap_or(0.0);
        let v = h.run("plcchannels", json!({"plc_type": ty, "signal": signal, "from": [xs[0] - 3.0, 200.0], "to": [last + 3.0, 200.0]})).unwrap();
        let slot = slot_of(&v);
        let got: Vec<String> = xs.iter().flat_map(|x| landed_on(&mut h, slot, page, *x)).collect();
        assert_eq!(got, want, "{ty} {signal} over {xs:?}");
        h.check();
    }
    // Spaced as cells, not as points: one cell per wire, as before.
    let mut h = H::new(9169);
    wires(&mut h, &[100.0, 180.0]);
    let v = h.run("plcchannels", json!({"plc_type": "AI", "from": [95, 200], "to": [185, 200]})).unwrap();
    assert_eq!(v["channels"], json!([0, 1]));
    // Closer than a cell width, and not a cell's points: refused, saying both ways out.
    let mut h = H::new(9168);
    wires(&mut h, &[100.0, 140.0]);
    let e = h.run("plcchannels", json!({"plc_type": "AI", "from": [95, 200], "to": [145, 200]})).unwrap_err();
    assert!(e.contains("80 mm apart") && e.contains("4 wires 20 mm apart"), "{e}");
}

/// A thermocouple slot's channels have its signal's points (`+ -`): its cell takes two wires, and
/// an RTD cell does not join it.
#[test]
fn a_thermocouple_slot_lands_two_wires_per_channel() {
    let mut h = H::new(9170);
    let page = h.first_page();
    let v = h.run("place", json!({"symbol": "chtc", "at": [300, 100]})).unwrap();
    let slot: DeviceId = id(&v, "device");
    let xs = [100.0, 120.0, 140.0, 160.0];
    wires(&mut h, &xs);
    let v = h.run("plcchannels", json!({"slot": slot.hex(), "from": [97, 200], "to": [163, 200]})).unwrap();
    assert!(v["message"].as_str().is_some_and(|m| m.contains("channels 1\u{2013}2 on 4 wires")), "{v}");
    let got: Vec<String> = xs.iter().flat_map(|x| landed_on(&mut h, slot, page, *x)).collect();
    assert_eq!(got, [".1.+", ".1.-", ".2.+", ".2.-"]);
    let e = h.run("place", json!({"symbol": "chrtd", "at": [400, 100], "device": slot.hex()})).unwrap_err();
    assert!(e.contains("+ -") && e.contains("chtc"), "{e}");
    h.check();
}

// ---------------------------------------------------------------- bug 8

#[test]
fn bug_8_cells_on_wires_running_down_are_turned_with_their_frame_above() {
    let mut h = H::new(9108);
    let page = h.first_page();
    // Wires from y 230 down to 150; the fence just under their top.
    for x in [100.0, 120.0] {
        h.wire_pp(&[(x, 230.0), (x, 150.0)]).unwrap();
    }
    let v = h.run("plcchannels", json!({"plc_type": "DQ", "from": [95, 228], "to": [125, 228]})).unwrap();
    let slot = slot_of(&v);
    let runs = h.p(|p| ecad_electrical::plc::draw::runs_of_slot(p.ledger.document(), slot, page));
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert!(runs.iter().all(|r| r.dir > 0.0 && (r.top - 228.0).abs() < 1e-6), "the frame grows up from the points: {runs:?}");
    for x in [100.0, 120.0] {
        assert_eq!(landed_on(&mut h, slot, page, x).len(), 1, "wire {x} lands");
    }
    // Wires running up (sensors above): not turned, as before.
    let mut h = H::new(9109);
    let page = h.first_page();
    for x in [100.0, 120.0] {
        h.wire_pp(&[(x, 270.0), (x, 190.0)]).unwrap();
    }
    let v = h.run("plcchannels", json!({"plc_type": "DI", "from": [95, 192], "to": [125, 192]})).unwrap();
    let runs = h.p(|p| ecad_electrical::plc::draw::runs_of_slot(p.ledger.document(), slot_of(&v), page));
    assert!(runs.iter().all(|r| r.dir < 0.0), "{runs:?}");
}

// ---------------------------------------------------------------- bug 10

#[test]
fn bug_10_an_io_link_port_lands_c_by_default_and_point_chooses() {
    let mut h = H::new(9110);
    let page = h.first_page();
    wires(&mut h, &[100.0]);
    let v = h.run("plcchannels", json!({"plc_type": "IOL", "from": [94, 200], "to": [106, 200]})).unwrap();
    assert_eq!(landed_on(&mut h, slot_of(&v), page, 100.0), [".0.C"]);
    // `point` chooses.
    let mut h = H::new(9111);
    let page = h.first_page();
    wires(&mut h, &[100.0]);
    let v = h.run("plcchannels", json!({"plc_type": "IOL", "point": "us", "from": [94, 200], "to": [106, 200]})).unwrap();
    assert_eq!(landed_on(&mut h, slot_of(&v), page, 100.0), [".0.US"]);
    let mut h = H::new(9112);
    wires(&mut h, &[100.0]);
    let e = h.run("plcchannels", json!({"plc_type": "IOL", "point": "Q", "from": [94, 200], "to": [106, 200]})).unwrap_err();
    assert!(e.contains("C, RES, US, M"), "{e}");
}

// ---------------------------------------------------------------- jumper bar lines across levels

/// A row drawn as 4.2, 4.3, 5.2, 5.3, 5.1 of a three-level strip, joined by bars by pairs (4.2-4.3 and 5.2-5.3, 5.1-5.2
/// between levels of one position, 4.2-5.2 on level 2): every two terminals drawn side by side are joined, so one line
/// runs from the first to the last, and nothing sticks out past either end.
#[test]
fn a_row_joined_across_levels_and_positions_is_one_line_through_every_terminal() {
    let mut h = H::new(9120);
    let page = h.first_page();
    let row = [(100.0, "4", "2"), (120.0, "4", "3"), (140.0, "5", "2"), (160.0, "5", "3"), (180.0, "5", "1")];
    wires(&mut h, &row.map(|r| r.0));
    let mut strip: Option<DeviceId> = None;
    for (x, position, level) in row {
        let mut p = json!({"type": "x3", "level": level, "position": position, "from": [x - 5.0, 200], "to": [x + 5.0, 200]});
        if let Some(c) = strip {
            p["strip"] = json!(c.hex());
        }
        strip = Some(id(&h.run("terminalblocks", p).unwrap(), "strip"));
    }
    let strip = strip.expect("the strip");
    for positions in ["4.2-4.3", "5.2-5.3", "5.1-5.2", "4.2, 5.2"] {
        h.run("jumperbar", json!({"strip": strip.hex(), "positions": positions})).unwrap_or_else(|e| panic!("{positions}: {e}"));
    }
    let parts = h.p(|p| ecad_electrical::terminal_strips::jumper_bars::parts_on_page(p.ledger.document(), page));
    let (first, last) = (row[0].0, row[row.len() - 1].0);
    assert!(parts.iter().all(|p| (p.a.y - parts[0].a.y).abs() < 1e-6 && (p.b.y - p.a.y).abs() < 1e-6), "one row: {parts:?}");
    let mut spans: Vec<(f64, f64)> = parts.iter().map(|p| (p.a.x.min(p.b.x), p.a.x.max(p.b.x))).collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(spans.iter().all(|s| s.0 >= first - 1e-6 && s.1 <= last + 1e-6), "nothing past the row's ends: {parts:?}");
    let reach = spans.iter().fold(first, |end, s| if s.0 <= end + 1e-6 { end.max(s.1) } else { end });
    assert!(reach >= last - 1e-6, "one line from {first} to {last}, it stops at {reach}: {parts:?}");
}
