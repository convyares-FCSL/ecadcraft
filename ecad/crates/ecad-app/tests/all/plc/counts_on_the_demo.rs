//! PLC nodes and slots on the demo project, as the PLC tests on it make and read them.

use crate::canvas::mouse::{Deltas, harness_with};
use crate::checks::ui::demo_file;
use ecad_app::plc::list::IoView;
use ecad_model::DeviceId;
use serde_json::{Value, json};

pub(crate) type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The demo project open, with a folder it lives in.
pub(crate) fn demo(deltas: Deltas) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix("ecad-plc-counts-").tempdir().unwrap();
    let mut h = harness_with(Some(deltas));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&demo_file(tmp.path())).unwrap();
    h.run_steps(3);
    (tmp, h)
}

pub(crate) fn run(h: &mut H, cmd: &str, p: Value) -> Result<Value, String> {
    let r = h.state_mut().cad.run(cmd, p).map_err(|e| e.to_string());
    h.run_steps(2);
    r
}

fn device(v: &Value) -> DeviceId {
    DeviceId::parse(v["device"].as_str().unwrap()).unwrap()
}

/// A node on no page, with room for `slots` slots.
pub(crate) fn node(h: &mut H, symbol: &str, slots: u32) -> DeviceId {
    let n = device(&run(h, "plcadd", json!({"symbol": symbol})).unwrap());
    run(h, "setprop", json!({"device": n.hex(), "key": "plc.slots", "value": slots.to_string()})).unwrap();
    n
}

/// A slot in the next free place of `node`.
pub(crate) fn slot(h: &mut H, node: &DeviceId, symbol: &str, channels: u32) -> DeviceId {
    device(&run(h, "plcadd", json!({"symbol": symbol, "rack": node.hex(), "channels": channels})).unwrap())
}

pub(crate) fn view(h: &H) -> &IoView {
    &h.state().dialogs.reports.as_ref().expect("the PLC workspace").io
}

/// The I/O rows of slot `c`, as `iolist` answers them.
pub(crate) fn iolist(h: &mut H, c: DeviceId) -> Vec<Value> {
    run(h, "iolist", json!({"card": c.hex()})).unwrap()["rows"].as_array().unwrap().clone()
}
