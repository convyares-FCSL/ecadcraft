//! A busbar (docs/user/wires.md, "Busbars"): a comb busbar over a row of breakers is drawn as runs between their
//! terminals. The runs are one bought part with a tag, not wires to cut: no wire numbers, listed by their busbar in
//! the wire list, one BOM line; turned back into wires they are numbered again.

use crate::cables::drawn::strokes;
use crate::common::{H, id};
use ecad_model::{DeviceId, DeviceType, RouteId, WireId};
use serde_json::{Value, json};

/// A supply terminal feeding the first of three breakers, and the two runs over their top terminals; the runs'
/// wires.
fn comb(h: &mut H) -> [WireId; 2] {
    h.run("place", json!({"symbol": "terminal_block", "at": [100, 260]})).unwrap();
    for x in [100, 115, 130] {
        h.run("place", json!({"symbol": "mcb1", "at": [x, 200]})).unwrap();
    }
    h.run("wire", json!({"points": [[100, 260], [100, 210]], "potential": "L1"})).unwrap();
    let run = |h: &mut H, a: i32, b: i32| -> WireId { id(&h.run("wire", json!({"points": [[a, 210], [b, 210]], "join": false})).unwrap(), "wire") };
    [run(h, 100, 115), run(h, 115, 130)]
}

fn number(h: &mut H, w: WireId) -> Option<String> {
    ecad_model::connectivity::wiring::wire_number(&h.doc(), w)
}

fn rows_of(v: &Value, key: &str, value: &str) -> usize {
    v["rows"].as_array().map_or(0, |r| r.iter().filter(|r| r[key].as_str() == Some(value)).count())
}

fn not_drawn(h: &mut H) -> usize {
    h.run("checks", json!({"kinds": ["busbar-not-drawn"], "limit": 10})).unwrap()["checks"].as_array().map_or(0, Vec::len)
}

#[test]
fn a_comb_busbar_is_one_part_with_a_tag_and_no_wires_to_cut() {
    let mut h = H::numbered(7401);
    let runs = comb(&mut h);
    assert!(runs.iter().all(|w| number(&mut h, *w).is_some()), "drawn as wires, they are numbered");
    let v = h.run("busbar", json!({"wires": runs.map(|w| w.hex())})).unwrap();
    let bar: DeviceId = id(&v, "device");
    let tag = v["tag"].as_str().unwrap().to_string();
    assert!(tag.starts_with("-WB") && v["created"] == json!(true), "{v}");
    assert!(matches!(h.doc().devices()[&bar].device_type, DeviceType::Busbar(_)));
    for w in runs {
        assert_eq!(h.doc().wires()[&w].busbar, Some(bar));
        assert_eq!(number(&mut h, w), None, "a busbar run has no wire number");
    }
    let list = h.run("wirelist", json!({})).unwrap();
    let busbar_rows: Vec<&Value> =
        list["rows"].as_array().unwrap().iter().filter(|r| r["cable"].as_str() == Some(&format!("Busbar {tag}"))).collect();
    assert_eq!(busbar_rows.len(), 2, "both runs listed by their busbar: {list}");
    let asked = |r: &Value| {
        r["flags"].as_array().is_some_and(|f| f.iter().any(|x| ["wire_number", "cross_section", "colour"].contains(&x.as_str().unwrap_or(""))))
    };
    assert!(
        busbar_rows.iter().all(|r| r["wire_number"].as_str().is_none_or(str::is_empty) && !asked(r)),
        "no number, size or colour asked: {busbar_rows:?}"
    );
    h.run("partset", json!({"device": bar.hex(), "manufacturer": "Maker", "manufacturer_part_no": "COMB-1P-12"})).unwrap();
    let bom = h.run("bom", json!({})).unwrap();
    assert_eq!(rows_of(&bom, "manufacturer_part_no", "COMB-1P-12"), 1, "one BOM line: {bom}");
    assert_eq!(not_drawn(&mut h), 0);

    // Back to wires: numbered again, and the busbar left without runs is listed.
    let v = h.run("busbar", json!({"wires": runs.map(|w| w.hex()), "device": null})).unwrap();
    assert_eq!(v["changed"], json!(2), "{v}");
    assert!(runs.iter().all(|w| number(&mut h, *w).is_some()), "wires again, they are numbered");
    assert_eq!(not_drawn(&mut h), 1, "a busbar with no runs is in Checks");
    // Joined to the existing busbar again: no new tag.
    let v = h.run("busbar", json!({"wires": [runs[0].hex()], "device": bar.hex()})).unwrap();
    assert_eq!((v["created"].clone(), v["tag"].as_str()), (json!(false), Some(tag.as_str())));
    assert_eq!(not_drawn(&mut h), 0);
}

#[test]
fn a_busbar_joins_only_a_busbar_and_takes_its_own_prefix() {
    let mut h = H::new(7402);
    let runs = comb(&mut h);
    let mcb: DeviceId = id(&h.run("place", json!({"symbol": "mcb1", "at": [200, 200]})).unwrap(), "device");
    let r = h.run("busbar", json!({"wires": [runs[0].hex()], "device": mcb.hex()}));
    assert!(r.as_ref().is_err_and(|e| e.to_string().contains("not a busbar")), "{r:?}");
    assert!(h.doc().wires()[&runs[0]].busbar.is_none(), "nothing written");
    h.run("tagsettings", json!({"prefixes": {"busbar": "WS"}})).unwrap();
    let v = h.run("busbar", json!({"wires": [runs[1].hex()]})).unwrap();
    assert!(v["tag"].as_str().is_some_and(|t| t.starts_with("-WS")), "{v}");
    let r = h.run("busbar", json!({"wires": [runs[0].hex()], "device": v["device"], "tag": "-WB9"}));
    assert!(r.is_err(), "a tag is for a new busbar only");
}

/// The line type and weight each of `lines` is drawn with on the page in the window.
fn looks(h: &mut H, lines: &[RouteId]) -> Vec<(String, String)> {
    let doc = h.doc();
    let mut handle = |r: &RouteId| h.handle_of(doc.routes()[r].page, ecad_electrical::wires::routes::route_item(&doc, *r).unwrap().1);
    let handles: Vec<_> = lines.iter().map(&mut handle).collect();
    let d = h.s.doc().unwrap();
    let of = |handle| d.model.iter().find(|e| e.handle == handle).unwrap();
    handles.into_iter().map(|x| (of(x).common.linetype.clone(), format!("{:?}", of(x).common.lineweight))).collect()
}

/// docs/user/wires.md, "Busbars": the wire from the third breaker goes along a stretch of the line between the first two.
#[test]
fn a_line_that_a_busbar_shares_with_a_wire_is_drawn_as_the_busbar() {
    let mut h = H::numbered(7403);
    for (x, y) in [(100, 260), (100, 200), (160, 200), (145, 120)] {
        let symbol = if y == 260 { "terminal_block" } else { "mcb1" };
        h.run("place", json!({"symbol": symbol, "at": [x, y]})).unwrap();
    }
    h.run("wire", json!({"points": [[100, 260], [100, 210]], "potential": "L1"})).unwrap();
    let across: WireId = id(&h.run("wire", json!({"points": [[100, 210], [160, 210]]})).unwrap(), "wire");
    h.run("wire", json!({"points": [[145, 130], [145, 210]]})).unwrap();
    let doc = h.doc();
    let landed = *doc.routes().iter().find(|(_, r)| r.ends.iter().any(|e| e.route().is_some())).unwrap().0;
    let lands = |w: &WireId| doc.wires()[w].ends.iter().any(|t| doc.routes()[&landed].points_landed().any(|p| p == *t));
    let third = *doc.wires().keys().find(|w| lands(w)).unwrap();
    let shared = doc.routes()[&landed].ends.iter().find_map(|e| e.route()).unwrap();
    let feed = *doc.routes().keys().find(|r| ![landed, shared].contains(r)).unwrap();
    assert_eq!(ecad_electrical::wires::routes::wire_of_route(&doc, shared), Some(across), "the line stands for the wire across");
    let lines = [shared, landed, feed];
    let plain = looks(&mut h, &lines);
    let bar = ecad_model::palette::wire::BUSBAR_LINETYPE;
    let page = doc.routes()[&shared].page;
    let in_one = strokes(&mut h, page);
    assert!(plain.iter().all(|(line, _)| line != bar));

    h.run("busbar", json!({"wires": [third.hex()]})).unwrap();
    let now = looks(&mut h, &lines);
    assert_eq!([now[0].0.as_str(), now[1].0.as_str()], [bar, bar], "the shared line and its own");
    assert_eq!(now[0], now[1], "as heavy");
    assert_eq!(now[2], plain[2], "a line no busbar runs along stays a wire");
    let (printed, _) = ecad_engine::export::printbook::build_pending(&h.doc(), &[page], &Default::default(), 0.01, None, false).unwrap();
    assert_eq!(printed.model.iter().filter(|e| e.common.linetype == bar).count(), 2, "printed as on screen");
    assert!(strokes(&mut h, page) > in_one, "in dashes in the PDF");

    h.run("busbar", json!({"wires": [third.hex()], "device": null})).unwrap();
    assert_eq!(looks(&mut h, &lines), plain);
    h.check();
}
