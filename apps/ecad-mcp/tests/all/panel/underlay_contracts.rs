//! The link to a 3D program through `execute`: `panelexport` returns the panel exchange file as data and
//! records nothing, with writes on and off; its `path` is refused in every mode. The underlay commands take the
//! DXF and map as data, record one transaction by the agent each, and are refused with writes off.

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
    let path = dir.file("panel.ecad");
    let out = dir.file("+CP1.panel.json");
    let (device, first) = {
        let mut c = Client::new(EcadMcp::create(&path, Options { write: true, agent: None }).unwrap());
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
fn dxf(extra: &str) -> String {
    let line = |l: &str, a: (f64, f64), b: (f64, f64)| format!("0\nLINE\n8\n{l}\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n", a.0, a.1, b.0, b.1);
    format!(
        "0\nSECTION\n2\nENTITIES\n{}{}{}{}{}{extra}0\nENDSEC\n0\nEOF\n",
        line("VISIBLE", (10.0, 10.0), (210.0, 10.0)),
        line("VISIBLE", (210.0, 10.0), (210.0, 110.0)),
        line("VISIBLE", (210.0, 110.0), (10.0, 110.0)),
        line("VISIBLE", (10.0, 110.0), (10.0, 10.0)),
        line("HIDDEN", (20.0, 20.0), (60.0, 20.0)),
    )
}

/// A drawing map for the exchange `x` (a `panelexport` reply), naming `device` in one front view.
fn map(x: &Value, device: &str) -> String {
    json!({
        "format": "ecad.panel-drawing", "version": 3, "dxf": {"bytes": dxf("").len()}, "made_by": "a 3D program",
        "built_from": x["fingerprint"], "enclosure": x["exchange"]["enclosure"]["id"],
        "sheet": {"name": "Panel +CP1", "size": [420, 297], "drawing_area": [[5, 5], [300, 200]]},
        "views": [{"name": "Front", "looks_at": "plate", "devices": [
            {"id": format!("cmp-{device}"), "enclosure": x["exchange"]["enclosure"]["id"], "location": x["exchange"]["enclosure"]["location"],
                "tag": "-K01", "outline": [[20, 20], [60, 20], [60, 80], [20, 80]]}]}]
    })
    .to_string()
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
    let dir = TempDir::new("solidlink underlay");
    let path = dir.file("panel.ecad");
    let file = dir.file("+CP1.dxf");
    {
        let mut c = Client::new(EcadMcp::create(&path, Options { write: true, agent: None }).unwrap());
        let k = build(&mut c);
        let x = c.exec("panelexport", json!({"location": "+CP1"}));
        let m = map(&x, &k);

        // A path is refused for an agent: the DXF comes as data.
        let before = c.log().len();
        let r = c.refused("execute", json!({"command": "underlay", "params": {"location": "+CP1", "path": file}}));
        assert!(r.contains("names a file"), "{r}");
        let r = c.refused("execute", json!({"command": "underlay", "params": {"location": "+CP1", "dxf": dxf(""), "map_path": file}}));
        assert!(r.contains("names a file"), "map_path: {r}");
        assert_eq!(c.log().len(), before);

        let before = c.log().len();
        let v = c.exec("underlay", json!({"location": "+CP1", "dxf": dxf(""), "map": m}));
        by_agent(&mut c, before, "underlay");
        assert_eq!(v["devices"], json!(1), "{v}");
        assert!(v["message"].as_str().unwrap().starts_with("Placed Panel +CP1 (3D) on page"), "{v}");
        let page = v["page"].clone();
        let doc = c.doc();
        assert_eq!(doc.underlays().len(), 1);
        assert_eq!(doc.pages().get(&serde_json::from_value(page.clone()).unwrap()).unwrap().title.to_string(), "Panel +CP1 (3D)");

        let info = c.exec("underlayinfo", json!({"page": page}));
        assert_eq!(info["status"], json!("from data"), "{info}");
        assert_eq!(info["devices"][0]["tag"], json!("-K01"), "{info}");
        assert_eq!(info["changes"], json!([]), "{info}");

        // A second underlay on the same page is refused.
        let r = c.refused("execute", json!({"command": "underlay", "params": {"page": page, "dxf": dxf(""), "map": m}}));
        assert!(r.contains("already has a drawing from 3D"), "{r}");

        // Reload: the same bytes record nothing; new ones one transaction.
        let before = c.log().len();
        let same = c.exec("reloadunderlay", json!({"page": page, "dxf": dxf(""), "map": m}));
        assert_eq!((same["changed"].clone(), c.log().len()), (json!(false), before), "{same}");
        let more = dxf("0\nCIRCLE\n8\nVISIBLE\n10\n100\n20\n60\n40\n10\n");
        let v = c.exec("reloadunderlay", json!({"page": page, "dxf": more, "map": m}));
        assert_eq!(v["changed"], json!(true), "{v}");
        by_agent(&mut c, before, "reloadunderlay");

        // A map for another enclosure is refused.
        let other = m.replace(x["exchange"]["enclosure"]["id"].as_str().unwrap(), "enc-000000000000000000000000000000ff");
        let r = c.refused("execute", json!({"command": "reloadunderlay", "params": {"page": page, "dxf": dxf(""), "map": other}}));
        assert!(r.contains("another enclosure"), "{r}");

        let before = c.log().len();
        c.exec("modifyunderlay", json!({"page": page, "scale": 0.5, "crop": false}));
        by_agent(&mut c, before, "modifyunderlay");
        let u = c.doc().underlays().values().next().unwrap().clone();
        assert_eq!((u.scale, u.crop), (0.5, false));
        let r = c.refused("execute", json!({"command": "modifyunderlay", "params": {"page": page, "dxf_path": file}}));
        assert!(r.contains("names a file"), "{r}");

        // The tag changes in the project: out of date, by tag.
        c.exec("setprop", json!({"device": k, "key": "tag", "value": "-K7"}));
        let info = c.exec("underlayinfo", json!({"page": page}));
        assert_eq!(info["status"], json!("out of date"), "{info}");
        assert_eq!(info["changes"], json!(["-K07: tag (was -K01)"]), "{info}");
        assert_eq!(info["devices"][0]["tag"], json!("-K07"), "{info}");

        let before = c.log().len();
        c.exec("deleteunderlay", json!({"page": page}));
        by_agent(&mut c, before, "deleteunderlay");
        assert!(c.doc().underlays().is_empty());
        c.exec("u", json!({}));
        assert_eq!(c.doc().underlays().len(), 1, "undo brings it back");
        assert_eq!(c.ok("save", json!({}))["saved"], json!(true));
    }
    let (s, _) = EcadMcp::open(&path, Options::default()).unwrap();
    let mut r = Client::new(s);
    let page = serde_json::to_value(r.doc().underlays().values().next().unwrap().page).unwrap();
    let info = r.exec("underlayinfo", json!({"page": page}));
    assert_eq!(info["status"], json!("out of date"), "reopened with writes off: {info}");
    let before = r.log().len();
    for (command, params) in [
        ("underlay", json!({"location": "+CP1", "dxf": dxf("")})),
        ("reloadunderlay", json!({"page": page, "dxf": dxf("")})),
        ("modifyunderlay", json!({"page": page, "scale": 0.25})),
        ("deleteunderlay", json!({"page": page})),
    ] {
        let m = r.refused("execute", json!({"command": command, "params": params}));
        assert_eq!(m, ecad_engine::agent::policy::WRITES_OFF, "{command}");
    }
    assert_eq!(r.log().len(), before, "nothing recorded with writes off");
}
