//! MCP contract: `connection_points` with a
//! type and level, `place` of a level starter, `terminalblocklabel`, `toposition`, `jumperbar` with levels,
//! a level's own label, `setprop` of `rating.*`, `strip` offers with type codes, and `strippart` of a terminal type on a
//! strip and on the project, through `execute` record the agent's transaction and are
//! refused with writes off; `stripplan`, `bom`, `checks` and `defaults {group: "Terminals"}` work
//! with writes off and record nothing.

use ecad_engine::agent::policy;
use ecad_model::{Author, ObjectRef, Op};
use serde_json::{Value, json};

use crate::common::{as_reply, writer};
use crate::mcp_contracts::{AGENT, Client, reader};
use ecad_electrical::terminal_strips::commands::levels::{TerminalblocklabelReply, TopositionReply};

const WRITER_SEED: u64 = 36;

fn hex(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap().to_string()
}

fn last_by_agent(c: &mut Client) -> (String, Vec<Op>) {
    let last = c.log().last().cloned().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    (last.label.to_string(), last.ops)
}

fn set(ops: &[Op], key: &str) -> Option<String> {
    ops.iter().find_map(|o| match o {
        Op::SetProperty { object: ObjectRef::Device(_) | ObjectRef::Project, key: k, after, .. } if k == key => after.clone(),
        // A fuse position's rating is the strip's typed field.
        Op::ModifyDevice { before, after, .. } if before.value(key) != after.value(key) => after.value(key),
        // The strip's typed data (`block_label.<p>.<n>`, `jumper_bar.<n>`, `offer`, `manufacturer_part_no.<type>`).
        Op::ModifyDevice { before, after, .. } => match (before.device_type.as_strip(), after.device_type.as_strip()) {
            (Some(b), Some(a)) if crate::common::strip_text(b, key) != crate::common::strip_text(a, key) => crate::common::strip_text(a, key),
            _ => None,
        },
        _ => None,
    })
}

#[test]
fn multi_level_terminal_block_commands_through_execute() {
    let mut c = writer(WRITER_SEED);
    for (x0, y0) in [(10, 0), (10, 100)] {
        for i in 0..3 {
            let x = x0 + 10 * i;
            c.wire_pp(json!({"points": [[x, y0], [x, y0 + 40]]}));
        }
    }
    // Levels by fence: L across the first three wires, N across the next three.
    let l = c.exec("terminalblocks", json!({"type": "LNPE", "level": "L", "from": [0, 20], "to": [40, 20]}));
    assert_eq!(last_by_agent(&mut c).0, "Place terminal level: -X01");
    let strip = hex(&l, "strip");
    c.exec("terminalblocks", json!({"strip": strip, "type": "LNPE", "level": "N", "from": [0, 120], "to": [40, 120]}));
    let (label, ops) = last_by_agent(&mut c);
    assert_eq!(label, "Place terminal level: -X01");
    assert!(
        ops.iter()
            .any(|o| matches!(o, Op::AddConnectionPoint { connection_point, .. } if connection_point.key.as_ref().map(ToString::to_string).as_deref() == Some(".2.1"))),
        "level clamp keys .n.c"
    );
    // A level starter placed on its own joins the strip at the next free position.
    let p = c.exec("place", json!({"symbol": "terminal_block_lnpe.3", "at": [200, 200], "device": strip}));
    assert_eq!(p["position"], "1", "{p}");
    assert_eq!(last_by_agent(&mut c).0, "Place terminal level: -X01");
    // Labels.
    let t = hex(&l["connection_points"][0], "connection_point");
    let r: TerminalblocklabelReply = as_reply(c.exec("terminalblocklabel", json!({"connection_point": t, "text": "1L"})));
    assert!(r.changed, "{r:?}");
    assert_eq!(set(&last_by_agent(&mut c).1, "block_label.1.1").as_deref(), Some("1L"));
    let r: TerminalblocklabelReply = as_reply(c.exec("terminalblocklabel", json!({"connection_point": t, "position": "10"})));
    assert!(r.changed);
    let same: TerminalblocklabelReply = as_reply(c.exec("terminalblocklabel", json!({"connection_point": t, "position": "10"})));
    assert!(!same.changed && same.lines.is_empty(), "{same:?}");
    let (label, ops) = last_by_agent(&mut c);
    assert_eq!(label, "Relabel position");
    assert_eq!(set(&ops, "block_label.10.1").as_deref(), Some("1L"), "the level's label moves with its position");
    c.exec("terminalblocklabel", json!({"strip": strip, "at": "2", "level": 2, "text": "2N"}));
    assert_eq!(set(&last_by_agent(&mut c).1, "block_label.2.2").as_deref(), Some("2N"));
    // Links per level, by picks and by typed positions.
    let n2 = hex(&c.exec("stripplan", json!({"strip": strip}))["strips"][0]["rows"][1], "connection_point");
    let n3 = c.exec("stripplan", json!({"strip": strip}))["strips"][0]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["label"] == "3.N")
        .map(|r| hex(r, "connection_point"))
        .unwrap();
    c.exec("jumperbar", json!({"connection_points": [n2, n3]}));
    assert_eq!(set(&last_by_agent(&mut c).1, "jumper_bar.1").as_deref(), Some("2.2-3.2"));
    c.exec("jumperbar", json!({"strip": strip, "positions": "2.1-2.2"}));
    assert_eq!(set(&last_by_agent(&mut c).1, "jumper_bar.2").as_deref(), Some("2.1-2.2"));
    // Offers by type, part per type, a project default.
    c.exec("strip", json!({"strip": strip, "offer": "2+4LNPE"}));
    assert_eq!(set(&last_by_agent(&mut c).1, "offer").as_deref(), Some("2+4LNPE"));
    c.exec("strippart", json!({"strip": strip, "item": "LNPE", "manufacturer_part_no": "LNPE-4"}));
    assert_eq!(set(&last_by_agent(&mut c).1, "manufacturer_part_no.terminal_block_lnpe").as_deref(), Some("LNPE-4"));
    c.exec("strippart", json!({"project": true, "item": "LNPE", "manufacturer_part_no": "LNPE-X"}));
    assert!(crate::common::changes_strip_defaults(&last_by_agent(&mut c).1));
    // A fuse position on a wire, its rating, and a fuse device turned into a position.
    let w = c.wire_pp(json!({"points": [[300, 0], [300, 80]]}));
    let _ = hex(&w, "wire");
    let f = c.exec("terminalblocks", json!({"strip": strip, "type": "FUSE", "from": [290, 40], "to": [310, 40]}));
    let fpos = f["connection_points"][0]["position"].as_str().unwrap().to_string();
    c.exec("setprop", json!({"device": strip, "key": format!("rating.{fpos}"), "value": "2A"}));
    assert_eq!(set(&last_by_agent(&mut c).1, &format!("rating.{fpos}")).as_deref(), Some("2 A"));
    let dev = c.exec("place", json!({"symbol": "fuse_terminal_block", "at": [250, 300]}));
    let dev = hex(&dev, "device");
    let r: TopositionReply = as_reply(c.exec("toposition", json!({"device": dev, "strip": strip})));
    assert_eq!(r.strip.hex(), strip);
    let (label, ops) = last_by_agent(&mut c);
    assert!(label.contains("\u{2192} -X01:"), "{label}");
    assert!(ops.iter().any(|o| matches!(o, Op::DeleteDevice { .. })));
    // The reads record nothing.
    let n = c.log().len();
    let plan = c.exec("stripplan", json!({"strip": strip}));
    let s = &plan["strips"][0];
    assert!(s["rows"].as_array().unwrap().iter().any(|r| r["label"] == "10.L" || r["label"] == "1L"), "{s}");
    assert!(plan["fields"].as_array().unwrap().iter().any(|f| f["key"] == "position" && f["editable"] == true));
    let bom = c.exec("bom", json!({}));
    assert!(bom["rows"].as_array().unwrap().iter().any(|r| r["manufacturer_part_no"] == "LNPE-4"), "{bom}");
    c.exec("checks", json!({"kinds": ["level-twice", "position-mixed", "level-missing", "fuse-device", "no-fuse-rating"]}));
    let d = c.exec("defaults", json!({"group": "Terminals"}));
    assert!(d.to_string().contains("terminal_block.level.separator"), "{d}");
    assert_eq!(c.log().len(), n, "reads record nothing");
}

#[test]
fn with_writes_off_the_level_writes_are_refused_and_the_reads_work() {
    let mut c = reader();
    let before = c.log();
    for (cmd, params) in [
        ("terminalblocks", json!({"type": "LNPE", "level": "L", "from": [0, 0], "to": [10, 0]})),
        ("place", json!({"symbol": "terminal_block_lnpe.2", "at": [0, 0]})),
        ("terminalblocklabel", json!({"connection_point": "1", "text": "1L"})),
        ("toposition", json!({"device": "1"})),
        ("jumperbar", json!({"connection_points": ["1", "2"]})),
        ("terminalblocklabel", json!({"strip": "1", "at": "1", "text": "x"})),
        ("setprop", json!({"device": "1", "key": "rating.1", "value": "2A"})),
        ("strippart", json!({"strip": "1", "item": "LNPE", "manufacturer_part_no": "P"})),
        ("strip", json!({"strip": "1", "offer": "12+4x3"})),
        ("strippart", json!({"project": true, "item": "LNPE", "manufacturer_part_no": "P"})),
    ] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
    c.exec("stripplan", json!({}));
    c.exec("bom", json!({}));
    c.exec("checks", json!({}));
    c.exec("defaults", json!({"group": "Terminals"}));
    assert_eq!(c.log(), before, "nothing recorded");
}

#[test]
fn describe_command_shows_the_level_commands() {
    crate::common::assert_described(&["terminalblocklabel", "toposition"]);
}
