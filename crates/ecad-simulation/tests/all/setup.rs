//! How a circuit is set up for a trial: its supply, how devices stand, the figures, and the sensors that follow a device.

use ecad_model::Word;
use ecad_simulation::model::{Circuit, Names, Part, Thing};
use ecad_simulation::run::{Act, Run, State};
use ecad_simulation::script::{Fixed, Given, Outcome, Refusal, Runner, Script, Wrong};
use ecad_simulation::setup::{Breakers, GivenSetup, Setting, Setup};

use super::engine::pump::pump;
use super::engine::whole::machine;
use super::script::{Called, analogue, called, motor, script};

pub(super) fn a_pump() -> (Circuit, Called) {
    let (bench, [start, contactor, motor, flow, timer]) = pump();
    let names = called(&[("-S1", start), ("-K1", contactor), ("-M1", motor), ("-B1", flow), ("-K2", timer)]);
    (bench.run.circuit().clone(), names)
}

fn a_machine() -> (Circuit, Called) {
    let (b, [breaker, supply, card, sensor, selector, contactor, lamp]) = machine();
    let parts = [("-Q1", breaker), ("-T1", supply), ("-A1", card), ("-B1", sensor), ("-S1", selector), ("-K1", contactor), ("-H1", lamp)];
    let mut names = called(&parts);
    names.0.insert("%Q0.0".to_string(), Thing::Output(card, 0));
    names.0.insert("%I0.0".to_string(), Thing::Input(card, 0));
    (b.run.circuit().clone(), names)
}

fn setup(json: &str) -> Setup {
    Setup::from_json(json).unwrap_or_else(|e| panic!("{json}: {e}"))
}

fn part((_, names): &(Circuit, Called), name: &str) -> Part {
    let Some(Thing::Part(part)) = names.find(name) else { panic!("{name}") };
    part
}

/// The circuit begun as `json` has it. The run it was tried on stands and goes on as one made anew.
fn begun(on: &(Circuit, Called), json: &str) -> Run {
    let (begins, mut kept) = setup(json).begun(&on.0, &on.1).unwrap();
    assert_eq!(begins, setup(json).begins(&on.0, &on.1).unwrap());
    let anew = Run::new(on.0.clone(), begins);
    let mut other = anew.clone();
    for ms in [0, 5, 60, 700, 5000] {
        for run in [&mut kept, &mut other] {
            run.advance(ms);
        }
        assert_eq!((kept.now_ms(), kept.setting(), kept.solve_from(None)), (other.now_ms(), other.setting(), other.solve_from(None)), "{json}");
        assert_eq!(kept.notices(), other.notices(), "{json}");
    }
    kept.reset();
    assert_eq!((kept.setting(), kept.solve_from(None)), (anew.setting(), anew.solve_from(None)), "{json}, after a reset");
    anew
}

fn tried(on: &(Circuit, Called), beside: &str, steps: &str) -> Outcome {
    Runner::new(&on.0, &setup(beside), script(steps), &on.1).unwrap().run_to_end()
}

/// What is wrong with a setup on this circuit.
fn refused(on: &(Circuit, Called), json: &str) -> Vec<String> {
    let Refusal::Setup(wrong) = setup(json).begins(&on.0, &on.1).unwrap_err() else { panic!("{json}") };
    wrong.iter().map(ToString::to_string).collect()
}

const WHOLE: &str = r#"{
    "supply": "400/230 V 3~ 50 Hz",
    "start": [ { "do": "off", "what": "-Q1" }, { "do": "turn", "what": "-S1", "to": 2 }, { "do": "set", "what": "-B1", "to": 5 } ],
    "figures": { "coil_pulls_in_percent": 80, "motor_runs_up_ms": 3000 },
    "sensors": [
        { "sensor": "-B2", "follows": "-M1", "after_ms": 2000, "then": "on" },
        { "sensor": "-B3", "follows": "-M1", "after_ms": 0, "then": "off" },
        { "sensor": "-B4", "follows": "-Y1", "after_ms": 500, "to": 7.5 }
    ]
}"#;

#[test]
fn it_is_json_there_and_back_and_says_only_what_differs() {
    let whole = setup(WHOLE);
    assert_eq!(serde_json::to_value(&whole).unwrap(), serde_json::from_str::<serde_json::Value>(WHOLE).unwrap());
    assert_eq!(setup(&whole.to_json().unwrap()), whole);
    assert_eq!(serde_json::from_str::<Setup>(&whole.to_json().unwrap()).unwrap(), whole);
    let said: Vec<String> = whole.sensors.iter().map(ToString::to_string).collect();
    assert_eq!(said, ["-B2 goes on 2000 ms after -M1 runs", "-B3 goes off 0 ms after -M1 runs", "-B4 goes to 7.5 in 500 ms while -Y1 runs"]);
    assert_eq!((Setup::default().to_json().unwrap().as_str(), Setup::default().is_usual(), whole.is_usual()), ("{}", true, false));
    for supply in ["230 V 1~", "24 V DC", "120/240 V 1~ 60 Hz", "400 V 3~"] {
        let one = setup(&format!(r#"{{ "supply": "{supply}" }}"#));
        assert!(one.supply.is_some() && setup(&one.to_json().unwrap()) == one, "{supply}");
    }
}

#[test]
fn all_that_does_not_read_is_said_at_once() {
    let wrong = Setup::from_json(
        r#"{ "supply": "a lot", "speed": 3, "start": [ {"wait_ms":5}, {"do":"off","what":"-Q1"}, {"do":"jump","what":"-Q1"},
            {"do":"ramp","what":"-B1","to":3,"over_ms":5}, {"do":"off","what":"-Q1","note":"x"} ],
        "figures": { "motor_runs_up_ms": 0, "weight": 3, "timer_ms": "long" },
        "sensors": [ {"sensor":"-B1","follows":"-M1","then":"on"}, {"sensor":"-B1","follows":"-M1","after_ms":5},
            {"sensor":"-B1","follows":"-M1","after_ms":5,"then":"up"}, {"sensor":"-B1","follows":"-M1","after_ms":5,"to":3,"then":"on"} ] }"#,
    );
    let said = wrong.unwrap_err().to_string();
    for part in [
        "setup, supply: it does not read",
        r#""speed" does not belong here"#,
        "setup, start 1: wait 5 ms takes time",
        "setup, start 3: unknown step word `jump`",
        "setup, start 4: ramp -B1 to 3 over 5 ms takes time",
        r#"setup, start 5: "note" does not belong here"#,
        "cannot set motor_runs_up_ms to 0: it takes 1..600000 ms",
        "unknown figure word `weight`",
        r#""timer_ms" is to be a number"#,
        r#"setup, sensors 1: "after_ms" is missing"#,
        r#"setup, sensors 2: "then" is missing"#,
        "setup, sensors 3: unknown state word `up` (allowed: on, off)",
        r#"setup, sensors 4: "then" does not belong here"#,
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(!said.contains("start 2"), "{said}");
    for none in ["7", r#"{ "start": 3 }"#, r#"{ "figures": [] }"#, r#"{ "supply": 24 }"#, "{"] {
        assert!(Setup::from_json(none).is_err(), "{none}");
    }
}

#[test]
fn all_that_does_not_fit_the_circuit_is_said_at_once() {
    let on = a_machine();
    let said = refused(
        &on,
        r#"{ "start": [ {"do":"off","what":"-Q9"}, {"do":"on","what":"-K1"}, {"do":"off","what":"-Q1"}, {"do":"trip","what":"-Q1"} ],
        "sensors": [ {"sensor":"-B9","follows":"-K1","after_ms":5,"then":"on"}, {"sensor":"-K1","follows":"-K1","after_ms":5,"then":"on"},
            {"sensor":"-B1","follows":"-S1","after_ms":5,"then":"on"}, {"sensor":"-B1","follows":"-K9","after_ms":5,"then":"on"},
            {"sensor":"-B1","follows":"-K1","after_ms":5,"to":5}, {"sensor":"-B1","follows":"-K1","after_ms":5,"then":"on"},
            {"sensor":"-B1","follows":"-H1","after_ms":5,"then":"off"} ] }"#,
    );
    let want = [
        "sensors 1: nothing is called -B9",
        "sensors 2: -K1 is no sensor that can go there",
        "sensors 3: -S1 is never on or off",
        "sensors 4: nothing is called -K9",
        "sensors 5: -B1 is no sensor",
        "sensors 7: -B1 follows one device already",
        "start 1: nothing is called -Q9",
        "start 2: cannot turn on -K1",
        "start 4: cannot trip -Q1: it is off",
    ];
    assert_eq!(said.len(), want.len(), "{said:?}");
    for (said, want) in said.iter().zip(want) {
        assert!(said.contains(want), "{want}: {said}");
    }
    let outside = refused(&analogue(), r#"{ "sensors": [ {"sensor":"-B1","follows":"-A1","after_ms":5,"to":11} ] }"#);
    assert!(outside[0].contains("it takes 0..10 bar"), "{outside:?}");
}

#[test]
fn each_figure_has_its_range_and_changes_what_it_says() {
    let on = motor();
    let usual = Setup::default().begins(&on.0, &on.1).unwrap().figures;
    for setting in Setting::ALL {
        let takes = setting.takes();
        assert!(takes.contains(&setting.usual()), "{setting:?}");
        let json = |value: f64| format!(r#"{{ "figures": {{ "{}": {value} }} }}"#, setting.word());
        for outside in [takes.start() - 0.5, takes.end() + 0.5] {
            let said = Setup::from_json(&json(outside)).unwrap_err().to_string();
            assert!(said.contains(&format!("it takes {}..{} {}", takes.start(), takes.end(), setting.unit())), "{said}");
        }
        // The usual value is no change, and one beside it changes one figure.
        assert_eq!(setup(&json(setting.usual())).begins(&on.0, &on.1).unwrap().figures.pull_in_ms, usual.pull_in_ms);
        assert_ne!(setup(&json(setting.usual() + 1.0)).begins(&on.0, &on.1).unwrap().figures, usual, "{setting:?}");
    }
    let said = refused(&on, r#"{ "figures": { "coil_lets_go_percent": 90, "input_off_percent": 70 } }"#);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].ends_with("coil_lets_go_percent is to be no more than coil_pulls_in_percent"), "{said:?}");

    let steps = r#"{"do":"on","what":"-S2"}, {"wait_ms":1500}, {"check":"-M1","above":99,"of":"speed"}"#;
    assert!(tried(&on, "{}", steps).passed);
    let slow = tried(&on, r#"{ "figures": { "motor_runs_up_ms": 5000 } }"#, steps);
    assert!(!slow.passed && slow.setup.is_some_and(|s| s.figures[&Setting::MotorRunsUpMs] == 5_000.0));
}

/// The default state of a breaker is on, as drawn. One word has them all off; an overload relay is no breaker a person switches.
#[test]
fn breakers_begin_on_and_one_word_has_them_off() {
    let on = motor();
    let [breaker, overload] = ["-Q1", "-F1"].map(|n| part(&on, n));
    let states = |json: &str| {
        let run = begun(&on, json);
        [breaker, overload].map(|p| run.state(p).unwrap())
    };
    assert_eq!(states("{}"), [State::On; 2]);
    assert_eq!(states(r#"{ "breakers": "off" }"#), [State::Off, State::On]);
    assert_eq!(states(r#"{ "breakers": "on" }"#), [State::On; 2]);
    // The start goes over it, device by device.
    assert_eq!(states(r#"{ "breakers": "off", "start": [ {"do":"on","what":"-Q1"} ] }"#), [State::On; 2]);
    assert_eq!(states(r#"{ "breakers": "on", "start": [ {"do":"off","what":"-Q1"} ] }"#), [State::Off, State::On]);
    let mut run = begun(&on, r#"{ "breakers": "off" }"#);
    assert!(run.all_off().is_some_and(|all| all.contains(&breaker) && !all.contains(&overload)));
    run.act(Act::Switch { device: breaker, on: true }).unwrap();
    assert_eq!(run.all_off(), None);
    run.reset();
    assert_eq!(run.state(breaker), Some(State::Off));

    // What the upper setup says is heard, also that they are on.
    let over = |upper: &str, under: &str| setup(upper).over(&setup(under), &on.1).breakers;
    assert_eq!(over("{}", r#"{ "breakers": "off" }"#), Some(Breakers::Off));
    assert_eq!(over(r#"{ "breakers": "on" }"#, r#"{ "breakers": "off" }"#), Some(Breakers::On));
    // Left out when it is, and refused when it is another word.
    assert_eq!(setup(r#"{ "breakers": "off" }"#).to_json().unwrap(), "{\n  \"breakers\": \"off\"\n}");
    let said = Setup::from_json(r#"{ "breakers": "in" }"#).unwrap_err().to_string();
    assert_eq!(said, "setup, breakers: unknown breakers word `in` (allowed: on, off)");
}

/// A lamp behind a power supply, with a breaker before the supply and one behind it.
#[test]
fn the_first_breaker_that_is_off_is_why() {
    let on = a_machine();
    let [breaker, lamp, contactor] = ["-Q1", "-H1", "-K1"].map(|n| part(&on, n));
    let mut run = begun(&on, r#"{ "breakers": "off", "start": [ {"do":"on","what":"%Q0.0"} ] }"#);
    run.advance(100);
    assert_eq!((run.first_breaker_off(lamp), run.first_breaker_off(contactor)), (Some(breaker), Some(breaker)), "before the supply that feeds it");
    run.act(Act::Switch { device: breaker, on: true }).unwrap();
    run.advance(100);
    assert_eq!(run.first_breaker_off(lamp), None);
}

#[test]
fn a_circuit_begins_as_it_is_set_up_and_again_after_a_reset() {
    let on = a_machine();
    let mut run = begun(
        &on,
        r#"{ "start": [ {"do":"turn","what":"-S1","to":2}, {"do":"on","what":"%Q0.0"}, {"do":"on","what":"-B1"}, {"do":"force","what":"%I0.0","to":0} ] }"#,
    );
    let [selector, contactor, lamp, card] = ["-S1", "-K1", "-H1", "-A1"].map(|n| part(&on, n));
    for _ in 0..2 {
        assert_eq!((run.now_ms(), run.state(selector)), (0, Some(State::At { position: 2 })));
        assert_eq!((run.state(lamp), run.output(card, 0)), (Some(State::Lit), Some(true)));
        run.advance(100);
        assert_eq!((run.state(contactor), run.input(card, 0)), (Some(State::PulledIn), Some(false)));
        run.act(Act::Turn { device: selector, position: 0 }).unwrap();
        run.reset();
    }
    // A switch that stays is put, however often it is said.
    let on = motor();
    let stop = part(&on, "-S0");
    for (json, state) in [
        (r#"{ "start": [ {"do":"on","what":"-S0"}, {"do":"on","what":"-S0"} ] }"#, State::On),
        (r#"{ "start": [ {"do":"off","what":"-S0"} ] }"#, State::Off),
    ] {
        assert_eq!(begun(&on, json).state(stop), Some(state), "{json}");
    }
    let mut run = begun(&analogue(), r#"{ "start": [ {"do":"set","what":"-B1","to":5} ] }"#);
    run.advance(20);
    assert_eq!(run.value(Thing::Part(part(&analogue(), "-B1"))).unwrap().to_string(), "5 bar");
}

const FLOW: &str = r#"{ "sensors": [ { "sensor": "-B1", "follows": "-M1", "after_ms": 2000, "then": "on" } ] }"#;
/// Starts the pump, and lets it run longer than it may without flow.
const RUNS: &str = r#"{"do":"press","what":"-S1"}, {"check":"-K1","is":"on","within_ms":200}, {"do":"let_go","what":"-S1"},
    {"check":"-M1","is":"on","for_ms":10000}"#;

#[test]
fn a_pump_runs_when_its_flow_comes_and_is_stopped_when_it_does_not() {
    let on = a_pump();
    let out = tried(&on, FLOW, &format!(r#"{RUNS}, {{"check":"-B1","is":"on"}}"#));
    assert!(out.passed, "{out:#?}");
    // The flow switch stays where it is: the timer stops the pump, and it does not start again.
    let out = tried(&on, "{}", RUNS);
    let failed = out.steps.iter().find(|s| s.ok == Some(false)).unwrap();
    assert!(failed.found.as_deref().is_some_and(|f| f.contains("found off")), "{failed:?}");
    let steps = format!(r#"{}, {{"wait_ms":2900}}, {{"check":"-K1","is":"on"}}, {{"check":"-K1","is":"off","within_ms":200,"for_ms":5000}}"#, START);
    assert!(tried(&on, "{}", &steps).passed);
    // Flow that comes too late does not help.
    assert!(tried(&on, &FLOW.replace("2000", "3500"), &steps).passed);
}

const START: &str = r#"{"do":"press","what":"-S1"}, {"wait_ms":50}, {"do":"let_go","what":"-S1"}"#;

#[test]
fn a_sensor_moves_so_long_after_its_device_and_back_when_that_stands() {
    let on = a_pump();
    let steps = |goes: [&str; 2]| {
        format!(
            r#"{{"check":"-B1","is":"{1}"}}, {START}, {{"wait_ms":1900}}, {{"check":"-B1","is":"{1}"}}, {{"wait_ms":100}},
            {{"check":"-B1","is":"{0}"}}, {{"do":"lose","what":"L"}}, {{"check":"-M1","is":"on"}}, {{"check":"-B1","is":"{0}","for_ms":900}},
            {{"check":"-M1","is":"off","within_ms":200}}, {{"wait_ms":5}}, {{"check":"-B1","is":"{1}"}}"#,
            goes[0], goes[1]
        )
    };
    let on = (on.0, {
        let mut names = on.1;
        names.0.insert("L".to_string(), Thing::Mains(0));
        names
    });
    let out = tried(&on, FLOW, &steps(["on", "off"]));
    assert!(out.passed, "{out:#?}");
    // One that goes off begins on. Its contact keeps the timer dead, and the pump is stopped 3 s after it went off.
    let out = tried(&on, &FLOW.replace(r#""on""#, r#""off""#), &steps(["off", "on"]));
    assert!(out.passed, "{out:#?}");
}

#[test]
fn a_person_wins_until_the_device_moves_again() {
    let on = a_pump();
    let [start, motor, flow] = ["-S1", "-M1", "-B1"].map(|n| part(&on, n));
    let mut run = begun(&on, FLOW);
    run.act(Act::Press(start)).unwrap();
    run.advance(1_000);
    run.act(Act::LetGo(start)).unwrap();
    run.act(Act::Sense { device: flow, on: true }).unwrap();
    run.advance(500);
    run.act(Act::Sense { device: flow, on: false }).unwrap();
    run.advance(1_400);
    assert_eq!(run.state(flow), Some(State::Off), "its time is over, and the person has it off");
    // The timer stops the pump. When it is started again the sensor follows anew.
    run.advance(3_000);
    assert_eq!(run.state(motor), Some(State::Off), "stopped");
    run.act(Act::Press(start)).unwrap();
    run.advance(2_500);
    assert_eq!(run.state(flow), Some(State::On));
}

#[test]
fn a_sensor_with_a_value_goes_evenly_there_and_back() {
    let on = analogue();
    let (sensor, thing) = (part(&on, "-B1"), Thing::Part(part(&on, "-B1")));
    let json = r#"{ "sensors": [ {"sensor":"-B1","follows":"-A1","after_ms":1000,"to":8} ] }"#;
    let mut run = begun(&on, json);
    let near = |run: &Run, value: f64| assert!((run.set_to(thing).unwrap() - value).abs() < 0.45, "{:?} is not {value}", run.set_to(thing));
    run.advance(500);
    near(&run, 4.0);
    run.advance(520);
    assert_eq!(run.set_to(thing), Some(8.0));
    let solved = run.solved();
    run.advance(1_000);
    assert_eq!(run.solved(), solved, "there it rests");
    run.act(Act::Lose(ecad_simulation::run::Source::Mains(0))).unwrap();
    run.advance(500);
    near(&run, 4.0);
    // Half way back a person sets it, and it stays there until the card has its supply again.
    run.act(Act::Set { thing, to: 6.0 }).unwrap();
    run.advance(2_000);
    assert_eq!(run.set_to(thing), Some(6.0));
    run.act(Act::GiveBack(ecad_simulation::run::Source::Mains(0))).unwrap();
    run.advance(300);
    assert_eq!((run.set_to(thing), run.state(sensor)), (Some(8.0), Some(State::On)));
}

#[test]
fn a_sensor_that_follows_itself_through_the_circuit_goes_on_and_off() {
    // The flow switch follows the timer that its own contact feeds.
    let on = a_pump();
    let json = r#"{ "sensors": [ {"sensor":"-B1","follows":"-K2","after_ms":100,"then":"on"} ] }"#;
    let mut run = begun(&on, json);
    run.act(Act::Press(part(&on, "-S1"))).unwrap();
    let (mut turns, mut was) = (0, false);
    run.advance_with(5_000, |run| {
        let is = run.state(part(&on, "-B1")) == Some(State::On);
        turns += usize::from(is != was);
        was = is;
    });
    assert!(turns > 10, "{turns}");
}

#[test]
fn what_is_given_beside_a_test_comes_before_its_own() {
    let on = motor();
    let own = r#"{ "start": [ {"do":"off","what":"-Q1"}, {"do":"on","what":"-S0"} ], "figures": { "motor_runs_up_ms": 500, "timer_ms": 5 }, "supply": "24 V DC" }"#;
    let beside = r#"{ "start": [ {"do":"on","what":"-Q1"} ], "figures": { "motor_runs_up_ms": 2000 } }"#;
    let whole = setup(beside).over(&setup(own), &on.1);
    let want = r#"{ "start": [ {"do":"on","what":"-S0"}, {"do":"on","what":"-Q1"} ], "figures": { "motor_runs_up_ms": 2000, "timer_ms": 5 }, "supply": "24 V DC" }"#;
    assert_eq!(whole, setup(want));
    let test = format!(
        r#"{{ "format": "ecad-test/1", "test": "x", "setup": {own}, "steps": [ {{"check":"-Q1","is":"on"}}, {{"check":"-S0","is":"on"}} ] }}"#
    );
    let script = Script::from_json(&test).unwrap();
    assert_eq!(Script::from_json(&script.to_json().unwrap()), Ok(script.clone()));
    let mut runner = Runner::new(&on.0, &setup(beside), script, &on.1).unwrap();
    let out = runner.run_to_end();
    assert_eq!((out.passed, out.setup.clone()), (true, Some(whole)));
    let back: Outcome = serde_json::from_str(&serde_json::to_string(&out).unwrap()).unwrap();
    assert_eq!(back, out);
    // Two sensors by the same name are one, too.
    let flow = setup(&FLOW.replace("2000", "500")).over(&setup(FLOW), &a_pump().1);
    assert_eq!(flow.sensors.iter().map(|s| s.after_ms).collect::<Vec<_>>(), [500]);
}

#[test]
fn what_is_wrong_beside_a_test_and_in_it_is_said_together() {
    let (circuit, names) = motor();
    let given: Given = serde_json::from_str(
        r#"{ "format": "ecad-test/1", "test": "x", "setup": { "start": [ {"do":"off","what":"-Q8"} ] }, "steps": [ {"do":"on","what":"-Q7"} ] }"#,
    )
    .unwrap();
    let begin = |beside: &str| given.begin(&mut Fixed { circuit: &circuit, names: &names }, &serde_json::from_str::<GivenSetup>(beside).unwrap());
    let refusal = begin(r#"{ "start": [ {"do":"off","what":"-Q9"} ] }"#).unwrap_err();
    let said = refusal.to_string();
    assert!(["-Q7", "-Q8", "-Q9"].iter().all(|n| said.contains(&format!("nothing is called {n}"))), "{said}");
    assert!(refusal.is_of_names());
    // With a supply that does not read no name is judged, but the rest is.
    let refusal = begin(r#"{ "supply": "a lot", "figures": { "timer_ms": 0 } }"#).unwrap_err();
    let said = refusal.to_string();
    assert!(said.contains("supply: it does not read") && said.contains("timer_ms") && !said.contains("-Q"), "{said}");
    assert!(!refusal.is_of_names());
    let Refusal::Setup(wrong) = setup(r#"{ "start": [ {"do":"off","what":"-Q9"} ] }"#).begins(&circuit, &names).unwrap_err() else { panic!() };
    assert_eq!(wrong[0].why, Wrong::Name("-Q9".to_string()));
}
