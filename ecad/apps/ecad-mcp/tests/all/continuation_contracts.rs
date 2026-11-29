//! Continuations through MCP: `contcaption` and `place` with a
//! caption each record one transaction by `Author::Agent(<client>)` and are refused with writes
//! off; `references` and `refgoto` read an arrow's other ends and record nothing; hostile captions are
//! errors in words.

use ecad_engine::agent::policy;
use serde_json::{Value, json};

use crate::common::{assert_one_labelled, writer};

const WRITER_SEED: u64 = 49;

fn hex(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap().to_string()
}

#[test]
fn contcaption_and_place_with_a_caption_by_the_agent() {
    let mut c = writer(WRITER_SEED);
    let n = c.log().len();
    let a = c.exec("place", json!({"symbol": "continuation", "at": [100, 150], "name": "24V", "caption": "TO CONTROL SUPPLY"}));
    assert_eq!(a["caption"], "TO CONTROL SUPPLY");
    assert_one_labelled(&mut c, n, "Continuation");
    let b = c.exec("place", json!({"symbol": "continuation", "at": [300, 150], "name": "24V"}));

    let n = c.log().len();
    let v = c.exec("contcaption", json!({"continuations": [hex(&a, "aid"), hex(&b, "aid")], "caption": "TO CONTROL SUPPLY"}));
    assert_eq!((v["changed"].clone(), v["unchanged"].clone()), (json!(1), json!(1)), "{v}");
    assert_one_labelled(&mut c, n, "Caption TO CONTROL SUPPLY");

    let n = c.log().len();
    c.exec("contcaption", json!({"continuations": [hex(&a, "aid")], "caption": null}));
    assert_one_labelled(&mut c, n, "Remove caption");

    // Reading: each arrow lists the other; Go to opens it. Nothing is recorded.
    let n = c.log().len();
    let v = c.exec("references", json!({"aid": hex(&a, "aid")}));
    let rows = v["references"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{v}");
    assert_eq!((rows[0]["kind"].clone(), rows[0]["target"].clone()), (json!("continuation"), json!(hex(&b, "representation"))));
    let v = c.exec("refgoto", json!({"source": hex(&a, "representation")}));
    assert_eq!(v["target"], json!(hex(&b, "representation")));
    assert_eq!(c.log().len(), n, "reading records nothing");

    // Hostile captions: errors in words, nothing written.
    for bad in [json!("x".repeat(10_000)), json!("A\nB"), json!(42)] {
        let m = c.refused("execute", json!({"command": "contcaption", "params": {"continuations": [hex(&a, "aid")], "caption": bad}}));
        assert!(m.contains("caption"), "{m}");
    }
    let k = c.exec("place", json!({"symbol": "coil", "at": [200, 50]}));
    let n = c.log().len();
    let m = c.refused("execute", json!({"command": "contcaption", "params": {"continuations": [hex(&k, "component")], "caption": "X"}}));
    assert_eq!(m, ecad_electrical::continuations::NO_SUCH_ARROW, "a device is not an arrow");
    assert_eq!(c.log().len(), n);
}

#[test]
fn place_says_which_reply_it_is_in_kind_so_a_client_need_not_guess() {
    let mut c = writer(WRITER_SEED + 7);
    // A starter symbol: `kind: "symbol"`, a `component`, no `aid`.
    let s = c.exec("place", json!({"symbol": "fuse", "at": [100, 100]}));
    assert_eq!(s["kind"], json!("symbol"), "{s}");
    assert!(s.get("component").is_some() && s.get("aid").is_none(), "{s}");
    // A definition without a starter is a symbol too (the built-in coil when none is given).
    let d = c.exec("place", json!({"at": [150, 100]}));
    assert_eq!(d["kind"], json!("symbol"), "{d}");
    assert!(d.get("component").is_some(), "{d}");
    // A continuation: `kind: "continuation"`, an `aid`, no `component`.
    let a = c.exec("place", json!({"symbol": "continuation", "at": [100, 130], "name": "24V"}));
    assert_eq!(a["kind"], json!("continuation"), "{a}");
    assert!(a.get("aid").is_some() && a.get("component").is_none(), "{a}");
}

#[test]
fn caption_writes_are_refused_with_writes_off() {
    let mut r = crate::mcp_contracts::reader();
    let log = r.log();
    let any = "0123456789abcdef0123456789abcdef";
    for (command, params) in [
        ("contcaption", json!({"continuations": [any], "caption": "X"})),
        ("place", json!({"symbol": "continuation", "at": [0, 0], "name": "24V", "caption": "X"})),
    ] {
        let m = r.refused("execute", json!({"command": command, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{command}");
    }
    let v = r.exec("references", json!({}));
    assert!(v["references"].is_array(), "{v}");
    assert_eq!(r.log(), log, "nothing recorded with writes off");
}
