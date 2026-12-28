//! Over MCP, `print` says what it would print with writes off, and sends only with writes on: another person's paper is not
//! a read. Nothing here is sent.

use serde_json::json;

use crate::mcp_contracts::reader;

#[test]
fn print_says_what_it_would_send_and_is_refused_sending_with_writes_off() {
    let mut r = reader();
    let before = r.log().len();
    let v = r.exec("print", json!({"paper": "A4", "copies": 2}));
    assert_eq!((v["sent"].clone(), v["sheets"].clone()), (json!(false), json!(1)), "{v}");
    assert!(v["papers"][0]["percent"].is_number(), "{v}");
    // A page that does not exist, so that nothing could be sent either way.
    let m = r.refused("execute", json!({"command": "print", "params": {"send": true, "scope": {"pages": "no-such-page"}}}));
    assert!(m.starts_with("Refused"), "{m}");
    assert_eq!(r.log().len(), before, "nothing recorded");
}
