//! MCP contract: `potential` on a drawn line through `execute`. A line with a free end keeps the potential set
//! on it: one transaction by the agent, a `ModifyRoute` and no wire; on a line that carries a wire it sets the
//! wire's net; with writes off it is refused and records nothing.

use ecad_engine::agent::policy;
use ecad_model::{Op, RouteId};
use serde_json::json;

use crate::common::{assert_one_by_agent, writer};
use crate::mcp_contracts::reader;

const SEED: u64 = 0x0E_CAD0_0261;

#[test]
fn potential_on_a_line_through_mcp_is_one_transaction_by_the_agent_and_refused_with_writes_off() {
    let mut c = writer(SEED);
    c.exec("place", json!({"symbol": "terminal_block", "at": [0, 0]}));
    let r = c.exec("wire", json!({"points": [[0, 0], [30, 20]]}));
    let line = r["route"].as_str().unwrap().to_string();
    let before = c.log().len();
    let reply = c.exec("potential", json!({"line": line, "value": "24V"}));
    assert_eq!(reply["potential"], json!("24V"), "{reply}");
    let t = assert_one_by_agent(&mut c, before, "potential on a free line");
    assert!(
        t.ops.iter().any(
            |op| matches!(op, Op::ModifyRoute { after, .. } if after.potential == Some(ecad_model::connectivity::wiring::default_potential_id("24V")))
        ),
        "{:?}",
        t.ops
    );
    assert!(t.ops.iter().all(|op| !matches!(op, Op::CreateWire { .. } | Op::ModifyWire { .. })), "no wire: {:?}", t.ops);
    let r = RouteId::parse(&line).unwrap();
    assert_eq!(
        {
            let d = c.doc();
            d.routes()[&r].potential.map(|p| d.settings().wiring.potential_name(p))
        }
        .as_deref(),
        Some("24V")
    );
    // None of `wire`, `wires` and `line`: refused in words.
    let m = c.refused("execute", json!({"command": "potential", "params": {"value": "24V"}}));
    assert!(m.contains("`wire`, `wires` or `line`"), "{m}");
    // Writes off: refused, nothing recorded.
    let mut ro = reader();
    let n = ro.log().len();
    let m = ro.refused("execute", json!({"command": "potential", "params": {"line": line, "value": "0V"}}));
    assert_eq!(m, policy::WRITES_OFF);
    assert_eq!(ro.log().len(), n);
}
