//! A sensor or an output that fails beyond its range, and what the input at the other end makes of it.

use ecad_electrical::circuits::simulation::page::offers;
use ecad_electrical::circuits::simulation::run::Refused;
use ecad_electrical::circuits::simulation::script::{Runner, Script};
use ecad_electrical::circuits::simulation::setup::Setup;
use ecad_electrical::circuits::simulation::signals::Side;
use ecad_model::objects::plc::AnalogSignal as S;

use super::values::{a_loop, output_to_input, thermometer};
use ecad_electrical::circuits::simulation::run::Fault;

use super::*;

/// What is given or read beyond the range: `under 3.5 mA`.
fn beyond(b: &Bench, thing: Thing) -> Option<String> {
    b.run.beyond(thing).map(|beyond| format!("{} {}", ecad_model::Word::word(beyond.side), beyond.is))
}

fn fail(b: &mut Bench, thing: Thing, fault: Fault) {
    b.act(Act::Fail { thing, fault });
    b.run.advance(20);
}

#[test]
fn an_output_that_fails_gives_what_is_beyond_its_range_and_its_input_says_so() {
    for (signal, under, over) in [
        (S::Current4To20, Some("3.5 mA"), "22 mA"),
        (S::Current0To20, None, "22 mA"),
        (S::Voltage0To10, None, "11 V"),
        (S::Voltage0To5, None, "5.5 V"),
        (S::VoltagePlusMinus10, Some("-11 V"), "11 V"),
    ] {
        let (mut b, [from, to], _) = output_to_input(signal.clone(), ["I", "I -"]);
        let (output, input) = (Thing::Output(from, 0), Thing::Input(to, 1));
        b.act(Act::Set { thing: output, to: 5.0 });
        b.run.advance(20);
        assert_eq!((beyond(&b, output), beyond(&b, input), b.notices().len()), (None, None, 0));
        for (fault, side, gives) in [(Fault::Under, "under", under), (Fault::Over, "over", Some(over))] {
            let Some(gives) = gives else {
                assert_eq!(b.run.act(Act::Fail { thing: output, fault }), Err(Refused::NothingUnder), "0 is a real value");
                continue;
            };
            fail(&mut b, output, fault);
            let expected = Some(format!("{side} {gives}"));
            assert_eq!((beyond(&b, output), beyond(&b, input)), (expected.clone(), expected), "{signal:?}");
            assert_eq!(b.run.value(input).unwrap().to_string(), gives);
            assert!(matches!(b.of(to)[..], [What::Beyond { channel: 1, .. }]), "{signal:?}: {:?}", b.of(to));
            assert!(b.of(to)[0].to_string().contains(&format!("{side} its range")), "{}", b.of(to)[0]);
            // What it was set to is there again, by Mend and by setting it.
            assert_eq!(b.run.set_to(output), Some(5.0));
            b.act(Act::Mend(output));
            b.run.advance(20);
            assert_eq!((b.run.value(input).unwrap().is, beyond(&b, output), b.notices().len()), (Some(5.0), None, 0));
            fail(&mut b, output, fault);
            b.act(Act::Set { thing: output, to: 5.0 });
            assert_eq!(b.run.failed_beyond(output), None);
        }
        assert_eq!(b.run.act(Act::Fail { thing: input, fault: Fault::Over }), Err(Refused::NotThisKind), "an input only reads");
    }
}

#[test]
fn a_sensor_that_fails_drives_its_loop_and_a_broken_wire_is_told_from_it() {
    let mut l = a_loop();
    let (sensor, input) = (Thing::Part(l.sensor), Thing::Input(l.card, 1));
    fail(&mut l.bench, sensor, Fault::Under);
    assert_eq!((beyond(&l.bench, sensor), beyond(&l.bench, input)), (Some("under 3.5 mA".into()), Some("under 3.5 mA".into())));
    assert!(matches!(l.bench.of(l.card)[..], [What::Beyond { side: Side::Under, .. }]));
    // In its own unit it is a little under nothing.
    assert_eq!(l.bench.run.value(sensor).unwrap().to_string(), "-0.313 bar");
    fail(&mut l.bench, sensor, Fault::Over);
    assert_eq!(beyond(&l.bench, input).as_deref(), Some("over 22 mA"));
    l.bench.act(Act::Mend(sensor));
    l.bench.run.advance(20);
    assert!(l.bench.notices().is_empty());
    let wire = l.bench.run.circuit().wires[0].id;
    l.bench.act(Act::Cut(wire));
    l.bench.run.advance(20);
    assert!(!l.bench.of(l.card).iter().any(|what| matches!(what, What::Beyond { .. })));
}

#[test]
fn a_thermometer_is_shorted_or_broken() {
    let (mut b, [sensor, card], _) = thermometer(S::Pt100, "-50..150 °C");
    let (sensor, input) = (Thing::Part(sensor), Thing::Input(card, 1));
    for (fault, says, reads) in [(Fault::Under, "under no value", Side::Under), (Fault::Over, "over no value", Side::Over)] {
        fail(&mut b, sensor, fault);
        assert_eq!((beyond(&b, sensor).as_deref(), b.run.beyond(input).map(|x| x.side)), (Some(says), Some(reads)));
        let is_said = match reads {
            Side::Under => matches!(b.of(card)[..], [What::SignalShorted { channel: Some(1) }]),
            Side::Over => matches!(b.of(card)[..], [What::LoopBroken { channel: 1, milliamps: None }]),
        };
        assert!(is_said, "{:?}", b.of(card));
    }
    b.act(Act::Mend(sensor));
    b.run.advance(20);
    assert!(b.notices().is_empty() && b.run.beyond(input).is_none());
}

#[test]
fn both_are_steps_of_a_test_and_offered_where_they_can_be() {
    let (b, [from, to], _) = output_to_input(S::Current4To20, ["I", "I -"]);
    let mut names = crate::circuits::simulation::script::Called::default();
    names.0.extend([("Q".to_string(), Thing::Output(from, 0)), ("I".to_string(), Thing::Input(to, 1))]);
    let test = |steps: &str| Script::from_json(&format!(r#"{{ "format": "ecad-test/1", "test": "x", "steps": [{steps}] }}"#)).unwrap();
    let run = |b: &Bench, steps: &str| Runner::new(b.run.circuit(), &Setup::default(), test(steps), &names).map(|mut r| r.run_to_end());
    let out = run(
        &b,
        r#"{ "do": "set", "what": "Q", "to": 12 }, { "do": "fail", "what": "Q", "fault": "under" }, { "check": "I", "is": "under_range", "within_ms": 100 },
        { "do": "fail", "what": "Q", "fault": "over" }, { "check": "I", "is": "over_range", "within_ms": 100 }, { "do": "mend", "what": "Q" },
        { "check": "I", "above": 11.9, "within_ms": 100 }, { "check": "I", "is": "under_range" }"#,
    )
    .unwrap();
    assert_eq!(out.steps.iter().map(|s| s.ok).collect::<Vec<_>>(), [vec![Some(true); 7], vec![Some(false)]].concat(), "{out:#?}");
    assert_eq!(out.steps[7].found.as_deref(), Some("expected that it is under its range, found 12 mA"));

    let (volts, [from, _], _) = output_to_input(S::Voltage0To10, ["I", "I -"]);
    let refused = run(&volts, r#"{ "do": "fail", "what": "Q", "fault": "under" }"#).unwrap_err().to_string();
    assert!(refused.starts_with("step 1: ") && refused.contains("begins at 0"), "{refused}");
    let offered = |b: &Bench| offers(&b.run, Thing::Output(from, 0), &Default::default()).iter().map(ToString::to_string).collect::<Vec<_>>();
    assert_eq!(
        (offered(&volts), offered(&b)),
        (vec!["Set to 10".into(), "Over range".into()], vec!["Set to 20".into(), "Under range".into(), "Over range".to_string()])
    );
}
