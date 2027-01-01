//! The link to a 3D program through `execute`: `panelexport` returns the panel exchange file as data and
//! records nothing, with writes on and off; its `path` is refused in every mode. The background drawing's commands take the
//! DXF as data, record one transaction by the agent each, and are refused with writes off.

use ecad_electrical::panel::exchange;
use ecad_mcp::{EcadMcp, Options};
use serde_json::{Value, json};

use crate::mcp_contracts::{Client, TempDir};

/// `+CP1` with an enclosure, a rail and one sized device on it; the device's id.
pub(super) fn build(c: &mut Client) -> String {
    let k = c.exec("place", json!({"symbol": "coil", "at": [100, 100]}));
    let k = k["device"].as_str().unwrap().to_string();
    c.exec("setprop", json!({"device": k, "key": "location", "value": "+CP1"}));
    c.exec("setprop", json!({"device": k, "key": "size", "value": "45x90x75"}));
    c.exec("setprop", json!({"device": k, "key": "mounting", "value": "rail"}));
    let page = c.exec("newpage", json!({"location": "+CP1"}));
    c.exec("rail", json!({"location": "+CP1", "from": [20, 600], "length": 500}));
    c.exec("placefootprint", json!({"device": k, "page": page["page"], "at": [100, 610]}));
    k
}

/// `panelexport {location: "+CP1"}` as data: the reply, checked; nothing recorded.
fn export_as_data(c: &mut Client, device: &str) -> Value {
    let before = c.log().len();
    let v = c.exec("panelexport", json!({"location": "+CP1"}));
    assert_eq!(c.log().len(), before, "panelexport records nothing: {v}");
    assert_eq!(v["path"], Value::Null, "{v}");
    let bytes = serde_json::to_vec(&v["exchange"]).unwrap();
    let x = exchange::read(&bytes).unwrap_or_else(|e| panic!("the reply's exchange reads: {e}"));
    assert_eq!(x.fingerprint.0, v["fingerprint"].as_str().unwrap());
    assert!(x.device(&format!("cmp-{device}")).is_some_and(|d| d.placement.is_some()), "{v}");
    assert_eq!((v["devices"].as_u64(), v["rails"].as_u64()), (Some(1), Some(1)), "{v}");
    v
}

fn path_refused(c: &mut Client, file: &str) {
    let before = c.log().len();
    let m = c.refused("execute", json!({"command": "panelexport", "params": {"location": "+CP1", "path": file}}));
    assert!(m.contains("names a file"), "{m}");
    assert_eq!(c.log().len(), before);
    assert!(!std::path::Path::new(file).exists(), "no file written");
}

#[test]
fn panelexport_returns_the_exchange_as_data_with_writes_on_and_off_and_refuses_a_path() {
    let dir = TempDir::new("solidlink export");
    let path = dir.file("panel.ecadproj");
    let out = dir.file("+CP1.panel.json");
    let (device, first) = {
        let mut c = Client::new(EcadMcp::create(&path, Options { write: true, ..Options::default() }).unwrap());
        let k = build(&mut c);
        let v = export_as_data(&mut c, &k);
        assert_eq!(export_as_data(&mut c, &k)["fingerprint"], v["fingerprint"], "unchanged: the same fingerprint");
        path_refused(&mut c, &out);
        assert_eq!(c.ok("save", json!({}))["saved"], json!(true));
        (k, v)
    };
    let (s, _) = EcadMcp::open(&path, Options::default()).unwrap();
    let mut r = Client::new(s);
    let v = export_as_data(&mut r, &device);
    assert_eq!(v["fingerprint"], first["fingerprint"], "reopened with writes off: the same file");
    path_refused(&mut r, &out);
    let m = r.refused("execute", json!({"command": "panelexport", "params": {"location": "+CP9"}}));
    assert!(m.contains("+CP9 is not in the project's location list"), "{m}");
}

/// A small DXF: a 200 × 100 frame on `VISIBLE` and one hidden line.
fn dxf() -> String {
    let line = |l: &str, a: (f64, f64), b: (f64, f64)| format!("0\nLINE\n8\n{l}\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n", a.0, a.1, b.0, b.1);
    format!(
        "0\nSECTION\n2\nENTITIES\n{}{}{}{}{}0\nENDSEC\n0\nEOF\n",
        line("VISIBLE", (10.0, 10.0), (210.0, 10.0)),
        line("VISIBLE", (210.0, 10.0), (210.0, 110.0)),
        line("VISIBLE", (210.0, 110.0), (10.0, 110.0)),
        line("VISIBLE", (10.0, 110.0), (10.0, 10.0)),
        line("HIDDEN", (20.0, 20.0), (60.0, 20.0)),
    )
}

/// The last transaction is one by the agent, for `command`.
pub(super) fn by_agent(c: &mut Client, before: usize, command: &str) {
    let log = c.log();
    assert_eq!(log.len(), before + 1, "{command} records one transaction");
    let last = log.last().unwrap();
    assert_eq!(last.author, ecad_model::Author::Agent(crate::mcp_contracts::AGENT.into()), "{command}");
}

#[test]
fn the_underlay_commands_record_one_agent_transaction_each_and_are_refused_with_writes_off() {
    let dir = TempDir::new("background drawing");
    let path = dir.file("panel.ecadproj");
    let file = dir.file("room.dxf");
    let page = {
        let mut c = Client::new(EcadMcp::create(&path, Options { write: true, ..Options::default() }).unwrap());
        build(&mut c);
        // The panel's layout page and a page of the schematic: any page takes one.
        let pages: Vec<Value> = c.doc().page_order().iter().map(|p| serde_json::to_value(p).unwrap()).collect();
        let page = pages[0].clone();

        // A path is refused for an agent: the DXF comes as data.
        let before = c.log().len();
        let r = c.refused("execute", json!({"command": "underlay", "params": {"page": page, "path": file}}));
        assert!(r.contains("names a file"), "{r}");
        assert_eq!(c.log().len(), before);

        for p in &pages {
            let before = c.log().len();
            let v = c.exec("underlay", json!({"page": p, "dxf": dxf()}));
            by_agent(&mut c, before, "underlay");
            assert_eq!((&v["page"], &v["skipped"]), (p, &json!("")), "{v}");
            let info = c.exec("underlayinfo", json!({"page": p}));
            assert_eq!((&info["source"], &info["scale"]), (&Value::Null, &v["scale"]), "{info}");
        }
        assert_eq!(c.doc().underlays().len(), pages.len());

        // A second one on the same page is refused.
        let r = c.refused("execute", json!({"command": "underlay", "params": {"page": page, "dxf": dxf()}}));
        assert!(r.contains("already has a background drawing"), "{r}");

        let before = c.log().len();
        c.exec("modifyunderlay", json!({"page": page, "scale": 0.5}));
        by_agent(&mut c, before, "modifyunderlay");
        assert_eq!(c.exec("underlayinfo", json!({"page": page}))["scale"], json!(0.5));

        let before = c.log().len();
        c.exec("deleteunderlay", json!({"page": page}));
        by_agent(&mut c, before, "deleteunderlay");
        assert_eq!(c.doc().underlays().len(), pages.len() - 1);
        c.exec("u", json!({}));
        assert_eq!(c.doc().underlays().len(), pages.len(), "undo brings it back");
        assert_eq!(c.ok("save", json!({}))["saved"], json!(true));
        page
    };
    let (s, _) = EcadMcp::open(&path, Options::default()).unwrap();
    let mut r = Client::new(s);
    assert_eq!(r.exec("underlayinfo", json!({"page": page}))["scale"], json!(0.5), "reopened with writes off");
    let before = r.log().len();
    for (command, params) in [
        ("underlay", json!({"page": page, "dxf": dxf()})),
        ("modifyunderlay", json!({"page": page, "scale": 0.25})),
        ("deleteunderlay", json!({"page": page})),
    ] {
        let m = r.refused("execute", json!({"command": command, "params": params}));
        assert_eq!(m, ecad_engine::agent::policy::WRITES_OFF, "{command}");
    }
    assert_eq!(r.log().len(), before, "nothing recorded with writes off");
}
