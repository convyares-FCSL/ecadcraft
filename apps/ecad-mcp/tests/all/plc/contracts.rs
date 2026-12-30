//! PLC nodes and slots through MCP: each write records one
//! transaction by `Author::Agent(<client>)` and is refused with writes off; the reads work with
//! writes off and record nothing.

use ecad_engine::agent::policy;
use ecad_model::Author;
use serde_json::{Value, json};

use crate::common::writer;
use crate::mcp_contracts::{AGENT, Client};

/// One write: one more transaction, by the agent.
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
fn node_and_slot_writes_by_the_agent_and_refused_with_writes_off() {
    let mut c = writer(4571);
    let cpu = by_agent(&mut c, "place", json!({"symbol": "plccpu", "at": [50, 200]}));
    let v = by_agent(&mut c, "place", json!({"symbol": "plcdi", "at": [100, 200], "node": "-N01", "slot_number": 3}));
    assert_eq!((v["node"].clone(), v["slot_number"].clone()), (cpu["node"].clone(), json!(3)), "{v}");
    let slot = v["device"].as_str().unwrap().to_string();
    by_agent(&mut c, "plcslot", json!({"slot": slot, "slot_number": 5}));
    by_agent(&mut c, "setprop", json!({"device": slot, "key": "plc.channels", "value": "32"}));
    by_agent(&mut c, "setdefault", json!({"key": "plc.slots", "level": "project", "value": "12"}));
    // Reads: no transaction.
    let n = c.log().len();
    let r = c.exec("plcnodes", json!({}));
    assert_eq!(r["nodes"][0]["slot_count"], 12);
    assert_eq!(c.log().len(), n);

    refused_with_writes_off("plcslot", json!({"slot": "-N01S01", "slot_number": 2}));
    refused_with_writes_off("place", json!({"symbol": "plcdi", "at": [0, 0], "node": "-N01", "slot_number": 1}));
    refused_with_writes_off("setprop", json!({"device": slot, "key": "plc.slot_number", "value": "2"}));
    refused_with_writes_off("setdefault", json!({"key": "plc.slots", "level": "project", "value": "8"}));
}

#[test]
fn reads_work_with_writes_off() {
    let mut r = crate::mcp_contracts::reader();
    let log = r.log();
    let v = r.exec("plcnodes", json!({}));
    assert!(v["nodes"].as_array().is_some_and(Vec::is_empty), "{v}");
    let d = r.exec("defaults", json!({"group": "PLC"}));
    let keys: Vec<&str> = d["defaults"].as_array().into_iter().flatten().filter_map(|e| e["key"].as_str()).collect();
    assert!(keys.contains(&"plc.slots") && keys.contains(&"plc.slot.caption"), "{d}");
    r.exec("checks", json!({}));
    assert_eq!(r.log(), log, "reads record nothing");
}

#[test]
fn channel_and_address_writes_by_the_agent_and_refused_with_writes_off() {
    let mut c = writer(4572);
    by_agent(&mut c, "place", json!({"symbol": "plccpu", "at": [50, 300]}));
    let slot = by_agent(&mut c, "place", json!({"symbol": "plcdi", "at": [100, 300]}));
    let slot = slot["device"].as_str().unwrap().to_string();
    // The pack's 20 mm pitch.
    for i in 0..4 {
        let x = 100 + 20 * i;
        by_agent(&mut c, "wire", json!({"points": [[x, 250], [x, 150]]}));
    }
    let v = by_agent(&mut c, "plcchannels", json!({"slot": slot, "from": [95, 200], "to": [175, 200]}));
    assert_eq!(v["channels"], json!([0, 1, 2, 3]), "{v}");
    by_agent(&mut c, "place", json!({"symbol": "chdi", "at": [200, 200], "device": slot}));
    by_agent(&mut c, "plcchannel", json!({"slot": slot, "channel": 1, "text": "Door closed", "address": "I9.9"}));
    by_agent(&mut c, "plcaddress", json!({"node": "-N01", "style": "iec"}));
    by_agent(&mut c, "plcchannels", json!({"slot": slot, "rest": true}));

    // The answer names the channels the frame has no room for, and they go on another page.
    let wide = by_agent(&mut c, "plcadd", json!({"plc_type": "AI", "channels": 8}))["device"].clone();
    by_agent(&mut c, "newpage", json!({"title": "Levels"}));
    let v = by_agent(&mut c, "plcchannels", json!({"slot": wide, "rest": true, "at": [70, 200]}));
    assert_eq!((v["channels"].clone(), v["left"].clone()), (json!([0, 1, 2, 3]), json!([4, 5, 6, 7])), "{v}");
    by_agent(&mut c, "newpage", json!({"title": "More levels"}));
    let v = by_agent(&mut c, "plcchannels", json!({"slot": wide, "rest": true}));
    assert_eq!((v["channels"].clone(), v["left"].is_null()), (json!([4, 5, 6, 7]), true), "{v}");

    refused_with_writes_off("plcchannels", json!({"plc_type": "DI", "from": [0, 0], "to": [10, 0]}));
    refused_with_writes_off("plcchannel", json!({"slot": "-N01S01", "channel": 0, "text": "x"}));
    refused_with_writes_off("plcaddress", json!({"node": "-N01", "fix": true}));
    refused_with_writes_off("place", json!({"symbol": "chdi", "at": [0, 0], "device": "-N01S01", "channel": 3}));
}

#[test]
fn iolist_works_with_writes_off() {
    let mut r = crate::mcp_contracts::reader();
    let log = r.log();
    let v = r.exec("iolist", json!({}));
    assert!(v["rows"].as_array().is_some_and(Vec::is_empty), "{v}");
    assert_eq!(r.log(), log, "a read records nothing");
}
