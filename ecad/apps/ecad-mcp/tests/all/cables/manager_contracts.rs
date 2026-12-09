//! Cable manager commands through MCP: `cablenew`, `cableedit`, `cableremove`
//! and `cableslash` in assign mode record one transaction by the agent, undone by one `u`; their
//! refusals (cores in use, drawn, more wires than cores, an unknown key) write nothing; with
//! writes off every one is refused. A cable not drawn round-trips through the file.

use ecad_engine::agent::policy;
use ecad_mcp::{EcadMcp, Options};
use ecad_model::{Author, Document, Op};
use serde_json::{Value, json};

use crate::mcp_contracts::{AGENT, Client, TempDir};

fn one_by_agent(c: &mut Client, cmd: &str, params: Value, label: &str) -> (Value, Vec<Op>) {
    let before: Document = c.doc();
    let n = c.log().len();
    let v = c.exec(cmd, params.clone());
    let log = c.log();
    assert_eq!(log.len(), n + 1, "{cmd} {params}: one transaction");
    let t = log.last().unwrap();
    assert_eq!(t.author, Author::Agent(AGENT.into()), "{cmd}");
    assert_eq!(t.label, label, "{cmd}");
    let ops = t.ops.clone();
    c.exec("u", json!({}));
    assert!(c.doc() == before, "{cmd} {params}: one undo restores the document");
    c.exec("redo", json!({}));
    (v, ops)
}

fn refused_writes_nothing(c: &mut Client, cmd: &str, params: Value, words: &str) {
    let n = c.log().len();
    let m = c.refused("execute", json!({"command": cmd, "params": params}));
    assert!(m.contains(words), "{cmd} {params}: {m}");
    assert_eq!(c.log().len(), n, "{cmd} {params}: nothing recorded");
}

#[test]
fn the_cable_manager_commands_are_agent_transactions_and_refused_with_writes_off() {
    let dir = TempDir::new("lane059");
    let path = dir.file("Cables 059.ecad");
    {
        let mut c = Client::new(EcadMcp::create(&path, Options { write: true, agent: None }).unwrap());
        // Four wires to slash, and a cable not drawn with 3 cores.
        for x in [0, 10, 20, 30] {
            c.exec("wire", json!({"points": [[x, 0], [x, 50]]}));
        }
        let (v, ops) = one_by_agent(&mut c, "cablenew", json!({"cores": "3G", "to": {"gland": "M20"}}), "Create cable");
        assert!(
            matches!(ops.as_slice(), [Op::CreateCable { cable, .. }] if cable.cores.iter().all(|m| m.position == ecad_model::CorePosition::Unplaced)),
            "{ops:?}"
        );
        let k = v["cable"].as_str().unwrap().to_string();
        let (_, ops) = one_by_agent(&mut c, "cableedit", json!({"cable": k, "set": {"length": 12}}), "Edit cable");
        assert_eq!(ops.len(), 1, "{ops:?}");
        // Swapping the ends is one ModifyCable that flips the cabinet end and takes the gland to the other end.
        let (_, ops) = one_by_agent(&mut c, "cableedit", json!({"cable": k, "set": {}, "swap_ends": true}), "Edit cable");
        assert!(
            matches!(ops.as_slice(), [Op::ModifyCable { before, after, .. }]
                if before.cabinet_end == ecad_model::CableEnd::A && after.cabinet_end == ecad_model::CableEnd::B
                    && after.properties.get("gland.from").map(String::as_str) == Some("M20") && !after.properties.contains_key("gland.to")),
            "{ops:?}"
        );
        one_by_agent(&mut c, "cableedit", json!({"cable": k, "set": {}, "swap_ends": true}), "Edit cable");
        refused_writes_nothing(&mut c, "cableedit", json!({"cable": k, "set": {"colour": 1}}), "`set.colour` is not a field of `set`");
        // More wires than free cores: refused.
        refused_writes_nothing(&mut c, "cableslash", json!({"from": [-5, 25], "to": [35, 25], "cable": k}), "free cores");
        // Three wires: assigned.
        let (v, ops) = one_by_agent(&mut c, "cableslash", json!({"from": [-5, 25], "to": [25, 25], "cable": k}), "Cable slash");
        assert_eq!(v["how"], json!("assigned"), "{v}");
        // One ModifyCable for the cable, placing its three stored cores on the lines crossed.
        let placed = |c: &ecad_model::Cable| c.cores.iter().filter(|m| m.position != ecad_model::CorePosition::Unplaced).count() as isize;
        let added: Vec<isize> = ops
            .iter()
            .filter_map(|o| match o {
                Op::ModifyCable { before, after, .. } => Some(placed(after) - placed(before)),
                _ => None,
            })
            .collect();
        assert_eq!(added, vec![3], "{:?}", ops);
        refused_writes_nothing(&mut c, "cableedit", json!({"cable": k, "set": {"cores": "2G"}}), "has wires on cores");
        refused_writes_nothing(&mut c, "cableremove", json!({"cable": k}), "is drawn on");
        refused_writes_nothing(&mut c, "cableremove", json!({"cable": k, "drawn": "unassign"}), "is not a parameter of this command");
        let (v, _) = one_by_agent(&mut c, "cablenew", json!({}), "Create cable");
        let spare = v["cable"].as_str().unwrap().to_string();
        let (_, ops) = one_by_agent(&mut c, "cableremove", json!({"cable": spare}), "Remove cable");
        assert!(matches!(ops.as_slice(), [Op::DeleteCable { .. }]), "{ops:?}");
        // One cable not drawn stays, to round-trip through the file.
        c.exec("cablenew", json!({"tag": "-W09", "from": {"location": "+CAB1"}}));
        assert_eq!(c.ok("save", json!({}))["saved"], json!(true));
    }
    let (sess, _) = EcadMcp::open(&path, Options::default()).unwrap();
    let mut c = Client::new(sess);
    let doc = c.doc();
    let w09 = doc.cables().values().find(|x| x.tag() == Some("-W09")).expect("FD1: the cable not drawn round-trips");
    assert!(w09.cores.iter().all(|m| m.position == ecad_model::CorePosition::Unplaced), "stored offered cores only");
    assert!(w09.properties.contains_key("end.from.location"));
    let log = c.log();
    for (cmd, params) in [
        ("cablenew", json!({})),
        ("cableedit", json!({"cable": "-W09", "set": {"length": 5}})),
        ("cableedit", json!({"cable": "-W09", "set": {}, "swap_ends": true})),
        ("cableremove", json!({"cable": "-W09"})),
        ("cableslash", json!({"from": [-5, 40], "to": [35, 40], "cable": "-W09"})),
    ] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
    assert_eq!(c.log(), log, "nothing recorded with writes off");
}

/// `describe_command` shows each cable command's params and reply, and the replies through `execute` read as their
/// types: what an agent gets is what the type says.
#[test]
fn the_cable_commands_describe_and_answer_as_their_types() {
    use ecad_electrical::cables::commands::cables::{CableeditReply, CablenewReply, CableremoveReply};
    use ecad_engine::cables::commands::{CableaddReply, CablecoreReply, CableslashReply, CableviewReply};
    let dir = TempDir::new("cables-typed");
    let mut c = Client::new(EcadMcp::create(&dir.file("Typed.ecad"), Options { write: true, agent: None }).unwrap());
    for id in ["cablenew", "cableedit", "cableremove", "cableslash", "cableadd", "cablecore", "cablefan", "cableview", "canvassheet"] {
        let d = c.ok("describe_command", json!({"id": id}));
        assert!(d["params"].is_object() && d["reply"].is_object(), "{id}: {d}");
    }
    for x in [0, 10, 20, 30] {
        c.exec("wire", json!({"points": [[x, 0], [x, 50]]}));
    }
    // A wire between two device points, to add to a cable.
    c.exec("place", json!({"symbol": "terminal_block", "at": [60, -40], "tag": "X1"}));
    c.exec("place", json!({"symbol": "terminal_block", "at": [100, -40], "tag": "X2"}));
    let loose: ecad_engine::wires::commands::WireReply = serde_json::from_value(c.exec("wire", json!({"points": [[60, -40], [100, -40]]}))).unwrap();
    let made: CablenewReply = serde_json::from_value(c.exec("cablenew", json!({"cores": "3G"}))).unwrap();
    let edited: CableeditReply = serde_json::from_value(c.exec("cableedit", json!({"cable": made.cable.hex(), "set": {"length": 12}}))).unwrap();
    assert!(edited.written && edited.changed == ["length"], "{edited:?}");
    let assigned: CableslashReply =
        serde_json::from_value(c.exec("cableslash", json!({"from": [-5, 25], "to": [25, 25], "cable": made.cable.hex()}))).unwrap();
    assert!(
        matches!(&assigned, CableslashReply::Assigned { wires: conductors, lines, cores, .. } if conductors.len() + lines.len() == 3 && cores.len() == 3),
        "{assigned:?}"
    );
    let all: CablecoreReply = serde_json::from_value(c.exec("cablecore", json!({"cable": made.cable.hex(), "cores": ["1", "2", "3"]}))).unwrap();
    assert!(matches!(all, CablecoreReply::All { changed: true, .. }), "{all:?}");
    let views: CableviewReply = serde_json::from_value(c.exec("cableview", json!({}))).unwrap();
    assert!(matches!(&views, CableviewReply::All { views } if views.contains_key(&made.cable)), "{views:?}");
    let new: CableslashReply = serde_json::from_value(c.exec("cableslash", json!({"from": [25, 10], "to": [35, 10]}))).unwrap();
    let CableslashReply::New { cable, wires: conductors, lines, .. } = new else { panic!("{new:?}") };
    assert_eq!(conductors.len() + lines.len(), 1, "one line crossed");
    let wire = loose.wire.expect("a wire");
    let added: CableaddReply = serde_json::from_value(c.exec("cableadd", json!({"wires": [wire.hex()], "cable": cable.hex()}))).unwrap();
    assert_eq!(added.cable, cable);
    let spare: CablenewReply = serde_json::from_value(c.exec("cablenew", json!({}))).unwrap();
    let removed: CableremoveReply = serde_json::from_value(c.exec("cableremove", json!({"cable": spare.cable.hex()}))).unwrap();
    assert!(removed.removed && removed.cable == spare.cable, "{removed:?}");
}
