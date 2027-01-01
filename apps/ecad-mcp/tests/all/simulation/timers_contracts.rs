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
    fed(["24V", "0V"], coil, contacts)
}

/// As [`timer`], between two potentials.
fn fed([plus, zero]: [&str; 2], coil: &str, contacts: &[&str]) -> Client {
    let mut c = writer(0x51_0070);
    let right = 50.0 + 30.0 * contacts.len() as f64;
    for (y, potential) in [(250.0, plus), (150.0, zero)] {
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
        wire(&mut c, plus, &[[x, 250.0], [x, 230.0]]);
        wire(&mut c, plus, &[[x, 220.0], [x, 185.0]]);
        wire(&mut c, zero, &[[x, 175.0], [x, 150.0]]);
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

/// A pulse and a flash are all that such a timer gives: its plain contacts follow that, and not its coil.
#[test]
fn the_plain_contacts_of_a_pulse_or_a_flashing_timer_follow_what_it_gives() {
    let worked = || vec![json!({"do": "press", "what": OVER}), json!({"wait_ms": 100})];
    let mut c = timer("coil_pulse", &["no", "nc"]);
    prop(&mut c, "timer.time", json!("1 s"));
    let later = vec![json!({"wait_ms": 300})];
    passes(&mut c, steps(&[lamps("01", 100), worked(), lamps("10", 700), later.clone(), lamps("01", 2_000), worked(), lamps("01", 2_000)]));
    // On for the first half of its time, off for the second.
    c.exec("givekind", json!({"device": "-K01", "kind": {"is": "timer", "timing": "flashing", "time_ms": 1000}}));
    passes(&mut c, steps(&[lamps("01", 100), worked(), lamps("10", 200), later.clone(), lamps("01", 200), later, lamps("10", 100)]));
}

/// The contacts of a relay that changes over at each pulse stay where the last one put them; an AC coil moves its contacts as any does.
#[test]
fn the_plain_contacts_of_other_relays_follow_what_they_do() {
    let worked = || vec![json!({"do": "press", "what": OVER}), json!({"wait_ms": 200})];
    let mut c = timer("coil", &["no", "nc"]);
    c.exec("givekind", json!({"device": "-K01", "kind": {"is": "pulse_relay"}}));
    passes(&mut c, steps(&[lamps("01", 100), worked(), lamps("10", 500), worked(), lamps("10", 500), worked(), lamps("01", 500)]));
    let mut c = fed(["L1", "N"], "coil_ac", &["no", "nc"]);
    let test =
        json!({"format": "ecad-test/1", "test": "ac", "steps": steps(&[lamps("01", 100), worked(), lamps("10", 500), worked(), lamps("01", 500)])});
    let r: SimulateReply = as_reply(c.exec("simulate", json!({"setup": {"supply": "1~ 230 V"}, "test": test})));
    assert!(r.outcome.as_ref().is_some_and(|o| o.passed), "{:#?}", r.outcome);
}

/// A relay that latches, -K01, whose coils are `coils`, each fed by a push button, -S01 and -S02, with an NO contact that lights -H01 and an
/// NC that lights -H02.
fn latching(coils: &[&str]) -> Client {
    let mut c = writer(0x51_0071);
    let right = 50.0 + 30.0 * (coils.len() + 1) as f64;
    for (y, potential) in [(250.0, "24V"), (150.0, "0V")] {
        place(&mut c, "terminal_block", "X01", [20.0, y]);
        wire(&mut c, potential, &[[20.0, y], [right, y]]);
    }
    let fed = coils.iter().enumerate().map(|(i, coil)| ("pbno", format!("S{:02}", i + 1), *coil, "K01".to_string()));
    let lit = ["no", "nc"].into_iter().enumerate().map(|(i, contact)| (contact, "K01".to_string(), "lamp", format!("H{:02}", i + 1)));
    for (i, (over, of_over, under, of_under)) in fed.chain(lit).enumerate() {
        let x = 50.0 + 30.0 * i as f64;
        place(&mut c, over, &of_over, [x, 225.0]);
        place(&mut c, under, &of_under, [x, 180.0]);
        wire(&mut c, "24V", &[[x, 250.0], [x, 230.0]]);
        wire(&mut c, "24V", &[[x, 220.0], [x, 185.0]]);
        wire(&mut c, "0V", &[[x, 175.0], [x, 150.0]]);
    }
    c
}

fn pulse(button: &str) -> Vec<Value> {
    vec![json!({"do": "press", "what": button}), json!({"wait_ms": 200}), json!({"do": "let_go", "what": button}), json!({"wait_ms": 200})]
}

/// "A latching relay": nothing is typed, and the symbols say which coil sets and which resets.
#[test]
fn a_pulse_at_set_latches_and_a_pulse_at_reset_lets_go() {
    for coils in [["coil_set", "coil_reset"], ["coil_reset", "coil_set"]] {
        let mut c = latching(&coils);
        let [set, reset] = if coils[0] == "coil_set" { ["-S01", "-S02"] } else { ["-S02", "-S01"] };
        let r = passes(
            &mut c,
            steps(&[
                lamps("01", 100),
                pulse(set),
                lamps("10", 2_000),
                pulse(set),
                lamps("10", 100),
                pulse(reset),
                lamps("01", 2_000),
                pulse(set),
                lamps("10", 100),
            ]),
        );
        assert!(r.notices.is_empty(), "{:?}", r.notices);
        let of_relay: Vec<_> = r.unknown.iter().filter(|u| u.device == "-K01").flat_map(|u| &u.what).collect();
        assert!(!of_relay.iter().any(|w| w.contains("lets nothing through")), "{of_relay:?}");
    }
}

#[test]
fn with_both_coils_on_reset_wins_and_the_trial_says_so() {
    let mut c = latching(&["coil_set", "coil_reset"]);
    let press = |button: &str| vec![json!({"do": "press", "what": button}), json!({"wait_ms": 200})];
    let r = passes(&mut c, steps(&[press("-S01"), lamps("10", 200), press("-S02"), lamps("01", 1_000)]));
    let said: Vec<String> = r.notices.iter().map(|n| format!("{n:?}")).collect();
    assert!(matches!(said.as_slice(), [one] if one.contains("-K01") && one.contains("reset wins")), "{said:?}");
}

/// The two coils may have one common point: a symbol of one's own that gives the lower point of the reset coil the label A2 shows the A2 of
/// the set coil again.
#[test]
fn the_two_coils_can_share_one_point() {
    let mut c = latching(&["coil_set"]);
    let of = ecad_electrical::symbols::catalogue::by_key("coil_reset").unwrap().id.hex();
    let made = c.exec(
        "symbolnew",
        json!({
            "name": "Reset coil, common A2", "key": "reset_common", "from": of,
            "graphics": [{"kind": "polyline", "vertices": [[-2.5, -1.25], [2.5, -1.25], [2.5, 1.25], [-2.5, 1.25]], "closed": true}],
            "points": [{"key": "B1", "label": "B1", "at": [0, 5]}, {"key": "B2", "label": "A2", "at": [0, -5]}],
            "slots": [{"text": "tag", "at": [-8, 0]}],
            "defaults": {"prefix": "K"},
        }),
    );
    place(&mut c, "pbno", "S02", [140.0, 225.0]);
    let coil = place(&mut c, "reset_common", "K01", [140.0, 180.0]);
    assert_eq!(labels(&coil), "B1/A2", "{made}");
    for (potential, points) in [("24V", [[140.0, 250.0], [140.0, 230.0]]), ("24V", [[140.0, 220.0], [140.0, 185.0]])] {
        wire(&mut c, potential, &points);
    }
    wire(&mut c, "24V", &[[110.0, 250.0], [140.0, 250.0]]);
    // Its lower point has no wire of its own: it is the A2 that is wired at the set coil.
    passes(&mut c, steps(&[lamps("01", 100), pulse("-S01"), lamps("10", 500), pulse("-S02"), lamps("01", 500)]));
    let rows = c.exec("checks", json!({"kinds": ["second-coil"], "limit": 10}));
    assert_eq!(rows["checks"].as_array().map(Vec::len), Some(0), "{rows}");
}

/// With one of its two coils the relay is not tried, and the reason says what to draw.
#[test]
fn a_latching_relay_with_one_coil_drawn_is_said_to_be_untried() {
    for coil in ["coil_set", "coil_reset", "coil_latching"] {
        let mut c = latching(&[coil]);
        let r = passes(&mut c, steps(&[pulse("-S01"), vec![json!({"check": "-H01", "is": "off"}), json!({"check": "-H02", "is": "off"})]]));
        let why: Vec<&String> = r.unknown.iter().filter(|u| u.device == "-K01").flat_map(|u| &u.what).collect();
        assert!(why.iter().any(|w| w.contains("Only one coil of this latching relay is drawn")), "{coil}: {why:?}");
        let said = refused(&mut c, "setprop", json!({"device": "-K01", "key": "timer.function", "value": "pulse"}));
        assert!(said.contains("latching relay, not a timer"), "{said}");
    }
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
    for (symbol, want) in [
        ("no_on_delay", "17/18"),
        ("no", "23/24"),
        ("nc_on_delay", "35/36"),
        ("nc", "41/42"),
        ("no_off_delay", "57/58"),
        ("co", "61/62/64"),
        ("co_on_delay", "75/76/78"),
    ] {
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
    assert_eq!(listed, ["17/18 NO", "23/24 NO", "35/36 NC", "41/42 NC", "57/58 NO", "61/62/64 CO", "75/76/78 CO"]);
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

/// A switch -S01 and a coil -K01 with one change-over contact that lights -H01 on its NC side and -H02 on its NO side.
fn change_over(coil: &str, contact: &str) -> Client {
    let mut c = timer(coil, &[]);
    wire(&mut c, "24V", &[[50.0, 250.0], [110.0, 250.0]]);
    place(&mut c, contact, "K01", [80.0, 225.0]);
    wire(&mut c, "24V", &[[80.0, 250.0], [80.0, 230.0]]);
    wire(&mut c, "0V", &[[50.0, 150.0], [110.0, 150.0]]);
    place(&mut c, "lamp", "H01", [85.0, 205.0]);
    place(&mut c, "lamp", "H02", [110.0, 180.0]);
    wire(&mut c, "24V", &[[85.0, 220.0], [85.0, 210.0]]);
    wire(&mut c, "0V", &[[85.0, 200.0], [85.0, 150.0]]);
    wire(&mut c, "24V", &[[80.0, 220.0], [80.0, 195.0], [110.0, 195.0], [110.0, 185.0]]);
    wire(&mut c, "0V", &[[110.0, 175.0], [110.0, 150.0]]);
    c
}

#[test]
fn a_delayed_change_over_contact_moves_after_the_time() {
    let worked = || vec![json!({"do": "press", "what": OVER}), json!({"wait_ms": 100})];
    let mut c = change_over("coil_on_delay", "co_on_delay");
    c.exec("setprop", json!({"device": "-K01", "key": "timer.time", "value": "3 s"}));
    let later = vec![json!({"wait_ms": 300})];
    passes(&mut c, steps(&[lamps("10", 500), worked(), lamps("10", 2_700), later.clone(), lamps("01", 1_000), worked(), lamps("10", 4_000)]));
    let mut c = change_over("coil_off_delay", "co_off_delay");
    c.exec("setprop", json!({"device": "-K01", "key": "timer.time", "value": "3000 ms"}));
    passes(&mut c, steps(&[lamps("10", 500), worked(), lamps("01", 4_000), worked(), lamps("01", 2_700), later, lamps("10", 1_000)]));
}

/// The built-in symbols drawn for the device with this tag, with their points: `no_on_delay 17/18`.
fn drawn(c: &mut Client, tag: &str) -> Vec<String> {
    let doc = c.doc();
    let (id, _) = doc.devices().iter().find(|(id, _)| ecad_electrical::devices::tags::tag_words(&doc, **id) == tag).unwrap();
    let mut all: Vec<String> = doc
        .representations_of(ecad_model::Subject::Device(*id))
        .map(|(_, r)| {
            let key = ecad_electrical::devices::tags::rep_starter(&doc, r).unwrap().key;
            let labels: Vec<String> = classify::connection_point_points(&doc, *id, r)
                .into_iter()
                .map(|(t, _)| ecad_electrical::devices::merge::label_of(&doc, t))
                .collect();
            format!("{key} {}", labels.join("/"))
        })
        .collect();
    all.sort();
    all
}

fn refused(c: &mut Client, command: &str, params: Value) -> String {
    let before = c.log().len();
    let said = c.refused("execute", json!({"command": command, "params": params}));
    assert_eq!(c.log().len(), before, "{command}: nothing recorded");
    said
}

fn listed(c: &mut Client, contacts: &str) {
    c.exec("setprop", json!({"device": "-K01", "key": "contacts", "value": contacts}));
}

fn prop(c: &mut Client, key: &str, value: Value) -> Value {
    c.exec("setprop", json!({"device": "-K01", "key": key, "value": value}))
}

#[test]
fn a_delayed_contact_of_the_list_is_drawn_for_what_the_timer_does() {
    for (coil, want) in [
        ("coil_on_delay", ["coil_on_delay A1/A2", "co_on_delay 25/26/28", "nc_on_delay 35/36", "no 13/14", "no_on_delay 47/48"]),
        ("coil_off_delay", ["coil_off_delay A1/A2", "co_off_delay 25/26/28", "nc_off_delay 35/36", "no 13/14", "no_off_delay 47/48"]),
    ] {
        let mut c = writer(0x51_0073);
        place(&mut c, coil, "K01", [50.0, 200.0]);
        listed(&mut c, "1NO+1CO delayed+1NC delayed+1NO delayed");
        for (i, pin) in ["13/14", "25/26/28", "35/36", "47/48"].into_iter().enumerate() {
            c.exec("place", json!({"device": "-K01", "pin": pin, "at": [80.0 + 30.0 * i as f64, 200.0]}));
        }
        let mut want: Vec<String> = want.map(String::from).to_vec();
        want.sort();
        assert_eq!(drawn(&mut c, "-K01"), want);
        // Each took its own row of the list.
        let doc = c.doc();
        let (id, _) = doc.devices().iter().next().unwrap();
        let (_, offer) = ecad_electrical::references::devices::parse::offer_of(&doc, *id).unwrap();
        let rows = table::rows(&mut ecad_electrical::references::devices::places::Places::new(&doc), &classify::device(&doc, *id), Some(&offer));
        assert!(rows.len() == 4 && rows.iter().all(|r| r.state == table::State::Drawn), "{rows:?}");
    }
}

#[test]
fn a_symbol_takes_only_the_contacts_of_its_sort() {
    let mut c = writer(0x51_0074);
    place(&mut c, "coil_on_delay", "K01", [50.0, 200.0]);
    listed(&mut c, "1NO delayed+1NO+1CO+1CO delayed");
    for (i, (symbol, want)) in [("no", "23/24"), ("no_on_delay", "17/18"), ("co_on_delay", "45/46/48"), ("co", "31/32/34")].into_iter().enumerate() {
        assert_eq!(labels(&place(&mut c, symbol, "K01", [80.0 + 30.0 * i as f64, 200.0])), want, "{symbol}");
    }
}

#[test]
fn while_nothing_says_what_the_timer_does_the_symbol_has_to_be_named_and_says_it() {
    let mut c = writer(0x51_0075);
    place(&mut c, "coil", "K01", [50.0, 200.0]);
    listed(&mut c, "1NO+1NO delayed+1NC delayed");
    let said = refused(&mut c, "place", json!({"device": "-K01", "pin": "27/28", "at": [80, 200]}));
    for word in ["no_on_delay", "no_off_delay", "timer.function"] {
        assert!(said.contains(word), "{said}");
    }
    // Another kind of contact is not one that could draw it.
    refused(&mut c, "place", json!({"device": "-K01", "pin": "27/28", "symbol": "nc_on_delay", "at": [80, 200]}));
    let before = c.log().len();
    c.exec("place", json!({"device": "-K01", "pin": "27/28", "symbol": "no_off_delay", "at": [80, 200]}));
    assert_eq!(c.log().len(), before + 1, "the contact and what the timer does are one step");
    c.exec("place", json!({"device": "-K01", "pin": "35/36", "at": [110, 200]}));
    assert_eq!(drawn(&mut c, "-K01"), ["coil A1/A2", "nc_off_delay 35/36", "no_off_delay 27/28"]);
    // A device that is said to be something else has no delayed contact to draw.
    let mut c = writer(0x51_0076);
    place(&mut c, "coil", "K01", [50.0, 200.0]);
    listed(&mut c, "1NO delayed");
    c.exec("givekind", json!({"device": "-K01", "kind": {"is": "pulse_relay"}}));
    let said = refused(&mut c, "place", json!({"device": "-K01", "pin": "17/18", "at": [80, 200]}));
    assert!(said.contains("not a timer"), "{said}");
}

#[test]
fn changing_what_a_timer_does_redraws_its_own_contacts_and_no_others() {
    let mut c = writer(0x51_0077);
    for (i, tag) in ["K01", "K02"].into_iter().enumerate() {
        let y = 200.0 - 60.0 * i as f64;
        for (j, symbol) in ["coil_on_delay", "no_on_delay", "nc_on_delay", "co_on_delay", "no"].into_iter().enumerate() {
            place(&mut c, symbol, tag, [50.0 + 30.0 * j as f64, y]);
        }
    }
    let (other, before, log) = (drawn(&mut c, "-K02"), c.doc(), c.log().len());
    prop(&mut c, "timer.function", json!("off_delay"));
    assert_eq!(c.log().len(), log + 1);
    assert_eq!(drawn(&mut c, "-K01"), ["co_off_delay 35/36/38", "coil_off_delay A1/A2", "nc_off_delay 25/26", "no 43/44", "no_off_delay 17/18"]);
    assert_eq!(drawn(&mut c, "-K02"), other);
    // Counted: the symbols of the coil and its three delayed contacts, and of nothing else.
    let after = c.doc();
    let symbol = |doc: &ecad_model::Document, id| match doc.items().get(id).map(|i| &i.kind) {
        Some(ecad_model::ItemKind::Symbol(s)) => Some(s.definition),
        _ => None,
    };
    let redrawn = after.items().iter().filter(|(id, _)| symbol(&before, id) != symbol(&after, id)).count();
    assert_eq!(redrawn, 4);
    assert_eq!(after.representations().len(), before.representations().len());
    // A word that is none is refused with the ones there are.
    let said = refused(&mut c, "setprop", json!({"device": "-K01", "key": "timer.function", "value": "slowly"}));
    assert!(said.contains("on_delay") && said.contains("flashing"), "{said}");
    // The same by the kind it is given in Simulation.
    c.exec("givekind", json!({"device": "-K01", "kind": {"is": "timer", "timing": "on_delay", "time_ms": 2000}}));
    assert!(drawn(&mut c, "-K01").iter().all(|s| !s.contains("off_delay")), "{:?}", drawn(&mut c, "-K01"));
    assert_eq!(prop(&mut c, "timer.time", json!("2000 ms"))["changed"], json!(false));
}

#[test]
fn a_time_is_typed_as_it_is_read() {
    let mut c = writer(0x51_0078);
    place(&mut c, "coil_on_delay", "K01", [50.0, 200.0]);
    for (typed, kept) in [("5", "5 s"), ("500 ms", "500 ms"), ("2,5 s", "2.5 s"), ("2 min", "120 s"), ("1h", "3600 s")] {
        assert_eq!(prop(&mut c, "timer.time", json!(typed))["value"], json!(kept), "{typed}");
    }
    for bad in ["soon", "0", "-1 s", "NaN s", "inf", "1e99 h", "5 days"] {
        let said = refused(&mut c, "setprop", json!({"device": "-K01", "key": "timer.time", "value": bad}));
        assert!(said.contains("is not a time"), "{bad}: {said}");
    }
    place(&mut c, "motor3", "M01", [150.0, 200.0]);
    let said = refused(&mut c, "setprop", json!({"device": "-M01", "key": "timer.time", "value": "5 s"}));
    assert!(said.contains("-M01"), "{said}");
}

/// The rows of the check, as they are read.
fn differs(c: &mut Client) -> Vec<String> {
    let v = c.exec("checks", json!({"kinds": ["delay-differs"]}));
    let rows = v["checks"].as_array().unwrap_or_else(|| panic!("{v}"));
    rows.iter().map(|r| r["which"].as_str().unwrap_or_else(|| panic!("{r}")).to_string()).collect()
}

/// Follows "Delayed contact that does not fit its timer" in `docs/user/checks/devices.md`.
#[test]
fn a_delayed_contact_that_does_not_fit_its_timer_is_a_finding() {
    let mut c = writer(0x51_0079);
    place(&mut c, "coil_on_delay", "K01", [50.0, 200.0]);
    place(&mut c, "no_on_delay", "K01", [80.0, 200.0]);
    assert_eq!(differs(&mut c), [""; 0]);
    place(&mut c, "no_off_delay", "K01", [110.0, 200.0]);
    assert_eq!(differs(&mut c), ["-K01: contact 27/28 is drawn off-delay, and its timer is on-delay"]);
    prop(&mut c, "timer.function", json!("off_delay"));
    assert_eq!(differs(&mut c), [""; 0], "its contacts are drawn for what it does now");
    // On a relay: one that is drawn, and one that is only in its list.
    place(&mut c, "coil", "K02", [50.0, 100.0]);
    place(&mut c, "no_on_delay", "K02", [80.0, 100.0]);
    assert_eq!(differs(&mut c), ["-K02: contact 17/18 is drawn on-delay, and the device is no timer"]);
    place(&mut c, "coil", "K03", [150.0, 100.0]);
    c.exec("setprop", json!({"device": "-K03", "key": "contacts", "value": "1NO+1CO delayed"}));
    assert_eq!(differs(&mut c)[1..], ["-K03: its list has the delayed contact 25/26/28, and the device is no timer"]);
}

/// What gives a pulse, flashes or latches has plain contacts: a delayed one does not fit it, drawn or listed.
#[test]
fn a_delayed_contact_on_a_timer_without_a_delay_is_a_finding() {
    let mut c = writer(0x51_007b);
    place(&mut c, "coil_on_delay", "K01", [50.0, 200.0]);
    listed(&mut c, "1NO+1NO delayed+1NO delayed");
    place(&mut c, "no_on_delay", "K01", [80.0, 200.0]);
    for (function, says) in [("pulse", "pulse"), ("flashing", "flashing")] {
        prop(&mut c, "timer.function", json!(function));
        let drawn = format!("-K01: contact 27/28 is drawn on-delay, and its timer is {says}");
        assert_eq!(differs(&mut c), [format!("-K01: its list has the delayed contact 37/38, and its timer is {says}"), drawn]);
        let said = refused(&mut c, "place", json!({"device": "-K01", "pin": "37/38", "at": [110, 200]}));
        assert!(said.contains(says) && said.contains("plain contacts"), "{said}");
    }
    place(&mut c, "coil", "K02", [50.0, 100.0]);
    place(&mut c, "no_on_delay", "K02", [80.0, 100.0]);
    c.exec("givekind", json!({"device": "-K02", "kind": {"is": "pulse_relay"}}));
    assert_eq!(differs(&mut c).last().unwrap(), "-K02: contact 17/18 is drawn on-delay, and the device is no timer");
}

/// The sign of a delay stands in the table beside the contact, on the same row, in the same place for each.
#[test]
fn the_contact_table_shows_which_contacts_are_delayed() {
    let lines = |contacts: &str| {
        let mut c = writer(0x51_007a);
        place(&mut c, "coil_on_delay", "K01", [50.0, 200.0]);
        listed(&mut c, contacts);
        let doc = c.doc();
        let (id, _) = doc.devices().iter().next().unwrap();
        let (_, offer) = ecad_electrical::references::devices::parse::offer_of(&doc, *id).unwrap();
        table::rows(&mut ecad_electrical::references::devices::places::Places::new(&doc), &classify::device(&doc, *id), Some(&offer))
    };
    let (plain, late) = (lines("1NO+1NC+1CO"), lines("1NO delayed+1NC delayed+1CO delayed"));
    assert!(plain.iter().all(|r| !r.delayed && r.delay.is_none()));
    let on = Some(ecad_model::objects::behaviour::TimerFunction::OnDelay);
    assert!(late.len() == 3 && late.iter().all(|r| r.delayed && r.delay == on), "{late:?}");
}
