//! What every test here needs: the programs, or why there are none, and a panel's devices made in ECAD.

use std::path::PathBuf;

use ecad_solidcraft_e2e::{Mcp, ecad_mcp, solidcraft_cli};
use serde_json::{Value, json};

pub(crate) fn exec(ecad: &mut Mcp, command: &str, params: Value) -> Value {
    ecad.tool("execute", json!({"command": command, "params": params})).unwrap_or_else(|e| panic!("{e}"))
}

pub(crate) fn place_device(ecad: &mut Mcp, at: [f64; 2], size: Option<&str>, mounting: &str) -> String {
    let k = exec(ecad, "place", json!({"symbol": "coil", "at": at}));
    let k = k["device"].as_str().unwrap().to_string();
    exec(ecad, "setprop", json!({"device": k, "key": "location", "value": "+CP1"}));
    if let Some(s) = size {
        exec(ecad, "setprop", json!({"device": k, "key": "size", "value": s}));
    }
    exec(ecad, "setprop", json!({"device": k, "key": "mounting", "value": mounting}));
    k
}

/// Say why the test did nothing, on both outputs: cargo still reports a skipped test as `ok`.
pub(crate) fn skip(why: &str) {
    println!("skipped: {why}");
    eprintln!("skipped: {why}");
}

/// SolidCraft's program and ECAD's, or `None` having said which is not there.
pub(crate) fn programs() -> Option<(PathBuf, PathBuf)> {
    let (solidcraft, ecad) = (solidcraft_cli(), ecad_mcp());
    if solidcraft.is_none() {
        skip("SolidCraft is not installed (set SOLIDCRAFT_CLI to its solidcraft-cli)");
    } else if ecad.is_none() {
        skip("ecad-mcp is not built (cargo build -p ecad-mcp, or set ECAD_MCP)");
    }
    solidcraft.zip(ecad)
}
