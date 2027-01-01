//! Kinds given by a person, and what is proposed to them.

use ecad_electrical::symbols::StarterKey as K;
use ecad_model::objects::behaviour::PointUse;
use ecad_model::{DeviceId, Document, PageId, Word};
use ecad_simulation::model::{DriveSpeed, Kind, Moves, Thing, Unknown};
use ecad_simulation::page::{Index, Laid};
use ecad_simulation::read::wrong_kinds;
use ecad_simulation::run::{Act, Fault, State};
use ecad_simulation::script::{Drawing, Given, Refusal, Script};
use ecad_simulation::setup::kinds::{FunctionKind, GivenKind, Of, can_be, proposal};
use ecad_simulation::setup::{GivenSetup, Setup};
use serde_json::{Value, json};

use super::grey::{Tried, safe_starter};
use super::reader::Board;

/// What the safety relay and the emergency stop of [`safe_starter`] are.
pub(super) fn kinds() -> Value {
    json!({"kinds": [
        {"symbol": "safety_relay_31", "is": "safety_relay", "supply": ["A1", "A2"], "channels": [["S11", "S12"], ["S21", "S22"]],
         "reset": ["S12", "S34"], "voltage": "24 V DC", "watts": 2.4,
         "ways": [{"pole": "no", "points": ["13", "14"]}, {"pole": "no", "points": ["23", "24"]}, {"pole": "no", "points": ["33", "34"]},
                  {"pole": "nc", "points": ["41", "42"]}]},
        {"symbol": "estop_2nc", "is": "switch", "ways": [{"pole": "nc", "points": ["11", "12"]}, {"pole": "nc", "points": ["21", "22"]}]},
    ]})
}

#[test]
fn the_starter_works_with_its_safety_relay_given() {
    let s = safe_starter();
    let setup = kinds().to_string();
    let motor_turns = |t: &Tried| matches!(t.state(s.motor), State::Turning { .. });
    let mut t = Tried::of(&s.doc, &setup);
    assert_eq!((t.state(s.relay), t.state(s.contactors[0])), (State::WaitsForReset, State::Off));
    assert!(t.read.behind.is_empty() && t.run.notices().is_empty(), "{:?}", t.run.notices());
    // Held, the reset does nothing yet: it comes when it is let go.
    t.act(Act::Press, s.reset);
    assert_eq!(t.state(s.relay), State::WaitsForReset);
    t.act(Act::LetGo, s.reset);
    assert_eq!((t.state(s.relay), s.contactors.map(|k| t.state(k))), (State::On, [State::PulledIn; 2]));
    t.run.advance(2_000);
    assert!(motor_turns(&t), "it holds");
    // The emergency stop, and no start by itself.
    t.push(s.stop);
    t.run.advance(2_000);
    assert_eq!((t.state(s.relay), motor_turns(&t)), (State::Off, false));
    t.push(s.stop);
    assert_eq!(t.state(s.relay), State::WaitsForReset);
    t.push(s.reset);
    assert_eq!(t.state(s.relay), State::On);
    // One contactor welds: the other stops the motor, and the reset does not come again.
    let k1 = t.part(s.contactors[0]);
    t.run.act(Act::Fail { thing: Thing::Part(k1), fault: Fault::Welded }).unwrap();
    t.push(s.stop);
    t.run.advance(2_000);
    assert!(!motor_turns(&t));
    t.push(s.stop);
    t.push(s.reset);
    assert_eq!(t.state(s.relay), State::WaitsForReset);
}

#[test]
fn one_channel_alone_does_not_start_it_again() {
    let s = safe_starter();
    let mut t = Tried::of(&s.doc, &kinds().to_string());
    t.push(s.reset);
    let ends = [t.point((s.relay, "S22")), t.point((s.stop, "21"))];
    let wire = t.read.circuit.wires.iter().find(|w| ends.iter().all(|p| w.ends.contains(p))).unwrap().id;
    t.run.act(Act::Cut(wire)).unwrap();
    t.run.advance(100);
    assert_eq!(t.state(s.relay), State::WaitsForChannel);
    t.run.act(Act::MendWire(wire)).unwrap();
    t.run.advance(100);
    t.push(s.reset);
    assert_eq!(t.state(s.relay), State::WaitsForChannel, "both have to open first");
    t.push(s.stop);
    t.push(s.stop);
    t.push(s.reset);
    assert_eq!(t.state(s.relay), State::On);
}

/// Two boxes with one symbol, on 24V.
fn boxes(labels: &[&str]) -> (Document, [DeviceId; 2]) {
    let mut b = Board::new();
    b.dc_24v();
    let two = [b.own(1, "box", labels), b.own(1, "box", labels)];
    (b.finish(), two)
}

#[test]
fn a_kind_of_one_device_comes_before_that_of_its_symbol() {
    let (doc, [one, two]) = boxes(&["11", "12"]);
    let name = Tried::of(&doc, "{}").name(two);
    let ways = json!([{"pole": "nc", "points": ["11", "12"]}]);
    let of_two = json!({"device": name, "is": "button", "ways": ways});
    for kinds in [json!([{"symbol": "BOX", "is": "sensor", "ways": ways}, of_two]), json!([of_two, {"symbol": "box", "is": "sensor", "ways": ways}])]
    {
        let t = Tried::of(&doc, &json!({"kinds": kinds}).to_string());
        assert_eq!(t.kind(one), Some(&Kind::Sensor));
        assert!(matches!(t.kind(two), Some(Kind::Hand(_))));
        assert!(t.read.circuit.devices[t.part(two).0].unknown.is_empty());
    }
}

/// One of each kind, for a box with these points: with all it can be told.
fn one_of_each() -> Vec<(&'static [&'static str], Value)> {
    const EIGHT: &[&str] = &["1", "2", "3", "4", "5", "6", "7", "8"];
    let no = json!([{"pole": "no", "points": ["3", "4"]}]);
    let mixed = json!([{"pole": "no", "points": ["1", "2"], "power": true}, {"pole": "nc", "points": ["3", "4"], "moves": "on_trip"}]);
    let later = json!([{"pole": "co", "points": ["3", "4", "5"], "moves": "after_its_time"}, {"pole": "no", "points": ["6", "7"]}]);
    [
        json!({"is": "passthrough", "joins": [["1", "2", "3"], ["4", "5"]]}),
        json!({"is": "disconnect", "ways": no}),
        json!({"is": "breaker", "ways": mixed, "rated_amps": 6, "curve": "c"}),
        json!({"is": "fuse", "ways": no, "rated_amps": 2.5}),
        json!({"is": "overload_relay", "ways": [{"pole": "nc", "points": ["1", "2"], "power": true, "moves": "never"}], "rated_amps": 5}),
        json!({"is": "residual_current_device", "ways": no}),
        json!({"is": "button", "ways": no}),
        json!({"is": "switch", "ways": no}),
        json!({"is": "selector", "positions": 3, "ways": [{"pole": "no", "points": ["1", "2"], "closed_in": [1, 2]}]}),
        json!({"is": "selector", "positions": 3, "position_names": ["1", "0", "2"], "rest": 1,
            "ways": [{"pole": "no", "points": ["1", "2"], "closed_in": [1, 2]}]}),
        json!({"is": "selector", "positions": 3, "springs": "all_stay", "ways": [{"pole": "no", "points": ["1", "2"], "closed_in": [1, 2]}]}),
        json!({"is": "selector", "positions": 3, "springs": [{"from": 0, "to": 1}, {"from": 2, "to": 1}],
            "ways": [{"pole": "no", "points": ["1", "2"], "closed_in": [1, 2]}]}),
        json!({"is": "sensor", "ways": no}),
        json!({"is": "switched_sensor", "supply": ["1", "2"], "ways": [{"pole": "no", "points": ["1", "3"]}], "voltage": "24 V DC", "amps": 0.02}),
        json!({"is": "transmitter", "supply": ["1", "2"], "output": ["3", "2"], "signal": "0..10 V", "range": "0..16 bar"}),
        json!({"is": "transmitter", "points": ["1", "2", "3"], "signal": "Pt100"}),
        json!({"is": "relay", "coil": ["1", "2"], "ways": no, "voltage": "230 V AC", "watts": 3}),
        json!({"is": "latching_relay", "set": ["1", "2"], "reset": ["8", "2"], "ways": no}),
        json!({"is": "pulse_relay", "coil": ["1", "2"], "ways": no}),
        json!({"is": "timer", "coil": ["1", "2"], "ways": later, "timing": "off_delay", "time_ms": 5000}),
        json!({"is": "safety_relay", "supply": ["1", "2"], "channels": [["3", "4"]], "feedback": ["5", "6"], "resets": "by_itself",
            "ways": [{"pole": "no", "points": ["7", "8"], "moves": "after_its_time"}], "time_ms": 500}),
        json!({"is": "power_supply", "input": ["1", "2"], "output": ["3", "4"], "gives": "24 V DC", "voltage": "230 V AC", "rated_amps": 10}),
        json!({"is": "lamp", "points": ["1", "2"], "voltage": "24 V DC", "watts": 1}),
        json!({"is": "motor", "points": ["1", "2", "3"], "voltage": "400 V AC", "amps": 5}),
        json!({"is": "load", "points": ["1", "2"]}),
        json!({"is": "drive", "input": ["1", "2"], "output": ["3", "4", "5"], "enable": ["6", "7"], "direction": ["8", "7"], "safe_stop": ["6", "8"],
            "speed_percent": 40, "up_ms": 3000, "down_ms": 500, "voltage": "230 V AC", "gives": "230 V AC"}),
        json!({"is": "drive", "input": ["1", "2"], "output": ["3", "4", "5"], "speed_signal": ["6", "7"], "signal": "4..20 mA"}),
        json!({"is": "breaker", "ways": no, "also": [{"is": "shunt_release", "coil": ["1", "2"], "voltage": "24 V DC"},
            {"is": "undervoltage_release", "coil": ["5", "6"], "watts": 5}, {"is": "lamp", "points": ["7", "8"]}]}),
    ]
    .into_iter()
    .map(|mut kind| {
        kind["symbol"] = "box".into();
        (EIGHT, kind)
    })
    .collect()
}

#[test]
fn every_kind_is_json_there_and_back_and_makes_its_device() {
    let mut met = std::collections::BTreeSet::new();
    for (points, kind) in one_of_each() {
        let json = json!({"kinds": [kind]});
        let setup = Setup::from_json(&json.to_string()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(serde_json::to_value(&setup).unwrap(), json);
        assert_eq!(Setup::from_json(&setup.to_json().unwrap()), Ok(setup.clone()));
        let (doc, [one, _]) = boxes(points);
        assert_eq!(wrong_kinds(&doc, &setup.kinds), []);
        let t = Tried::of(&doc, &json.to_string());
        let device = &t.read.circuit.devices[t.read.devices_of(one)[0]];
        assert_eq!(t.read.devices_of(one).len(), 1 + setup.kinds[0].also.len());
        assert!(device.kind.is_some() && !device.unknown.contains(&Unknown::Kind), "{json}");
        let fits = match (setup.kinds[0].is, device.kind.as_ref().unwrap()) {
            (FunctionKind::Passthrough, Kind::Passthrough) => t.read.circuit.joins.len() == 6,
            (FunctionKind::Selector, Kind::Hand(_)) => matches!(device.ways[0].moves, Moves::InPositions(p) if p.has(2) && !p.has(0)),
            (FunctionKind::Timer, Kind::Timer(timer)) => timer.time_ms == Some(5_000) && device.ways.len() == 3,
            (FunctionKind::OverloadRelay, Kind::Breaker(b)) => b.at_once.is_none() && device.ways[0].closed_at_rest,
            (FunctionKind::Drive, Kind::Drive(drive)) => match &drive.speed {
                DriveSpeed::Fixed(part) => *part == 0.4 && (drive.up_ms, drive.safe_stop.len()) == (Some(3_000), 1),
                DriveSpeed::Signal { .. } => drive.enable.is_none() && device.unknown.contains(&Unknown::Enable),
            },
            (FunctionKind::Relay, Kind::Coil(coil)) => coil.rated.amps.is_some_and(|a| (a - 3.0 / 230.0).abs() < 1e-9),
            (FunctionKind::Transmitter, Kind::Transmitter(made)) => {
                made.takes.to_string().contains(if made.takes.high > 100.0 { "°C" } else { "0..16 bar" })
            }
            _ => true,
        };
        assert!(fits, "{json}: {device:?}");
        met.insert(setup.kinds[0].is);
        met.extend(setup.kinds[0].also.iter().map(|also| also.is));
    }
    assert_eq!(met.into_iter().collect::<Vec<_>>(), FunctionKind::ALL, "each kind is tried");
}

#[test]
fn contacts_drawn_with_built_in_symbols_need_not_be_given() {
    let mut b = Board::new();
    b.dc_24v();
    let timer = b.place(1, K::Coil);
    b.add(1, K::No, timer);
    let doc = b.finish();
    let name = Tried::of(&doc, "{}").name(timer);
    let setup = json!({"kinds": [{"device": name, "is": "timer", "coil": ["A1", "A2"], "timing": "on_delay", "time_ms": 3000}]});
    let t = Tried::of(&doc, &setup.to_string());
    let device = &t.read.circuit.devices[t.part(timer).0];
    assert!(matches!(device.kind, Some(Kind::Timer(_))));
    assert_eq!(device.ways.iter().map(|w| w.moves).collect::<Vec<_>>(), [Moves::AfterItsTime]);
}

#[test]
fn all_that_is_wrong_is_said_at_once() {
    let (doc, _) = boxes(&["1", "2", "3"]);
    let wrong = json!({"kinds": [
        {"symbol": "box", "device": "-K1", "is": "relay"},
        {"symbol": "box", "is": "plc_card"},
        {"symbol": "box", "is": "safety_relay", "supply": ["1", "2"]},
        {"symbol": "box", "is": "button", "speed": 3, "ways": [{"pole": "no", "points": ["1"]}]},
        {"symbol": "box", "is": "button", "coil": ["1", "2"], "ways": [{"pole": "no", "points": ["1", "1"], "moves": "on_trip"}]},
        {"symbol": "box", "is": "relay", "coil": ["1", "2"], "amps": 1, "watts": 2, "voltage": "24"},
        {"symbol": "nothing", "is": "load", "points": ["1", "2"]},
        {"device": "-Q99", "is": "load", "points": ["1", "2"]},
        {"symbol": "box", "is": "load", "points": ["1", "9"]},
        {"symbol": "box", "is": "sensor"},
    ], "figures": {"weight": 3}});
    let on = || Drawing::new(&doc, None);
    let test: Given = serde_json::from_value(json!({"format": "ecad-test/1", "test": "t", "steps": [{"do": "jump", "what": "-K1"}]})).unwrap();
    let beside: GivenSetup = serde_json::from_value(wrong).unwrap();
    let refusal = test.begin(&mut on(), &beside).unwrap_err();
    let said = refusal.to_string();
    for part in [
        r#"kinds 1: give "symbol" or "device""#,
        "kinds 2: unknown kind word `plc_card`",
        r#"kinds 3: "channels" is missing"#,
        r#"kinds 3: "reset" is missing"#,
        r#"kinds 4: "speed" does not belong here"#,
        r#"kinds 5: "coil" does not belong here"#,
        "kinds 5: 1 is given twice",
        "kinds 5: [1, 1] cannot move on_trip",
        r#"kinds 6: "voltage" is to be a voltage"#,
        "unknown figure word `weight`",
        "unknown step word `jump`",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    // Those that read are held against the drawing, each by its own place.
    let only: GivenSetup = serde_json::from_value(json!({"kinds": [
        {"symbol": "nothing", "is": "load", "points": ["1", "2"]},
        {"device": "-Q99", "is": "load", "points": ["1", "2"]},
        {"symbol": "box", "is": "load", "points": ["1", "9"]},
        {"symbol": "Box", "is": "sensor"},
    ]}))
    .unwrap();
    let test: Given = serde_json::from_value(json!({"format": "ecad-test/1", "test": "t", "steps": [{"wait_ms": 1}]})).unwrap();
    let Err(refusal @ Refusal::Setup(_)) = test.begin(&mut on(), &only) else { panic!("it is refused") };
    let said = refusal.to_string();
    for part in [
        "kinds 1: nothing in the circuit is drawn with a symbol called nothing",
        "kinds 2: nothing is called -Q99",
        "has no point 9",
        "kinds 4: Box is given twice",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    let bare: GivenSetup = serde_json::from_value(json!({"kinds": [{"symbol": "box", "is": "sensor"}]})).unwrap();
    assert!(test.begin(&mut on(), &bare).unwrap_err().to_string().contains(r#""ways" is missing"#));
}

/// What is proposed for a box with these points: the likeliest kinds, and the form for `is`.
fn proposed(labels: &[&str], is: FunctionKind) -> (Vec<FunctionKind>, Option<Value>) {
    let (doc, [one, _]) = boxes(labels);
    (can_be(&doc, one), proposal(&doc, one, is).map(|kind| kind.to_value()))
}

#[test]
fn a_form_is_filled_in_from_the_usual_marks() {
    use FunctionKind as N;
    let way = |pole: &str, points: &[&str]| json!({"pole": pole, "points": points});
    let power = |pole: &str, points: &[&str]| json!({"pole": pole, "points": points, "power": true});
    let moved = |mut way: Value, moves: &str| {
        way["moves"] = moves.into();
        way
    };
    let relay = ["A1", "A2", "S11", "S12", "S21", "S22", "S34", "Y1", "Y2", "13", "14", "41", "42", "57", "58"];
    let table: Vec<(&[&str], N, Value)> = vec![
        (
            &relay,
            N::SafetyRelay,
            json!({"supply": ["A1", "A2"], "channels": [["S11", "S12"], ["S21", "S22"]], "reset": ["S34"], "feedback": ["Y1", "Y2"],
                "ways": [way("no", &["13", "14"]), way("nc", &["41", "42"]), moved(way("no", &["57", "58"]), "after_its_time")]}),
        ),
        (
            &["A1", "A2", "11", "12", "14", "1", "2"],
            N::Relay,
            json!({"coil": ["A1", "A2"], "ways": [power("no", &["1", "2"]), way("co", &["11", "12", "14"])]}),
        ),
        (&["A1", "A2", "15", "16", "18"], N::Timer, json!({"coil": ["A1", "A2"], "ways": [moved(way("co", &["15", "16", "18"]), "after_its_time")]})),
        (
            &["1", "2", "3", "4", "5", "6", "95", "96", "97", "98"],
            N::OverloadRelay,
            json!({"ways": [
                moved(power("nc", &["1", "2"]), "never"), moved(power("nc", &["3", "4"]), "never"), moved(power("nc", &["5", "6"]), "never"),
                moved(way("nc", &["95", "96"]), "on_trip"), moved(way("no", &["97", "98"]), "on_trip")]}),
        ),
        (&["1", "2", "3", "4"], N::Disconnect, json!({"ways": [power("no", &["1", "2"]), power("no", &["3", "4"])]})),
        (&["11", "12", "21", "22"], N::Switch, json!({"ways": [way("nc", &["11", "12"]), way("nc", &["21", "22"])]})),
        (&["13", "14"], N::Button, json!({"ways": [way("no", &["13", "14"])]})),
        (&["L", "N", "+", "-"], N::PowerSupply, json!({"input": ["L", "N"], "output": ["+", "-"]})),
        (&["U1", "V1", "W1"], N::Motor, json!({"points": ["U1", "V1", "W1"]})),
        (&["X1", "X2"], N::Lamp, json!({"points": ["X1", "X2"]})),
    ];
    for (labels, is, want) in table {
        let (list, form) = proposed(labels, is);
        let mut want = want;
        (want["symbol"], want["is"]) = ("box".into(), is.word().into());
        assert_eq!((list[0], form), (is, Some(want)), "{labels:?}");
    }
}

#[test]
fn what_the_marks_do_not_say_is_left_open() {
    let (list, form) = proposed(&["a", "b", "c"], FunctionKind::Relay);
    assert!(form.is_none() && list.contains(&FunctionKind::Relay) && !list.contains(&FunctionKind::SafetyRelay), "{list:?}");
    for is in FunctionKind::ALL {
        assert_eq!(proposed(&["a", "b", "c", "d", "e", "f"], *is).1, None, "{}", is.word());
    }
    // A reset of which one point is marked, and that no button joins to another, is one that a voltage comes to.
    let (doc, [one, _]) = boxes(&["A1", "A2", "S11", "S12", "S34", "13", "14"]);
    let form = proposal(&doc, one, FunctionKind::SafetyRelay).unwrap();
    assert_eq!(form.of, Of::Symbol("box".to_string()));
    assert_eq!((form.role(PointUse::Reset), form.wrong()), (["S34".to_string()].as_slice(), vec![]));
    // Of anything else one point is still too few, and three are of a reset too.
    for (role, points, needs) in
        [(PointUse::Feedback, vec!["Y1"], "two points"), (PointUse::Reset, vec!["S33", "S34", "S35"], "two points, or the one a voltage comes to")]
    {
        let mut form = form.clone();
        form.points.insert(role, points.iter().map(ToString::to_string).collect());
        let said: Vec<String> = form.wrong().iter().map(ToString::to_string).collect();
        assert_eq!(said, [format!(r#""{}" is to be {needs}, not [{}]"#, role.word(), points.join(", "))]);
    }
    let blank = GivenKind::new(form.of, FunctionKind::Motor);
    assert!(blank.wrong()[0].to_string().contains(r#""points" is missing"#));
}

/// Two points A1 and A2 and no contact are a valve before a relay; with a contact it is a relay.
#[test]
fn a_coil_with_no_contact_is_a_load_first() {
    assert_eq!(proposed(&["A1", "A2"], FunctionKind::Load).0[..2], [FunctionKind::Load, FunctionKind::Relay]);
    assert_eq!(proposed(&["A1", "A2", "13", "14"], FunctionKind::Relay).0[0], FunctionKind::Relay);
}

/// The proposal for the relay of the starter: where its reset goes back to is found from the wires, and it works as it is.
#[test]
fn a_proposal_runs_with_its_reset_from_the_wires() {
    let s = safe_starter();
    let relay = proposal(&s.doc, s.relay, can_be(&s.doc, s.relay)[0]).unwrap();
    assert_eq!(relay.role(ecad_simulation::setup::kinds::PointUse::Reset), ["S12", "S34"]);
    let stop = proposal(&s.doc, s.stop, can_be(&s.doc, s.stop)[0]).unwrap();
    let setup = Setup { kinds: vec![relay, stop], ..Setup::default() };
    let mut t = Tried::of(&s.doc, &setup.to_json().unwrap());
    t.push(s.reset);
    assert_eq!(t.state(s.contactors[1]), State::PulledIn);
}

/// A selector of three positions as a kind of the box, with what is said of its springs.
fn sprung(of: Value, springs: Option<Value>) -> Value {
    let mut kind = json!({"is": "selector", "positions": 3, "ways": [{"pole": "no", "points": ["1", "2"], "closed_in": [2]}]});
    let form = kind.as_object_mut().unwrap();
    form.extend(of.as_object().unwrap().clone());
    form.extend(springs.map(|springs| ("springs".to_string(), springs)));
    kind
}

#[test]
fn springs_that_cannot_be_are_refused() {
    for (springs, fits) in [
        (json!([{"from": 2, "to": 1}]), true),
        (json!([{"from": 0, "to": 1}, {"from": 2, "to": 1}]), true),
        (json!("all_stay"), true),
        (json!([]), false),
        (json!([{"from": 3, "to": 1}]), false),
        (json!([{"from": 2, "to": 3}]), false),
        (json!([{"from": 2, "to": 1}, {"from": 2, "to": 0}]), false),
        (json!([{"from": 2, "to": 2}]), false),
        (json!([{"from": 2, "to": 1}, {"from": 1, "to": 0}]), false),
        (json!([{"from": 2}]), false),
        (json!("stays"), false),
        (Value::Null, false),
    ] {
        let setup = Setup::from_json(&json!({"kinds": [sprung(json!({"symbol": "box"}), Some(springs.clone()))]}).to_string());
        assert_eq!(setup.is_ok(), fits, "{springs}: {setup:?}");
    }
    let button = json!({"kinds": [{"symbol": "box", "is": "button", "springs": "all_stay", "ways": [{"pole": "no", "points": ["1", "2"]}]}]});
    assert!(Setup::from_json(&button.to_string()).is_err(), "only what turns has them");
}

/// Not said, it is as the symbol says; that every position stays is said, and holds over a symbol that springs.
#[test]
fn a_device_can_say_that_nothing_springs_over_a_symbol_that_does() {
    let (mut doc, [one, two]) = boxes(&["1", "2"]);
    let back = json!([{"from": 2, "to": 0}]);
    super::stored::store(&mut doc, &json!({"kinds": [sprung(json!({"symbol": "box"}), Some(back))]}).to_string());
    let goes_back = |doc: &Document, setup: Value, c: DeviceId| {
        let mut t = Tried::of(doc, &setup.to_string());
        t.act(|device| Act::Turn { device, position: 2 }, c);
        let part = t.part(c);
        t.run.act(Act::LetGo(part)).is_ok() && t.state(c) == State::At { position: 0 }
    };
    assert!([one, two].iter().all(|c| goes_back(&doc, json!({}), *c)));
    let name = Tried::of(&doc, "{}").name(one);
    let given = |springs: Option<Value>| json!({"kinds": [sprung(json!({"device": name}), springs)]});
    assert!(goes_back(&doc, given(None), one), "it says nothing of springs");
    assert!(!goes_back(&doc, given(Some(json!("all_stay"))), one));
    assert!(goes_back(&doc, given(Some(json!("all_stay"))), two), "it holds for that device alone");
    // The same stored with the device, where it says that and nothing else.
    let mut stays = Document::clone(&doc);
    stays.edit_parts(|p| {
        let said = r#"{"main": {"figures": {"springs": "all_stay"}}}"#;
        p.devices.get_mut(&one).unwrap().behaviour = Some(Box::new(serde_json::from_str(said).unwrap()));
    });
    assert_eq!([one, two].map(|c| goes_back(&stays, json!({}), c)), [false, true]);
    assert!(!goes_back(&stays, given(None), one), "what the device says comes before its symbol here too");
}

/// The mark on the page, and a test's step: a position has its name where the description has one for each, else its number.
#[test]
fn a_position_is_called_as_the_drawing_has_it() {
    let (mut doc, [one, two]) = boxes(&["1", "2"]);
    let describe = |doc: &mut Document, c: DeviceId, text: &str| {
        doc.edit_parts(|p| p.devices.get_mut(&c).unwrap().description = Some(text.parse().unwrap()));
    };
    describe(&mut doc, one, "Down / Stop / Up");
    describe(&mut doc, two, "Down / Up");
    let mut t = Tried::of(&doc, &json!({"kinds": [sprung(json!({"symbol": "box"}), None)]}).to_string());
    for c in [one, two] {
        t.act(|device| Act::Turn { device, position: 2 }, c);
    }
    let symbols = Laid::of(&doc, &t.read, &Index::of(&doc, &t.read), PageId(1), &[]).symbols(&t.run);
    let mark = |c: DeviceId| symbols.iter().find(|s| s.part == t.part(c)).unwrap().text.clone().unwrap();
    assert_eq!([one, two].map(mark), ["at Up", "position 2"], "two names are none for three positions");

    let name = t.name(one);
    let other = t.name(two);
    let text = json!({"format": "ecad-test/1", "test": "", "steps": [{"do": "turn", "what": name, "to": 2}, {"do": "turn", "what": other, "to": 0}]});
    let script = Script::from_json(&text.to_string()).unwrap();
    let kept: Value = serde_json::from_str(&script.to_json().unwrap()).unwrap();
    assert_eq!((&kept["steps"][0]["to"], &kept["steps"][1]["to"]), (&json!(2), &json!(0)), "a test keeps the number");
    let steps: Vec<String> = t.runs(script).steps.into_iter().map(|s| s.step).collect();
    assert_eq!(steps, [format!("turn {name} to Up"), format!("turn {other} to position 0")]);
}

/// A switch 1-0-2 begins in the position it rests in, and is called by the names of its symbol where the device has none.
#[test]
fn a_switch_begins_where_it_rests_with_the_names_of_its_symbol() {
    let (mut doc, [one, two]) = boxes(&["1", "2"]);
    let mut kind = sprung(json!({"symbol": "box"}), None);
    kind.as_object_mut().unwrap().extend(json!({"position_names": ["1", "0", "2"], "rest": 1}).as_object().unwrap().clone());
    super::stored::store(&mut doc, &json!({"kinds": [kind]}).to_string());
    let figures =
        |doc: &Document| doc.definitions().values().find_map(|d| d.behaviour.main.figures.rest.map(|_| d.behaviour.main.figures.clone())).unwrap();
    assert_eq!((figures(&doc).positions, figures(&doc).position_names.len()), (None, 3), "the names say how many there are");
    doc.edit_parts(|p| p.devices.get_mut(&two).unwrap().description = Some("Hand / Off / Auto".parse().unwrap()));
    let mut t = Tried::of(&doc, "{}");
    assert_eq!(t.state(one), State::At { position: 1 });
    for c in [one, two] {
        t.act(|device| Act::Turn { device, position: 2 }, c);
    }
    let symbols = Laid::of(&doc, &t.read, &Index::of(&doc, &t.read), PageId(1), &[]).symbols(&t.run);
    let mark = |c: DeviceId| symbols.iter().find(|s| s.part == t.part(c)).unwrap().text.clone().unwrap();
    assert_eq!([one, two].map(mark), ["at 2", "at Auto"], "what the device says comes first");
}

/// It rests only where it stays, and has a name for each position or for none.
#[test]
fn a_rest_and_names_that_cannot_be_are_refused() {
    for (said, fits) in [
        (json!({"rest": 2}), true),
        (json!({"rest": 3}), false),
        (json!({"rest": 2, "springs": [{"from": 2, "to": 1}]}), false),
        (json!({"position_names": ["1", "0"]}), false),
        (json!({"position_names": ["1", "0", "a name that is far too long"]}), false),
    ] {
        let mut kind = sprung(json!({"symbol": "box"}), None);
        kind.as_object_mut().unwrap().extend(said.as_object().unwrap().clone());
        let setup = Setup::from_json(&json!({"kinds": [kind]}).to_string());
        assert_eq!(setup.is_ok(), fits, "{said}: {setup:?}");
    }
}
