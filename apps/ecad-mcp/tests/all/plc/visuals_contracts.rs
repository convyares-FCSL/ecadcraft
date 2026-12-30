//! PLC visuals through MCP: `plcpage` and a fence
//! record one transaction by `Author::Agent(<client>)` and are refused with writes off; `plcnodes`
//! returns the tiles' data with writes off and records nothing.

use ecad_engine::agent::policy;
use ecad_model::Author;
use serde_json::{Value, json};

use crate::common::writer;
use crate::mcp_contracts::{AGENT, Client};

fn by_agent(c: &mut Client, command: &str, params: Value) -> Value {
    let n = c.log().len();
    let v = c.exec(command, params);
    let log = c.log();
    assert_eq!(log.len(), n + 1, "{command}: one transaction");
    assert_eq!(log.last().map(|t| t.author.clone()), Some(Author::Agent(AGENT.into())), "{command}");
    v
}

fn refused_with_writes_off(command: &str, params: Value) {
    let mut r = crate::mcp_contracts::reader();
    let log = r.log();
    let m = r.refused("execute", json!({"command": command, "params": params}));
    assert_eq!(m, policy::WRITES_OFF, "{command}");
    assert_eq!(r.log(), log, "{command}: nothing recorded with writes off");
}

#[test]
fn plcpage_and_a_fence_by_the_agent_and_refused_with_writes_off() {
    let mut c = writer(5151);
    by_agent(&mut c, "place", json!({"symbol": "plccpu", "at": [50, 300]}));
    let di = by_agent(&mut c, "place", json!({"symbol": "plcdi", "at": [100, 300]}));
    let di = di["device"].as_str().unwrap().to_string();
    let ai = by_agent(&mut c, "place", json!({"symbol": "plcai", "at": [140, 300]}));
    let ai = ai["device"].as_str().unwrap().to_string();
    for i in 0..4 {
        let x = 100 + 20 * i;
        by_agent(&mut c, "wire", json!({"points": [[x, 250], [x, 150]]}));
    }
    by_agent(&mut c, "plcchannels", json!({"slot": di, "from": [95, 200], "to": [175, 200]}));
    let v = by_agent(&mut c, "plcpage", json!({"slot": ai}));
    assert_eq!(v["channels"], json!([0, 1, 2, 3]), "{v}");
    // The tiles' data, with no transaction.
    let n = c.log().len();
    let r = c.exec("plcnodes", json!({}));
    assert_eq!(c.log().len(), n);
    let ai_row = &r["nodes"][0]["slots"][2];
    assert_eq!(ai_row["pages"].as_array().map(Vec::len), Some(2), "{ai_row}");
    assert!(ai_row["range"]["inputs"].is_string(), "{ai_row}");
    // Its `checks` are the open rows of Checks: one more for an address given twice, until it is taken back.
    let open = |c: &mut Client| c.exec("plcnodes", json!({}))["nodes"][0]["slots"][2]["checks"].as_u64().unwrap();
    let before = open(&mut c);
    by_agent(&mut c, "plcchannel", json!({"slot": di, "channel": 0, "address": "I0.5"}));
    assert_eq!(open(&mut c), before, "on another slot");
    by_agent(&mut c, "plcchannel", json!({"slot": ai, "channel": 1, "address": "IW100"}));
    let once = open(&mut c);
    by_agent(&mut c, "plcchannel", json!({"slot": ai, "channel": 2, "address": "IW100"}));
    assert_eq!(open(&mut c), once + 1);
    by_agent(&mut c, "plcchannel", json!({"slot": ai, "channel": 2, "address": null}));
    assert_eq!(open(&mut c), once);

    // Two slots in one transaction.
    let more = ["DQ", "AO"].map(|ty| by_agent(&mut c, "plcadd", json!({"plc_type": ty}))["device"].as_str().unwrap().to_string());
    let v = by_agent(&mut c, "plcpage", json!({"slot": more[0], "with": [more[1]]}));
    assert_eq!(v["with"][0]["slot"], json!(more[1]), "{v}");

    refused_with_writes_off("plcpage", json!({"slot": "-N01S02"}));
    refused_with_writes_off("plcchannels", json!({"slot": "-N01S01", "from": [0, 0], "to": [10, 0]}));
}

#[test]
fn plcracks_with_writes_off_records_nothing() {
    let mut r = crate::mcp_contracts::reader();
    let log = r.log();
    let v = r.exec("plcnodes", json!({}));
    assert!(v["nodes"].as_array().is_some_and(Vec::is_empty), "{v}");
    assert_eq!(r.log(), log);
}
