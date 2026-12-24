//! MCP contract: `setlocation`,
//! `setfunction`, `designationadd`, `designationedit`, `designationmerge` and
//! `designationremove` through `execute` record the agent's transaction and are refused with
//! writes off; `designations` reads with writes off.

use ecad_engine::agent::policy;
use ecad_model::{Author, Op};
use serde_json::{Value, json};

use crate::common::writer;
use crate::mcp_contracts::{AGENT, Client, reader};

pub(super) const WRITER_SEED: u64 = 52;

fn last_by_agent(c: &mut Client) -> (String, Vec<Op>) {
    let last = c.log().last().cloned().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    (last.label.to_string(), last.ops)
}

fn hex(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap().to_string()
}

#[test]
fn location_and_list_commands_through_execute() {
    let mut c = writer(WRITER_SEED);
    let k = hex(&c.exec("place", json!({"symbol": "coil", "at": [50, 50]})), "device");
    let v = c.exec("setlocation", json!({"device": k, "value": "+CP1"}));
    assert_eq!(v["location"], "+CP1");
    let (label, ops) = last_by_agent(&mut c);
    assert_eq!(label, "Set location +CP1");
    assert!(ops.iter().any(|o| matches!(o, Op::AddDesignation(e) if e.code().as_str() == "+CP1")), "entry added");
    assert!(
        ops.iter().any(|o| matches!(o, Op::ModifyDevice { after, .. } if matches!(after.location, ecad_model::document::book::Place::Manual(_))))
    );
    c.exec("setfunction", json!({"device": k, "value": "=F1"}));
    assert_eq!(last_by_agent(&mut c).0, "Set function =F1");
    c.exec("designationadd", json!({"aspect": "location", "code": "+CP2", "description": "Field"}));
    assert_eq!(last_by_agent(&mut c).0, "Add location +CP2");
    c.exec("designationedit", json!({"aspect": "location", "code": "+CP1", "to": "+CP10"}));
    assert_eq!(last_by_agent(&mut c).0, "Rename location +CP1 → +CP10");
    c.exec("designationmerge", json!({"aspect": "location", "from": "+CP10", "into": "+CP2"}));
    assert_eq!(last_by_agent(&mut c).0, "Merge location +CP10 into +CP2 (1 device)");
    c.exec("designationadd", json!({"aspect": "function", "code": "=SPARE"}));
    c.exec("designationremove", json!({"aspect": "function", "code": "=SPARE"}));
    assert_eq!(last_by_agent(&mut c).0, "Remove function =SPARE");
    let v = c.exec("designations", json!({}));
    assert_eq!(v["locations"]["entries"].as_array().map(Vec::len), Some(1), "{v}");
    assert_eq!(v["functions"]["entries"][0]["devices"], 1, "{v}");
}

/// `place` with `location` / `function` modes, `locationbox` and `functionbox` returning
/// `conflicts` with their aspect, and `conflicts {answer: "move"}`; `place` never prompts.
#[test]
fn proposals_through_execute() {
    let mut c = writer(WRITER_SEED);
    let k = hex(&c.exec("place", json!({"symbol": "coil", "at": [300, 40]})), "device");
    c.exec("setlocation", json!({"device": k, "value": "+CP2"}));
    let v = c.exec("locationbox", json!({"location": "+CP1", "corners": [[20, 100], [200, 220]]}));
    assert_eq!(last_by_agent(&mut c).0, "Location box +CP1");
    assert_eq!(v["conflicts"], json!([]), "{v}");
    // A new device inside: set in the place's own transaction.
    let n = hex(&c.exec("place", json!({"symbol": "coil", "at": [75, 180]})), "device");
    let (label, ops) = last_by_agent(&mut c);
    assert_eq!(label, "Place symbol");
    assert!(
        ops.iter().any(|o| matches!(o, Op::ModifyDevice { after, .. } if matches!(after.location, ecad_model::document::book::Place::Proposed(_)))),
        "{ops:?}"
    );
    // Joining -K (at +CP2) inside the box: `move` moves it, `keep` for function proposes nothing.
    let v = c.exec("place", json!({"symbol": "no", "at": [120, 160], "device": k, "location": "move", "function": "keep"}));
    assert_eq!(v["location"]["conflicts"][0]["proposed"], "+CP1", "{v}");
    let (_, ops) = last_by_agent(&mut c);
    assert!(
        ops.iter().any(|o| matches!(o, Op::ModifyDevice { after, .. } if matches!(after.location, ecad_model::document::book::Place::Proposed(_)))),
        "moved in the same transaction"
    );
    // A function box around them: unset devices take =F1; the result carries each aspect.
    let v = c.exec("functionbox", json!({"function": "=F1", "corners": [[10, 90], [260, 230]]}));
    assert_eq!(last_by_agent(&mut c).0, "Function box =F1");
    assert_eq!(v["function"]["set"].as_array().map(Vec::len), Some(2), "{v}");
    // A device with =F2 inside a new =F3 box is a conflict with its aspect; Move sets it.
    c.exec("setfunction", json!({"device": n, "value": "=F2"}));
    let v = c.exec("functionbox", json!({"function": "=F3", "corners": [[60, 170], [90, 190]]}));
    assert_eq!(v["conflicts"][0]["aspect"], "function", "{v}");
    c.exec("conflicts", json!({"answer": "move"}));
    assert_eq!(last_by_agent(&mut c).0, "Set function =F3");
}

#[test]
fn with_writes_off_the_location_writes_are_refused_and_the_list_reads() {
    let mut c = reader();
    let before = c.log();
    for (cmd, params) in [
        ("setlocation", json!({"device": "1", "value": "+CP1"})),
        ("setfunction", json!({"device": "1", "value": "=F1"})),
        ("designationadd", json!({"aspect": "location", "code": "+CP1"})),
        ("designationedit", json!({"aspect": "location", "code": "+CP1", "to": "+CP2"})),
        ("designationmerge", json!({"aspect": "location", "from": "+CP1", "into": "+CP2"})),
        ("designationmove", json!({"aspect": "location", "from": "+CP1", "parent": null})),
        ("designationremove", json!({"aspect": "location", "code": "+CP1"})),
        ("place", json!({"symbol": "coil", "at": [0, 0], "location": "move", "function": "keep"})),
        ("locationbox", json!({"location": "+CP1", "corners": [[0, 0], [20, 20]], "proposal": "propose"})),
        ("functionbox", json!({"function": "=F1", "corners": [[0, 0], [20, 20]], "proposal": "propose"})),
        ("conflicts", json!({"answer": "move"})),
    ] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
    c.exec("designations", json!({}));
    c.exec("conflicts", json!({}));
    assert_eq!(c.log().len(), before.len());
}

#[test]
fn describe_command_shows_the_list_commands() {
    crate::common::assert_described(&[
        "designations",
        "designationadd",
        "designationedit",
        "designationmove",
        "designationmerge",
        "designationremove",
    ]);
}

#[test]
fn the_list_replies_read_as_their_types() {
    use crate::common::as_reply;
    use ecad_electrical::locations::commands::designations::{DesignationChanged, DesignationmergeReply, DesignationremoveReply, DesignationsReply};
    let mut c = writer(WRITER_SEED);
    let a: DesignationChanged = as_reply(c.exec("designationadd", json!({"aspect": "location", "code": "+CP1", "description": "Panel 1"})));
    assert!(a.changed && a.code == "+CP1");
    let b: DesignationChanged = as_reply(c.exec("designationadd", json!({"aspect": "location", "code": "+CP2"})));
    let e: DesignationChanged = as_reply(c.exec("designationedit", json!({"aspect": "location", "key": b.key, "description": null})));
    assert!(!e.changed);
    let list: DesignationsReply = as_reply(c.exec("designations", json!({"aspect": "location"})));
    assert!(list.functions.is_none() && list.locations.as_ref().is_some_and(|l| l.entries.len() == 2), "{list:?}");
    let both: DesignationsReply = as_reply(c.exec("designations", json!({})));
    assert!(both.functions.is_some());
    let m: DesignationmergeReply = as_reply(c.exec("designationmerge", json!({"aspect": "location", "from": "+CP2", "into": "+CP1"})));
    assert_eq!(m.merged.iter().map(|p| (p.from.as_str(), p.into.as_str())).collect::<Vec<_>>(), [("+CP2", "+CP1")]);
    c.exec("designationadd", json!({"aspect": "function", "code": "=F9"}));
    let r: DesignationremoveReply = as_reply(c.exec("designationremove", json!({"aspect": "function", "code": "=F9"})));
    assert_eq!(r, DesignationremoveReply { changed: true, removed: vec!["=F9".into()] });
    let r: DesignationremoveReply = as_reply(c.exec("designationremove", json!({"unused": true})));
    assert_eq!(r, DesignationremoveReply { changed: true, removed: vec!["+CP1".into()] });
}

/// The trees through MCP: an entry under another, a move, a merge with what is under both and a removal of a whole
/// branch are one transaction each, by the agent, and the replies show full designations.
#[test]
fn the_tree_commands_are_one_transaction_each_by_the_agent() {
    let mut c = writer(WRITER_SEED);
    let mut one = |cmd: &str, params: serde_json::Value| {
        let before = c.log().len();
        let v = c.exec(cmd, params);
        assert_eq!(c.log().len(), before + 1, "{cmd}: one transaction");
        assert!(matches!(c.log().last().unwrap().author, ecad_model::Author::Agent(_)), "{cmd}: by the agent");
        v
    };
    one("designationadd", json!({"aspect": "location", "code": "+R1"}));
    let v = one("designationadd", json!({"aspect": "location", "code": "+CP1", "parent": "+R1"}));
    assert_eq!((v["code"].as_str(), v["designation"].as_str()), (Some("+CP1"), Some("+R1+CP1")));
    one("designationadd", json!({"aspect": "location", "code": "+R2+CP1"}));
    let v = one("designationmove", json!({"aspect": "location", "from": "+R2", "parent": "+R1"}));
    assert_eq!(v["designation"], "+R1+R2");
    one("designationmove", json!({"aspect": "location", "from": "+R1+R2", "parent": null}));
    let v = one("designationmerge", json!({"aspect": "location", "from": "+R2", "into": "+R1"}));
    assert_eq!(v["merged"][1]["from"], "+R2+CP1", "{v}");
    c.refused("execute", json!({"command": "designationremove", "params": {"aspect": "location", "code": "+R1"}}));
    let v = c.exec("designationremove", json!({"aspect": "location", "code": "+R1", "children": true}));
    assert_eq!(v["removed"], json!(["+R1", "+R1+CP1"]));
}

#[test]
fn the_set_and_conflicts_replies_read_as_their_types() {
    use crate::common::as_reply;
    use ecad_electrical::locations::commands::locations::{ConflictsReply, SetAspectReply, SetCode, SetCount};
    let mut c = writer(WRITER_SEED);
    let k = hex(&c.exec("place", json!({"symbol": "coil", "at": [50, 50]})), "device");
    let r: SetAspectReply = as_reply(c.exec("setlocation", json!({"device": k, "value": "+CP1"})));
    assert!(r.changed && r.count == SetCount::Devices { devices: 1 }, "{r:?}");
    assert!(matches!(&r.code, SetCode::Location { location: Some(l), location_key: Some(_) } if l == "+CP1"), "{r:?}");
    let r: SetAspectReply = as_reply(c.exec("setfunction", json!({"device": k, "value": "=F1"})));
    assert!(matches!(&r.code, SetCode::Function { function: Some(f), .. } if f == "=F1"), "{r:?}");
    let r: SetAspectReply = as_reply(c.exec("setfunction", json!({"device": k, "value": null})));
    assert!(matches!(r.code, SetCode::Function { function: None, function_key: None }), "{r:?}");
    let l: ConflictsReply = as_reply(c.exec("conflicts", json!({})));
    assert!(matches!(&l, ConflictsReply::List { conflicts } if conflicts.location.conflicts.is_empty()), "{l:?}");
    let s: ConflictsReply = as_reply(c.exec("conflicts", json!({"answer": "move"})));
    assert!(matches!(s, ConflictsReply::Said { changed: false, .. }), "{s:?}");
}

#[test]
fn describe_command_shows_the_set_commands() {
    crate::common::assert_described(&["setlocation", "setfunction", "conflicts"]);
}

mod hostile;
