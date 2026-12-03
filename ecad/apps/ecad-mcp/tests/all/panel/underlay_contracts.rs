//! The link to a 3D program through `execute`: `panelexport` returns the panel exchange file as data and
//! records nothing, with writes on and off; its `path` is refused in every mode.

use ecad_electrical::panel::exchange;
use ecad_mcp::{EcadMcp, Options};
use serde_json::{Value, json};

use crate::mcp_contracts::{Client, TempDir};

/// `+CP1` with an enclosure, a rail and one sized device on it; the device's id.
fn build(c: &mut Client) -> String {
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
