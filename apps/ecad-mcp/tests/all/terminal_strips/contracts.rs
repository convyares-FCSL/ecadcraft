//! MCP contract: `place` of a terminal block
//! on a wire, `connection_points`, `bridge`, `setprop` with `connection_points`, `cores` and a strip's `numbering`, and `newpage` of a
//! terminal strip plan through `execute` record the agent's transaction and are refused with writes
//! off; `stripplan`, `cablecores`, `cablelist` and `checks` work with writes off and record
//! nothing.

use ecad_engine::agent::policy;
use ecad_model::{Author, Op};
use serde_json::{Value, json};

use crate::common::writer;
use crate::mcp_contracts::{AGENT, Client, reader};

const WRITER_SEED: u64 = 28;

fn hex(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap().to_string()
}

fn last_by_agent(c: &mut Client) -> (String, Vec<Op>) {
    let last = c.log().last().cloned().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    (last.label.to_string(), last.ops)
}

#[test]
fn terminal_strip_commands_through_execute() {
    let mut c = writer(WRITER_SEED);
    let mut wires = Vec::new();
    for x in [100, 120, 140] {
        let w = c.wire_pp(json!({"points": [[x, 200], [x, 100]]}));
        wires.push(hex(&w, "wire"));
    }
    let slash = c.exec("cableslash", json!({"from": [90, 120], "to": [150, 120], "tag": "-W01"}));
    let cable = hex(&slash, "cable");
    // A terminal on a wire: split in one transaction, by the agent.
    let t = c.exec("place", json!({"symbol": "terminal_block", "at": [100, 170]}));
    assert!(t["split"].is_object(), "{t}");
    let (label, ops) = last_by_agent(&mut c);
    assert_eq!(label, "Place terminal block: -X01");
    assert!(ops.iter().any(|o| matches!(o, Op::CreateWire { .. })));
    let strip = hex(&t, "device");
    // Place Terminals on the other two.
    let f = c.exec("terminalblocks", json!({"strip": strip, "from": [110, 170], "to": [150, 170]}));
    assert_eq!(f["message"], "Placed -X01:2\u{2026}3 on 2 wires.", "{f}");
    assert_eq!(last_by_agent(&mut c).0, "Place terminals: -X01");
    let terms: Vec<String> = f["connection_points"].as_array().unwrap().iter().map(|x| hex(x, "connection_point")).collect();
    // A bridge.
    let b = c.exec("bridge", json!({"from": terms[0], "to": terms[1]}));
    assert_eq!(b["bridge"], true);
    assert_eq!(last_by_agent(&mut c).0, "Bridge -X01:2\u{2013}3");
    // Terminal numbering through the renumber planner: preview reads, apply records.
    let n = c.log().len();
    let pv = c.exec("renumber", json!({"kind": "terminal_blocks", "preview": true}));
    assert_eq!(pv["rows"].as_array().unwrap().len(), 3, "{pv}");
    assert_eq!(c.log().len(), n, "a preview records nothing");
    c.exec("renumber", json!({"kind": "terminal_blocks", "start": 5}));
    let (label, ops) = last_by_agent(&mut c);
    assert_eq!(label, "Renumber terminal blocks");
    assert!(ops.iter().any(|o| matches!(o, Op::AddConnectionPoint { connection_point, .. } if connection_point.label.as_deref() == Some("5"))));
    // The offers: the offer, and the spares it puts on the strip's list, are changes to the strip alone, and the PE type is copied with them.
    c.exec("strip", json!({"strip": strip, "offer": "8+1PE"}));
    let ops = last_by_agent(&mut c).1;
    let (copies, strips): (Vec<&Op>, Vec<&Op>) = ops.iter().partition(|o| crate::common::copies_a_terminal_type(o));
    assert!(copies.len() == 1 && strips.iter().all(|o| matches!(o, Op::ModifyDevice { .. })), "{ops:?}");
    assert!(crate::common::changes_strip(&ops, "offer"), "{ops:?}");
    c.exec("setprop", json!({"cable": cable, "key": "cores", "value": "5G"}));
    assert!(
        matches!(&last_by_agent(&mut c).1[..], [Op::ModifyCable { after, .. }] if after.offer.as_ref().map(ToString::to_string).as_deref() == Some("5G"))
    );
    // The strip's terminal numbering: one ModifyDevice by the agent (with the wire numbers it moves).
    c.exec("setprop", json!({"device": strip, "key": "numbering", "value": "new_number"}));
    let (_, ops) = last_by_agent(&mut c);
    assert!(
        ops.iter().any(|o| matches!(o, Op::ModifyDevice { after, .. } if matches!(&after.device_type, ecad_model::DeviceType::TerminalStrip(s) if s.numbering == ecad_model::objects::devices::TerminalNumbering::NewNumber))),
        "{ops:?}"
    );
    // A terminal plan page.
    let page = c.exec("newpage", json!({"generated": "terminal_blocks", "strip": strip}));
    assert!(page["page"].is_string(), "{page}");
    assert_eq!(last_by_agent(&mut c).0, "New page: 2");
    // The reads record nothing.
    let n = c.log().len();
    let plan = c.exec("stripplan", json!({}));
    assert_eq!(plan["strips"][0]["offered"], "8+1PE", "{plan}");
    assert_eq!(plan["strips"][0]["rows"].as_array().unwrap().len(), 9, "8 feed-through and 1 PE");
    let cores = c.exec("cablecores", json!({"cable": cable}));
    assert_eq!(cores["used"], 3, "{cores}");
    assert_eq!(cores["spare"], json!(["4", "GNYE"]));
    let list = c.exec("cablelist", json!({}));
    assert_eq!(list["rows"][0]["spare_text"], "2 (4, GNYE)", "{list}");
    let checks = c.exec("checks", json!({"kinds": ["too-many-terminal-blocks", "too-many-cores", "core-twice", "terminal-block-twice"]}));
    assert_eq!(checks["checks"], json!([]), "{checks}");
    // The cable's cores are typed, so no required-blank row counts a cable with no cores.
    let blanks = c.exec("checks", json!({"kinds": ["required-blank"]}));
    assert!(blanks["checks"].as_array().unwrap().iter().all(|r| r["which"] != json!("1 cable has no Cores")), "{blanks}");
    assert_eq!(c.log().len(), n, "reads record nothing");
}

#[test]
fn with_writes_off_the_strip_writes_are_refused_and_the_reads_work() {
    let mut c = reader();
    let before = c.log();
    for (cmd, params) in [
        ("place", json!({"symbol": "terminal_block", "at": [0, 0]})),
        ("terminalblocks", json!({"from": [0, 0], "to": [10, 0]})),
        ("bridge", json!({"from": "00000000000000000000000000000001", "to": "00000000000000000000000000000002"})),
        ("strip", json!({"strip": "00000000000000000000000000000001", "offer": "12"})),
        ("setprop", json!({"cable": "00000000000000000000000000000001", "key": "cores", "value": "7G"})),
        ("setprop", json!({"device": "00000000000000000000000000000001", "key": "numbering", "value": "new_number"})),
        ("stripposition", json!({"strip": "00000000000000000000000000000001", "edit": "type", "at": "1", "type": "pe"})),
        ("terminalblocklabel", json!({"strip": "00000000000000000000000000000001", "at": ["1", "2"], "position": "5"})),
        ("newpage", json!({"generated": "terminal_blocks"})),
        ("renumber", json!({"kind": "terminal_blocks"})),
    ] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
    let plan = c.exec("stripplan", json!({}));
    assert_eq!(plan["strips"], json!([]));
    let m = c.refused("execute", json!({"command": "cablecores", "params": {"cable": "00000000000000000000000000000001"}}));
    assert!(m.contains("No such cable."), "{m}");
    c.exec("cablelist", json!({}));
    c.exec("checks", json!({}));
    assert_eq!(c.log(), before, "nothing recorded");
}

/// Several terminals given another type, numbered on, and made levels and back: each is one transaction by the agent.
#[test]
fn an_agent_changes_several_terminals_in_one_transaction() {
    let mut c = writer(WRITER_SEED);
    for x in [100, 120, 140] {
        c.wire_pp(json!({"points": [[x, 200], [x, 100]]}));
    }
    let strip = hex(&c.exec("terminalblocks", json!({"from": [90, 170], "to": [150, 170]})), "strip");
    for (cmd, params, label) in [
        ("stripposition", json!({"edit": "type", "at": ["2", "3"], "type": "fuse"}), "Make -X01:2, 3 a fuse terminal"),
        ("stripposition", json!({"edit": "type", "at": ["2", "3"], "type": "feed-through"}), "Make -X01:2, 3 a feed-through terminal"),
        ("stripposition", json!({"edit": "demote", "at": ["2", "3"]}), "Make -X01:2, 3 levels"),
        ("stripposition", json!({"edit": "promote", "at": ["1"], "level": 3}), "Make level 3 of -X01:1 a terminal"),
        ("terminalblocklabel", json!({"at": ["1", "2"], "position": "5"}), "Relabel positions: -X01"),
    ] {
        let mut params = params;
        params["strip"] = json!(strip);
        let n = c.log().len();
        c.exec(cmd, params);
        assert_eq!(last_by_agent(&mut c).0, label);
        assert_eq!(c.log().len(), n + 1, "{label}");
    }
}

/// `describe_command` shows each strip command's params and reply, and the replies through `execute` read as their
/// types: what an agent gets is what the type says.
#[test]
fn the_strip_commands_describe_and_answer_as_their_types() {
    use ecad_electrical::cables::commands::cores::CablecoresReply;
    use ecad_electrical::terminal_strips::commands::accessories::{AccessoryReply, JumperReply};
    use ecad_electrical::terminal_strips::commands::levels::TerminalblocklabelReply;
    use ecad_electrical::terminal_strips::commands::place_blocks::TerminalBlocksReply;
    use ecad_electrical::terminal_strips::commands::plan::{PlanRow, StripplanReply};
    use ecad_engine::terminal_strips::commands::BridgeReply;
    fn read<T: ecad_electrical::commands::run::Reply>(v: Value) -> T {
        serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{e}: {v}"))
    }
    let mut c = writer(WRITER_SEED);
    for id in ["terminalblocks", "bridge", "stripplan", "cablecores", "accessory", "jumperbar", "terminalblocklabel", "toposition"] {
        let d = c.ok("describe_command", json!({"id": id}));
        assert!(d["params"].is_object() && d["reply"].is_object(), "{id}: {d}");
    }
    for x in [100, 120, 140] {
        c.wire_pp(json!({"points": [[x, 200], [x, 100]]}));
    }
    let slash = c.exec("cableslash", json!({"from": [90, 120], "to": [150, 120], "tag": "-W01"}));
    let placed: TerminalBlocksReply = read(c.exec("terminalblocks", json!({"from": [90, 170], "to": [150, 170]})));
    assert_eq!(placed.connection_points.len(), 3, "{placed:?}");
    let strip = placed.strip.hex();
    let (a, b) = (placed.connection_points[0].connection_point, placed.connection_points[1].connection_point);
    let bridged: BridgeReply = read(c.exec("bridge", json!({"from": a.hex(), "to": b.hex()})));
    assert!(bridged.bridge && bridged.changed, "{bridged:?}");
    let acc: AccessoryReply = read(c.exec("accessory", json!({"strip": strip, "at": "start", "items": "end_stop"})));
    assert!(acc.changed, "{acc:?}");
    let jumper: JumperReply = read(c.exec("jumperbar", json!({"strip": strip, "positions": "2-3"})));
    assert!(jumper.changed && jumper.positions.is_some(), "{jumper:?}");
    let label: TerminalblocklabelReply = read(c.exec("terminalblocklabel", json!({"strip": strip, "at": "1", "position": "9"})));
    assert!(label.changed, "{label:?}");
    let plan: StripplanReply = read(c.exec("stripplan", json!({})));
    let rows = &plan.strips[0].rows;
    assert!(rows.iter().any(|r| matches!(r, PlanRow::Accessory(_))), "{rows:?}");
    assert_eq!(rows.iter().filter(|r| matches!(r, PlanRow::TerminalBlock(_))).count(), 3, "{rows:?}");
    let cores: CablecoresReply = read(c.exec("cablecores", json!({"cable": hex(&slash, "cable")})));
    assert_eq!(cores.cores.len() + cores.over.len(), 3, "{cores:?}");
}

/// A two-deck sensor terminal is labelled position, deck and potential (`2.1S`, `2.2+`), a one-deck one position
/// and potential (`1.+`); an agent relabels a level with `terminalblocklabel`, and a name that is no command is
/// refused as such, with the command it may mean.
#[test]
fn sensor_levels_are_labelled_by_deck_and_an_agent_relabels_them() {
    let mut c = writer(WRITER_SEED);
    for x in [100, 120, 140] {
        c.wire_pp(json!({"points": [[x, 200], [x, 100]]}));
    }
    let one = c.exec("terminalblocks", json!({"type": "SEN", "level": "+", "position": "1", "from": [90, 170], "to": [110, 170]}));
    assert_eq!(one["connection_points"][0]["label"], "1.+", "{one}");
    let strip = hex(&one, "strip");
    let s = c.exec("terminalblocks", json!({"strip": strip, "type": "SEN2", "level": "1S", "position": "2", "from": [115, 170], "to": [125, 170]}));
    assert_eq!(s["connection_points"][0]["label"], "2.1S", "{s}");
    let p = c.exec("terminalblocks", json!({"strip": strip, "type": "SEN2", "level": "2+", "position": "2", "from": [135, 170], "to": [145, 170]}));
    assert_eq!(p["connection_points"][0]["label"], "2.2+", "{p}");
    // The old name is no command; the refusal names the one that relabels.
    let m = c.refused("execute", json!({"command": "termlabel", "params": {}}));
    assert!(m.contains("not a command") && m.contains("Did you mean terminalblocklabel?"), "{m}");
    let t = hex(&s["connection_points"][0], "connection_point");
    c.exec("terminalblocklabel", json!({"connection_point": t, "text": "2.1SIG"}));
    let doc = c.doc();
    let id = serde_json::from_value(json!(t)).unwrap();
    assert_eq!(ecad_electrical::terminal_strips::terminal_blocks::shown_label(&doc, id).as_deref(), Some("2.1SIG"));
    assert!(!last_by_agent(&mut c).1.is_empty());
}
