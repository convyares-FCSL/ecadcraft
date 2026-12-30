//! `importlist` by an agent: the list as text, one transaction; its preview with writes off; never a file's path.

use ecad_engine::agent::policy;
use ecad_model::Author;
use serde_json::json;

use crate::common::writer;
use crate::mcp_contracts::{AGENT, reader};

const LIST: &str = "Tag,Description,Weight\nM71,Feed pump,12\nM72,Return pump,9\n";

#[test]
fn an_agent_imports_a_list_as_text_and_previews_it_with_writes_off() {
    let mut c = writer(7110);
    let n = c.log().len();
    let v = c.exec("importlist", json!({"text": LIST}));
    let log = c.log();
    assert_eq!((log.len(), log.last().map(|t| t.author.clone())), (n + 1, Some(Author::Agent(AGENT.into()))));
    assert_eq!((v["counts"]["new"].as_u64(), v["written"].as_bool()), (Some(2), Some(true)), "{v}");

    let mut r = reader();
    let log = r.log();
    assert_eq!(r.refused("execute", json!({"command": "importlist", "params": {"text": LIST}})), policy::WRITES_OFF);
    let v = r.exec("importlist", json!({"text": LIST, "dry_run": true}));
    assert_eq!((v["counts"]["new"].as_u64(), v["written"].as_bool()), (Some(2), Some(false)), "{v}");
    assert!(v["message"].as_str().unwrap().contains("Weight"), "the column with no field is said: {v}");
    assert_eq!(r.log(), log);
}

/// docs/user/wires.md, "Bring in a manufacturer's table".
#[test]
fn an_agent_brings_a_table_of_wire_into_a_wire_type() {
    let mut c = writer(7112);
    let table = "Size,Amps,Weight\n1,11,20\n1.5,15,30\n";
    let v = c.exec("importlist", json!({"text": table, "kind": "wire_types", "wire_type": "Trial wire"}));
    assert_eq!((v["counts"]["new"].as_u64(), v["written"].as_bool()), (Some(2), Some(true)), "{v}");
    let again = c.exec("wiresize", json!({"wire_type": "Trial wire", "size": "1.5", "amps": 16}));
    assert_eq!(again["line"]["weight"], json!(30.0), "{again}");
}

#[test]
fn an_agent_cannot_have_a_list_read_from_a_path() {
    let mut c = writer(7111);
    let log = c.log();
    let m = c.refused("execute", json!({"command": "importlist", "params": {"path": "motors.csv", "dry_run": true}}));
    assert!(m.contains("path"), "{m}");
    assert_eq!(c.log(), log);
}
