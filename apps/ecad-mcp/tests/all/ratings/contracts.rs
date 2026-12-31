//! Ratings through MCP: `rating` and `ratingtable {csv}` record
//! one transaction by the agent, undone by one `u`, and are refused with writes off;
//! `ratingtable {import}` and `{export}` are refused in every mode; `ratings` runs with writes off.
//!
//! The table rows here are synthetic, made up for the test; none is from a standard.

use ecad_engine::agent::policy;
use ecad_mcp::{EcadMcp, Options};
use ecad_model::{Author, Document};
use serde_json::{Value, json};

use crate::mcp_contracts::{AGENT, Client, TempDir};

const SYNTHETIC: &str = "# synthetic values for tests; not from any standard\ncapacity,E,pvc,3,1.5,20\ngrouping,E,3,0.90\n";

fn one_by_agent_then_undo(c: &mut Client, cmd: &str, params: Value) -> Value {
    let before: Document = c.doc();
    let n = c.log().len();
    let v = c.exec(cmd, params.clone());
    let log = c.log();
    assert_eq!(log.len(), n + 1, "{cmd} {params}: one transaction");
    assert_eq!(log.last().map(|t| t.author.clone()), Some(Author::Agent(AGENT.into())), "{cmd}");
    c.exec("u", json!({}));
    assert!(c.doc() == before, "{cmd} {params}: one undo restores the document");
    c.exec("redo", json!({}));
    v
}

#[test]
fn rating_and_ratingtable_are_one_agent_transaction_and_refused_with_writes_off() {
    let dir = TempDir::new("lane057");
    let path = dir.file("Ratings 057.ecadproj");
    {
        let mut c = Client::new(EcadMcp::create(&path, Options { write: true, ..Options::default() }).unwrap());
        let w = c.wire_pp(json!({"points": [[0, 0], [60, 0]]}));
        let conductor = w["wire"].as_str().unwrap().to_string();
        one_by_agent_then_undo(&mut c, "rating", json!({"wire": conductor, "basis": "manual", "manual": "10 A", "bundling": "0.8"}));
        let t = one_by_agent_then_undo(&mut c, "ratingtable", json!({"name": "Test (synthetic)", "source": "made up", "csv": SYNTHETIC}));
        assert_eq!(t["rows"], json!(2), "{t}");
        let m = c.refused("execute", json!({"command": "ratingtable", "params": {"import": dir.file("x.csv")}}));
        assert!(m.contains("import"), "{m}");
        let m = c.refused("execute", json!({"command": "ratingtable", "params": {"export": dir.file("x.csv")}}));
        assert!(m.contains("export"), "{m}");
        let r = c.exec("ratings", json!({"wire": conductor}));
        assert_eq!(r["ratings"][0]["basis"], json!("manual"), "{r}");
        assert_eq!(c.ok("save", json!({}))["saved"], json!(true));
    }
    let (sess, _) = EcadMcp::open(&path, Options::default()).unwrap();
    let mut c = Client::new(sess);
    let log = c.log();
    for (cmd, params) in [("rating", json!({"wire": "x", "current_drawn": "3"})), ("ratingtable", json!({"name": "T", "csv": SYNTHETIC}))] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
    let r = c.exec("ratings", json!({}));
    assert_eq!(r["total"], json!(1), "{r}");
    assert_eq!(c.log(), log, "nothing recorded with writes off");
}

#[test]
fn the_rating_replies_read_as_their_types() {
    use crate::common::{as_reply, writer};
    use ecad_electrical::circuits::commands::{RatingReply, RatingSubject, RatingsReply, RatingtableReply};
    let mut c = writer(57);
    let w = c.wire_pp(json!({"points": [[0, 0], [60, 0]]}));
    let conductor = w["wire"].as_str().unwrap().to_string();
    let r: RatingReply = as_reply(c.exec("rating", json!({"wire": conductor, "basis": "manual", "manual": "10 A", "bundling": "0.8"})));
    let RatingReply::Set { changed: true, set } = &r else { panic!("{r:?}") };
    assert!(matches!(set.as_slice(), [RatingSubject::Wire { .. }]), "{r:?}");
    let t: RatingtableReply = as_reply(c.exec("ratingtable", json!({"name": "Test (synthetic)", "source": "made up", "csv": SYNTHETIC})));
    assert!(matches!(t, RatingtableReply::Written { rows: 2, changed: true, .. }), "{t:?}");
    let all: RatingsReply = as_reply(c.exec("ratings", json!({})));
    assert_eq!((all.total, all.next, all.ratings[0].iz), (1, None, Some(10.0)));
    c.exec("locationbox", json!({"location": "+CP1", "corners": [[-20, -20], [100, 40]]}));
    let l: RatingReply = as_reply(c.exec("rating", json!({"location": "+CP1", "temperature": 35})));
    assert!(matches!(&l, RatingReply::Location { boxes: 1, temperature: Some(_), .. }), "{l:?}");
    let l: RatingReply = as_reply(c.exec("rating", json!({"location": "+CP1", "temperature": null})));
    assert!(matches!(&l, RatingReply::Location { temperature: None, .. }), "{l:?}");
}

#[test]
fn describe_command_shows_the_rating_commands() {
    crate::common::assert_described(&["rating", "ratingtable", "ratings"]);
}
