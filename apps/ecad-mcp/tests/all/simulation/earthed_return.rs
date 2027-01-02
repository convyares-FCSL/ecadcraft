//! 0 V joined to earth by a plain wire (docs/user/checks/nets.md, "Mixed potentials in one net"): each keeps its own name, colour and size
//! on its side, the checks say where the two meet, and a trial sees an earthed 0 V, not a supply that is shorted.

use ecad_simulation::command::SimulateReply;
use serde_json::{Value, json};

use crate::common::{Client, as_reply, writer};

/// How the earthing wire is drawn.
#[derive(Clone, Copy, Debug)]
enum Drawn {
    /// Down on to the 0 V line, with no potential named.
    Plain,
    /// The same with PE named.
    NamedPe,
    /// By the two points it joins.
    Connected,
}

/// A 24 V supply with its PE, a lamp on a terminal and an earth terminal, and the wire from that to 0 V.
fn earthed(drawn: Drawn) -> Client {
    let mut c = writer(0x0e_a271);
    for (symbol, at, tag) in [
        ("psu", [100, 195], "G01"),
        ("terminal_block_pe", [135, 235], "X01"),
        ("terminal_block_pe", [200, 235], "X01"),
        ("lamp", [250, 145], "P01"),
        ("terminal_block", [95, 245], "X02"),
        ("terminal_block", [100, 245], "X02"),
    ] {
        c.exec("place", json!({"symbol": symbol, "at": at, "tag": tag}));
    }
    for (points, potential) in [
        (json!([[95, 245], [95, 205]]), "L1"),
        (json!([[100, 245], [100, 205]]), "N"),
        (json!([[135, 275], [135, 235]]), "PE"),
        (json!([[135, 235], [135, 220], [105, 220], [105, 205]]), "PE"),
        (json!([[135, 260], [200, 260], [200, 235]]), "PE"),
        (json!([[100, 190], [100, 160], [250, 160], [250, 150]]), "24V"),
        (json!([[105, 190], [105, 175], [300, 175], [300, 130], [250, 130], [250, 140]]), "0V"),
    ] {
        c.exec("wire", json!({"points": points, "potential": potential}));
    }
    match drawn {
        Drawn::Plain => c.exec("wire", json!({"points": [[200, 235], [200, 175]]})),
        Drawn::NamedPe => c.exec("wire", json!({"points": [[200, 235], [200, 175]], "potential": "PE"})),
        Drawn::Connected => c.exec("connectpoints", json!({"from": "-X01:2", "to": "-G01:-"})),
    };
    c
}

fn rows(c: &mut Client, command: &str, key: &str) -> Vec<Value> {
    c.exec(command, json!({}))[key].as_array().unwrap().clone()
}

/// Each wire as `from to potential colour size`, in order.
fn wires(c: &mut Client) -> Vec<String> {
    let said = |r: &Value, k: &str| r[k].as_str().unwrap_or("-").to_string();
    let row = |r: &Value| ["from", "to", "potential", "colour", "cross_section"].map(|k| said(r, k)).join(" ");
    let mut out: Vec<String> = rows(c, "wirelist", "rows").iter().map(row).collect();
    out.sort();
    out
}

#[test]
fn a_plain_wire_from_pe_to_0v_keeps_the_two_apart() {
    for drawn in [Drawn::Plain, Drawn::NamedPe, Drawn::Connected] {
        let mut c = earthed(drawn);
        let wires = wires(&mut c);
        let joining = |w: &&String| w.contains("-X01:2") && w.contains("-G01:-");
        assert_eq!(
            wires.iter().filter(joining).filter(|w| w.contains(" PE GN/YE ")).count(),
            1,
            "{drawn:?}: the earthing wire is an earth wire: {wires:#?}"
        );
        let of_lamp: Vec<&String> = wires.iter().filter(|w| w.contains("-P01") && w.contains("-G01:-")).collect();
        assert!(matches!(of_lamp.as_slice(), [w] if w.contains(" 0V ") && !w.contains("GN/YE")), "{drawn:?}: {wires:#?}");
        let earth = |w: &&String| w.contains("GN/YE");
        assert!(wires.iter().filter(earth).all(|w| w.contains(" PE ")), "{drawn:?}: {wires:#?}");
        assert_eq!(wires.iter().filter(earth).count(), 3, "{drawn:?}: to the supply, to the terminal, and to 0 V: {wires:#?}");

        let told: Vec<Value> = rows(&mut c, "checks", "checks").into_iter().filter(|r| r["kind"] == "mixed-potentials").collect();
        assert!(matches!(told.as_slice(), [r] if r["which"] == "0V is earthed at -G01:-"), "{drawn:?}: {told:#?}");
    }
}

/// 0 V on earth is how it is meant; 24 V on earth is then a short circuit of the supply.
#[test]
fn a_trial_sees_an_earthed_0v_and_no_short() {
    let mut c = earthed(Drawn::Plain);
    let run = |c: &mut Client| -> SimulateReply { as_reply(c.exec("simulate", json!({"run_ms": 500, "setup": {"supply": "1~ 230 V"}}))) };
    let fine = run(&mut c);
    assert!(fine.notices.is_empty(), "{:?}", fine.notices);
    let lamp = fine.devices.iter().find(|d| d.device == "-P01").unwrap();
    assert!(lamp.state.contains("lit") || lamp.state.contains("on"), "{lamp:?}");
}
