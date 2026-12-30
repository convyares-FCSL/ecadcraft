//! A session when things go wrong: it says so, and works again once it can.

use std::time::Duration;

use ecad_plc_link::fake::{FakePlc, FakeTime, TIMEOUT};
use ecad_plc_link::plan::{LeftOut, Sending, Why};
use ecad_plc_link::plc::{PlcState, Trouble};
use ecad_plc_link::session::{Session, Standing};
use ecad_plc_link::value::{Value, ValueType};

use crate::worked::{level, plc, session, start};

/// A session that has written both its values, and is at rest.
fn working(time: &FakeTime) -> (FakePlc, Session) {
    let plc = plc(time);
    let session = session(&plc, time, Sending::Changes);
    session.give(&[start(true), level(7)]).unwrap();
    assert!(time.step() && time.step());
    assert_eq!(session.latest().standing, Standing::Working);
    (plc, session)
}

fn broken(session: &Session) -> Trouble {
    match session.latest().standing {
        Standing::Broken(trouble) => trouble,
        other @ (Standing::Connecting | Standing::Working | Standing::Ended) => panic!("not broken: {other:?}"),
    }
}

#[test]
fn after_a_restart_the_names_are_looked_up_again_and_every_value_is_written_again() {
    let time = FakeTime::new();
    let (plc, session) = working(&time);
    plc.restart();
    plc.add("GVL.start", Value::Bool(false));
    plc.add("GVL.level", Value::Int(0));
    assert!(time.step());
    assert_eq!(broken(&session), Trouble::ProgramChanged);
    assert!(time.step());
    assert_eq!(session.latest().standing, Standing::Working);
    assert_eq!(plc.connected_to().len(), 2);
    assert_eq!((plc.value("GVL.start"), plc.value("GVL.level")), (Some(Value::Bool(true)), Some(Value::Int(7))));
}

#[test]
fn a_plc_that_goes_away_is_told_and_its_last_values_grow_old_until_it_is_back() {
    let time = FakeTime::new();
    let (plc, session) = working(&time);
    let values = session.latest().values;
    plc.go_away_after(0);
    let mut age = session.latest().age;
    for _ in 0..3 {
        assert!(time.step());
        let latest = session.latest();
        assert_eq!(latest.standing, Standing::Broken(Trouble::GoneAway));
        assert_eq!(latest.values, values);
        assert!(latest.age > age);
        age = latest.age;
    }
    plc.come_back();
    assert!(time.step());
    assert_eq!(session.latest().standing, Standing::Working);
    assert!(session.latest().age < age);
}

#[test]
fn a_plc_that_goes_away_after_any_call_is_told_and_works_again() {
    // Connecting, the state, the names, the write and the read: it can go after each of them.
    for calls in 0..5 {
        let time = FakeTime::new();
        let plc = plc(&time);
        plc.go_away_after(calls);
        let session = session(&plc, &time, Sending::Changes);
        session.give(&[start(true)]).unwrap();
        assert!(time.step() && time.step());
        assert_eq!(broken(&session), Trouble::GoneAway, "after {calls} calls");
        plc.come_back();
        assert!(time.step());
        assert_eq!(session.latest().standing, Standing::Working, "after {calls} calls");
        assert_eq!(plc.value("GVL.start"), Some(Value::Bool(true)), "after {calls} calls");
    }
}

#[test]
fn a_stopped_plc_is_told_within_the_time_for_the_state_and_nothing_is_written_to_it() {
    for state in [PlcState::Stopped, PlcState::Config, PlcState::NoProgram, PlcState::Other(11)] {
        let time = FakeTime::new();
        let (plc, session) = working(&time);
        plc.set_state(state);
        let mut rounds = 0;
        while session.latest().standing == Standing::Working {
            assert!(time.step());
            rounds += 1;
        }
        assert!(rounds <= 4, "{rounds} rounds of a tenth of a second, and the state is asked every three tenths");
        assert_eq!(broken(&session), Trouble::NotRunning(state));
        let written = plc.written();
        session.give(&[level(8)]).unwrap();
        assert!(time.step() && time.step());
        assert_eq!(plc.written(), written);
        plc.set_state(PlcState::Running);
        assert!(time.step());
        assert_eq!(plc.value("GVL.level"), Some(Value::Int(8)));
    }
}

#[test]
fn a_name_taken_away_is_left_out_and_its_old_value_with_it() {
    let time = FakeTime::new();
    let (plc, session) = working(&time);
    plc.remove("GVL.motor");
    assert!(time.step());
    assert_eq!(broken(&session), Trouble::NoSuchName("GVL.motor".to_owned()));
    assert!(time.step());
    let latest = session.latest();
    assert_eq!(latest.standing, Standing::Working);
    assert!(latest.values.iter().all(|value| value.name != "GVL.motor"));
    assert!(matches!(latest.left_out.as_slice(), [LeftOut { name, why: Why::Missing, .. }] if name == "GVL.motor"));
}

#[test]
fn a_name_whose_type_changed_is_never_written_with_the_old_one() {
    let time = FakeTime::new();
    let (plc, session) = working(&time);
    plc.add("GVL.level", Value::Dint(70000));
    session.give(&[level(9)]).unwrap();
    assert!(time.step());
    assert!(matches!(broken(&session), Trouble::WrongType { wanted: ValueType::Int, .. }));
    assert!(time.step() && time.step());
    assert_eq!(session.latest().standing, Standing::Working);
    assert_eq!(plc.value("GVL.level"), Some(Value::Dint(70000)));
    assert_eq!(session.latest().left_out.len(), 1);
}

#[test]
fn slow_answers_make_a_round_long_and_too_slow_ones_end_the_connection() {
    let time = FakeTime::new();
    let (plc, session) = working(&time);
    plc.answer_slowly(Duration::from_millis(250));
    assert!(time.step());
    assert_eq!(session.latest().standing, Standing::Working);
    assert!(session.latest().took >= Some(Duration::from_millis(250)));
    plc.answer_slowly(TIMEOUT);
    assert!(time.step());
    assert_eq!(broken(&session), Trouble::GoneAway);
}

#[test]
fn trouble_with_connecting_says_what_a_person_can_do() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let address = crate::worked::approved().address();
    let cases = [
        (Trouble::NotInstalled { looked_for: "a file".to_owned() }, "install it"),
        (Trouble::NotStarted, "start its system service"),
        (Trouble::NoRoute(address), "list of routes"),
    ];
    plc.fail_connecting(Some(Trouble::NotStarted));
    let session = session(&plc, &time, Sending::Changes);
    for (trouble, advice) in cases {
        plc.fail_connecting(Some(trouble.clone()));
        assert!(time.step());
        assert_eq!(broken(&session), trouble);
        assert!(trouble.to_string().contains(advice), "{trouble}");
    }
    plc.fail_connecting(None);
    assert!(time.step());
    assert_eq!(session.latest().standing, Standing::Working);
}
