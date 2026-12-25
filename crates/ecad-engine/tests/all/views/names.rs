//! A Checks row names things as they are called now: whatever is given another name, the kept list reads as one built
//! afresh, the rows about something else that name it too.

use ecad_model::DeviceId;
use serde_json::{Value, json};

use crate::common::H;

/// A project whose things are given other names, and the rows that did not follow.
struct Names {
    h: H,
    known: Vec<String>,
    faults: Vec<String>,
}

impl Names {
    fn run(&mut self, command: &str, params: Value) -> Value {
        self.h.run(command, params.clone()).unwrap_or_else(|e| panic!("{command} {params}: {e}"))
    }

    /// Gives something another name, and notes the rows that are not as built since.
    fn rename(&mut self, command: &str, params: Value) {
        self.run(command, params.clone());
        let odd = self.odd();
        self.faults.extend(odd.iter().filter(|o| !self.known.contains(o)).map(|o| format!("{command} {params}: {o}")));
        self.known = odd;
    }

    /// The rows only one of the two lists has.
    fn odd(&mut self) -> Vec<String> {
        self.h.cfg(|p| {
            let doc = p.ledger.document().clone();
            let kept = p.checks().sorted(&doc);
            let built = ecad_engine::project::engine_views().checks(&doc, p.tolerance).sorted(&doc);
            let only = |a: &[ecad_electrical::checks::Check], b: &[ecad_electrical::checks::Check], who: &str| {
                a.iter().filter(|c| !b.contains(c)).map(|c| format!("{who} {:?}: {}", c.kind, c.said.english())).collect::<Vec<_>>()
            };
            let mut out = only(&kept, &built, "kept");
            out.extend(only(&built, &kept, "built"));
            out
        })
    }

    fn place(&mut self, symbol: &str, at: [f64; 2], tag: &str) -> String {
        self.run("place", json!({"symbol": symbol, "at": at, "tag": tag}))["device"].as_str().unwrap_or_default().to_string()
    }
}

#[test]
fn a_row_names_things_as_they_are_called_now() {
    let mut n = Names { h: H::new(0x4A), known: Vec::new(), faults: Vec::new() };
    for code in ["+A1", "+A2", "+A1+B1"] {
        n.run("designationadd", json!({"aspect": "location", "code": code}));
    }
    for code in ["=F1", "=F2"] {
        n.run("designationadd", json!({"aspect": "function", "code": code}));
    }
    n.run("pageprops", json!({"location": "+A2", "function": "=F2"}));
    // A feeder with a rated wire and cable, a wire on the wrong potential and points left free.
    let q = n.place("mcb1", [50.0, 100.0], "-Q01");
    let k = n.place("power3", [50.0, 50.0], "-K01");
    n.place("terminal_block", [50.0, 0.0], "-X01");
    n.place("terminal_block", [150.0, 0.0], "-X02");
    let m = n.place("motor3", [250.0, 100.0], "-M01");
    let coil = n.place("coil", [300.0, 50.0], "-K02");
    n.run("setprop", json!({"device": q, "key": "rating", "value": "C20"}));
    n.run("wire", json!({"points": [[50, 95], [50, 55]]}));
    let l2 = n.run("wire", json!({"points": [[50, 45], [50, 0]]}))["wire"].clone();
    n.run("potential", json!({"wire": l2, "value": "L2"}));
    let core = n.run("wire", json!({"points": [[50, 0], [150, 0]]}))["wire"].clone();
    let cable = n.run("cableslash", json!({"from": [100, -5], "to": [100, 5], "tag": "-W01"}))["cable"].clone();
    n.run("setstyle", json!({"catalogue": "wire", "id": "l2", "fields": {"rated_current": "10", "rated_at": "30", "max_temperature": "70"}}));
    let style =
        n.run("setstyle", json!({"catalogue": "wire", "new": true, "name": "Blue wire", "fields": {"manufacturer_part_no": "WIRE-1"}}))["id"].clone();
    n.run("wiretype", json!({"wire": core, "value": "Blue wire"}));
    // A core on a line landed at one end.
    n.run("place", json!({"symbol": "terminal_block", "at": [450, 0], "tag": "-X05"}));
    n.run("wire", json!({"points": [[450, 0], [500, 0]]}));
    n.run("cableslash", json!({"from": [480, -5], "to": [480, 5], "tag": "-W02"}));
    // A node with a slot in a node, a connector, a contactor's sub-part that is asked for a rating.
    let node = n.run("plcadd", json!({"symbol": "plccpu"}))["device"].clone();
    n.run("plcadd", json!({"symbol": "plcdi", "node": node}));
    n.run("place", json!({"symbol": "plcdi", "at": [350, 100]}));
    n.run("connector", json!({"halves": "both", "family": "plain", "pins": 2, "layout": "row", "at": [100, 200]}));
    n.run("enclosure", json!({"location": "+A2"}));
    n.run("rail", json!({"location": "+A2", "from": [20, 600], "length": 400}));
    n.run("locationbox", json!({"location": "+A1", "corners": [[280, 30], [320, 70]]}));
    n.run("setlocation", json!({"device": m, "value": "+A1+B1"}));
    n.run("setprop", json!({"device": m, "key": "function", "value": "=F1"}));
    n.run("setlocation", json!({"device": coil, "value": "+A1"}));
    let sub = n.place("mcb1", [400.0, 100.0], "-Q09");
    n.run("subpart", json!({"device": sub, "of": k, "name": "S12"}));
    n.run("wire", json!({"points": [[400, 95], [400, 60]]}));
    n.run("cableslash", json!({"from": [395, 75], "to": [405, 75], "tag": "-W03"}));
    // And a part inside that sub-part.
    let inner = n.place("mcb1", [600.0, 100.0], "-Q08");
    n.run("subpart", json!({"device": inner, "of": sub, "name": "T1"}));
    n.run("wire", json!({"points": [[600, 95], [600, 60]]}));
    n.run("cableslash", json!({"from": [595, 75], "to": [605, 75], "tag": "-W04"}));
    assert_eq!(n.odd(), Vec::<String>::new());
    let says = n.h.cfg(|p| p.checks().rows().map(|c| c.said.english()).collect::<Vec<_>>());
    assert!(says.iter().any(|s| s == "-W02 core 1 is landed at -X05:1 only."), "{says:#?}");
    assert!(says.iter().any(|s| s == "-W03 core 1 is landed at -K01 S12:2 only."), "{says:#?}");
    assert!(says.iter().any(|s| s == "-W04 core 1 is landed at -K01 S12 T1:2 only."), "{says:#?}");

    for (aspect, code, to) in
        [("location", "+A2", "+Z2"), ("location", "+A1", "+Z1"), ("location", "+Z1+B1", "+Q"), ("function", "=F2", "=G2"), ("function", "=F1", "=G1")]
    {
        n.rename("designationedit", json!({"aspect": aspect, "code": code, "to": to}));
    }
    let devices: Vec<DeviceId> = n.h.doc().devices().iter().filter(|(_, d)| d.part_of.is_none()).map(|(c, _)| *c).collect();
    for (i, c) in devices.iter().enumerate() {
        n.rename("setprop", json!({"device": c.hex(), "key": "tag", "value": format!("-Y{}", 70 + i)}));
    }
    n.rename("setprop", json!({"cable": cable, "key": "tag", "value": "-WW7"}));
    n.rename("subpart", json!({"device": sub, "of": k, "name": "S13"}));
    n.rename("wirenumber", json!({"wire": core, "value": "907"}));
    n.rename("potential", json!({"wire": l2, "value": "L7"}));
    n.rename("setstyle", json!({"catalogue": "wire", "id": style, "rename": "Second phase"}));
    n.rename("pageprops", json!({"number": "77"}));
    for (key, value) in [("tags.sub.separator", "/"), ("plc.slot.tag", "slot"), ("plc.slot.name", "Kx{slot_number}")] {
        n.rename("setdefault", json!({"key": key, "value": value}));
    }
    n.rename("setprop", json!({"device": node, "key": "tag", "value": "-N55"}));
    assert!(n.faults.is_empty(), "{:#?}", n.faults);
}
