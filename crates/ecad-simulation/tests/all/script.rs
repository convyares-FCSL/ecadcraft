//! Tests as scripts: JSON there and back, every step, and what comes of them.

use std::collections::BTreeMap;

use ecad_model::WireId;
use ecad_model::objects::behaviour::{Spring, Springs};
use ecad_simulation::model::{Circuit, Hand, Kind, Names, Part, Thing};
use ecad_simulation::run::{Fault, State};
use ecad_simulation::script::{
    Action, Check, Expect, Fixed, Given, Is, MOST_REPEATS, MOST_STEPS, Measure, Outcome, Refusal, Runner, Script, Step, StepResult, Wrong,
};
use ecad_simulation::setup::{GivenSetup, Setup};

use super::engine::control::starter;
use super::engine::values::a_loop;
use super::engine::whole::{emergency_stop, machine, star_delta};

/// Names given by hand.
#[derive(Default, Clone)]
pub(super) struct Called(pub(super) BTreeMap<String, Thing>);

impl Names for Called {
    fn find(&self, name: &str) -> Option<Thing> {
        self.0.get(name).copied()
    }

    fn name(&self, thing: Thing) -> String {
        self.0.iter().find(|(_, t)| **t == thing).map_or_else(|| format!("{thing:?}"), |(name, _)| name.clone())
    }
}

pub(super) fn called(parts: &[(&str, Part)]) -> Called {
    Called(parts.iter().map(|(name, part)| (name.to_string(), Thing::Part(*part))).collect())
}

/// The motor starter, its control wires as W0 to W7.
pub(super) fn motor() -> (Circuit, Called) {
    let s = starter();
    let mut names = called(&[
        ("-Q1", s.breaker),
        ("-K1", s.contactor),
        ("-F1", s.overload),
        ("-M1", s.motor),
        ("-S0", s.emergency),
        ("-S1", s.stop),
        ("-S2", s.start),
    ]);
    names.0.extend(s.control.iter().enumerate().map(|(i, id)| (format!("W{i}"), Thing::Wire(*id))));
    names.0.insert("L1".to_string(), Thing::Mains(0));
    (s.bench.run.circuit().clone(), names)
}

pub(super) fn script(steps: &str) -> Script {
    let json = format!(r#"{{ "format": "ecad-test/1", "test": "a test", "steps": [{steps}] }}"#);
    Script::from_json(&json).unwrap()
}

fn tried((circuit, names): &(Circuit, Called), steps: &str) -> Outcome {
    Runner::new(circuit, &Setup::default(), script(steps), names).unwrap().run_to_end()
}

#[track_caller]
fn passes(on: &(Circuit, Called), steps: &str) -> Outcome {
    let out = tried(on, steps);
    assert!(out.passed, "{out:#?}");
    out
}

/// What the last step that ran found.
fn found(out: &Outcome) -> &str {
    out.steps.iter().rev().find(|s| s.ok.is_some()).and_then(|s| s.found.as_deref()).unwrap_or_default()
}

fn wrong(refusal: Result<Script, Refusal>) -> String {
    refusal.unwrap_err().to_string()
}

/// Every step there is, with its sentence.
fn all_steps() -> Vec<(&'static str, Step, &'static str)> {
    let act = |action, what: &str| Step::Do { action, what: what.into() };
    let check = |what: &str, expect, within_ms, for_ms| Step::Check(Check { what: what.into(), expect, within_ms, for_ms });
    vec![
        (r#"{"do":"on","what":"-Q1"}"#, act(Action::On, "-Q1"), "turn on -Q1"),
        (r#"{"do":"off","what":"-Q1"}"#, act(Action::Off, "-Q1"), "turn off -Q1"),
        (r#"{"do":"press","what":"-S1"}"#, act(Action::Press, "-S1"), "press -S1"),
        (r#"{"do":"let_go","what":"-S1"}"#, act(Action::LetGo, "-S1"), "let go of -S1"),
        (r#"{"do":"trip","what":"-F1"}"#, act(Action::Trip, "-F1"), "trip -F1"),
        (r#"{"do":"reset","what":"-F1"}"#, act(Action::Reset, "-F1"), "reset -F1"),
        (r#"{"do":"turn","what":"-S3","to":2}"#, act(Action::Turn { to: 2 }, "-S3"), "turn -S3 to position 2"),
        (r#"{"do":"cut","what":"W1"}"#, act(Action::Cut, "W1"), "cut W1"),
        (r#"{"do":"mend","what":"W1"}"#, act(Action::Mend, "W1"), "mend W1"),
        (r#"{"do":"lose","what":"L1"}"#, act(Action::Lose, "L1"), "lose L1"),
        (r#"{"do":"give_back","what":"L1"}"#, act(Action::GiveBack, "L1"), "give back L1"),
        (r#"{"do":"fail","what":"-K1","fault":"welded"}"#, act(Action::Fail { fault: Fault::Welded }, "-K1"), "weld the contacts of -K1"),
        (r#"{"do":"fail","what":"-K1","fault":"stuck"}"#, act(Action::Fail { fault: Fault::CoilStuck }, "-K1"), "have the contacts of -K1 stick"),
        (r#"{"do":"fail","what":"-M1","fault":"jammed"}"#, act(Action::Fail { fault: Fault::Jammed }, "-M1"), "jam -M1"),
        (r#"{"do":"fail","what":"-M1","fault":"burnt_out"}"#, act(Action::Fail { fault: Fault::BurntOut }, "-M1"), "burn out -M1"),
        (r#"{"do":"force","what":"%I0.0","to":1}"#, act(Action::Force { to: Some(1.0) }, "%I0.0"), "force %I0.0 to 1"),
        (r#"{"do":"force","what":"%I0.0","to":null}"#, act(Action::Force { to: None }, "%I0.0"), "stop forcing %I0.0"),
        (r#"{"do":"force","what":"%IW2","to":12.5}"#, act(Action::Force { to: Some(12.5) }, "%IW2"), "force %IW2 to 12.5"),
        (r#"{"do":"set","what":"-A2:AO0","to":5}"#, act(Action::Set { to: 5.0 }, "-A2:AO0"), "set -A2:AO0 to 5"),
        (
            r#"{"do":"ramp","what":"-A2:AO0","to":10,"over_ms":3000}"#,
            act(Action::Ramp { to: 10.0, over_ms: 3_000 }, "-A2:AO0"),
            "ramp -A2:AO0 to 10 over 3000 ms",
        ),
        (r#"{"wait_ms":500}"#, Step::Wait { ms: 500 }, "wait 500 ms"),
        (r#"{"check":"-K1","is":"on","within_ms":200}"#, check("-K1", Expect::Is(Is::On), Some(200), None), "check -K1 is on within 200 ms"),
        (
            r#"{"check":"-K1","is":"no_notice","for_ms":50}"#,
            check("-K1", Expect::Is(Is::NoNotice), None, Some(50)),
            "check -K1 has no notice for 50 ms",
        ),
        (r#"{"check":"-M1","is":"forward"}"#, check("-M1", Expect::Is(Is::Forward), None, None), "check -M1 turns forward"),
        (r#"{"check":"-M1","is":"backward"}"#, check("-M1", Expect::Is(Is::Backward), None, None), "check -M1 turns backward"),
        (r#"{"check":"-Q1","is":"tripped"}"#, check("-Q1", Expect::Is(Is::Tripped), None, None), "check -Q1 is tripped"),
        (r#"{"check":"-M1","is":"broken"}"#, check("-M1", Expect::Is(Is::Broken), None, None), "check -M1 is broken"),
        (r#"{"check":"-M1","is":"jammed"}"#, check("-M1", Expect::Is(Is::Jammed), None, None), "check -M1 is jammed"),
        (r#"{"check":"-M1","is":"off"}"#, check("-M1", Expect::Is(Is::Off), None, None), "check -M1 is off"),
        (
            r#"{"check":"-M1","above":3.5,"of":"amps"}"#,
            check("-M1", Expect::Above { of: Measure::Amps, than: 3.5 }, None, None),
            "check -M1 has more than 3.5 A",
        ),
        (
            r#"{"check":"-M1","below":10.0,"of":"volts"}"#,
            check("-M1", Expect::Below { of: Measure::Volts, than: 10.0 }, None, None),
            "check -M1 has less than 10 V",
        ),
        (r#"{"check":"-B1","above":4.5}"#, check("-B1", Expect::Above { of: Measure::Value, than: 4.5 }, None, None), "check -B1 is above 4.5"),
        (
            r#"{"check":"-B1","below":5.5,"within_ms":20}"#,
            check("-B1", Expect::Below { of: Measure::Value, than: 5.5 }, Some(20), None),
            "check -B1 is below 5.5 within 20 ms",
        ),
        (
            r#"{"check":"-M1","above":90.0,"of":"speed","within_ms":1500,"for_ms":100}"#,
            check("-M1", Expect::Above { of: Measure::Speed, than: 90.0 }, Some(1_500), Some(100)),
            "check -M1 turns at more than 90 % within 1500 ms for 100 ms",
        ),
    ]
}

#[test]
fn every_step_is_read_written_and_said() {
    for (json, step, sentence) in all_steps() {
        assert_eq!(script(json).steps, [step.clone().into()], "{json}");
        assert_eq!(serde_json::to_string(&step).unwrap(), json);
        assert_eq!(step.to_string(), sentence);
    }
    let whole = Script {
        test: "all of it".to_string(),
        notes: Some("every step once".to_string()),
        repeat: 3,
        setup: Setup::default(),
        steps: all_steps().into_iter().map(|(_, step, _)| step.into()).collect(),
    };
    assert_eq!(Script::from_json(&whole.to_json().unwrap()), Ok(whole));
    let plain = script(r#"{"wait_ms":1}"#).to_json().unwrap();
    assert!(!plain.contains("notes") && !plain.contains("repeat"), "{plain}");
}

#[test]
fn a_word_that_is_not_known_is_refused_with_its_step() {
    for (step, why) in [
        (r#"{"do":"on","what":"-Q1","when":3}"#, r#""when" does not belong here"#),
        (r#"{"do":"kick","what":"-Q1"}"#, "unknown step word `kick` (allowed: on, off, press, let_go,"),
        (r#"{"do":"ramp","what":"-B1","to":3}"#, r#""over_ms" is missing"#),
        (r#"{"do":"ramp","what":"-B1","over_ms":3}"#, r#""to" is missing"#),
        (r#"{"do":"set","what":"-B1"}"#, r#""to" is missing"#),
        (r#"{"do":"set","what":"-B1","to":"much"}"#, r#""to" is to be a number"#),
        (r#"{"do":"on"}"#, r#""what" is missing"#),
        (r#"{"do":"turn","what":"-S1"}"#, r#""to" is missing"#),
        (r#"{"do":"force","what":"-A1"}"#, r#""to" is missing"#),
        (r#"{"do":"force","what":"-A1","to":"on"}"#, r#""to" is to be 1, 0, a value or null, not "on""#),
        (r#"{"do":"fail","what":"-K1","fault":"tired"}"#, "unknown fault word `tired` (allowed: welded, stuck, jammed, burnt_out, under, over)"),
        (r#"{"wait_ms":-5}"#, r#""wait_ms" is to be a whole number from 0, not -5"#),
        (r#"{"wait_ms":5,"do":"on","what":"-Q1"}"#, r#""wait_ms" does not belong here"#),
        (r#"{"check":"-K1"}"#, r#"a check says one of "is", "above" and "below""#),
        (r#"{"check":"-K1","is":"on","above":3}"#, "a check says one of"),
        (r#"{"check":"-K1","is":"happy"}"#, "unknown state word `happy`"),
        (r#"{"check":"-K1","above":3,"of":"litres"}"#, "unknown figure word `litres` (allowed: amps, volts, speed, value)"),
        (r#"{"check":"-K1","is":"on","withinms":3}"#, r#""withinms" does not belong here"#),
        ("{}", "it says neither"),
        ("7", "a step is an object, not 7"),
    ] {
        let json = format!(r#"{{ "format": "ecad-test/1", "test": "x", "steps": [{{"wait_ms":1}}, {step}] }}"#);
        let said = wrong(Script::from_json(&json));
        assert!(said.starts_with("step 2: ") && said.contains(why), "{step}: {said}");
    }
    let two = r#"{ "format": "ecad-test/1", "test": "x", "steps": [{}, {"wait_ms":1}, {"do":"x"}] }"#;
    assert!(matches!(Script::from_json(two), Err(Refusal::Steps(wrong)) if wrong.iter().map(|w| w.step).collect::<Vec<_>>() == [1, 3]));
}

#[test]
fn a_file_that_is_no_test_is_refused() {
    for json in [
        "",
        "[]",
        r#"{ "format": "ecad-test/2", "test": "x", "steps": [] }"#,
        r#"{ "test": "x", "steps": [] }"#,
        r#"{ "format": "ecad-test/1", "steps": [] }"#,
        r#"{ "format": "ecad-test/1", "test": "x", "steps": [], "speed": 3 }"#,
    ] {
        assert!(matches!(Script::from_json(json), Err(Refusal::NotATest(_))), "{json}");
    }
    for repeat in [0, MOST_REPEATS + 1] {
        let json = format!(r#"{{ "format": "ecad-test/1", "test": "x", "repeat": {repeat}, "steps": [] }}"#);
        assert_eq!(Script::from_json(&json), Err(Refusal::Repeats(repeat)));
    }
}

#[test]
fn names_and_steps_that_do_not_fit_are_all_said_before_anything_runs() {
    let (circuit, names) = motor();
    let steps = r#"
        {"do":"on","what":"-Q9"},
        {"do":"press","what":"-S2"},
        {"do":"on","what":"-K1"},
        {"check":"-K7","is":"on"},
        {"check":"-K1","above":3,"of":"speed"},
        {"check":"-S1","is":"tripped"},
        {"do":"trip","what":"W1"},
        {"do":"off","what":"-F1"}"#;
    let refusal = Runner::new(&circuit, &Setup::default(), script(steps), &names).unwrap_err();
    let Refusal::Steps(wrong) = &refusal else { panic!("{refusal:?}") };
    assert_eq!(wrong.iter().map(|w| w.step).collect::<Vec<_>>(), [1, 3, 4, 5, 6, 7, 8]);
    let said = refusal.to_string();
    for part in ["step 1: nothing is called -Q9", "step 3: cannot turn on -K1", "step 4: nothing is called -K7"] {
        assert!(said.contains(part), "{said}");
    }
}

/// A test as an agent gives it.
fn given(json: &str) -> Given {
    serde_json::from_str(json).unwrap()
}

#[test]
fn a_test_that_is_given_says_every_bad_step_and_every_bad_name_at_once() {
    let (circuit, names) = motor();
    let begin = |json: &str| given(json).begin(&mut Fixed { circuit: &circuit, names: &names }, &GivenSetup::default());
    let steps = r#"{"do":"on","what":"-Q9"}, {"do":"jump","what":"-S2"}, {"do":"press","what":"-S2"}, {"do":"on","what":"-K1"}, {}"#;
    let refusal = begin(&format!(r#"{{ "format": "ecad-test/1", "test": "x", "steps": [{steps}] }}"#)).unwrap_err();
    let Refusal::Steps(wrong) = refusal else { panic!("{refusal:?}") };
    assert_eq!(wrong.iter().map(|w| w.step).collect::<Vec<_>>(), [1, 2, 4, 5]);
    assert!(matches!(
        [&wrong[0].why, &wrong[1].why, &wrong[2].why, &wrong[3].why],
        [Wrong::Name(_), Wrong::Unknown { .. }, Wrong::DoesNotFit(_), Wrong::NoStep]
    ));
    for no_test in ["5", r#""start""#, r#"{"steps": []}"#] {
        assert!(matches!(begin(no_test), Err(Refusal::NotATest(_))), "{no_test}");
    }
    // What a script is given as is the script.
    let script = script(r#"{"do":"press","what":"-S2"}, {"check":"-K1","is":"on","within_ms":200}"#);
    let given = Given::of(&script).unwrap();
    let out = given.begin(&mut Fixed { circuit: &circuit, names: &names }, &GivenSetup::default()).unwrap().run_to_end();
    assert!(out.passed, "{out:#?}");
}

#[test]
fn a_note_on_a_step_comes_back_with_its_result() {
    let json = r#"{"do":"press","what":"-S2","note":"The start button"}, {"check":"-K1","is":"on","within_ms":200,"note":"It pulls in"}, {"wait_ms":5},
        {"check":"-K1","is":"off","note":"wrong"}, {"wait_ms":5,"note":"never comes"}"#;
    let test = script(json);
    assert_eq!(Script::from_json(&test.to_json().unwrap()), Ok(test.clone()));
    assert_eq!(serde_json::to_string(&test.steps[1]).unwrap(), r#"{"check":"-K1","is":"on","within_ms":200,"note":"It pulls in"}"#);
    let out = tried(&motor(), json);
    let notes: Vec<_> = out.steps.iter().map(|s| s.note.as_deref()).collect();
    assert_eq!(notes, [Some("The start button"), Some("It pulls in"), None, Some("wrong"), Some("never comes")]);
    let bad = r#"{ "format": "ecad-test/1", "test": "x", "steps": [{"wait_ms":5,"note":7}] }"#;
    assert!(wrong(Script::from_json(bad)).contains(r#""note" is to be a text, not 7"#));
}

#[test]
fn a_test_with_too_many_steps_in_all_is_refused() {
    let steps = vec![r#"{"wait_ms":0}"#; MOST_STEPS / MOST_REPEATS as usize + 1].join(",");
    let json = |repeat: u32| format!(r#"{{ "format": "ecad-test/1", "test": "x", "repeat": {repeat}, "steps": [{steps}] }}"#);
    assert!(Script::from_json(&json(MOST_REPEATS - 10)).is_ok());
    assert!(matches!(Script::from_json(&json(MOST_REPEATS)), Err(Refusal::TooMany(all)) if all > MOST_STEPS));
}

/// Whether `value` is what `schema` says, as far as the schema of a test goes.
fn fits(schema: &serde_json::Value, value: &serde_json::Value) -> bool {
    if let Some(of) = schema["oneOf"].as_array() {
        return of.iter().filter(|s| fits(s, value)).count() == 1;
    }
    if let Some(only) = schema.get("const") {
        return only == value;
    }
    if let Some(of) = schema["enum"].as_array() {
        return of.contains(value);
    }
    match schema["type"].as_str() {
        Some("string") => value.is_string(),
        Some("integer") => value.as_u64().is_some_and(|n| schema["maximum"].as_u64().is_none_or(|most| n <= most)),
        Some("number") => value.is_number(),
        Some("object") => value.as_object().is_some_and(|words| {
            let known = |(word, value): (&String, &serde_json::Value)| schema["properties"].get(word).is_some_and(|s| fits(s, value));
            let needed = |word: &serde_json::Value| words.contains_key(word.as_str().unwrap());
            words.iter().all(known) && schema["required"].as_array().unwrap().iter().all(needed)
        }),
        other => panic!("{other:?} in {schema}"),
    }
}

#[test]
fn the_schema_of_a_test_takes_every_step_that_is_read_and_no_other() {
    let schema = ecad_electrical::commands::input::schema::<Script>();
    let step_schema = &schema["properties"]["steps"]["items"];
    for (json, _, sentence) in all_steps() {
        let mut step: serde_json::Value = serde_json::from_str(json).unwrap();
        assert!(fits(step_schema, &step), "{sentence}");
        step["note"] = "why".into();
        assert!(fits(step_schema, &step), "{sentence} with a note");
    }
    for json in [
        "{}",
        r#"{"do":"jump","what":"-S1"}"#,
        r#"{"do":"press"}"#,
        r#"{"do":"press","what":"-S1","to":1}"#,
        r#"{"do":"turn","what":"-S3"}"#,
        r#"{"do":"fail","what":"-K1","fault":"tired"}"#,
        r#"{"wait_ms":-1}"#,
        r#"{"check":"-K1"}"#,
        r#"{"check":"-K1","is":"on","above":3,"of":"amps"}"#,
        r#"{"do":"ramp","what":"-B1","to":3}"#,
        r#"{"do":"set","what":"-B1","to":null}"#,
    ] {
        assert!(!fits(step_schema, &serde_json::from_str(json).unwrap()), "{json}");
        assert!(Script::from_json(&format!(r#"{{ "format": "ecad-test/1", "test": "x", "steps": [{json}] }}"#)).is_err(), "{json}");
    }
}

#[test]
fn a_motor_started_and_stopped() {
    let on = motor();
    let out = passes(
        &on,
        r#"
        {"check":"-M1","is":"off"},
        {"do":"press","what":"-S2"},
        {"check":"-K1","is":"on","within_ms":200},
        {"do":"let_go","what":"-S2"},
        {"check":"-M1","is":"forward"},
        {"check":"-M1","above":99,"of":"speed","within_ms":1500,"for_ms":500},
        {"check":"-M1","above":3.4,"of":"amps"},
        {"check":"-Q1","below":3.6,"of":"amps"},
        {"check":"-M1","above":390,"of":"volts"},
        {"check":"W0","is":"on"},
        {"check":"L1","is":"on"},
        {"check":"-K1","is":"no_notice"},
        {"do":"press","what":"-S1"},
        {"check":"-K1","is":"off","within_ms":100},
        {"do":"let_go","what":"-S1"},
        {"check":"-M1","is":"off","within_ms":2000,"for_ms":1000}"#,
    );
    assert_eq!(
        out.steps[2],
        StepResult {
            step: "check -K1 is on within 200 ms".to_string(),
            what: Some("-K1".to_string()),
            id: None,
            at_ms: Some(20),
            ok: Some(true),
            found: None,
            note: None,
            step_said: Default::default(),
            found_said: Default::default()
        }
    );
    assert!(out.notices.is_empty());
}

#[test]
fn every_way_to_stop_it_and_none_starts_it_again() {
    let on = motor();
    for (stop, again) in [
        (r#"{"do":"on","what":"-S0"}"#, r#"{"do":"off","what":"-S0"}"#),
        (r#"{"do":"trip","what":"-F1"}"#, r#"{"do":"reset","what":"-F1"}"#),
        (r#"{"do":"lose","what":"L1"}"#, r#"{"do":"give_back","what":"L1"}"#),
        (r#"{"do":"cut","what":"W5"}"#, r#"{"do":"mend","what":"W5"}"#),
        (r#"{"do":"off","what":"L1"}"#, r#"{"do":"on","what":"L1"}"#),
    ] {
        let steps = format!(
            r#"{{"do":"on","what":"-S2"}}, {{"wait_ms":100}}, {{"do":"off","what":"-S2"}}, {{"check":"-K1","is":"on"}},
            {stop}, {{"check":"-K1","is":"off","within_ms":50}}, {again}, {{"check":"-K1","is":"off","for_ms":1000}}"#
        );
        passes(&on, &steps);
    }
}

#[test]
fn on_and_off_do_what_fits_the_thing() {
    let (b, [breaker, supply, card, sensor, selector, contactor, lamp]) = machine();
    let parts = [("-Q1", breaker), ("-T1", supply), ("-A1", card), ("-B1", sensor), ("-S1", selector), ("-K1", contactor), ("-H1", lamp)];
    let mut names = called(&parts);
    names.0.insert("%Q0.0".to_string(), Thing::Output(card, 0));
    names.0.insert("%I0.0".to_string(), Thing::Input(card, 0));
    names.0.insert("%I0.1".to_string(), Thing::Input(card, 1));
    let on = (b.run.circuit().clone(), names);
    let ready = r#"{"wait_ms":100}, {"check":"-A1","is":"on"}"#;
    let steps = [
        // An output, its contactor and the contact that comes back to an input.
        r#"{"check":"%Q0.0","is":"off"}, {"do":"on","what":"%Q0.0"}, {"check":"%Q0.0","is":"on"}, {"check":"-K1","is":"on","within_ms":50},
        {"check":"%I0.1","is":"on","within_ms":10}, {"check":"%I0.1","above":20,"of":"volts"}, {"do":"off","what":"%Q0.0"},
        {"check":"%I0.1","is":"off","within_ms":50}"#,
        // A sensor, and an input that is forced.
        r#"{"do":"on","what":"-B1"}, {"check":"%I0.0","is":"on","within_ms":10}, {"do":"force","what":"%I0.0","to":0},
        {"check":"%I0.0","is":"off"}, {"do":"force","what":"%I0.0","to":null}, {"check":"%I0.0","is":"on"},
        {"do":"let_go","what":"-B1"}, {"check":"%I0.0","is":"off","within_ms":10}"#,
        // A switch that turns.
        r#"{"check":"-H1","is":"off"}, {"do":"turn","what":"-S1","to":2}, {"check":"-H1","is":"on"}, {"do":"turn","what":"-S1","to":1},
        {"check":"-H1","is":"off"}"#,
        // The supply, and the breaker before it.
        r#"{"check":"-T1","above":23,"of":"volts"}, {"do":"off","what":"-T1"}, {"check":"-A1","is":"off","within_ms":10}, {"do":"on","what":"-T1"},
        {"check":"-T1","is":"on"}, {"do":"off","what":"-Q1"}, {"check":"-T1","is":"off"}, {"do":"on","what":"-Q1"},
        {"check":"-T1","is":"on"}, {"do":"trip","what":"-Q1"}, {"check":"-Q1","is":"tripped"}, {"do":"reset","what":"-Q1"},
        {"check":"-Q1","is":"off"}, {"do":"on","what":"-Q1"}, {"check":"-A1","is":"on","within_ms":10}"#,
    ];
    for steps in steps {
        assert!(passes(&on, &format!("{ready}, {steps}")).notices.is_empty());
    }
    let out = tried(
        &on,
        &format!(r#"{ready}, {{"do":"on","what":"%Q0.0"}}, {{"do":"lose","what":"-T1"}}, {{"wait_ms":10}}, {{"check":"%Q0.0","is":"on"}}"#),
    );
    assert_eq!(found(&out), "expected that it is on, found off, though it is set to 1");

    // With a spring it is held until it is let go, however long that is.
    let mut springs = on.clone();
    springs.0.devices[selector.0].kind =
        Some(Kind::Hand(Hand::Turns { positions: 3, rest: 0, springs: Springs::Back(vec![Spring { from: 2, to: 1 }]) }));
    passes(
        &springs,
        r#"{"do":"turn","what":"-S1","to":2}, {"wait_ms":5000}, {"check":"-H1","is":"on"}, {"do":"let_go","what":"-S1"}, {"check":"-H1","is":"off"}"#,
    );

    let refused = Runner::new(
        &on.0,
        &Setup::default(),
        script(
            r#"{"do":"turn","what":"-S1","to":3}, {"do":"let_go","what":"-S1"}, {"do":"on","what":"-S1"}, {"do":"on","what":"%I0.0"}, {"do":"force","what":"%I0.0","to":2},
            {"do":"set","what":"%Q0.0","to":1}, {"check":"-K1","above":3}"#,
        ),
        &on.1,
    );
    assert!(matches!(refused, Err(Refusal::Steps(wrong)) if wrong.len() == 7));
}

#[test]
fn a_switch_that_stays_is_put_and_not_changed_over() {
    let on = motor();
    passes(
        &on,
        r#"{"do":"on","what":"-S0"}, {"do":"on","what":"-S0"}, {"check":"-S0","is":"on"},
        {"do":"off","what":"-S0"}, {"check":"-S0","is":"off"}, {"do":"press","what":"-S0"}, {"check":"-S0","is":"on"}"#,
    );
}

#[test]
fn faults_are_steps() {
    let on = motor();
    let start = r#"{"do":"press","what":"-S2"}, {"wait_ms":100}, {"do":"let_go","what":"-S2"}, {"wait_ms":1500}"#;
    let welded = format!(
        r#"{start}, {{"do":"fail","what":"-K1","fault":"welded"}}, {{"do":"press","what":"-S1"}}, {{"check":"-M1","is":"on","for_ms":3000}}"#
    );
    passes(&on, &welded);
    let jammed = format!(
        r#"{start}, {{"do":"fail","what":"-M1","fault":"jammed"}}, {{"check":"-M1","is":"jammed"}},
        {{"check":"-F1","is":"tripped","within_ms":6000}}, {{"check":"-K1","is":"off","within_ms":50}}, {{"do":"mend","what":"-M1"}},
        {{"check":"-M1","is":"off"}}"#
    );
    assert!(passes(&on, &jammed).notices.is_empty(), "the check asked for the trip");
    let burnt = format!(
        r#"{start}, {{"do":"fail","what":"-M1","fault":"burnt_out"}}, {{"check":"-M1","is":"broken"}}, {{"check":"-M1","below":0.1,"of":"amps"}}"#
    );
    passes(&on, &burnt);
}

#[test]
fn a_check_that_fails_says_what_it_found_and_the_rest_is_not_run() {
    let on = motor();
    let out = tried(&on, r#"{"wait_ms":10}, {"check":"-K1","is":"on","within_ms":200}, {"do":"press","what":"-S2"}, {"wait_ms":5}"#);
    assert_eq!((out.passed, out.took_ms), (false, 210));
    assert_eq!(found(&out), "expected that it is on, found off after 200 ms");
    assert_eq!(out.steps.iter().map(|s| s.ok).collect::<Vec<_>>(), [Some(true), Some(false), None, None]);
    assert_eq!((out.steps[2].at_ms, out.steps[2].found.as_deref()), (None, Some("not run")));
    let back: Outcome = serde_json::from_str(&serde_json::to_string(&out).unwrap()).unwrap();
    assert_eq!(back, out);

    let start = r#"{"do":"press","what":"-S2"}, {"wait_ms":2000}"#;
    let out = tried(&on, &format!(r#"{start}, {{"check":"-M1","above":5,"of":"amps"}}"#));
    assert_eq!(found(&out), "expected that it has more than 5 A, found 3.486 A");
    let out = tried(&on, &format!(r#"{start}, {{"do":"cut","what":"W5"}}, {{"check":"-K1","is":"on","for_ms":100}}"#));
    assert_eq!(found(&out), "expected that it is on for 100 ms, found off after 10 ms");
    let out = tried(&on, r#"{"do":"off","what":"-Q1"}, {"do":"trip","what":"-Q1"}"#);
    assert_eq!(found(&out), "it is off, so it cannot trip");
}

#[test]
fn a_notice_nobody_asked_for_is_listed_and_fails_nothing() {
    let (mut circuit, names) = motor();
    let on = |steps: &str, circuit: &Circuit| Runner::new(circuit, &Setup::default(), script(steps), &names).unwrap().run_to_end();
    // A wire across the control circuit, from after the fuse to N.
    let [after_fuse, neutral] = [circuit.wires[3].ends[0], circuit.wires[8].ends[1]];
    circuit.wires.push(ecad_simulation::model::Wire { id: WireId(99), ends: [after_fuse, neutral] });
    let out = on(r#"{"wait_ms":10}"#, &circuit);
    assert!(out.passed);
    let [notice] = &out.notices[..] else { panic!("{:?}", out.notices) };
    assert!(notice.at_ms == 0 && notice.what.starts_with("tripped on a short circuit"), "{notice:?}");

    // One that is gone by the end is listed too: an overload relay that tripped and was reset.
    let (circuit, _) = motor();
    let steps = r#"{"do":"press","what":"-S2"}, {"wait_ms":100}, {"do":"fail","what":"-M1","fault":"jammed"}, {"wait_ms":6000},
        {"do":"let_go","what":"-S2"}, {"do":"mend","what":"-M1"}, {"do":"reset","what":"-F1"}, {"check":"-F1","is":"no_notice"}"#;
    let out = on(steps, &circuit);
    assert!(out.passed, "{out:?}");
    assert_eq!(out.notices.iter().map(|n| n.about.as_str()).collect::<Vec<_>>(), ["-F1"]);
}

#[test]
fn a_test_that_takes_too_long_is_stopped() {
    let (circuit, names) = motor();
    let mut runner = Runner::new(&circuit, &Setup::default(), script(r#"{"wait_ms":5000}, {"wait_ms":1}"#), &names).unwrap().with_limit(3_000);
    let out = runner.run_to_end();
    assert_eq!((out.passed, out.took_ms), (false, 3_000));
    assert_eq!(found(&out), "stopped: a test may take 3 s, and this one takes longer");
    assert_eq!(out.steps[1].ok, None);
    let mut runner = Runner::new(&circuit, &Setup::default(), script(r#"{"wait_ms":3000}"#), &names).unwrap().with_limit(3_000);
    assert!(runner.run_to_end().passed, "just in time");
}

#[test]
fn it_can_be_followed_and_comes_to_the_same() {
    let (circuit, names) = motor();
    let steps = r#"{"do":"press","what":"-S2"}, {"check":"-K1","is":"on","within_ms":200}, {"wait_ms":303}, {"check":"-M1","is":"forward"}"#;
    let new = || Runner::new(&circuit, &Setup::default(), script(steps), &names).unwrap();
    let mut runner = new();
    assert_eq!((runner.at_step(), runner.run().now_ms()), (Some(0), 0));
    runner.advance(0);
    assert_eq!(runner.at_step(), Some(1));
    runner.advance(17);
    runner.advance(17);
    assert_eq!(runner.at_step(), Some(2));
    assert!(!runner.is_over() && !runner.outcome().passed);
    while !runner.is_over() {
        runner.advance(17);
    }
    assert_eq!(runner.at_step(), None);
    let part = |name: &str| if let Some(Thing::Part(part)) = names.find(name) { part } else { panic!("{name}") };
    assert_eq!(runner.run().state(part("-K1")), Some(State::PulledIn));
    let (now, out) = (runner.run().now_ms(), runner.outcome());
    runner.advance(1_000);
    assert_eq!(runner.run().now_ms(), now, "it is over");
    let whole = new().run_to_end();
    assert_eq!((out.passed, whole.passed), (true, true));
    let sentences = |out: &Outcome| out.steps.iter().map(|s| (s.step.clone(), s.ok)).collect::<Vec<_>>();
    assert_eq!(sentences(&out), sentences(&whole));
}

#[test]
fn a_repeated_test_goes_on_from_where_it_stands() {
    let (circuit, names) = motor();
    let steps = r#"{"do":"press","what":"-S0"}, {"wait_ms":10}"#;
    let runner = |repeat| Runner::new(&circuit, &Setup::default(), Script { repeat, ..script(steps) }, &names).unwrap();
    for (repeat, state) in [(2, State::Off), (3, State::On)] {
        let mut runner = runner(repeat);
        let out = runner.run_to_end();
        assert_eq!((out.passed, out.took_ms, out.steps.len()), (true, u64::from(repeat) * 10, repeat as usize * 2));
        let Some(Thing::Part(stop)) = names.find("-S0") else { panic!() };
        assert_eq!(runner.run().state(stop), Some(state));
    }
}

#[test]
fn a_test_with_no_steps_is_over_at_once() {
    let out = tried(&motor(), "");
    assert_eq!((out.passed, out.took_ms, out.steps.len()), (true, 0, 0));
}

#[test]
fn star_and_delta_as_a_script() {
    let (b, [breaker, switch, star, delta, motor]) = star_delta(true);
    let on = (b.run.circuit().clone(), called(&[("-Q1", breaker), ("-S1", switch), ("-K2", star), ("-K3", delta), ("-M1", motor)]));
    let out = passes(
        &on,
        r#"
        {"do":"on","what":"-S1"},
        {"check":"-K2","is":"on","within_ms":100},
        {"check":"-K3","is":"off","for_ms":1500},
        {"check":"-M1","below":2.1,"of":"amps"},
        {"check":"-K3","is":"on","within_ms":1000},
        {"check":"-K2","is":"off"},
        {"check":"-M1","above":5.9,"of":"amps"},
        {"check":"-M1","is":"forward","for_ms":500},
        {"check":"-Q1","is":"on"}"#,
    );
    assert!(out.notices.is_empty(), "{:?}", out.notices);

    let (b, [breaker, switch, ..]) = star_delta(false);
    let on = (b.run.circuit().clone(), called(&[("-Q1", breaker), ("-S1", switch)]));
    assert!(passes(&on, r#"{"do":"on","what":"-S1"}, {"check":"-Q1","is":"tripped","within_ms":3000}"#).notices.is_empty());
    let out = passes(&on, r#"{"do":"on","what":"-S1"}, {"wait_ms":3000}"#);
    assert!(out.notices.iter().any(|n| n.about == "-Q1" && n.what.contains("short circuit")), "{:?}", out.notices);
}

#[test]
fn an_emergency_stop_as_a_script() {
    let (b, [stop, reset, relay, first, second, valve]) = emergency_stop();
    let parts = [("-S0", stop), ("-S1", reset), ("-K0", relay), ("-K1", first), ("-K2", second), ("-Y1", valve)];
    let on = (b.run.circuit().clone(), called(&parts));
    let reset = r#"{"do":"press","what":"-S1"}, {"wait_ms":100}, {"do":"let_go","what":"-S1"}, {"wait_ms":100}"#;
    let steps = format!(
        r#"{{"wait_ms":50}}, {{"check":"-Y1","is":"off"}}, {reset}, {{"check":"-Y1","is":"on"}},
        {{"do":"on","what":"-S0"}}, {{"check":"-Y1","is":"off","within_ms":50}},
        {{"do":"off","what":"-S0"}}, {{"check":"-Y1","is":"off","for_ms":1000}}, {reset}, {{"check":"-Y1","is":"on"}},
        {{"do":"fail","what":"-K1","fault":"welded"}}, {{"do":"on","what":"-S0"}}, {{"check":"-Y1","is":"off","within_ms":50}},
        {{"do":"off","what":"-S0"}}, {{"wait_ms":100}}, {{"check":"-K0","is":"no_notice"}}, {reset}, {{"check":"-K0","is":"off"}}"#
    );
    let out = passes(&on, &steps);
    assert_eq!(
        out.notices.iter().map(|n| (n.about.as_str(), n.what.as_str())).collect::<Vec<_>>(),
        [("-K0", "its reset came while its feedback loop is open")]
    );
    let out = tried(&on, &format!(r#"{steps}, {{"check":"-K0","is":"on"}}"#));
    assert_eq!(found(&out), "expected that it is on, found off, and waits for its feedback loop");
}

/// The loop of [`a_loop`], by the names of a drawing.
pub(super) fn analogue() -> (Circuit, Called) {
    let a = a_loop();
    let mut names = called(&[("-B1", a.sensor), ("-A1", a.card)]);
    names.0.insert("%IW2".to_string(), Thing::Input(a.card, 1));
    names.0.extend(a.wires.iter().enumerate().map(|(i, id)| (format!("W{i}"), Thing::Wire(*id))));
    (a.bench.run.circuit().clone(), names)
}

#[test]
fn a_value_is_set_ramped_and_looked_at() {
    let on = analogue();
    let out = passes(
        &on,
        r#"
        {"wait_ms":20}, {"check":"%IW2","above":3.9}, {"check":"%IW2","below":4.1,"of":"value"},
        {"do":"set","what":"-B1","to":5}, {"check":"-B1","above":4.9}, {"check":"%IW2","above":11.9}, {"check":"%IW2","above":2.9,"of":"volts"},
        {"do":"ramp","what":"-B1","to":10,"over_ms":3000}, {"check":"%IW2","above":19.9},
        {"do":"force","what":"%IW2","to":4.5}, {"check":"%IW2","below":4.6}, {"do":"force","what":"%IW2","to":null}, {"check":"%IW2","above":19.9},
        {"do":"cut","what":"W1"}, {"check":"%IW2","below":0.1}, {"check":"-B1","is":"off","within_ms":10}"#,
    );
    assert_eq!((out.steps[7].at_ms, out.steps[7].step.as_str()), (Some(3_020), "ramp -B1 to 10 over 3000 ms"));
    assert!(out.notices.iter().all(|n| n.about == "-A1" && n.at_ms == 3_020), "{:?}", out.notices);
    let out = tried(&on, r#"{"wait_ms":20}, {"do":"set","what":"-B1","to":5}, {"check":"-B1","above":6}"#);
    assert_eq!(found(&out), "expected that it is above 6, found 5 bar");
    let out = tried(&on, r#"{"do":"cut","what":"W0"}, {"wait_ms":20}, {"check":"-B1","above":-1}"#);
    assert_eq!(found(&out), "expected that it is above -1, found no value");
}

#[test]
fn a_ramp_goes_evenly_from_where_the_value_is() {
    let (circuit, names) = analogue();
    let steps = r#"{"wait_ms":20}, {"do":"set","what":"-B1","to":8}, {"do":"ramp","what":"-B1","to":4,"over_ms":1000}"#;
    let mut runner = Runner::new(&circuit, &Setup::default(), script(steps), &names).unwrap();
    let sensor = names.find("-B1").unwrap();
    runner.advance(20);
    for (ms, value) in [(250, 7.0), (250, 6.0), (250, 5.0), (250, 4.0)] {
        assert!(!runner.is_over());
        runner.advance(ms);
        let is = runner.run().set_to(sensor).unwrap();
        assert!((is - value).abs() < 1e-9, "{is} is not {value}");
    }
    assert!(runner.is_over() && runner.outcome().passed);
}

#[test]
fn a_value_that_does_not_fit_is_said_before_anything_runs() {
    let (circuit, names) = analogue();
    let steps = r#"{"do":"set","what":"-B1","to":11}, {"do":"ramp","what":"-B1","to":-1,"over_ms":5}, {"do":"force","what":"%IW2","to":1},
        {"do":"set","what":"%IW2","to":5}, {"do":"on","what":"-B1"}, {"check":"-A1","above":5}, {"check":"%IW2","is":"on"}"#;
    let refusal = Runner::new(&circuit, &Setup::default(), script(steps), &names).unwrap_err();
    let Refusal::Steps(wrong) = &refusal else { panic!("{refusal:?}") };
    let said: Vec<String> = wrong.iter().map(ToString::to_string).collect();
    assert_eq!(said.len(), 7, "{said:?}");
    assert_eq!(
        said[..3],
        [
            "step 1: cannot set -B1 to 11: it takes 0..10 bar",
            "step 2: cannot ramp -B1 to -1 over 5 ms: it takes 0..10 bar",
            "step 3: cannot force %IW2 to 1: it takes 4..20 mA"
        ]
    );
    assert!(said[3..].iter().all(|s| s.ends_with("that does not fit what it is")), "{said:?}");
}
