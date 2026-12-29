//! Several tests in one file, run one after the other, and compared with an earlier result.

use ecad_electrical::circuits::simulation::script::{Fixed, Given, MOST_TESTS, Outcome, Refusal, SetOutcome, TestSet, compare};
use ecad_electrical::circuits::simulation::setup::GivenSetup;

use super::script::motor;
use super::setup::a_pump;

/// Three tests of the pump: one that works, one that has another setup and fails, and one that works after it.
const PUMP: &str = r#"{
    "format": "ecad-tests/1",
    "setup": { "sensors": [ { "sensor": "-B1", "follows": "-M1", "after_ms": 2000, "then": "on" } ] },
    "tests": [
        { "test": "It runs on", "notes": "The flow comes in time", "steps": [
            { "do": "press", "what": "-S1", "note": "Start" }, { "wait_ms": 50 }, { "do": "let_go", "what": "-S1" },
            { "check": "-M1", "is": "on", "for_ms": 5000 } ] },
        { "test": "It runs on with late flow", "setup": { "sensors": [ { "sensor": "-B1", "follows": "-M1", "after_ms": 4000, "then": "on" } ] },
          "steps": [
            { "do": "press", "what": "-S1" }, { "wait_ms": 50 }, { "do": "let_go", "what": "-S1" }, { "check": "-K1", "is": "on", "for_ms": 5000 } ] },
        { "test": "It begins at a stand", "steps": [ { "check": "-M1", "is": "off" }, { "check": "-K1", "is": "off" } ] }
    ]
}"#;

fn given(json: &str) -> Given {
    serde_json::from_str(json).unwrap()
}

fn beside(json: &str) -> GivenSetup {
    serde_json::from_str(json).unwrap()
}

fn run(json: &str, with: &str) -> SetOutcome {
    let (circuit, names) = a_pump();
    let mut on = Fixed { circuit: &circuit, names: &names };
    given(json).begin_set(&mut on, &beside(with)).unwrap_or_else(|e| panic!("{e}")).run_to_end(&mut on).unwrap()
}

fn refused(json: &str, with: &str) -> Refusal {
    let (circuit, names) = a_pump();
    given(json).begin_set(&mut Fixed { circuit: &circuit, names: &names }, &beside(with)).unwrap_err()
}

#[test]
fn a_file_of_tests_is_read_and_written() {
    let set = TestSet::from_json(PUMP).unwrap();
    assert_eq!((set.tests.len(), set.setup.sensors.len(), set.tests[1].setup.sensors[0].after_ms), (3, 1, 4_000));
    let json = set.to_json().unwrap();
    assert_eq!(serde_json::from_str::<serde_json::Value>(&json).unwrap(), serde_json::from_str::<serde_json::Value>(PUMP).unwrap());
    assert_eq!(TestSet::from_json(&json), Ok(set.clone()));
    assert!(given(PUMP).is_set() && Given::of_set(&set).unwrap() == given(PUMP));
    // A test that was saved alone can be put in as it is.
    let alone = PUMP.replacen(r#"{ "test""#, r#"{ "format": "ecad-test/1", "test""#, 1);
    assert_eq!(TestSet::from_json(&alone), Ok(set.clone()));
    assert!(!Given::of(&set.tests[0]).unwrap().is_set());
}

#[test]
fn one_that_fails_does_not_stop_the_rest() {
    let out = run(PUMP, "{}");
    assert_eq!((out.passed, out.tests.iter().map(|t| t.passed).collect::<Vec<_>>()), (2, vec![true, false, true]));
    assert_eq!(out.tests[0].steps[0].note.as_deref(), Some("Start"));
    assert_eq!(out.tests[2].took_ms, 0, "each begins anew");
    // It says what they ran with: one that has its own says it too.
    assert_eq!(out.setup, TestSet::from_json(PUMP).unwrap().setup);
    assert_eq!(out.tests.iter().map(|t| t.setup.as_ref().map(|s| s.sensors[0].after_ms)).collect::<Vec<_>>(), [None, Some(4_000), None]);
    let back: SetOutcome = serde_json::from_str(&serde_json::to_string(&out).unwrap()).unwrap();
    assert_eq!(back, out);

    // What is given beside them comes before what one says itself.
    let out = run(
        PUMP,
        r#"{ "sensors": [ { "sensor": "-B1", "follows": "-M1", "after_ms": 1000, "then": "on" } ], "figures": { "motor_runs_up_ms": 500 } }"#,
    );
    assert_eq!((out.passed, out.setup.sensors[0].after_ms, out.setup.figures.len()), (3, 1_000, 1));
    assert!(out.tests.iter().all(|t| t.setup.is_none()));
}

#[test]
fn a_screen_runs_them_one_by_one() {
    let (circuit, names) = a_pump();
    let mut on = Fixed { circuit: &circuit, names: &names };
    let mut set = given(PUMP).begin_set(&mut on, &GivenSetup::default()).unwrap();
    assert_eq!(set.names(), ["It runs on", "It runs on with late flow", "It begins at a stand"]);
    while let Some(mut runner) = set.begin_next(&mut on).unwrap() {
        while !runner.is_over() {
            runner.advance(16);
        }
        set.done(runner.outcome());
    }
    let (came, whole) = (set.outcome(), run(PUMP, "{}"));
    let passed = |of: &SetOutcome| of.tests.iter().map(|t| (t.test.clone(), t.passed)).collect::<Vec<_>>();
    assert_eq!((came.passed, passed(&came)), (whole.passed, passed(&whole)));
}

#[test]
fn all_that_is_wrong_is_said_by_the_name_of_the_test() {
    let bad = PUMP
        .replace(r#""what": "-S1", "note""#, r#""what": "-S7", "note""#)
        .replace(r#""check": "-K1", "is": "on""#, r#""check": "-K8", "is": "on""#);
    let refusal = refused(&bad.replacen(r#""-B1", "follows""#, r#""-B6", "follows""#, 1), r#"{ "start": [ { "do": "on", "what": "-S9" } ] }"#);
    let said = refusal.to_string();
    for part in [
        "setup, start 1: nothing is called -S9",
        "setup, sensors 1: nothing is called -B6",
        r#"test "It runs on": step 1: nothing is called -S7"#,
        r#"test "It runs on with late flow": step 4: nothing is called -K8"#,
    ] {
        assert!(said.matches(part).count() == 1, "{part}: {said}");
    }
    assert!(refusal.is_of_names() && !said.contains("at a stand"), "{said}");

    let twice = PUMP.replace("It begins at a stand", "It runs on");
    assert_eq!(refused(&twice, "{}"), Refusal::Twice(vec!["It runs on".to_string()]));
    assert_eq!(TestSet::from_json(&twice), Err(Refusal::Twice(vec!["It runs on".to_string()])));
    let many: Vec<String> = (0..=MOST_TESTS).map(|i| format!(r#"{{ "test": "{i}", "steps": [] }}"#)).collect();
    assert_eq!(refused(&format!(r#"{{ "format": "ecad-tests/1", "tests": [{}] }}"#, many.join(",")), "{}"), Refusal::TooManyTests(MOST_TESTS + 1));
    for none in [r#"{ "format": "ecad-tests/1" }"#, r#"{ "format": "ecad-tests/1", "tests": [], "steps": [] }"#] {
        assert!(matches!(refused(none, "{}"), Refusal::NotATest(_)), "{none}");
    }
    let unread = refused(PUMP, r#"{ "supply": "a lot" }"#).to_string();
    assert!(unread.contains("supply") && !unread.contains("test \""), "{unread}");
}

/// The outcome of one test of the motor.
fn tried(test: &str, steps: &str) -> Outcome {
    let (circuit, names) = motor();
    let json = format!(r#"{{ "format": "ecad-test/1", "test": "{test}", "steps": [{steps}] }}"#);
    given(&json).begin(&mut Fixed { circuit: &circuit, names: &names }, &GivenSetup::default()).unwrap().run_to_end()
}

#[test]
fn a_result_is_compared_with_an_earlier_one_by_the_names_of_the_tests() {
    let good = r#"{"check":"-Q1","is":"on"}"#;
    let bad = r#"{"check":"-Q1","is":"off"}"#;
    let other = r#"{"check":"-K1","is":"on"}"#;
    let wait = r#"{"wait_ms":5}"#;
    let before = [
        tried("as it was", good),
        tried("mended", bad),
        tried("broken", good),
        tried("same step", bad),
        tried("further on", &format!("{bad}, {other}")),
        tried("gone", good),
    ];
    let now = [
        tried("new", bad),
        tried("further on", &format!("{good}, {other}")),
        tried("same step", &format!("{wait}, {bad}")),
        tried("broken", bad),
        tried("mended", good),
        tried("as it was", good),
    ];
    let c = compare(&before, &now);
    assert_eq!((c.new, c.gone, c.now_pass, c.now_fail), (vec!["new".into()], vec!["gone".into()], vec!["mended".into()], vec!["broken".into()]));
    let still: Vec<_> = c.still_fail.iter().map(|s| (s.test.as_str(), s.elsewhere, s.now.as_ref().map(|f| f.step))).collect();
    assert_eq!(still, [("further on", true, Some(2)), ("same step", false, Some(2))], "a step put in before it is no difference");
    assert_eq!(c.still_fail[0].before.as_ref().unwrap().result.step, "check -Q1 is off");
    assert_eq!(compare(&now, &now).still_fail.iter().filter(|s| s.elsewhere).count(), 0);
}
