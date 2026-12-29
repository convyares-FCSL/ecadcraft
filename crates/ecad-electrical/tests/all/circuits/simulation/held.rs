//! The things of a test held by their ids: found whatever they are called now, and said when they are gone.

use ecad_electrical::circuits::simulation::held::{Held, Kept};
use ecad_electrical::circuits::simulation::model::{Names, Part, Thing};
use ecad_electrical::circuits::simulation::script::{Drawing, Given, Outcome, Refusal, Runner, Script, Step, TestSet, Wrong};
use ecad_electrical::circuits::simulation::setup::kinds::Of;
use ecad_electrical::circuits::simulation::setup::{GivenSetup, Setup};
use ecad_electrical::devices::tags::tag_shown_of;
use ecad_model::naming::tag::TagState;
use ecad_model::objects::plc::{DigitalSignal, FirstNumber, Signal};
use ecad_model::{DeviceId, DeviceType, Document};
use serde_json::{Value, json};

use super::reader::plc::card;
use super::reader::{Board, MotorCircuit, motor};

/// An id that no device of a drawing here has.
const NONE: &str = "0000000000000000000000000000dead";

fn tag(doc: &Document, c: DeviceId) -> String {
    tag_shown_of(doc, c).unwrap()
}

fn call(doc: &mut Document, c: DeviceId, tag: &str) {
    doc.edit_parts(|p| {
        let d = p.devices.get_mut(&c).unwrap();
        *d = d.with_tag(Some(tag), TagState::Fixed);
    });
}

/// A test that starts the motor, with every sort of thing in it, by names alone.
fn starts(m: &MotorCircuit) -> Script {
    let of = |c| tag(&m.doc, c);
    let (start, contactor) = (of(m.start), of(m.contactor));
    let wire = format!("{}:2 to {contactor}:1", of(m.breaker));
    let test = json!({
        "format": "ecad-test/1", "test": "It starts", "setup": { "start": [{ "do": "on", "what": of(m.breaker) }] },
        "steps": [
            { "do": "press", "what": start, "note": "Start" }, { "check": contactor, "is": "on", "within_ms": 200 }, { "wait_ms": 20 },
            { "check": wire, "is": "on" }, { "check": "L1", "is": "on" }
        ],
    });
    Script::from_json(&test.to_string()).unwrap()
}

fn held(doc: &Document, script: &Script) -> Script {
    script.held_on(&mut Drawing::new(doc, None), &Setup::default())
}

fn run(doc: &Document, script: &Script) -> Result<Outcome, Refusal> {
    Given::of(script).unwrap().begin(&mut Drawing::new(doc, None), &GivenSetup::default()).map(|mut runner| runner.run_to_end())
}

fn names_of(script: &Script) -> Vec<String> {
    script.steps.iter().filter_map(|s| s.step.what()).map(|what| what.name.clone()).collect()
}

#[test]
fn a_test_with_names_alone_stays_as_it_is_written_and_gets_its_ids_from_the_drawing() {
    let m = motor();
    let by_name = starts(&m);
    assert!(!by_name.to_json().unwrap().contains("\"id\""), "nothing is added to it by itself");
    let test = held(&m.doc, &by_name);
    assert_eq!((names_of(&test), test.without_ids()), (names_of(&by_name), by_name.clone()));

    let json: Value = serde_json::from_str(&test.to_json().unwrap()).unwrap();
    assert_eq!(json["steps"][0], json!({"do": "press", "what": tag(&m.doc, m.start), "id": {"device": m.start}, "note": "Start"}));
    assert_eq!(json["setup"]["start"][0]["id"], json!({"device": m.breaker}));
    assert_eq!(json["steps"][3]["id"].as_object().unwrap().keys().collect::<Vec<_>>(), ["wire"]);
    assert_eq!(json["steps"][4]["id"].as_object().unwrap().keys().collect::<Vec<_>>(), ["potential"]);
    // There and back, alone and in a set.
    assert_eq!(Script::from_json(&test.to_json().unwrap()), Ok(test.clone()));
    let set = TestSet { setup: test.setup.clone(), tests: vec![test.clone()] };
    assert_eq!(TestSet::from_json(&set.to_json().unwrap()), Ok(set));
    assert_eq!(held(&m.doc, &test), test, "held once is held");
    assert!(run(&m.doc, &by_name).unwrap().passed && run(&m.doc, &test).unwrap().passed);
    // What came of it has the ids too.
    assert_eq!(run(&m.doc, &by_name).unwrap().setup, Some(test.setup));
}

#[test]
fn a_test_follows_a_device_that_is_called_otherwise() {
    let mut m = motor();
    let by_name = starts(&m);
    let test = held(&m.doc, &by_name);
    let (old, wire) = (tag(&m.doc, m.contactor), names_of(&test)[2].clone());
    // The lamp has the contactor's tag now, and the test must not take the one for the other.
    call(&mut m.doc, m.contactor, "-K77");
    call(&mut m.doc, m.lamp, &old);

    let out = run(&m.doc, &test).unwrap();
    assert!(out.passed, "{out:#?}");
    assert_eq!(out.steps[1].step, "check -K77 is on within 200 ms");
    let now = held(&m.doc, &test);
    assert_eq!((names_of(&now)[1].as_str(), names_of(&now)[2].clone()), ("-K77", wire.replace(&old, "-K77")));
    assert_eq!(now.steps[1].step.what().unwrap().id, test.steps[1].step.what().unwrap().id);
    // By its name alone it is the lamp.
    let lamp = held(&m.doc, &by_name).steps[1].step.what().unwrap().id.clone();
    assert_eq!(lamp, Some(Kept::Device { device: m.lamp, part: None }));
}

#[test]
fn an_id_that_is_not_there_is_said_at_its_step_and_never_replaced_by_the_name() {
    let m = motor();
    let test = held(&m.doc, &starts(&m));
    let (start, contactor) = (m.start.hex(), m.contactor.hex());
    // As from another project, where the same tags are other devices.
    let other = Script::from_json(&test.to_json().unwrap().replace(&start, NONE).replace(&contactor, &NONE.replace("dead", "beef"))).unwrap();
    assert_eq!(held(&m.doc, &other), other, "its steps stay as they were");
    let refusal = run(&m.doc, &other).unwrap_err();
    let Refusal::Steps(wrong) = &refusal else { panic!("{refusal:?}") };
    let expected = [(1, Wrong::Gone(tag(&m.doc, m.start))), (2, Wrong::Gone(tag(&m.doc, m.contactor)))];
    assert_eq!(wrong.iter().map(|w| (w.step, w.why.clone())).collect::<Vec<_>>(), expected);
    assert!(refusal.is_of_names() && refusal.to_string().contains("is not in the drawing"), "{refusal}");
    // Read already, it is refused as well.
    let mut on = Drawing::new(&m.doc, None);
    let (circuit, names) = ecad_electrical::circuits::simulation::script::Ground::with(&mut on, None, &[]);
    assert_eq!(Runner::new(circuit, &Setup::default(), other.clone(), names).err(), Some(refusal));
    // Without its ids it is found by its names.
    assert!(run(&m.doc, &other.without_ids()).unwrap().passed);
}

#[test]
fn a_wrong_id_is_refused_with_the_number_of_its_step() {
    let hex = "0123456789abcdef0123456789abcdef";
    let wrong = [
        json!(5),
        json!(null),
        json!(hex),
        json!({}),
        json!({"device": 5}),
        json!({"device": "K1"}),
        json!({"device": hex, "part": 4}),
        json!({"device": hex, "part": "4", "input": 0}),
        json!({"device": hex, "input": -1}),
        json!({"device": hex, "output": 1.5}),
        json!({"device": hex, "wire": hex}),
        json!({"part": "4"}),
        json!({"wire": 3}),
        json!({"mains": hex}),
    ];
    let test = |step: Value| json!({"format": "ecad-test/1", "test": "x", "steps": [{"wait_ms": 1}, step]}).to_string();
    let why = |json: &str| {
        let refusal = Script::from_json(json).unwrap_err();
        let Refusal::Steps(all) = &refusal else { panic!("{refusal:?}") };
        let [one] = all.as_slice() else { panic!("{refusal}") };
        (one.step, one.why.clone())
    };
    for id in &wrong {
        for step in [json!({"do": "press", "what": "-S1", "id": id}), json!({"check": "-S1", "is": "on", "id": id})] {
            assert!(matches!(why(&test(step)), (2, Wrong::Unfit { word: "id", .. })), "{id}");
        }
    }
    let id = json!({"device": hex});
    assert_eq!(why(&test(json!({"wait_ms": 5, "id": id}))), (2, Wrong::Stray("id".into())));
    assert!(matches!(why(&test(json!({"do": "press", "id": id}))), (2, Wrong::Missing { word: "what", .. })), "an id has its name beside it");

    // Of a setup each at its place, a kind's too: that is given for a whole device.
    let setup = json!({
        "start": [{"do": "off", "what": "-Q1", "id": 5}],
        "sensors": [{"sensor": "-B1", "sensor_id": 5, "follows": "-M1", "after_ms": 5, "then": "on"},
                    {"sensor": "-B1", "follows": "-M1", "follows_id": {"device": ""}, "after_ms": 5, "then": "on"}],
        "kinds": [{"device": "-K1", "id": {"wire": hex}, "is": "button"}, {"device": "-K1", "id": {"device": hex, "part": "1"}, "is": "button"},
                  {"symbol": "box", "id": id, "is": "button"}],
    });
    let said = Setup::from_json(&setup.to_string()).unwrap_err().to_string();
    for part in ["start 1: \"id\"", "sensors 1: \"sensor_id\"", "sensors 2: \"follows_id\"", "kinds 1: \"id\"", "kinds 2: \"id\"", "kinds 3: \"id\""]
    {
        assert!(said.contains(part), "{part}: {said}");
    }
}

#[test]
fn a_kind_is_held_by_the_id_of_its_device() {
    let mut b = Board::new();
    b.dc_24v();
    let c = b.own(1, "box", &["1", "2"]);
    b.arrow_to(1, "24V", (c, "1"));
    let mut doc = b.finish();
    call(&mut doc, c, "-S5");
    let kind = |id: Value| {
        let ways = json!([{"pole": "no", "points": ["1", "2"]}]);
        json!({"kinds": [{"device": "-S5", "id": id, "is": "button", "ways": ways}], "start": [{"do": "press", "what": "-S5"}]}).to_string()
    };
    let setup = Setup::from_json(&kind(json!({"device": c}))).unwrap();
    let test = |setup: &Setup| Script { test: "x".into(), notes: None, repeat: 1, setup: setup.clone(), steps: vec![Step::Wait { ms: 1 }.into()] };
    let mut names_alone = test(&setup).without_ids().setup;
    assert_eq!(names_alone.kinds[0].of, Of::Device("-S5".into()));
    names_alone = names_alone.held_on(&mut Drawing::new(&doc, None));
    assert_eq!(names_alone.kinds, setup.kinds, "it is filled in");
    let button = Some(Kept::Device { device: c, part: None });
    assert_eq!(names_alone.start[0].what(), Some(&Held { name: "-S5".into(), id: button.clone() }), "a step finds what the kind makes of it");

    call(&mut doc, c, "-S6");
    let now = names_alone.held_on(&mut Drawing::new(&doc, None));
    assert_eq!((now.kinds[0].of.name(), now.start[0].what()), ("-S6", Some(&Held { name: "-S6".into(), id: button })));
    let came = run(&doc, &test(&names_alone)).unwrap();
    assert_eq!(came.setup, Some(now.clone()), "what came of it has the name of today");

    // The same device given by its id and by its name is given twice.
    let mut twice = names_alone.clone();
    twice.kinds.push(now.kinds[0].clone());
    twice.kinds[1].of = Of::Device("-S6".into());
    assert!(run(&doc, &test(&twice)).unwrap_err().to_string().contains("kinds 2: -S6 is given twice"));
    let gone = Setup::from_json(&kind(json!({"device": NONE}))).unwrap();
    assert!(run(&doc, &test(&gone)).unwrap_err().to_string().contains("kinds 1: -S5 is not in the drawing"));
}

/// What the project says of a device gives way to what a test says, whichever of the two is written by names alone.
#[test]
fn one_setup_goes_over_another_by_what_they_are_about() {
    let mut m = motor();
    let breaker = tag(&m.doc, m.breaker);
    let start = |word: &str, what: Value| {
        let mut step = json!({"do": word, "what": breaker});
        step.as_object_mut().unwrap().extend(what.as_object().unwrap().clone());
        Setup::from_json(&json!({"start": [step]}).to_string()).unwrap()
    };
    let (own, under) = (start("off", json!({"id": {"device": m.breaker}})), start("on", json!({})));
    let over = |own: &Setup, under: &Setup, doc: &Document| own.over(under, Drawing::new(doc, None).names());
    assert_eq!(over(&own, &under, &m.doc).start, own.start);
    assert_eq!(over(&under, &own, &m.doc).start, under.start);
    // They are two things once the device is called otherwise.
    call(&mut m.doc, m.breaker, "-Q88");
    assert_eq!(over(&own, &start("on", json!({"id": {"device": m.motor}})), &m.doc).start.len(), 2);
}

#[test]
fn a_channel_stays_the_same_when_its_card_counts_otherwise() {
    let mut b = Board::new();
    let rows = "1;signal;0\n2;signal;1\nM;common;0-1\nL+;supply in;0-1;A";
    let c = b.slot("-A1", card(&[(Signal::DigitalOut(DigitalSignal::Dc24v), 2)]), rows);
    b.channels(1, c);
    let first = |doc: &mut Document, first: FirstNumber| {
        doc.edit_parts(|p| {
            let DeviceType::PlcSlot(slot) = &mut p.devices.get_mut(&c).unwrap().device_type else { panic!("a slot") };
            slot.first_channel = Some(first);
        });
    };
    let mut doc = b.finish();
    first(&mut doc, FirstNumber::Zero);
    let output = |doc: &Document, held: &Held| {
        let on = Drawing::new(doc, None);
        held.held(on.names())
    };
    let one = output(&doc, &"-A1:DQ1".into());
    assert_eq!(one.id, Some(Kept::Output { device: c, channel: 1 }));
    first(&mut doc, FirstNumber::One);
    assert_eq!(output(&doc, &one), Held { name: "-A1:DQ2".into(), id: one.id.clone() });
    let on = Drawing::new(&doc, None);
    assert_eq!(one.thing(on.names()), Ok(Thing::Output(Part(on.read().devices_of(c)[0]), 2)));
    // A step that is offered has its id at once.
    let run = ecad_electrical::circuits::simulation::run::Run::new(
        on.read().circuit.clone(),
        ecad_electrical::circuits::simulation::model::Figures::default(),
    );
    let thing = one.thing(on.names()).unwrap();
    let steps = ecad_electrical::circuits::simulation::script::steps_for(&run, on.names(), thing);
    assert!(!steps.is_empty() && steps.iter().all(|s| s.what().unwrap().id == on.names().id(thing)));
}

/// Another name for the same device is no difference between two results.
#[test]
fn a_new_tag_is_no_difference_to_an_earlier_result() {
    use ecad_electrical::circuits::simulation::script::compare;
    let mut m = motor();
    let mut test = starts(&m);
    test.steps.truncate(2);
    let Step::Check(check) = &mut test.steps[1].step else { panic!("a check") };
    check.within_ms = Some(5);
    let test = held(&m.doc, &test);
    let before = run(&m.doc, &test).unwrap();
    call(&mut m.doc, m.contactor, "-K77");
    let now = run(&m.doc, &test).unwrap();
    assert!(!before.passed && !now.passed && before.steps[1].step != now.steps[1].step);
    let compared = compare(std::slice::from_ref(&before), std::slice::from_ref(&now));
    assert!(matches!(&compared.still_fail[..], [still] if !still.elsewhere), "{compared:?}");
    // In its file the result has the name and the id.
    let json: Value = serde_json::to_value(&now).unwrap();
    assert_eq!((&json["steps"][1]["what"], &json["steps"][1]["id"]), (&json!("-K77"), &json!({"device": m.contactor})));
    assert_eq!(serde_json::from_value::<Outcome>(json).unwrap(), now);
    // Another device at the same step is one.
    let mut other = before.clone();
    other.steps[1].id = Some(Kept::Device { device: m.lamp, part: None });
    assert!(compare(&[other], &[now]).still_fail[0].elsewhere);
}

#[test]
fn a_word_that_stands_twice_is_refused_at_its_step() {
    let of = |steps: &str| format!(r#"{{ "format": "ecad-test/1", "test": "x", "steps": [{steps}] }}"#);
    let refused = Script::from_json(&of(r#"{"wait_ms":1}, {"do":"press","what":"-S1","what":"-S2"}"#)).unwrap_err();
    assert_eq!(refused.to_string(), "step 2: \"what\" stands there twice");
    let set = r#"{ "format": "ecad-tests/1", "tests": [{ "test": "a", "steps": [] }, { "test": "b", "steps": [{"wait_ms":1,"wait_ms":2}] }] }"#;
    assert_eq!(TestSet::from_json(set).unwrap_err().to_string(), "test \"b\": step 1: \"wait_ms\" stands there twice");
    assert!(matches!(Script::from_json(r#"{ "format": "ecad-test/1", "test": "x", "test": "y", "steps": [] }"#), Err(Refusal::NotATest(_))));
}

/// Whoever changes a name in the text of a test and leaves its id means the name.
#[test]
fn a_name_that_was_changed_in_the_text_counts_and_one_that_is_only_old_does_not() {
    let mut m = motor();
    let before = held(&m.doc, &starts(&m));
    let (contactor, lamp) = (tag(&m.doc, m.contactor), tag(&m.doc, m.lamp));
    let mut text: Value = serde_json::from_str(&before.to_json().unwrap()).unwrap();
    text["steps"][1]["check"] = json!(lamp);
    let after = Script::from_json(&text.to_string()).unwrap().changed_from(&before);
    let what = |script: &Script, i: usize| script.steps[i].step.what().unwrap().clone();
    assert_eq!(what(&after, 1), Held { name: lamp, id: None });
    assert_eq!((what(&after, 0), what(&after, 3)), (what(&before, 0), what(&before, 3)), "the others keep their ids");
    assert_eq!(what(&held(&m.doc, &after), 1).id, Some(Kept::Device { device: m.lamp, part: None }));
    // The device is called otherwise since: the old name, as it stood, is still that device.
    call(&mut m.doc, m.contactor, "-K77");
    let same = Script::from_json(&before.to_json().unwrap()).unwrap().changed_from(&before);
    assert_eq!((same.clone(), what(&same, 1).name), (before.clone(), contactor));
    assert_eq!(what(&held(&m.doc, &same), 1).name, "-K77");
    assert_eq!(before.ids().len(), 5, "of its start and of four steps");
}
