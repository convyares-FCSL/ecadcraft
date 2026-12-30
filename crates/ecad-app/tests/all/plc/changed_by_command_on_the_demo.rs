//! On the demo project, a value a command changes shows in the PLC workspace at once: what the open view shows after
//! each command is what it shows when it reads everything again.

use super::counts_on_the_demo::{H, controller, demo, node, pick, run, slot, view};
use crate::canvas::mouse::Deltas;
use ecad_model::DeviceId;
use ecad_widgets::table::{TableSource, Words};
use serde_json::json;

/// Every word the workspace shows, one to a line: the nodes, the network table, the slots, and the picked slot's
/// channels, then every slot's.
fn shown(h: &mut H) -> Vec<String> {
    let mut out = Vec::new();
    for all in [false, true] {
        h.state_mut().dialogs.reports.as_mut().unwrap().io.all_slots = all;
        h.run_steps(4);
        let v = view(h);
        for (k, c) in v.source.keys().iter().flat_map(|k| v.source.columns().iter().map(move |c| (k, c))) {
            let cell = v.source.cell(*k, c.id);
            out.push(format!("{all} channel {} {}: {}", k.1, c.title, cell.text(&Words::default())));
        }
        out.extend(v.strip.iter().map(|t| format!("{t:?}")));
        out.extend(v.picks.iter().map(|p| format!("{p:?}")));
        out.extend(v.net.rows.iter().map(|r| format!("{r:?}")));
        out.extend([v.totals.clone(), v.slots_line.clone(), format!("{:?}", v.head), format!("{:?}", v.node_net)]);
    }
    h.state_mut().dialogs.reports.as_mut().unwrap().io.all_slots = false;
    h.run_steps(4);
    out
}

/// Slot `c`'s tile picked.
fn select(h: &mut H, c: DeviceId) {
    let at = view(h).tiles.iter().position(|t| t.slot() == Some(c)).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().io.select(at);
    h.run_steps(4);
}

#[test]
fn what_a_command_changes_shows_in_the_plc_workspace_at_once() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas);
    let n = node(&mut h, "plccpu", 8);
    let cpu = controller(&mut h, n);
    let di = slot(&mut h, &n, "plcdi", 8);
    let dq = slot(&mut h, &n, "plcdq", 8);
    let ai = slot(&mut h, &n, "plcai", 4);
    let ao = slot(&mut h, &n, "plcao", 4);
    let iol = slot(&mut h, &n, "plciol", 4);
    let cm = run(&mut h, "plcadd", json!({"symbol": "plccm", "node": n.hex()})).unwrap();
    let cm = DeviceId::parse(cm["device"].as_str().unwrap()).unwrap();
    // One drawn: a type changes on a drawn slot only, and its page's number shows.
    let page = run(&mut h, "newpage", json!({"title": "Outputs"})).unwrap()["page"].as_str().unwrap().to_string();
    let drawn = run(&mut h, "place", json!({"symbol": "plcdi", "at": [100, 100]})).unwrap();
    let drawn = DeviceId::parse(drawn["device"].as_str().unwrap()).unwrap();
    run(&mut h, "plcslot", json!({"slot": drawn.hex(), "node": n.hex(), "slot_number": 7})).unwrap();
    run(&mut h, "plcchannels", json!({"slot": drawn.hex(), "rest": true, "at": [100, 200]})).unwrap();
    pick(&mut h, n);

    let prop = |d: DeviceId, key: &str, value: &str| ("setprop", json!({"device": d.hex(), "key": key, "value": value}));
    let project = |key: &str, value: &str| ("setdefault", json!({"key": key, "value": value}));
    let changes = [
        (ai, prop(ai, "plc.signal", "0..10 V")),
        (di, prop(di, "plc.signal", "ac230v")),
        (di, prop(di, "description", "Door switches")),
        (di, project("plc.slot.tag", "own")),
        (di, prop(di, "tag", "-A77")),
        (di, prop(di, "plc.channels", "6")),
        (di, prop(di, "plc.channel.first", "1")),
        (dq, prop(dq, "plc.safety_rated", "yes")),
        (dq, prop(dq, "plc.addr.start.output", "40")),
        (ai, prop(ai, "plc.address.analog.bytes", "4")),
        (cm, ("networkconnection", json!({"device": cm.hex(), "connection": 1, "network": "profibus"}))),
        (cpu, ("networkconnection", json!({"device": cpu.hex(), "connection": 1, "name": "Line 1"}))),
        (cpu, ("networkconnection", json!({"device": cpu.hex(), "connection": 1, "address": "192.168.0.10"}))),
        (n, prop(n, "plc.slots", "12")),
        (n, prop(n, "plc.address.start.input", "20")),
        (n, prop(n, "tag", "-N77")),
        (cpu, prop(cpu, "description", "Main controller")),
        (di, ("plcchannel", json!({"slot": di.hex(), "channel": 2, "text": "Door closed", "plc_variable": "Door_Closed", "address": "I9.1"}))),
        (di, ("plcchannel", json!({"slot": di.hex(), "channel": 3, "not_used": true}))),
        (di, ("plcchannel", json!({"slot": di.hex(), "channel": 4, "kind": "AI", "signal": "Pt100"}))),
        (ao, ("plcchannel", json!({"slot": ao.hex(), "channel": 0, "safe": "4 mA"}))),
        (di, ("plcaddress", json!({"slot": di.hex(), "style": "slot"}))),
        (dq, ("plcaddress", json!({"node": n.hex(), "style": "iec"}))),
        (iol, ("plcslot", json!({"slot": iol.hex(), "slot_number": 8}))),
        (drawn, ("plctype", json!({"slot": drawn.hex(), "plc_type": "dq"}))),
        (drawn, ("pageprops", json!({"page": page, "number": "77"}))),
        (ao, project("plc.safe.ao", "min")),
        (ao, project("plc.address.analog.bytes", "4")),
        (iol, project("plc.address.iol.bytes", "8")),
        (ao, project("plc.channel.first", "1")),
    ];
    let mut stale = Vec::new();
    for (on, (cmd, p)) in changes {
        if on != n {
            select(&mut h, on);
        }
        let before = shown(&mut h);
        run(&mut h, cmd, p.clone()).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
        let at_once = shown(&mut h);
        h.state_mut().dialogs.reports.as_mut().unwrap().io.invalidate();
        h.run_steps(4);
        let read_again = shown(&mut h);
        assert_ne!(read_again, before, "{cmd} {p} changes nothing shown: it tests nothing");
        if let Some((a, b)) = at_once.iter().zip(&read_again).find(|(a, b)| a != b) {
            stale.push(format!("{cmd} {p}\n  shows {a}\n  is    {b}"));
        }
        assert_eq!(at_once.len(), read_again.len(), "{cmd} {p}");
    }
    assert!(stale.is_empty(), "left as it was:\n{}", stale.join("\n"));
}
