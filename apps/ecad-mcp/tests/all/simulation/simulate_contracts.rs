//! `simulate` through `execute` (follows "Trying the circuit" in `docs/agents/commands.md`): it reads only, answers how the demo's circuit
//! stands and what came of a test, and says all that is wrong with a test at once.

use ecad_model::Word;
use ecad_model::connectivity::derive::connection_point_position;
use ecad_simulation::command::{DeviceRow, SimulateReply, ValueRow};
use ecad_simulation::setup::Setting;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::common::{Client, as_reply, assert_described, writer};
use crate::mcp_contracts::reader;

const SUPPLY: &str = "400/230 V 3~ 50 Hz";
/// The test kept with the demo.
const PUMP: &str = include_str!("../../../../../examples/demo/test-pump.json");
/// The file of several tests kept with it.
const PUMP_TESTS: &str = include_str!("../../../../../examples/demo/tests-pump.json");
/// The tests of its PLC.
const PLC_TESTS: &str = include_str!("../../../../../examples/demo/tests-plc.json");

fn on_the_demo() -> (TempDir, Client) {
    let (folder, mcp) = crate::common::on_the_demo();
    (folder, Client::new(mcp))
}

/// The demo that does not say what comes in.
fn unfed_demo() -> (TempDir, Client) {
    let (folder, mut c) = on_the_demo();
    c.exec("setdefault", json!({"key": "wiring.incoming_supply", "value": "none"}));
    (folder, c)
}

fn simulate(c: &mut Client, params: Value) -> SimulateReply {
    as_reply(c.exec("simulate", params))
}

/// A test of these steps.
fn test(steps: Value) -> Value {
    json!({"format": "ecad-test/1", "test": "a test", "steps": steps})
}

/// The kind of a refusal, with its sentence.
fn refused(c: &mut Client, params: Value) -> (Value, String) {
    let r = c.call("execute", json!({"command": "simulate", "params": params}));
    assert_eq!(r["isError"], json!(true), "{r}");
    (r["structuredContent"]["kind"].clone(), r["content"][0]["text"].as_str().unwrap().to_string())
}

fn device<'r>(r: &'r SimulateReply, name: &str) -> &'r DeviceRow {
    r.devices.iter().find(|d| d.device == name).unwrap_or_else(|| panic!("no {name}: {:?}", r.devices))
}

/// "Trying the circuit" in `docs/agents/commands.md`: kept, read whole, changed, called otherwise and taken out.
#[test]
fn a_test_is_kept_in_the_project_and_given_back_whole() {
    assert_described(&["tests", "addtest", "removetest"]);
    let (_folder, mut c) = on_the_demo();
    let set: Value = serde_json::from_str(PUMP_TESTS).unwrap();
    let count = set["tests"].as_array().unwrap().len();
    let added = c.exec("addtest", json!({"test": set}));
    let is = |r: &Value, what: &str| r["tests"].as_array().unwrap().iter().all(|t| t["is"] == json!(what) && t.get("wrong").is_none());
    assert!(is(&added, "added") && added["tests"].as_array().unwrap().len() == count, "{added}");
    let log = c.log();
    assert!(is(&c.exec("addtest", json!({"test": set})), "as_it_was"));
    assert_eq!(c.log(), log, "nothing to store");
    let listed = c.exec("tests", json!({}));
    assert_eq!(listed["tests"].as_array().unwrap().len(), count);

    let name = added["tests"][0]["name"].clone();
    let read = c.exec("tests", json!({"read": name}))["content"].clone();
    assert_eq!((&read["format"], &read["tests"][0]["test"]), (&json!("ecad-tests/1"), &name));
    let ran = c.exec("simulate", json!({"test": read}));
    assert_eq!(ran["tests"]["passed"], json!(1), "{ran}");

    // One changed and called otherwise in one step, with a thing that is not there told.
    let mut other = read["tests"][0].clone();
    (other["format"], other["test"]) = (json!("ecad-test/1"), json!("Another name"));
    other["steps"].as_array_mut().unwrap().push(json!({"check": "-H99", "is": "on"}));
    let changed = c.exec("addtest", json!({"test": other, "replace": name}));
    let row = &changed["tests"][0];
    assert_eq!((&row["test"], &row["is"], &row["name"]), (&added["tests"][0]["test"], &json!("changed"), &json!("Another name")));
    assert!(row["wrong"].to_string().contains("-H99"), "{changed}");
    c.exec("undo", json!({}));
    assert_eq!(c.exec("tests", json!({})), listed);

    let before = c.log();
    let mut unknown = test(json!([{"wait_ms": 100}]));
    unknown["ran"] = json!(true);
    let mut unnamed = test(json!([{"wait_ms": 100}]));
    unnamed["test"] = json!(" ");
    for (command, params, why) in [
        ("addtest", json!({"test": unknown}), "ran"),
        ("addtest", json!({"test": unnamed}), "name"),
        ("addtest", json!({"test": test(json!([{"wait_ms": 100}])), "replace": "No such"}), "No test in the project"),
        ("tests", json!({"read": "No such"}), "No test in the project"),
        ("removetest", json!({"test": "No such"}), "No test in the project"),
    ] {
        let r = c.call("execute", json!({"command": command, "params": params}));
        let said = r["content"][0]["text"].as_str().unwrap();
        assert!(r["isError"] == json!(true) && said.contains(why), "{command} {params}: {said}");
    }
    assert_eq!(c.log(), before);
    c.exec("removetest", json!({"test": name}));
    assert_eq!(c.exec("tests", json!({}))["tests"].as_array().unwrap().len(), count - 1);
}

#[test]
fn it_runs_with_writes_off_and_says_what_it_takes() {
    assert_described(&["simulate"]);
    let mut c = reader();
    let before = c.log();
    let r = simulate(&mut c, json!({}));
    assert_eq!((r.took_ms, r.outcome, r.next), (1_000, None, None));
    let r = simulate(&mut c, json!({"test": test(json!([{"wait_ms": 20}])), "setup": {"supply": "24 V DC"}}));
    assert!(r.outcome.is_some_and(|o| o.passed) && r.took_ms == 20);
    assert_eq!(c.log(), before);

    // Every step is in the schema an agent reads.
    let d = c.ok("describe_command", json!({"id": "simulate"}));
    let schema = d["params"].to_string();
    for word in ["press", "give_back", "burnt_out", "wait_ms", "within_ms", "for_ms", "no_notice", "speed", "ramp", "over_ms", "value", "ecad-test/1"]
    {
        assert!(schema.contains(&format!("\"{word}\"")), "{word}: {schema}");
    }
    for word in [
        "ecad-tests/1",
        "tests",
        "note",
        "setup",
        "supply",
        "kinds",
        "safety_relay",
        "channels",
        "by_hand_let_go",
        "also",
        "drive",
        "speed_signal",
        "shunt_release",
        "start",
        "sensors",
        "follows",
        "after_ms",
    ]
    .iter()
    .chain(Setting::WORDS)
    {
        assert!(schema.contains(&format!("\"{word}\"")), "{word}: {schema}");
    }
}

#[test]
fn the_demo_as_drawn_is_told_device_by_device() {
    // As it is nothing has to be asked, and all of it is known.
    let (_folder, mut c) = on_the_demo();
    let r = simulate(&mut c, json!({}));
    assert!(r.unfed.is_empty() && r.unknown.is_empty() && r.supposed.is_empty() && r.notices.is_empty(), "{r:?}");
    assert!(device(&r, "-H02").state == "lit" && device(&r, "-G01").volts == Some(24.0), "{:?}", r.devices);

    // Without what comes in, and with what the sensor draws not said.
    let (_folder, mut c) = unfed_demo();
    c.exec("setprop", json!({"device": "-B01", "key": "current_drawn", "value": null}));
    let (before, doc) = (c.log(), c.doc());
    let dead = simulate(&mut c, json!({}));
    assert_eq!(dead.unfed, ["L1", "L2", "L3"]);
    assert!(device(&dead, "-H02").state == "off" && device(&dead, "-G01").volts == Some(0.0), "{:?}", dead.devices);

    // With every breaker off that is said first, and each dead device names the first on its way.
    let off = simulate(&mut c, json!({"setup": {"supply": SUPPLY, "breakers": "off"}, "run_ms": 100}));
    let said = off.all_off.as_deref().unwrap();
    assert!(said.starts_with("Every breaker is off: -Q01, -Q02 and 2 more.") && said.contains("\"breakers\""), "{said}");
    for (dead, first) in [("-G01", "-Q01"), ("-H02", "-Q01")] {
        let row = device(&off, dead);
        assert_eq!((row.state.as_str(), row.why.as_deref()), ("off", Some(format!("{first} is off, and its supply comes through that").as_str())));
    }
    assert!(serde_json::to_string(&off).unwrap().starts_with("{\"all_off\""));
    let one = json!([{"do": "on", "what": "-Q01"}]);
    let one = simulate(&mut c, json!({"setup": {"supply": SUPPLY, "breakers": "off", "start": one}, "run_ms": 100}));
    assert!(one.all_off.is_none() && device(&one, "-G01").why.as_deref().is_some_and(|w| w.starts_with("-Q02 is off")), "{one:?}");

    let r = simulate(&mut c, json!({"setup": {"supply": SUPPLY}, "run_ms": 100}));
    assert!(r.all_off.is_none());
    assert!(r.unfed.is_empty() && r.outcome.is_none() && r.notices.is_empty(), "{r:?}");
    assert!(r.supposed.is_empty(), "{:?}", r.supposed);
    assert_eq!((r.took_ms, r.next, r.total.devices), (100, None, r.devices.len()));
    let supply = device(&r, "-G01");
    assert_eq!((supply.state.as_str(), supply.volts), ("on", Some(24.0)));
    assert_eq!((device(&r, "-H02").state.as_str(), device(&r, "-K01").state.as_str()), ("lit", "off"));
    let sensor = r.unknown.iter().find(|u| u.device == "-B01").unwrap();
    assert!(sensor.what.len() == 1 && sensor.what[0].contains("current it draws is not known"), "{sensor:?}");
    assert_eq!(simulate(&mut c, json!({"setup": {"supply": SUPPLY}, "run_ms": 100})), r, "the same each time");
    assert!(c.log() == before && c.doc() == doc, "nothing is stored");
}

/// A position is called as in the description of its selector, with its number beside that, and by its number alone where that names none.
#[test]
fn a_position_is_told_by_its_name_and_its_number() {
    let (_folder, mut c) = on_the_demo();
    c.exec("newpage", json!({"title": "Selectors"}));
    for (at, tag) in [(100.0, "S97"), (200.0, "S98")] {
        c.exec("place", json!({"symbol": "sel3", "at": [at, 170.0], "tag": tag}));
    }
    c.exec("setprop", json!({"device": "-S97", "key": "description", "value": "Down / Stop / Up"}));
    let turned = json!([{"do": "turn", "what": "-S97", "to": 2}, {"do": "turn", "what": "-S98", "to": 1}, {"wait_ms": 20}]);
    let r = c.exec("simulate", json!({"test": test(turned.clone())}));
    let steps = r["outcome"]["steps"].as_array().unwrap();
    let told: Vec<_> = steps.iter().map(|s| (s["step"].as_str().unwrap(), s["position"].as_u64())).collect();
    assert_eq!(told, [("turn -S97 to Up", Some(2)), ("turn -S98 to position 1", Some(1)), ("wait 20 ms", None)]);

    let start = json!([turned[0], turned[1]]);
    let r = c.exec("simulate", json!({"setup": {"start": start}, "run_ms": 20}));
    let row = |name: &str| r["devices"].as_array().unwrap().iter().find(|d| d["device"] == json!(name)).unwrap().clone();
    let told = ["-S97", "-S98", "-K01"].map(|name| (row(name)["state"].as_str().unwrap().to_string(), row(name)["position"].as_u64()));
    assert_eq!(told, [("at Up".to_string(), Some(2)), ("in position 1".to_string(), Some(1)), ("off".to_string(), None)]);
}

/// A thing by its id is found whatever name stands beside it, and an id that nothing has is refused though the name is there.
#[test]
fn a_thing_is_found_by_its_id_before_its_name() {
    let (_folder, mut c) = on_the_demo();
    let doc = c.doc();
    let is_it = |d: &&ecad_model::DeviceId| ecad_electrical::devices::tags::tag_shown_of(&doc, **d).as_deref() == Some("-K01");
    let contactor = doc.devices().keys().find(is_it).unwrap().hex();
    let steps = |name: &str, id: &str| test(json!([{"check": name, "id": {"device": id}, "is": "off"}]));
    let r = simulate(&mut c, json!({"test": steps("-K00", &contactor)}));
    let outcome = r.outcome.unwrap();
    assert_eq!((outcome.passed, outcome.steps[0].came.step.as_str()), (true, "check -K01 is off"));
    let (kind, said) = refused(&mut c, json!({"test": steps("-K01", &"0".repeat(32))}));
    assert!(kind == json!("not_found") && said.contains("step 1: -K01 is not in the drawing"), "{kind}: {said}");
}

/// What `examples/README.md` says of the test kept with the demo.
#[test]
fn the_example_test_of_the_demo_passes() {
    let (_folder, mut c) = on_the_demo();
    let pump: Value = serde_json::from_str(PUMP).unwrap();
    let r = simulate(&mut c, json!({"test": pump}));
    let o = r.outcome.unwrap();
    assert!(o.passed && o.failed.is_none(), "{:?}", o.failed);
    assert_eq!((o.steps.len(), r.total.steps), (pump["steps"].as_array().unwrap().len(), o.steps.len()));
    assert!(r.devices.is_empty() && r.notices.is_empty(), "{:?}", r.notices);
    // With no supply the lamp that says the pump stands is dark: the test stops there and says so.
    let (_folder, mut c) = unfed_demo();
    let r = simulate(&mut c, json!({"test": pump}));
    let failed = r.outcome.unwrap().failed.unwrap();
    assert_eq!((failed.step.as_str(), failed.found.as_deref()), ("check -H02 is on", Some("expected that it is on, found off")));
    assert_eq!(r.unfed, ["L1", "L2", "L3"]);
}

/// What `examples/README.md` says of the file of tests kept with the demo.
#[test]
fn the_example_tests_of_the_demo_are_run_as_one() {
    let (_folder, mut c) = on_the_demo();
    let tests: Value = serde_json::from_str(PUMP_TESTS).unwrap();
    let before = c.log();
    let r = simulate(&mut c, json!({"test": tests}));
    let came = r.tests.unwrap();
    assert_eq!((came.passed, came.failed, r.total.tests), (3, 0, 3), "{came:?}");
    assert!(r.outcome.is_none() && r.devices.is_empty() && r.unfed.is_empty(), "the supply is in the file: {:?}", r.unfed);
    assert_eq!(r.took_ms, came.tests.iter().map(|t| t.took_ms).sum::<u64>());

    // What is given beside them comes first. One that fails is told by its step, and the rest are run.
    let r = simulate(&mut c, json!({"test": tests, "setup": {"start": [{"do": "on", "what": "-Q11"}]}}));
    let came = r.tests.unwrap();
    assert_eq!(came.tests.iter().map(|t| t.passed).collect::<Vec<_>>(), [true, true, false]);
    let failed = came.tests[2].failed.as_ref().unwrap();
    assert_eq!(failed.step, "check -M01 is off for 1000 ms");
    let r = simulate(&mut c, json!({"test": tests, "setup": {"start": [{"do": "trip", "what": "-F11"}]}}));
    assert_eq!(r.tests.unwrap().passed, 0, "nothing starts with the overload relay tripped");
    assert_eq!(c.log(), before);

    let mut wrong = tests.clone();
    wrong["tests"][1]["steps"][0]["what"] = json!("-S99");
    let (kind, said) = refused(&mut c, json!({"test": wrong}));
    assert_eq!(kind, json!("not_found"));
    assert!(said.contains("The supply is lost while it runs") && said.contains("nothing is called -S99"), "{said}");
}

/// What `examples/README.md` says of the tests of the demo's PLC, and `docs/user/simulation.md`, "Its PLC".
#[test]
fn the_example_tests_of_the_demos_plc_pass() {
    let (_folder, mut c) = on_the_demo();
    let before = c.log();
    let tests: Value = serde_json::from_str(PLC_TESTS).unwrap();
    let r = simulate(&mut c, json!({"test": tests}));
    let came = r.tests.unwrap();
    assert_eq!((came.passed, came.failed), (8, 0), "{came:?}");
    assert_eq!(c.log(), before);
}

/// The pump of the demo with a flow switch that is told to follow it.
#[test]
fn a_setup_is_told_beside_a_run() {
    let (_folder, mut c) = on_the_demo();
    c.exec("newpage", json!({"title": "Flow"}));
    c.exec("place", json!({"symbol": "flowno", "at": [300.0, 60.0], "tag": "B03"}));
    let setup = json!({
        "supply": SUPPLY,
        "start": [{"do": "press", "what": "-S02"}],
        "figures": {"motor_runs_up_ms": 2000},
        "sensors": [{"sensor": "-B03", "follows": "-M01", "after_ms": 500, "then": "on"}],
    });
    let r = simulate(&mut c, json!({"setup": setup, "run_ms": 300}));
    assert_eq!((device(&r, "-K01").state.as_str(), device(&r, "-B03").state.as_str()), ("pulled in", "off"));
    let r = simulate(&mut c, json!({"setup": setup, "run_ms": 1_000}));
    assert_eq!(device(&r, "-B03").state, "on");
    let speed: f64 = device(&r, "-M01").state.trim_start_matches("turning forward at ").trim_end_matches(" %").parse().unwrap();
    assert!((40.0..60.0).contains(&speed), "half way up after a second: {speed}");
}

/// The example in the command's own help is one that works.
#[test]
fn the_example_in_the_help_passes() {
    let (_folder, mut c) = on_the_demo();
    let help = ecad_engine::commands::help_of("simulate");
    let example = help.split('`').find(|part| part.starts_with(r#"{"setup": {"supply""#)).unwrap_or_else(|| panic!("{help}"));
    let r = simulate(&mut c, serde_json::from_str(example).unwrap());
    let o = r.outcome.unwrap();
    assert!(o.passed, "{:?}", o.failed);
}

#[test]
fn all_that_is_wrong_with_a_test_is_said_at_once() {
    let (_folder, mut c) = on_the_demo();
    let names = test(json!([{"do": "press", "what": "-S99"}, {"do": "press", "what": "-S02"}, {"check": "-K99", "is": "on"}]));
    let (kind, said) = refused(&mut c, json!({"test": names}));
    assert_eq!(kind, json!("not_found"));
    assert!(said.contains("step 1: nothing is called -S99") && said.contains("step 3: nothing is called -K99") && !said.contains("step 2"), "{said}");

    let steps = test(json!([{"do": "press", "what": "-S99"}, {"do": "press", "what": "-M01"}, {"do": "jump", "what": "-S02"}, {"wait": 5}]));
    let (kind, said) = refused(&mut c, json!({"test": steps}));
    assert_eq!(kind, json!("needs_value"));
    for step in ["step 1: ", "step 2: cannot press -M01", "step 3: ", "step 4: "] {
        assert!(said.contains(step), "{step}: {said}");
    }
    for (params, part) in [
        (json!({"test": 5}), "this is not a test"),
        (json!({"test": {"steps": []}}), "this is not a test"),
        (json!({"setup": {"supply": "a lot"}}), "supply: it does not read"),
        (json!({"setup": {"figures": {"timer_ms": 0}}}), "it takes 1..3600000 ms"),
        (json!({"supply": SUPPLY}), "`supply` is not a parameter"),
        (json!({"run_ms": 60_001}), "at most 60000"),
        (json!({"test": test(json!([])), "run_ms": 5}), "no test"),
        (json!({"speed": 5}), "`speed` is not a parameter"),
    ] {
        let (kind, said) = refused(&mut c, params.clone());
        assert!(kind == json!("needs_value") && said.contains(part), "{params}: {kind} {said}");
    }
}

#[test]
fn a_long_answer_is_read_page_by_page() {
    let mut c = reader();
    let mut long = test(json!([{"wait_ms": 1}]));
    long["repeat"] = json!(450);
    let mut pages = Vec::new();
    let mut after = Some(0);
    while let Some(at) = after {
        let r = simulate(&mut c, json!({"test": long, "after": at}));
        assert_eq!(r.total.steps, 450);
        pages.push(r.outcome.unwrap().steps);
        after = r.next;
    }
    assert_eq!(pages.iter().map(Vec::len).collect::<Vec<_>>(), [200, 200, 50]);
    let ends: Vec<u64> = pages.concat().iter().filter_map(|s| s.came.at_ms).collect();
    assert_eq!(ends, (1..=450).collect::<Vec<u64>>());
}

/// The device's tags of the rows Checks has for a device the wrong way round, and of what the simulation says is.
fn wrong_way_round(c: &mut Client) -> (Vec<String>, Vec<String>) {
    let checks = c.exec("checks", json!({"kinds": ["reversed"]}));
    let rows = checks["checks"].as_array().unwrap().iter().map(|r| r["text"].as_str().unwrap().to_string());
    let tag = |said: &str| said.split([' ', ':']).next().unwrap_or_default().to_string();
    let mut checked: Vec<String> = rows.map(|said| tag(&said)).collect();
    let r = simulate(c, json!({"setup": {"supply": "24 V DC"}}));
    let mut tried: Vec<String> = r.notices.into_iter().filter(|n| n.what.contains("the wrong way round")).map(|n| n.about).collect();
    checked.sort();
    tried.sort();
    (checked, tried)
}

/// Where the point `label` of the device with the ID `hex` is on the first page.
fn point(c: &mut Client, hex: &str, label: &str) -> [f64; 2] {
    let doc = c.doc();
    let page = doc.page_order()[0];
    let id = doc.devices().keys().copied().find(|d| d.hex() == hex).unwrap();
    let (point, _) = doc.connection_points_of(id).find(|(_, x)| x.label.as_deref() == Some(label)).unwrap_or_else(|| panic!("no {label}"));
    let at = connection_point_position(&doc, page, point).unwrap();
    [at.x, at.y]
}

/// A sensor, a PLC's card, a plain coil, a plain valve and a transmitter, each the right way round (01) and reversed (02).
#[test]
fn checks_and_the_simulation_say_the_same_of_what_is_reversed() {
    let mut c = writer(0x51_0001);
    let mut x = 40.0;
    let plain = [("prox3", "B", ["1", "3"]), ("plcdi", "A", ["L+", "M"]), ("coil", "K", ["A1", "A2"]), ("valve", "Y", ["A1", "A2"])];
    for (symbol, tag, ends) in plain.into_iter().chain([("pressuretx", "P", ["+", "-"])]) {
        for (n, potentials) in [("01", ["24V", "0V"]), ("02", ["0V", "24V"])] {
            let placed = c.exec("place", json!({"symbol": symbol, "at": [x, 150.0], "tag": format!("{tag}{n}")}));
            let device = placed["device"].as_str().unwrap().to_string();
            if symbol == "pressuretx" {
                c.exec("setprop", json!({"device": format!("-{tag}{n}"), "key": "rating.signal", "value": "4..20 mA"}));
            }
            for ((label, potential), out) in ends.into_iter().zip(potentials).zip([25.0, -25.0]) {
                let [px, py] = point(&mut c, &device, label);
                c.exec("place", json!({"symbol": "terminal_block", "at": [px, py + out], "tag": "X91"}));
                c.exec("wire", json!({"points": [[px, py + out], [px, py]], "potential": potential}));
            }
            x += 40.0;
        }
    }
    let want = |tags: [&str; 3]| (tags.map(String::from).to_vec(), tags.map(String::from).to_vec());
    assert_eq!(wrong_way_round(&mut c), want(["-A02", "-B02", "-P02"]), "a plain coil and valve work either way");
    for tag in ["-Y01", "-Y02"] {
        c.exec("setprop", json!({"device": tag, "key": "has_polarity", "value": "yes"}));
    }
    c.exec("setprop", json!({"device": "-B02", "key": "has_polarity", "value": "no"}));
    assert_eq!(wrong_way_round(&mut c), want(["-A02", "-P02", "-Y02"]));
}

/// 24V and 24V_B through a button each onto one lamp: both are there, and nothing is asked. With a button from the one to the other what 24V_B was
/// taken for is said, and "fed by" settles it.
#[test]
fn a_line_that_could_be_fed_in_two_ways_is_told() {
    let mut c = writer(0x51_0005);
    let lamp = c.exec("place", json!({"symbol": "lamp", "at": [100.0, 60.0], "tag": "H01"}))["device"].as_str().unwrap().to_string();
    let to = point(&mut c, &lamp, "X1");
    let mut buttons = Vec::new();
    for (tag, x, potential, strip) in [("S01", 60.0, "24V", "X91"), ("S02", 140.0, "24V_B", "X92")] {
        let button = c.exec("place", json!({"symbol": "pbno", "at": [x, 150.0], "tag": tag}))["device"].as_str().unwrap().to_string();
        let [px, py] = point(&mut c, &button, "13");
        c.exec("place", json!({"symbol": "terminal_block", "at": [px, py + 25.0], "tag": strip}));
        c.exec("wire", json!({"points": [[px, py + 25.0], [px, py]], "potential": potential}));
        let [fx, fy] = point(&mut c, &button, "14");
        c.exec("wire", json!({"points": [[fx, fy], [fx, 100.0], [to[0], 100.0], to]}));
        buttons.push(button);
    }
    let [px, py] = point(&mut c, &lamp, "X2");
    c.exec("place", json!({"symbol": "terminal_block", "at": [px, py - 25.0], "tag": "X93"}));
    c.exec("wire", json!({"points": [[px, py - 25.0], [px, py]], "potential": "0V"}));
    let table = |c: &mut Client, fed_by: Option<&str>| {
        let mut rows = c.exec("wiresettings", json!({}))["potentials"].clone();
        for r in rows.as_array_mut().unwrap() {
            r.as_object_mut().unwrap().retain(|_, v| !v.is_null());
            r["prefix"] = r.get("prefix").cloned().unwrap_or_else(|| json!(""));
            if r["name"] == json!("24V") || r["name"] == json!("24V_B") {
                (r["supply"], r["kind"], r["follows_incoming"]) = (json!("24 V DC"), json!("dc_plus"), json!(false));
            }
            if let Some(tag) = fed_by.filter(|_| r["name"] == json!("24V_B")) {
                r["fed_by"] = json!(tag);
            }
        }
        c.exec("wiresettings", json!({"potentials": rows}));
    };
    table(&mut c, None);
    for button in ["-S01", "-S02"] {
        let steps = json!([{"check": "-H01", "is": "off"}, {"do": "press", "what": button}, {"check": "-H01", "is": "on"}]);
        let r = simulate(&mut c, json!({"test": test(steps)}));
        assert!(r.outcome.as_ref().is_some_and(|o| o.passed), "{button}: {r:?}");
        assert_eq!((&r.supposed, r.total.supposed), (&vec![], 0));
    }
    let button = c.exec("place", json!({"symbol": "pbno", "at": [100.0, 210.0], "tag": "S03"}))["device"].as_str().unwrap().to_string();
    // Each onto the line between the terminals and the button that is there.
    for (end, fed, out) in [("13", &buttons[0], [80.0, 5.0]), ("14", &buttons[1], [120.0, -5.0])] {
        let ([px, py], [x, y]) = (point(&mut c, &button, end), point(&mut c, fed, "13"));
        c.exec("wire", json!({"points": [[px, py], [px, py + out[1]], [out[0], py + out[1]], [out[0], y + 10.0], [x, y + 10.0]]}));
    }
    let r = simulate(&mut c, json!({}));
    let said: Vec<(&str, &str, &str)> = r.supposed.iter().map(|s| (s.line.as_str(), s.taken.word(), s.by.as_str())).collect();
    assert_eq!((said, r.total.supposed), (vec![("24V_B", "led_to", "-S03")], 1));
    assert!(r.supposed[0].what.contains("-X92") && r.supposed[0].what.contains("fed by"), "{}", r.supposed[0].what);
    table(&mut c, Some("-X92"));
    let r = simulate(&mut c, json!({}));
    assert_eq!(r.supposed.iter().map(|s| s.line.as_str()).collect::<Vec<_>>(), ["24V"], "the other one is settled");
}

/// The digital channels of a card are told with it, as the analogue ones are.
#[test]
fn a_card_tells_what_each_of_its_channels_reads() {
    let mut c = writer(0x51_0003);
    let placed = c.exec("place", json!({"symbol": "plcdi", "at": [60.0, 150.0], "tag": "A01"}));
    let card = placed["device"].as_str().unwrap().to_string();
    c.exec("place", json!({"symbol": "chdi", "at": [140.0, 60.0], "device": "-A01"}));
    for (label, potential) in [("L+", "24V"), ("M", "0V")] {
        let [x, y] = point(&mut c, &card, label);
        c.exec("place", json!({"symbol": "terminal_block", "at": [x, y + 25.0], "tag": "X91"}));
        c.exec("wire", json!({"points": [[x, y + 25.0], [x, y]], "potential": potential}));
    }
    let r = simulate(&mut c, json!({"setup": {"supply": "24 V DC"}}));
    let input = device_values(&r, "-A01")[0].clone();
    assert_eq!((input.value.as_str(), input.takes.as_str()), ("0", "0 or 1"));
    let start = json!([{"do": "force", "what": input.what, "to": 1}]);
    let r = simulate(&mut c, json!({"setup": {"supply": "24 V DC", "start": start}}));
    assert_eq!(device_values(&r, "-A01")[0], ValueRow { value: "1".to_string(), ..input });
}

/// A pressure transmitter in a loop with an analogue input, tried as an agent does it.
#[test]
fn a_value_goes_from_a_transmitter_to_an_analogue_input() {
    let mut c = writer(0x51_0002);
    let device = |placed: Value| placed["device"].as_str().unwrap().to_string();
    let tx = device(c.exec("place", json!({"symbol": "pressuretx", "at": [60.0, 150.0], "tag": "B01"})));
    for (key, value) in [("rating.signal", "4..20 mA"), ("rating.range", "0..10 bar")] {
        c.exec("setprop", json!({"device": "-B01", "key": key, "value": value}));
    }
    let card = device(c.exec("place", json!({"symbol": "plcai", "at": [220.0, 150.0], "tag": "A01"})));
    c.exec("place", json!({"symbol": "chai", "at": [140.0, 60.0], "device": "-A01"}));
    for (hex, label, potential, out) in [(&tx, "+", "24V", 25.0), (&card, "L+", "24V", 25.0), (&card, "M", "0V", 25.0)] {
        let [x, y] = point(&mut c, hex, label);
        c.exec("place", json!({"symbol": "terminal_block", "at": [x, y + out], "tag": "X91"}));
        c.exec("wire", json!({"points": [[x, y + out], [x, y]], "potential": potential}));
    }
    // From - of the transmitter to the channel's point for a current.
    let doc = c.doc();
    let page = doc.page_order()[0];
    let id = doc.devices().keys().copied().find(|d| d.hex() == card).unwrap();
    let is_current = |x: &ecad_model::ConnectionPoint| {
        x.key.as_ref().and_then(|k| k.channel()).is_some_and(|(_, role)| role == ecad_model::ChannelRole::CurrentPlus)
    };
    let (current, _) = doc.connection_points_of(id).find(|(_, x)| is_current(x)).unwrap();
    let to = connection_point_position(&doc, page, current).unwrap();
    let from = point(&mut c, &tx, "-");
    c.exec("wire", json!({"points": [from, [from[0], 100.0], [to.x, 100.0], [to.x, to.y]]}));

    let r = simulate(&mut c, json!({"setup": {"supply": "24 V DC"}}));
    assert!(r.notices.is_empty(), "{:?}", r.notices);
    let sensor = &device_values(&r, "-B01")[0];
    assert_eq!((sensor.what.as_str(), sensor.value.as_str(), sensor.takes.as_str()), ("-B01", "0 bar", "0..10 bar"));
    let input = device_values(&r, "-A01").iter().find(|v| v.value == "4 mA").unwrap_or_else(|| panic!("{:?}", r.devices)).what.clone();

    let steps = json!([
        {"wait_ms": 20}, {"do": "set", "what": "-B01", "to": 5}, {"check": input, "above": 11.9}, {"check": input, "below": 12.1, "of": "value"},
        {"do": "ramp", "what": "-B01", "to": 10, "over_ms": 3000}, {"check": input, "above": 19.9},
        {"do": "force", "what": input, "to": 4}, {"check": input, "below": 4.1}
    ]);
    let r = simulate(&mut c, json!({"setup": {"supply": "24 V DC"}, "test": test(steps)}));
    assert!(r.outcome.as_ref().is_some_and(|o| o.passed) && r.took_ms == 3_020, "{r:?}");
    let steps = json!([{"do": "set", "what": "-B01", "to": 12}, {"do": "set", "what": input, "to": 5}]);
    let (kind, said) = refused(&mut c, json!({"setup": {"supply": "24 V DC"}, "test": test(steps)}));
    assert_eq!(kind, json!("needs_value"));
    assert!(said.contains("step 1: cannot set -B01 to 12: it takes 0..10 bar") && said.contains("step 2: cannot set"), "{said}");
}

fn device_values<'r>(r: &'r SimulateReply, name: &str) -> &'r [ValueRow] {
    &device(r, name).values
}

/// A device with a symbol of the project's own between the supply and a lamp: what it can be is asked, and the answer given back.
#[test]
fn what_nothing_is_known_of_is_asked_and_can_be_given() {
    let mut c = writer(0x51_0004);
    let point = |key: &str, x: f64, y: f64| json!({"key": key, "label": key, "at": [x, y]});
    c.exec(
        "symbolnew",
        json!({
            "name": "Box relay", "key": "kbox", "defaults": {"prefix": "K"},
            "slots": [{"text": "tag", "at": [-6.0, 0.0], "h": "right", "v": "middle"}],
            "graphics": [{"kind": "polyline", "vertices": [[-5.0, -5.0], [20.0, -5.0], [20.0, 5.0], [-5.0, 5.0]], "closed": true}],
            "points": [point("A1", 0.0, 10.0), point("A2", 0.0, -10.0), point("13", 15.0, 10.0), point("14", 15.0, -10.0)],
        }),
    );
    let relay = c.exec("place", json!({"symbol": "kbox", "at": [60.0, 200.0], "tag": "K01"}))["device"].as_str().unwrap().to_string();
    c.exec("place", json!({"symbol": "kbox", "at": [200.0, 200.0], "tag": "K02"}));
    let lamp = c.exec("place", json!({"symbol": "lamp", "at": [75.0, 150.0], "tag": "H01"}))["device"].as_str().unwrap().to_string();
    for (hex, label, potential, out) in
        [(&relay, "A1", "24V", 25.0), (&relay, "13", "24V", 25.0), (&relay, "A2", "0V", -25.0), (&lamp, "X2", "0V", -25.0)]
    {
        let [x, y] = self::point(&mut c, hex, label);
        c.exec("place", json!({"symbol": "terminal_block", "at": [x, y + out], "tag": "X91"}));
        c.exec("wire", json!({"points": [[x, y + out], [x, y]], "potential": potential}));
    }
    let (from, to) = (self::point(&mut c, &relay, "14"), self::point(&mut c, &lamp, "X1"));
    c.exec("wire", json!({"points": [from, to], "potential": "24V"}));
    let before = c.log();

    let r = simulate(&mut c, json!({"setup": {"supply": "24 V DC"}}));
    let h = device(&r, "-H01");
    assert!(h.state == "off" && h.why.as_deref().is_some_and(|w| w.contains("-K01")), "{h:?}");
    let [row] = r.behind.as_slice() else { panic!("{:?}", r.behind) };
    assert_eq!((row.device.as_str(), row.dead.as_slice(), row.more), ("-K01", ["-H01".to_string()].as_slice(), 0));
    let [asked] = r.kinds.as_slice() else { panic!("one example of a symbol: {:?}", r.kinds) };
    assert_eq!((asked.symbol.as_deref(), asked.device.as_str(), asked.devices), (Some("kbox"), "-K01", 2));
    assert_eq!((asked.points.join(" "), asked.can_be[0].word()), ("13 14 A1 A2".to_string(), "relay"));
    let proposal = asked.proposal.clone().unwrap();
    assert_eq!(proposal, json!({"symbol": "kbox", "is": "relay", "coil": ["A1", "A2"], "ways": [{"pole": "no", "points": ["13", "14"]}]}));

    let given = |kinds: Value| json!({"supply": "24 V DC", "kinds": kinds});
    let r = simulate(&mut c, json!({"setup": given(json!([proposal]))}));
    assert_eq!((device(&r, "-H01").state.as_str(), device(&r, "-K01").state.as_str()), ("lit", "pulled in"));
    assert!(r.behind.is_empty() && r.kinds.is_empty());
    // In a test, and for one device by its name.
    let of_one = json!([{"device": "-K01", "is": "button", "ways": [{"pole": "no", "points": ["13", "14"]}]}]);
    let steps = json!([{"check": "-H01", "is": "off"}, {"do": "press", "what": "-K01"}, {"check": "-H01", "is": "on", "within_ms": 50}]);
    let mut own = test(steps);
    own["setup"] = given(of_one);
    let r = simulate(&mut c, json!({"test": own, "setup": given(json!([proposal]))}));
    assert!(r.outcome.is_some_and(|o| o.passed), "a kind of the device comes before that of its symbol");
    let wrong = json!([{"device": "-K01", "is": "relay"}, {"symbol": "nobox", "is": "load", "points": ["1", "2"]}]);
    let (kind, said) = refused(&mut c, json!({"setup": given(wrong)}));
    assert_eq!(kind, json!("needs_value"));
    assert!(said.contains("kinds 1: \"coil\" is missing") && said.contains("kinds 2: nothing in the circuit is drawn with"), "{said}");
    assert_eq!(c.log(), before, "nothing is stored");

    // Stored with the symbol, a trial needs none in its setup.
    let mut form = proposal.as_object().unwrap().clone();
    form.remove("symbol");
    let stored = c.exec("givekind", json!({"symbol": "kbox", "kind": form}));
    assert_eq!((&stored["of"], &stored["is"], &stored["updated"]), (&json!("kbox"), &json!("relay"), &json!(2)));
    let at_work = |c: &mut Client| {
        let r = simulate(c, json!({"setup": {"supply": "24 V DC"}}));
        (device(&r, "-H01").state.clone(), device(&r, "-K01").state.clone(), r.kinds.len())
    };
    assert_eq!(at_work(&mut c), ("lit".into(), "pulled in".into(), 0));
    c.exec("undo", json!({}));
    assert_eq!(at_work(&mut c).2, 1, "one step");
    c.exec("redo", json!({}));

    // One device, its part, and a kind that the symbol has no points for.
    let timed = c.exec("givekind", json!({"device": "-K01", "kind": {"is": "timer", "timing": "on_delay", "time_ms": 5000}}));
    assert_eq!((&timed["is"], timed.get("wrong")), (&json!("timer"), None));
    let off = simulate(&mut c, json!({"setup": {"supply": "24 V DC"}, "run_ms": 1000}));
    assert_eq!(device(&off, "-H01").state, "off", "its time is not over");
    c.exec("givekind", json!({"device": "-K01"}));
    assert_eq!(at_work(&mut c).0, "lit");
    let lacks = c.exec("givekind", json!({"device": "-K02", "kind": {"is": "safety_relay"}}));
    assert!(!lacks["wrong"].as_array().unwrap().is_empty(), "{lacks}");
    c.exec("undo", json!({}));
    c.exec("partset", json!({"device": "-K02", "manufacturer_part_no": "T-1"}));
    c.exec("givekind", json!({"device": "-K02", "part": true, "kind": {"is": "timer", "timing": "on_delay", "time_ms": 5000}}));
    let told = c.exec("checks", json!({"kinds": ["kinds-differ"]}));
    let [row] = told["checks"].as_array().unwrap().as_slice() else { panic!("{told}") };
    assert_eq!(row["which"], "-K02: its part says Timer, its symbol Coil with contacts; the part's holds");

    // What cannot be stored is refused and changes nothing.
    let before = c.log();
    for (params, why) in [
        (json!({"symbol": "coil", "kind": {"is": "relay", "coil": ["A1", "A2"]}}), "No symbol of the project"),
        (json!({"symbol": "kbox", "kind": {"is": "relay", "coil": ["A1", "A9"]}}), "A9"),
        (json!({"symbol": "kbox", "kind": {"is": "relay"}}), "coil"),
        (json!({"device": "-K01", "kind": {"is": "relay", "coil": ["A1", "A2"]}}), "points and contacts are its symbol's"),
        (json!({"symbol": "kbox", "device": "-K01"}), "one of the two"),
        (json!({"device": "-K99"}), "-K99"),
    ] {
        let r = c.call("execute", json!({"command": "givekind", "params": params}));
        let said = r["content"][0]["text"].as_str().unwrap();
        assert!(r["isError"] == json!(true) && said.contains(why), "{params}: {said}");
    }
    assert_eq!(c.log(), before);
}

#[test]
fn a_kind_is_an_edit_that_a_server_with_writes_off_refuses() {
    assert_described(&["givekind"]);
    let mut c = reader();
    let r = c.call("execute", json!({"command": "givekind", "params": {"device": "-K1"}}));
    assert_eq!(r["isError"], json!(true), "{r}");
}
