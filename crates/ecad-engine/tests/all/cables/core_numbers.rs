//! docs/user/wires.md, "Wire numbers": whether a cable's core has a wire number is a setting of the project.

use ecad_model::WireId;
use serde_json::{Value, json};

use crate::common::{H, id};

/// Every place a number of core `w` is shown: the label on its line, the wire list, the cable's cores, its own as Properties
/// has it, what hovering it says and a rating's row. Kept and built afresh alike.
fn shown(h: &mut H, w: WireId, page: ecad_model::PageId) -> [Option<String>; 6] {
    let core = |v: &Value| v["cores"][0]["wire_number"].as_str().map(str::to_string);
    let cable = h.doc().cables_of(w)[0].hex();
    let cores = h.run("cablecores", json!({"cable": cable})).unwrap();
    h.cfg(|p| {
        let doc = p.ledger.document().clone();
        let built = ecad_electrical::reports::kept::ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK);
        let list = p.reports().wire(w).and_then(|r| r.wire_number.clone());
        assert_eq!(list, built.wire(w).and_then(|r| r.wire_number.clone()));
        let hover = format!("{:?}", ecad_electrical::wires::hover::wire_lines(&doc, Some(w), None, page));
        let rated = ecad_electrical::circuits::RatedSubject::Wire(w).words(&doc);
        [
            ecad_model::connectivity::wiring::wire_number(&doc, w),
            list,
            core(&cores),
            ecad_model::connectivity::wiring::own_number(&doc, w).map(str::to_string),
            hover.contains("HAND").then(|| "HAND".to_string()),
            rated.contains("HAND").then(|| "HAND".to_string()),
        ]
    })
}

#[test]
fn a_core_has_a_wire_number_only_while_the_project_numbers_cores() {
    for by in ["net", "conductor"] {
        let mut h = H::new(0x33_0102);
        for (x, tag) in [(0, "-X01"), (120, "-X02")] {
            h.run("place", json!({"symbol": "terminal_block", "at": [x, 0], "tag": tag})).unwrap();
        }
        let page = *h.doc().pages().keys().next().unwrap();
        h.run("setdefault", json!({"key": "wiring.number_cores", "value": "yes"})).unwrap();
        h.run("wiresettings", json!({"number_by": by})).unwrap();
        let w: WireId = id(&h.run("wire", json!({"points": [[0, 0], [120, 0]]})).unwrap(), "wire");
        h.run("cableslash", json!({"from": [60, -5], "to": [60, 5], "tag": "-W01"})).unwrap();
        h.run("wirenumber", json!({"wire": w.hex(), "value": "HAND"})).unwrap();
        let hand = || Some("HAND".to_string());
        assert_eq!(shown(&mut h, w, page), std::array::from_fn(|_| hand()), "{by}: on");
        h.checks_as_built("on");

        h.run("setdefault", json!({"key": "wiring.number_cores", "value": "no"})).unwrap();
        assert_eq!(shown(&mut h, w, page), [const { None }; 6], "{by}: off");
        h.run("renumberwires", json!({"scope": "all"})).unwrap();
        h.checks_as_built("off");
        assert_eq!(h.doc().wires()[&w].number_text(), Some("HAND"), "{by}: it stays stored");
        h.run("setdefault", json!({"key": "wiring.number_cores", "value": "yes"})).unwrap();
        assert_eq!(shown(&mut h, w, page), std::array::from_fn(|_| hand()), "{by}: on again");
        h.checks_as_built("on again");

        // The wire that goes on from the core has a number typed too: beside a core's that is not shown it is the only one.
        h.run("setdefault", json!({"key": "wiring.number_cores", "value": "no"})).unwrap();
        h.run("place", json!({"symbol": "terminal_block", "at": [240, 0], "tag": "-X03"})).unwrap();
        let on: WireId = id(&h.run("wire", json!({"points": [[120, 0], [240, 0]]})).unwrap(), "wire");
        h.run("wirenumber", json!({"wire": on.hex(), "value": "OWN"})).unwrap();
        assert_eq!(h.doc().wires()[&w].number_text(), Some("HAND"), "{by}");
        assert_eq!(shown(&mut h, w, page)[0], None, "{by}");
        let two = |h: &mut H, what: &str| {
            h.checks_as_built(what);
            h.run("checks", json!({"kinds": ["two-fixed"]})).unwrap()["checks"].as_array().unwrap().len()
        };
        assert_eq!(two(&mut h, "one shown"), 0, "{by}");
        h.run("setdefault", json!({"key": "wiring.number_cores", "value": "yes"})).unwrap();
        assert_eq!(two(&mut h, "both shown"), 1, "{by}");
    }
}
