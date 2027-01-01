//! The built-in timer symbols, placed, wired and tried through the public commands (follows "A timer" in `docs/user/simulation.md`): an
//! on-delay and an off-delay with a contact each way and a plain one beside them, how the contacts are numbered, and the example of two
//! pumps that start one after the other.

use ecad_electrical::references::devices::{classify, table};
use ecad_mcp::{EcadMcp, Options, demo};
use ecad_simulation::command::SimulateReply;
use serde_json::{Value, json};

use crate::common::{Client, as_reply, writer};

const TWO_PUMPS: &str = include_str!("../../../../../examples/two-pumps/commands.jsonl");
const TWO_PUMPS_TEST: &str = include_str!("../../../../../examples/two-pumps/test-two-pumps.json");

fn place(c: &mut Client, symbol: &str, tag: &str, at: [f64; 2]) -> Value {
    c.exec("place", json!({"symbol": symbol, "tag": tag, "at": at}))
}

fn wire(c: &mut Client, potential: &str, points: &[[f64; 2]]) {
    c.exec("wire", json!({"points": points, "potential": potential}));
}

/// A switch -S01 that feeds a coil -K01, and contacts of -K01 that each light a lamp: -H01, -H02 and so on.
fn timer(coil: &str, contacts: &[&str]) -> Client {
    let mut c = writer(0x51_0070);
    let right = 50.0 + 30.0 * contacts.len() as f64;
    for (y, potential) in [(250.0, "24V"), (150.0, "0V")] {
        place(&mut c, "terminal_block", "X01", [20.0, y]);
        wire(&mut c, potential, &[[20.0, y], [right, y]]);
    }
    place(&mut c, "sel", "S01", [50.0, 225.0]);
    place(&mut c, coil, "K01", [50.0, 180.0]);
    for (i, contact) in contacts.iter().enumerate() {
        let x = 80.0 + 30.0 * i as f64;
        place(&mut c, contact, "K01", [x, 225.0]);
        place(&mut c, "lamp", &format!("H{:02}", i + 1), [x, 180.0]);
    }
    for i in 0..=contacts.len() {
        let x = 50.0 + 30.0 * i as f64;
        wire(&mut c, "24V", &[[x, 250.0], [x, 230.0]]);
        wire(&mut c, "24V", &[[x, 220.0], [x, 185.0]]);
        wire(&mut c, "0V", &[[x, 175.0], [x, 150.0]]);
    }
    c
}

/// Runs `steps` on 24 V DC, and every one of them has to pass.
fn passes(c: &mut Client, steps: Value) -> SimulateReply {
    let test = json!({"format": "ecad-test/1", "test": "a timer", "steps": steps});
    let r: SimulateReply = as_reply(c.exec("simulate", json!({"setup": {"supply": "24 V DC"}, "test": test})));
    assert!(r.outcome.as_ref().is_some_and(|o| o.passed), "{:#?}", r.outcome);
    r
}

/// Each lamp is as `on` says, a 1 for one that is lit, and stays so for `for_ms`.
fn lamps(on: &str, for_ms: u32) -> Vec<Value> {
    let is = |on| if on == '1' { "on" } else { "off" };
    let row = |(i, on)| json!({"check": format!("-H{:02}", i + 1), "is": is(on)});
    let mut out: Vec<Value> = on.chars().enumerate().map(row).collect();
    out.push(json!({"wait_ms": for_ms}));
    out.extend(on.chars().enumerate().map(row));
    out
}

fn steps(parts: &[Vec<Value>]) -> Value {
    json!(parts.concat())
}

const OVER: &str = "-S01";

#[test]
fn an_on_delay_moves_its_delayed_contacts_after_its_time_and_the_plain_one_at_once() {
    let mut c = timer("coil_on_delay", &["no_on_delay", "nc_on_delay", "no", "nc"]);
    c.exec("givekind", json!({"device": "-K01", "kind": {"time_ms": 3000}}));
    let worked = vec![json!({"do": "press", "what": OVER}), json!({"wait_ms": 100})];
    let r = passes(
        &mut c,
        steps(&[
            lamps("0101", 500),
            worked.clone(),
            // The plain contacts moved, the delayed ones wait.
            lamps("0110", 2_700),
            vec![json!({"wait_ms": 300})],
            lamps("1010", 2_000),
            worked,
            // It goes back at once.
            lamps("0101", 4_000),
        ]),
    );
    assert!(!r.unknown.iter().any(|u| u.device == "-K01" && u.what.iter().any(|w| w.contains("Its time"))), "{:?}", r.unknown);
}

#[test]
fn an_off_delay_moves_at_once_and_goes_back_after_its_time() {
    let mut c = timer("coil_off_delay", &["no_off_delay", "nc_off_delay", "no", "nc"]);
    c.exec("givekind", json!({"device": "-K01", "kind": {"time_ms": 3000}}));
    let worked = vec![json!({"do": "press", "what": OVER}), json!({"wait_ms": 100})];
    passes(
        &mut c,
        steps(&[
            lamps("0101", 500),
            worked.clone(),
            lamps("1010", 4_000),
            worked,
            // The plain contacts went back, the delayed ones wait.
            lamps("1001", 2_700),
            vec![json!({"wait_ms": 300})],
            lamps("0101", 2_000),
        ]),
    );
}

#[test]
fn a_coil_that_is_set_to_a_pulse_closes_its_contact_for_its_time() {
    let mut c = timer("coil", &["no_pulse", "no"]);
    // Nothing says yet that it is a timer: the delayed contact never moves, and that is said.
    let worked = vec![json!({"do": "press", "what": OVER}), json!({"wait_ms": 100})];
    let r = passes(&mut c, steps(&[worked.clone(), lamps("01", 2_000)]));
    assert!(r.unknown.iter().any(|u| u.device == "-K01" && u.what.iter().any(|w| w.contains("a timer"))), "{:?}", r.unknown);

    c.exec("givekind", json!({"device": "-K01", "kind": {"is": "timer", "timing": "pulse", "time_ms": 1000}}));
    passes(&mut c, steps(&[lamps("00", 100), worked, lamps("11", 700), vec![json!({"wait_ms": 300})], lamps("01", 2_000)]));
}

/// The points of a placed symbol, as `17/18`.
fn labels(placed: &Value) -> String {
    let points = placed["connection_points"].as_array().unwrap_or_else(|| panic!("{placed}"));
    points.iter().map(|p| p["label"].as_str().unwrap()).collect::<Vec<_>>().join("/")
}

#[test]
fn a_delayed_contact_has_the_next_number_and_the_digits_of_a_delayed_one() {
    let mut c = writer(0x51_0071);
    let coil = place(&mut c, "coil_on_delay", "K01", [50.0, 200.0]);
    assert_eq!(labels(&coil), "A1/A2");
    let mut x = 50.0;
    for (symbol, want) in
        [("no_on_delay", "17/18"), ("no", "23/24"), ("nc_on_delay", "35/36"), ("nc", "41/42"), ("no_off_delay", "57/58"), ("co", "61/62/64")]
    {
        x += 30.0;
        assert_eq!(labels(&place(&mut c, symbol, "K01", [x, 200.0])), want, "{symbol}");
    }
    // They stand in the timer's contact table as a contactor's do.
    let doc = c.doc();
    let (id, _) = doc.devices().iter().next().unwrap();
    let device = classify::device(&doc, *id);
    assert!(device.head.is_some());
    let rows = table::rows(&mut ecad_electrical::references::devices::places::Places::new(&doc), &device, None);
    let listed: Vec<String> = rows.iter().map(|r| format!("{} {}", r.labels.join("/"), r.kind.upper())).collect();
    assert_eq!(listed, ["17/18 NO", "23/24 NO", "35/36 NC", "41/42 NC", "57/58 NO", "61/62/64 CO"]);
    assert!(rows.iter().all(|r| !r.place.is_empty()));
}

#[test]
fn the_second_of_two_pumps_starts_when_the_timer_has_run() {
    let mut mcp = EcadMcp::in_memory("two-pumps", 0x51_0072, Options { write: true, ..Options::default() }).unwrap();
    demo::run(&mut mcp, TWO_PUMPS).unwrap_or_else(|e| panic!("{e}"));
    let mut c = Client::new(mcp);
    let test: Value = serde_json::from_str(TWO_PUMPS_TEST).unwrap();
    let r: SimulateReply = as_reply(c.exec("simulate", json!({"test": test})));
    assert!(r.outcome.as_ref().is_some_and(|o| o.passed), "{:#?}", r.outcome);
    assert!(r.notices.is_empty() && r.behind.is_empty(), "{:?} {:?}", r.notices, r.behind);
}
