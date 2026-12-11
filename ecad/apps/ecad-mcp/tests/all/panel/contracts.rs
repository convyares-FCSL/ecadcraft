//! `newpage {location}` makes the enclosure and its page in one transaction and opens the same page a second
//! time with nothing recorded; `placefootprint` sets an unset location in its transaction; a rail moved carries
//! its devices; `deleteenclosure` takes the page, items and footprints in one transaction. With writes off the
//! session commands are refused in the gate's words. `deleteenclosure` with drawing on the page and `newpage`
//! with the panel type and no location are refused in their own words.

use ecad_engine::agent::policy;
use ecad_model::Author;
use serde_json::{Value, json};

use crate::common::writer;
use crate::mcp_contracts::{AGENT, reader};

const SEED: u64 = 0x25_0004;

fn one_by_the_agent(c: &mut crate::common::Client, cmd: &str, params: Value) -> Value {
    let before = c.log().len();
    let v = c.exec(cmd, params);
    let log = c.log();
    assert_eq!(log.len(), before + 1, "{cmd}: one transaction: {v}");
    assert_eq!(log.last().unwrap().author, Author::Agent(AGENT.into()), "{cmd}");
    v
}

#[test]
fn the_panel_page_footprints_and_deleting_the_enclosure_record_one_transaction_each_as_the_agent() {
    let mut c = writer(SEED);
    // `+CP1` goes in the list through another device, so the coil's own location stays unset.
    let k = c.exec("place", json!({"symbol": "coil", "at": [100, 100]}));
    let k = k["device"].as_str().unwrap().to_string();
    let q = c.exec("place", json!({"symbol": "coil", "at": [150, 100]}));
    c.exec("setprop", json!({"device": q["device"], "key": "location", "value": "+CP1"}));
    c.exec("setprop", json!({"device": k, "key": "size", "value": "45x90x75"}));
    c.exec("setprop", json!({"device": k, "key": "mounting", "value": "rail"}));

    let page = one_by_the_agent(&mut c, "newpage", json!({"location": "+CP1"}));
    let page = page["page"].as_str().unwrap().to_string();
    let before = c.log().len();
    let again = c.exec("newpage", json!({"location": "+cp1"}));
    assert_eq!(again["page"], json!(page), "a second time opens the same page");
    assert_eq!(c.log().len(), before, "and records nothing");

    let rail = one_by_the_agent(&mut c, "rail", json!({"location": "+CP1", "from": [20, 600], "length": 500}));
    let placed = one_by_the_agent(&mut c, "placefootprint", json!({"device": k, "page": page, "at": [100, 610]}));
    assert_eq!(placed["proposed"]["location"]["set"].as_array().map(Vec::len), Some(1), "the unset location is set: {placed}");
    assert!(placed["message"].as_str().unwrap().contains("is now in +CP1"), "{placed}");
    let moved = one_by_the_agent(&mut c, "panelmove", json!({"item": rail["item"], "by": [0, -100]}));
    assert!(moved["message"].as_str().unwrap().contains("with 1 device"), "the rail carries its device: {moved}");

    let deleted = one_by_the_agent(&mut c, "deleteenclosure", json!({"location": "+CP1"}));
    assert!(deleted["message"].as_str().unwrap().contains("panel layout page"), "{deleted}");
    let open = c.call("execute", json!({"command": "openpage", "params": {"page": page}}));
    assert_eq!(open["isError"], json!(true), "the page went with the enclosure: {open}");

    let mut r = reader();
    let read_log = r.log();
    for (cmd, params) in [("newpage", json!({"location": "+CP1"})), ("deleteenclosure", json!({"location": "+CP1"}))] {
        let m = r.call("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m["isError"], json!(true), "{cmd}: {m}");
        assert_eq!(m["content"][0]["text"].as_str(), Some(policy::WRITES_OFF), "{cmd}");
    }
    assert_eq!(r.log(), read_log, "nothing recorded with writes off");
}

/// Through MCP, `deleteenclosure` refuses a page with drawing on it and `newpage` the panel type with no location,
/// each in its own words and recording nothing.
#[test]
fn deleteenclosure_with_drawing_and_newpage_panel_with_no_location_are_refused_in_words() {
    let mut c = writer(SEED);
    c.exec("designationadd", json!({"aspect": "location", "code": "+CP1"}));
    c.exec("newpage", json!({"location": "+CP1"}));
    c.exec("line", json!({"points": [[0, 15], [60, 15]]}));
    let before = c.log();
    for (cmd, params, words) in
        [("deleteenclosure", json!({"location": "+CP1"}), "has drawing on it"), ("newpage", json!({"type": "panel"}), "made for a location")]
    {
        let m = c.call("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m["isError"], json!(true), "{cmd}: {m}");
        assert!(m["content"][0]["text"].as_str().unwrap_or_default().contains(words), "{cmd}: {m}");
    }
    assert_eq!(c.log(), before, "nothing recorded");
}
