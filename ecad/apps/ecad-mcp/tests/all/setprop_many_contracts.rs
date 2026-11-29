//! `setprop` through MCP: on several components it walks the single-component rules and records
//! one agent transaction; each shape of its reply reads back as its type.

use ecad_mcp::{EcadMcp, Options};
use ecad_model::{Author, Op};
use serde_json::json;

use crate::mcp_contracts::{AGENT, Client};

#[test]
fn setprop_on_several_connectors_through_mcp_refuses_what_one_refuses() {
    let mut c = Client::new(EcadMcp::in_memory("lane060", 60, Options { write: true, agent: None }).unwrap());
    let ids: Vec<String> = [50, 120]
        .iter()
        .map(|y| {
            let v = c.exec("connector", json!({"halves": "both", "family": "plain", "pins": 4, "layout": "row", "at": [50, y]}));
            v["component"].as_str().unwrap().to_string()
        })
        .collect();
    let before = c.log().len();
    let m = c.refused("execute", json!({"command": "setprop", "params": {"devices": ids, "key": "pins", "value": "abc"}}));
    assert!(m.contains("pins"), "{m}");
    assert_eq!(c.log().len(), before, "a refusal records nothing");

    c.exec("setprop", json!({"devices": ids, "key": "pins", "value": " 6 "}));
    let log = c.log();
    assert_eq!(log.len(), before + 1, "one transaction for both");
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    // Lane 072 B: a connector's pin count is a field of its type.
    let set: Vec<String> = last
        .ops
        .iter()
        .filter_map(|o| match o {
            Op::ModifyDevice { after, .. } => after.value("pins"),
            _ => None,
        })
        .collect();
    assert_eq!(set, ["6", "6"], "{:?}", last.ops);
}

/// Each shape of the `setprop` reply reads back as its type.
#[test]
fn the_setprop_replies_read_as_their_types() {
    use crate::common::{as_reply, writer};
    use ecad_electrical::properties::commands::SetpropReply;
    let mut c = writer(61);
    let place = |c: &mut Client, y: i64| c.exec("place", json!({"symbol": "coil", "at": [50, y]}))["component"].as_str().unwrap().to_string();
    let a = place(&mut c, 50);
    let b = place(&mut c, 120);
    let r: SetpropReply = as_reply(c.exec("setprop", json!({"component": a, "key": "tag", "value": "-K7"})));
    assert!(matches!(&r, SetpropReply::Tag(t) if t.value.as_deref() == Some("-K07")), "{r:?}");
    let r: SetpropReply = as_reply(c.exec("setprop", json!({"component": a, "key": "description", "value": "Pump"})));
    assert!(matches!(&r, SetpropReply::Value(v) if v.value.as_deref() == Some("Pump")), "{r:?}");
    assert_eq!(r.value(), Some("Pump"));
    let r: SetpropReply = as_reply(c.exec("setprop", json!({"component": b, "key": "tag", "value": "-K7", "conflict": "swap"})));
    assert!(matches!(&r, SetpropReply::Swapped(s) if s.value == "-K07"), "{r:?}");
    let contact = c.exec("place", json!({"symbol": "no", "at": [150, 50]}))["component"].as_str().unwrap().to_string();
    let r: SetpropReply = as_reply(c.exec("setprop", json!({"component": contact, "key": "tag", "value": "-K7", "merge": true})));
    assert!(matches!(&r, SetpropReply::MergedDevice(_)), "{r:?}");
    assert!(r.component().is_some() && r.message().is_some());
    let r: SetpropReply = as_reply(c.exec("setprop", json!({"component": b, "key": "location", "value": "+CP1"})));
    assert!(matches!(&r, SetpropReply::Aspect(_)), "{r:?}");
    let d = place(&mut c, 200);
    let r: SetpropReply = as_reply(c.exec("setprop", json!({"devices": [b, d], "key": "description", "value": "Fan"})));
    assert!(matches!(&r, SetpropReply::Many(_)), "{r:?}");
}

#[test]
fn describe_command_shows_setprop() {
    crate::common::assert_described(&["setprop"]);
}
